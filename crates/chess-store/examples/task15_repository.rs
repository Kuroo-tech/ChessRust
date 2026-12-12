#[cfg(any(
    all(feature = "native", not(target_arch = "wasm32")),
    all(feature = "web", target_arch = "wasm32")
))]
mod suite {
    use chess_core::{
        Action, ChessGame, Color, GameCommand, GameId, MonotonicMs, Position, StartGame,
        StartPosition, Variant,
    };
    use chess_store::{
        Backend, Key, Memory, Recovery, Repository, SaveState, StorageError,
        backup::{ConflictPolicy, ExportBundle},
        receipt::ReceiptTrust,
        records::{ActiveGame, Data, Kind, Profile, Record},
    };

    const COUNT: usize = 1005;
    const DATE: &str = "2026-12-11T00:00:00Z";

    fn game(index: usize) -> (Record, Record) {
        let id = GameId(index as u128 + 1);
        let layout = if index.is_multiple_of(2) {
            StartPosition::Standard
        } else {
            StartPosition::Custom(Position::chess960(
                chess_core::ScharnaglIndex::new(17).unwrap(),
            ))
        };
        let mut game =
            ChessGame::start(StartGame::casual(id, layout, None, MonotonicMs(0))).unwrap();
        let name = format!("{:032x}", id.0);
        let active = Record {
            id: name.clone(),
            revision: 0,
            data: Data::ActiveGame(ActiveGame::capture(&game, MonotonicMs(0)).unwrap()),
        };
        game.apply(GameCommand {
            game_id: id,
            expected_revision: game.revision(),
            now: MonotonicMs(0),
            action: Action::Resign { side: Color::Black },
        })
        .unwrap();
        let data = chess_core::RecordedGame::from_finalized(
            &game.finalized_record().unwrap(),
            chess_core::RecordSource::Local,
            chess_core::GameMetadata {
                finished_at_ms: Some(index as u64),
                ..Default::default()
            },
        )
        .unwrap()
        .dto()
        .clone();
        (
            active,
            Record {
                id: name,
                revision: data.revision,
                data: Data::Game(data),
            },
        )
    }

    pub fn profile(revision: u64, display_name: String) -> Record {
        Record {
            id: "me".to_owned(),
            revision,
            data: Data::Profile(Profile {
                id: "me".to_owned(),
                display_name,
                practice: None,
            }),
        }
    }

    fn timed_restoration() {
        use chess_core::{
            ClockView, GameEvent, GameStatus, LiveTimeControl, PauseReason, RealtimePreset,
        };
        let id = GameId(9000);
        let mut game = ChessGame::start(StartGame::casual(
            id,
            StartPosition::Standard,
            Some(LiveTimeControl::Preset(RealtimePreset::ALL[0])),
            MonotonicMs(100),
        ))
        .unwrap();
        let mv = game.position().parse_uci("e2e4").unwrap();
        game.apply(GameCommand {
            game_id: id,
            expected_revision: game.revision(),
            now: MonotonicMs(500),
            action: Action::Play {
                mv,
                provenance: chess_core::MoveProvenance::Human,
            },
        })
        .unwrap();
        let at = MonotonicMs(700);
        let snapshot = ActiveGame::capture(&game, at).unwrap();
        let mut restored = snapshot.restore_paused().unwrap();
        assert_eq!(restored.position(), game.position());
        assert_eq!(restored.history_hash(), game.history_hash());
        assert_eq!(
            restored.status(),
            GameStatus::Paused(PauseReason::ClockContinuityLost)
        );
        assert_eq!(
            restored.clock_view(MonotonicMs(0)).unwrap(),
            Some(ClockView {
                remaining_ms: snapshot.remaining_ms.unwrap(),
                active_side: None,
                deadline: None,
            })
        );
        let run = restored
            .apply(GameCommand {
                game_id: id,
                expected_revision: restored.revision(),
                now: MonotonicMs(8000),
                action: Action::Resume,
            })
            .unwrap();
        assert!(matches!(run.event, GameEvent::Resumed));
        assert_eq!(
            restored
                .clock_view(MonotonicMs(8000))
                .unwrap()
                .unwrap()
                .remaining_ms,
            snapshot.remaining_ms.unwrap()
        );
    }

