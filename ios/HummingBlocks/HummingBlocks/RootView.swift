//
//  RootView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/14/26.
//

import SwiftUI

/// 앱의 진입 흐름. 스플래시, 홈, 장르 선택을 차례로 표시한다.
struct RootView: View {
    @State private var showHome = false
    @State private var showGenreSelection = false
    @Namespace private var ns

    var body: some View {
        GeometryReader { proxy in
            // 360×740 캔버스 기준 배율. 너비는 500까지만 반영한다
            let s = min(min(proxy.size.width, 500) / 360, proxy.size.height / 740)

            ZStack {
                // 전환 중 뒤의 흰색이 비치지 않게 바탕을 전환 대상 밖에 둔다
                Color("BrandBlue").ignoresSafeArea()
                // 시작하기를 누르면 홈을 장르 선택으로 교체한다. 이후 앱의 메인 화면이다.
                if showGenreSelection {
                    GenreSelectionView()
                } else if showHome {
                    HomeView(ns: ns) {
                        showGenreSelection = true
                    }
                } else {
                    SplashView(ns: ns)
                }
            }
            .environment(\.designScale, s)
            .task {
                do {
                    try await Task.sleep(nanoseconds: 1_500_000_000)
                } catch {
                    // 화면이 사라져 대기가 취소되면 홈 전환도 건너뛴다.
                    return
                }
                withAnimation(.easeInOut(duration: 0.4)) {
                    showHome = true
                }
            }
        }
    }
}

#Preview {
    RootView()
}
