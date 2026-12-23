//
//  GenrePreviewPlayer.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/22/26.
//

import AVFoundation

/// 장르 선택에서 미리듣기 한 곡을 재생한다. 장르를 바꿔도 플레이어는 재사용한다.
@MainActor
final class GenrePreviewPlayer {
    private let player = AVPlayer()
    // 재생 정책 설정과 세션 활성화는 서로 다른 상태다.
    private var isSessionConfigured = false
    private var isSessionActive = false
    private var requestID = 0
    private var sessionTask: Task<Void, Never>?

    private func configureSessionIfNeeded() throws {
        guard !isSessionConfigured else { return }

        let session = AVAudioSession.sharedInstance()
        // 기기가 무음 모드여도 미리듣기 소리를 출력한다.
        try session.setCategory(.playback)
        isSessionConfigured = true
    }

    private func enqueuePreview(_ genreID: String?) {
        player.pause()
        // 빠르게 여러 장르를 넘기면 마지막 요청만 재생한다.
        requestID += 1
        let id = requestID
        let previousTask = sessionTask

        sessionTask = Task {
            // 이전 세션 전환이 끝난 뒤 다음 요청을 처리한다.
            await previousTask?.value
            guard requestID == id else { return }
            await applyPreview(genreID: genreID, requestID: id)
        }
    }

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
            forResource: "\(genreID)-preview", withExtension: "mp3"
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

    func play(genreID: String) {
        enqueuePreview(genreID)
    }

    func stop() {
        enqueuePreview(nil)
    }

    private enum SessionError: Error {
        case stateChangeFailed
    }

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
    private let sessionQueue = DispatchQueue(label: "com.hummingblocks.preview-session")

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
