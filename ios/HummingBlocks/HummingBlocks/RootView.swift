//
//  RootView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/14/26.
//

import SwiftUI

/// 앱의 진입 흐름. 스플래시, 홈, 장르 선택, 블록 촬영 화면을 차례로 표시한다.
struct RootView: View {
    /// 한 시점에 하나의 화면만 표시하도록 단일 상태로 관리한다.
    private enum Screen {
        case splash                   // 앱 진입 스플래시 로고
        case home                     // 시작하기 홈 화면
        case genreSelection           // 장르 선택 및 미리듣기 메인 화면
        case blockCamera(genreID: String) // 블록 촬영 화면(선택된 장르 ID 필수 전달)
        case genrePlay(genreID: String, blocks: [Block]) // 인식된 악보 확인 및 연주
    }

    @State private var screen: Screen = .splash // 현재 표시 중인 화면 상태
    /// 카메라 화면에서 돌아왔을 때 고른 장르가 초기화되지 않도록 상위에서 보관한다.
    @State private var selectedGenreIndex = 0
    /// 스플래시에서 홈으로 로고를 이어주는 matchedGeometryEffect용 네임스페이스다.
    @Namespace private var ns

    var body: some View {
        GeometryReader { proxy in
            // 360×740 캔버스 기준 배율. 너비는 500까지만 반영한다
            let s = min(min(proxy.size.width, 500) / 360, proxy.size.height / 740)

            // [배경색] 위에 [현재 화면 1개]를 겹쳐 전환한다.
            ZStack {
                // 전환 중 뒤의 흰색이 비치지 않게 바탕을 전환 대상 밖에 둔다
                Color("BrandBlue").ignoresSafeArea()
                // 현재 화면 상태에 따라 한 뷰만 교체한다.
                switch screen {
                case .splash:
                    SplashView(ns: ns)
                case .home:
                    HomeView(ns: ns) {
                        screen = .genreSelection // '시작하기' 탭 → 장르 선택 진입
                    }
                case .genreSelection:
                    GenreSelectionView(selectedIndex: $selectedGenreIndex) { genreID in
                        screen = .blockCamera(genreID: genreID) // '블록 촬영하기' 탭 → 카메라 진입
                    }
                case .blockCamera(let genreID):
                    // 메인 버튼을 누르면 선택했던 장르 인덱스를 유지한 채 장르 선택으로 돌아간다.
                    BlockCameraView(genreID: genreID) {
                        screen = .genreSelection // '메인' 탭 → 장르 선택 복귀
                    } onBlocksRecognized: { blocks in
                        guard !blocks.isEmpty else { return }
                        screen = .genrePlay(genreID: genreID, blocks: blocks)
                    }
                case .genrePlay(let genreID, let blocks):
                    GenrePlayView(blocks: blocks) {
                        screen = .blockCamera(genreID: genreID)
                    }
                }
                
            }
            .environment(\.designScale, s)
            .task {
                // 스플래시 로고를 1.5초간 보여준 뒤 홈으로 전환한다.
                do {
                    try await Task.sleep(nanoseconds: 1_500_000_000)
                } catch {
                    // 화면이 사라져 대기가 취소되면 홈 전환도 건너뛴다.
                    return
                }
                withAnimation(.easeInOut(duration: 0.4)) {
                    // 이미 다른 화면으로 이동했다면 홈으로 되돌리지 않는다.
                    if case .splash = screen {
                        screen = .home
                    }
                }
            }
        }
    }
}

#Preview {
    RootView()
}
