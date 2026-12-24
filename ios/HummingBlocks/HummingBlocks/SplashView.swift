//
//  SplashView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/13/26.
//

import SwiftUI

/// 스플래시 화면. 로고는 홈으로 넘어갈 때 홈의 로고 자리로 자연스럽게 이동한다.
/// - 연결: `RootView`가 앱 실행 후 1.5초 동안 표시하고, 같은 `ns`를 `HomeView`와 공유한다.
struct SplashView: View {
    let ns: Namespace.ID                     // RootView가 공유하는 로고 전환 네임스페이스
    @Environment(\.designScale) private var s // 360×740 기준 화면 배율

    var body: some View {
        // [브랜드 파랑 배경] + [장식 물결 선] + [중앙 로고]
        ZStack {
            Color("BrandBlue").ignoresSafeArea()
            Image(decorative: "DecoLine")
                .resizable()
                .scaledToFit()
            Image(decorative: "Logo")
                .resizable()
                .scaledToFit()
                // HomeView와 같이 frame보다 위에 둬야 크기도 함께 변한다
                .matchedGeometryEffect(id: "logo", in: ns) // HomeView 로고와 ID("logo")로 연결
                .frame(width: 300 * s)
        }
    }
}

// Preview에서도 로고 전환에 필요한 네임스페이스를 뷰에 넘긴다.
struct SplashView_Previews: PreviewProvider {
    static var previews: some View {
        PreviewContent()
    }

    private struct PreviewContent: View {
        @Namespace private var ns

        var body: some View {
            SplashView(ns: ns)
        }
    }
}
