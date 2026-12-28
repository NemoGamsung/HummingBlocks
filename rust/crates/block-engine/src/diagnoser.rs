//! 코딩 악보 정적 분석 및 단계별 자동 교정기(`ScoreDiagnoser`).
//!
//! 12종의 오류(연주 불가)를 고정 순서대로 교정하며 단계별 스냅샷과 빈 자리(placeholder)를 기록하고,
//! 오류가 없거나 오류 교정이 끝난 악보에 대해 7종의 경고(연주 가능) 진단·교정 단계를 생성한다.

use std::collections::HashSet;
use std::ops::Range;

use crate::model::{Block, BlockKind, Instrument, Plate};

/// 진단 심각도.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreSeverity {
    None,    // 문제 없음
    Warning, // 경고만 있음 (연주 가능)
    Error,   // 오류 있음 (교정 전 연주 불가)
}

/// 자동 교정 동작 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreFixKind {
    Add,     // 누락된 블록 추가
    Replace, // 잘못된 판을 숫자 판으로 교체
    Remove,  // 중복/부적합 블록 제거
}

/// 악보 한 줄의 강조 표시 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreRowMark {
    None,    // 일반 줄
    Error,   // 오류 표시
    Warning, // 경고 표시
    Fixed,   // 교정 완료 표시
}

/// 진단 항목 19종(오류 12종 + 경고 7종).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreIssueCode {
    // --- 오류 12종 (연주 불가) ---
    NoStartOrRepeat,         // E09 (계층 2): 시작·반복 헤더가 없음
    MultipleStart,           // E07 (계층 2): 시작 묶음이 2개 이상
    MultipleRepeat,          // E08 (계층 2): 반복 묶음이 2개 이상
    MultipleStarSave,        // E06 (계층 2): 스타 저장 묶음이 2개 이상
    DuplicateIfLeft,         // E10 (계층 2): 한 묶음에 왼쪽 조건 2개 이상
    DuplicateIfRight,        // E11 (계층 2): 한 묶음에 오른쪽 조건 2개 이상
    DuplicateElse,           // E12 (계층 2): 한 묶음에 엘스 2개 이상
    ElseWithoutIf,           // E16 (계층 2): 왼쪽·오른쪽 조건 없이 엘스만 존재
    NonInstrumentInStarSave, // E18b (계층 3): 스타 저장 안에 비악기 블록 존재
    OperationInStarSave,     // E14 (계층 3): 스타 저장 안 악기에 연산판 부착
    StarRunWithoutSave,      // E19b (계층 3): 스타 저장 없이 스타 실행 존재
    NoInstrument,            // E17 (계층 5): 시작·반복에 악기·스타 실행 없음

    // --- 경고 7종 (연주 가능) ---
    EmptyStarSave,          // W4 (계층 3): 스타 저장에 악기가 없음
    StarSaveWithoutRun,     // W2 (계층 3): 스타 저장은 있으나 스타 실행 없음
    OperationWithoutLevel,  // W3 (계층 4): 초기화 안 된 악기에 연산판 부착
    EmptyStart,             // W5 (계층 5): 시작 묶음만 비어 있음
    EmptyRepeat,            // W6 (계층 5): 반복 묶음만 비어 있음
    EmptyCondition,         // W7 (계층 5): 조건 블록 아래 내용 없음
    InstrumentWithoutLevel, // W1 (계층 6): 숫자판 없는 악기 (스타 저장 제외)
}

impl ScoreIssueCode {
    /// 이 진단 항목의 심각도(`Error` / `Warning`).
    pub fn severity(self) -> ScoreSeverity {
        match self {
            Self::NoStartOrRepeat
            | Self::MultipleStart
            | Self::MultipleRepeat
            | Self::MultipleStarSave
            | Self::DuplicateIfLeft
            | Self::DuplicateIfRight
            | Self::DuplicateElse
            | Self::ElseWithoutIf
            | Self::NonInstrumentInStarSave
            | Self::OperationInStarSave
            | Self::StarRunWithoutSave
            | Self::NoInstrument => ScoreSeverity::Error,
            Self::EmptyStarSave
            | Self::StarSaveWithoutRun
            | Self::OperationWithoutLevel
            | Self::EmptyStart
            | Self::EmptyRepeat
            | Self::EmptyCondition
            | Self::InstrumentWithoutLevel => ScoreSeverity::Warning,
        }
    }

    /// 이 진단 항목의 자동 교정 방식(`Add` / `Replace` / `Remove`).
    pub fn fix_kind(self) -> ScoreFixKind {
        match self {
            Self::MultipleStart
            | Self::MultipleRepeat
            | Self::MultipleStarSave
            | Self::DuplicateIfLeft
            | Self::DuplicateIfRight
            | Self::DuplicateElse
            | Self::NonInstrumentInStarSave => ScoreFixKind::Remove,
            Self::OperationInStarSave => ScoreFixKind::Replace,
            _ => ScoreFixKind::Add,
        }
    }

    /// 진단 계층(2~6).
    pub fn layer(self) -> u8 {
        match self {
            Self::NoStartOrRepeat
            | Self::MultipleStart
            | Self::MultipleRepeat
            | Self::MultipleStarSave
            | Self::DuplicateIfLeft
            | Self::DuplicateIfRight
            | Self::DuplicateElse
            | Self::ElseWithoutIf => 2,
            Self::NonInstrumentInStarSave
            | Self::OperationInStarSave
            | Self::StarRunWithoutSave
            | Self::EmptyStarSave
            | Self::StarSaveWithoutRun => 3,
            Self::OperationWithoutLevel => 4,
            Self::NoInstrument | Self::EmptyStart | Self::EmptyRepeat | Self::EmptyCondition => 5,
            Self::InstrumentWithoutLevel => 6,
        }
    }
}

