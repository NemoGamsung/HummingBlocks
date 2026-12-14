//
//  RootView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/14/26.
//

import SwiftUI

/// 앱의 첫 뷰. 스플래시를 보여 준 뒤 홈으로 전환한다.
struct RootView: View {
    @State private var showHome = false
    @Namespace private var ns

    var body: some View {
        ZStack {
            // 전환 중 뒤의 흰색이 비치지 않게 바탕을 전환 대상 밖에 둔다
            Color("BrandBlue").ignoresSafeArea()
            if showHome {
                HomeView(ns: ns)
            } else {
                SplashView(ns: ns)
            }
        }
        .task {
            try? await Task.sleep(for: .seconds(1.5))
            withAnimation(.easeInOut(duration: 0.4)) {
                showHome = true
            }
        }
    }
}

#Preview {
    RootView()
}
