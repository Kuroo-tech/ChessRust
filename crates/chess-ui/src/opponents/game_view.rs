use chess_bot::AiRoute;
use chess_core::{Action, Color, DrawClaim, GameId, GameStatus, Position, universe::BotProfile};
use chess_ui::interaction::{ContextKey, Mode};
use leptos::{either::Either, prelude::*};

use super::{Arena, StartChoice, avatar, save_banner, time_now};
use crate::{
    board::{self, Frame, Material, Player},
    board_model::record_transition,
    local_game::{LocalGame, game_id},
    settings::{Settings, display_language},
    ui::{
        ICON_FLAG, ICON_FLIP, ICON_HANDSHAKE, ICON_PLAY, ICON_UNDO, ICON_ZEN, NotationMove, Step,
        action_button, format_result, format_time_control, icon, notation_grid, transport_bar,
    },
};

pub(super) fn view(arena: Arena, id: GameId, human: Option<Color>) -> impl IntoView + use<> {
    let settings = expect_context::<Settings>();
    let facing = board::facing(human.unwrap_or(Color::White), settings);
    let frame: Signal<Option<Frame>> = Memo::new(move |_| {
        arena.game.with(|game| {
            let game = game.as_ref()?;
            let board = &game.board;
            if board.id() != id {
                return None;
            }
            let cursor = arena.cursor.get();
            let position = match cursor {
                Some(0) => board.initial_position().clone(),
                Some(ply) => Position::from_variant_fen(
                    board.variant(),
                    &board.moves().nth(ply - 1)?.fen_after,
                )
                .ok()?,
                None => board.position().clone(),
            };
            let recent = match cursor {
                Some(0) => None,
                Some(ply) => board.moves().nth(ply - 1),
                None => board.moves().last(),
            };
            Some(Frame {
                position,
                transition: recent
                    .and_then(|mv| record_transition(board.variant(), &mv.fen_before, mv.mv)),
                inspect_targets: cursor.is_none()
                    && board.status() == GameStatus::Ongoing
                    && human.is_none_or(|human| board.position().side_to_move() == human),
            })
        })
    })
    .into();
    let controls = board::Controls {
        access: Signal::derive(move || {
            arena.game.with(|game| {
                let ctx = game.as_ref()?.context();
                let live = arena.cursor.get().is_none();
                (ctx.key.game == id).then_some(board::Access {
                    key: ctx.key,
                    mode: if live { ctx.mode } else { Mode::Inspect },
                    available: if live {
                        ctx.available
                            && arena.save_error.get().is_none()
                            && arena.confirm.get().is_none()
                    } else {
                        true
                    },
                })
            })
        }),
        interaction: arena.interaction,
        play: Callback::new(move |request| arena.play(request, time_now())),
        premove: human.is_some(),
        save: None,
        suggestions: None,
    };
    let material: Signal<Material> = Memo::new(move |_| {
        arena.game.with(|game| {
            game.as_ref().map_or_else(Material::default, |game| {
                let board = &game.board;
                let cursor = arena.cursor.get().unwrap_or(board.moves().len());
                let history = board
                    .moves()
                    .take(cursor)
                    .filter_map(|mv| record_transition(board.variant(), &mv.fen_before, mv.mv));
                frame.with(|frame| {
                    Material::new(
                        frame.as_ref().map_or(board.position(), |f| &f.position),
                        history,
                    )
                })
            })
        })
    })
    .into();
    // The panel is rebuilt on each ply. Keep the keyboard disclosure for this game.
    let advanced = RwSignal::new(false);
    Effect::new(move |_| {
        if arena.save_error.get().is_some() {
            advanced.set(true);
        }
    });
    let clock = Memo::new(move |_| {
        let now = arena.now.get();
        arena.game.with(|g| {
            g.as_ref()
                .and_then(|g| g.board.clock_view(now).ok().flatten())
        })
    });
    let player = move |color| {
        let bot = arena.game.with_untracked(|g| {
            let practice = g.as_ref()?.practice.as_ref()?;
            (Some(color) != human)
                .then(|| BotProfile::by_id(practice.opponent.id()))
                .flatten()
        });
        let lang = display_language();
        let player = Player {
            name: match (human, bot) {
                (_, Some(bot)) => bot.handle.to_owned(),
                (Some(_), None) => lang.label("You", "Bạn").into(),
                (None, _) => lang.color(color).into(),
            },
            rating_label: if let Some(bot) = bot {
                if bot.difficulty() == "Moderate" {
                    lang.label("AI · Moderate", "AI · Vừa")
                } else {
                    lang.label("AI · Challenging", "AI · Khó")
                }
            } else {
                lang.label("Unrated", "Không tính Elo")
            },
            avatar: bot.map(avatar),
            open: Some(Callback::new(move |()| arena.open_profile(color))),
            clock_id: if color == human.unwrap_or(Color::White) {
                "player-clock"
            } else {
                "opponent-clock"
            },
        };
        board::strip(color, player, material, clock.into())
    };
    let lang = display_language();
    view! {
        <article id="practice-game" class="game-workspace" class:zen=move || arena.zen.get() data-game-id=game_id(id)>
            <div class="workspace">
                <div class="board-column">
                    {move || player(!facing.get())}
                    {board::interactive_board(frame, facing, controls)}
                    {move || player(facing.get())}
                    <button type="button" class="zen-exit btn-secondary btn-sm"
                        on:click=move |_| arena.zen.set(false)>
                        {icon(ICON_ZEN, 16)}
                        {lang.label("Exit Zen", "Thoát Zen")}
                    </button>
                    {move || arena.quick_sheet.get().map(|color| quick_sheet(arena, color))}
                    {move || arena.zen.get().then(|| view! {
                        <p class="zen-status" role="status">{arena.message}</p>
                    })}
                </div>
                <div class="side-panel card game-panel">
                    {move || arena.game.with(|game| game.as_ref().map(|game| game_panel(arena, game, settings, advanced)))}
                </div>
            </div>
        </article>
    }
}

