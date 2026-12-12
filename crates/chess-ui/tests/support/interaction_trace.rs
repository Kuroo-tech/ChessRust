use chess_core::{
    Action, ChessGame, Color, GameCommand, GameError, GameEvent, GameId, GameMode, GameStatus,
    GameTransition, MonotonicMs, Move, MoveProvenance, Position, Promotion, Revision, Square,
    StartGame, StartPosition, TimeControl, Variant,
};
use chess_ui::interaction::{
    BoardContext, BoardInteraction, Button, ContextKey, DrawTool, Feedback, Ink, MARK_LIMIT, Mode,
    MoveRequest, Pointer, PointerBinding,
};

fn game(variant: Variant, fen: Option<&str>) -> ChessGame {
    let position = fen.map_or(StartPosition::Standard, |fen| {
        StartPosition::Custom(Position::from_variant_fen(variant, fen).unwrap())
    });
    ChessGame::start(StartGame {
        game_id: GameId(101),
        expected_revision: Revision(0),
        mode: GameMode::Casual,
        position,
        time_control: Some(TimeControl {
            base_ms: 1_000,
            increment_ms: 200,
        }),
        now: MonotonicMs(100),
    })
    .unwrap()
}

fn context(game: &ChessGame, mode: Mode) -> BoardContext<'_> {
    BoardContext {
        key: ContextKey::for_game(game),
        position: game.position(),
        mode,
        available: game.status() == GameStatus::Ongoing,
    }
}

fn accept(game: &mut ChessGame, action: Action, now: u64) -> GameTransition {
    game.apply(GameCommand {
        game_id: game.id(),
        expected_revision: game.revision(),
        now: MonotonicMs(now),
        action,
    })
    .unwrap()
}

fn opponent(game: &mut ChessGame, uci: &str, now: u64) -> GameTransition {
    let mv = game.position().parse_uci(uci).unwrap();
    accept(
        game,
        Action::Play {
            mv,
            provenance: MoveProvenance::Bot,
        },
        now,
    )
}

fn square(name: &str) -> Square {
    name.parse().unwrap()
}

fn point(id: i32, name: Option<&str>, x: f64) -> Pointer {
    Pointer {
        id,
        square: name.map(square),
        x,
        y: 10.0,
    }
}

fn binding(button: Button, touch: bool) -> PointerBinding {
    PointerBinding {
        button,
        touch,
        modifier_draw: false,
        ink_override: None,
    }
}

fn tap(input: &mut BoardInteraction, ctx: BoardContext<'_>, name: &str) -> Option<MoveRequest> {
    let point = point(1, Some(name), 10.0);
    assert!(input.down(ctx, point, binding(Button::Primary, false)));
    input.up(ctx, point)
}

fn select(input: &mut BoardInteraction, ctx: BoardContext<'_>, from: &str, to: &str) {
    assert_eq!(input.activate(ctx, square(from)), None);
    assert_eq!(input.activate(ctx, square(to)), None);
}