/// 악보 한 줄. `id`는 진단 전체에서 블록마다 고유하며 단계가 바뀌어도 유지된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreRow {
    pub id: usize,            // 줄 고유 ID
    pub block: Block,         // 해당 줄의 블록
    pub is_placeholder: bool, // 수정 전 악보에 "빠진 자리"로 끼운 줄 여부
    pub mark: ScoreRowMark,   // 강조 표시 상태
    pub show_badge: bool,     // false면 띠만 칠하고 배지는 생략 (연속 삽입 둘째 줄부터)
}

/// 발견된 진단 항목 1건과 대상 줄 ID 목록.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreIssue {
    pub code: ScoreIssueCode, // 진단 코드
    pub row_ids: Vec<usize>,  // 수정 전 악보에서 강조할 줄 ID들
}

/// 교정 1단계를 적용한 직후의 악보 전체 스냅샷.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreFixStep {
    pub code: ScoreIssueCode, // 적용된 교정 항목 코드
    pub rows: Vec<ScoreRow>,  // 교정 직후 악보 전체 줄 목록
}

/// 전체 진단 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreDiagnosis {
    pub before: Vec<ScoreRow>,    // 수정 전 악보 (placeholder 포함)
    pub issues: Vec<ScoreIssue>,  // 발견된 진단 항목 목록
    pub steps: Vec<ScoreFixStep>, // 단계별 교정 후 악보 스냅샷
    pub follow_up: Option<Box<ScoreDiagnosis>>, // 오류 교정 후 남는 경고 진단 (없으면 None)
}

impl ScoreDiagnosis {
    /// 전체 심각도. 이슈가 없으면 `None`, 오류가 하나라도 있으면 `Error`, 그 외 `Warning`.
    pub fn severity(&self) -> ScoreSeverity {
        if self.issues.is_empty() {
            ScoreSeverity::None
        } else if self
            .issues
            .iter()
            .any(|i| i.code.severity() == ScoreSeverity::Error)
        {
            ScoreSeverity::Error
        } else {
            ScoreSeverity::Warning
        }
    }

    /// 현재 상태 그대로 연주 가능한지 여부(오류가 없으면 true).
    pub fn is_playable(&self) -> bool {
        self.severity() != ScoreSeverity::Error
    }

    /// 모든 교정 단계를 마친 최종 악보 줄 목록.
    pub fn after(&self) -> &[ScoreRow] {
        self.steps
            .last()
            .map(|s| s.rows.as_slice())
            .unwrap_or(&self.before)
    }
}

/// 빈 자리에 악기·단계를 채워 넣을 때 사용할 선택 전략.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillStrategy {
    /// 항상 드럼 1단계(`1drum`)·레벨 1을 채운다(테스트·결정적 검증용).
    Deterministic,
    /// 주어진 시드로 의사 난수(악기 5종·레벨 1~4)를 고른다(실제 앱 UI용).
    Seeded(u64),
}

/// 외부 크레이트 없이 순수 Rust로 동작하는 경량 Xorshift64 난수 생성기.
#[derive(Debug, Clone, Copy)]
struct SimpleRng(u64);

impl SimpleRng {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        (self.next_u64() as usize) % bound
    }
}

#[derive(Debug, Clone, Copy)]
struct Item {
    id: usize,
    block: Block,
}

impl Item {
    fn is_instrument(self) -> bool {
        matches!(self.block.kind, BlockKind::Instrument(_))
    }

    fn is_operation(self) -> bool {
        matches!(
            self.block.plate,
            Some(Plate::Up | Plate::Down | Plate::Keep | Plate::Reset)
        )
    }

    fn is_condition(self) -> bool {
        matches!(
            self.block.kind,
            BlockKind::IfLeft | BlockKind::IfRight | BlockKind::Else
        )
    }

    fn is_content(self) -> bool {
        self.is_instrument() || self.block.kind == BlockKind::StarRun
    }
}

/// 헤더부터 다음 헤더 직전까지의 묶음 범위. `Item`을 복사하지 않고 인덱스 구간(`Range`)만 보관한다.
#[derive(Debug, Clone)]
struct Group {
    head: Option<BlockKind>,
    range: Range<usize>,
}

impl Group {
    fn items<'a>(&self, cur: &'a [Item]) -> &'a [Item] {
        &cur[self.range.clone()]
    }

    fn head_id(&self, cur: &[Item]) -> usize {
        cur[self.range.start].id
    }

    fn is_body(&self) -> bool {
        matches!(self.head, Some(BlockKind::Start | BlockKind::Repeat))
    }

    fn has_content(&self, cur: &[Item]) -> bool {
        self.items(cur).iter().any(|i| i.is_content())
    }
}

/// `cur` 슬라이스를 헤더 기준으로 분할해 중첩 `Vec` 할당 없이 범위 목록만 반환한다.
fn groups_of(cur: &[Item]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (idx, item) in cur.iter().enumerate() {
        let is_head = matches!(
            item.block.kind,
            BlockKind::Start | BlockKind::Repeat | BlockKind::StarSave
        );
        if groups.is_empty() || is_head {
            groups.push(Group {
                head: if is_head { Some(item.block.kind) } else { None },
                range: idx..(idx + 1),
            });
        } else {
            groups.last_mut().unwrap().range.end = idx + 1;
        }
    }
    groups
}

