//! 4코너 QR 코드("1"~"4") 감지 결과로 카메라 이동 안내 또는 자동 촬영 시점을 판정하는 모듈.

/// QR 4코너 정렬 판정 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QrAlignmentGuidance {
    /// 코너 3개 이상 또는 대각선 2점 감지 시 즉시 자동 촬영.
    Capture,
    /// 카메라를 오른쪽으로 이동해야 함.
    GuideRight,
    /// 카메라를 왼쪽으로 이동해야 함.
    GuideLeft,
    /// 카메라를 위로 이동해야 함.
    GuideUp,
    /// 카메라를 아래로 이동해야 함.
    GuideDown,
    /// 방향 안내 대상 아님(코너 0개) — 기본 안내만 표시.
    None,
}

/// 원시 QR 문자열 목록("1"~"4")을 바로 정렬 안내로 판정한다.
/// - 호출: iOS `Vision` / Android `ML Kit` 바코드 스캐너 콜백에서 매 프레임 호출
pub fn judge_raw_values<'a>(
    raw_values: impl IntoIterator<Item = Option<&'a str>>,
) -> QrAlignmentGuidance {
    judge_mask(compute_mask(raw_values))
}

/// 원시 QR 문자열 목록에서 4비트 코너 마스크(bit 0="1" .. bit 3="4")를 계산한다.
/// "1"~"4" 범위 밖 값·비숫자·`None`은 조용히 무시한다.
pub fn compute_mask<'a>(raw_values: impl IntoIterator<Item = Option<&'a str>>) -> u8 {
    let mut mask: u8 = 0;
    for raw in raw_values.into_iter().flatten() {
        if let Ok(value) = raw.parse::<u8>() {
            if (1..=4).contains(&value) {
                mask |= 1 << (value - 1);
            }
        }
    }
    mask
}

/// 4비트 코너 마스크(0..=15)를 정렬 안내로 변환한다.
/// - `6={2,3}`, `9={1,4}`는 대각선 2점이므로 보드 전체가 들어온 것으로 보고 즉시 촬영 허용
pub fn judge_mask(mask: u8) -> QrAlignmentGuidance {
    match mask {
        6 | 7 | 9 | 11 | 13 | 14 | 15 => QrAlignmentGuidance::Capture, // 3점 이상 또는 대각선 2점
        1 | 4 | 5 => QrAlignmentGuidance::GuideRight, // 좌측 코너만 보임 → 오른쪽 이동
        2 | 8 | 10 => QrAlignmentGuidance::GuideLeft, // 우측 코너만 보임 → 왼쪽 이동
        12 => QrAlignmentGuidance::GuideUp,           // 하단 2점만 보임 → 위로 이동
        3 => QrAlignmentGuidance::GuideDown,          // 상단 2점만 보임 → 아래로 이동
        _ => QrAlignmentGuidance::None,               // 0점 또는 범위 밖
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_16_bitmasks_map_to_expected_guidance() {
        let expected = [
            (0, QrAlignmentGuidance::None),
            (1, QrAlignmentGuidance::GuideRight),
            (2, QrAlignmentGuidance::GuideLeft),
            (3, QrAlignmentGuidance::GuideDown),
            (4, QrAlignmentGuidance::GuideRight),
            (5, QrAlignmentGuidance::GuideRight),
            (6, QrAlignmentGuidance::Capture), // 대각선 {2, 3}
            (7, QrAlignmentGuidance::Capture),
            (8, QrAlignmentGuidance::GuideLeft),
            (9, QrAlignmentGuidance::Capture), // 대각선 {1, 4}
            (10, QrAlignmentGuidance::GuideLeft),
            (11, QrAlignmentGuidance::Capture),
            (12, QrAlignmentGuidance::GuideUp),
            (13, QrAlignmentGuidance::Capture),
            (14, QrAlignmentGuidance::Capture),
            (15, QrAlignmentGuidance::Capture),
        ];
        for (mask, guidance) in expected {
            assert_eq!(judge_mask(mask), guidance, "mask={mask}");
        }
    }

    #[test]
    fn raw_values_ignore_invalid_and_duplicates() {
        let vals = [
            None,
            Some("0"),
            Some("5"),
            Some("abc"),
            Some("1"),
            Some("1"),
            Some("4"),
        ];
        assert_eq!(compute_mask(vals), 9); // {1, 4} 대각선
        assert_eq!(judge_raw_values(vals), QrAlignmentGuidance::Capture);
    }
}