fn pointer_input() -> String {
    let mut game = game(Variant::Standard, None);
    let mut input = BoardInteraction::default();
    let mode = Mode::Hotseat;
    let ctx = context(&game, mode);
    let from = point(1, Some("e2"), 10.0);
    let to = point(1, Some("e4"), 30.0);
    assert!(input.down(ctx, from, binding(Button::Primary, true)));
    assert!(!input.down(
        ctx,
        point(2, Some("d2"), 12.0),
        binding(Button::Primary, true)
    ));
    input.motion(point(1, Some("e3"), 17.0));
    assert_eq!(input.drag_squares(), None);
    input.motion(point(1, Some("e3"), 18.0));
    assert_eq!(input.drag_squares(), Some((Square::E2, Some(Square::E3))));
    assert_eq!(input.up(ctx, point(2, Some("e4"), 32.0)), None);
    assert_eq!(game.moves().len(), 0);
    assert_eq!(input.up(ctx, point(1, None, 80.0)), None);
    assert_eq!(input.drag_squares(), None);
    assert!(input.down(ctx, from, binding(Button::Primary, false)));
    input.cancel_pointer(1);
    assert_eq!(input.up(ctx, to), None);
    assert!(input.down(ctx, from, binding(Button::Primary, false)));
    assert_eq!(input.up(ctx, point(1, Some("e3"), 13.0)), None);
    assert_eq!(input.selected(), Some(Square::E2));
    let click = tap(&mut input, ctx, "e4").unwrap();
    assert!(input.down(ctx, from, binding(Button::Primary, false)));
    input.motion(to);
    let drag = input.up(ctx, to).unwrap();
    assert_eq!(drag, click);
    assert_eq!(input.up(ctx, to), None);
    assert_eq!(input.activate(ctx, Square::E2), None);
    assert_eq!(input.activate(ctx, Square::E4), Some(drag));
    let event = drag.apply_local(&mut game, MonotonicMs(130)).unwrap();
    let fen = game.position().to_string();
    assert_eq!(
        click.apply_local(&mut game, MonotonicMs(140)),
        Err(GameError::StaleRevision)
    );
    assert_eq!(game.position().to_string(), fen);
    assert_eq!(game.moves().len(), 1);
    assert!(matches!(event.event, GameEvent::MovePlayed(_)));
    fen
}

fn annotations() -> String {
    let game = game(Variant::Standard, None);
    let ctx = context(&game, Mode::Hotseat);
    let mut input = BoardInteraction::default();
    let from = point(4, Some("e2"), 15.0);
    let to = point(4, Some("e4"), 30.0);
    let arrow = |input: &mut BoardInteraction, binding| {
        assert!(input.down(ctx, from, binding));
        input.motion(to);
        assert!(input.mark_preview().is_some());
        assert_eq!(input.up(ctx, to), None);
    };
    arrow(&mut input, binding(Button::Secondary, false));
    assert_eq!(input.marks().len(), 1);
    arrow(&mut input, binding(Button::Secondary, false));
    assert!(input.marks().is_empty());
    arrow(
        &mut input,
        PointerBinding {
            modifier_draw: true,
            ink_override: Some(Ink::Red),
            ..binding(Button::Primary, false)
        },
    );
    assert_eq!(input.marks()[0].ink, Ink::Red);
    input.set_tool(DrawTool::Arrow);
    arrow(&mut input, binding(Button::Primary, true));
    assert_eq!(input.marks().len(), 2);
    select(&mut input, ctx, "e2", "e4");
    assert_eq!(input.marks().len(), 1);
    input.set_retain_marks(true);
    input.position_changed(true);
    assert_eq!(input.marks().len(), 1);
    input.position_changed(false);
    assert!(input.marks().is_empty());
    input.set_tool(DrawTool::Square);
    for square in Square::ALL {
        assert_eq!(input.activate(ctx, square), None);
    }
    input.set_ink(Ink::Blue);
    assert_eq!(input.activate(ctx, Square::E2), None);
    assert_eq!(input.feedback(), Feedback::MarkLimit);
    assert_eq!(input.marks().len(), MARK_LIMIT);
    assert_eq!(game.moves().len(), 0);
    input.clear_marks();
    assert!(input.marks().is_empty());
    format!("bounded at {MARK_LIMIT}, revision {:?}", game.revision())
}

struct Special {
    name: &'static str,
    variant: Variant,
    fen: &'static str,
    queued: (&'static str, &'static str),
    opponent: &'static str,
    promotion: Option<Promotion>,
    expected: Option<&'static str>,
}

