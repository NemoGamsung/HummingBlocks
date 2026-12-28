# HummingBlocks (Native + Rust Monorepo)

iOS(SwiftUI) · Android(Jetpack Compose) 네이티브 앱과 Rust 공용 코어(`UniFFI` + 실시간 오디오 C ABI)로 구성된 HummingBlocks 모노레포입니다.

## 주요 디렉토리

- [`rust/`](rust/) — iOS/Android 공용 Rust 코어 Cargo Workspace (`block-engine`, `audio-mixer`, `custom-genre`, `ai-inference`, `native-bridge`)
- [`ios/`](ios/) — iOS 네이티브 앱 (SwiftUI, AVFoundation, CoreML, Vision)
- [`android/`](android/) — Android 네이티브 앱 (Jetpack Compose, CameraX, Media3, Oboe, `:detector` 프로세스)
- [`assets/`](assets/) — iOS/Android 공용 리소스 (다국어, 블록 SVG, 장르 메타데이터, 폰트 등)
- [`scripts/`](scripts/) — UniFFI 바인딩 생성, XCFramework / JNI `.so` 빌드 자동화 스크립트
- [`tests/golden/`](tests/golden/) — 블록 DSL·DSP·섹션 파이프라인 회귀 검증용 골든 테스트 데이터
- [`docs/architecture/`](docs/architecture/) — 모노레포 구조 및 아키텍처 문서

상세 디렉토리 구조와 의존성 규칙은 [docs/architecture/monorepo_structure.md](docs/architecture/monorepo_structure.md)를 참고하세요.