struct Snapshot {
    code: ScoreIssueCode,
    row_ids: Vec<usize>,
    fixed: HashSet<usize>,
    rows: Vec<Item>,
}

struct Work {
    rng: Option<SimpleRng>,
    cur: Vec<Item>,
    /// ID가 0부터 순차 증가하므로 `HashMap` 대신 `Vec` 인덱싱(O(1))으로 모든 생성 항목을 보관한다.
    all_items: Vec<Item>,
    before_order: Vec<usize>,
    placeholder_ids: HashSet<usize>,
    snapshots: Vec<Snapshot>,
}

impl Work {
    fn new(blocks: &[Block], strategy: FillStrategy) -> Self {
        let cur: Vec<Item> = blocks
            .iter()
            .enumerate()
            .map(|(id, &block)| Item { id, block })
            .collect();
        let all_items = cur.clone();
        let before_order: Vec<usize> = (0..cur.len()).collect();
        let rng = match strategy {
            FillStrategy::Deterministic => None,
            FillStrategy::Seeded(seed) => Some(SimpleRng::new(seed)),
        };
        Self {
            rng,
            cur,
            all_items,
            before_order,
            placeholder_ids: HashSet::new(),
            snapshots: Vec::new(),
        }
    }

    fn next_id(&self) -> usize {
        self.all_items.len()
    }

    fn groups(&self) -> Vec<Group> {
        groups_of(&self.cur)
    }

    fn index_of_id(&self, id: usize) -> Option<usize> {
        self.cur.iter().position(|i| i.id == id)
    }

    /// `index` 자리에 블록을 삽입한다. `placeholder`가 true이면 수정 전 목록에도 빈 자리로 기록한다.
    fn insert(&mut self, index: usize, block: Block, placeholder: bool) -> Item {
        let item = Item {
            id: self.all_items.len(),
            block,
        };
        self.all_items.push(item);
        if placeholder {
            let mut pos = 0;
            for j in (0..index).rev() {
                if let Some(at) = self.before_order.iter().position(|&x| x == self.cur[j].id) {
                    pos = at + 1;
                    break;
                }
            }
            self.before_order.insert(pos, item.id);
            self.placeholder_ids.insert(item.id);
        }
        self.cur.insert(index, item);
        item
    }

    fn fill_level(&mut self) -> Plate {
        const LEVELS: [Plate; 4] = [Plate::Level1, Plate::Level2, Plate::Level3, Plate::Level4];
        match self.rng.as_mut() {
            None => Plate::Level1,
            Some(r) => LEVELS[r.next_usize(4)],
        }
    }

    fn fill_instrument(&mut self) -> Block {
        const INSTS: [Instrument; 5] = [
            Instrument::Drum,
            Instrument::Brass,
            Instrument::Guitar,
            Instrument::Piano,
            Instrument::Bass,
        ];
        let level = self.fill_level();
        let inst = match self.rng.as_mut() {
            None => Instrument::Drum,
            Some(r) => INSTS[r.next_usize(5)],
        };
        Block {
            kind: BlockKind::Instrument(inst),
            plate: Some(level),
        }
    }

    fn replace_with_level(&mut self, ids: &[usize]) {
        let set: HashSet<usize> = ids.iter().copied().collect();
        for idx in 0..self.cur.len() {
            if set.contains(&self.cur[idx].id) {
                let level = self.fill_level();
                self.cur[idx].block.plate = Some(level);
            }
        }
    }

    fn remove_ids(&mut self, ids: &HashSet<usize>) {
        self.cur.retain(|i| !ids.contains(&i.id));
    }

    fn record(&mut self, code: ScoreIssueCode, row_ids: Vec<usize>, fixed: &[usize]) {
        self.snapshots.push(Snapshot {
            code,
            row_ids,
            fixed: fixed.iter().copied().collect(),
            rows: self.cur.clone(),
        });
    }

    fn apply_warning_fix(&mut self, issue: &ScoreIssue) {
        let ids = &issue.row_ids;
        let mut added = Vec::new();
        let fixed: Vec<usize>;
        match issue.code {
            ScoreIssueCode::EmptyStarSave
            | ScoreIssueCode::EmptyStart
            | ScoreIssueCode::EmptyRepeat
            | ScoreIssueCode::EmptyCondition => {
                for &id in ids {
                    if let Some(at) = self.index_of_id(id) {
                        let fill = self.fill_instrument();
                        added.push(self.insert(at + 1, fill, false).id);
                    }
                }
                let mut f = added;
                if issue.code == ScoreIssueCode::EmptyCondition {
                    f.extend_from_slice(ids);
                }
                fixed = f;
            }
            ScoreIssueCode::StarSaveWithoutRun => {
                let groups = self.groups();
                let target_last_id = groups
                    .iter()
                    .filter(|g| g.is_body())
                    .find(|g| g.head == Some(BlockKind::Start))
                    .or_else(|| groups.iter().find(|g| g.is_body()))
                    .map(|g| self.cur[g.range.end - 1].id);
                let Some(last_id) = target_last_id else {
                    return;
                };
                if let Some(at) = self.index_of_id(last_id) {
                    let run = self.insert(
                        at + 1,
                        Block {
                            kind: BlockKind::StarRun,
                            plate: Some(Plate::Keep),
                        },
                        false,
                    );
                    fixed = vec![run.id];
                } else {
                    return;
                }
            }
            ScoreIssueCode::OperationWithoutLevel => {
                for &id in ids {
                    // 첫 삽입 이후에만 재검사해 앞서 넣은 숫자 블록이 이미 초기화한 줄은 건너뛴다.
                    if !added.is_empty() {
                        let gs = self.groups();
                        if !uninitialized_operations(&self.cur, &gs).contains(&id) {
                            continue;
                        }
                    }
                    if let Some(at) = self.index_of_id(id) {
                        let item = self.cur[at];
                        let plate = if item.block.plate == Some(Plate::Down) {
                            Plate::Level4
                        } else {
                            Plate::Level1
                        };
                        let init_block = Block {
                            kind: item.block.kind,
                            plate: Some(plate),
                        };
                        added.push(self.insert(at, init_block, false).id);
                    }
                }
                let mut f = added;
                f.extend_from_slice(ids);
                fixed = f;
            }
            ScoreIssueCode::InstrumentWithoutLevel => {
                self.replace_with_level(ids);
                fixed = ids.to_vec();
            }
            _ => return,
        }
        self.record(issue.code, ids.to_vec(), &fixed);
    }

