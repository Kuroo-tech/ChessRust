use chess_bot::{BotAction, BotError, BotPolicy, BotStyle, SearchSignal};
use chess_core::{
    ChessGame, GameId, GameMode, LiveTimeControl, MonotonicMs, MoveProvenance, Rating,
    RealtimePreset, StartGame, StartPosition,
};
use std::time::{Duration, Instant};

#[test]
fn native_executor_uses_live_reducer_and_rejects_late_stale_and_ranked_practice() {
    let start = Instant::now();
    let sample = || SearchSignal {
        now: MonotonicMs(start.elapsed().as_millis() as u64),
        cancelled: false,
    };
    let policy = BotPolicy::practice(Rating::INITIAL, BotStyle::Balanced, 7);
    let mut request = StartGame::casual(
        GameId(10),
        StartPosition::Standard,
        Some(LiveTimeControl::Preset(RealtimePreset::Bullet1_0)),
        MonotonicMs(0),
    );
    let mut game = ChessGame::start(request.clone()).unwrap();
    let decision = policy.decide(&game, None, sample).unwrap();
    assert!(matches!(decision.decision().action, BotAction::Play(_)));
    assert!(decision.command(&game, MonotonicMs(0)).is_none());
    assert!(
        decision
            .command(&game, decision.decision().deadline)
            .is_none()
    );
    while sample().now.0 < decision.decision().play_at.0 {
        std::thread::sleep(Duration::from_millis(2));
    }
    let now = sample().now;
    game.apply(decision.command(&game, now).unwrap()).unwrap();
    assert_eq!(game.moves().last().unwrap().provenance, MoveProvenance::Bot);
    assert_eq!(
        game.clock().unwrap().remaining_ms(chess_core::Color::White),
        60_000 - now.0
    );
    assert!(decision.command(&game, now).is_none());

    request.mode = GameMode::Ranked;
    assert!(matches!(
        policy.decide(&ChessGame::start(request).unwrap(), None, sample),
        Err(BotError::InvalidTurn)
    ));
}