    pub async fn run<B: Backend>(repo: &Repository<B>) -> usize {
        timed_restoration();
        let p = profile(0, "Player".into());
        repo.persist(None, &p).await.unwrap();
        repo.persist(None, &p).await.unwrap();
        let updated = profile(1, "Updated".into());
        assert_eq!(
            repo.persist(None, &updated).await,
            Err(StorageError::Conflict)
        );
        repo.persist(Some(0), &updated).await.unwrap();

        let (active, final_game) = game(0);
        repo.persist(None, &active).await.unwrap();
        assert_eq!(
            repo.finalize_local(1, &final_game).await,
            Err(StorageError::Conflict)
        );
        repo.finalize_local(0, &final_game).await.unwrap();
        repo.finalize_local(0, &final_game).await.unwrap();
        assert_eq!(repo.get(&active.key()).await.unwrap(), None);
        assert_eq!(repo.get(&final_game.key()).await.unwrap(), Some(final_game));

        let mut incoming = repo.snapshot().await.unwrap();
        incoming
            .records
            .extend((1..COUNT).map(|index| game(index).1));
        let portable = ExportBundle::build(&incoming, "history", DATE, 250).unwrap();
        let ExportBundle::Multipart { manifest, parts } = &portable else {
            panic!("expected multipart")
        };
        assert_eq!(parts.len(), 5);
        let mut tampered = parts.clone();
        tampered[0].push(b' ');
        let bad = ExportBundle::Multipart {
            manifest: manifest.clone(),
            parts: tampered,
        };
        assert!(repo.preview_import(&bad).await.is_err());
        let missing = ExportBundle::Multipart {
            manifest: manifest.clone(),
            parts: parts[..4].to_vec(),
        };
        assert!(repo.preview_import(&missing).await.is_err());
        assert_eq!(repo.snapshot().await.unwrap().records.len(), 2);
        let preview = repo.preview_import(&portable).await.unwrap();
        assert_eq!(preview.identical(), 2);
        repo.merge_import(preview, ConflictPolicy::Reject)
            .await
            .unwrap();
        assert_eq!(library_count(repo).await, COUNT);

        let current = repo.snapshot().await.unwrap();
        let file = ExportBundle::build(&current, "original", DATE, 100_000).unwrap();
        assert!(matches!(file, ExportBundle::Single { .. }));
        let empty = Repository::new(Memory::default(), ReceiptTrust::default());
        let plan = empty.preview_import(&file).await.unwrap();
        empty
            .merge_import(plan, ConflictPolicy::Reject)
            .await
            .unwrap();
        assert_eq!(library_count(&empty).await, COUNT);
        assert_eq!(empty.snapshot().await.unwrap().records, current.records);

        let mut conflicting = current.clone();
        *conflicting
            .records
            .iter_mut()
            .find(|record| record.key().kind == Kind::Profile)
            .unwrap() = profile(2, "Other".into());
        let conflict = ExportBundle::build(&conflicting, "conflict", DATE, 100_000).unwrap();
        let preview = repo.preview_import(&conflict).await.unwrap();
        assert_eq!(preview.conflicts(), &[p.key()]);
        assert_eq!(
            repo.merge_import(preview, ConflictPolicy::Reject).await,
            Err(StorageError::Conflict)
        );
        let preview = repo.preview_import(&conflict).await.unwrap();
        repo.merge_import(preview, ConflictPolicy::KeepExisting)
            .await
            .unwrap();
        assert_eq!(repo.get(&updated.key()).await.unwrap(), Some(updated));
        let preview = repo.preview_import(&conflict).await.unwrap();
        assert_eq!(
            repo.replace_import(preview, &file, false).await,
            Err(StorageError::Conflict)
        );

        let cache_key = repo.cache_put(b"reproducible bytes").await.unwrap();
        assert_eq!(
            repo.cache_get(&cache_key).await.unwrap().unwrap(),
            b"reproducible bytes"
        );
        let preview = repo.preview_import(&conflict).await.unwrap();
        repo.replace_import(preview, &file, true).await.unwrap();
        repo.cache_evict().await.unwrap();
        assert_eq!(repo.cache_get(&cache_key).await.unwrap(), None);
        assert_eq!(library_count(repo).await, COUNT);

        let mut recovery = Recovery::pending(profile(3, "Retry".into()));
        recovery.acknowledge(repo.capability(), Err(StorageError::Capacity));
        assert_eq!(recovery.state(), SaveState::Paused(StorageError::Capacity));
        let committed = repo.persist(Some(2), recovery.proposal().unwrap()).await;
        assert_eq!(committed, Ok(()));
        recovery.acknowledge(repo.capability(), committed);
        assert!(recovery.proposal().is_none());
        COUNT
    }

    pub async fn library_count<B: Backend>(repo: &Repository<B>) -> usize {
        let mut total = 0;
        let mut next = None;
        let mut variants = [0; 2];
        loop {
            let page = repo.library(next.as_deref(), 61).await.unwrap();
            total += page.records.len();
            for record in page.records {
                let Data::Game(game) = record.data else {
                    panic!("expected game")
                };
                variants[usize::from(game.variant == Variant::Chess960)] += 1;
            }
            next = page.next;
            if next.is_none() {
                break;
            }
        }
        assert!(variants[1] > 0);
        total
    }

