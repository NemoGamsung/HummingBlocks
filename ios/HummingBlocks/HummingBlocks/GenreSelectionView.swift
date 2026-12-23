//
//  GenreSelectionView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/21/26.
//

import SwiftUI

/// 장르 선택 화면. 배치 값은 Figma 팝 시안(2648:17569)의 360×740 캔버스를 기준으로 한다.
struct GenreSelectionView: View {
    @Environment(\.designScale) private var scale
    @Environment(\.scenePhase) private var scenePhase
    @State private var previewPlayer = GenrePreviewPlayer()
    @State private var selectedIndex = 0
    @State private var movesToNext = true

    private var genre: Genre {
        Self.genres[selectedIndex]
    }

    private func moveGenre(by step: Int) {
        let count = Self.genres.count
        withAnimation(.easeInOut(duration: 0.3)) {
            movesToNext = step > 0
            // 처음과 마지막 장르를 이어서 이전으로 이동할 때도 인덱스를 배열 범위 안에 둔다.
            selectedIndex = (selectedIndex + step + count) % count
        }
    }

    private struct Genre {
        enum Background {
            case popPattern
            case image(String)
        }

        // 번역된 제목과 별도로 이미지 전환과 미리듣기 파일 검색에 쓰는 ID다.
        let id: String
        let title: String
        let artworkAsset: String
        let background: Background
    }

    // Figma 장르 선택 시안의 왼쪽부터 오른쪽 순서다.
    private static let genres = [
        Genre(id: "pop", title: "팝", artworkAsset: "PopGenreArtwork", background: .popPattern),
        Genre(id: "jazz", title: "재즈", artworkAsset: "JazzGenreArtwork", background: .image("JazzGenreBackground")),
        Genre(id: "funk", title: "펑크", artworkAsset: "FunkGenreArtwork", background: .image("FunkGenreBackground")),
        Genre(id: "rock", title: "락", artworkAsset: "RockGenreArtwork", background: .image("RockGenreBackground")),
        Genre(id: "arcade", title: "아케이드", artworkAsset: "ArcadeGenreArtwork", background: .image("ArcadeGenreBackground")),
        Genre(id: "dance", title: "댄스", artworkAsset: "DanceGenreArtwork", background: .image("DanceGenreBackground")),
        Genre(id: "cyberpunk", title: "사이버펑크", artworkAsset: "CyberpunkGenreArtwork", background: .image("CyberpunkGenreBackground")),
        Genre(id: "bossa_nova", title: "보사노바", artworkAsset: "BossaNovaGenreArtwork", background: .image("BossaNovaGenreBackground")),
        Genre(id: "ballad", title: "발라드", artworkAsset: "BalladGenreArtwork", background: .image("BalladGenreBackground")),
        Genre(id: "march", title: "행진곡", artworkAsset: "MarchGenreArtwork", background: .image("MarchGenreBackground")),
        Genre(id: "arirang", title: "아리랑", artworkAsset: "ArirangGenreArtwork", background: .image("ArirangGenreBackground")),
        Genre(id: "classic", title: "클래식", artworkAsset: "ClassicGenreArtwork", background: .image("ClassicGenreBackground")),
        Genre(id: "airplane", title: "비행기", artworkAsset: "AirplaneGenreArtwork", background: .image("AirplaneGenreBackground")),
        Genre(id: "little_star", title: "작은별", artworkAsset: "LittleStarGenreArtwork", background: .image("LittleStarGenreBackground")),
        Genre(id: "birthday", title: "생일", artworkAsset: "BirthdayGenreArtwork", background: .image("BirthdayGenreBackground")),
        Genre(id: "carol", title: "캐롤", artworkAsset: "CarolGenreArtwork", background: .image("CarolGenreBackground"))
    ]