    // --- 오류 12종 검사 및 교정 메서드 ---

    fn no_start_or_repeat(&mut self) {
        let gs = self.groups();
        if gs.iter().any(|g| g.is_body()) {
            return;
        }
        if gs.iter().any(|g| g.head == Some(BlockKind::StarSave)) {
            let start = self.insert(
                self.cur.len(),
                Block {
                    kind: BlockKind::Start,
                    plate: None,
                },
                true,
            );
            let run = self.insert(
                self.cur.len(),
                Block {
                    kind: BlockKind::StarRun,
                    plate: Some(Plate::Keep),
                },
                true,
            );
            self.record(
                ScoreIssueCode::NoStartOrRepeat,
                vec![start.id, run.id],
                &[start.id, run.id],
            );
        } else {
            let start = self.insert(
                0,
                Block {
                    kind: BlockKind::Start,
                    plate: None,
                },
                true,
            );
            self.record(ScoreIssueCode::NoStartOrRepeat, vec![start.id], &[start.id]);
        }
    }

    fn multiple_header(&mut self, code: ScoreIssueCode, kind: BlockKind) {
        let gs = self.groups();
        let same: Vec<&Group> = gs.iter().filter(|g| g.head == Some(kind)).collect();
        if same.len() < 2 {
            return;
        }
        let row_ids: Vec<usize> = same.iter().map(|g| g.head_id(&self.cur)).collect();
        let keep_head = same[0].head_id(&self.cur);
        let drop: HashSet<usize> = same
            .iter()
            .skip(1)
            .flat_map(|g| g.items(&self.cur).iter().map(|i| i.id))
            .collect();
        self.remove_ids(&drop);
        self.record(code, row_ids, &[keep_head]);
    }

    fn duplicate_condition(&mut self, code: ScoreIssueCode, kind: BlockKind) {
        let gs = self.groups();
        let mut row_ids = Vec::new();
        let mut fixed = Vec::new();
        let mut drop = HashSet::new();
        for g in gs.iter().filter(|g| g.is_body()) {
            let same: Vec<usize> = g
                .items(&self.cur)
                .iter()
                .filter(|i| i.block.kind == kind)
                .map(|i| i.id)
                .collect();
            if same.len() < 2 {
                continue;
            }
            row_ids.extend_from_slice(&same);
            fixed.push(same[0]);
            drop.extend(same.iter().skip(1).copied());
        }
        if row_ids.is_empty() {
            return;
        }
        self.remove_ids(&drop);
        self.record(code, row_ids, &fixed);
    }

    fn else_without_if(&mut self) {
        let targets: Vec<usize> = self
            .groups()
            .into_iter()
            .filter(|g| g.is_body())
            .filter_map(|g| {
                let items = g.items(&self.cur);
                let has_if = items
                    .iter()
                    .any(|i| matches!(i.block.kind, BlockKind::IfLeft | BlockKind::IfRight));
                if has_if {
                    return None;
                }
                items
                    .iter()
                    .find(|i| i.block.kind == BlockKind::Else)
                    .map(|i| i.id)
            })
            .collect();
        if targets.is_empty() {
            return;
        }
        let mut inserted = Vec::new();
        for &else_id in &targets {
            if let Some(at) = self.index_of_id(else_id) {
                inserted.push(
                    self.insert(
                        at,
                        Block {
                            kind: BlockKind::IfLeft,
                            plate: None,
                        },
                        false,
                    )
                    .id,
                );
                let fill = self.fill_instrument();
                inserted.push(self.insert(at + 1, fill, false).id);
            }
        }
        let mut fixed = inserted;
        fixed.extend_from_slice(&targets);
        self.record(ScoreIssueCode::ElseWithoutIf, targets, &fixed);
    }

    fn non_instrument_in_star_save(&mut self) {
        let gs = self.groups();
        let saves: Vec<&Group> = gs
            .iter()
            .filter(|g| g.head == Some(BlockKind::StarSave))
            .collect();
        let bad: Vec<usize> = saves
            .iter()
            .flat_map(|g| g.items(&self.cur).iter().skip(1))
            .filter(|i| !i.is_instrument())
            .map(|i| i.id)
            .collect();
        if bad.is_empty() {
            return;
        }
        let fixed: Vec<usize> = saves.iter().map(|g| g.head_id(&self.cur)).collect();
        let drop: HashSet<usize> = bad.iter().copied().collect();
        self.remove_ids(&drop);
        self.record(ScoreIssueCode::NonInstrumentInStarSave, bad, &fixed);
    }