    pub async fn supplementary<B: Backend>(repo: &Repository<B>) -> Vec<u8> {
        use chess_core::{
            AnalysisTree, RecordedGame,
            trainer::{
                AttemptId, Grade, PuzzleChallenge, ReviewClock, ReviewEventId, ReviewLog,
                ReviewProposal, ReviewSource, Scheduler, SchedulerParameters, UtcSeconds,
            },
        };
        use chess_store::{Snapshot, records::*};

        let text = format!(
            "[Event \"Raw fixture\"]\n[Result \"*\"]\n\n1. e4 {{{}}} (1. d4 {{{}}}) e5 *\n",
            "a".repeat(130_000),
            "b".repeat(100_000)
        );
        let imported = chess_core::import_pgn(text.as_bytes(), |_| GameId(5000)).unwrap();
        let imported = &imported.games()[0];
        let record = imported.record();
        let game_id = record.dto().id.clone();
        let raw_game = Record {
            id: game_id.clone(),
            revision: record.dto().revision,
            data: Data::Game(record.dto().clone()),
        };
        let tree = Record {
            id: "tree".into(),
            revision: 0,
            data: Data::AnalysisTree(imported.tree().to_dto()),
        };
        let study = Record {
            id: "study".into(),
            revision: 0,
            data: Data::Study(Study {
                id: "study".into(),
                title: "Opening".into(),
                initial_fen: record.dto().initial_fen.clone(),
                analysis_tree_id: tree.id.clone(),
                notes: "Personal study".into(),
            }),
        };
        let puzzle = Record {
            id: "ab".repeat(32),
            revision: 0,
            data: Data::Puzzle(Puzzle {
                puzzle_id: [0xab; 32],
                game_id: game_id.clone(),
                ply: 0,
                variant: Variant::Standard,
                initial_fen: record.dto().initial_fen.clone(),
                solutions: vec!["e2e4".into()],
            }),
        };
        use chess_bot::review::{Profile as ReviewProfile, ReviewJob, Step};
        let mut job = ReviewJob::mainline(record, ReviewProfile::Quick, None).unwrap();
        assert_eq!(job.step(fixed).unwrap(), Step::Advanced);
        let mut polls = 0;
        assert_eq!(
            job.step(|| {
                polls += 1;
                chess_bot::SearchSignal {
                    cancelled: polls >= 50,
                    now: MonotonicMs(if polls >= 50 { 500 } else { 0 }),
                }
            })
            .unwrap(),
            Step::Cancelled
        );
        let original_checkpoint = job.checkpoint().to_portable();
        assert!(original_checkpoint.interrupted_nodes > 0);
        assert_eq!(original_checkpoint.interrupted_ms, 500);
        let checkpoint = Record {
            id: "checkpoint".into(),
            revision: 0,
            data: Data::ReviewCheckpoint(StoredCheckpoint {
                game_id: game_id.clone(),
                path: Vec::new(),
                analysis_tree_id: None,
                checkpoint: original_checkpoint.clone(),
            }),
        };
        let tactical = chess_core::import_pgn(
            br#"[SetUp "1"]
[FEN "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1"]

1. Qe6 1/2-1/2"#,
            |_| GameId(5001),
        )
        .unwrap();
        let tactical = tactical.games()[0].record();
        let mut tactics = ReviewJob::mainline(tactical, ReviewProfile::Quick, None).unwrap();
        assert_eq!(tactics.step(fixed).unwrap(), Step::Advanced);
        let with_puzzle = tactics.checkpoint().to_portable();
        assert_eq!(with_puzzle.puzzles.len(), 1);
        let tactic_checkpoint = Record {
            id: "tactical-checkpoint".into(),
            revision: 0,
            data: Data::ReviewCheckpoint(StoredCheckpoint {
                game_id: tactical.dto().id.clone(),
                path: Vec::new(),
                analysis_tree_id: None,
                checkpoint: with_puzzle.clone(),
            }),
        };

        let mut initial = Snapshot {
            generation: 0,
            records: vec![
                raw_game,
                tree,
                study,
                puzzle,
                checkpoint,
                tactic_checkpoint,
                Record {
                    id: tactical.dto().id.clone(),
                    revision: tactical.dto().revision,
                    data: Data::Game(tactical.dto().clone()),
                },
            ],
        };
        let active = game(3000).0;
        let (official, history) = official_fixture(false);
        let id = official.id.clone();
        let Data::Game(official_data) = &official.data else {
            unreachable!()
        };
        let official_record = RecordedGame::from_dto(official_data.clone()).unwrap();
        let off_tree = AnalysisTree::from_record(&official_record).unwrap();
        initial.records.push(Record {
            id: "report".into(),
            revision: 0,
            data: Data::ReviewReport(ReviewProgress {
                game_id: id.clone(),
                game_hash: official_record.hash(),
                path: vec![off_tree.root()],
                analysis_tree_id: Some("official-tree".into()),
                policy_version: 1,
                analyzed: Vec::new(),
                interrupted_nodes: 0,
                interrupted_ms: 0,
            }),
        });
        initial.records.extend([
            Record {
                id: "official-tree".into(),
                revision: 0,
                data: Data::AnalysisTree(off_tree.to_dto()),
            },
            profile(0, "Portable profile".into()),
            active,
            Record {
                id: "sound_enabled".into(),
                revision: 0,
                data: Data::Setting(Setting::SoundEnabled(true)),
            },
            Record {
                id: DisplayPreferences::ID.into(),
                revision: 0,
                data: Data::Setting(Setting::DisplayPreferences(DisplayPreferences {
                    theme: Theme::Dark,
                    palette: BoardPalette::Clay,
                    pieces: PieceSet::Geometric,
                    coordinates: false,
                    flipped: true,
                    ..DisplayPreferences::default()
                })),
            },
        ]);
        let bot = chess_core::universe::ROSTER[0].id;
        let bot_id: String = bot.0.iter().map(|byte| format!("{byte:02x}")).collect();
        initial.records.extend([
            Record {
                id: "fixture-roster".into(),
                revision: 0,
                data: Data::BotRoster(BotRoster {
                    roster_version: "fixture-roster".into(),
                }),
            },
            Record {
                id: bot_id.clone(),
                revision: 0,
                data: Data::BotReference(BotReference {
                    bot_id: bot,
                    roster_version: "fixture-roster".into(),
                    corpus_id: None,
                }),
            },
            Record {
                id: bot_id,
                revision: 0,
                data: Data::Favorite(Favorite { bot_id: bot }),
            },
        ]);
        let mut forged = history.clone();
        forged.receipt.termination = "forged".into();
        let (same_game, forged) = attested_record(official_data.clone(), forged, false);
        assert_eq!(
            repo.cache_receipt(&same_game, &forged).await,
            Err(StorageError::Untrusted)
        );

        let mut mismatch = history.clone();
        mismatch.transcript.moves[0].san = "fake-SAN".into();
        let (same_game, mismatch) = attested_record(official_data.clone(), mismatch, true);
        assert_eq!(
            repo.cache_receipt(&same_game, &mismatch).await,
            Err(StorageError::Untrusted)
        );

        let (_, receipt_record) = attested_record(official_data.clone(), history, false);
        repo.cache_receipt(&official, &receipt_record)
            .await
            .unwrap();
        repo.cache_receipt(&official, &receipt_record)
            .await
            .unwrap();

        let (bot_game, bot_history) = official_fixture(true);
        let Data::Game(bot_dto) = &bot_game.data else {
            unreachable!()
        };
        let mut wrong_anchor = bot_history.clone();
        wrong_anchor.transcript.anchor.as_mut().unwrap().rating =
            chess_core::Rating::new(1250).unwrap();
        let (mismatched_game, mismatched) = attested_record(bot_dto.clone(), wrong_anchor, true);
        assert_eq!(
            repo.cache_receipt(&mismatched_game, &mismatched).await,
            Err(StorageError::Untrusted)
        );
        let (_, bot_receipt) = attested_record(bot_dto.clone(), bot_history, false);
        repo.cache_receipt(&bot_game, &bot_receipt).await.unwrap();
        while !repo.history_index_step().await.unwrap() {}
        let version = repo.history_version().await.unwrap();
        let bot = chess_core::universe::ROSTER[0].id;
        let ranked = repo
            .history_page(
                Some(bot),
                Some(Variant::Standard),
                chess_store::history::TimeFilter::Any,
                None,
            )
            .await
            .unwrap();
        assert_eq!(ranked.games.len(), 1);
        assert_eq!(ranked.games[0].source, chess_store::history::Source::Ranked);
        assert_eq!(ranked.games[0].bots, [None, Some(bot)]);
        let replay = repo.history_replay(&bot_game.id).await.unwrap().unwrap();
        assert_eq!(replay.game, ranked.games[0]);
        assert!(replay.game.human.is_none());
        assert_eq!(
            repo.get(&bot_receipt.key()).await.unwrap(),
            Some(bot_receipt)
        );
        assert_eq!(repo.history_version().await.unwrap(), version);

        let incoming = ExportBundle::build(&initial, "rich", DATE, 2).unwrap();
        let preview = repo.preview_import(&incoming).await.unwrap();
        repo.merge_import(preview, ConflictPolicy::KeepExisting)
            .await
            .unwrap();
        let start = Position::default();
        let solution = start.parse_uci("e2e4").unwrap();
        let mut attempt = PuzzleChallenge::new([0xab; 32], start, vec![solution])
            .unwrap()
            .begin(AttemptId::from_bytes([2; 16]), ReviewSource::Scheduled);
        attempt.submit(solution).unwrap();
        let time = UtcSeconds::try_from(1_800_000_000).unwrap();
        let params = SchedulerParameters::default();
        let scheduler = Scheduler::new(params.clone()).unwrap();
        let ReviewProposal::Append(update) = ReviewLog::default()
            .grade(
                attempt.finish(),
                ReviewEventId::from_bytes([3; 16]),
                Grade::Good,
                &scheduler,
                ReviewClock {
                    observed: time,
                    high_water: None,
                },
            )
            .unwrap()
        else {
            unreachable!()
        };
        let event = Record {
            id: "03".repeat(16),
            revision: 0,
            data: Data::FsrsEvent(update.entry),
        };
        let schedule = Record {
            id: "ab".repeat(32),
            revision: 0,
            data: Data::FsrsSchedule(FsrsState {
                puzzle_id: [0xab; 32],
                parameters: params,
                as_of: time,
                schedule: update.schedule,
            }),
        };
        let mut broken = schedule.clone();
        let Data::FsrsSchedule(ref mut data) = broken.data else {
            unreachable!()
        };
        data.schedule = None;
        assert_eq!(
            repo.append_fsrs(None, &event, &broken).await,
            Err(StorageError::Invalid)
        );
        assert_eq!(repo.get(&event.key()).await.unwrap(), None);
        assert_eq!(repo.get(&schedule.key()).await.unwrap(), None);
        repo.append_fsrs(None, &event, &schedule).await.unwrap();
        repo.append_fsrs(None, &event, &schedule).await.unwrap();
        let log = ReviewLog::from_entries([update.entry]).unwrap();
        let mut second_attempt =
            PuzzleChallenge::new([0xab; 32], Position::default(), vec![solution])
                .unwrap()
                .begin(AttemptId::from_bytes([5; 16]), ReviewSource::Scheduled);
        second_attempt.submit(solution).unwrap();
        let clock = ReviewClock {
            observed: time,
            high_water: None,
        };
        let ReviewProposal::Append(second) = log
            .grade(
                second_attempt.finish(),
                ReviewEventId::from_bytes([4; 16]),
                Grade::Easy,
                &scheduler,
                clock,
            )
            .unwrap()
        else {
            unreachable!()
        };
        let second_event = Record {
            id: "04".repeat(16),
            revision: 0,
            data: Data::FsrsEvent(second.entry),
        };
        let Data::FsrsSchedule(mut state) = schedule.data.clone() else {
            unreachable!()
        };
        state.schedule = second.schedule;
        let second_schedule = Record {
            id: schedule.id.clone(),
            revision: 1,
            data: Data::FsrsSchedule(state.clone()),
        };
        repo.append_fsrs(Some(0), &second_event, &second_schedule)
            .await
            .unwrap();
        let log = ReviewLog::from_entries([update.entry, second.entry]).unwrap();
        let ReviewProposal::Append(correction) = log
            .undo(
                update.entry.id(),
                ReviewEventId::from_bytes([5; 16]),
                &scheduler,
                clock,
            )
            .unwrap()
        else {
            unreachable!()
        };
        let correction_event = Record {
            id: "05".repeat(16),
            revision: 0,
            data: Data::FsrsEvent(correction.entry),
        };
        state.schedule = correction.schedule;
        let corrected_schedule = Record {
            id: schedule.id.clone(),
            revision: 2,
            data: Data::FsrsSchedule(state),
        };
        repo.append_fsrs(Some(1), &correction_event, &corrected_schedule)
            .await
            .unwrap();
        let practice_id = GameId(6000);
        let mut local = ChessGame::start(StartGame::casual(
            practice_id,
            StartPosition::Standard,
            None,
            MonotonicMs(0),
        ))
        .unwrap();
        local
            .apply(GameCommand {
                game_id: practice_id,
                expected_revision: local.revision(),
                now: MonotonicMs(10),
                action: Action::Resign { side: Color::Black },
            })
            .unwrap();
        let record = chess_core::universe::OpponentProfiles::practice_record(
            &local,
            chess_core::universe::PracticeOpponent::pin(
                &chess_core::universe::ROSTER[0],
                practice_id,
                u64::MAX,
            ),
            Color::White,
        )
        .unwrap();
        let migrated = chess_core::universe::PracticeHistory {
            favorites: vec![bot],
            encounters: vec![record],
        };
        let result = repo
            .practice_history(None, Some(migrated.clone()))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(result, migrated);
        assert_eq!(
            repo.practice_history(None, None).await.unwrap().unwrap(),
            migrated
        );

        let all = repo.snapshot().await.unwrap();
        let bundle = ExportBundle::build(&all, "rich-full", DATE, 100_000).unwrap();
        let target = Repository::new(Memory::default(), trust());
        let plan = target.preview_import(&bundle).await.unwrap();
        target
            .merge_import(plan, ConflictPolicy::Reject)
            .await
            .unwrap();
        assert_eq!(target.snapshot().await.unwrap().records, all.records);
        assert_eq!(
            target
                .get(&Key::new(Kind::Game, &game_id))
                .await
                .unwrap()
                .and_then(|record| {
                    let Data::Game(game) = record.data else {
                        return None;
                    };
                    game.original_pgn
                })
                .as_deref(),
            Some(text.as_str())
        );
        let before_replace = repo.preview_import(&bundle).await.unwrap();
        repo.replace_import(before_replace, &bundle, true)
            .await
            .unwrap();
        for (name, expected) in [
            ("checkpoint", &original_checkpoint),
            ("tactical-checkpoint", &with_puzzle),
        ] {
            let restored = repo
                .get(&Key::new(Kind::ReviewCheckpoint, name))
                .await
                .unwrap()
                .unwrap();
            let Data::ReviewCheckpoint(restored) = restored.data else {
                unreachable!()
            };
            assert_eq!(&restored.checkpoint, expected);
        }
        let restored = repo
            .get(&Key::new(Kind::ReviewCheckpoint, "checkpoint"))
            .await
            .unwrap()
            .unwrap();
        let Data::ReviewCheckpoint(restored) = restored.data else {
            unreachable!()
        };
        let saved = chess_bot::review::Checkpoint::from_portable(restored.checkpoint).unwrap();
        let mut resumed =
            ReviewJob::mainline(imported.record(), ReviewProfile::Quick, Some(saved)).unwrap();
        assert_eq!(job.step(fixed).unwrap(), Step::Advanced);
        assert_eq!(resumed.step(fixed).unwrap(), Step::Advanced);
        assert_eq!(
            job.checkpoint().to_portable(),
            resumed.checkpoint().to_portable()
        );
        copy_and_stream(repo, &all, &game_id).await;

        let ExportBundle::Single { file } = bundle else {
            unreachable!()
        };
        file
    }

