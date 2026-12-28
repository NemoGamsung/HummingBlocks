#if DEBUG
import HummingBlocksCore
import SwiftUI

/// 카메라 위에 디버그 진입 버튼을 표시하고 시트가 닫힌 뒤 공용 콜백을 호출한다.
struct DebugBlockInjector: ViewModifier {
    let onBlocksRecognized: ([Block]) -> Void
    @State private var isPresented = false
    @State private var pendingBlocks: [Block]?

    /// [카메라 화면] 위에 [DEBUG 버튼]을 표시하고 시트 제출 결과를 보관한다.
    func body(content: Content) -> some View {
        content
            .overlay(alignment: .topTrailing) {
                Button("DEBUG") { isPresented = true }
                    .font(.caption.bold().monospaced())
                    .foregroundStyle(.white)
                    .padding(.horizontal, 12)
                    .frame(minHeight: 44)
                    .background(.black.opacity(0.65), in: Capsule())
                    .padding(.trailing, 12)
                    .accessibilityIdentifier("debug-block-injector")
            }
            .sheet(isPresented: $isPresented, onDismiss: deliverBlocks) {
                let sheet = DebugBlockInjectorSheet { blocks in
                    pendingBlocks = blocks
                    isPresented = false
                }
                if #available(iOS 16, *) {
                    sheet.presentationDetents([.medium, .large])
                } else {
                    sheet
                }
            }
    }

    /// 시트가 닫힌 뒤 제출한 블록을 한 번만 전달한다. 취소 시에는 카메라에 머문다.
    private func deliverBlocks() {
        guard let blocks = pendingBlocks else { return }
        pendingBlocks = nil
        onBlocksRecognized(blocks)
    }
}

struct DebugBlockInjectorSheet: View {
    private enum Tab: String, CaseIterable {
        case presets = "프리셋"
        case builder = "직접 조립"
        case ids = "ID 입력"
    }

    private struct Preset: Identifiable {
        let name: String
        let ids: [UInt8]
        var id: String { name }
    }

    private static let limit = 128
    private static let headers: [UInt8] = [48, 49, 50, 45, 46, 47]
    private static let bodies = Block.instruments + ["스타실행"]
    private static let plates = ["없음", "1", "2", "3", "4", "+", "-", "▶", "■"]
    private static let presets: [(String, [Preset])] = [
        ("정상", [
            Preset(name: "기초 2악기", ids: [48, 1, 29]),
            Preset(name: "기울기 조건 분기", ids: [49, 1, 45, 21, 46, 11, 47, 37]),
            Preset(name: "스타 저장 + 연산", ids: [50, 1, 29, 48, 53, 51, 54])
        ]),
        ("오류", [
            Preset(name: "E09 헤더 없음", ids: [1, 20]),
            Preset(name: "E16 if 없는 else", ids: [48, 19, 47, 29]),
            Preset(name: "E17 → W7 연속", ids: [49, 45])
        ]),
        ("경고", [
            Preset(name: "W3 초기화 전 연산", ids: [48, 6]),
            Preset(name: "W1 빈 판 악기", ids: [48, 18])
        ])
    ]

    let onSubmit: ([Block]) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var tab: Tab = .presets
    @State private var blocks: [Block] = []
    @State private var bodyIndex = 0
    @State private var plateIndex = 0
    @State private var idInput = ""
    @State private var useBundler = false