fn quick_sheet(arena: Arena, color: Color) -> impl IntoView + use<> {
    let lang = display_language();
    let bot = arena.game.with_untracked(|game| {
        let game = game.as_ref()?;
        (game.human()? != color)
            .then(|| BotProfile::by_id(game.practice.as_ref()?.opponent.id()))
            .flatten()
    });
    view! {
        <aside class="local-quick-sheet card" role="dialog" aria-label=lang.label("Player profile", "Hồ sơ người chơi")>
            <div class="quick-sheet-head">
                <strong>{lang.label("Player details", "Thông tin người chơi")}</strong>
                <button type="button" class="btn-ghost btn-sm" autofocus
                    on:click=move |_| arena.close_profile()>{lang.label("Close profile", "Đóng hồ sơ")}</button>
            </div>
            {move || arena.game.with(|g| g.as_ref().and_then(|game| {
                (game.board.status() == GameStatus::Ongoing && game.board.clock()?.anchor().is_some())
                    .then(|| view! { <p class="profile-clock" role="status">{lang.label(
                        "Clock running while you view this profile",
                        "Đồng hồ vẫn chạy khi bạn xem hồ sơ này",
                    )}</p> })
            }))}
            {bot.map_or_else(
                || Either::Left(view! {
                    <p>{format!("{} · {}", lang.color(color), lang.label("Local player · Unrated", "Người chơi tại chỗ · Không tính Elo"))}</p>
                }),
                |bot| Either::Right(view! {
                    <div class="quick-sheet-bot">
                        <img src=avatar(bot) width="44" height="44" alt=""/>
                        <div>
                            <strong>{bot.handle}</strong>
                            <small class="muted">{format!("{} · {}", lang.label("Fictional AI", "AI hư cấu"), super::roster::difficulty(bot))}</small>
                        </div>
                    </div>
                    <p class="muted">{super::roster::description(bot)}</p>
                }),
            )}
        </aside>
    }
}

fn browse(arena: Arena, cursor: Option<usize>) {
    arena
        .interaction
        .update(|input| input.position_changed(false));
    arena.cursor.set(cursor);
}