    async fn copy_and_stream<B: Backend>(
        repo: &Repository<B>,
        all: &chess_store::Snapshot,
        game_id: &str,
    ) {
        use chess_store::{
            backup::{GameCopy, StagingBudget},
            records::*,
        };
        use std::{cell::Cell, future::ready};
        let related = |record: &Record| match &record.data {
            Data::Game(game) => game.id == game_id,
            Data::AnalysisTree(tree) => tree.game_id == game_id,
            Data::Study(study) => study.analysis_tree_id == "tree",
            Data::Puzzle(puzzle) => puzzle.game_id == game_id,
            Data::FsrsSchedule(schedule) => schedule.puzzle_id == [0xab; 32],
            Data::FsrsEvent(event) => event.puzzle_id() == [0xab; 32],
            Data::ReviewCheckpoint(saved) => saved.game_id == game_id,
            _ => false,
        };
        let parts = std::cell::RefCell::new(Vec::new());
        let manifest = repo
            .export_multipart("selected-graph", DATE, 1, related, |index, bytes| {
                let mut parts = parts.borrow_mut();
                assert_eq!(index, parts.len());
                parts.push(bytes);
                ready(Ok(()))
            })
            .await
            .unwrap();
        let files = parts.into_inner();
        assert!(files.len() > 6);
        let calls = Cell::new(0);
        let reader = |index: usize, limit: usize| {
            calls.set(calls.get() + 1);
            assert_eq!(files[index].len(), limit);
            ready(Ok(files[index].clone()))
        };
        let target = Repository::new(Memory::default(), ReceiptTrust::default());
        assert!(matches!(
            target
                .preview_multipart(
                    &manifest,
                    StagingBudget {
                        bytes: 8,
                        records: 1
                    },
                    reader
                )
                .await,
            Err(StorageError::Capacity)
        ));
        assert_eq!(calls.get(), 0);
        let mut oversized: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
        for part in oversized["parts"].as_array_mut().unwrap() {
            part["bytes"] = 67_108_864.into();
        }
        assert!(matches!(
            target
                .preview_multipart(
                    &serde_json::to_vec(&oversized).unwrap(),
                    StagingBudget::default(),
                    reader
                )
                .await,
            Err(StorageError::Capacity)
        ));
        assert_eq!(calls.get(), 0);
        let partial = target
            .preview_multipart(&manifest, StagingBudget::default(), |index, limit| {
                if index == 2 {
                    ready(Err(StorageError::Missing))
                } else {
                    reader(index, limit)
                }
            })
            .await;
        assert!(matches!(partial, Err(StorageError::Missing)));
        assert!(target.snapshot().await.unwrap().records.is_empty());
        let plan = target
            .preview_multipart(&manifest, StagingBudget::default(), reader)
            .await
            .unwrap();
        target
            .merge_import(plan, ConflictPolicy::Reject)
            .await
            .unwrap();
        let mut incoming = target.snapshot().await.unwrap();
        assert_eq!(
            incoming.records.len(),
            all.records.iter().filter(|record| related(record)).count()
        );
        let new_id = GameId(7000);
        let id = GameId(u128::from_str_radix(game_id, 16).unwrap());
        let game = incoming
            .records
            .iter_mut()
            .find_map(|record| {
                if let Data::Game(game) = &mut record.data {
                    Some(game)
                } else {
                    None
                }
            })
            .unwrap();
        let raw = format!(
            "[Site \"Copy fixture\"]\n{}",
            game.original_pgn.as_deref().unwrap()
        );
        let parsed = chess_core::import_pgn(raw.as_bytes(), |_| id).unwrap();
        let parsed = parsed.games()[0].record();
        *game = parsed.dto().clone();
        for record in &mut incoming.records {
            match &mut record.data {
                Data::AnalysisTree(tree) => tree.game_hash = parsed.hash(),
                Data::ReviewCheckpoint(saved) => {
                    saved.checkpoint.key.game_hash = parsed.hash();
                    for puzzle in &mut saved.checkpoint.puzzles {
                        for member in &mut puzzle.provenance {
                            member.job.game_hash = parsed.hash();
                        }
                    }
                }
                _ => (),
            }
        }
        let bundle = ExportBundle::build(&incoming, "copy", DATE, 100).unwrap();
        let plan = repo.preview_import(&bundle).await.unwrap();
        assert!(plan.conflicts().contains(&Key::new(Kind::Game, game_id)));
        let choice = GameCopy {
            incoming_id: game_id.to_owned(),
            new_id,
        };
        repo.merge_import_copies(plan, std::slice::from_ref(&choice), ConflictPolicy::Reject)
            .await
            .unwrap();
        let snapshot = repo.snapshot().await.unwrap();
        let new_game = format!("{:032x}", new_id.0);
        let new_tree = snapshot
            .records
            .iter()
            .find(|record| {
                matches!(&record.data,
            Data::AnalysisTree(tree) if tree.game_id == new_game)
            })
            .unwrap();
        assert!(snapshot.records.iter().any(|record| matches!(&record.data,
            Data::Study(study) if study.analysis_tree_id == new_tree.id)));
        let new_puzzle = snapshot
            .records
            .iter()
            .find_map(|record| match &record.data {
                Data::Puzzle(puzzle) if puzzle.game_id == new_game => Some(puzzle.puzzle_id),
                _ => None,
            })
            .unwrap();
        let new_schedule = snapshot
            .records
            .iter()
            .find_map(|record| match &record.data {
                Data::FsrsSchedule(state) if state.puzzle_id == new_puzzle => Some(state),
                _ => None,
            })
            .unwrap();
        let old_schedule = snapshot
            .records
            .iter()
            .find_map(|record| match &record.data {
                Data::FsrsSchedule(state) if state.puzzle_id == [0xab; 32] => Some(state),
                _ => None,
            })
            .unwrap();
        assert_eq!(new_schedule.schedule, old_schedule.schedule);
        assert!(snapshot.records.iter().any(|record| matches!(&record.data,
            Data::FsrsEvent(event) if event.puzzle_id() == new_puzzle)));
        assert_ne!(
            repo.get(&Key::new(Kind::Game, game_id)).await.unwrap(),
            repo.get(&Key::new(Kind::Game, &new_game)).await.unwrap()
        );
        let plan = repo.preview_import(&bundle).await.unwrap();
        repo.merge_import_copies(plan, &[choice], ConflictPolicy::Reject)
            .await
            .unwrap();
        assert_eq!(
            repo.snapshot().await.unwrap().generation,
            snapshot.generation
        );

        let conflict = target
            .export_multipart("collision", DATE, 1, related, |index, _| {
                let target = &target;
                async move {
                    if index == 0 {
                        target
                            .persist(None, &profile(0, "Concurrent writer".into()))
                            .await?;
                    }
                    Ok(())
                }
            })
            .await;
        assert!(matches!(conflict, Err(StorageError::Conflict)));
    }

