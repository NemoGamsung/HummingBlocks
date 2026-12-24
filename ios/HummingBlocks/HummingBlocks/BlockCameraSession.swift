//
//  BlockCameraSession.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/24/26.
//

import AVFoundation
import Combine
import UIKit

/// 블록 촬영 화면의 카메라 세션을 구성하고 시작·정지·사진 촬영 상태를 관리한다.
/// - 연결: `BlockCameraView`가 `@StateObject`로 소유하고, `CameraPreviewView`에 `session`을 전달한다.
final class BlockCameraSession: NSObject, ObservableObject {
    let session = AVCaptureSession()                        // 카메라 입력·출력을 묶는 핵심 세션
    @Published private(set) var errorMessage: String?       // 카메라 불가·촬영 실패 시 화면 안내 문구
    @Published private(set) var capturedImage: UIImage?     // 촬영 완료된 사진(값이 있으면 확인 화면 표시)
    @Published private(set) var isCapturing = false         // 셔터 처리 중 연타 방지 플래그
    
    private let photoOutput = AVCapturePhotoOutput()        // 정지 사진(JPEG) 촬영용 출력
    private let sessionQueue = DispatchQueue(label: "com.hummingblocks.camera-session") // 블로킹 호출 전용 직렬 큐
    private var isConfigured = false                        // 입력·출력 중복 연결 방지 플래그
    
    /// 현재 카메라 화면을 정지 사진 한 장으로 촬영한다.
    /// - 저장/변경: `isCapturing = true`로 잠금 → 완료 시 `photoOutput` 델리게이트에서 `capturedImage` 저장
    /// - 연결/호출: `BlockCameraView.shutterButton` 탭 시 호출
    func capturePhoto() {
        guard !isCapturing else { return } // 이전 촬영이 끝나기 전 중복 요청 무시
        isCapturing = true
        
        sessionQueue.async { [weak self] in
            guard let self else { return }
            guard self.session.isRunning else { // 시뮬레이터 등 세션 미실행 상태 방어
                self.finishCapture(image: nil, error: "카메라가 준비되지 않았어요.")
                return
            }
            
            let settings = AVCapturePhotoSettings() // 기본 JPEG 촬영 옵션
            self.photoOutput.capturePhoto(with: settings, delegate: self)
        }
    }
    
    /// 임시 확인 화면을 닫고 라이브 프리뷰로 복귀한다.
    /// - 저장/변경: `capturedImage = nil`로 초기화
    /// - 연결/호출: `BlockCameraView.capturedPreview`의 '다시 촬영' 버튼 탭 시 호출
    func clearCapturedImage() {
        capturedImage = nil
    }
    
    /// 카메라 세션을 준비하고 실시간 프리뷰를 시작한다.
    /// - 연결/호출: `BlockCameraView` 진입(`.onAppear`) 및 앱 포그라운드 복귀(`.onChange(of: scenePhase)`) 시 호출
    func start() {
        sessionQueue.async { [weak self] in
            guard let self, self.configureIfNeeded(), !self.session.isRunning else { return }
            self.session.startRunning()
        }
    }
    
    /// 실행 중인 카메라 세션을 정지해 배터리·하드웨어 점유를 해제한다.
    /// - 연결/호출: `BlockCameraView` 이탈(`.onDisappear`) 및 앱 백그라운드 전환 시 호출
    func stop() {
        sessionQueue.async {[weak self] in
            guard let self, self.session.isRunning else { return }
            self.session.stopRunning()
        }
    }
    
    /// 후면 카메라 입력과 사진 출력을 세션에 최초 1회만 연결한다.
    /// - 저장/변경: 성공 시 `isConfigured = true`, 실패 시 `errorMessage` 갱신
    /// - 연결/호출: `start()` 내부(`sessionQueue`)에서만 호출
    private func configureIfNeeded() -> Bool {
        if isConfigured { return true }
        
        session.beginConfiguration()
        defer { session.commitConfiguration() } // 중간 return 시에도 설정 커밋 보장
        
        session.sessionPreset = .photo // 정지 사진 촬영에 맞춘 고해상도 프리셋
        
        guard let device = AVCaptureDevice.default(
            .builtInWideAngleCamera, // 기본 후면 광각 단일 렌즈
            for: .video,             // 비디오(영상) 미디어 타입
            position: .back          // 후면 카메라 위치
        ) else {
            setErrorMessage("후면 카메라를 사용할 수 없어요.")
            return false
        }
        
        do {
            let input = try AVCaptureDeviceInput(device: device)
            guard session.canAddInput(input) else {
                setErrorMessage("카메라 입력을 연결할 수 없어요.")
                return false
            }
            session.addInput(input)
        } catch {
            setErrorMessage("카메라를 준비하지 못했어요.")
            return false
        }
        
        guard session.canAddOutput(photoOutput) else {
            setErrorMessage("사진 촬영 출력을 연결할 수 없어요.")
            return false
        }
        session.addOutput(photoOutput)
        
        setErrorMessage(nil)
        isConfigured = true
        return true
    }
    
    /// 촬영 성공·실패 결과를 메인 스레드에서 UI 상태에 반영한다.
    /// - 저장/변경: `isCapturing = false` 해제, 필요 시 `capturedImage` 또는 `errorMessage` 저장
    /// - 연결/호출: `capturePhoto()` 실패 경로 및 `photoOutput(_:didFinishProcessingPhoto:error:)`에서 호출
    private func finishCapture(image: UIImage?, error: String?) {
        DispatchQueue.main.async { [weak self] in
            self?.isCapturing = false
            if let image {
                self?.capturedImage = image
            }
            if let error {
                self?.errorMessage = error
            }
        }
    }
    
    /// 에러 안내 문구를 메인 스레드에서 갱신한다.
    /// - 저장/변경: `errorMessage` 갱신 → `BlockCameraView` 중앙 안내 텍스트에 표시
    /// - 연결/호출: `configureIfNeeded()` 성공/실패 시 호출
    private func setErrorMessage(_ message: String?) {
        DispatchQueue.main.async { [weak self]  in
            self?.errorMessage = message
        }
    }
}

extension BlockCameraSession: AVCapturePhotoCaptureDelegate {
    /// 하드웨어 셔터 촬영과 JPEG 인코딩이 끝나면 iOS가 호출하는 델리게이트 콜백이다.
    /// - 저장/변경: `fileDataRepresentation()` → `UIImage` 변환 후 `finishCapture`로 상태 전달
    /// - 연결/호출: `capturePhoto()`의 `photoOutput.capturePhoto(with:delegate:)` 결과로 자동 호출
    func photoOutput(
        _ output: AVCapturePhotoOutput,
        didFinishProcessingPhoto photo: AVCapturePhoto,
        error: Error?
    ) {
        if error != nil {
            finishCapture(image: nil, error: "사진 촬영에 실패했어요.")
            return
        }
        
        guard let data = photo.fileDataRepresentation(), // 촬영본 JPEG 바이너리 데이터
              let image = UIImage(data: data) else {     // SwiftUI 표시용 이미지 객체
            finishCapture(image: nil, error: "촬영한 사진을 불러오지 못했어요.")
            return
        }
        
        finishCapture(image: image, error: nil)
    }
}