fn special(case: Special) -> String {
    let mut game = game(case.variant, Some(case.fen));
    let side = !game.position().side_to_move();
    let mode = Mode::Practice(side);
    let mut input = BoardInteraction::default();
    input.set_premove_enabled(true);
    let ctx = context(&game, mode);
    select(&mut input, ctx, case.queued.0, case.queued.1);
    if let Some(promotion) = case.promotion {
        assert_eq!(input.queued_squares(), None);
        assert_eq!(input.promotion_target(), Some(square(case.queued.1)));
        assert_eq!(input.promote(ctx, promotion), None);
    }
    if case.name != "unresolved promotion" {
        assert_eq!(
            input.queued_squares(),
            Some((square(case.queued.0), square(case.queued.1)))
        );
    }
    assert_eq!(input.release_premove(ctx, true), None);
    let event = opponent(&mut game, case.opponent, 153);
    let ctx = context(&game, mode);
    assert_eq!(input.release_premove(ctx, true), None);
    assert_eq!(input.acknowledge(ctx, event), case.expected.is_some());
    let eligible = input.release_premove(ctx, true);
    assert_eq!(
        eligible
            .map(|request| ctx.position.uci(request.mv).unwrap())
            .as_deref(),
        case.expected
    );
    assert_eq!(input.release_premove(ctx, true), None);
    if let Some(request) = eligible {
        assert!(matches!(
            request
                .apply_local(&mut game, MonotonicMs(172))
                .unwrap()
                .event,
            GameEvent::MovePlayed(_)
        ));
        assert_eq!(game.moves().len(), 2);
        let clock = game.clock().unwrap();
        assert_eq!(clock.remaining_ms(side), 1_181);
        assert_eq!(clock.remaining_ms(!side), 1_147);
    } else {
        assert_eq!(game.moves().len(), 1);
        assert_eq!(game.clock().unwrap().remaining_ms(side), 1_000);
    }
    format!(
        "{} {} {:?}",
        case.name,
        game.position(),
        game.clock().unwrap()
    )
}

fn lifecycle() -> String {
    let mut statuses = Vec::new();
    for interruption in [
        "disconnect",
        "recovery",
        "game",
        "variant",
        "revision",
        "flag",
        "opponent flag",
        "cancel",
        "correspondence",
        "authority",
        "duplicate",
    ] {
        let mut game = game(Variant::Standard, None);
        let mode = match interruption {
            "authority" => Mode::Realtime(Color::Black),
            "correspondence" => Mode::Correspondence(Color::Black),
            _ => Mode::Practice(Color::Black),
        };
        let mut input = BoardInteraction::default();
        input.set_premove_enabled(true);
        let ctx = context(&game, mode);
        select(&mut input, ctx, "d7", "d5");
        select(&mut input, ctx, "e7", "e5");
        if interruption == "correspondence" {
            assert_eq!(input.queued_squares(), None);
            opponent(&mut game, "e2e4", 150);
            let ctx = context(&game, mode);
            assert_eq!(tap(&mut input, ctx, "e7"), None);
            let normal = tap(&mut input, ctx, "e5").unwrap();
            assert_eq!(normal.authority_intent(), Some((ctx.key, normal.mv)));
            assert_eq!(
                normal.apply_local(&mut game, MonotonicMs(150)),
                Err(GameError::InvalidState)
            );
            assert_eq!(game.moves().len(), 1);
            statuses.push(interruption);
            continue;
        }
        assert_eq!(input.queued_squares(), Some((Square::E7, Square::E5)));
        if interruption == "disconnect" {
            input.position_changed(false);
        }
        let event = if interruption == "recovery" {
            accept(&mut game, Action::RecoverClock, 153)
        } else {
            opponent(
                &mut game,
                "e2e4",
                if interruption == "opponent flag" {
                    1_100
                } else {
                    153
                },
            )
        };
        let mut ctx = context(&game, mode);
        match interruption {
            "game" => ctx.key.game = GameId(77),
            "revision" => ctx.key.revision = Revision(ctx.key.revision.0 + 1),
            "variant" => ctx.key.variant = Variant::Chess960,
            _ => {}
        }
        assert_eq!(
            input.acknowledge(ctx, event),
            matches!(interruption, "flag" | "cancel" | "authority" | "duplicate")
        );
        if interruption == "cancel" {
            input.cancel_premove();
        }
        if interruption == "duplicate" {
            assert!(!input.acknowledge(ctx, event));
        }
        if interruption == "authority" {
            let request = input.release_premove(ctx, true).unwrap();
            assert_eq!(
                request.authority_intent(),
                Some((
                    ctx.key,
                    Move::Ordinary {
                        from: Square::E7,
                        to: Square::E5
                    }
                ))
            );
            assert_eq!(
                request.apply_local(&mut game, MonotonicMs(166)),
                Err(GameError::InvalidState)
            );
            assert_eq!(game.moves().len(), 1);
        } else {
            let before = game.moves().len();
            let before_deadline = interruption != "flag";
            let ready = input.release_premove(ctx, before_deadline);
            assert_eq!(ready, None);
            assert_eq!(game.moves().len(), before);
            if interruption == "flag" {
                let event = accept(&mut game, Action::Flag, 1_153);
                assert!(matches!(event.event, GameEvent::Finished(_)));
                assert_eq!(game.clock().unwrap().remaining_ms(Color::Black), 0);
            }
        }
        assert_eq!(input.queued_squares(), None);
        statuses.push(interruption);
    }
    statuses.join(", ")
}