    var body: some View {
        ZStack(alignment: .top) {
            // 장르 배경은 상태 표시줄과 홈 인디케이터 영역까지 채운다.
            ZStack {
                genreBackground(genre.background)
                    // 이전 배경과 새 배경을 서로 다른 뷰로 식별해 페이드한다.
                    .id(genre.id)
                    .transition(.opacity)
            }
            .background(Color("BrandBlue"))
            .ignoresSafeArea()

            Text("시작하기")
                .font(.custom("NanumSquareRoundOTFEB", fixedSize: 20 * scale))
                .foregroundStyle(.white)
                .frame(width: 161 * scale, height: 44 * scale)
                .background(Color("ButtonMintFace"), in: Capsule())
                .padding(.top, 30 * scale)

            Text("원하는 장르의\n음악을 선택해보세요")
                .font(.custom("NanumSquareRoundOTFEB", fixedSize: 22 * scale))
                .foregroundStyle(.white)
                .multilineTextAlignment(.center)
                .frame(height: 60 * scale)
                .padding(.top, 87 * scale)

            genreCard(for: genre)
                .simultaneousGesture(
                    DragGesture(minimumDistance: 20)
                        .onEnded { drag in
                            let x = drag.translation.width
                            let y = drag.translation.height
                            // 짧은 터치나 세로 움직임으로는 장르를 넘기지 않는다.
                            guard abs(x) >= 50, abs(x) > abs(y) * 1.5 else { return }
                            moveGenre(by: x < 0 ? 1: -1)
                        }
                )
                .padding(.top, 175 * scale)

            HStack(spacing: 110 * scale) {
                footerItem("저장된 음악", icon: "folder.fill")
                footerItem("영상 촬영", icon: "video.fill")
            }
            .padding(.top, 627 * scale)
        }
        // 첫 진입과 장르 변경을 따로 받아 iOS 15.6에서도 자동 재생한다.
        .onAppear {
            guard scenePhase == .active else { return }
            previewPlayer.play(genreID: genre.id)
        }
        .onChange(of: genre.id) { genreID in
            guard scenePhase == .active else { return }
            previewPlayer.play(genreID: genreID)
        }
        .onChange(of: scenePhase) { phase in
            // 앱이 비활성화되면 멈춘다. 복귀 후에는 다음 장르 선택에서 다시 재생한다.
            if phase != .active {
                previewPlayer.stop()
            }
        }
        .onDisappear { previewPlayer.stop() }
    }

    // MARK: - 조각

    @ViewBuilder
    private func genreBackground(_ background: Genre.Background) -> some View {
        switch background {
        case .popPattern:
            popPattern
        case .image(let asset):
            GeometryReader { proxy in
                Image(decorative: asset)
                    .resizable()
                    .scaledToFill()
                    .frame(width: proxy.size.width, height: proxy.size.height)
                    .clipped()
            }
        }
    }

