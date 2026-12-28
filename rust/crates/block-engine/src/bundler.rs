//! 공간 배치(원근 보정·Union-Find·행/열 정렬)로 블록 박스들을 묶어
//! 악보 순서(스타 저장 → 시작 → 반복)로 정리하는 모듈.
//!
//! 핵심 로직은 모델 포맷에 독립적인 `PositionedBlock` 기준으로 동작하며,
//! 기존 60클래스 `Detection`과 향후 20클래스 분리 인식(몸통+칩 짝짓기) 결과를 모두 수용한다.

use std::collections::HashMap;

use crate::model::{Block, BlockKind};

/// 같은 무더기로 보는 위아래 중심 간격 한계(한 칸의 배수).
/// 한 칸 빈 곳(약 2.0)은 잇고, 보이는 틈이 한 칸 이상(약 2.4~)이면 끊는다.
pub const BUNDLE_MAX_PITCH: f64 = 2.3;

/// 같은 세로줄로 보는 가로 겹침 최소 비율(좁은 쪽 폭 기준).
pub const BUNDLE_MIN_OVERLAP: f64 = 0.5;

/// 같은 세로줄로 보는 왼쪽 끝 차이 한계(한 칸의 배수).
pub const BUNDLE_MAX_LEFT_OFFSET: f64 = 1.5;

/// 맞물린 이웃으로 보는 중심 간격 범위(두 상자 높이 평균의 배수).
const LINKED_PITCH_MIN: f64 = 0.6;
const LINKED_PITCH_MAX: f64 = 1.5;

/// 한 칸 크기를 잴 때 참고하는 주변 상자 수.
const UNIT_NEIGHBORS: usize = 5;

/// 모델에 독립적인 위치 포함 블록 1개.
/// 60클래스 통합 모델(`Detection`)이나 20클래스 분리 모델(몸통+칩 짝짓기) 모두 이 타입으로 변환해 번들링한다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionedBlock {
    pub block: Block,    // 해석 완료된 도메인 블록 (몸통 + 선택적 판)
    pub cx: f64,         // 중심 x 좌표
    pub cy: f64,         // 중심 y 좌표
    pub w: f64,          // 상자 너비
    pub h: f64,          // 상자 높이
    pub confidence: f64, // 검출 신뢰도 (0.0..=1.0)
}

impl PositionedBlock {
    /// 기존 60클래스 `Detection`을 `PositionedBlock`으로 변환한다. 유효 범위(0..=59) 밖이면 `None`.
    pub fn from_detection(d: Detection) -> Option<Self> {
        Some(Self {
            block: Block::from_id(d.class_id)?,
            cx: d.cx,
            cy: d.cy,
            w: d.w,
            h: d.h,
            confidence: d.confidence,
        })
    }

    /// 상자 왼쪽 경계 x 좌표.
    fn left(self) -> f64 {
        self.cx - self.w / 2.0
    }

    /// 상자 오른쪽 경계 x 좌표.
    fn right(self) -> f64 {
        self.cx + self.w / 2.0
    }

    /// 상자 위쪽 경계 y 좌표.
    fn top(self) -> f64 {
        self.cy - self.h / 2.0
    }

    /// 상자 아래쪽 경계 y 좌표.
    fn bottom(self) -> f64 {
        self.cy + self.h / 2.0
    }
}

/// 기존 60클래스 YOLO 검출 결과 1개. 중심 좌표(cx, cy)와 크기(w, h)를 가진다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detection {
    pub class_id: u8,    // 모델 클래스 번호 (0..=59가 유효)
    pub cx: f64,         // 중심 x 좌표
    pub cy: f64,         // 중심 y 좌표
    pub w: f64,          // 상자 너비
    pub h: f64,          // 상자 높이
    pub confidence: f64, // 검출 신뢰도 (0.0..=1.0)
}

/// 시작·반복·스타 저장 헤더 블록인지 판정한다.
fn is_header(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Start | BlockKind::Repeat | BlockKind::StarSave
    )
}

/// 두 가로 구간이 좁은 쪽 폭의 `BUNDLE_MIN_OVERLAP`(50%) 이상 겹치는지 판정한다.
fn overlaps_x(l1: f64, r1: f64, l2: f64, r2: f64) -> bool {
    let overlap = r1.min(r2) - l1.max(l2);
    overlap > 0.0 && overlap >= BUNDLE_MIN_OVERLAP * (r1 - l1).min(r2 - l2)
}

