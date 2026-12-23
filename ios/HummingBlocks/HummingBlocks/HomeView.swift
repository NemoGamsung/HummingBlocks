//
//  HomeView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/14/26.
//

import SwiftUI
import Lottie

/// 진입화면. 배치 값과 배율 계산은 docs/architecture/ui_layout_rules.md 2장·7장을 따른다.
struct HomeView: View {
    let ns: Namespace.ID
    // 시작 버튼의 동작은 이 화면을 만든 RootView에서 정한다.
    let onStart: () -> Void
    @Environment(\.designScale) private var s

    var body: some View {
        ZStack {
            Color("BrandBlue").ignoresSafeArea()
            GeometryReader { proxy in
                let extra = max(0, proxy.size.height - 740 * s)
                // 남는 높이를 늘어나는 간격 네 곳(77+52+37+67=233)에 설계 비율대로 나눈다
                let g = s + extra / 233
                VStack(spacing: 0) {
                    Spacer().frame(height: 77 * g)
                    logo
                    Spacer().frame(height: 52 * g)
                    band(screenWidth: proxy.size.width)
                    Spacer().frame(height: 37 * g)
                    headphoneNotice
                    Spacer().frame(height: 16 * s)
                    startButton
                    Spacer()
                }
                .frame(maxWidth: .infinity)
            }
        }
    }

    // MARK: - 조각

    private var logo: some View {
        Image(decorative: "Logo")
            .resizable()
            .scaledToFit()
            // frame보다 위에 둬야 위치와 함께 크기도 변한다
            .matchedGeometryEffect(id: "logo", in: ns)
            .frame(width: 225 * s, height: 80 * s)
    }

    private func band(screenWidth: CGFloat) -> some View {
        LottieView(animation: .named("home_lottie"))
            .resizable()
            .looping()
            .frame(width: 294 * s, height: 311 * s)
            // background보다 위에 둬야 캐릭터만 커지고 물결은 그대로다
            .scaleEffect(1.15)
            .background {
                Image(decorative: "DecoLine")
                    .resizable()
                    .scaledToFit()
                    // background는 앞 뷰의 크기를 제안받으므로 화면 너비 기준 크기를 직접 준다
                    .frame(width: screenWidth, height: screenWidth * 0.625)
                    .offset(y: -23 * s)
            }
    }

    private var headphoneNotice: some View {
        HStack(spacing: 10 * s) {
            Image("Headphone")
                .resizable()
                .scaledToFit()
                .frame(width: 18 * s, height: 18 * s)
            Text("헤드폰을 쓰면 더 잘 들려요!")
                .font(.custom("NanumSquareRoundOTFEB", fixedSize: 18 * s))
                .foregroundStyle(.white)
                .lineLimit(1)
                .minimumScaleFactor(0.5)
        }
        .frame(width: 270 * s, height: 40 * s)
        .background(Color("BrandNavy"), in: RoundedRectangle(cornerRadius: 10 * s))
        // 문서 7-3 결정: 말풍선은 통째로 읽지 않는다
        .accessibilityHidden(true)
    }

    private var startButton: some View {
        Button {
            onStart()
        } label: {
            Text("시작하기")
                .font(.custom("NanumSquareRoundOTFEB", fixedSize: 26 * s))
                .foregroundStyle(.white)
        }
        .buttonStyle(PinkPillButtonStyle(s: s))
        // 문서 7-3 결정: "시작하기"만 읽고 "버튼"이라는 말은 뺀다
        .accessibilityRemoveTraits(.isButton)
    }
}

// MARK: - 버튼 스타일

/// 분홍 알약 입체 버튼. 눌리면 0.96배로 줄고 색은 0.8배로 어두워지며, 0.1초 동안 변한다.
struct PinkPillButtonStyle: ButtonStyle {
    let s: CGFloat

    func makeBody(configuration: Configuration) -> some View {
        ZStack {
            Capsule().fill(.white)
            Capsule().fill(Color("ButtonPinkRing")).padding(3 * s)
            Capsule().fill(Color("ButtonPinkFace")).padding(5 * s)
            // 색 규칙 시트에 없는 값. 문서 7-5 참고
            Capsule().fill(LinearGradient(
                colors: [Color(red: 0.875, green: 0.298, blue: 0.486),
                         Color(red: 0.973, green: 0.514, blue: 0.667)],
                startPoint: .leading, endPoint: .trailing))
                .padding(8 * s)
            configuration.label
        }
        .frame(width: 210 * s, height: 60 * s)
        .scaleEffect(configuration.isPressed ? 0.96 : 1)
        .colorMultiply(configuration.isPressed ? Color(white: 0.8) : .white)
        // 위에 붙은 변화만 애니메이션된다
        .animation(.linear(duration: 0.1), value: configuration.isPressed)
    }
}

// iOS 15.6에서도 빌드할 수 있게 Preview용 뷰에서 네임스페이스를 만든다.
struct HomeView_Previews: PreviewProvider {
    static var previews: some View {
        PreviewContent()
    }

    private struct PreviewContent: View {
        @Namespace private var ns

        var body: some View {
            HomeView(ns: ns, onStart: {})
        }
    }
}