fn game_panel(
    arena: Arena,
    game: &LocalGame,
    settings: Settings,
    advanced: RwSignal<bool>,
) -> impl IntoView + use<> {
    let board = &game.board;
    let human = game.human();
    let side = board.position().side_to_move();
    let ongoing = board.status() == GameStatus::Ongoing;
    let paused = matches!(board.status(), GameStatus::Paused(_));
    let human_turn = ongoing && human.is_none_or(|human| human == side);
    let player = human.unwrap_or(side);
    let offer = board.draw_offer();
    let moves = human_turn.then(|| move_options(board.position()));
    let lang = display_language();
    let id = game_id(board.id());
    let review = format!("#review/{id}");
    let history = board
        .moves()
        .map(|mv| (mv.ply.0 as usize, mv.san.clone()))
        .collect::<Vec<_>>();
    let plies = history.len();
    let undo = ongoing && plies > 0 && (human.is_none() || (human_turn && plies > 1));

    let opponent_title = game.practice.as_ref().map_or_else(
        || {
            lang.label("Local Two Players", "Hai người tại chỗ")
                .to_owned()
        },
        |p| format!("vs {}", p.opponent.handle()),
    );
    let mode_tag = match game.route {
        Some(AiRoute::Challenge) => lang.label("Practice", "Đấu tập"),
        Some(AiRoute::RequestedBand | AiRoute::OtherBand | AiRoute::WidenedPractice) => {
            lang.label("Quick match AI", "Ghép nhanh AI")
        }
        None if human.is_some() => lang.label("Practice", "Đấu tập"),
        None => lang.label("Pass & Play", "Luân phiên"),
    };
    let time_tag = format_time_control(board.clock().map(|c| c.time_control()), lang);
    let variant_tag = lang.variant(board.variant());

    let verdict = board.finalized_record().map(|record| {
        let outcome = record.outcome();
        let (tone, reason, headline) = format_result(outcome.result, outcome.reason, human, lang);
        (tone, reason, headline)
    });

    view! {
        <header class="game-panel-header">
            <div class="game-context-info">
                <h3 class="game-title">{opponent_title}</h3>
                <span class="game-meta muted">{format!("{variant_tag} · {time_tag} · {mode_tag}")}</span>
            </div>
            <div class="game-header-tools">
                <button type="button" class="btn-icon flip-board"
                    aria-label=lang.label("Flip board", "Lật bàn cờ")
                    title=lang.label("Flip board", "Lật bàn cờ")
                    disabled=move || settings.loading()
                    aria-pressed=move || settings.flipped().to_string()
                    on:click=move |_| settings.flip()>
                    {icon(ICON_FLIP, 18)}
                </button>
                <button type="button" class="btn-icon"
                    aria-label=lang.label("Zen mode", "Chế độ Zen")
                    title=lang.label("Zen mode", "Chế độ Zen")
                    on:click=move |_| arena.zen.set(true)>
                    {icon(ICON_ZEN, 18)}
                </button>
            </div>
        </header>

        {verdict.map(|(tone, reason, headline)| {
            let banner_class = match tone {
                "win" => "game-result result-win",
                "loss" => "game-result result-loss",
                _ => "game-result result-draw",
            };
            view! {
                <section class=banner_class aria-label=lang.label("Game result", "Kết quả ván cờ")>
                    <div id="local-verdict" role="status" class="result-headline">
                        <strong>{headline}</strong>
                        <span class="muted">{format!("{reason} · {}", lang.label("Unrated", "Không tính Elo"))}</span>
                    </div>
                    <div class="result-actions">
                        {move || (!arena.temporary.get() && arena.ready_for_game()).then(|| view! {
                            <a id="review-game" class="btn-primary result-review-cta" href=review.clone()>
                                {lang.label("Review game", "Xem lại ván")}
                            </a>
                        })}
                        {action_button(
                            Some("rematch-bot"),
                            "btn-secondary btn-sm",
                            lang.label("Rematch", "Đấu lại"),
                            None,
                            Signal::derive(move || !arena.ready_for_game()),
                            Callback::new(move |()| arena.request(StartChoice::Rematch)),
                        )}
                        {action_button(
                            None,
                            "btn-secondary btn-sm",
                            lang.label("New game", "Ván mới"),
                            None,
                            Signal::derive(|| false),
                            Callback::new(move |()| arena.router.go(if human.is_some() { "play" } else { "play/local" })),
                        )}
                        {action_button(
                            None,
                            "btn-secondary btn-sm",
                            lang.label("Games", "Kho ván"),
                            None,
                            Signal::derive(|| false),
                            Callback::new(move |()| arena.router.go("games")),
                        )}
                    </div>
                </section>
            }
        })}

        <section class="notation-panel" aria-label=lang.label("Move history", "Biên bản nước đi")
            on:keydown=move |event| {
                match event.key().as_str() {
                    "Home" => {
                        event.prevent_default();
                        browse(arena, Some(0));
                    }
                    "End" => {
                        event.prevent_default();
                        browse(arena, None);
                    }
                    "ArrowLeft" => {
                        event.prevent_default();
                        let cur = arena.cursor.get_untracked().unwrap_or(plies);
                        browse(arena, Some(cur.saturating_sub(1)));
                    }
                    "ArrowRight" => {
                        event.prevent_default();
                        if let Some(cur) = arena.cursor.get_untracked() {
                            if cur + 1 >= plies {
                                browse(arena, None);
                            } else {
                                browse(arena, Some(cur + 1));
                            }
                        }
                    }
                    _ => {}
                }
            }>
            {transport_bar(
                [
                    lang.label("Start position", "Thế cờ đầu"),
                    lang.label("Previous move", "Nước trước"),
                    lang.label("Next move", "Nước sau"),
                    lang.label("Latest move", "Nước mới nhất"),
                ],
                Signal::derive(move || plies > 0 && arena.cursor.get() != Some(0)),
                Signal::derive(move || arena.cursor.get().is_some()),
                Callback::new(move |step| match step {
                    Step::First => browse(arena, Some(0)),
                    Step::Prev => {
                        let cur = arena.cursor.get_untracked().unwrap_or(plies);
                        browse(arena, Some(cur.saturating_sub(1)));
                    }
                    Step::Next => {
                        if let Some(cur) = arena.cursor.get_untracked() {
                            if cur + 1 >= plies {
                                browse(arena, None);
                            } else {
                                browse(arena, Some(cur + 1));
                            }
                        }
                    }
                    Step::Last => browse(arena, None),
                }),
                Some(view! {
                    {move || arena.cursor.get().map(|_| view! {
                        <button type="button" id="return-live" class="btn-primary btn-sm return-live-btn"
                            on:click=move |_| browse(arena, None)>
                            {lang.label("Return to live", "Về nước hiện tại")}
                        </button>
                    })}
                }.into_any()),
            )}

            {notation_grid(
                Signal::derive(move || {
                    let cur = arena.cursor.get();
                    history
                        .iter()
                        .map(|(ply, san)| NotationMove {
                            id: *ply,
                            move_no: ply.div_ceil(2) as u64,
                            is_white: ply % 2 == 1,
                            san: san.clone(),
                            active: cur == Some(*ply) || (cur.is_none() && *ply == plies),
                            dot: None,
                        })
                        .collect()
                }),
                lang.label(
                    "No moves yet · Make a move on the board.",
                    "Chưa có nước đi · Hãy đi quân trên bàn cờ.",
                ),
                Callback::new(move |ply| {
                    if ply == plies {
                        browse(arena, None);
                    } else {
                        browse(arena, Some(ply));
                    }
                }),
            )}
        </section>

        {(ongoing || paused).then(|| view! {
            <div class="game-actions-bar">
                {paused.then(|| view! {
                    <button type="button" id="resume-game" class="btn-primary" on:click=move |_| {
                        arena.audio.unlock();
                        arena.apply(time_now(), Action::Resume);
                    }>
                        {icon(ICON_PLAY, 16)}
                        {lang.label("Resume game", "Tiếp tục ván cờ")}
                    </button>
                })}
                {((ongoing || paused) && plies < 2).then(|| view! {
                    <button type="button" id="abort-game" class="btn-secondary"
                        on:click=move |_| arena.confirm.set(Some(Action::Abort))>
                        {lang.label("Abort", "Hủy ván")}
                    </button>
                })}
                {ongoing.then(|| view! {
                    <button type="button" id="resign-practice" class="btn-secondary"
                        on:click=move |_| arena.confirm.set(Some(Action::Resign { side: player }))>
                        {icon(ICON_FLAG, 16)}
                        {lang.label("Resign", "Đầu hàng")}
                    </button>
                })}
                {human_turn.then_some(view! {
                    <button type="button" id="offer-draw" class="btn-secondary" disabled=offer.is_some()
                        on:click=move |_| arena.apply(time_now(), Action::OfferDraw { side: player })>
                        {icon(ICON_HANDSHAKE, 16)}
                        {lang.label("Offer draw", "Đề nghị hòa")}
                    </button>
                })}
                {(human.is_none() && offer.is_some()).then(|| view! {
                    <button type="button" id="accept-draw" class="btn-primary" on:click=move |_| {
                        if let Some(by) = offer { arena.apply(time_now(), Action::AcceptDraw { side: !by }); }
                    }>{lang.label("Accept draw", "Chấp nhận hòa")}</button>
                })}
                {human_turn.then(|| claim_dialog(arena, ContextKey::for_game(board)))}
                {undo.then(|| view! {
                    <button type="button" id="undo-move" class="btn-ghost" on:click=move |_| {
                        arena.cursor.set(None);
                        arena.apply(time_now(), Action::Undo);
                        if human.is_some() { arena.apply(time_now(), Action::Undo); }
                        arena.search();
                    }>
                        {icon(ICON_UNDO, 16)}
                        {lang.label("Undo", "Đi lại")}
                    </button>
                })}
                {(human.is_some() && !human_turn && ongoing).then(|| view! {
                    <button type="button" id="retry-ai" class="btn-secondary"
                        on:click=move |_| arena.search()>
                        {lang.label("Retry AI", "Thử lại AI")}
                    </button>
                })}
            </div>
        })}

        {move || arena.confirm.get().map(|action| view! {
            <div class="confirm-bar" role="alertdialog" aria-label=lang.label("Confirm end of game", "Xác nhận kết thúc ván")>
                <p>{if matches!(action, Action::Abort) {
                    lang.label("Abort this game?", "Hủy ván cờ này?")
                } else {
                    lang.label("Resign this game?", "Đầu hàng ván cờ này?")
                }}</p>
                <div class="button-row">
                    <button type="button" id="confirm-end-game" class="btn-danger btn-sm" on:click=move |_| {
                        arena.confirm.set(None);
                        arena.apply(time_now(), action);
                    }>{lang.label("Confirm", "Xác nhận")}</button>
                    <button type="button" class="btn-secondary btn-sm" autofocus
                        on:click=move |_| arena.confirm.set(None)>{lang.label("Keep playing", "Chơi tiếp")}</button>
                </div>
            </div>
        })}

        <details class="game-advanced" prop:open=advanced>
            // Native toggle is queued and can arrive after a move replaces the panel.
            <summary on:click=move |event| {
                event.prevent_default();
                advanced.update(|open| *open = !*open);
            }>{lang.label("Accessibility, keyboard & save details", "Trợ năng, phím tắt & lưu trữ")}</summary>
            <div class="game-advanced-body">
                {save_banner(arena)}
                {human_turn.then(|| view! {
                    <label class="field">{lang.label("Legal moves (keyboard/screen reader)", "Nước đi hợp lệ (bàn phím)")}
                        <select id="practice-move" disabled=move || arena.cursor.get().is_some() || arena.save_error.get().is_some() || arena.confirm.get().is_some()
                            on:change=move |event| arena.human_move(&event_target_value(&event))>
                            <option value="">{lang.label("Choose move", "Chọn nước đi")}</option>
                            {moves}
                        </select>
                    </label>
                })}
                <p class="muted small-copy">{lang.label(
                    "Arrow keys navigate squares. Enter or Space selects. Escape clears selection or exits Zen. F flips the board.",
                    "Phím mũi tên di chuyển ô. Enter hoặc Space chọn ô. Escape bỏ chọn hoặc thoát Zen. F lật bàn cờ.",
                )}</p>
            </div>
        </details>
    }
}

