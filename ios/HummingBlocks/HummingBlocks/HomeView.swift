//
//  HomeView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/14/26.
//

import SwiftUI
import Lottie

/// 진입(홈) 화면. 배치 값과 배율 계산은 docs/architecture/ui_layout_rules.md 2장·7장을 따른다.
/// - 연결: `RootView`가 스플래시 이후 표시하며, '시작하기' 탭 시 `onStart`로 장르 선택으로 전환한다.
struct HomeView: View {
    let ns: Namespace.ID                      // SplashView와 로고를 이어주는 네임스페이스
    let onStart: () -> Void                   // '시작하기' 버튼 탭 시 RootView에 알리는 콜백
    @Environment(\.designScale) private var s // 360×740 기준 화면 배율

    var body: some View {
        // [브랜드 파랑 배경] + [세로 배치 홈 콘텐츠]
        ZStack {
            Color("BrandBlue").ignoresSafeArea()
            GeometryReader { proxy in
                let extra = max(0, proxy.size.height - 740 * s) // 기준 높이(740)보다 긴 화면의 남는 세로 공간
                // 남는 높이를 늘어나는 간격 네 곳(77+52+37+67=233)에 설계 비율대로 나눈다
                let g = s + extra / 233
                // 홈 세로 배치: [상단 로고] + [중앙 캐릭터 애니메이션] + [헤드폰 안내] + [시작하기 버튼]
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

    /// 상단 로고 이미지다. `SplashView`의 로고와 같은 ID("logo")로 위치·크기가 이어진다.
    private var logo: some View {
        Image(decorative: "Logo")
            .resizable()
            .scaledToFit()
            // frame보다 위에 둬야 위치와 함께 크기도 변한다
            .matchedGeometryEffect(id: "logo", in: ns) // SplashView 로고와 연동
            .frame(width: 225 * s, height: 80 * s)
    }

    /// 중앙 밴드 캐릭터 Lottie 애니메이션과 뒤쪽 물결 장식 선을 겹쳐 그린다.
    /// - 연결/호출: `body`의 `VStack`에서 `proxy.size.width`를 받아 호출
    private func band(screenWidth: CGFloat) -> some View {
        LottieView(animation: .named("home_lottie")) // 번들 내 home_lottie.json 재생
            .resizable()
            .looping()                               // 무한 반복 재생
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

    /// 이어폰/헤드폰 착용을 권장하는 안내 말풍선이다.
    private var headphoneNotice: some View {
        // [헤드폰 아이콘] + ["헤드폰을 쓰면 더 잘 들려요!" 문구]
        HStack(spacing: 10 * s) {
            Image("Headphone")
                .resizable()
                .scaledToFit()
                .frame(width: 18 * s, height: 18 * s)
            Text("헤드폰을 쓰면 더 잘 들려요!")
                .font(.custom("NanumSquareRoundOTFEB", fixedSize: 18 * s))
                .foregroundStyle(.white)
                .lineLimit(1)            // 한 줄 고정
                .minimumScaleFactor(0.5) // 좁은 화면에서 글자 축소 허용
        }
        .frame(width: 270 * s, height: 40 * s)
        .background(Color("BrandNavy"), in: RoundedRectangle(cornerRadius: 10 * s))
        // 문서 7-3 결정: 말풍선은 통째로 읽지 않는다
        .accessibilityHidden(true)
    }

    /// 장르 선택 화면으로 진입하는 하단 '시작하기' 버튼이다.
    /// - 연결: 탭 시 `onStart()` → `RootView`가 `.genreSelection`으로 전환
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

/// 분홍 알약 입체 버튼 스타일. 눌리면 0.96배로 줄고 색은 0.8배로 어두워지며, 0.1초 동안 변한다.
/// - 연결: `HomeView.startButton`의 `.buttonStyle`로 적용
struct PinkPillButtonStyle: ButtonStyle {
    let s: CGFloat // 테두리 두께와 버튼 크기를 맞출 화면 배율

    /// 버튼의 눌림 상태(`configuration.isPressed`)에 따라 4겹 캡슐과 라벨을 그린다.
    func makeBody(configuration: Configuration) -> some View {
        // [흰 외곽선] + [분홍 링] + [분홍 바탕] + [내부 그라데이션] + [버튼 텍스트]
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
        .scaleEffect(configuration.isPressed ? 0.96 : 1)                  // 누를 때 살짝 축소
        .colorMultiply(configuration.isPressed ? Color(white: 0.8) : .white) // 누를 때 어둡게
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
