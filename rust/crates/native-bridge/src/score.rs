//! 촬영·주입 결과를 앱의 악보 및 연주 화면에 전달하는 UniFFI 경계.

use std::sync::Mutex;

use block_engine::{
    bundler::{bundle_blocks, PositionedBlock},
    diagnoser::{diagnose_score, FillStrategy, ScoreDiagnosis, ScoreIssueCode, ScoreRowMark},
    model::Block,
    program::{BlockProgram, Direction},
    runner::SequentialRunner,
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

#[derive(uniffi::Record)]
pub struct ScoreMeasure {
    pub levels: Vec<Option<u8>>,
    pub star: bool,
}

#[derive(uniffi::Object)]
pub struct ScoreRunner {
    // 연주 스케줄러의 제어 스레드에서 접근한다. 오디오 렌더 콜백 경로와는 독립적이다.
    runner: Mutex<SequentialRunner>,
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

/// 원본 악보에서 교정 및 후속 경고까지 UI에 표시할 순서대로 반환한다.
#[uniffi::export]
pub fn inspect_score(block_ids: Vec<u8>) -> Vec<ScoreStage> {
    let blocks: Vec<_> = block_ids.into_iter().filter_map(Block::from_id).collect();
    let diagnosis = diagnose_score(&blocks, FillStrategy::Deterministic);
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
                    star: measure.is_star(),
                })
                .collect()
        })
    }
}