    fn fixed() -> chess_bot::SearchSignal {
        chess_bot::SearchSignal {
            now: MonotonicMs(0),
            cancelled: false,
        }
    }

    fn anchor() -> chess_store::receipt::Anchor {
        chess_store::receipt::Anchor {
            bot_id: chess_core::universe::ROSTER[0]
                .id
                .0
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            version: "fixture-anchor".into(),
            rating: chess_core::Rating::new(1200).unwrap(),
        }
    }

    fn official_fixture(bot: bool) -> (Record, chess_store::receipt::ServerHistory) {
        use chess_core::{LiveTimeControl, RealtimePreset, RecordSource, RecordedGame};
        use chess_store::receipt::*;
        let gid = GameId(if bot { 2001 } else { 2000 });
        let id = format!("{:032x}", gid.0);
        let mut local = ChessGame::start(StartGame::casual(
            gid,
            StartPosition::Standard,
            Some(LiveTimeControl::Preset(RealtimePreset::Bullet1_0)),
            MonotonicMs(0),
        ))
        .unwrap();
        let mv = local.position().parse_uci("e2e4").unwrap();
        for (now, action) in [
            (
                100,
                Action::Play {
                    mv,
                    provenance: chess_core::MoveProvenance::Human,
                },
            ),
            (200, Action::Resign { side: Color::Black }),
        ] {
            local
                .apply(GameCommand {
                    game_id: gid,
                    expected_revision: local.revision(),
                    now: MonotonicMs(now),
                    action,
                })
                .unwrap();
        }
        let record = RecordedGame::from_finalized(
            &local.finalized_record().unwrap(),
            RecordSource::Local,
            Default::default(),
        )
        .unwrap();
        let mode = if bot {
            Mode::AiRanked
        } else {
            Mode::PublicRanked
        };
        let clock = |white, black, status, active_side| Clock {
            kind: ClockKind::Realtime,
            white_ms: Some(white),
            black_ms: Some(black),
            active_side,
            status,
            correspondence_due_at: None,
        };
        let transcript = Transcript {
            schema_version: 1,
            game_id: id.clone(),
            realtime_control: record.dto().time_control,
            started: Started {
                settings: Match {
                    variant: Variant::Standard,
                    start_fen: record.dto().initial_fen.clone(),
                    chess960_index: None,
                    mode,
                    policy_version: "v1".into(),
                    time_control_id: "bullet1_0".into(),
                    white: Participant {
                        id: "white".into(),
                        kind: ParticipantKind::Human,
                        handle: "White".into(),
                    },
                    black: Participant {
                        id: if bot { anchor().bot_id } else { "black".into() },
                        kind: if bot {
                            ParticipantKind::Bot
                        } else {
                            ParticipantKind::Human
                        },
                        handle: "Black".into(),
                    },
                },
                clock: clock(60_000, 60_000, ClockStatus::Running, Some(Side::White)),
            },
            moves: vec![CommittedMove {
                ply: 1,
                uci: "e2e4".into(),
                san: "e4".into(),
                clock: clock(59_900, 60_000, ClockStatus::Running, Some(Side::Black)),
            }],
            finished: Finished {
                result: Outcome::WhiteWin,
                termination: "resignation".into(),
                rating_status: RatingStatus::Rated,
                receipt_available: true,
                clock: clock(59_900, 59_900, ClockStatus::Finished, None),
            },
            anchor: bot.then(anchor),
        };
        let event = |account_id: &str, awarded: bool| Event {
            account_id: account_id.into(),
            before: chess_core::Rating::new(1200).unwrap(),
            after: chess_core::Rating::new(if awarded { 1216 } else { 1184 }).unwrap(),
            delta: if awarded { 16 } else { -16 },
            rated_games_before: 0,
            rated_games_after: 1,
            rating_revision_before: 0,
            rating_revision_after: 1,
            k: 32,
            score: if awarded { 1. } else { 0. },
        };
        let mut events = vec![event("white", true)];
        if !bot {
            events.push(event("black", false));
        }
        let receipt = Receipt {
            schema_version: 1,
            key_id: "fixture".into(),
            game_id: id,
            mode,
            variant: Variant::Standard,
            chess960_index: None,
            start_fen: record.dto().initial_fen.clone(),
            time_control_id: transcript.started.settings.time_control_id.clone(),
            policy_version: "v1".into(),
            transcript_sha256: transcript.sha256().unwrap(),
            result: Outcome::WhiteWin,
            termination: "resignation".into(),
            rating_status: RatingStatus::Rated,
            rating_events: events,
            committed_at: DATE.into(),
            signature: String::new(),
        };
        let (official, attestation) = attested_record(
            record.dto().clone(),
            ServerHistory {
                receipt,
                transcript,
            },
            true,
        );
        let Data::ServerReceipt(history) = attestation.data else {
            unreachable!()
        };
        (official, *history)
    }

