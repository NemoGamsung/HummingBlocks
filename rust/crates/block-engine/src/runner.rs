//! `pc` 기반 pull 순차 인터프리터(`SequentialRunner`).
//!
//! 연주 엔진이 다음 마디를 요청할 때마다 현재 위치(`pc`)에서 조건 분기·악기 연산·
//! STAR 서브그룹 원자 병합을 계산해 `Vec<RunnerMeasure>`를 반환한다.

use std::ops::Range;

use crate::model::{BlockKind, Instrument, Plate};
use crate::program::{is_condition_header, BlockProgram, Direction};

/// 마디에 적용된 연산 종류(UI 버프 효과 표시용).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpKind {
    Plus,  // 레벨 +1
    Minus, // 레벨 -1
    Keep,  // 현재 레벨 유지 (play)
    Reset, // 최초 지정 레벨로 복귀 (stop)
}

/// 실행 패스가 반환하는 연주 1마디 단위.
/// 악기 5종 상태를 `HashMap` 대신 스택 배열 `[_; 5]`로 보관해 힙 할당을 최소화한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunnerMeasure {
    /// 악기 인덱스(0..5)별 재생 레벨(0..=4). `None`이면 이 마디에 해당 악기 없음.
    pub levels: [Option<u8>; 5],
    /// 별 확장으로 병합된 악기 마스크.
    pub star_types: [bool; 5],
    /// 빈 스타 저장을 부른 스타 실행이 이 마디에 있었는지 여부.
    pub star_used: bool,
    /// 이 마디에서 연산 블록이 걸린 악기별 연산 종류.
    pub ops: [Option<OpKind>; 5],
}

impl RunnerMeasure {
    /// 이 마디에 스타 효과가 포함되었는지 반환한다.
    pub fn is_star(&self) -> bool {
        self.star_used || self.star_types.iter().any(|&v| v)
    }

    /// 특정 악기의 이 마디 재생 레벨을 조회한다.
    pub fn level_of(&self, inst: Instrument) -> Option<u8> {
        self.levels[inst.to_index() as usize]
    }
}

/// `BlockProgram`을 한 멈춤 지점씩 pull 방식으로 실행하는 순차 인터프리터.
#[derive(Debug, Clone)]
pub struct SequentialRunner {
    program: BlockProgram,
    pub pc: usize,
    pub inst_current_level: [u8; 5], // 악기별 현재 레벨 (0..=4)
    pub inst_reset_level: [u8; 5],   // 악기별 최초 직접 지정 레벨 (stop 복귀 기준)
    inst_reset_fixed: [bool; 5],
    /// STAR 정의 항목(중복 타입 포함, 정의 순서 유지).
    star_defs: Vec<(Instrument, u8)>,
    /// 중복 타입 기준 서브그룹의 연속 인덱스 구간(생성 시 1회 사전 계산, 실행 중 힙 할당 0).
    star_subgroup_ranges: Vec<Range<usize>>,
    /// `star_defs`와 같은 길이·순서로 대응하는 현재 레벨.
    star_levels: Vec<u8>,
    open_levels: [Option<u8>; 5],
    open_star_types: [bool; 5],
    open_ops: [Option<OpKind>; 5],
    open_star_used: bool,
    pub ended: bool,
    /// 완결된 본문 사이클 수(사이클 경계 판정용).
    pub completed_cycles: usize,
    /// 이번 호출에서 실제 콘텐츠를 소유한 조건 갈래(폴백 시 입력 방향과 다를 수 있음).
    pub last_consumed_direction: Option<Direction>,
}

impl SequentialRunner {
    /// 파싱된 `BlockProgram`으로 러너를 초기화한다.
    pub fn new(program: BlockProgram) -> Self {
        let star_defs = collect_star_defs(&program);
        let star_subgroup_ranges = compute_star_subgroup_ranges(&star_defs);
        let mut runner = Self {
            program,
            pc: 0,
            inst_current_level: [0; 5],
            inst_reset_level: [0; 5],
            inst_reset_fixed: [false; 5],
            star_levels: Vec::new(),
            star_defs,
            star_subgroup_ranges,
            open_levels: [None; 5],
            open_star_types: [false; 5],
            open_ops: [None; 5],
            open_star_used: false,
            ended: false,
            completed_cycles: 0,
            last_consumed_direction: None,
        };
        runner.reset();
        runner
    }

    /// 내부 불변 `BlockProgram` 참조를 반환한다.
    pub fn program(&self) -> &BlockProgram {
        &self.program
    }