    fn operation_in_star_save(&mut self) {
        let bad: Vec<usize> = self
            .groups()
            .into_iter()
            .filter(|g| g.head == Some(BlockKind::StarSave))
            .flat_map(|g| g.items(&self.cur).iter().skip(1))
            .filter(|i| i.is_instrument() && i.is_operation())
            .map(|i| i.id)
            .collect();
        if bad.is_empty() {
            return;
        }
        self.replace_with_level(&bad);
        let fixed = bad.clone();
        self.record(ScoreIssueCode::OperationInStarSave, bad, &fixed);
    }

    fn star_run_without_save(&mut self) {
        let gs = self.groups();
        if gs.iter().any(|g| g.head == Some(BlockKind::StarSave)) {
            return;
        }
        let has_run = gs.iter().filter(|g| g.is_body()).any(|g| {
            g.items(&self.cur)
                .iter()
                .any(|i| i.block.kind == BlockKind::StarRun)
        });
        if !has_run {
            return;
        }
        let save = self.insert(
            0,
            Block {
                kind: BlockKind::StarSave,
                plate: None,
            },
            true,
        );
        let fill = self.fill_instrument();
        let inst = self.insert(1, fill, true);
        self.record(
            ScoreIssueCode::StarRunWithoutSave,
            vec![save.id, inst.id],
            &[save.id, inst.id],
        );
    }

    fn no_instrument(&mut self) {
        let gs = self.groups();
        let body: Vec<&Group> = gs.iter().filter(|g| g.is_body()).collect();
        if body.iter().any(|g| g.has_content(&self.cur)) {
            return;
        }
        let Some(target) = body
            .iter()
            .copied()
            .find(|g| g.head == Some(BlockKind::Start))
            .or_else(|| body.first().copied())
        else {
            return;
        };
        let head_id = target.head_id(&self.cur);
        if let Some(at) = self.index_of_id(head_id) {
            let fill = self.fill_instrument();
            let inst = self.insert(at + 1, fill, true);
            self.record(ScoreIssueCode::NoInstrument, vec![inst.id], &[inst.id]);
        }
    }
}

/// 코딩 악보를 정적 진단한다. 오류가 있으면 교정 단계(+ 후속 경고 `follow_up`)를,
/// 오류가 없으면 경고 진단·교정 단계를 반환한다.
/// - 호출: 블록 번들러(`bundler`) 출력 직후 코딩 악보·오류 교정 팝업 표시 전에 호출
pub fn diagnose_score(blocks: &[Block], strategy: FillStrategy) -> ScoreDiagnosis {
    if blocks.is_empty() {
        return ScoreDiagnosis {
            before: Vec::new(),
            issues: Vec::new(),
            steps: Vec::new(),
            follow_up: None,
        };
    }

    let mut work = Work::new(blocks, strategy);
    // 앞선 수정이 적용된 악보에 대해 고정 순서로 오류 12종을 순차 검사한다.
    work.no_start_or_repeat();
    work.multiple_header(ScoreIssueCode::MultipleStart, BlockKind::Start);
    work.multiple_header(ScoreIssueCode::MultipleRepeat, BlockKind::Repeat);
    work.multiple_header(ScoreIssueCode::MultipleStarSave, BlockKind::StarSave);
    work.duplicate_condition(ScoreIssueCode::DuplicateIfLeft, BlockKind::IfLeft);
    work.duplicate_condition(ScoreIssueCode::DuplicateIfRight, BlockKind::IfRight);
    work.duplicate_condition(ScoreIssueCode::DuplicateElse, BlockKind::Else);
    work.else_without_if();
    work.non_instrument_in_star_save();
    work.operation_in_star_save();
    work.star_run_without_save();
    work.no_instrument();

    if work.snapshots.is_empty() {
        warning_diagnosis(blocks, strategy)
    } else {
        error_diagnosis(work, strategy)
    }
}

/// `k`단계 악보에 뒤 단계에서 채워질 빈 자리(placeholder) 줄을 끼운 목록과 그 ID 집합을 돌려준다.
fn with_pending_placeholders(
    snaps: &[Snapshot],
    k: usize,
    placeholder_ids: &HashSet<usize>,
) -> (Vec<Item>, HashSet<usize>) {
    let mut rows = snaps[k].rows.clone();
    let mut present: HashSet<usize> = rows.iter().map(|i| i.id).collect();
    let mut added = HashSet::new();

    for later in snaps.iter().skip(k + 1) {
        for (at, &item) in later.rows.iter().enumerate() {
            if !placeholder_ids.contains(&item.id) || present.contains(&item.id) {
                continue;
            }
            let mut pos = 0;
            for j in (0..at).rev() {
                if let Some(anchor) = rows.iter().position(|i| i.id == later.rows[j].id) {
                    pos = anchor + 1;
                    break;
                }
            }
            rows.insert(pos, item);
            present.insert(item.id);
            added.insert(item.id);
        }
    }
    (rows, added)
}