/// 실수 슬라이스의 중앙값을 계산한다.
fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    }
}

/// 기존 60클래스 검출 목록을 유효 클래스(0..=59)만 걸러 묶음 순서로 정리한 뒤 `Block` 목록으로 바꾼다.
/// - 호출: 60클래스 YOLO 후처리(NMS) 직후 악보 진단기(`diagnoser`)로 넘기기 전에 사용
pub fn detections_to_blocks(detections: &[Detection]) -> Vec<Block> {
    let positioned: Vec<PositionedBlock> = detections
        .iter()
        .copied()
        .filter_map(PositionedBlock::from_detection) // 0..=59 범위 밖 오검출 제외
        .collect();

    bundle_blocks(&positioned)
        .into_iter()
        .map(|p| p.block)
        .collect()
}

/// 위치 포함 블록 목록을 묶음 순서(스타 저장 → 시작 → 반복)로 정리한다. 묶음 밖 블록은 제외한다.
/// 시작·반복·스타 저장 헤더가 하나도 없으면 맨 위(같은 높이면 왼쪽) 무더기만 남긴다.
/// - 호출: `detections_to_blocks`, 향후 20클래스 몸통-칩 짝짓기 결과 정리에서 직접 호출
pub fn bundle_blocks(blocks: &[PositionedBlock]) -> Vec<PositionedBlock> {
    if blocks.is_empty() {
        return Vec::new();
    }

    let piles = split_into_piles(blocks);

    // 각 무더기를 헤더(스타 저장·시작·반복) 기준으로 섹션 분할한다.
    // 헤더 이전에 떠 있는 블록은 current가 None이므로 자연스럽게 제외된다.
    let mut sections: Vec<Vec<PositionedBlock>> = Vec::new();
    for pile in &piles {
        let mut current: Option<usize> = None;
        for &b in pile {
            if is_header(b.block.kind) {
                sections.push(vec![b]);
                current = Some(sections.len() - 1);
            } else if let Some(idx) = current {
                sections[idx].push(b);
            }
        }
    }

    // 헤더가 하나도 없으면 첫 번째(최상단·최좌측) 무더기만 그대로 반환한다.
    if sections.is_empty() {
        return piles.into_iter().next().unwrap_or_default();
    }

    // 고정 출력 순서: 스타 저장 → 시작 → 반복
    let mut ordered = Vec::new();
    for header in [BlockKind::StarSave, BlockKind::Start, BlockKind::Repeat] {
        for section in &sections {
            if section[0].block.kind == header {
                ordered.extend_from_slice(section);
            }
        }
    }
    ordered
}

/// 위치 포함 블록을 같은 기둥(무더기) 단위로 나눈다.
/// 무더기는 위 → 아래(같은 높이면 왼쪽 → 오른쪽) 순이고, 무더기 안도 위 → 아래 순이다.
/// - 호출: `bundle_blocks`에서 섹션 분할 전에 호출
pub fn split_into_piles(blocks: &[PositionedBlock]) -> Vec<Vec<PositionedBlock>> {
    if blocks.is_empty() {
        return Vec::new();
    }

    let scales = block_scales(blocks);
    let mut parent: Vec<usize> = (0..blocks.len()).collect();

    // 가로로 겹치고 왼쪽 끝이 가까우며 위아래 간격이 허용 범위인 쌍만 같은 무더기로 잇는다.
    for i in 0..blocks.len() {
        for j in (i + 1)..blocks.len() {
            let a = blocks[i];
            let b = blocks[j];
            if !overlaps_x(a.left(), a.right(), b.left(), b.right()) {
                continue;
            }
            let unit = local_unit(a, b, blocks, &scales);
            if (a.left() - b.left()).abs() >= BUNDLE_MAX_LEFT_OFFSET * unit {
                continue;
            }
            if (a.cy - b.cy).abs() >= BUNDLE_MAX_PITCH * unit {
                continue;
            }
            let root_i = find_root(&mut parent, i);
            let root_j = find_root(&mut parent, j);
            parent[root_i] = root_j;
        }
    }

    // Union-Find 루트별로 블록을 모으고 각 무더기 안을 위 → 아래(같으면 왼쪽 → 오른쪽)로 정렬한다.
    let mut by_root: HashMap<usize, Vec<PositionedBlock>> = HashMap::new();
    for (i, &b) in blocks.iter().enumerate() {
        let root = find_root(&mut parent, i);
        by_root.entry(root).or_default().push(b);
    }

    let mut piles: Vec<Vec<PositionedBlock>> = by_root.into_values().collect();
    for pile in &mut piles {
        pile.sort_by(|a, b| a.cy.total_cmp(&b.cy).then_with(|| a.cx.total_cmp(&b.cx)));
    }

    order_piles(piles)
}