    /// 모든 실행 상태를 파싱 직후 초기 상태로 되돌린다.
    pub fn reset(&mut self) {
        self.pc = self
            .program
            .jump_table
            .start_body
            .as_ref()
            .or(self.program.jump_table.loop_body.as_ref())
            .map_or(0, |r| r.start);
        self.inst_current_level = [0; 5];
        self.inst_reset_level = [0; 5];
        self.inst_reset_fixed = [false; 5];
        self.star_levels = self.star_defs.iter().map(|&(_, lvl)| lvl).collect();
        self.clear_open_measure();
        self.ended = !self.program.is_valid();
        self.completed_cycles = 0;
        self.last_consumed_direction = None;
    }

    /// 현재 `pc`가 조건 헤더 바로 앞이라 방향 입력이 필요한지 반환한다.
    pub fn require_input(&self) -> bool {
        self.program.is_condition_header_at(self.pc)
    }

    /// 스타 정의 시점의 악기별 초기 레벨 스냅샷(중복 타입은 최초 항목 채택).
    pub fn star_reset_levels(&self) -> [Option<u8>; 5] {
        let mut out = [None; 5];
        for &(inst, lvl) in &self.star_defs {
            let slot = &mut out[inst.to_index() as usize];
            if slot.is_none() {
                *slot = Some(lvl);
            }
        }
        out
    }

    /// 현재 스타 악기별 레벨 스냅샷(중복 타입은 최초 항목 채택).
    pub fn star_current_levels(&self) -> [Option<u8>; 5] {
        let mut out = [None; 5];
        for (i, &(inst, _)) in self.star_defs.iter().enumerate() {
            let slot = &mut out[inst.to_index() as usize];
            if slot.is_none() {
                *slot = Some(self.star_levels[i]);
            }
        }
        out
    }

    /// 다음 `get_play_data` 호출이 조건 헤더에서 방향을 소비하는지 상태를 바꾸지 않고 예측한다.
    /// - 호출: 연주 스케줄러에서 조건 직전 마디에만 기울기 입력 게이트를 열 때 사용
    pub fn next_pull_needs_direction(&self) -> bool {
        if self.ended {
            return false;
        }
        if self.program.is_condition_header_at(self.pc) {
            return true;
        }

        let jt = &self.program.jump_table;
        let in_start = jt.start_body.as_ref().is_some_and(|r| self.pc < r.end);
        let Some(body) = (if in_start {
            jt.start_body.as_ref()
        } else {
            jt.loop_body.as_ref()
        }) else {
            return false;
        };

        let mut occupied = [false; 5];
        for (i, lvl) in self.open_levels.iter().enumerate() {
            occupied[i] = lvl.is_some();
        }

        for cursor in self.pc..body.end {
            let b = self.program.program[cursor];
            if is_condition_header(b.kind) {
                return true; // 마디 닫힘 없이 조건 헤더 도달
            }
            match b.kind {
                BlockKind::StarRun => {
                    for &(inst, _) in &self.star_defs {
                        let idx = inst.to_index() as usize;
                        if occupied[idx] {
                            return false; // 충돌 = 조건 전에 마디 닫힘
                        }
                        occupied[idx] = true;
                    }
                }
                BlockKind::Instrument(inst) => {
                    let idx = inst.to_index() as usize;
                    if occupied[idx] {
                        return false; // 같은 악기 재등장 = 마디 닫힘
                    }
                    occupied[idx] = true;
                }
                _ => {}
            }
        }
        false
    }

