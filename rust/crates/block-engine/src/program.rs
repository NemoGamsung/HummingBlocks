//! 순차 인터프리터 파싱 패스(`BlockProgram`) — 블록 정규화, 점프 테이블, 구조 검증.

use std::ops::Range;

use crate::model::{Block, BlockKind, Plate};

/// 기울기·버튼 조건 분기 방향.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Left,  // 왼쪽 기울기 (ifleft)
    Right, // 오른쪽 기울기 (ifright)
    Else,  // 기본/그 외 (else)
}

/// 한 본문(START 또는 LOOP)을 조건 헤더 기준으로 나눈 갈래 구간 표.
/// `common`은 헤더 직후부터 첫 조건 헤더 직전까지의 공통 구간이다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchTable {
    pub common: Range<usize>,             // 조건 헤더 이전 공통 구간
    pub left: Option<Range<usize>>,       // ifleft 갈래 구간
    pub right: Option<Range<usize>>,      // ifright 갈래 구간
    pub else_range: Option<Range<usize>>, // else 갈래 구간
}

/// START/LOOP 본문 위치, 갈래 표, STAR 정의 구간 모음.
/// 실행 패스(`SequentialRunner`)는 이 표만 조회하고 토큰을 다시 탐색하지 않는다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpTable {
    pub start_body: Option<Range<usize>>,
    pub loop_body: Option<Range<usize>>,
    pub start_branches: Option<BranchTable>,
    pub loop_branches: Option<BranchTable>,
    pub star_defs: Vec<Range<usize>>,
}

/// 연주를 막는 구조 오류 코드.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockProgramErrorCode {
    MultiplePlays,             // 시작 헤더 2개 이상
    MultipleLoops,             // 반복 헤더 2개 이상
    MultipleStars,             // 스타 저장 헤더 2개 이상
    NoPlayAndLoop,             // 시작·반복 헤더가 모두 없음
    ElseWithoutIf,             // ifleft/ifright 없이 else만 존재
    StarUsedWithoutDefinition, // 스타 저장 없이 스타 실행 사용
}

/// 연주는 가능하지만 사용자에게 알려야 하는 구조 경고 코드.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockProgramWarningCode {
    EmptyBody,                 // 시작·반복 본문이 모두 비어 있음
    OperationBeforeInitialize, // 같은 악기 숫자 지정보다 연산 블록이 먼저 등장
    StarDefinedWithoutUse,     // 스타 저장은 있으나 스타 실행이 없음
}

/// 파싱·정규화가 끝난 불변 블록 프로그램.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockProgram {
    /// 정규화된 블록 시퀀스 — `[고아 블록, STAR 정의들, START, LOOP]` 순으로 재배열.
    pub program: Vec<Block>,
    /// 첫 구조 헤더 이전 고아 블록 구간 — 실행 바디에서 제외.
    pub orphan_range: Range<usize>,
    pub jump_table: JumpTable,
    pub errors: Vec<BlockProgramErrorCode>,
    pub warnings: Vec<BlockProgramWarningCode>,
}