/// Union-Find 루트 탐색(경로 압축 포함).
fn find_root(parent: &mut [usize], i: usize) -> usize {
    if parent[i] == i {
        i
    } else {
        let root = find_root(parent, parent[i]);
        parent[i] = root;
        root
    }
}

/// 상자마다 한 칸 크기를 잰다. 맞물린 이웃이 있으면 그 중심 간격(정확한 한 칸),
/// 없으면 자기 상자 높이를 사용한다.
fn block_scales(blocks: &[PositionedBlock]) -> Vec<f64> {
    blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let mut nearest: Option<f64> = None;
            for (j, other) in blocks.iter().enumerate() {
                if i == j {
                    continue;
                }
                if !overlaps_x(b.left(), b.right(), other.left(), other.right()) {
                    continue;
                }
                let pitch = (other.cy - b.cy).abs();
                let ratio = pitch / ((b.h + other.h) / 2.0);
                if !(LINKED_PITCH_MIN..=LINKED_PITCH_MAX).contains(&ratio) {
                    continue;
                }
                if nearest.is_none_or(|n| pitch < n) {
                    nearest = Some(pitch);
                }
            }
            nearest.unwrap_or(b.h) // 맞물린 이웃이 없으면 상자 높이로 대체
        })
        .collect()
}

/// 두 상자 중간 지점에서 가장 가까운 `UNIT_NEIGHBORS`(5)개 상자 스케일의 중앙값을 구한다.
/// 사진 전체 평균 대신 주변만 참고해 위아래 원근 차이를 흡수한다.
fn local_unit(
    a: PositionedBlock,
    b: PositionedBlock,
    all: &[PositionedBlock],
    scales: &[f64],
) -> f64 {
    let mx = (a.cx + b.cx) / 2.0;
    let my = (a.cy + b.cy) / 2.0;
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|&p, &q| {
        let dp = (all[p].cx - mx).powi(2) + (all[p].cy - my).powi(2);
        let dq = (all[q].cx - mx).powi(2) + (all[q].cy - my).powi(2);
        dp.total_cmp(&dq)
    });
    let sample: Vec<f64> = order
        .into_iter()
        .take(UNIT_NEIGHBORS)
        .map(|i| scales[i])
        .collect();
    median(&sample)
}

/// 무더기 하나의 바운딩 박스 경계 `(left, right, top, bottom)`를 구한다.
fn pile_bounds(pile: &[PositionedBlock]) -> (f64, f64, f64, f64) {
    let mut left = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    let mut top = f64::INFINITY;
    let mut bottom = f64::NEG_INFINITY;
    for b in pile {
        left = left.min(b.left());
        right = right.max(b.right());
        top = top.min(b.top());
        bottom = bottom.max(b.bottom());
    }
    (left, right, top, bottom)
}