pub fn trace() -> String {
    let mut rows = vec![pointer_input(), annotations(), lifecycle()];
    let standard = Variant::Standard;
    let frc = Variant::Chess960;
    for (name, variant, fen, from, to, reply, promotion, expected) in [
        (
            "EP",
            standard,
            "k7/3p4/8/4P3/8/8/8/7K b - - 0 1",
            "e5",
            "d6",
            "d7d5",
            None,
            Some("e5d6"),
        ),
        (
            "EP unavailable",
            standard,
            "k7/3p4/8/4P3/8/8/8/7K b - - 0 1",
            "e5",
            "d6",
            "a8b8",
            None,
            None,
        ),
        (
            "Standard castle",
            standard,
            "k7/8/8/8/8/8/8/4K2R b K - 0 1",
            "e1",
            "g1",
            "a8b8",
            None,
            Some("e1g1"),
        ),
        (
            "rook only",
            frc,
            "k7/8/8/8/8/8/8/6KR b H - 0 1",
            "g1",
            "h1",
            "a8b8",
            None,
            Some("g1h1"),
        ),
        (
            "king only",
            frc,
            "k7/8/8/8/8/8/8/4KR2 b F - 0 1",
            "e1",
            "f1",
            "a8b8",
            None,
            Some("e1f1"),
        ),
        (
            "swap",
            frc,
            "k7/8/8/8/8/8/8/5KR1 b G - 0 1",
            "f1",
            "g1",
            "a8b8",
            None,
            Some("f1g1"),
        ),
        (
            "check invalidates",
            standard,
            "k7/8/8/8/8/8/r7/4K2R b K - 0 1",
            "h1",
            "h2",
            "a2e2",
            None,
            None,
        ),
        (
            "path attacked",
            standard,
            "k7/8/8/8/8/8/r7/4K2R b K - 0 1",
            "e1",
            "g1",
            "a2f2",
            None,
            None,
        ),
        (
            "source captured",
            standard,
            "4k3/8/8/8/8/8/1r6/1N5K b - - 0 1",
            "b1",
            "c3",
            "b2b1",
            None,
            None,
        ),
        (
            "promotion",
            standard,
            "7k/P7/8/8/8/8/8/7K b - - 0 1",
            "a7",
            "a8",
            "h8g8",
            Some(Promotion::Knight),
            Some("a7a8n"),
        ),
        (
            "unresolved promotion",
            standard,
            "7k/P7/8/8/8/8/8/7K b - - 0 1",
            "a7",
            "a8",
            "h8g8",
            None,
            None,
        ),
        (
            "Black promotion",
            frc,
            "7k/8/8/8/8/8/p7/7K w - - 0 1",
            "a2",
            "a1",
            "h1g1",
            Some(Promotion::Bishop),
            Some("a2a1b"),
        ),
    ] {
        rows.push(special(Special {
            name,
            variant,
            fen,
            queued: (from, to),
            opponent: reply,
            promotion,
            expected,
        }));
    }
    rows.join("\n")
}