impl BlockProgram {
    /// 블록 목록을 파싱·정규화하고 점프 테이블과 오류/경고를 계산한다.
    /// - 호출: 악보 진단 완료 후 `SequentialRunner::new`에 넘길 프로그램을 생성할 때 사용
    pub fn parse(input: &[Block]) -> Self {
        let header_positions: Vec<usize> = input
            .iter()
            .enumerate()
            .filter(|(_, b)| is_structure_header(b.kind))
            .map(|(i, _)| i)
            .collect();

        let orphan_end = header_positions.first().copied().unwrap_or(input.len());

        // 구조 헤더별 세그먼트 추출
        let mut segments: Vec<(BlockKind, Range<usize>)> =
            Vec::with_capacity(header_positions.len());
        for s in 0..header_positions.len() {
            let start = header_positions[s];
            let end = if s + 1 < header_positions.len() {
                header_positions[s + 1]
            } else {
                input.len()
            };
            segments.push((input[start].kind, start..end));
        }

        // 열 배치는 실행 의미가 없으므로 [고아, STAR 정의들, START, LOOP] 순으로 정규화한다.
        let mut normalized = Vec::with_capacity(input.len());
        normalized.extend_from_slice(&input[0..orphan_end]);
        let orphan_range = 0..normalized.len();

        let mut star_defs = Vec::new();
        let mut first_start_body: Option<Range<usize>> = None;
        let mut first_loop_body: Option<Range<usize>> = None;

        for kind in [BlockKind::StarSave, BlockKind::Start, BlockKind::Repeat] {
            for (seg_kind, seg_range) in &segments {
                if *seg_kind != kind {
                    continue;
                }
                let header_new_idx = normalized.len();
                normalized.extend_from_slice(&input[seg_range.clone()]);
                let body = (header_new_idx + 1)..normalized.len();
                match kind {
                    BlockKind::StarSave => star_defs.push(body),
                    BlockKind::Start => {
                        first_start_body.get_or_insert(body);
                    }
                    BlockKind::Repeat => {
                        first_loop_body.get_or_insert(body);
                    }
                    _ => unreachable!(),
                }
            }
        }

        let start_branches = first_start_body
            .as_ref()
            .map(|b| build_branch_table(&normalized, b));
        let loop_branches = first_loop_body
            .as_ref()
            .map(|b| build_branch_table(&normalized, b));

        // 구조 오류 및 경고 검증
        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        let play_count = input.iter().filter(|b| b.kind == BlockKind::Start).count();
        let loop_count = input.iter().filter(|b| b.kind == BlockKind::Repeat).count();
        let star_count = input
            .iter()
            .filter(|b| b.kind == BlockKind::StarSave)
            .count();

        if play_count > 1 {
            errors.push(BlockProgramErrorCode::MultiplePlays);
        }
        if loop_count > 1 {
            errors.push(BlockProgramErrorCode::MultipleLoops);
        }
        if star_count > 1 {
            errors.push(BlockProgramErrorCode::MultipleStars);
        }
        if play_count == 0 && loop_count == 0 {
            errors.push(BlockProgramErrorCode::NoPlayAndLoop);
        }

        for table in [start_branches.as_ref(), loop_branches.as_ref()]
            .into_iter()
            .flatten()
        {
            if table.else_range.is_some() && table.left.is_none() && table.right.is_none() {
                errors.push(BlockProgramErrorCode::ElseWithoutIf);
            }
        }

        check_operation_init(&normalized, &mut warnings);

        let has_star_use = normalized.iter().any(|b| b.kind == BlockKind::StarRun);
        if has_star_use && star_count == 0 {
            errors.push(BlockProgramErrorCode::StarUsedWithoutDefinition);
        }
        if star_count > 0 && !has_star_use {
            warnings.push(BlockProgramWarningCode::StarDefinedWithoutUse);
        }

        let start_empty = first_start_body.as_ref().is_none_or(Range::is_empty);
        let loop_empty = first_loop_body.as_ref().is_none_or(Range::is_empty);
        if (first_start_body.is_some() || first_loop_body.is_some()) && start_empty && loop_empty {
            warnings.push(BlockProgramWarningCode::EmptyBody);
        }

        Self {
            program: normalized,
            orphan_range,
            jump_table: JumpTable {
                start_body: first_start_body,
                loop_body: first_loop_body,
                start_branches,
                loop_branches,
                star_defs,
            },
            errors,
            warnings,
        }
    }

    /// 구조 오류가 없어 연주 가능한 프로그램인지 반환한다.
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }

    /// 현재 프로그램 카운터(`pc`)가 조건 헤더(`ifleft`/`ifright`/`else`)를 가리키는지 판정한다.
    pub fn is_condition_header_at(&self, pc: usize) -> bool {
        self.program
            .get(pc)
            .is_some_and(|b| is_condition_header(b.kind))
    }

    /// 방향에 해당하는 갈래 구간을 반환한다. `Left`/`Right` 갈래가 없으면 `else`로 폴백한다.
    pub fn branch_range(table: Option<&BranchTable>, direction: Direction) -> Option<Range<usize>> {
        let t = table?;
        match direction {
            Direction::Left => t.left.clone().or_else(|| t.else_range.clone()),
            Direction::Right => t.right.clone().or_else(|| t.else_range.clone()),
            Direction::Else => t.else_range.clone(),
        }
    }
}

/// 구조 헤더(`Start`, `Repeat`, `StarSave`) 여부.
pub(crate) fn is_structure_header(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Start | BlockKind::Repeat | BlockKind::StarSave
    )
}

/// 조건 헤더(`IfLeft`, `IfRight`, `Else`) 여부.
pub(crate) fn is_condition_header(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::IfLeft | BlockKind::IfRight | BlockKind::Else
    )
}

/// 연산 판(`Up`, `Down`, `Keep`, `Reset`) 여부.
pub(crate) fn is_operation_plate(plate: Option<Plate>) -> bool {
    matches!(
        plate,
        Some(Plate::Up | Plate::Down | Plate::Keep | Plate::Reset)
    )
}