    private func genreCard(for genre: Genre) -> some View {
        RoundedRectangle(cornerRadius: 20 * scale)
            .fill(.white)
            .frame(width: 310 * scale, height: 435 * scale)
            .overlay(alignment: .top) {
                // 제목과 일러스트, 촬영 영역의 위쪽 여백은 모두 카드 상단부터 잰다.
                ZStack(alignment: .top) {
                    Text(genre.title)
                        .font(.custom("NanumSquareRoundOTFEB", fixedSize: 30 * scale))
                        .foregroundStyle(Color("BrandNavy"))
                        .padding(.top, 22 * scale)

                    RoundedRectangle(cornerRadius: 20 * scale)
                        .fill(Color(red: 236.0 / 255, green: 242.0 / 255, blue: 248.0 / 255))
                        .frame(width: 280 * scale, height: 264 * scale)
                        // 위쪽 여백을 넣기 전에 겹쳐서 일러스트가 연한 배경의 가운데에 오게 한다.
                        .overlay {
                            ZStack {
                                Image(decorative: genre.artworkAsset)
                                    .resizable()
                                    .scaledToFit()
                                    // 캐릭터만 교체해도 카드와 화살표는 같은 위치에 남는다.
                                    .id(genre.id)
                                    .transition(.asymmetric(
                                        insertion: .offset(x: (movesToNext ? 50 : -50) * scale)
                                            .combined(with: .opacity),
                                        removal: .opacity
                                    ))
                            }
                            .frame(width: 250 * scale, height: 233 * scale)
                            // 슬라이드 중인 캐릭터는 일러스트 영역 안에서만 표시한다.
                            .clipped()
                        }
                        .padding(.top, 80 * scale)

                    HStack(spacing: 10 * scale) {
                        Image(systemName: "camera.fill")
                            .font(.system(size: 24 * scale))
                            .accessibilityHidden(true)
                        Text("블록 촬영하기")
                            .font(.custom("NanumSquareRoundOTFEB", fixedSize: 24 * scale))
                    }
                    .foregroundStyle(.white)
                    .frame(width: 280 * scale, height: 60 * scale)
                    .background(Color("ButtonPinkFace"), in: Capsule())
                    .padding(.top, 359 * scale)
                }
            }
            // 미리듣기 아이콘은 카드 오른쪽 위를 기준으로 배치한다.
            .overlay(alignment: .topTrailing) {
                Image(systemName: "music.note")
                    .font(.system(size: 24 * scale, weight: .bold))
                    .foregroundStyle(Color("BrandNavy"))
                    .frame(width: 50 * scale, height: 50 * scale)
                    .background(.white, in: Circle())
                    .shadow(color: .black.opacity(0.18), radius: 2 * scale, y: scale)
                    .padding([.top, .trailing], 15 * scale)
                    .accessibilityHidden(true)
            }

            .overlay(alignment: .top) {
                HStack(spacing: 230 * scale) {
                        genreArrow("chevron.left", step: -1, label: "이전 장르")
                        genreArrow("chevron.right", step: 1, label: "다음 장르")
                }
                // 화살표 묶음은 330pt라 310pt 카드 양옆에 10pt씩 걸친다.
                .fixedSize(horizontal: true, vertical: false)
                .padding(.top, 185 * scale)
            }
    }

    private func genreArrow(_ icon: String, step: Int, label: String) -> some View {
        Button {
            moveGenre(by: step)
        } label: {
            Image(systemName: icon)
                .font(.system(size: 22 * scale, weight: .bold))
                .foregroundStyle(.white)
                .frame(width: 50 * scale, height: 50 * scale)
                .background(Color("ButtonPinkFace"), in: Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Text(label))
    }

    private func footerItem(_ title: String, icon: String) -> some View {
        VStack(spacing: 10 * scale) {
            Image(systemName: icon)
                .font(.system(size: 26 * scale))
                .frame(width: 60 * scale, height: 60 * scale)
                .background(Color("ButtonMintFace"), in: Circle())
                .accessibilityHidden(true)
            Text(title)
                .font(.custom("NanumSquareRoundOTFEB", fixedSize: 18 * scale))
        }
        .foregroundStyle(.white)
        .frame(width: 110 * scale)
    }

    private var popPattern: some View {
        Canvas { context, size in
            guard scale > 0 else { return }

            // 음표 이미지를 한 번 준비하고 화면을 채울 때까지 반복해서 그린다.
            let note = context.resolve(Image(decorative: "PopPatternNote"))
            let noteSize = CGSize(width: 42 * scale, height: 36.5 * scale)
            let step = 70 * scale
            let firstRowY = 8.5 * scale

            for (row, y) in stride(from: firstRowY, to: size.height, by: step).enumerated() {
                // 짝수 줄은 화면 밖에서 시작하고, 홀수 줄은 오른쪽으로 반 칸 옮긴다.
                let firstColumnX = (-23 + (row.isMultiple(of: 2) ? 0 : 35)) * scale
                for x in stride(from: firstColumnX, to: size.width, by: step) {
                    context.draw(note, in: CGRect(origin: CGPoint(x: x, y: y), size: noteSize))
                }
            }
        }
        .accessibilityHidden(true)
    }
}

struct GenreSelectionView_Previews: PreviewProvider {
    static var previews: some View {
        GenreSelectionView()
            .previewLayout(.fixed(width: 360, height: 740))
    }
}
