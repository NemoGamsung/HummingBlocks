//
//  SplashView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/13/26.
//

import SwiftUI

/// 스플래시.
struct SplashView: View {
    var body: some View {
        ZStack {
            Color("BrandBlue").ignoresSafeArea()
            Image(decorative: "DecoLine")
                .resizable()
                .scaledToFit()
            Image(decorative: "Logo")
                .resizable()
                .scaledToFit()
                .frame(width: 300)
        }
    }
}

#Preview {
    SplashView()
}
