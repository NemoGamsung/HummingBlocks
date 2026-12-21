//
//  DesignScale.swift
//  HummingBlocks
//
//  Created by Nemogamsung on 12/15/26.
//

import Foundation
import SwiftUI

extension EnvironmentValues {
    /// 360×740 캔버스 기준 배율. RootView가 넣어 준다. 넣지 않으면(미리보기 등) 1이다.
    @Entry var designScale: CGFloat = 1
}
