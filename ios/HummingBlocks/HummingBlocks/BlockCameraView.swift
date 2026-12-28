//
//  BlockCameraView.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/23/26.
//

import SwiftUI

/// 블록 촬영 화면(M-C01 / T-C01). 실시간 프리뷰 위에 기기 크기에 맞는 가이드 마스크와 컨트롤을 올린다.
struct BlockCameraView: View {
    @Environment(\.designScale) private var scale
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass
    @Environment(\.scenePhase) private var scenePhase
    /// 뷰가 다시 그려져도 같은 카메라 세션을 유지한다.
    @StateObject private var camera = BlockCameraSession()
    @State private var recognitionTask: Task<Void, Never>?
    @State private var recognitionError: String?

    /// Split View 등 좁은 창에서는 자동으로 폰 배치가 쓰이도록 size class로 분기한다.
    private var isTablet: Bool {
        horizontalSizeClass == .regular
    }
    
    /// 장르 선택 화면에서 넘겨받은 장르 식별자다.
    let genreID: String
    /// 메인 버튼 탭 시 장르 선택 화면으로 되돌아가는 콜백이다.
    let onBackToMain: () -> Void
    let onBlocksRecognized: ([Block]) -> Void
    
    var body: some View {
        // [카메라 프리뷰] + [촬영 가이드 또는 촬영 사진] + [카메라 오류]
        ZStack {
            // 프리뷰가 준비되기 전이나 실패했을 때의 기본 배경이다.
            Color.black.ignoresSafeArea()
            
            CameraPreviewView(session: camera.session)
                .ignoresSafeArea()
            
            if let image = camera.capturedImage {
                capturedPreview(image: image)
            } else {
                cameraOverlay
            }
            
            if let errorMessage = camera.errorMessage, camera.capturedImage == nil {
                Text(errorMessage)
                    .font(.custom("NanumSquareRoundOTFEB", fixedSize: 16 * scale))
                    .foregroundStyle(.white)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 24 * scale)
            }
        }
        #if DEBUG
        .modifier(DebugBlockInjector(onBlocksRecognized: onBlocksRecognized))
        #endif
        .alert("블록 인식", isPresented: Binding(
            get: { recognitionError != nil },
            set: { if !$0 { recognitionError = nil } }
        )) {
            Button("확인", role: .cancel) {}
        } message: {
            Text(recognitionError ?? "")
        }
        .onAppear {
            Task(priority: .utility) {
                await BlockPhotoRecognizer.shared.preload() // 촬영 전 CoreML 모델 백그라운드 사전 로드
            }
            if scenePhase == .active {
                camera.start()
            }
        }
        .onDisappear {
            recognitionTask?.cancel()
            camera.stop()
        }
        .onChange(of: scenePhase) { phase in
            // 앱이 비활성·백그라운드로 가면 세션을 멈추고, 복귀 시 다시 켠다.
            if phase == .active {
                camera.start()
            } else {
                camera.stop()
            }
        }
    }
    
    private var cameraOverlay: some View {
        // Safe Area 안쪽 영역을 기준으로 촬영 칸(cropRect) 하나를 먼저 계산하고,
        // 배너와 버튼은 모두 이 사각형을 기준으로 상대 배치한다.
        GeometryReader { proxy in
            let safeTop = proxy.safeAreaInsets.top
            let safeBottom = proxy.safeAreaInsets.bottom
            let fullWidth = proxy.size.width
            let fullHeight = proxy.size.height + safeTop + safeBottom

            let cropTop = 19.51 * scale // 상단 여백(폰·태블릿 공통)
            let cropWidth = isTablet
                ? proxy.size.width * 0.78                                // 태블릿: 화면 폭의 78%
                : max(0, proxy.size.width - (18.06 * scale) * 2)         // 폰: 좌우 여백 제외
            let cropBottom = isTablet
                ? proxy.size.height - cropTop                            // 태블릿: 위/아래 여백 대칭
                : proxy.size.height - 98 * scale                         // 폰: 하단 컨트롤 공간 확보
            let cropRect = CGRect(
                x: (proxy.size.width - cropWidth) / 2,
                y: cropTop,
                width: cropWidth,
                height: max(0, cropBottom - cropTop)
            )

            // 태블릿은 Jr 기준(1.6135)으로 쓰지 않고 Swift designScale 규칙을 따른다.
            let guideInset = isTablet ? 15 : 9.875 * scale // 촬영 칸 양옆에서 배너가 들어가는 여백
            let bannerWidth = max(0, cropRect.width - guideInset * 2)

            let shutterDiameter = 84 * scale
            let mainCircleSize = 50 * scale
            let mainLabelHeight = 24 * scale
            let mainTotalHeight = mainCircleSize + 8 * scale + mainLabelHeight

            let shutterCenter: CGPoint = isTablet
                ? CGPoint(
                    x: proxy.size.width - 13.55 * scale - shutterDiameter / 2, // 태블릿: 오른쪽 가장자리
                    y: cropRect.midY                                           // 태블릿: 촬영 칸 세로 정중앙
                )
                : CGPoint(
                    x: proxy.size.width / 2,                                   // 폰: 하단 가로 정중앙
                    y: cropRect.maxY                                           // 폰: 촬영 칸 하단 경계
                )

            let mainOriginX: CGFloat = isTablet
                ? shutterCenter.x                                              // 태블릿: 셔터와 가로 중심 일치
                : 40 * scale + mainCircleSize / 2                              // 폰: 좌측 하단
            let mainCenterY: CGFloat = isTablet
                ? shutterCenter.y + shutterDiameter / 2 + 17 * scale + mainTotalHeight / 2 // 태블릿: 셔터 아래 17pt
                : cropRect.maxY + (mainTotalHeight - mainCircleSize) / 2                   // 폰: 원 중심을 셔터와 맞춤

            // 촬영 UI 레이어: [상단 세로 촬영 배너] + [셔터 버튼] + [메인 버튼]
            ZStack(alignment: .top) {
                portraitBanner(width: bannerWidth, s: scale)
                    .position(x: cropRect.midX, y: cropRect.minY + 6.5 * scale + (74 * scale) / 2)

                shutterButton(s: scale)
                    .position(shutterCenter)

                mainButton(s: scale)
                    .position(x: mainOriginX, y: mainCenterY)
            }
            .frame(width: proxy.size.width, height: proxy.size.height, alignment: .top)
            // 마스크가 레이아웃 크기를 키우지 않도록 background로 뺀다.
            .background(alignment: .top) {
                guideMask(
                    fullWidth: fullWidth,
                    fullHeight: fullHeight,
                    holeWidth: cropRect.width,
                    holeTop: safeTop + cropRect.minY,
                    holeHeight: cropRect.height,
                    cornerRadius: 20 * scale
                )
                .offset(y: -safeTop)
            }
        }
    }

    /// 바깥 영역은 어둡게 가리고 가운데 촬영 칸만 투명하게 뚫는 가이드 마스크를 그린다.
    /// - 연결/호출: `cameraOverlay`의 `.background`에서 `cropRect` 좌표를 받아 호출
    private func guideMask(
        fullWidth: CGFloat,
        fullHeight: CGFloat,
        holeWidth: CGFloat,
        holeTop: CGFloat,
        holeHeight: CGFloat,
        cornerRadius: CGFloat
    ) -> some View {
        // [어두운 전체 딤] - [가운데 투명 구멍]
        ZStack(alignment: .top) {
            Color.black.opacity(0.75) // 촬영 칸 바깥 어두운 딤

            RoundedRectangle(cornerRadius: cornerRadius)
                .frame(width: holeWidth, height: holeHeight)
                .padding(.top, holeTop)
                .blendMode(.destinationOut) // 아래 딤만 지우개처럼 파냄
        }
        .frame(width: fullWidth, height: fullHeight, alignment: .top)
        .compositingGroup() // 딤과 구멍을 먼저 한 레이어로 합성(프리뷰 보호)
        .allowsHitTesting(false) // 터치를 가로채지 않고 통과시킴
    }

    /// 상단 세로 촬영 안내 배너를 만든다.
    /// - 연결/호출: `cameraOverlay`에서 `cropRect` 상단 안쪽에 배치
    private func portraitBanner(width: CGFloat, s: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: 20 * s)

        // 배너 내부: [원형 경고 아이콘] + [세로 촬영 문구] + [여백] + [세로 촬영 가이드 일러스트]
        return HStack(spacing: 8 * s) {
            Image(systemName: "exclamationmark.circle")
                .font(.system(size: 21 * s, weight: .semibold))
                .foregroundStyle(.white)
                .accessibilityHidden(true)

            Text("화면을 세로로 세워 찍어주세요!")
                .font(.custom("NanumSquareRoundOTFEB", fixedSize: 14 * s))
                .foregroundStyle(.white)
                .lineLimit(1)             // 두 줄로 깨지지 않게 고정
                .minimumScaleFactor(0.8)  // 좁은 화면에서는 폰트만 살짝 축소

            Spacer(minLength: 0)

            // 시안처럼 일러스트 하단이 배너 바닥에 잘리도록 아래로 내려 배치한다.
            Image("PortraitShootGuide")
                .resizable()
                .scaledToFit()
                .frame(width: 42 * s)
                .offset(y: 12 * s) // 아래쪽으로 내려 배너 바닥에 맞춰 잘리게 함
                .accessibilityHidden(true)
        }
        .padding(.leading, 18 * s)
        .padding(.trailing, 14 * s)
        .frame(width: width, height: 74 * s)
        .background(Color(white: 0.22).opacity(0.92), in: shape)
        .clipShape(shape)        // 일러스트 하단 돌출부를 배너 모서리에 맞춰 자름
        .allowsHitTesting(false) // 안내 전용이므로 터치 통과
    }

    /// 장르 선택 화면으로 되돌아가는 '메인' 원형 버튼을 만든다.
    /// - 연결/호출: 탭 시 `onBackToMain` → `RootView`가 `.genreSelection`으로 전환
    private func mainButton(s: CGFloat) -> some View {
        Button(action: onBackToMain) {
            // [파란 원형 홈 아이콘] + ["메인" 라벨]
            VStack(spacing: 8 * s) {
                Image(systemName: "house.fill")
                    .font(.system(size: 22 * s))
                    .foregroundStyle(.white)
                    .frame(width: 50 * s, height: 50 * s)
                    .background(Color("ButtonBlueFace"), in: Circle())
                    .overlay {
                        Circle().stroke(Color("ButtonBlueRing"), lineWidth: 2 * s)
                    }

                Text("메인")
                    .font(.custom("NanumSquareRoundOTFEB", fixedSize: 16 * s))
                    .foregroundStyle(.white)
            }
        }
        .buttonStyle(.plain)
    }

    /// 사진을 한 장 촬영하는 셔터 버튼을 만든다.
    /// - 연결/호출: 탭 시 `camera.capturePhoto()` 호출, 촬영 중(`camera.isCapturing`) 비활성화
    private func shutterButton(s: CGFloat) -> some View {
        Button {
            camera.capturePhoto()
        } label: {
            // [어두운 바탕 원] + [바깥 흰 링] + [안쪽 흰 원] + [민트 카메라 아이콘]
            ZStack {
                Circle()
                    .fill(Color.black.opacity(0.75))
                    .frame(width: 84 * s, height: 84 * s)

                Circle()
                    .stroke(.white, lineWidth: 4.5 * s)
                    .frame(width: 80 * s, height: 80 * s)

                Circle()
                    .fill(.white.opacity(camera.isCapturing ? 0.6 : 1.0)) // 촬영 중 흐리게 표시
                    .frame(width: 64 * s, height: 64 * s)

                Image(systemName: "camera.fill")
                    .font(.system(size: 26 * s))
                    .foregroundStyle(Color("ButtonMintFace"))
            }
        }
        .buttonStyle(.plain)
        .disabled(camera.isCapturing) // 촬영 처리 중 연타 방지
        .accessibilityLabel(Text("사진 찍기"))
    }
    
    /// 촬영 확인 화면에서 '블록 인식'을 누르면 진행 작업을 저장하고, 성공 시 블록 콜백으로 전달한다.
    private func recognize(_ image: UIImage) {
        guard recognitionTask == nil, let jpeg = image.jpegData(compressionQuality: 0.95) else { return }
        recognitionTask = Task {
            defer { recognitionTask = nil }
            do {
                let ids = try await BlockPhotoRecognizer.shared.recognize(photo: jpeg)
                guard !Task.isCancelled else { return }
                onBlocksRecognized(ids.map(Block.init(id:)))
            } catch {
                guard !Task.isCancelled else { return }
                recognitionError = error.localizedDescription
            }
        }
    }

    /// 촬영 직후 찍힌 사진을 확인하고 인식, 재촬영 또는 메인 복귀를 선택하는 화면이다.
    /// - 연결/호출: `camera.capturedImage`가 non-nil일 때 `body`에서 표시
    private func capturedPreview(image: UIImage) -> some View {
        // [검정 배경] + [촬영된 사진] + [하단 액션 버튼 묶음]
        ZStack {
            Color.black.ignoresSafeArea()
            
            Image(uiImage: image)
                .resizable()
                .scaledToFit() // 사진 전체 화각·회전을 잘림 없이 확인
                .ignoresSafeArea()
            
            // 하단 정렬 컨테이너: [상단 여백] + [블록 인식] + [다시 촬영·메인 버튼 행]
            VStack {
                Spacer()
                Button(recognitionTask == nil ? "블록 인식" : "인식 중…") {
                    recognize(image)
                }
                .buttonStyle(.borderedProminent)
                .disabled(recognitionTask != nil)
                // 액션 버튼 행: [다시 촬영 버튼] + [메인 버튼]
                HStack(spacing: 16 * scale) {
                    Button {
                        camera.clearCapturedImage() // capturedImage 초기화 → 라이브 프리뷰 복귀
                    } label: {
                        Text("다시 촬영")
                            .font(.custom("NanumSquareRoundOTFEB", fixedSize: 18 * scale))
                            .foregroundStyle(.white)
                            .frame(width: 150 * scale, height: 54 * scale)
                            .background(Color("ButtonPinkFace"), in: Capsule())
                    }
                    .buttonStyle(.plain)
                    
                    Button(action: onBackToMain) {
                        Text("메인")
                            .font(.custom("NanumSquareRoundOTFEB", fixedSize: 18 * scale))
                            .foregroundStyle(.white)
                            .frame(width: 110 * scale, height: 54 * scale)
                            .background(Color("ButtonBlueFace"), in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
                .disabled(recognitionTask != nil)
                .padding(.bottom, 40 * scale)
            }
        }
    }
}
#Preview {
    BlockCameraView(genreID: "pop", onBackToMain: {}, onBlocksRecognized: { _ in })
        .environment(\.designScale, 1)
}
