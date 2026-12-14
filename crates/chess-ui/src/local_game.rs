//! Local seats, recovery and durable write payloads for the shared arena.
use chess_bot::{AiRoute, universe::PracticeGame};
use chess_core::{
    ChessGame, Color, GameId, GameMetadata, GameStatus, LocalPractice, LocalSnapshot, MonotonicMs,
    Participant, ParticipantKind, RealtimePreset, RecordSource, RecordedGame, Side,
    universe::OpponentProfiles,
};
use chess_store::{
    ipc::Request,
    records::{Data, Record},
};
use chess_ui::interaction::{BoardContext, ContextKey, Mode};

pub(super) struct LocalGame {
    pub board: ChessGame,
    pub practice: Option<LocalPractice>,
    pub route: Option<AiRoute>,
}

impl From<PracticeGame> for LocalGame {
    fn from(game: PracticeGame) -> Self {
        let (board, opponent, human, route) = game.into_local();
        Self {
            board,
            practice: Some(LocalPractice {
                opponent,
                human: if human == Color::White {
                    Side::White
                } else {
                    Side::Black
                },
            }),
            route: Some(route),
        }
    }
}

impl LocalGame {
    pub fn hotseat(board: ChessGame) -> Self {
        Self {
            board,
            practice: None,
            route: None,
        }
    }

    pub fn restore(snapshot: LocalSnapshot) -> Result<Self, chess_core::GameError> {
        Ok(Self {
            board: snapshot.restore_paused()?,
            practice: snapshot.practice,
            route: None,
        })
    }

    pub fn human(&self) -> Option<Color> {
        self.practice.as_ref().map(|p| match p.human {
            Side::White => Color::White,
            Side::Black => Color::Black,
        })
    }

    pub fn context(&self) -> BoardContext<'_> {
        BoardContext {
            key: ContextKey::for_game(&self.board),
            position: self.board.position(),
            mode: self.human().map_or(Mode::Hotseat, Mode::Practice),
            available: self.board.status() == GameStatus::Ongoing,
        }
    }

    pub fn preset(&self) -> Option<RealtimePreset> {
        let control = self.board.clock()?.time_control();
        RealtimePreset::ALL
            .into_iter()
            .find(|preset| preset.time_control() == control)
    }

    pub fn draft(&self, now: MonotonicMs) -> Option<String> {
        use chess_store::{Snapshot, backup::ExportBundle};
        let mut bytes = [0; 16];
        web_sys::window()?
            .crypto()
            .ok()?
            .get_random_values_with_u8_array(&mut bytes)
            .ok()?;
        let id = game_id(GameId(u128::from_le_bytes(bytes)));
        let mut record = self.write(now, Some(0))?.record;
        record.id.clone_from(&id);
        match &mut record.data {
            Data::ActiveGame(snapshot) => {
                snapshot.game_id.clone_from(&id);
                snapshot.restore_paused().ok()?;
                record.revision = 0;
            }
            Data::Game(dto) => {
                dto.id.clone_from(&id);
                RecordedGame::from_dto(dto.clone()).ok()?;
            }
            _ => return None,
        }
        let date = js_sys::Date::new_0().to_iso_string().as_string()?;
        let ExportBundle::Single { file } = ExportBundle::build(
            &Snapshot {
                generation: 0,
                records: vec![record],
            },
            &id,
            &date,
            1,
        )
        .ok()?
        else {
            return None;
        };
        String::from_utf8(file).ok()
    }

    pub fn write(&self, now: MonotonicMs, expected: Option<u64>) -> Option<GameWrite> {
        let id = game_id(self.board.id());
        if let Some(finalized) = self.board.finalized_record() {
            let expected = expected?;
            let dto = match &self.practice {
                Some(practice)
                    if finalized.outcome().result != chess_core::GameResult::Unfinished =>
                {
                    OpponentProfiles::practice_record(
                        &self.board,
                        practice.opponent.clone(),
                        self.human()?,
                    )
                    .ok()?
                    .game
                }
                _ => RecordedGame::from_finalized(
                    &finalized,
                    RecordSource::Local,
                    GameMetadata {
                        participants: Some([Color::White, Color::Black].map(|color| {
                            if let Some(practice) = &self.practice
                                && Some(color) != self.human()
                            {
                                return Participant {
                                    kind: ParticipantKind::Bot,
                                    label: Some(practice.opponent.handle().into()),
                                };
                            }
                            Participant {
                                kind: ParticipantKind::Local,
                                label: self.practice.is_none().then(|| format!("{color:?}")),
                            }
                        })),
                        ..Default::default()
                    },
                )
                .ok()?
                .dto()
                .clone(),
            };
            Some(GameWrite {
                expected: Some(expected),
                record: Record {
                    id,
                    revision: dto.revision,
                    data: Data::Game(dto),
                },
            })
        } else {
            let mut snapshot = LocalSnapshot::capture(&self.board, now).ok()?;
            snapshot.practice = self.practice.clone();
            Some(GameWrite {
                expected,
                record: Record {
                    id,
                    revision: expected.map_or(0, |revision| revision.saturating_add(1)),
                    data: Data::ActiveGame(snapshot),
                },
            })
        }
    }
}

#[derive(Clone)]
pub(super) struct GameWrite {
    pub expected: Option<u64>,
    pub record: Record,
}

impl GameWrite {
    pub fn is_final(&self) -> bool {
        matches!(self.record.data, Data::Game(_))
    }

    pub async fn commit(self) -> Result<(), chess_store::StorageError> {
        let record = Box::new(self.record);
        chess_store::web::local_game(if matches!(record.data, Data::Game(_)) {
            Request::FinalizeLocal {
                expected_revision: self.expected.ok_or(chess_store::StorageError::Invalid)?,
                record,
            }
        } else {
            Request::Persist {
                expected_revision: self.expected,
                record,
            }
        })
        .await?;
        Ok(())
    }
}

pub(super) fn game_id(id: GameId) -> String {
    format!("{:032x}", id.0)
}
