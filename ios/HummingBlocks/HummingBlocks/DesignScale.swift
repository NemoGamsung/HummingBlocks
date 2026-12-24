//
//  DesignScale.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/15/26.
//

import Foundation
import SwiftUI

/// 앱 전역에서 360×740 기준 배율을 공유하기 위한 SwiftUI 환경 값이다.
/// - 연결: `RootView`가 `.environment(\.designScale, s)`로 주입하고, 각 화면 뷰가 `@Environment`로 읽는다.
extension EnvironmentValues {
    /// 360×740 캔버스 기준 배율. 주입하지 않으면(미리보기 등) 기본값 1을 사용한다.
    @Entry var designScale: CGFloat = 1
}
