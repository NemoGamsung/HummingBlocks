# 기여 가이드 (Contribution Guide)

HummingBlocks 모노레포(Rust · iOS · Android)의 이슈 · 브랜치 · 커밋 · PR · 릴리스 규칙을 정의합니다.

> **비용 및 검증 원칙:** 향후 Private 전환 시 GitHub Actions 과금을 피하기 위해 **GitHub Actions CI를 두지 않습니다 (0개).** 빌드·린트·테스트는 모두 **로컬에서 직접 실행**한 뒤 PR 체크리스트로 확인합니다.

**목차**

1. [작업 흐름 한눈에](#1-작업-흐름-한눈에)
2. [이슈 규칙](#2-이슈-규칙)
3. [브랜치 규칙](#3-브랜치-규칙)
4. [커밋 메시지 & PR 제목 규칙](#4-커밋-메시지--pr-제목-규칙)
5. [PR 및 머지 규칙](#5-pr-및-머지-규칙)
6. [릴리스 & 핫픽스](#6-릴리스--핫픽스)
7. [라벨 관리](#7-라벨-관리)

---

## 1. 작업 흐름 한눈에

```text
(선택) 이슈 생성 (Bug / Feature / Task)
   │
   ▼
develop 에서 작업 브랜치 분기 ──── feature/12-audio-mixer
   │
   ▼
작업 + 로컬 검증 (cargo test / iOS / Android 빌드 확인)
   │
   ▼
develop 으로 PR 생성 (제목 = Conventional Commits, 본문에 Closes #12)
   │
   ▼
작성자(또는 리뷰어 확인 후) Squash merge → 이슈 자동 닫힘 → 브랜치 삭제
```

- `develop`이 **기본 브랜치**이자 개발 통합 브랜치입니다.
- `main`은 **릴리스(배포) 전용**입니다. `develop` → `main` 머지는 릴리스 시점에만 수행합니다.
- 혼자 또는 소수 인원으로 빠르게 작업할 수 있도록 `develop` 머지 시 리뷰 승인은 필수로 두지 않습니다(0명 허용).

---

## 2. 이슈 규칙

### 이슈 타입 (3종)

GitHub 조직(`NemoGamsung`)의 Issue Type을 사용합니다.

| 타입 | 용도 | 기본 라벨 |
|---|---|---|
| `Bug` | 기대와 다르게 동작하는 문제 | `bug` |
| `Feature` | 새 기능 · 기능 개선 | `feature` |
| `Task` | 리팩토링, 문서, 테스트, 빌드/환경 설정 등 | `task` |

### 작성 규칙

- 이슈는 **선택**이지만, 기능 단위 작업이나 버그 추적에는 가급적 이슈를 먼저 생성합니다.
- 이슈 템플릿(`.github/ISSUE_TEMPLATE/`)을 사용합니다 (빈 이슈 비활성화).
- 버그 이슈에는 **재현 단계, 의심 영역, 심각도, 플랫폼/기기/OS 버전**을 반드시 포함합니다.
- 제목은 결과가 아니라 문제/목표가 드러나게 씁니다.
  - 좋음: `[Bug] 스테이지 10 진입 시 배경음이 재생되지 않음`
  - 나쁨: `[Bug] 오디오 버그`

---

## 3. 브랜치 규칙

### 기본 브랜치

| 브랜치 | 역할 | 머지 방식 |
|---|---|---|
| `develop` | **기본 브랜치** · 개발 통합 | 작업 브랜치에서 **Squash merge** |
| `main` | 릴리스(배포) 버전 | `develop` 또는 `hotfix/*`에서 **Merge commit** |

### 작업 브랜치 네이밍

```text
<헤드>/<이슈번호>-<짧은-설명>
```

이슈 없이 진행하는 소규모 작업은 이슈 번호를 생략할 수 있습니다: `<헤드>/<짧은-설명>`

| 헤드 | 용도 | 예시 |
|---|---|---|
| `feature/` | 새 기능 · 기능 개선 | `feature/12-lock-free-mixer` |
| `fix/` | 버그 수정 (`develop` 기준) | `fix/34-audio-underrun` |
| `hotfix/` | 배포본 긴급 수정 (**`main`에서 분기**) | `hotfix/56-crash-on-launch` |
| `task/` | 리팩토링, 테스트, 빌드, 설정 | `task/78-uniffi-build-script` |
| `docs/` | 문서 작업 | `docs/contribution-guide` |

### 규칙

- **소문자 + 하이픈(`-`)만** 사용합니다. 언더스코어 · 공백 · 한글 금지.
- 설명은 2~4단어로 짧게 씁니다.
- 머지 완료된 작업 브랜치는 삭제하고, 다음 작업은 최신 `develop`에서 새 브랜치로 시작합니다.

---

## 4. 커밋 메시지 & PR 제목 규칙

`develop`에는 **Squash merge**만 사용하므로 **PR 제목이 곧 `develop`에 남는 커밋 메시지**가 됩니다. 작업 브랜치 내부 커밋은 자유롭게 작성해도 되지만, PR 제목(및 직접 커밋 시 메시지)은 아래 Conventional Commits 형식을 따릅니다.

### 형식

```text
<type>(<scope>): <제목>          ← 50자 이내, 명령형, 타입은 소문자

<본문>                            ← 왜 변경했는지 (선택, 72자 줄바꿈, '~함' 개조식)

<푸터>                            ← Closes #이슈번호 등 (선택)
```

- 하위 호환이 깨지는 변경(FFI 시그니처 변경, 파일 포맷 변경 등)은 `feat(ffi)!:` 처럼 `!`를 붙입니다.
- 제목은 한글로 작성해도 되며 **명령형**으로 씁니다 ("추가했음" ✗ → "추가" ✓).
- 본문은 **'~함' 개조식**으로 끝냅니다.
- **공동 작성자 표기를 금지합니다.** `Co-Authored-By:` 등 git author 외의 작성자·AI 도구 서명을 넣지 않습니다.

### `type` 목록

| 타입 | 용도 |
|---|---|
| `feat` | 새 기능 |
| `fix` | 버그 수정 |
| `refactor` | 동작 변화 없는 구조 개선 |
| `docs` | 문서 |
| `test` | 테스트 |
| `chore` | 빌드 · 설정 · 의존성 |
| `style` | 포맷팅 (로직 변화 없음) |
| `perf` | 성능 개선 |
| `revert` | 이전 커밋 되돌리기 |
| `release` | `develop → main` 릴리스 PR 전용 |

### `scope` 목록 (선택)

영역이 분명할 때만 붙입니다.

- **Rust 코어**: `rust` 또는 크레이트명(`dsl`, `dsp`, `audio`, `section`, `ai`, `ffi`)
- **네이티브 앱**: `ios`, `android`
- **공용/기타**: `assets`, `scripts`, `tests`, `docs`, `repo`, `deps`

### 커밋 템플릿 설정 (최초 1회)

```bash
git config commit.template .gitmessage
```

---

## 5. PR 및 머지 규칙

### PR 작성 규칙

- 본문은 [.github/pull_request_template.md](../.github/pull_request_template.md)를 따릅니다.
- 관련 이슈가 있으면 본문에 `Closes #이슈번호`를 적습니다.
- PR에는 종류 라벨(`feature`/`bug`/`task`/`docs`)과 영역 라벨(`area:*`)을 직접 달아 둡니다 (GitHub Release 자동 노트에 사용됨).
- UI 변경이 있으면 Before / After 스크린샷을 첨부합니다.
- PR은 가급적 작게 유지합니다.

### 머지 전 로컬 검증

GitHub Actions 대신 머지 전에 변경한 영역을 로컬에서 직접 검증합니다.

- **`rust/` 변경 시**:
  ```bash
  cd rust
  cargo fmt --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```
- **`ios/` 변경 시**: Xcode 빌드 및 시뮬레이터/실기기 동작 확인
- **`android/` 변경 시**: `./gradlew testDebugUnitTest` 및 에뮬레이터/실기기 동작 확인
- **공통**: `.gitignore` 대상인 시크릿·키스토어·로컬 전용 문서(`docs/plans/`, `docs/AI_COLLABORATION_GUIDE.md`)가 포함되지 않았는지 확인

### 대상 브랜치별 머지 조건

| 항목 | → `develop` | → `main` |
|---|---|---|
| 허용 머지 방식 | **Squash merge** | **Merge commit** |
| 리뷰 승인 | 0명 (선택) | 0명 (선택) |
| 머지 후 브랜치 삭제 | ✅ | `hotfix/*`만 삭제 (`develop` 유지) |

---

## 6. 릴리스 & 핫픽스

### 릴리스 (`develop` → `main`)

1. `develop` → `main` PR을 생성합니다. 제목은 `release: vX.Y.Z` (또는 `release: YYYY-MM-DD`), 라벨은 `release`.
2. PR 템플릿 하단의 "릴리스 PR" 체크리스트를 확인합니다.
3. **Create a merge commit**으로 머지합니다.
4. GitHub Release에서 태그(`vX.Y.Z`)를 생성하고 **"Generate release notes"**를 누르면 [.github/release.yml](../.github/release.yml) 기준으로 자동 분류됩니다.

### 핫픽스 (배포본 긴급 수정)

```text
main ──● hotfix/56-crash-on-launch ──PR(Merge)──▶ main ──back-merge PR(Merge)──▶ develop
```

1. `main`에서 `hotfix/<이슈번호>-<짧은-설명>` 브랜치를 생성합니다.
2. `main`으로 PR을 열고 (`bug`, `hotfix` 라벨), **Merge commit**으로 머지합니다.
3. 즉시 `main` → `develop` **back-merge PR** (`back-merge` 라벨)을 열어 **Merge commit**으로 머지합니다. 빠뜨리면 다음 릴리스에서 수정이 덮어써질 수 있습니다.

---

## 7. 라벨 관리

라벨 전체 목록은 [.github/labels.yml](../.github/labels.yml)에 정리되어 있습니다. 라벨을 추가하거나 바꿀 때는 `labels.yml`을 갱신하고 GitHub UI 또는 `gh label` CLI로 반영합니다.