/// 위에서부터 훑으며 맨 위 무더기와 세로 높이가 겹치는 무더기들을 한 행(row)으로 모은다.
/// 행 안에서는 가로로 겹치는 무더기끼리 한 세로줄(column)로 묶어 왼쪽부터 배치한다.
fn order_piles(mut remaining: Vec<Vec<PositionedBlock>>) -> Vec<Vec<PositionedBlock>> {
    remaining.sort_by(|a, b| pile_bounds(a).2.total_cmp(&pile_bounds(b).2));
    let mut ordered = Vec::with_capacity(remaining.len());

    while !remaining.is_empty() {
        let row_bottom = pile_bounds(&remaining[0]).3;
        let mut row = Vec::new();
        let mut next_remaining = Vec::new();

        for (idx, pile) in remaining.into_iter().enumerate() {
            if idx == 0 || pile_bounds(&pile).2 < row_bottom {
                row.push(pile); // 맨 위 무더기와 세로가 겹치면 같은 행
            } else {
                next_remaining.push(pile); // 아래쪽 무더기는 다음 행으로 이월
            }
        }
        remaining = next_remaining;

        // 가로로 겹치는 무더기끼리 한 세로줄(column)로 모은다(위 → 아래 순서는 이미 유지됨).
        let mut columns: Vec<Vec<Vec<PositionedBlock>>> = Vec::new();
        for pile in row {
            let (p_left, p_right, _, _) = pile_bounds(&pile);
            let matched_col = columns.iter_mut().find(|col| {
                col.iter().any(|q| {
                    let (q_left, q_right, _, _) = pile_bounds(q);
                    overlaps_x(p_left, p_right, q_left, q_right)
                })
            });
            if let Some(col) = matched_col {
                col.push(pile);
            } else {
                columns.push(vec![pile]);
            }
        }

        // 세로줄은 왼쪽 경계(left)가 작은 순으로 정렬한다.
        columns.sort_by(|a, b| {
            let a_left = a
                .iter()
                .map(|p| pile_bounds(p).0)
                .fold(f64::INFINITY, f64::min);
            let b_left = b
                .iter()
                .map(|p| pile_bounds(p).0)
                .fold(f64::INFINITY, f64::min);
            a_left.total_cmp(&b_left)
        });

        for col in columns {
            ordered.extend(col);
        }
    }

    ordered
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Instrument, Plate};

    /// 'classId,cx,cy,w,h;...' 형식의 실기 촬영 좌표를 `Detection` 목록으로 파싱한다.
    fn parse_log(log: &str) -> Vec<Detection> {
        log.split(';')
            .map(|item| {
                let v: Vec<&str> = item.split(',').collect();
                Detection {
                    class_id: v[0].parse().unwrap(),
                    cx: v[1].parse().unwrap(),
                    cy: v[2].parse().unwrap(),
                    w: v[3].parse().unwrap(),
                    h: v[4].parse().unwrap(),
                    confidence: 1.0,
                }
            })
            .collect()
    }

    /// 실기 로그를 번들링한 뒤 클래스 ID 시퀀스만 추출한다.
    fn bundle_ids(log: &str) -> Vec<u8> {
        detections_to_blocks(&parse_log(log))
            .into_iter()
            .filter_map(Block::to_id)
            .collect()
    }

    /// 테스트용 60클래스 상자 생성 도우미(좌상단 기준).
    fn box_at(class_id: u8, left: f64, top: f64) -> Detection {
        let (w, h) = (100.0, 40.0);
        Detection {
            class_id,
            cx: left + w / 2.0,
            cy: top + h / 2.0,
            w,
            h,
            confidence: 1.0,
        }
    }

    /// 테스트용 모델 독립 `PositionedBlock` 생성 도우미(좌상단 기준).
    fn positioned_at(block: Block, left: f64, top: f64) -> PositionedBlock {
        let (w, h) = (100.0, 40.0);
        PositionedBlock {
            block,
            cx: left + w / 2.0,
            cy: top + h / 2.0,
            w,
            h,
            confidence: 1.0,
        }
    }

    #[test]
    fn empty_input_returns_empty() {
        assert!(bundle_blocks(&[]).is_empty());
        assert!(detections_to_blocks(&[]).is_empty());
    }

    #[test]
    fn real_capture_ten_block_tower_preserves_star_start_repeat_order() {
        // 실기 로그 1: 10칸 탑은 스타 저장 → 시작 → 반복 순서 그대로
        let log = "51,218.6188,299.3479,80.6291,21.4692;\
                   48,195.3062,196.2452,65.1594,22.1944;\
                   50,188.9312,107.6156,49.2780,24.0685;\
                   29,222.1729,131.4354,100.0425,24.3727;\
                   47,206.8013,319.1635,79.4084,22.6113;\
                   49,195.9456,259.1544,64.1261,21.8180;\
                   54,217.6349,339.0367,85.9872,21.9233;\
                   37,231.7449,154.7567,121.1417,20.2496;\
                   1,214.3732,217.7593,76.7860,20.5655;\
                   45,206.3554,279.4602,82.8031,21.3743";
        assert_eq!(bundle_ids(log), vec![50, 29, 37, 48, 1, 49, 45, 51, 47, 54]);
    }

    #[test]
    fn real_capture_repeat_on_left_reorders_to_start_then_repeat() {
        // 실기 로그 3: 반복 탑이 왼쪽에 있어도 시작 → 반복 순서로 정리
        let log = "49,133.2267,205.8376,58.4324,16.4809;\
                   48,255.0916,206.4116,55.5702,18.4674;\
                   45,142.5135,222.0522,71.6962,15.4010;\
                   1,269.5835,222.4770,70.0231,15.7809;\
                   20,163.0432,237.2566,91.4407,14.6905";
        assert_eq!(bundle_ids(log), vec![48, 1, 49, 45, 20]);
    }

    #[test]
    fn real_capture_single_gap_stays_connected_but_three_gaps_splits() {
        // 로그 7: 가운데 한 칸 빈 곳은 잇는다
        let one_gap = "48,142.4087,145.1608,98.6992,40.4087;\
                       1,168.8902,185.0222,136.6561,48.5430;\
                       20,200.0508,264.3802,214.1813,34.0476";
        assert_eq!(bundle_ids(one_gap), vec![48, 1, 20]);

        // 추가 촬영 B: 세 칸 떨어진 블록은 묶음 밖으로 빠진다
        let three_gaps = "48,156.2841,164.7188,101.2752,35.2093;\
                          1,185.9157,198.7960,105.3868,34.1658;\
                          20,210.6053,306.9952,186.0610,35.0678";
        assert_eq!(bundle_ids(three_gaps), vec![48, 1]);
    }

    #[test]
    fn real_capture_no_headers_keeps_top_left_pile_only() {
        // 실측 4: 헤더가 하나도 없으면 맨 위 왼쪽 무더기만 남는다
        let log = "11,251.9162,227.3627,53.3381,16.7848;\
                   1,246.3883,214.4214,46.7699,16.6249;\
                   20,164.4470,198.3119,71.1152,14.1098;\
                   2,247.2118,265.1827,43.7306,13.4675;\
                   5,247.5701,201.5149,48.7053,14.5654;\
                   3,246.6248,240.4626,50.2492,13.9942;\
                   29,162.0915,248.5813,55.6623,14.0429;\
                   13,245.9702,251.8463,51.0542,15.8804";
        assert_eq!(bundle_ids(log), vec![20]);
    }

    #[test]
    fn blocks_above_start_or_detached_are_dropped() {
        // 시작 블록 위에 붙은 블록과 옆에 떨어진 블록은 제외된다
        let dets = vec![
            box_at(1, 100.0, 100.0),  // 시작 위 고아 블록 → 제외
            box_at(48, 100.0, 140.0), // 시작
            box_at(20, 100.0, 180.0), // 기타 2단계
            box_at(2, 400.0, 120.0),  // 옆에 떨어진 블록 → 제외
        ];
        let ids: Vec<u8> = detections_to_blocks(&dets)
            .into_iter()
            .filter_map(Block::to_id)
            .collect();
        assert_eq!(ids, vec![48, 20]);
    }

    #[test]
    fn detections_to_blocks_filters_invalid_ids_and_converts() {
        let dets = vec![
            box_at(48, 100.0, 100.0), // 시작
            box_at(99, 100.0, 120.0), // 유효 범위 밖 → 무시
            box_at(1, 100.0, 140.0),  // 드럼 1단계
        ];
        let blocks = detections_to_blocks(&dets);
        assert_eq!(
            blocks,
            vec![
                Block {
                    kind: BlockKind::Start,
                    plate: None,
                },
                Block {
                    kind: BlockKind::Instrument(Instrument::Drum),
                    plate: Some(Plate::Level1),
                },
            ]
        );
    }

    #[test]
    fn bundle_blocks_works_directly_with_domain_blocks() {
        // 20클래스 분리 모델(몸통+칩 짝짓기) 경로처럼 PositionedBlock을 직접 넘겨도 동일하게 정렬된다
        let start = Block {
            kind: BlockKind::Start,
            plate: None,
        };
        let drum_up = Block {
            kind: BlockKind::Instrument(Instrument::Drum),
            plate: Some(Plate::Up),
        };
        let star_save = Block {
            kind: BlockKind::StarSave,
            plate: None,
        };
        let piano_empty = Block {
            kind: BlockKind::Instrument(Instrument::Piano),
            plate: None,
        };

        let input = vec![
            positioned_at(start, 100.0, 100.0),       // 좌열: 시작
            positioned_at(drum_up, 100.0, 140.0),     // 좌열: 드럼 +
            positioned_at(star_save, 300.0, 100.0),   // 우열: 스타 저장
            positioned_at(piano_empty, 300.0, 140.0), // 우열: 빈 피아노
        ];

        let got: Vec<Block> = bundle_blocks(&input).into_iter().map(|p| p.block).collect();
        assert_eq!(got, vec![star_save, piano_empty, start, drum_up]);
    }
}