/// 기록된 수정 스냅샷마다 그 직후 악보를 `ScoreFixStep`으로 조립한다.
fn build_steps(
    snaps: &[Snapshot],
    pending_mark: ScoreRowMark,
    placeholder_ids: &HashSet<usize>,
    no_badge: &HashSet<usize>,
) -> Vec<ScoreFixStep> {
    let mut steps = Vec::with_capacity(snaps.len());
    let mut fixed_so_far = HashSet::new();

    for k in 0..snaps.len() {
        fixed_so_far.extend(snaps[k].fixed.iter().copied());
        let pending: HashSet<usize> = snaps
            .iter()
            .skip(k + 1)
            .flat_map(|s| s.row_ids.iter().copied())
            .collect();
        let (rows, waiting) = with_pending_placeholders(snaps, k, placeholder_ids);

        let score_rows = rows
            .into_iter()
            .map(|i| {
                let is_waiting = waiting.contains(&i.id);
                let mark = if fixed_so_far.contains(&i.id) {
                    ScoreRowMark::Fixed
                } else if pending.contains(&i.id) {
                    pending_mark
                } else {
                    ScoreRowMark::None
                };
                ScoreRow {
                    id: i.id,
                    block: i.block,
                    is_placeholder: is_waiting,
                    show_badge: !(is_waiting && no_badge.contains(&i.id)),
                    mark,
                }
            })
            .collect();

        steps.push(ScoreFixStep {
            code: snaps[k].code,
            rows: score_rows,
        });
    }
    steps
}

fn error_diagnosis(work: Work, strategy: FillStrategy) -> ScoreDiagnosis {
    let issues: Vec<ScoreIssue> = work
        .snapshots
        .iter()
        .map(|s| ScoreIssue {
            code: s.code,
            row_ids: s.row_ids.clone(),
        })
        .collect();

    let before_marks: HashSet<usize> = work
        .snapshots
        .iter()
        .flat_map(|s| s.row_ids.iter().copied())
        .collect();

    // placeholder를 2줄 넣은 수정은 둘째 줄부터 띠만 칠하고 배지는 첫 줄에만 단다.
    let no_badge: HashSet<usize> = work
        .snapshots
        .iter()
        .filter(|s| {
            matches!(
                s.code,
                ScoreIssueCode::NoStartOrRepeat | ScoreIssueCode::StarRunWithoutSave
            )
        })
        .flat_map(|s| s.row_ids.iter().skip(1).copied())
        .collect();

    let before: Vec<ScoreRow> = work
        .before_order
        .iter()
        .map(|&id| ScoreRow {
            id,
            block: work.all_items[id].block, // O(1) 직접 배열 인덱싱
            is_placeholder: work.placeholder_ids.contains(&id),
            mark: if before_marks.contains(&id) {
                ScoreRowMark::Error
            } else {
                ScoreRowMark::None
            },
            show_badge: !no_badge.contains(&id),
        })
        .collect();

    let steps = build_steps(
        &work.snapshots,
        ScoreRowMark::Error,
        &work.placeholder_ids,
        &no_badge,
    );
    let last_rows = &work.snapshots.last().unwrap().rows;
    let follow_up = follow_up_warnings(last_rows, work.next_id(), strategy).map(Box::new);

    ScoreDiagnosis {
        before,
        issues,
        steps,
        follow_up,
    }
}

/// 오류를 모두 교정한 악보에 남는 경고 진단을 계산하고 줄 ID를 연속적으로 재매핑한다.
fn follow_up_warnings(
    fixed: &[Item],
    next_id: usize,
    strategy: FillStrategy,
) -> Option<ScoreDiagnosis> {
    let blocks: Vec<Block> = fixed.iter().map(|i| i.block).collect();
    let d = warning_diagnosis(&blocks, strategy);
    if d.issues.is_empty() {
        return None;
    }

    let map_id = |id: usize| -> usize {
        if id < fixed.len() {
            fixed[id].id
        } else {
            next_id + (id - fixed.len())
        }
    };
    let map_rows = |src: &[ScoreRow]| -> Vec<ScoreRow> {
        src.iter()
            .map(|r| ScoreRow {
                id: map_id(r.id),
                ..*r
            })
            .collect()
    };

    Some(ScoreDiagnosis {
        before: map_rows(&d.before),
        issues: d
            .issues
            .iter()
            .map(|i| ScoreIssue {
                code: i.code,
                row_ids: i.row_ids.iter().map(|&id| map_id(id)).collect(),
            })
            .collect(),
        steps: d
            .steps
            .iter()
            .map(|s| ScoreFixStep {
                code: s.code,
                rows: map_rows(&s.rows),
            })
            .collect(),
        follow_up: None,
    })
}

