//! 촬영·주입 결과를 앱의 악보 및 연주 화면에 전달하는 UniFFI 경계.

use std::sync::Mutex;

use block_engine::{
    bundler::{bundle_blocks, PositionedBlock},
    diagnoser::{diagnose_score, FillStrategy, ScoreDiagnosis, ScoreIssueCode, ScoreRowMark},
    model::Block,
    program::{BlockProgram, Direction},
    qr::{judge_raw_values, QrAlignmentGuidance},
    runner::{OpKind, SequentialRunner},
};

#[derive(uniffi::Record)]
pub struct ScoreDetection {
    pub block_id: u8,
    pub cx: f64,
    pub cy: f64,
    pub width: f64,
    pub height: f64,
    pub confidence: f64,
}

#[derive(uniffi::Enum)]
pub enum ScoreMark {
    Plain,
    Error,
    Warning,
    Fixed,
}

#[derive(uniffi::Record)]
pub struct ScoreLine {
    pub id: u64,
    pub block_id: u8,
    pub placeholder: bool,
    pub show_badge: bool,
    pub mark: ScoreMark,
}

#[derive(uniffi::Record)]
pub struct ScoreStage {
    pub codes: Vec<String>,
    pub lines: Vec<ScoreLine>,
    pub playable: bool,
}

#[derive(uniffi::Enum)]
pub enum ScoreDirection {
    Left,
    Center,
    Right,
}

/// 마디에 적용된 악기 연산 종류(UI 버프 효과 표시용).
#[derive(uniffi::Enum)]
pub enum ScoreOp {
    Plus,  // 레벨 +1
    Minus, // 레벨 -1
    Keep,  // 현재 레벨 유지
    Reset, // 최초 지정 레벨로 복귀
}

#[derive(uniffi::Record)]
pub struct ScoreMeasure {
    pub levels: Vec<Option<u8>>,
    pub ops: Vec<Option<ScoreOp>>,
    pub star: bool,
}

/// 4코너 QR 정렬 판정 안내.
#[derive(uniffi::Enum)]
pub enum QrGuidance {
    Capture,    // 자동 촬영 조건 충족
    GuideRight, // 오른쪽 이동 안내
    GuideLeft,  // 왼쪽 이동 안내
    GuideUp,    // 위쪽 이동 안내
    GuideDown,  // 아래쪽 이동 안내
    None,       // 코너 미감지 (기본 안내)
}

#[derive(uniffi::Object)]
pub struct ScoreRunner {
    // 연주 스케줄러의 제어 스레드에서 접근한다. 오디오 렌더 콜백 경로와는 독립적이다.
    runner: Mutex<SequentialRunner>,
}

/// 4코너 QR 문자열("1"~"4") 목록으로 자동 촬영 또는 이동 방향 안내를 판정한다.
#[uniffi::export]
pub fn judge_qr_alignment(raw_values: Vec<String>) -> QrGuidance {
    match judge_raw_values(raw_values.iter().map(|s| Some(s.as_str()))) {
        QrAlignmentGuidance::Capture => QrGuidance::Capture,
        QrAlignmentGuidance::GuideRight => QrGuidance::GuideRight,
        QrAlignmentGuidance::GuideLeft => QrGuidance::GuideLeft,
        QrAlignmentGuidance::GuideUp => QrGuidance::GuideUp,
        QrAlignmentGuidance::GuideDown => QrGuidance::GuideDown,
        QrAlignmentGuidance::None => QrGuidance::None,
    }
}

/// 위치가 있는 인식 결과를 공용 번들러에 보내고 악보 순서로 정렬된 블록 ID를 반환한다.
#[uniffi::export]
pub fn bundle_score(input: Vec<ScoreDetection>) -> Vec<u8> {
    let positioned: Vec<_> = input
        .into_iter()
        .filter_map(|item| {
            Some(PositionedBlock {
                block: Block::from_id(item.block_id)?,
                cx: item.cx,
                cy: item.cy,
                w: item.width,
                h: item.height,
                confidence: item.confidence,
            })
        })
        .collect();

    bundle_blocks(&positioned)
        .into_iter()
        .filter_map(|item| item.block.to_id())
        .collect()
}

/// 원본 악보에서 교정 및 후속 경고까지 UI에 표시할 순서대로 반환한다(결정적 기본값 사용).
#[uniffi::export]
pub fn inspect_score(block_ids: Vec<u8>) -> Vec<ScoreStage> {
    inspect_score_with_seed(block_ids, None)
}

/// 시드를 지정해 원본 악보의 진단·교정 단계를 반환한다. `seed`가 `None`이면 항상 드럼 1단계로 채운다.
#[uniffi::export]
pub fn inspect_score_with_seed(block_ids: Vec<u8>, seed: Option<u64>) -> Vec<ScoreStage> {
    let blocks: Vec<_> = block_ids.into_iter().filter_map(Block::from_id).collect();
    let strategy = match seed {
        Some(value) => FillStrategy::Seeded(value),
        None => FillStrategy::Deterministic,
    };
    let diagnosis = diagnose_score(&blocks, strategy);
    let mut stages = Vec::new();
    collect_stages(&diagnosis, &mut stages);
    stages
}

