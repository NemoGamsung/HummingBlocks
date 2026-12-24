//
//  HummingBlocksApp.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/12/26.
//

import SwiftUI

/// HummingBlocks iOS 앱 진입점. 최상위 루트 뷰(`RootView`)를 윈도우에 올린다.
@main
struct HummingBlocksApp: App {
    var body: some Scene {
        WindowGroup {
            RootView() // 스플래시 → 홈 → 장르 선택 → 블록 촬영 전체 흐름 관리
        }
    }
}