fn move_options(position: &Position) -> impl IntoView + use<> {
    position
        .legal_moves()
        .into_iter()
        .filter_map(|mv| {
            let uci = position.uci(mv).ok()?;
            let san = position.san(mv).ok()?;
            Some(view! { <option value=uci>{san}</option> })
        })
        .collect_view()
}

fn claim_dialog(arena: Arena, key: ContextKey) -> impl IntoView {
    let lang = display_language();
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let selected = RwSignal::new(String::new());
    let opened = RwSignal::new(false);
    let blocked = move || {
        arena.cursor.get().is_some()
            || arena.confirm.get().is_some()
            || arena.save_error.get().is_some()
    };
    let preview = move || {
        if !opened.get() {
            return None;
        }
        arena.game.with_untracked(|game| {
            let board = &game.as_ref()?.board;
            if ContextKey::for_game(board) != key {
                return None;
            }
            let uci = selected.get();
            let proposed = if uci.is_empty() {
                None
            } else {
                Some(board.position().parse_uci(&uci).ok()?)
            };
            let claim = [DrawClaim::FiftyMove, DrawClaim::ThreefoldRepetition]
                .into_iter()
                .find(|claim| board.can_claim(*claim, proposed))?;
            let san = proposed
                .and_then(|mv| board.position().san(mv).ok())
                .unwrap_or_default();
            let rule = match claim {
                DrawClaim::ThreefoldRepetition => {
                    lang.label("Claim repetition draw", "Đòi hòa lặp thế cờ")
                }
                DrawClaim::FiftyMove => lang.label("Claim fifty-move draw", "Đòi hòa 50 nước"),
            };
            Some((
                Action::ClaimDraw { claim, proposed },
                format!("{rule} {san}"),
            ))
        })
    };
    let remaining = move || {
        if !opened.get() {
            return None;
        }
        let now = arena.now.get();
        arena.game.with_untracked(|game| {
            let clock = game.as_ref()?.board.clock_view(now).ok()??;
            Some(board::clock_text(
                clock.remaining_ms[clock.active_side? as usize],
            ))
        })
    };
    let title = lang.label("Claim a draw", "Đòi hòa theo luật");
    view! {
        <button type="button" id="claim-draw" class="btn-ghost btn-sm" disabled=blocked on:click=move |_| {
            opened.set(true);
            if let Some(d) = dialog.get_untracked() && d.show_modal().is_err() {
                opened.set(false);
                arena.message.set(lang.label("Cannot open draw options", "Không mở được tùy chọn hòa"));
            }
        }>{title}</button>
        <dialog class="panel modal-dialog" node_ref=dialog aria-label=title on:close=move |_| { opened.set(false); selected.set(String::new()); }>
            <label class="field">{title}
                <select id="claim-move" prop:value=selected autofocus on:change=move |ev| selected.set(event_target_value(&ev))>
                    <option value="">{lang.label("Current position", "Thế cờ hiện tại")}</option>
                    {move || opened.get().then(|| arena.game.with_untracked(|game| {
                        let board = &game.as_ref()?.board;
                        Some(move_options(board.position()))
                    }))}
                </select>
            </label>
            <p class="muted">{lang.label("The move will not be played.", "Nước dự định sẽ không được đi.")}</p>
            <span role="timer">{move || remaining().map(|time| format!("{} {time}", lang.label("Clock running", "Đồng hồ đang chạy")))}</span>
            <div class="button-row">
                <button type="button" id="submit-claim" class="btn-primary" disabled=move || blocked() || preview().is_none() on:click=move |_| {
                    if let Some(d) = dialog.get_untracked() && d.open() && !untrack(blocked)
                        && let Some((action, _)) = untrack(preview) {
                        d.close();
                        arena.apply(time_now(), action);
                    }
                }>{move || preview().map_or_else(|| lang.label("Claim unavailable", "Chưa đủ điều kiện").to_owned(), |(_, label)| label)}</button>
                <button type="button" class="btn-secondary" on:click=move |_| if let Some(d) = dialog.get_untracked() { d.close(); }>{lang.label("Cancel", "Hủy")}</button>
            </div>
        </dialog>
    }
}
