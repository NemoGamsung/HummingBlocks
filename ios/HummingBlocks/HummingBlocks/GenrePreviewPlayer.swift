//
//  GenrePreviewPlayer.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/22/26.
//

import AVFoundation

/// 장르 선택 화면에서 미리듣기 한 곡을 재생·정지한다. 장르를 바꿔도 플레이어 인스턴스는 재사용한다.
/// - 연결: `GenreSelectionView`가 `@State`로 보유하며 진입·장르 변경·화면 이탈·촬영 진입 시 호출한다.
@MainActor
final class GenrePreviewPlayer {
    private let player = AVPlayer()                // 실제 MP3 재생을 담당하는 오디오 플레이어
    // 재생 정책 설정과 세션 활성화는 서로 다른 상태다.
    private var isSessionConfigured = false        // 오디오 카테고리(.playback) 설정 완료 여부
    private var isSessionActive = false            // 현재 오디오 세션 활성화 여부
    private var requestID = 0                      // 최신 재생/정지 요청만 반영하기 위한 일련번호
    private var sessionTask: Task<Void, Never>?    // 직전 비동기 세션 전환 작업(순차 실행용)

    /// 오디오 세션의 재생 카테고리를 최초 1회 설정한다.
    /// - 저장/변경: 성공 시 `isSessionConfigured = true`
    /// - 연결/호출: `applyPreview`에서 실제 재생 직전 호출
    private func configureSessionIfNeeded() throws {
        guard !isSessionConfigured else { return }

        let session = AVAudioSession.sharedInstance()
        // 기기가 무음 모드여도 미리듣기 소리를 출력한다.
        try session.setCategory(.playback) // 무음 스위치 무시하고 소리 출력
        isSessionConfigured = true
    }

    /// 재생(genreID 전달) 또는 정지(nil) 요청을 직렬 큐처럼 순서대로 예약한다.
    /// - 저장/변경: `requestID` 증가, `sessionTask`에 새 작업 저장
    /// - 연결/호출: `play(genreID:)`와 `stop()`의 공통 진입점
    private func enqueuePreview(_ genreID: String?) {
        player.pause() // 새 요청이 오면 이전 소리부터 즉시 멈춤
        // 빠르게 여러 장르를 넘기면 마지막 요청만 재생한다.
        requestID += 1
        let id = requestID
        let previousTask = sessionTask

        sessionTask = Task {
            // 이전 세션 전환이 끝난 뒤 다음 요청을 처리한다.
            await previousTask?.value
            guard requestID == id else { return } // 대기 중 더 최신 요청이 오면 폐기
            await applyPreview(genreID: genreID, requestID: id)
        }
    }

    /// 예약된 미리듣기 재생 또는 세션 해제를 실제로 수행한다.
    /// - 저장/변경: `isSessionActive` 갱신, `player`의 현재 재생 항목 교체
    /// - 연결/호출: `enqueuePreview`의 `Task` 내부에서 호출
    private func applyPreview(genreID: String?, requestID: Int) async {
        guard let genreID else {
            // 정지 요청은 재생 항목을 비운 뒤 세션을 해제한다.
            player.replaceCurrentItem(with: nil)
            guard isSessionActive else { return }
            do {
                try await setSessionActive(false)
                isSessionActive = false
            } catch {
                print("미리듣기 세션 해제 실패: \(error)")
            }
            return
        }

        guard let url = Bundle.main.url(
            forResource: "\(genreID)-preview", withExtension: "mp3" // 번들 내 "<장르ID>-preview.mp3" 검색
        ) else {
            player.replaceCurrentItem(with: nil)
            return
        }

        do {
            try configureSessionIfNeeded()
            if !isSessionActive {
                try await setSessionActive(true)
                // 이후 요청이 곧바로 세션을 해제할 수도 있으므로 성공 상태를 먼저 기록한다.
                isSessionActive = true
            }

            // 활성화를 기다리는 동안 장르가 바뀌거나 화면을 떠났으면 재생을 건너뛴다.
            guard self.requestID == requestID else { return }

            player.replaceCurrentItem(with: AVPlayerItem(url: url))
            player.play()
        } catch {
            print("장르 미리듣기 재생 실패 (\(genreID)): \(error)")
        }
    }

    /// 지정한 장르의 미리듣기 MP3를 재생한다.
    /// - 연결/호출: `GenreSelectionView`의 `.onAppear`, `.onChange(of: genre.id)`에서 호출
    func play(genreID: String) {
        enqueuePreview(genreID)
    }

    /// 재생 중인 미리듣기를 멈추고 오디오 세션을 해제한다.
    /// - 연결/호출: `GenreSelectionView`의 `handleBlockCameraTap`, `.onDisappear`, 앱 비활성 시 호출
    func stop() {
        enqueuePreview(nil)
    }

    private enum SessionError: Error {
        case stateChangeFailed // iOS 27+ 비동기 activate/deactivate가 false를 반환한 경우
    }

    /// OS 버전에 맞는 방식으로 `AVAudioSession`을 활성화하거나 해제한다.
    /// - 연결/호출: `applyPreview`에서 재생 시작/정지 시 호출
    private func setSessionActive(_ active: Bool) async throws {
        if #available(iOS 27.0, *) {
            let session = AVAudioSession.sharedInstance()
            let changed = active
            ? try await session.activate()
            : try await session.deactivate()
            guard changed else { throw SessionError.stateChangeFailed }
        } else {
            try await setLegacySessionActive(active)
        }
    }

    // iOS 15.6부터 27 이전까지는 동기 세션 전환을 메인 스레드 밖에서 실행한다.
    private let sessionQueue = DispatchQueue(label: "com.hummingblocks.preview-session") // 블로킹 setActive 전용 직렬 큐

    /// iOS 27 미만에서 동기 `setActive(_:)`를 전용 큐에서 비동기 브릿지로 실행한다.
    /// - 연결/호출: `setSessionActive(_:)`의 하위 버전 분기에서 호출
    private func setLegacySessionActive(_ active: Bool) async throws {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            sessionQueue.async {
                continuation.resume(with: Result {
                    try AVAudioSession.sharedInstance().setActive(active)
                })
            }
        }
    }
}
