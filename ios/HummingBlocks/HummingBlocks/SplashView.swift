//
//  SplashView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/13/26.
//

import SwiftUI

/// 스플래시. 로고는 홈으로 넘어갈 때 홈의 로고 자리로 이동한다.
struct SplashView: View {
    let ns: Namespace.ID
    @Environment(\.designScale) private var s

    var body: some View {
        ZStack {
            Color("BrandBlue").ignoresSafeArea()
            Image(decorative: "DecoLine")
                .resizable()
                .scaledToFit()
            Image(decorative: "Logo")
                .resizable()
                .scaledToFit()
                // HomeView와 같이 frame보다 위에 둬야 크기도 함께 변한다
                .matchedGeometryEffect(id: "logo", in: ns)
                .frame(width: 300 * s)
        }
    }
}

#Preview {
    @Previewable @Namespace var ns
    SplashView(ns: ns)
}
