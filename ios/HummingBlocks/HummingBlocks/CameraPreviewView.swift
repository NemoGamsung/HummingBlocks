//
//  CameraPreviewView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/24/26.
//

import AVFoundation
    import SwiftUI

    /// AVCaptureSession의 실시간 영상을 SwiftUI에서 표시하는 래퍼 뷰다.
    /// - 연결: `BlockCameraView`에서 `BlockCameraSession.session`을 넘겨 배경 프리뷰로 사용한다.
    struct CameraPreviewView: UIViewRepresentable {
        let session: AVCaptureSession // 실시간 영상을 공급하는 카메라 세션

        /// SwiftUI가 뷰를 최초 생성할 때 UIKit 프리뷰 뷰를 만들고 세션을 연결한다.
        func makeUIView(context: Context) -> PreviewView {
            let view = PreviewView()
            view.videoPreviewLayer.session = session
            view.videoPreviewLayer.videoGravity = .resizeAspectFill // 비율 유지하며 여백 없이 꽉 채움
            return view
        }

        /// SwiftUI 상태가 갱신될 때 세션 인스턴스가 바뀐 경우에만 다시 연결한다.
        func updateUIView(_ uiView: PreviewView, context: Context) {
            // 같은 세션 인스턴스라면 불필요하게 다시 연결하지 않는다.
            if uiView.videoPreviewLayer.session !== session { // 참조 동일성 비교
                uiView.videoPreviewLayer.session = session
            }
        }

        /// 뷰 자체 레이어를 AVCaptureVideoPreviewLayer로 써서 크기 변화에 자동 대응한다.
        final class PreviewView: UIView {
            override class var layerClass: AnyClass {
                AVCaptureVideoPreviewLayer.self // UIView 기본 CALayer 대신 카메라 프리뷰 레이어 사용
            }

            var videoPreviewLayer: AVCaptureVideoPreviewLayer {
                layer as! AVCaptureVideoPreviewLayer // layerClass 지정으로 안전한 다운캐스팅
            }
        }
    }
