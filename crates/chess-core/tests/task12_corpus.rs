use std::collections::{BTreeMap, BTreeSet};

use chess_core::{
    AnalysisTree, BotId, Color, GameResult, Position, TerminationReason, Variant,
    corpus::{Corpus, PAGE_SIZE, restore_study_source},
    import_pgn,
    universe::{HeadToHead, OpponentProfiles, ROSTER},
};
use serde_json::{Value, json};

const INDEX: &[u8] = include_bytes!("../../../assets/bot-corpus/v1/manifest.json");
const HASH: &str = include_str!("../../../assets/bot-corpus/v1/manifest.sha256");
const PACK: &[u8] = include_bytes!("../../../assets/bot-corpus/v1/games.jsonl");

#[test]
fn coverage_and_every_completed_game_replay() {
    let corpus = Corpus::load_verified(INDEX, PACK, HASH).unwrap();
    let mut graph = BTreeMap::<BotId, Vec<BotId>>::new();
    let mut distinct = BTreeSet::new();
    let mut outcomes = [0; 3]; // white, draw, black
    let mut variants = [0; 2];
    let mut plies = 0;
    let mut totals = BTreeMap::<BotId, HeadToHead>::new();
    let total = corpus.count(None, None);
    assert!(total >= 24);
    assert_eq!(corpus.page(None, None, 0).len(), PAGE_SIZE);
    assert_eq!(corpus.page(None, None, 1).len(), total - PAGE_SIZE);
    assert!(corpus.page(None, None, usize::MAX).is_empty());
    for page in 0..total.div_ceil(PAGE_SIZE) {
        for summary in corpus.page(None, None, page) {
            let game = corpus.game(&summary.id).unwrap();
            let game_record = game.record();
            let dto = game_record.dto();
            let moves = dto.moves.iter().map(|m| m.uci.clone()).collect::<Vec<_>>();
            assert!(distinct.insert((dto.initial_fen.clone(), moves.clone())));
            assert!(dto.time_control.is_none() && !game.pgn().contains("[Date "));
            let document = import_pgn(game.pgn().as_bytes(), |_| game_record.id()).unwrap();
            let parsed = document.games()[0].record().dto();
            assert_eq!(parsed.variant, dto.variant);
            assert_eq!(parsed.initial_fen, dto.initial_fen);
            assert_eq!(parsed.outcome.result, dto.outcome.result);
            assert!(parsed.moves.iter().map(|m| &m.uci).eq(moves.iter()));
            let mut position = game_record.initial_position().clone();
            for uci in moves {
                position = position.after(position.parse_uci(&uci).unwrap()).unwrap();
            }
            assert_eq!(&position, game_record.final_position());
            assert!(matches!(
                dto.outcome.reason,
                TerminationReason::Checkmate
                    | TerminationReason::Stalemate
                    | TerminationReason::DeadPosition
                    | TerminationReason::Claimed(_)
                    | TerminationReason::FivefoldRepetition
                    | TerminationReason::SeventyFiveMove
            ));
            if dto.variant == Variant::Chess960 {
                assert_ne!(*game_record.initial_position(), Position::default());
                assert!(dto.indexed_start.is_some());
                variants[1] += 1;
            } else {
                variants[0] += 1;
            }
            plies += summary.plies;
            let [white, black] = summary.bots;
            graph.entry(white).or_default().push(black);
            graph.entry(black).or_default().push(white);
            let result = match dto.outcome.result {
                GameResult::Win(Color::White) => 0,
                GameResult::Draw => 1,
                GameResult::Win(Color::Black) => 2,
                GameResult::Unfinished => panic!("unfinished game in publication"),
            };
            outcomes[result] += 1;
            for (bot, side) in [(white, 0), (black, 2)] {
                let counts = totals.entry(bot).or_default();
                if result == 1 {
                    counts.draws += 1;
                } else if result == side {
                    counts.wins += 1;
                } else {
                    counts.losses += 1;
                }
            }
        }
    }
    let mut reached = BTreeSet::new();
    let mut pending = vec![ROSTER[0].id];
    while let Some(bot) = pending.pop() {
        if reached.insert(bot) {
            pending.extend(&graph[&bot]);
        }
    }
    assert_eq!(reached.len(), ROSTER.len());
    assert!(variants.into_iter().all(|count| count > 0));
    for bot in &ROSTER {
        let counts = corpus.totals(bot.id, None);
        assert_eq!(counts, totals[&bot.id]);
        assert!(counts.games() >= 2);
    }
    println!(
        "{total} unique games, {variants:?} Standard/960, {outcomes:?} White/draw/Black, {plies} plies, {} connected bots",
        reached.len()
    );
}

#[test]
fn bad_assets_fall_back_without_mutating_personal_state_or_a_pinned_study() {
    let corpus = Corpus::load_verified(INDEX, PACK, HASH).unwrap();
    let id = &corpus.page(None, None, 0)[0].id;
    let original = corpus.game(id).unwrap();
    let tree = AnalysisTree::from_record(original.record()).unwrap();
    let pinned = corpus.pin_study_source(id).unwrap();
    let mut archive: Value = serde_json::from_slice(INDEX).unwrap();
    archive["version"] = json!(2);
    let new_index = serde_json::to_vec(&archive).unwrap();
    let replacement = Corpus::load(&new_index, PACK).unwrap();
    assert_eq!(replacement.version(), 2);
    assert_ne!(replacement.pin_study_source(id).unwrap(), pinned);
    let restored = restore_study_source(&pinned).unwrap();
    assert_eq!(
        tree.export_annotated_pgn(restored.record()).unwrap(),
        original.pgn()
    );
    assert_eq!(restored.pgn(), original.pgn());

    let mut profiles = OpponentProfiles::default();
    profiles.set_favorite(ROSTER[0].id, true).unwrap();
    let before = profiles.encode().unwrap();
    let mut damaged_pack = PACK.to_owned();
    damaged_pack[10] ^= 1;
    assert!(Corpus::load_verified(INDEX, &damaged_pack, HASH).is_err());
    assert!(Corpus::load_verified(&new_index, PACK, HASH).is_err());
    assert!(corpus.game("missing").is_err());
    assert!(
        tree.export_annotated_pgn(restore_study_source(&pinned).unwrap().record())
            .is_ok()
    );
    assert_eq!(profiles.encode().unwrap(), before);

    let mut bad: Value = serde_json::from_slice(&pinned).unwrap();
    bad["payload"]["transcript"]["moves"][0]["uci"] = json!("a1a8");
    assert!(restore_study_source(&serde_json::to_vec(&bad).unwrap()).is_err());
    let mut bogus_draw: Value = serde_json::from_slice(&pinned).unwrap();
    let transcript = &mut bogus_draw["payload"]["transcript"];
    transcript["moves"].as_array_mut().unwrap().truncate(1);
    transcript["revision"] = json!(2);
    transcript["outcome"] = json!({"result":"Draw", "reason":{"Claimed":"ThreefoldRepetition"}});
    assert!(restore_study_source(&serde_json::to_vec(&bogus_draw).unwrap()).is_err());
}
