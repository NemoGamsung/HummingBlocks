//! 블록 번호(0..=59)와 블록 도메인 타입(악기·판·제어)의 단일 매핑 정의.

/// 연주에 참여하는 5종 악기. 배열 인덱스(0..5)와 1:1로 대응한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Instrument {
    Drum,   // 0: 드럼
    Brass,  // 1: 트럼펫(브라스)
    Guitar, // 2: 기타
    Piano,  // 3: 피아노
    Bass,   // 4: 베이스
}

/// 악기 블록이나 스타 실행 블록 위에 꽂는 숫자·연산 판.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plate {
    Level1, // 1단계
    Level2, // 2단계
    Level3, // 3단계
    Level4, // 4단계
    Up,     // 레벨 +1 (plus)
    Down,   // 레벨 -1 (min)
    Keep,   // 현재 레벨 유지 (play)
    Reset,  // 최초 지정 레벨로 복귀 (stop)
}

/// 블록 몸통의 종류(제어 헤더·조건·스타·악기).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockKind {
    Start,                  // 시작 헤더 (play, id 48)
    Repeat,                 // 반복 헤더 (loop, id 49)
    StarSave,               // 스타 저장 헤더 (star, id 50)
    StarRun,                // 스타 실행 (id 51..=59)
    IfLeft,                 // 왼쪽 기울기 조건 (ifleft, id 45)
    IfRight,                // 오른쪽 기울기 조건 (ifright, id 46)
    Else,                   // 그 외 조건 (else, id 47)
    Instrument(Instrument), // 악기 블록 (id 0..=44)
}

/// 인식된 블록 1개. 몸통(`kind`)과 선택적 상단 판(`plate`)으로 구성된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Block {
    pub kind: BlockKind,      // 블록 몸통 종류
    pub plate: Option<Plate>, // 꽂힌 판 (판이 없으면 None)
}

impl Instrument {
    /// 악기 인덱스(0..=4)를 `Instrument`로 변환한다.
    /// - 호출: `Block::from_id`에서 `id / 9` 결과를 해석할 때 사용
    pub fn from_index(index: u8) -> Option<Self> {
        match index {
            0 => Some(Self::Drum),   // 0: 드럼
            1 => Some(Self::Brass),  // 1: 트럼펫
            2 => Some(Self::Guitar), // 2: 기타
            3 => Some(Self::Piano),  // 3: 피아노
            4 => Some(Self::Bass),   // 4: 베이스
            _ => None,               // 유효 범위(0..=4) 밖
        }
    }

    /// `Instrument`를 악기 인덱스(0..=4)로 변환한다.
    /// - 호출: `Block::to_id` 및 연주 러너의 악기별 상태 배열 인덱싱에 사용
    pub fn to_index(self) -> u8 {
        match self {
            Self::Drum => 0,   // 드럼 → 0
            Self::Brass => 1,  // 트럼펫 → 1
            Self::Guitar => 2, // 기타 → 2
            Self::Piano => 3,  // 피아노 → 3
            Self::Bass => 4,   // 베이스 → 4
        }
    }
}