    fn attested_record(
        mut game: chess_core::GameRecordDto,
        mut history: chess_store::receipt::ServerHistory,
        sign: bool,
    ) -> (Record, Record) {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        use ed25519_dalek::{Signer, SigningKey};
        if sign {
            history.receipt.transcript_sha256 = history.transcript.sha256().unwrap();
            history.receipt.signature = URL_SAFE_NO_PAD.encode(
                SigningKey::from_bytes(&[71; 32])
                    .sign(&history.receipt.signing_bytes().unwrap())
                    .to_bytes(),
            );
        }
        let id = game.id.clone();
        game.source = chess_core::RecordSource::OfficialMatch {
            match_id: id.clone(),
            rating_event_id: None,
            receipt: Some(chess_core::SignedReceiptRef {
                id: id.clone(),
                sha256: history.receipt.history_hash().unwrap(),
            }),
        };
        game.mode = chess_core::GameMode::Ranked;
        (
            Record {
                id: id.clone(),
                revision: game.revision,
                data: Data::Game(game),
            },
            Record {
                id,
                revision: 0,
                data: Data::ServerReceipt(Box::new(history)),
            },
        )
    }

    pub fn trust() -> ReceiptTrust {
        let key = ed25519_dalek::SigningKey::from_bytes(&[71; 32])
            .verifying_key()
            .to_bytes();
        ReceiptTrust::from_pins([("fixture".into(), key)])
            .unwrap()
            .with_anchors([anchor()])
            .unwrap()
    }