    /// 다음 멈춤 지점(조건 헤더·본문 끝·프로그램 종료)까지 실행해 마디 목록을 반환한다.
    /// - `None`: 프로그램이 종료됨
    /// - `Some(vec![])`: 조건 헤더 앞인데 방향(`direction`)이 `None`이라 입력 대기 중
    pub fn get_play_data(&mut self, direction: Option<Direction>) -> Option<Vec<RunnerMeasure>> {
        if self.ended {
            return None;
        }

        self.last_consumed_direction = None;

        // 조건 헤더 앞인데 방향 미확정이면 상태를 건드리지 않고 빈 벡터 반환
        if self.program.is_condition_header_at(self.pc) && direction.is_none() {
            return Some(Vec::new());
        }

        let mut measures = Vec::new();
        let mut active_branch_end: Option<usize> = None;
        let mut body_end_pc: Option<usize> = None;

        if self.program.is_condition_header_at(self.pc) {
            let (branch_end, body_end) = self.resolve_conditional_branch(direction.unwrap());
            active_branch_end = branch_end;
            body_end_pc = Some(body_end);
        }

        loop {
            if let Some(end) = active_branch_end {
                if self.pc == end {
                    self.pc = body_end_pc.unwrap(); // 나머지 갈래 건너뛰고 본문 끝으로
                    active_branch_end = None;
                }
            }

            let at_start_end = self
                .program
                .jump_table
                .start_body
                .as_ref()
                .is_some_and(|r| self.pc == r.end);
            let at_loop_end = self
                .program
                .jump_table
                .loop_body
                .as_ref()
                .is_some_and(|r| self.pc == r.end);

            if at_start_end || at_loop_end {
                let loop_start = self.program.jump_table.loop_body.as_ref().map(|r| r.start);
                self.close_open_measure(&mut measures);
                if at_start_end {
                    if let Some(start) = loop_start {
                        self.pc = start;
                    } else {
                        self.ended = true;
                    }
                } else {
                    self.pc = loop_start.unwrap(); // 루프 사이클 재시작
                }
                if measures.is_empty() {
                    // 빈 사이클 = 무음 마디 1개로 스케줄러 공회전 방지
                    measures.push(RunnerMeasure::default());
                }
                self.completed_cycles += 1;
                return Some(measures);
            }

            if self.program.is_condition_header_at(self.pc) {
                // 닫힌 마디가 없고 유효 방향이 있으면 즉시 분기 진입, 아니면 멈춤 지점 반환
                if measures.is_empty() {
                    if let Some(dir) = direction {
                        let (branch_end, body_end) = self.resolve_conditional_branch(dir);
                        active_branch_end = branch_end;
                        body_end_pc = Some(body_end);
                        continue;
                    }
                }
                return Some(measures);
            }

            let block = self.program.program[self.pc];
            match block.kind {
                BlockKind::StarRun => {
                    self.apply_star_op(block.plate);
                    let op_kind = plate_to_op(block.plate);
                    self.merge_star_instruments(&mut measures, op_kind);
                    if self.star_defs.is_empty() {
                        self.open_star_used = true;
                    }
                }
                BlockKind::Instrument(inst) => {
                    let idx = inst.to_index() as usize;
                    let level = self.apply_instrument_op(idx, block.plate);
                    if self.open_levels[idx].is_some() {
                        self.close_open_measure(&mut measures); // 같은 악기 재등장 = 새 마디
                    }
                    self.open_levels[idx] = Some(level);
                    self.open_ops[idx] = plate_to_op(block.plate);
                }
                _ => {}
            }
            self.pc += 1;
        }
    }

    fn resolve_conditional_branch(&mut self, direction: Direction) -> (Option<usize>, usize) {
        let jt = &self.program.jump_table;
        let in_start = jt.start_body.as_ref().is_some_and(|r| self.pc < r.end);
        let (body, table) = if in_start {
            (jt.start_body.as_ref().unwrap(), jt.start_branches.as_ref())
        } else {
            (jt.loop_body.as_ref().unwrap(), jt.loop_branches.as_ref())
        };
        let body_end_pc = body.end;
        let Some(branch) = BlockProgram::branch_range(table, direction) else {
            self.last_consumed_direction = None;
            self.pc = body_end_pc; // 갈래 없음: 본문 끝으로 건너뜀
            return (None, body_end_pc);
        };

        let t = table.unwrap();
        self.last_consumed_direction = if t.left.as_ref() == Some(&branch) {
            Some(Direction::Left)
        } else if t.right.as_ref() == Some(&branch) {
            Some(Direction::Right)
        } else {
            Some(Direction::Else)
        };
        self.pc = branch.start;
        (Some(branch.end), body_end_pc)
    }

    fn close_open_measure(&mut self, measures: &mut Vec<RunnerMeasure>) {
        let has_any = self.open_levels.iter().any(Option::is_some) || self.open_star_used;
        if !has_any {
            return;
        }
        measures.push(RunnerMeasure {
            levels: self.open_levels,
            star_types: self.open_star_types,
            star_used: self.open_star_used,
            ops: self.open_ops,
        });
        self.clear_open_measure();
    }

    fn clear_open_measure(&mut self) {
        self.open_levels = [None; 5];
        self.open_star_types = [false; 5];
        self.open_ops = [None; 5];
        self.open_star_used = false;
    }

