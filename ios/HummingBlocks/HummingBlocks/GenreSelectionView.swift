//
//  GenreSelectionView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/21/26.
//

import SwiftUI
import AVFoundation
import UIKit

/// 장르 선택 화면. 배치 값은 Figma 팝 시안(2648:17569)의 360×740 캔버스를 기준으로 한다.
struct GenreSelectionView: View {
    @Environment(\.designScale) private var scale
    @Environment(\.scenePhase) private var scenePhase
    /// 카메라 권한 거부 시 설정 앱으로 이동하기 위해 사용한다.
    @Environment(\.openURL) private var openURL
    
    /// 카메라 화면에서 돌아왔을 때도 선택을 유지하도록 RootView와 공유하는 인덱스다.
    @Binding var selectedIndex: Int
    /// 카메라 권한이 허용되면 현재 장르 ID를 넘겨 촬영 화면으로 전환한다.
    let onSelectedBlockCamera: (String) -> Void
    
    /// 권한 요청 팝업이 떠 있는 동안 중복 탭을 막는 플래그다.
    @State private var isRequestingCameraAccess = false
    /// 카메라 권한이 거부·제한되었을 때 설정 이동 알림을 띄우는 상태다.
    @State private var showCameraPermissionAlert = false
    @State private var previewPlayer = GenrePreviewPlayer()
    @State private var movesToNext = true
    
    /// 현재 선택된 장르 모델(배경·제목·일러스트·미리듣기 ID 소스)을 반환한다.
    private var genre: Genre {
        Self.genres[selectedIndex]
    }
    
    /// 장르를 이전(-1) 또는 다음(+1)으로 이동한다.
    /// - 저장/변경: `movesToNext`(슬라이드 방향), `selectedIndex`(RootView 공유 인덱스)
    /// - 연결/호출: 좌우 화살표 버튼(`genreArrow`) 탭 또는 카드 좌우 스와이프(`DragGesture`) 시 호출
    private func moveGenre(by step: Int) {
        let count = Self.genres.count
        withAnimation(.easeInOut(duration: 0.3)) {
            movesToNext = step > 0 // true면 오른쪽→왼쪽 슬라이드
            // 처음과 마지막 장르를 이어서 이전으로 이동할 때도 인덱스를 배열 범위 안에 둔다.
            selectedIndex = (selectedIndex + step + count) % count
        }
    }
    
    /// '블록 촬영하기' 버튼 탭 시 미리듣기를 멈추고 카메라 권한 상태에 따라 진입/요청/알림으로 분기한다.
    /// - 저장/변경: `isRequestingCameraAccess`(연타 방지), `showCameraPermissionAlert`(설정 이동 알림)
    /// - 연결/호출: 카드 하단 '블록 촬영하기' `Button`과 연결, 허용 시 `onSelectedBlockCamera` → `RootView` 전환
    private func handleBlockCameraTap() {
        // 권한 요청 중 연타로 팝업이나 전환이 중복 실행되지 않게 막는다.
        guard !isRequestingCameraAccess else { return }
        previewPlayer.stop() // 카메라 진입 전 미리듣기 오디오 정지
        
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized: // 이미 허용됨 → 바로 촬영 화면 진입
            onSelectedBlockCamera(genre.id)
        case .notDetermined: // 최초 진입 → OS 카메라 권한 팝업 요청
            isRequestingCameraAccess = true
            // 권한 응답은 백그라운드에서 돌아올 수 있어 상태 갱신과 화면 전환을 메인 액터에서 수행한다.
            Task { @MainActor in
                let granted = await AVCaptureDevice.requestAccess(for: .video)
                isRequestingCameraAccess = false
                if granted {
                    onSelectedBlockCamera(genre.id)
                } else {
                    showCameraPermissionAlert = true
                }
            }
        case .denied, .restricted: // 거부 또는 자녀보호 제한 → 설정 이동 안내
            showCameraPermissionAlert = true
        @unknown default:
            showCameraPermissionAlert = true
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

            // 하단 메뉴 묶음: [저장된 음악] + [영상 촬영]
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
        // 카메라 권한이 없을 때 사용자가 설정 앱에서 직접 허용하도록 안내한다.
        .alert("카메라 권한이 필요해요", isPresented: $showCameraPermissionAlert) {
            Button("설정으로 이동") {
                if let url = URL(string: UIApplication.openSettingsURLString) {
                    openURL(url)
                }
            }
            Button("취소", role: .cancel) {}
        } message: {
            Text("블록을 촬영하려면 설정에서 카메라 접근을 허용해주세요.")
        }
    }

    // MARK: - 조각

    /// 현재 장르의 배경 뷰(팝 음표 패턴 또는 배경 이미지)를 반환한다.
    /// - 연결/호출: `body` 최하단 배경 `ZStack`에서 장르가 바뀔 때마다 호출
    @ViewBuilder
    private func genreBackground(_ background: Genre.Background) -> some View {
        switch background {
        case .popPattern: // 팝 전용 반복 음표 패턴
            popPattern
        case .image(let asset): // 그 외 장르별 풀스크린 배경 이미지
            GeometryReader { proxy in
                Image(decorative: asset)
                    .resizable()
                    .scaledToFill()
                    .frame(width: proxy.size.width, height: proxy.size.height)
                    .clipped()
            }
        }
    }

    /// 중앙 흰색 장르 카드(제목 + 일러스트 + '블록 촬영하기' 버튼 + 음표 배지 + 좌우 화살표)를 구성한다.
    /// - 연결/호출: `body`에서 `DragGesture`와 함께 표시, 내부 버튼은 `handleBlockCameraTap`·`moveGenre`에 연결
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
                    // 카메라 권한 확인 후 블록 촬영 화면으로 진입하는 버튼이다.
                    Button(action: handleBlockCameraTap) {
                        // 버튼 내부: [카메라 아이콘] + ["블록 촬영하기" 라벨]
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
                    }
                    .buttonStyle(.plain)
                    // 권한 요청 팝업이 처리되는 동안 버튼을 비활성화해 중복 입력을 막는다.
                    .disabled(isRequestingCameraAccess)
                    // 버튼 바깥에 여백을 두어 터치 영역이 캡슐 크기에 맞게 잡히도록 한다.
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
                // 카드 양옆 화살표 묶음: [이전 장르 버튼] + [다음 장르 버튼]
                HStack(spacing: 230 * scale) {
                        genreArrow("chevron.left", step: -1, label: "이전 장르")
                        genreArrow("chevron.right", step: 1, label: "다음 장르")
                }
                // 화살표 묶음은 330pt라 310pt 카드 양옆에 10pt씩 걸친다.
                .fixedSize(horizontal: true, vertical: false)
                .padding(.top, 185 * scale)
            }
    }

    /// 카드 양옆 원형 화살표 버튼을 만든다.
    /// - 연결/호출: 탭 시 `moveGenre(by: step)` 호출해 이전/다음 장르로 전환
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

    /// 화면 하단 원형 아이콘 + 제목 메뉴 아이템을 만든다.
    /// - 연결/호출: `body` 하단 `HStack`에서 '저장된 음악', '영상 촬영' 표시에 사용
    private func footerItem(_ title: String, icon: String) -> some View {
        // [원형 아이콘] + [하단 제목]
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
        GenreSelectionView(
            selectedIndex: .constant(0),
            onSelectedBlockCamera: { _ in }
        )
            .previewLayout(.fixed(width: 360, height: 740))
    }
}