    pub async fn generation_guard<B: Backend>(repo: &Repository<B>) {
        assert_eq!(
            repo.get(&Key::new(Kind::Profile, "me"))
                .await
                .unwrap()
                .unwrap()
                .revision,
            3
        );
    }
}

#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod browser {
    use chess_store::{Repository, receipt::ReceiptTrust, web::IndexedDb};
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub async fn run_repository() -> Result<usize, JsError> {
        let adapter = IndexedDb::open().await?;
        assert!(adapter.strict_durability_requested());
        let repo = Repository::new(adapter, ReceiptTrust::default());
        Ok(super::suite::run(&repo).await)
    }

    #[wasm_bindgen]
    pub async fn reopen_repository() -> Result<usize, JsError> {
        let repo = Repository::new(IndexedDb::open().await?, ReceiptTrust::default());
        super::suite::generation_guard(&repo).await;
        Ok(super::suite::library_count(&repo).await)
    }

    #[wasm_bindgen]
    pub async fn rich_repository() -> Result<usize, JsError> {
        let repo = Repository::new(IndexedDb::open().await?, super::suite::trust());
        Ok(super::suite::supplementary(&repo).await.len())
    }

    #[wasm_bindgen]
    pub async fn competing_write(name: String) -> Result<String, JsError> {
        let repo = Repository::new(IndexedDb::open().await?, ReceiptTrust::default());
        let record = super::suite::profile(4, name);
        Ok(match repo.persist(Some(3), &record).await {
            Ok(()) => "committed".into(),
            Err(error) => format!("{error:?}"),
        })
    }

    #[wasm_bindgen]
    pub async fn export_history() -> Result<String, JsError> {
        use chess_store::backup::ExportBundle;
        let repo = Repository::new(IndexedDb::open().await?, ReceiptTrust::default());
        let snapshot = repo.snapshot().await?;
        let bundle =
            ExportBundle::build(&snapshot, "cross-origin", "2026-12-11T00:00:00Z", 100_000)?;
        let ExportBundle::Single { file } = bundle else {
            unreachable!()
        };
        Ok(String::from_utf8(file)?)
    }

    #[wasm_bindgen]
    pub async fn import_history(backup: String) -> Result<usize, JsError> {
        use chess_store::backup::{ConflictPolicy, ExportBundle};
        let repo = Repository::new(IndexedDb::open().await?, ReceiptTrust::default());
        let preview = repo
            .preview_import(&ExportBundle::Single {
                file: backup.into_bytes(),
            })
            .await?;
        repo.merge_import(preview, ConflictPolicy::Reject).await?;
        Ok(super::suite::library_count(&repo).await)
    }

    #[wasm_bindgen]
    pub async fn derived_cache_fallback() -> Result<bool, JsError> {
        let repo = Repository::new(IndexedDb::open().await?, ReceiptTrust::default());
        let hash = repo.cache_put(b"derived locally").await?;
        let valid = repo.cache_get(&hash).await?.as_deref() == Some(b"derived locally");
        repo.cache_evict().await?;
        Ok(valid && repo.cache_get(&hash).await?.is_none())
    }

    #[wasm_bindgen]
    pub async fn opened_capability() -> String {
        use chess_store::web::BrowserStorage;
        match BrowserStorage::open().await {
            Ok(adapter) => format!(
                "{:?}",
                Repository::new(adapter, ReceiptTrust::default()).capability()
            ),
            Err(error) => format!("{error:?}"),
        }
    }

    #[wasm_bindgen]
    pub async fn quota_write() -> Result<String, JsError> {
        let repo = Repository::new(IndexedDb::open().await?, ReceiptTrust::default());
        use sha2::{Digest, Sha256};
        for attempt in 0..16u32 {
            let mut value = Vec::new();
            for index in 0..8192u32 {
                let mut input = [0; 8];
                input[..4].copy_from_slice(&attempt.to_le_bytes());
                input[4..].copy_from_slice(&index.to_le_bytes());
                value.extend_from_slice(&Sha256::digest(input));
            }
            if let Err(error) = repo.cache_put(&value).await {
                return Ok(format!("{error:?}"));
            }
        }
        Ok("committed".to_owned())
    }
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn main() {
    use chess_store::{Repository, native::Redb, receipt::ReceiptTrust};
    if let Some(path) = std::env::args_os().nth(1) {
        if path == "--ipc-check" {
            let db = std::env::args_os().nth(2).unwrap();
            let repo = Repository::new(
                Redb::open(std::path::Path::new(&db)).unwrap(),
                ReceiptTrust::default(),
            );
            let item = futures_lite::future::block_on(repo.get(&chess_store::Key::new(
                chess_store::records::Kind::Profile,
                "me",
            )))
            .unwrap();
            assert_eq!(item, Some(suite::profile(1, "ipc passed".into())));
            println!("Native WebView called the scoped command and redb reopened at revision 1.");
            return;
        }
        if path == "--dto" {
            use std::io::BufRead;
            for line in std::io::stdin().lock().lines() {
                let valid = chess_store::backup::check_record_dto(line.unwrap().as_bytes()).is_ok();
                println!("{valid}");
            }
            return;
        }
        let directory = tempfile::tempdir().unwrap();
        let repo = Repository::new(
            Redb::open(&directory.path().join("rich.redb")).unwrap(),
            suite::trust(),
        );
        let fixture = futures_lite::future::block_on(suite::supplementary(&repo));
        std::fs::write(path, fixture).unwrap();
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("local.redb");
    futures_lite::future::block_on(async {
        let repo = Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
        let now = std::time::Instant::now();
        let count = suite::run(&repo).await;
        println!(
            "redb suite {count} games in {} ms, file {} bytes",
            now.elapsed().as_millis(),
            std::fs::metadata(&path).unwrap().len()
        );
        drop(repo);
        let reopened = Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
        suite::generation_guard(&reopened).await;
        assert_eq!(suite::library_count(&reopened).await, count);
    });
}

#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
fn main() {}