impl Block {
    /// YOLO 모델 클래스 ID(0..=59)를 `Block`으로 변환한다. 범위 밖이면 `None`.
    /// - 호출: 블록 번들러(`bundler`)에서 유효 검출을 도메인 블록으로 변환할 때 사용
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0..=44 => {
                // 악기 블록(0..=44): 몫(id / 9)이 악기 종류, 나머지(id % 9)가 판 종류
                let inst = Instrument::from_index(id / 9)?;
                let plate = match (inst, id % 9) {
                    (_, 0) => None,                              // 숫자판 없음 (0drum 등)
                    (_, 1) => Some(Plate::Level1),               // 1단계
                    (_, 2) => Some(Plate::Level2),               // 2단계
                    (_, 3) => Some(Plate::Level3),               // 3단계
                    (_, 4) => Some(Plate::Level4),               // 4단계
                    (_, 5) => Some(Plate::Up),                   // 올리기 (plus)
                    (_, 6) => Some(Plate::Down),                 // 내리기 (min)
                    (Instrument::Drum, 7) => Some(Plate::Reset), // 드럼 예외: 7=stop
                    (Instrument::Drum, 8) => Some(Plate::Keep),  // 드럼 예외: 8=play
                    (_, 7) => Some(Plate::Keep),                 // 나머지 4악기: 7=play
                    (_, 8) => Some(Plate::Reset),                // 나머지 4악기: 8=stop
                    _ => unreachable!(),
                };
                Some(Self {
                    kind: BlockKind::Instrument(inst),
                    plate,
                })
            }
            45 => Some(Self {
                kind: BlockKind::IfLeft,
                plate: None,
            }), // 왼쪽 조건
            46 => Some(Self {
                kind: BlockKind::IfRight,
                plate: None,
            }), // 오른쪽 조건
            47 => Some(Self {
                kind: BlockKind::Else,
                plate: None,
            }), // 아니면
            48 => Some(Self {
                kind: BlockKind::Start,
                plate: None,
            }), // 시작 헤더
            49 => Some(Self {
                kind: BlockKind::Repeat,
                plate: None,
            }), // 반복 헤더
            50 => Some(Self {
                kind: BlockKind::StarSave,
                plate: None,
            }), // 스타 저장 헤더
            51..=59 => {
                // 스타 실행 블록(51..=59): 연산(51..=54), 판 없음(55), 레벨(56..=59)
                let plate = match id {
                    51 => Some(Plate::Up),     // starplus
                    52 => Some(Plate::Down),   // starmin
                    53 => Some(Plate::Keep),   // starplay
                    54 => Some(Plate::Reset),  // starstop
                    55 => None,                // 0star (판 없음)
                    56 => Some(Plate::Level1), // 1star
                    57 => Some(Plate::Level2), // 2star
                    58 => Some(Plate::Level3), // 3star
                    59 => Some(Plate::Level4), // 4star
                    _ => unreachable!(),
                };
                Some(Self {
                    kind: BlockKind::StarRun,
                    plate,
                })
            }
            _ => None, // 유효 클래스(0..=59) 밖
        }
    }
    /// `Block`을 모델 클래스 ID(0..=59)로 역변환한다. 문법상 불가능한 조합이면 `None`.
    /// - 호출: 악보 진단기(`diagnoser`)·왕복 검증 테스트에서 도메인 블록을 ID로 되돌릴 때 사용
    pub fn to_id(self) -> Option<u8> {
        match (self.kind, self.plate) {
            (BlockKind::Instrument(inst), plate) => {
                // 악기 블록(0..=44): 시작 번호(악기 인덱스 * 9) + 판 오프셋(0..=8)
                let base = inst.to_index() * 9;
                let offset = match (inst, plate) {
                    (_, None) => 0,                              // 숫자판 없음 (0drum 등)
                    (_, Some(Plate::Level1)) => 1,               // 1단계
                    (_, Some(Plate::Level2)) => 2,               // 2단계
                    (_, Some(Plate::Level3)) => 3,               // 3단계
                    (_, Some(Plate::Level4)) => 4,               // 4단계
                    (_, Some(Plate::Up)) => 5,                   // 올리기 (plus)
                    (_, Some(Plate::Down)) => 6,                 // 내리기 (min)
                    (Instrument::Drum, Some(Plate::Reset)) => 7, // 드럼 예외: stop=7
                    (Instrument::Drum, Some(Plate::Keep)) => 8,  // 드럼 예외: play=8
                    (_, Some(Plate::Keep)) => 7,                 // 나머지 4악기: play=7
                    (_, Some(Plate::Reset)) => 8,                // 나머지 4악기: stop=8
                };
                Some(base + offset)
            }
            (BlockKind::IfLeft, None) => Some(45), // 왼쪽 조건
            (BlockKind::IfRight, None) => Some(46), // 오른쪽 조건
            (BlockKind::Else, None) => Some(47),   // 아니면
            (BlockKind::Start, None) => Some(48),  // 시작 헤더
            (BlockKind::Repeat, None) => Some(49), // 반복 헤더
            (BlockKind::StarSave, None) => Some(50), // 스타 저장 헤더
            (BlockKind::StarRun, plate) => {
                // 스타 실행 블록(51..=59): 연산(51..=54), 판 없음(55), 레벨(56..=59)
                let id = match plate {
                    Some(Plate::Up) => 51,     // starplus
                    Some(Plate::Down) => 52,   // starmin
                    Some(Plate::Keep) => 53,   // starplay
                    Some(Plate::Reset) => 54,  // starstop
                    None => 55,                // 0star (판 없음)
                    Some(Plate::Level1) => 56, // 1star
                    Some(Plate::Level2) => 57, // 2star
                    Some(Plate::Level3) => 58, // 3star
                    Some(Plate::Level4) => 59, // 4star
                };
                Some(id)
            }
            _ => None, // 헤더·조건 블록에 판이 붙은 불가능한 조합 방어
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0..=59 모든 유효 블록 ID가 from_id → to_id 왕복 시 동일하게 복원되는지 검증한다.
    #[test]
    fn round_trip_all_60_blocks() {
        for id in 0..=59 {
            let block = Block::from_id(id).expect("0..=59는 유효한 블록이어야 함");
            assert_eq!(block.to_id(), Some(id), "id={id} 왕복 불일치");
        }
    }

    /// 유효 범위(0..=59) 밖의 ID가 None을 반환하는지 검증한다.
    #[test]
    fn out_of_range_ids_return_none() {
        for id in [60, 61, 100, u8::MAX] {
            assert_eq!(Block::from_id(id), None, "id={id}는 None이어야 함");
        }
    }

    /// 드럼(7=Reset, 8=Keep)과 나머지 악기(7=Keep, 8=Reset)의 반전 규칙을 검증한다.
    #[test]
    fn drum_and_other_instruments_swap_7_and_8() {
        assert_eq!(
            Block::from_id(7),
            Some(Block {
                kind: BlockKind::Instrument(Instrument::Drum),
                plate: Some(Plate::Reset)
            })
        );
        assert_eq!(
            Block::from_id(8),
            Some(Block {
                kind: BlockKind::Instrument(Instrument::Drum),
                plate: Some(Plate::Keep)
            })
        );
        assert_eq!(
            Block::from_id(16),
            Some(Block {
                kind: BlockKind::Instrument(Instrument::Brass),
                plate: Some(Plate::Keep)
            })
        );
        assert_eq!(
            Block::from_id(17),
            Some(Block {
                kind: BlockKind::Instrument(Instrument::Brass),
                plate: Some(Plate::Reset)
            })
        );
    }

    /// 스타 실행 블록(51..=59)의 연산·빈 판·레벨 매핑을 검증한다.
    #[test]
    fn star_run_plates_map_correctly() {
        let expected = [
            (51, Some(Plate::Up)),     // starplus
            (52, Some(Plate::Down)),   // starmin
            (53, Some(Plate::Keep)),   // starplay
            (54, Some(Plate::Reset)),  // starstop
            (55, None),                // 0star
            (56, Some(Plate::Level1)), // 1star
            (57, Some(Plate::Level2)), // 2star
            (58, Some(Plate::Level3)), // 3star
            (59, Some(Plate::Level4)), // 4star
        ];
        for (id, plate) in expected {
            assert_eq!(
                Block::from_id(id),
                Some(Block {
                    kind: BlockKind::StarRun,
                    plate
                }),
                "id={id} 스타 실행 매핑 불일치"
            );
        }
    }

    /// 헤더·조건 블록에 판이 붙은 불가능한 조합이 None으로 방어되는지 검증한다.
    #[test]
    fn invalid_plate_on_control_block_returns_none() {
        let invalid = Block {
            kind: BlockKind::Start,
            plate: Some(Plate::Level1),
        };
        assert_eq!(invalid.to_id(), None);
    }
}
