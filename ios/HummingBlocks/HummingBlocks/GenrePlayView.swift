import CoreMotion
import HummingBlocksCore
import SwiftUI

/// 공용 진단 결과를 검토한 뒤 선택한 악보를 Rust 러너에 전달한다.
struct GenrePlayView: View {
    let blocks: [Block]
    let onBackToCamera: () -> Void

    @Environment(\.scenePhase) private var scenePhase
    @State private var score: [ScoreStage] = []
    @State private var reviewing = false
    @State private var playingBlocks: [UInt8] = []
    @State private var playing = false
    @State private var measure: ScoreMeasure?
    @State private var measureNumber = 0
    @State private var motion = CMMotionManager()
    #if DEBUG
    @State private var forcedDirection: ScoreDirection?
    #endif

    var body: some View {
        // [상단 메뉴] + [연주 상태와 악기] + [재생 버튼] + [디버그 틸트 바]
        VStack(spacing: 24) {
            // [다시 촬영] + [악보 열기]
            HStack {
                Button("다시 촬영", action: onBackToCamera)
                Spacer()
                Button("악보 보기") {
                    playing = false
                    reviewing = true
                }
                .disabled(score.isEmpty)
            }
            Spacer()
            Text(measureNumber == 0 ? "연주 준비" : "\(measureNumber)마디")
                .font(.title.bold())
                .accessibilityIdentifier("score-measure-number")
            if let measure {
                if measure.star {
                    Label("스타 실행", systemImage: "star.fill")
                }
                ForEach(Block.instruments.indices, id: \.self) { index in
                    if let level = measure.levels[index] {
                        Text("\(Block.instruments[index]) \(level)")
                            .font(.headline)
                    }
                }
            }
            Spacer()
            Button(playing ? "정지" : "연주") { playing.toggle() }
                .buttonStyle(.borderedProminent)
                .disabled(playingBlocks.isEmpty)
            #if DEBUG
            tiltBar
            #endif
        }
        .padding(20)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(uiColor: .systemBackground))
        .task {
            score = inspectScore(blockIds: Data(blocks.map(\.id)))
            reviewing = !score.isEmpty
        }
        .sheet(isPresented: $reviewing) {
            if !score.isEmpty {
                ScoreReview(stages: score) { ids in
                    playingBlocks = ids
                    reviewing = false
                    playing = true
                }
            }
        }
        .task(id: playing) {
            if playing {
                await playScore()
            }
        }
        .onChange(of: scenePhase) { phase in
            if phase != .active { playing = false }
        }
    }

    /// 연주 버튼으로 시작할 때 새 러너를 만들고, 화면이 사라지거나 정지하면 모션 갱신도 종료한다.
    private func playScore() async {
        measureNumber = 0
        measure = nil
        if motion.isDeviceMotionAvailable { motion.startDeviceMotionUpdates() }
        defer { motion.stopDeviceMotionUpdates() }

        let runner = ScoreRunner(blockIds: Data(playingBlocks))
        var direction: ScoreDirection?
        while !Task.isCancelled, let measures = runner.pull(direction: direction) {
            direction = nil
            if measures.isEmpty {
                direction = currentDirection
                await Task.yield()
            }
            for next in measures {
                guard !Task.isCancelled else { return }
                measure = next
                measureNumber += 1
                do {
                    try await Task.sleep(nanoseconds: 650_000_000)
                } catch {
                    return
                }
            }
        }
        if !Task.isCancelled { playing = false }
    }

    private var currentDirection: ScoreDirection {
        #if DEBUG
        if let forcedDirection { return forcedDirection }
        #endif
        let x = motion.deviceMotion?.gravity.x ?? 0
        if x < -0.2 { return .left }
        if x > 0.2 { return .right }
        return .center
    }

    #if DEBUG
    private var tiltBar: some View {
        // [왼쪽 틸트] + [중앙 입력] + [오른쪽 틸트]
        HStack {
            tiltButton("← 왼쪽", direction: .left)
            tiltButton("● 중앙", direction: .center)
            tiltButton("→ 오른쪽", direction: .right)
        }
        .buttonStyle(.bordered)
        .accessibilityIdentifier("debug-tilt-bar")
    }

    /// 버튼을 탭하면 다음 조건 분기에서 사용할 틸트 방향을 고정한다.
    private func tiltButton(_ label: String, direction: ScoreDirection) -> some View {
        Button(label) { forcedDirection = direction }
            .tint(forcedDirection == direction ? .accentColor : .secondary)
    }
    #endif
}