    /// STAR 정의를 사전 계산된 서브그룹 구간 단위로 원자 배치한다(실행 중 힙 할당 0).
    /// 첫 서브그룹은 열린 마디와 충돌 없을 때만 합류하며, 메인 `inst_current_level`은 건드리지 않는다.
    fn merge_star_instruments(
        &mut self,
        measures: &mut Vec<RunnerMeasure>,
        op_kind: Option<OpKind>,
    ) {
        let group_count = self.star_subgroup_ranges.len();
        for group_idx in 0..group_count {
            let range = self.star_subgroup_ranges[group_idx].clone();
            let needs_new = group_idx > 0
                || range
                    .clone()
                    .any(|i| self.open_levels[self.star_defs[i].0.to_index() as usize].is_some());
            if needs_new {
                self.close_open_measure(measures);
            }
            for i in range {
                let idx = self.star_defs[i].0.to_index() as usize;
                self.open_levels[idx] = Some(self.star_levels[i]);
                self.open_star_types[idx] = true;
                self.open_ops[idx] = op_kind;
            }
        }
    }

    fn apply_instrument_op(&mut self, idx: usize, plate: Option<Plate>) -> u8 {
        if let Some(level) = plate_to_direct_level(plate) {
            self.inst_current_level[idx] = level;
            if !self.inst_reset_fixed[idx] {
                // 해당 악기의 최초 직접 지정 레벨을 stop 복귀 기준으로 고정한다.
                self.inst_reset_level[idx] = level;
                self.inst_reset_fixed[idx] = true;
            }
            return level;
        }

        let current = self.inst_current_level[idx];
        let next = match plate {
            Some(Plate::Up) => current.saturating_add(1).min(4),
            Some(Plate::Down) => current.saturating_sub(1),
            Some(Plate::Reset) => self.inst_reset_level[idx],
            Some(Plate::Keep) => current,
            _ => current,
        };
        self.inst_current_level[idx] = next;
        next
    }

    fn apply_star_op(&mut self, plate: Option<Plate>) {
        if let Some(level) = plate_to_direct_level(plate) {
            // STAR_0~4: 그룹 전체를 동일 레벨로 일괄 설정
            self.star_levels.fill(level);
            return;
        }
        match plate {
            Some(Plate::Up) => {
                for v in &mut self.star_levels {
                    *v = v.saturating_add(1).min(4);
                }
            }
            Some(Plate::Down) => {
                for v in &mut self.star_levels {
                    *v = v.saturating_sub(1);
                }
            }
            Some(Plate::Reset) => {
                for (i, &(_, init_lvl)) in self.star_defs.iter().enumerate() {
                    self.star_levels[i] = init_lvl;
                }
            }
            Some(Plate::Keep) => {} // 직전 레벨 유지 (no-op)
            _ => {}
        }
    }
}

fn collect_star_defs(program: &BlockProgram) -> Vec<(Instrument, u8)> {
    let mut defs = Vec::new();
    for range in &program.jump_table.star_defs {
        for &b in &program.program[range.clone()] {
            if let BlockKind::Instrument(inst) = b.kind {
                let lvl = plate_to_direct_level(b.plate).unwrap_or(1);
                defs.push((inst, lvl));
            }
        }
    }
    defs
}

/// 정의 항목을 같은 타입 재등장 기준의 연속 인덱스 구간(`Range<usize>`)으로 사전 분할한다.
fn compute_star_subgroup_ranges(star_defs: &[(Instrument, u8)]) -> Vec<Range<usize>> {
    if star_defs.is_empty() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut start = 0;
    let mut seen = [false; 5];

    for (i, &(inst, _)) in star_defs.iter().enumerate() {
        let idx = inst.to_index() as usize;
        if seen[idx] {
            ranges.push(start..i);
            start = i;
            seen = [false; 5];
        }
        seen[idx] = true;
    }
    ranges.push(start..star_defs.len());
    ranges
}

fn plate_to_direct_level(plate: Option<Plate>) -> Option<u8> {
    match plate {
        None => Some(0), // 0drum, 0star 등 숫자판 없음 = 0
        Some(Plate::Level1) => Some(1),
        Some(Plate::Level2) => Some(2),
        Some(Plate::Level3) => Some(3),
        Some(Plate::Level4) => Some(4),
        _ => None, // 연산판
    }
}

