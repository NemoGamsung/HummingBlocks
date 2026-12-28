# iOS Native App (SwiftUI)

Xcode 프로젝트 및 SwiftUI UI, `AVFoundation`(오디오 출력 호스트/마이크/카메라/영상), `CoreML`(`CoreMlStemBridge.swift`), `Vision`(QR) 어댑터가 위치하는 폴더입니다.

## 블록 엔진 빌드

저장소 루트에서 `bash scripts/build-ios-block-engine.sh`를 실행하면 Rust 라이브러리와 UniFFI Swift 모듈을 `ios/build/BlockEngine/`에 만듭니다. Rust 타깃은 Apple Silicon 시뮬레이터용 `aarch64-apple-ios-sim`(Intel은 `x86_64-apple-ios`)과 기기용 `aarch64-apple-ios`입니다. 시뮬레이터만 쓰는 경우 스크립트에 `simulator`를 전달하세요. 브리지 변경 후 스크립트를 다시 실행한 다음 Xcode에서 앱을 빌드합니다.

Debug 구성에서 블록 촬영 화면 오른쪽 위의 **DEBUG**를 눌러 프리셋, 직접 조립, ID 입력을 사용할 수 있습니다. 실촬영에서 인식하려면 숫자 클래스 ID 0~59를 반환하는 Vision 객체 검출용 `BlockDetector` Core ML 모델을 앱 타깃에 포함해야 합니다.

Flutter 검출 모델의 클래스 목록은 `HummingBlocks/HummingBlocks/Models/nemo.names`에 있습니다. Flutter 원본 `nemo.tflite`를 같은 폴더에 두면 로컬 앱 빌드에 포함되며 Git에서는 제외됩니다. 현재 iOS 촬영 경로는 위의 Core ML 모델을 사용합니다.

## 음악 리소스

`HummingBlocks/HummingBlocks/Music/Previews/`에는 장르 선택 화면에서 쓰는 미리듣기 MP3가 있습니다. `GenrePlayback.bundle`에는 악기 클립 320개와 장르 설정, 메트로놈 음원이 있으며 앱에 리소스 번들로 포함됩니다. 번들 안의 악기 경로는 `<genre>/mp3/<instrument>/<instrument><level>.mp3`입니다. 장르별 BPM과 박자 설정은 해당 장르 폴더의 `values.json`에 있습니다.