private struct ScoreReview: View {
    let stages: [ScoreStage]
    let onPlay: ([UInt8]) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var index = 0

    private var stage: ScoreStage { stages[index] }

    var body: some View {
        NavigationView {
            List {
                if !stage.codes.isEmpty {
                    Section(stage.playable ? "경고" : "오류") {
                        ForEach(stage.codes, id: \.self) { code in
                            Text("\(code) · \(Self.messages[code] ?? "")")
                        }
                    }
                }
                Section("블록") {
                    ForEach(stage.lines, id: \.id) { line in
                        // [블록 이름 또는 빈 자리] + [교정 상태]
                        HStack {
                            Text(Block(id: line.blockId).label)
                                .opacity(line.placeholder ? 0.45 : 1)
                            Spacer()
                            if line.showBadge && line.mark != .plain {
                                Image(systemName: line.mark == .fixed ? "checkmark.circle" : "exclamationmark.circle")
                                    .foregroundStyle(markColor(line.mark))
                            }
                        }
                        .listRowBackground(markColor(line.mark).opacity(0.10))
                        .accessibilityHint(line.placeholder ? "자동 교정으로 삽입할 자리" : "")
                    }
                }
            }
            .navigationTitle("코딩 악보")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("닫기") { dismiss() }
                }
            }
            .safeAreaInset(edge: .bottom) {
                // [교정/경고 전환] + [연주]
                HStack {
                    if index + 1 < stages.count {
                        Button(stage.codes.isEmpty ? "경고 보기" : "교정 적용") { index += 1 }
                            .buttonStyle(.borderedProminent)
                    }
                    if stage.playable {
                        Button("이 악보로 연주", action: playCurrentStage)
                            .buttonStyle(.bordered)
                    }
                }
                .padding()
                .frame(maxWidth: .infinity)
                .background(.regularMaterial)
            }
        }
        .navigationViewStyle(.stack)
    }

    /// 현재 보이는 악보의 실제 블록만 연주 콜백으로 보낸다. 교정 예정인 빈 자리는 제외한다.
    private func playCurrentStage() {
        onPlay(stage.lines.filter { !$0.placeholder }.map(\.blockId))
    }

    /// 악보 줄의 진단 상태를 리스트 강조색에 연결한다.
    private func markColor(_ mark: ScoreMark) -> Color {
        switch mark {
        case .plain: .clear
        case .error: .red
        case .warning: .orange
        case .fixed: .green
        }
    }

    private static let messages = [
        "E06": "스타 저장이 여러 개예요.",
        "E07": "시작이 여러 개예요.",
        "E08": "반복이 여러 개예요.",
        "E09": "시작 또는 반복 블록이 필요해요.",
        "E10": "왼쪽 조건이 여러 개예요.",
        "E11": "오른쪽 조건이 여러 개예요.",
        "E12": "Else가 여러 개예요.",
        "E14": "스타 저장에는 연산 칩을 쓸 수 없어요.",
        "E16": "Else 앞에 왼쪽 또는 오른쪽 조건이 필요해요.",
        "E17": "연주할 악기 또는 스타 실행 블록이 필요해요.",
        "E18b": "스타 저장에는 악기 블록만 들어갈 수 있어요.",
        "E19b": "스타 실행 전에 스타 저장이 필요해요.",
        "W1": "악기에 숫자 칩이 없어요.",
        "W2": "저장한 스타를 실행하는 블록이 없어요.",
        "W3": "연산 전에 악기 레벨을 정해 주세요.",
        "W4": "스타 저장에 악기가 없어요.",
        "W5": "시작 블록 아래가 비어 있어요.",
        "W6": "반복 블록 아래가 비어 있어요.",
        "W7": "조건 블록 아래가 비어 있어요."
    ]
}
