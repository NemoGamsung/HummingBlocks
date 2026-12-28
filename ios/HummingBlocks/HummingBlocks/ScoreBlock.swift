/// Swift 화면에서 사용하는 Rust 블록 ID 한 개.
struct Block: Hashable {
    let id: UInt8

    static let instruments = ["드럼", "트럼펫", "기타", "피아노", "베이스"]
    static let controls = ["←", "→", "Else", "시작", "반복", "스타저장"]

    var label: String {
        switch id {
        case 0...44:
            let instrument = Int(id / 9)
            let plates = instrument == 0
                ? ["", "1", "2", "3", "4", "+", "-", "■", "▶"]
                : ["", "1", "2", "3", "4", "+", "-", "▶", "■"]
            return Self.instruments[instrument] + plates[Int(id % 9)]
        case 45...50:
            return Self.controls[Int(id - 45)]
        case 51...59:
            return "스타" + ["+", "-", "▶", "■", "실행", "1", "2", "3", "4"][Int(id - 51)]
        default:
            return String(id)
        }
    }
}
