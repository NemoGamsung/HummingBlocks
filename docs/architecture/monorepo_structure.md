# HummingBlocks 모노레포 폴더 구조 및 아키텍처 규칙

## 1. 전체 디렉토리 트리

```text
HummingBlocks/
├── .gitignore                        # 빌드 산출물, 시크릿, 로컬 전용 문서(docs/plans/, AI 가이드) 제외
├── README.md                         # 레포 진입점 요약
├── docs/
│   ├── architecture/                 # [Git 추적] 아키텍처·구조·인터페이스 스펙 문서
│   │   └── monorepo_structure.md     # (현재 문서)
│   ├── plans/                        # [Git 제외] 내부 기획·분석·학습 계획 문서 (로컬 전용)
│   └── AI_COLLABORATION_GUIDE.md     # [Git 제외] 개인 학습·AI 협업 작업 방식 가이드 (로컬 전용)
├── rust/                             # iOS/Android 100% 공용 Rust 코어 (Cargo Workspace)
│   ├── Cargo.toml                    # Workspace 루트 설정
│   └── crates/
│       ├── hb-dsl/                   # 블록 코딩 V3 인터프리터, 정적 진단기(ScoreDiagnoser), BlockBundler
│       ├── hb-dsp/                   # 순수 DSP 수학 커널 16종, ClickGridAligner, 파형 계산
│       ├── hb-audio/                 # symphonia 디코더, WAV I/O, Lock-free 5트랙 믹서, 오프라인 1-Pass 믹서, MP3/ID3
│       ├── hb-section/               # 커스텀 장르 섹션 파이프라인 [0]..[8] (분석·클러스터링·패키징·검증·캐시)
│       ├── hb-ai/                    # Android ORT, iOS CoreML C-ABI 브릿지 호출, YOLO 전후처리, Android 스레드 튜너
│       └── hb-ffi/                   # UniFFI(Swift/Kotlin 바인딩) + 실시간 오디오 C ABI(hb_audio_render)
├── ios/                              # iOS 네이티브 앱 (Xcode 프로젝트 / SwiftUI / AVFoundation / CoreML / Vision)
├── android/                          # Android 네이티브 앱 (Gradle 프로젝트 / Jetpack Compose / CameraX / Media3 / Oboe)
├── assets/                           # iOS/Android 공용 리소스 (l10n, 블록 SVG, 장르 JSON, 폰트, 기본 SFX)
├── scripts/                          # 크로스컴파일·UniFFI 바인딩 생성·XCFramework/JNI .so 패키징 스크립트
└── tests/
    └── golden/                       # 기존 Flutter/Python 구현과 100% 동등성을 검증할 골든 테스트 벡터
```

---

## 2. Rust 크레이트 의존성 그래프 & 설계 원칙

```mermaid
flowchart BT
    DSL["hb-dsl (순수 Rust · WASM 친화)"]
    DSP["hb-dsp (순수 Rust · WASM 친화)"]
    AUD["hb-audio (디코더 · 실시간/오프라인 믹서 · MP3)"]
    SEC["hb-section (섹션 파이프라인 0~8단계)"]
    AI["hb-ai (Android ORT · iOS CoreML 호출 · YOLO · 스레드 튜너)"]
    FFI["hb-ffi (UniFFI + C ABI)"]

    DSP --> AUD
    DSP --> SEC
    AUD --> SEC
    DSL --> AI
    DSP --> AI
    SEC --> AI
    DSL --> FFI
    DSP --> FFI
    AUD --> FFI
    SEC --> FFI
    AI --> FFI
```

### 핵심 경계 규칙
1. **순수성 유지 (`hb-dsl`, `hb-dsp`):**
   - OS 파일 시스템(`std::fs`), OS 스레드(`libc`), 플랫폼 API에 직접 의존하지 않습니다.
   - 바이트 슬라이스/메모리 버퍼 기반으로 작성하여 **초고속 단위 테스트(`cargo test`)** 와 **향후 웹(WASM) 확장**을 보장합니다.
2. **오디오 실시간 안전성 (`hb-audio`):**
   - `hb_audio_render()` 실시간 콜백 경로에서는 힙 할당(`malloc`), `Mutex`, 파일 I/O, `panic!`을 금지합니다.
   - 제어 스레드와는 wait-free SPSC 링버퍼(`rtrb`)로만 통신합니다.
3. **네이티브 브릿지 경계 (`hb-ffi`):**
   - 일반 비즈니스 로직·파이프라인·제어 API는 **`UniFFI`** 로 Swift/Kotlin 바인딩을 자동 생성합니다.
   - 초저지연 실시간 오디오 콜백 1개(`hb_audio_render`)만 raw **C ABI**로 노출합니다.
4. **MP3 인코더 라이선스 격리:**
   - `libmp3lame`(LGPL-2.0+)은 Rust 코어 정적 라이브러리(`.a`)에 합치지 않고, iOS 동적 `.xcframework` / Android `.so`로 분리 링크합니다.

---

## 3. 플랫폼 네이티브 폴더 책임 (`ios/`, `android/`)

| 영역 | `ios/` (Swift / SwiftUI) | `android/` (Kotlin / Compose + C++ Oboe) |
|---|---|---|
| **UI / 상태** | SwiftUI 화면 9개 플로우 + `@Observable` ViewModel | Jetpack Compose 화면 9개 플로우 + `StateFlow` ViewModel |
| **오디오 호스트** | `AVAudioSession` + `AVAudioEngine` + `AVAudioSourceNode` | `AudioManager`(AudioFocus) + `Oboe` 콜백 |
| **마이크 녹음** | `AVAudioEngine` input / `AVAudioRecorder` | `AudioRecord` / `Oboe` 입력 + `MediaRecorder` |
| **카메라 & QR** | `AVCaptureSession` + `Vision` (`VNDetectBarcodesRequest`) | `CameraX` + `ML Kit Barcode` |
| **영상 편집** | `AVMutableComposition` + `VideoToolbox` + `PHPhotoLibrary` | `Media3 Transformer` + `MediaStore` |
| **AI 네이티브** | `CoreMlStemBridge.swift` (`.mlmodelc` ANE/GPU) | `:detector` 별도 프로세스 `Service` (TFLite 격리) |
| **OS·스토리지** | `Bundle.main`, `GRDB`/`UserDefaults`, `BGProcessingTask`, `CoreMotion`, `CoreHaptics` | `Play Asset Delivery`, `Room`/`DataStore`, `ForegroundService`, `SensorManager`, `BoazMigration` |

---

## 4. Git 추적 정책

- **Git에 올라가는 파일:** `README.md`, `.gitignore`, `docs/architecture/**`, `rust/**`, `ios/**`, `android/**`, `assets/**`, `scripts/**`, `tests/**`
- **Git에 올라가지 않는 파일 (`.gitignore` 강제 제외):**
  - `docs/plans/` — 내부 아키텍처 검토·기획·학습 로드맵 문서
  - `docs/AI_COLLABORATION_GUIDE.md` — 개인 AI 협업/학습 규칙 문서
  - 빌드 산출물(`rust/target/`, `DerivedData/`, `build/`, `.gradle/`), 키스토어/환경변수(`.env*`, `*.jks`)
