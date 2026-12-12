<!--
PR 제목 = squash merge 후 develop에 남는 커밋 메시지입니다.
  형식: <type>(<scope>): <요약>
  예시: feat(dsp): ClickGridAligner 비트 정렬 커널 구현
        fix(audio): 실시간 콜백 내 버퍼 언더런 수정
        chore(scripts): UniFFI 바인딩 생성 스크립트 추가
        feat(ffi)!: hb_audio_render 시그니처 변경
릴리스 PR(develop → main)은 아래 본문을 지우고 하단 "릴리스 PR" 섹션만 채웁니다.
자세한 규칙: docs/CONTRIBUTION_GUIDE.md
-->

## 🔗 관련 이슈
<!-- 머지 시 이슈가 자동으로 닫힙니다. 이슈가 없으면 아래 줄을 지워주세요. -->
Closes #

## 📍 배경 / 기존 상황
<!-- 왜 이 작업이 필요했는지, 기존에 어떤 문제나 제약이 있었는지 간단히 적어주세요. -->

## ✨ 변경 사항
<!-- 이 PR에서 무엇을 바꿨는지 핵심만 정리해주세요. -->
- 
- 

## 📦 변경 영역
- [ ] `rust/`
- [ ] `ios/`
- [ ] `android/`
- [ ] `assets/`
- [ ] `scripts/`
- [ ] `tests/`
- [ ] `docs/` / `.github/`

## 📸 스크린샷 / 동작 영상 (UI 변경 시)
<!-- UI 변경이 없으면 이 섹션은 비워두거나 지워도 됩니다. -->

| Before | After |
|---|---|
|  |  |

## ✅ 로컬 검증 체크리스트
<!-- GitHub Actions CI 대신 로컬에서 직접 검증합니다. 해당 영역만 체크하세요. -->
- [ ] PR 제목이 Conventional Commits 규칙을 따름 (`<type>(<scope>): <요약>`)
- [ ] `rust/`: `cargo fmt --check`, `cargo clippy`, `cargo test` 통과 (실시간 오디오 경로는 무할당·무락 확인)
- [ ] `ios/` / `android/`: 대상 플랫폼 빌드 및 실제 동작 확인
- [ ] `tests/golden/`: 골든 테스트 회귀 확인
- [ ] 시크릿·키스토어·로컬 전용 문서(`docs/plans/`, `docs/AI_COLLABORATION_GUIDE.md`) 미포함 확인
- [ ] 머지 전 diff를 처음부터 끝까지 직접 확인함

## 👀 리뷰어 / 메모 (선택)
<!-- 중점적으로 볼 부분, 고민한 대안, 알려진 한계, 후속 작업 등 -->
- 

---

<!--
## 🚀 릴리스 PR (develop → main 전용)
제목: release: vX.Y.Z (또는 release: YYYY-MM-DD)

### 포함된 변경
(GitHub Release "Generate release notes" 결과를 붙여도 됩니다.)

### 릴리스 전 확인
- [ ] `rust/` 전체 `cargo test` 및 골든 테스트 통과
- [ ] iOS 실기기 / 시뮬레이터 주요 플로우 동작 확인
- [ ] Android 실기기 / 에뮬레이터 주요 플로우 동작 확인
- [ ] 버전 번호 / 번들 ID / 서명 설정 확인
-->
