//
//  ContentView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/12/26.
//

import SwiftUI

/// Xcode 프로젝트 초기 생성 시 포함된 기본 템플릿 뷰다(현재 앱 진입 흐름에서는 미사용).
struct ContentView: View {
    var body: some View {
        // [지구본 아이콘] + ["Hello, world!" 텍스트]
        VStack {
            Image(systemName: "globe")
                .imageScale(.large)
                .foregroundStyle(.tint)
            Text("Hello, world!")
        }
        .padding()
    }
}

#Preview {
    ContentView()
}