fn collect_stages(diagnosis: &ScoreDiagnosis, stages: &mut Vec<ScoreStage>) {
    let lines = |rows: &[block_engine::diagnoser::ScoreRow]| {
        rows.iter()
            .filter_map(|row| {
                Some(ScoreLine {
                    id: row.id as u64,
                    block_id: row.block.to_id()?,
                    placeholder: row.is_placeholder,
                    show_badge: row.show_badge,
                    mark: match row.mark {
                        ScoreRowMark::None => ScoreMark::Plain,
                        ScoreRowMark::Error => ScoreMark::Error,
                        ScoreRowMark::Warning => ScoreMark::Warning,
                        ScoreRowMark::Fixed => ScoreMark::Fixed,
                    },
                })
            })
            .collect()
    };
    stages.push(ScoreStage {
        codes: diagnosis
            .issues
            .iter()
            .map(|issue| code(issue.code).into())
            .collect(),
        lines: lines(&diagnosis.before),
        playable: diagnosis.is_playable(),
    });
    for (index, step) in diagnosis.steps.iter().enumerate() {
        stages.push(ScoreStage {
            codes: diagnosis
                .issues
                .iter()
                .skip(index + 1)
                .map(|issue| code(issue.code).into())
                .collect(),
            lines: lines(&step.rows),
            playable: diagnosis.is_playable()
                || (index + 1 == diagnosis.steps.len() && diagnosis.follow_up.is_none()),
        });
    }
    if let Some(follow_up) = &diagnosis.follow_up {
        collect_stages(follow_up, stages);
    }
}

fn code(issue: ScoreIssueCode) -> &'static str {
    use ScoreIssueCode::*;
    match issue {
        NoStartOrRepeat => "E09",
        MultipleStart => "E07",
        MultipleRepeat => "E08",
        MultipleStarSave => "E06",
        DuplicateIfLeft => "E10",
        DuplicateIfRight => "E11",
        DuplicateElse => "E12",
        ElseWithoutIf => "E16",
        NonInstrumentInStarSave => "E18b",
        OperationInStarSave => "E14",
        StarRunWithoutSave => "E19b",
        NoInstrument => "E17",
        EmptyStarSave => "W4",
        StarSaveWithoutRun => "W2",
        OperationWithoutLevel => "W3",
        EmptyStart => "W5",
        EmptyRepeat => "W6",
        EmptyCondition => "W7",
        InstrumentWithoutLevel => "W1",
    }
}

fn map_op(op: Option<OpKind>) -> Option<ScoreOp> {
    op.map(|kind| match kind {
        OpKind::Plus => ScoreOp::Plus,
        OpKind::Minus => ScoreOp::Minus,
        OpKind::Keep => ScoreOp::Keep,
        OpKind::Reset => ScoreOp::Reset,
    })
}

fn map_direction(dir: Direction) -> ScoreDirection {
    match dir {
        Direction::Left => ScoreDirection::Left,
        Direction::Else => ScoreDirection::Center,
        Direction::Right => ScoreDirection::Right,
    }
}

#[uniffi::export]
impl ScoreRunner {
    /// 악보 팝업에서 선택한 블록으로 독립적인 연주 상태를 만든다.
    #[uniffi::constructor]
    pub fn new(block_ids: Vec<u8>) -> Self {
        let blocks: Vec<_> = block_ids.into_iter().filter_map(Block::from_id).collect();
        Self {
            runner: Mutex::new(SequentialRunner::new(BlockProgram::parse(&blocks))),
        }
    }

    /// 방향이 필요한 지점에 도달하기까지의 마디를 가져온다.
    pub fn pull(&self, direction: Option<ScoreDirection>) -> Option<Vec<ScoreMeasure>> {
        let mut runner = self.runner.lock().ok()?;
        let direction = direction.map(|input| match input {
            ScoreDirection::Left => Direction::Left,
            ScoreDirection::Center => Direction::Else,
            ScoreDirection::Right => Direction::Right,
        });
        runner.get_play_data(direction).map(|measures| {
            measures
                .into_iter()
                .map(|measure| ScoreMeasure {
                    levels: measure.levels.to_vec(),
                    ops: measure.ops.into_iter().map(map_op).collect(),
                    star: measure.is_star(),
                })
                .collect()
        })
    }

    /// 현재 위치가 조건 헤더 바로 앞이라 방향 입력이 필요한지 반환한다.
    pub fn require_input(&self) -> bool {
        self.runner
            .lock()
            .map(|runner| runner.require_input())
            .unwrap_or(false)
    }

    /// 다음 `pull` 호출이 조건 헤더에서 방향을 소비하는지 상태를 바꾸지 않고 예측한다.
    pub fn next_pull_needs_direction(&self) -> bool {
        self.runner
            .lock()
            .map(|runner| runner.next_pull_needs_direction())
            .unwrap_or(false)
    }

    /// 직전 `pull`에서 실제로 콘텐츠를 소비한 조건 갈래를 반환한다(UI 방향 표시용).
    pub fn last_consumed_direction(&self) -> Option<ScoreDirection> {
        self.runner
            .lock()
            .ok()?
            .last_consumed_direction
            .map(map_direction)
    }

    /// 실행 상태를 처음 위치로 초기화한다(다시 연주하기용).
    pub fn reset(&self) {
        if let Ok(mut runner) = self.runner.lock() {
            runner.reset();
        }
    }
}