/// 본문 구간을 공통부(`common`)와 조건 갈래(`left`/`right`/`else`)로 분할한다.
fn build_branch_table(blocks: &[Block], body: &Range<usize>) -> BranchTable {
    let first_cond = (body.start..body.end)
        .find(|&i| is_condition_header(blocks[i].kind))
        .unwrap_or(body.end);
    let common = body.start..first_cond;

    let mut left = None;
    let mut right = None;
    let mut else_range = None;

    let mut i = first_cond;
    while i < body.end {
        let header = blocks[i].kind;
        let mut j = i + 1;
        while j < body.end && !is_condition_header(blocks[j].kind) {
            j += 1;
        }
        let range = (i + 1)..j;
        match header {
            BlockKind::IfLeft => left = Some(range),
            BlockKind::IfRight => right = Some(range),
            BlockKind::Else => else_range = Some(range),
            _ => {}
        }
        i = j;
    }

    BranchTable {
        common,
        left,
        right,
        else_range,
    }
}

/// 연산 블록이 같은 악기의 숫자 블록보다 먼저 등장하면 경고를 추가한다.
/// 스타 저장 안 숫자는 인정하지 않으며, 조건부 안에서는 갈래-로컬 또는 공통부 초기화만 인정한다.
fn check_operation_init(blocks: &[Block], warnings: &mut Vec<BlockProgramWarningCode>) {
    let mut global_direct_init = [false; 5];
    let mut main_init = [false; 5];
    let mut branch_init = [false; 5];
    let mut in_conditional = false;
    let mut in_star_def = false;

    for b in blocks {
        if is_structure_header(b.kind) {
            in_conditional = false;
            in_star_def = b.kind == BlockKind::StarSave;
            continue;
        }
        if is_condition_header(b.kind) {
            in_conditional = true;
            branch_init = [false; 5];
            continue;
        }
        if in_star_def {
            continue;
        }
        let BlockKind::Instrument(inst) = b.kind else {
            continue;
        };
        let idx = inst.to_index() as usize;
        if !is_operation_plate(b.plate) {
            global_direct_init[idx] = true;
            if in_conditional {
                branch_init[idx] = true;
            } else {
                main_init[idx] = true;
            }
        } else {
            let ok = if in_conditional {
                branch_init[idx] || main_init[idx]
            } else {
                global_direct_init[idx]
            };
            if !ok {
                warnings.push(BlockProgramWarningCode::OperationBeforeInitialize);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(ids: &[u8]) -> Vec<Block> {
        ids.iter().map(|&id| Block::from_id(id).unwrap()).collect()
    }

    #[test]
    fn normalizes_segment_order_to_star_start_loop() {
        // 입력 순서: [loop(49), 2guitar(20), play(48), 1drum(1), star(50), 3piano(30)]
        let prog = BlockProgram::parse(&blocks(&[49, 20, 48, 1, 50, 30]));
        assert!(prog.is_valid());
        let norm_ids: Vec<u8> = prog.program.iter().filter_map(|b| b.to_id()).collect();
        assert_eq!(norm_ids, vec![50, 30, 48, 1, 49, 20]);
        assert_eq!(prog.jump_table.star_defs, vec![1..2]);
        assert_eq!(prog.jump_table.start_body, Some(3..4));
        assert_eq!(prog.jump_table.loop_body, Some(5..6));
    }

    #[test]
    fn builds_branch_table_and_fallbacks_to_else() {
        // [play(48), 1drum(1), ifleft(45), 2guitar(20), else(47), 3piano(30)]
        let prog = BlockProgram::parse(&blocks(&[48, 1, 45, 20, 47, 30]));
        assert!(prog.is_valid());
        let bt = prog.jump_table.start_branches.as_ref().unwrap();
        assert_eq!(bt.common, 1..2);
        assert_eq!(bt.left, Some(3..4));
        assert_eq!(bt.right, None);
        assert_eq!(bt.else_range, Some(5..6));

        // Right 갈래가 없으면 else로 폴백
        assert_eq!(
            BlockProgram::branch_range(Some(bt), Direction::Right),
            Some(5..6)
        );
    }

    #[test]
    fn detects_structural_errors_and_warnings() {
        // 시작·반복 없음 + 스타 사용
        let p1 = BlockProgram::parse(&blocks(&[53]));
        assert!(!p1.is_valid());
        assert!(p1.errors.contains(&BlockProgramErrorCode::NoPlayAndLoop));
        assert!(p1
            .errors
            .contains(&BlockProgramErrorCode::StarUsedWithoutDefinition));

        // 초기화 전 연산 + 스타 미사용 경고
        let p2 = BlockProgram::parse(&blocks(&[50, 1, 48, 5]));
        assert!(p2.is_valid());
        assert!(p2
            .warnings
            .contains(&BlockProgramWarningCode::OperationBeforeInitialize));
        assert!(p2
            .warnings
            .contains(&BlockProgramWarningCode::StarDefinedWithoutUse));
    }
}
