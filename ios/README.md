# iOS Native App (SwiftUI)

Xcode 프로젝트 및 SwiftUI UI, `AVFoundation`(오디오 출력 호스트/마이크/카메라/영상), `CoreML`(`CoreMlStemBridge.swift`), `Vision`(QR) 어댑터가 위치하는 폴더입니다.

## 블록 엔진 빌드

저장소 루트에서 `bash scripts/build-ios-block-engine.sh`를 실행하면 Rust 라이브러리와 UniFFI Swift 모듈을 `ios/build/BlockEngine/`에 만듭니다. Rust 타깃은 Apple Silicon 시뮬레이터용 `aarch64-apple-ios-sim`(Intel은 `x86_64-apple-ios`)과 기기용 `aarch64-apple-ios`입니다. 시뮬레이터만 쓰는 경우 스크립트에 `simulator`를 전달하세요. 브리지 변경 후 스크립트를 다시 실행한 다음 Xcode에서 앱을 빌드합니다.

Debug 구성에서 블록 촬영 화면 오른쪽 위의 **DEBUG**를 눌러 프리셋, 직접 조립, ID 입력을 사용할 수 있습니다. 실촬영에서 인식하려면 숫자 클래스 ID 0~59를 반환하는 Vision 객체 검출용 `BlockDetector` Core ML 모델을 앱 타깃에 포함해야 합니다.
