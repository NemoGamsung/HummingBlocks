import CoreML
import HummingBlocksCore
import ImageIO
import Vision

/// Vision 객체 검출 결과를 Rust 번들러의 상단 기준 좌표로 바꾼다.
enum BlockPhotoRecognizer {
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

    /// 촬영 확인 화면에서 '블록 인식'을 누르면 사진을 분석하고 번들링한 블록 ID를 돌려준다.
    nonisolated static func recognize(photo: Data) async throws -> [UInt8] {
        try await Task.detached(priority: .userInitiated) {
            guard let url = Bundle.main.url(forResource: "BlockDetector", withExtension: "mlmodelc") else {
                throw Failure.modelUnavailable
            }
            let model = try VNCoreMLModel(for: MLModel(contentsOf: url))
            let request = VNCoreMLRequest(model: model)
            request.imageCropAndScaleOption = .scaleFit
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
                guard let label = observation.labels.first,
                      let id = UInt8(label.identifier), id < 60 else { return nil }
                let rect = observation.boundingBox
                return ScoreDetection(
                    blockId: id, cx: rect.midX * imageWidth, cy: (1 - rect.midY) * imageHeight,
                    width: rect.width * imageWidth, height: rect.height * imageHeight,
                    confidence: Double(label.confidence)
                )
            }
            let ids = bundleScore(input: detections)
            guard !ids.isEmpty else { throw Failure.unrecognizedPhoto }
            return Array(ids)
        }.value
    }
}