fn plate_to_op(plate: Option<Plate>) -> Option<OpKind> {
    match plate {
        Some(Plate::Up) => Some(OpKind::Plus),
        Some(Plate::Down) => Some(OpKind::Minus),
        Some(Plate::Keep) => Some(OpKind::Keep),
        Some(Plate::Reset) => Some(OpKind::Reset),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Block;

    fn runner_of(ids: &[u8]) -> SequentialRunner {
        let blocks: Vec<Block> = ids.iter().map(|&id| Block::from_id(id).unwrap()).collect();
        SequentialRunner::new(BlockProgram::parse(&blocks))
    }

    #[test]
    fn groups_distinct_instruments_into_one_measure_and_splits_on_repeat() {
        // [play(48), 1drum(1), 2piano(29), 3drum(3)] → 마디1: {드럼1, 피아노2}, 마디2: {드럼3}
        let mut r = runner_of(&[48, 1, 29, 3]);
        let measures = r.get_play_data(None).unwrap();
        assert_eq!(measures.len(), 2);
        assert_eq!(measures[0].level_of(Instrument::Drum), Some(1));
        assert_eq!(measures[0].level_of(Instrument::Piano), Some(2));
        assert_eq!(measures[1].level_of(Instrument::Drum), Some(3));
        assert_eq!(measures[1].level_of(Instrument::Piano), None);
        assert!(r.ended);
        assert_eq!(r.get_play_data(None), None);
    }

    #[test]
    fn instrument_operations_clamp_and_reset_to_first_direct_level() {
        // [play(48), 3drum(3), drumplus(5), drumplus(5), drumstop(7)]
        // 3 → 4 → 4(클램프) → 3(최초 지정 레벨 복귀)
        let mut r = runner_of(&[48, 3, 5, 5, 7]);
        let measures = r.get_play_data(None).unwrap();
        let drum_levels: Vec<Option<u8>> = measures
            .iter()
            .map(|m| m.level_of(Instrument::Drum))
            .collect();
        assert_eq!(drum_levels, vec![Some(3), Some(4), Some(4), Some(3)]);
        assert_eq!(measures[1].ops[0], Some(OpKind::Plus));
        assert_eq!(measures[3].ops[0], Some(OpKind::Reset));
    }

    #[test]
    fn conditional_branches_pause_for_input_and_fallback_to_else() {
        // [loop(49), 1drum(1), 2drum(2), ifleft(45), 3guitar(21), else(47), 4bass(40)]
        let mut r = runner_of(&[49, 1, 2, 45, 21, 47, 40]);

        // 첫 호출: 공통부 마디1(1drum)에서 닫히고, 마디2(2drum)는 열린 채 조건 헤더 앞에서 멈춘다
        let common = r.get_play_data(None).unwrap();
        assert_eq!(common.len(), 1);
        assert_eq!(common[0].level_of(Instrument::Drum), Some(1));
        assert!(r.require_input());
        assert!(r.next_pull_needs_direction());

        // 방향 없이 다시 호출하면 대기(빈 벡터)
        assert!(r.get_play_data(None).unwrap().is_empty());

        // Left 입력 → 열린 마디(2drum)에 3guitar가 합류해 사이클 종료
        let left_out = r.get_play_data(Some(Direction::Left)).unwrap();
        assert_eq!(left_out.len(), 1);
        assert_eq!(left_out[0].level_of(Instrument::Drum), Some(2));
        assert_eq!(left_out[0].level_of(Instrument::Guitar), Some(3));
        assert_eq!(r.last_consumed_direction, Some(Direction::Left));

        // 다음 사이클 Right 입력 → Right 갈래가 없으므로 Else(4bass)로 폴백
        let _ = r.get_play_data(None).unwrap();
        let right_out = r.get_play_data(Some(Direction::Right)).unwrap();
        assert_eq!(right_out[0].level_of(Instrument::Bass), Some(4));
        assert_eq!(r.last_consumed_direction, Some(Direction::Else));
    }

    #[test]
    fn star_subgroups_merge_atomically_without_touching_main_levels() {
        // STAR 정의에 드럼이 두 번 등장: [star(50), 1drum(1), 2piano(29), 3drum(3), play(48), starplay(53), starplus(51)]
        // 서브그룹1: {드럼1, 피아노2}, 서브그룹2: {드럼3}
        let mut r = runner_of(&[50, 1, 29, 3, 48, 53, 51]);
        let measures = r.get_play_data(None).unwrap();
        assert_eq!(measures.len(), 4);
        // starplay: {드럼1, 피아노2}, {드럼3}
        assert_eq!(measures[0].level_of(Instrument::Drum), Some(1));
        assert_eq!(measures[0].level_of(Instrument::Piano), Some(2));
        assert!(measures[0].is_star());
        assert_eq!(measures[1].level_of(Instrument::Drum), Some(3));
        // starplus: {드럼2, 피아노3}, {드럼4}
        assert_eq!(measures[2].level_of(Instrument::Drum), Some(2));
        assert_eq!(measures[2].level_of(Instrument::Piano), Some(3));
        assert_eq!(measures[3].level_of(Instrument::Drum), Some(4));
        // 메인 악기 레벨은 오염되지 않음
        assert_eq!(r.inst_current_level, [0; 5]);
    }
}
