import CoreML
import HummingBlocksCore
import ImageIO
import Vision

/// CoreML 모델 로드와 Vision 객체 검출을 직렬화해 수행하는 블록 사진 인식기.
/// - 스레드: `actor`로 직렬 실행해 동시 추론에 따른 메모리 스파이크(Jetsam)와 중복 로드를 방지한다.
/// - 좌표계: Vision 좌하단 원점을 Rust 번들러의 좌상단 원점으로 변환해 `bundleScore`에 전달한다.
actor BlockPhotoRecognizer {
    static let shared = BlockPhotoRecognizer()

    /// 오검출을 걸러내는 최소 신뢰도 임계값(기존 Flutter 파이프라인과 동일).
    private static let confidenceThreshold: VNConfidence = 0.6

    enum Failure: LocalizedError {
        case modelUnavailable
        case unrecognizedPhoto

        var errorDescription: String? {
            switch self {
            case .modelUnavailable: "블록 인식 모델을 사용할 수 없어요."
            case .unrecognizedPhoto: "사진에서 블록을 찾지 못했어요."
            }
        }
    }

    /// 1회 로드한 모델을 캐싱해 재사용한다. 로드 실패 시 다음 요청에서 재시도하도록 비운다.
    private var modelTask: Task<VNCoreMLModel, Error>?

    /// 촬영 화면 진입 시 낮은 우선순위(`.utility`)로 모델을 미리 올려 첫 촬영 지연을 줄인다.
    /// - 연결/호출: `BlockCameraView.onAppear`에서 비동기 호출
    func preload() {
        _ = getOrCreateModelTask(priority: .utility)
    }

    /// 촬영 확인 화면에서 '블록 인식'을 누르면 사진을 분석하고 번들링한 블록 ID 목록을 돌려준다.
    /// - 저장/변경: 미로드 상태면 `modelTask`를 생성·캐싱(실패 시 초기화)
    /// - 연결/호출: `BlockCameraView.recognize(_:)`에서 호출
    func recognize(photo: Data) async throws -> [UInt8] {
        let model = try await loadModel()

        // EXIF 회전·해상도 해석 + Vision 추론 + Rust 번들링까지 백그라운드에서 일괄 수행한다.
        let request = VNCoreMLRequest(model: model)
        request.imageCropAndScaleOption = .scaleFit // 비율 유지(레터박스)로 좌표 왜곡 방지

        guard let source = CGImageSourceCreateWithData(photo as CFData, nil),
              let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let width = properties[kCGImagePropertyPixelWidth] as? Double,
              let height = properties[kCGImagePropertyPixelHeight] as? Double else {
            throw Failure.unrecognizedPhoto
        }

        let rawOrientation = properties[kCGImagePropertyOrientation] as? UInt32 ?? 1
        let orientation = CGImagePropertyOrientation(rawValue: rawOrientation) ?? .up
        let swapped = [.left, .leftMirrored, .right, .rightMirrored].contains(orientation)
        let (imageWidth, imageHeight) = swapped ? (height, width) : (width, height)

        try VNImageRequestHandler(data: photo, orientation: orientation).perform([request])

        let observations = request.results as? [VNRecognizedObjectObservation] ?? []
        let detections = observations.compactMap { observation -> ScoreDetection? in
            // 숫자 ID("0"~"59") 라벨과 최소 신뢰도(0.6) 기준을 통과한 검출만 채택한다.
            guard let label = observation.labels.first,
                  label.confidence >= Self.confidenceThreshold,
                  let id = UInt8(label.identifier), id < 60 else { return nil }
            let rect = observation.boundingBox
            return ScoreDetection(
                blockId: id,
                cx: rect.midX * imageWidth,
                cy: (1 - rect.midY) * imageHeight, // Vision 좌하단 → Rust 좌상단 원점 변환
                width: rect.width * imageWidth,
                height: rect.height * imageHeight,
                confidence: Double(label.confidence)
            )
        }

        let ids = bundleScore(input: detections)
        guard !ids.isEmpty else { throw Failure.unrecognizedPhoto }
        return Array(ids)
    }

    /// 캐싱된 모델 로드 태스크를 기다리고, 실패했다면 다음 호출에서 재시도할 수 있게 캐시를 비운다.
    private func loadModel() async throws -> VNCoreMLModel {
        let task = getOrCreateModelTask(priority: .userInitiated)
        do {
            return try await task.value
        } catch {
            modelTask = nil
            throw error
        }
    }

    /// 진행 중이거나 완료된 모델 로드 태스크를 반환하고, 없으면 지정 우선순위로 새로 시작한다.
    private func getOrCreateModelTask(priority: TaskPriority) -> Task<VNCoreMLModel, Error> {
        if let existing = modelTask {
            return existing
        }
        let task = Task.detached(priority: priority) { () throws -> VNCoreMLModel in
            guard let url = Bundle.main.url(forResource: "BlockDetector", withExtension: "mlmodelc") else {
                throw Failure.modelUnavailable
            }
            let config = MLModelConfiguration()
            config.computeUnits = .all // 실기기 ANE → GPU → CPU 자동 최적 선택
            let mlModel = try MLModel(contentsOf: url, configuration: config)
            return try VNCoreMLModel(for: mlModel)
        }
        modelTask = task
        return task
    }
}