/// 오류가 없는 악보의 경고 7종을 계산하고, 발견 순서대로 교정 단계를 만든다.
fn warning_diagnosis(blocks: &[Block], strategy: FillStrategy) -> ScoreDiagnosis {
    let items: Vec<Item> = blocks
        .iter()
        .enumerate()
        .map(|(id, &block)| Item { id, block })
        .collect();
    let groups = groups_of(&items);
    let body: Vec<&Group> = groups.iter().filter(|g| g.is_body()).collect();
    let saves: Vec<&Group> = groups
        .iter()
        .filter(|g| g.head == Some(BlockKind::StarSave))
        .collect();

    let mut issues: Vec<ScoreIssue> = Vec::new();
    let mut push_issue = |code: ScoreIssueCode, row_ids: Vec<usize>| {
        if !row_ids.is_empty() {
            issues.push(ScoreIssue { code, row_ids });
        }
    };

    // W4: 스타 저장에 악기가 없음
    push_issue(
        ScoreIssueCode::EmptyStarSave,
        saves
            .iter()
            .filter(|g| !g.items(&items).iter().any(|i| i.is_instrument()))
            .map(|g| g.head_id(&items))
            .collect(),
    );

    // W2: 스타 저장은 있는데 스타 실행이 없음
    let has_run = body.iter().any(|g| {
        g.items(&items)
            .iter()
            .any(|i| i.block.kind == BlockKind::StarRun)
    });
    if !has_run {
        push_issue(
            ScoreIssueCode::StarSaveWithoutRun,
            saves.iter().map(|g| g.head_id(&items)).collect(),
        );
    }

    // W3: 초기화되지 않은 악기에 연산판 부착
    push_issue(
        ScoreIssueCode::OperationWithoutLevel,
        uninitialized_operations(&items, &groups),
    );

    // W5 / W6: 시작·반복이 둘 다 있을 때 한쪽만 비어 있음
    let start = body
        .iter()
        .copied()
        .find(|g| g.head == Some(BlockKind::Start));
    let repeat = body
        .iter()
        .copied()
        .find(|g| g.head == Some(BlockKind::Repeat));
    if let (Some(s), Some(r)) = (start, repeat) {
        if !s.has_content(&items) && r.has_content(&items) {
            push_issue(ScoreIssueCode::EmptyStart, vec![s.head_id(&items)]);
        }
        if s.has_content(&items) && !r.has_content(&items) {
            push_issue(ScoreIssueCode::EmptyRepeat, vec![r.head_id(&items)]);
        }
    }

    // W7: 조건 블록 아래에 내용이 없음
    let empty_conds: Vec<usize> = body
        .iter()
        .flat_map(|g| empty_conditions(g.items(&items)))
        .collect();
    push_issue(ScoreIssueCode::EmptyCondition, empty_conds);

    // W1: 숫자판이 없는 악기 (스타 저장 안 악기는 제외)
    let no_level: Vec<usize> = groups
        .iter()
        .filter(|g| g.head != Some(BlockKind::StarSave))
        .flat_map(|g| g.items(&items).iter())
        .filter(|i| i.is_instrument() && i.block.plate.is_none())
        .map(|i| i.id)
        .collect();
    push_issue(ScoreIssueCode::InstrumentWithoutLevel, no_level);

    let marks: HashSet<usize> = issues
        .iter()
        .flat_map(|i| i.row_ids.iter().copied())
        .collect();

    // 재검사 없이 발견된 경고마다 교정 하나씩 적용한다.
    let mut work = Work::new(blocks, strategy);
    for issue in &issues {
        work.apply_warning_fix(issue);
    }

    let empty_set = HashSet::new();
    ScoreDiagnosis {
        before: items
            .into_iter()
            .map(|i| ScoreRow {
                id: i.id,
                block: i.block,
                is_placeholder: false,
                mark: if marks.contains(&i.id) {
                    ScoreRowMark::Warning
                } else {
                    ScoreRowMark::None
                },
                show_badge: true,
            })
            .collect(),
        issues,
        steps: build_steps(
            &work.snapshots,
            ScoreRowMark::Warning,
            &empty_set,
            &empty_set,
        ),
        follow_up: None,
    }
}

/// 조건 블록 바로 다음이 또 조건 블록이거나 묶음 끝인 조건 블록 ID 목록.
fn empty_conditions(items: &[Item]) -> Vec<usize> {
    let mut out = Vec::new();
    for k in 0..items.len() {
        if items[k].is_condition() && (k + 1 == items.len() || items[k + 1].is_condition()) {
            out.push(items[k].id);
        }
    }
    out
}