    var body: some View {
        NavigationView {
            // [탭 선택] + [선택된 탭] + [제출 버튼]
            VStack(spacing: 12) {
                Picker("블록 입력 방법", selection: $tab) {
                    ForEach(Tab.allCases, id: \.self) { Text($0.rawValue).tag($0) }
                }
                .pickerStyle(.segmented)
                .padding(.horizontal)

                switch tab {
                case .presets:
                    presets
                case .builder:
                    builder
                    submitButton(blocks)
                case .ids:
                    idEntry
                    submitButton(parsedIDs?.map(Block.init(id:)) ?? [])
                }
            }
            .padding(.vertical, 8)
            .navigationTitle("Debug 블록 주입")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("닫기") { dismiss() }
                }
            }
        }
        .navigationViewStyle(.stack)
    }

    private var presets: some View {
        List {
            ForEach(Self.presets.indices, id: \.self) { index in
                let (name, entries) = Self.presets[index]
                Section(name) {
                    ForEach(entries) { preset in
                        Button {
                            onSubmit(preset.ids.map(Block.init(id:)))
                        } label: {
                            // [프리셋 이름] + [블록 순서]
                            VStack(alignment: .leading, spacing: 4) {
                                Text(preset.name).font(.body.bold())
                                Text(preset.ids.map { Block(id: $0).label }.joined(separator: " → "))
                                    .font(.footnote)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
        }
        .listStyle(.insetGrouped)
    }

    private var builder: some View {
        Form {
            Section("현재 악보 · \(blocks.count)개") {
                if blocks.isEmpty {
                    Text("팔레트에서 블록을 추가하세요.").foregroundStyle(.secondary)
                } else {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 88))], alignment: .leading) {
                        ForEach(blocks.indices, id: \.self) { index in
                            let block = blocks[index]
                            Button {
                                blocks.remove(at: index)
                            } label: {
                                Label(block.label, systemImage: "xmark")
                                    .font(.caption)
                            }
                            .buttonStyle(.bordered)
                            .accessibilityLabel("\(index + 1)번 \(block.label) 삭제")
                        }
                    }
                    Button("전체 비우기", role: .destructive) { blocks.removeAll() }
                }
            }

            Section("헤더 · 조건") {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 72))], alignment: .leading) {
                    ForEach(Self.headers, id: \.self) { id in
                        Button(Block(id: id).label) { blocks.append(Block(id: id)) }
                            .buttonStyle(.bordered)
                            .disabled(blocks.count >= Self.limit)
                    }
                }
            }

            Section("몸통 · 칩") {
                Picker("몸통", selection: $bodyIndex) {
                    ForEach(Self.bodies.indices, id: \.self) { Text(Self.bodies[$0]).tag($0) }
                }
                Picker("칩", selection: $plateIndex) {
                    ForEach(Self.plates.indices, id: \.self) { Text(Self.plates[$0]).tag($0) }
                }
                Button("블록 추가", action: appendSelectedBody)
                    .disabled(blocks.count >= Self.limit)
            }
        }
    }

    private var idEntry: some View {
        Form {
            Section("블록 ID") {
                TextField("48, 1, 29, 49, 45, 20", text: $idInput)
                    .keyboardType(.numbersAndPunctuation)
                    .accessibilityIdentifier("debug-block-ids")
                if let parsedIDs {
                    Text(parsedIDs.map { Block(id: $0).label }.joined(separator: " → "))
                        .font(.footnote)
                } else if !idInput.isEmpty {
                    Text("0~59 사이의 ID를 쉼표로 구분해 최대 \(Self.limit)개 입력하세요.")
                        .font(.footnote)
                        .foregroundStyle(.red)
                }
            }
            Toggle("번들러까지 통과", isOn: $useBundler)
        }
    }

    private var parsedIDs: [UInt8]? {
        let parts = idInput.split(separator: ",", omittingEmptySubsequences: false)
        guard !parts.isEmpty, parts.count <= Self.limit else { return nil }
        let ids = parts.compactMap { UInt8($0.trimmingCharacters(in: .whitespacesAndNewlines)) }
        guard ids.count == parts.count, ids.allSatisfy({ $0 < 60 }) else { return nil }
        return ids
    }

    /// 빌더와 ID 탭에서 유효한 악보를 제출한다. ID 탭의 토글이 켜져 있으면 공용 번들러를 먼저 호출한다.
    private func submitButton(_ blocks: [Block]) -> some View {
        Button("이 악보로 진행") {
            if tab == .ids && useBundler {
                let detections = blocks.enumerated().map { index, block in
                    ScoreDetection(
                        blockId: block.id, cx: 50, cy: 20 + Double(index) * 40,
                        width: 100, height: 40, confidence: 1
                    )
                }
                onSubmit(bundleScore(input: detections).map(Block.init(id:)))
            } else {
                onSubmit(blocks)
            }
        }
        .buttonStyle(.borderedProminent)
        .disabled(blocks.isEmpty)
        .padding(.bottom, 8)
    }

    /// '블록 추가' 버튼에서 선택한 몸통과 칩을 합친 ID를 현재 악보에 추가한다.
    private func appendSelectedBody() {
        let id: Int
        if bodyIndex == Self.bodies.count - 1 {
            id = [55, 56, 57, 58, 59, 51, 52, 53, 54][plateIndex]
        } else {
            let offset = bodyIndex == 0 && plateIndex >= 7 ? 15 - plateIndex : plateIndex
            id = bodyIndex * 9 + offset
        }
        blocks.append(Block(id: UInt8(id)))
    }
}
#endif