/// start/repeat 묶음 안에서 초기화되지 않은 악기에 붙은 연산판 줄 ID 목록.
/// 악기 5종 상태를 스택 배열 `[bool; 5]`로 추적해 힙 할당을 제거한다.
fn uninitialized_operations(cur: &[Item], groups: &[Group]) -> Vec<usize> {
    let mut common = [false; 5]; // 조건부 밖(공통부)에서 초기화된 악기
    let mut ever = [false; 5]; // 묶음 전체에서 한 번이라도 초기화된 악기
    let mut bad = Vec::new();

    for g in groups.iter().filter(|g| g.is_body()) {
        let mut in_branch = false;
        let mut branch = [false; 5]; // 현재 조건 갈래 내부에서 초기화된 악기
        for &i in g.items(cur).iter().skip(1) {
            if i.is_condition() {
                in_branch = true;
                branch = [false; 5];
            } else if let BlockKind::Instrument(inst) = i.block.kind {
                let idx = inst.to_index() as usize;
                if !i.is_operation() {
                    if in_branch {
                        branch[idx] = true;
                    } else {
                        common[idx] = true;
                    }
                    ever[idx] = true;
                } else {
                    let ok = if in_branch {
                        branch[idx] || common[idx]
                    } else {
                        ever[idx]
                    };
                    if !ok {
                        bad.push(i.id);
                    }
                }
            }
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(ids: &[u8]) -> Vec<Block> {
        ids.iter().map(|&id| Block::from_id(id).unwrap()).collect()
    }

    fn diag(ids: &[u8]) -> ScoreDiagnosis {
        diagnose_score(&blocks(ids), FillStrategy::Deterministic)
    }

    fn after_ids(d: &ScoreDiagnosis) -> Vec<u8> {
        d.after().iter().map(|r| r.block.to_id().unwrap()).collect()
    }

    fn codes(d: &ScoreDiagnosis) -> Vec<ScoreIssueCode> {
        d.issues.iter().map(|i| i.code).collect()
    }

    #[test]
    fn valid_and_empty_scores_have_no_issues() {
        let empty = diagnose_score(&[], FillStrategy::Deterministic);
        assert_eq!(empty.severity(), ScoreSeverity::None);
        assert!(empty.is_playable());

        // [play(48), 1drum(1), loop(49), 2guitar(20)]
        let valid = diag(&[48, 1, 49, 20]);
        assert_eq!(valid.severity(), ScoreSeverity::None);
        assert!(valid.issues.is_empty());
        assert!(valid.steps.is_empty());
        assert_eq!(after_ids(&valid), vec![48, 1, 49, 20]);
    }

    #[test]
    fn e09_no_start_or_repeat_inserts_placeholder_start() {
        // 헤더 없는 [1drum(1), 2guitar(20)] → [play(48), 1drum(1), 2guitar(20)]
        let d = diag(&[1, 20]);
        assert_eq!(codes(&d), vec![ScoreIssueCode::NoStartOrRepeat]);
        assert!(!d.is_playable());
        assert_eq!(after_ids(&d), vec![48, 1, 20]);
        assert!(d.before[0].is_placeholder);
        assert_eq!(d.before[0].mark, ScoreRowMark::Error);
        assert!(d.before[0].show_badge);

        // 스타 저장만 있음 [star(50), 1drum(1)] → [star(50), 1drum(1), play(48), starplay(53)]
        let d2 = diag(&[50, 1]);
        assert_eq!(after_ids(&d2), vec![50, 1, 48, 53]);
        assert!(d2.before[2].show_badge);
        assert!(!d2.before[3].show_badge); // 둘째 placeholder는 배지 생략
    }

    #[test]
    fn e07_e10_compound_multiple_start_then_duplicate_if_left() {
        // [play, ifleft, 1drum, ifleft, 2guitar, play, ifleft, 1bass]
        let d = diag(&[48, 45, 1, 45, 20, 48, 45, 37]);
        assert_eq!(
            codes(&d),
            vec![
                ScoreIssueCode::MultipleStart,
                ScoreIssueCode::DuplicateIfLeft
            ]
        );
        assert_eq!(d.steps.len(), 2);
        assert_eq!(after_ids(&d), vec![48, 45, 1, 20]);
    }

    #[test]
    fn e16_else_without_if_inserts_if_left_and_drum() {
        // [play(48), 1guitar(19), else(47), 2piano(29)]
        let d = diag(&[48, 19, 47, 29]);
        assert_eq!(codes(&d), vec![ScoreIssueCode::ElseWithoutIf]);
        assert_eq!(after_ids(&d), vec![48, 19, 45, 1, 47, 29]);
    }

    #[test]
    fn e18b_e14_e19b_star_save_and_run_errors() {
        // E18b + E14: [star(50), ifleft(45), drumplus(5), play(48), starplay(53)]
        let d = diag(&[50, 45, 5, 48, 53]);
        assert_eq!(
            codes(&d),
            vec![
                ScoreIssueCode::NonInstrumentInStarSave,
                ScoreIssueCode::OperationInStarSave
            ]
        );
        assert_eq!(after_ids(&d), vec![50, 1, 48, 53]);

        // E19b: [play(48), 1drum(1), starplay(53)] → [star(50), 1drum(1), play(48), 1drum(1), starplay(53)]
        let d2 = diag(&[48, 1, 53]);
        assert_eq!(codes(&d2), vec![ScoreIssueCode::StarRunWithoutSave]);
        assert_eq!(after_ids(&d2), vec![50, 1, 48, 1, 53]);
    }

    #[test]
    fn e17_no_instrument_and_follow_up_warning() {
        // [loop(49), ifleft(45)] → E17로 1drum 삽입 후, 남은 빈 조건은 follow_up W7 경고로 잡힌다
        let d = diag(&[49, 45]);
        assert_eq!(codes(&d), vec![ScoreIssueCode::NoInstrument]);
        assert_eq!(after_ids(&d), vec![49, 1, 45]);

        let follow = d.follow_up.as_ref().expect("follow_up 경고가 있어야 함");
        assert_eq!(codes(follow), vec![ScoreIssueCode::EmptyCondition]);
        assert_eq!(after_ids(follow), vec![49, 1, 45, 1]);
    }

    #[test]
    fn warning_operation_without_level_and_instrument_without_level() {
        // W3(down 연산은 4단계 초기화): [play(48), drummin(6)] → [play(48), 4drum(4), drummin(6)]
        let d = diag(&[48, 6]);
        assert_eq!(d.severity(), ScoreSeverity::Warning);
        assert!(d.is_playable());
        assert_eq!(codes(&d), vec![ScoreIssueCode::OperationWithoutLevel]);
        assert_eq!(after_ids(&d), vec![48, 4, 6]);

        // W1: [play(48), 0guitar(18)] → [play(48), 1guitar(19)]
        let d2 = diag(&[48, 18]);
        assert_eq!(codes(&d2), vec![ScoreIssueCode::InstrumentWithoutLevel]);
        assert_eq!(after_ids(&d2), vec![48, 19]);
    }

    #[test]
    fn seeded_strategy_produces_valid_instrument_blocks() {
        let d = diagnose_score(&blocks(&[48]), FillStrategy::Seeded(42));
        assert_eq!(codes(&d), vec![ScoreIssueCode::NoInstrument]);
        let added = d.after()[1].block;
        assert!(matches!(added.kind, BlockKind::Instrument(_)));
        assert!(matches!(
            added.plate,
            Some(Plate::Level1 | Plate::Level2 | Plate::Level3 | Plate::Level4)
        ));
    }
}
