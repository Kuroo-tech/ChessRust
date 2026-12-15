use chess_bot::AiRoute;
use chess_core::{
    Action, Color, DrawClaim, GameId, GameResult, GameStatus, Position, universe::BotProfile,
};
use chess_ui::interaction::{ContextKey, Mode};
use leptos::prelude::*;

use super::{Arena, StartChoice, avatar, time_now};
use crate::{
    board::{self, Frame, Material, Player},
    board_model::record_transition,
    local_game::{LocalGame, game_id},
    settings::Settings,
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
        let lang = crate::settings::display_language();
        let player = Player {
            name: match (human, bot) {
                (_, Some(bot)) => format!("{} · AI", bot.handle),
                (Some(_), None) => lang.label("You", "Bạn").into(),
                (None, _) => lang.color(color).into(),
            },
            rating_label: if bot.is_some() {
                lang.label("Practice only", "Chỉ đấu tập")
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
    let lang = crate::settings::display_language();
    view! {
        <article id="practice-game" class:zen=move || arena.zen.get() data-game-id=game_id(id)>
            <div class="workspace">
                <div class="board-column">
                    {move || player(!facing.get())}
                    {board::interactive_board(frame, facing, controls)}
                    {move || player(facing.get())}
                    <button class="zen-exit" on:click=move |_| arena.zen.set(false)>{lang.label("Exit Zen", "Thoát Zen")}</button>
                    {move || arena.quick_sheet.get().map(|color| quick_sheet(arena, color))}
                    {move || arena.zen.get().then(|| view! { <p role="status">{arena.message}</p> })}
                </div>
                <div class="side-panel panel">
                    {board::flip_button(settings)}
                    <button on:click=move |_| arena.zen.set(true)>{lang.label("Zen mode", "Chế độ Zen")}</button>
                    <details>
                        <summary>{lang.label("Board keyboard help", "Phím tắt bàn cờ")}</summary>
                        <p>{lang.label(
                            "Arrow keys move focus. Enter or Space selects a square. Escape clears selection or exits Zen. F flips the focused board.",
                            "Phím mũi tên để di chuyển ô. Enter hoặc Space để chọn ô. Escape để bỏ chọn hoặc thoát Zen. F để lật bàn cờ đang chọn.",
                        )}</p>
                    </details>
                    {move || arena.game.with(|game| game.as_ref().map(|game| game_actions(arena, game)))}
                </div>
            </div>
        </article>
    }
}

fn quick_sheet(arena: Arena, color: Color) -> impl IntoView + use<> {
    let lang = crate::settings::display_language();
    let bot = arena.game.with_untracked(|game| {
        let game = game.as_ref()?;
        (game.human()? != color)
            .then(|| BotProfile::by_id(game.practice.as_ref()?.opponent.id()))
            .flatten()
    });
    view! {
        <aside class="local-quick-sheet panel" role="dialog" aria-label=lang.label("Player profile", "Hồ sơ người chơi")>
            <button autofocus on:click=move |_| arena.close_profile()>{lang.label("Close profile", "Đóng hồ sơ")}</button>
            {move || arena.game.with(|g| g.as_ref().and_then(|game| {
                (game.board.status() == GameStatus::Ongoing && game.board.clock()?.anchor().is_some())
                    .then(|| view! { <p class="profile-clock" role="status">{lang.label(
                        "Clock running while you view this profile",
                        "Đồng hồ vẫn chạy khi bạn xem hồ sơ này",
                    )}</p> })
            }))}
            {bot.map_or_else(
                || view! { <p>{format!("{} · {}", lang.color(color), lang.label("Local player · Unrated", "Người chơi tại chỗ · Không tính Elo"))}</p> }.into_any(),
                |bot| view! { <img src=avatar(bot) width="44" height="44" alt=""/>
                    <p>{bot.handle}{lang.label(" · Fictional AI · Practice difficulty ", " · AI hư cấu · Độ khó tập ")}{bot.difficulty()}</p>
                    <p>{bot.description}</p>
                }.into_any(),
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

fn game_actions(arena: Arena, game: &LocalGame) -> impl IntoView + use<> {
    let board = &game.board;
    let human = game.human();
    let side = board.position().side_to_move();
    let ongoing = board.status() == GameStatus::Ongoing;
    let paused = matches!(board.status(), GameStatus::Paused(_));
    let human_turn = ongoing && human.is_none_or(|human| human == side);
    let player = human.unwrap_or(side);
    let offer = board.draw_offer();
    let moves = human_turn.then(|| move_options(board.position()));
    let lang = crate::settings::display_language();
    let verdict = board.finalized_record().map(|record| {
        let outcome = record.outcome();
        let result = match outcome.result {
            GameResult::Unfinished => lang.label("Unscored", "Không tính điểm").into(),
            GameResult::Draw => lang.label("Draw", "Hòa").into(),
            GameResult::Win(winner) if human == Some(winner) => {
                lang.label("You won", "Bạn thắng").into()
            }
            GameResult::Win(_) if human.is_some() => lang.label("You lost", "Bạn thua").into(),
            GameResult::Win(winner) => {
                format!("{} {}", lang.color(winner), lang.label("wins", "thắng"))
            }
        };
        format!(
            "{result} · {}",
            match outcome.reason {
                chess_core::TerminationReason::Checkmate => lang.label("Checkmate", "Chiếu hết"),
                chess_core::TerminationReason::Resignation { .. } =>
                    lang.label("Resignation", "Đầu hàng"),
                chess_core::TerminationReason::Timeout { .. } => lang.label("Flag", "Hết giờ"),
                chess_core::TerminationReason::AgreedDraw =>
                    lang.label("Agreed draw", "Hòa thỏa thuận"),
                chess_core::TerminationReason::Aborted => lang.label("Aborted", "Đã hủy"),
                chess_core::TerminationReason::Claimed(DrawClaim::ThreefoldRepetition) =>
                    lang.label("Threefold repetition claimed", "Đòi hòa do lặp thế ba lần"),
                chess_core::TerminationReason::Claimed(DrawClaim::FiftyMove) =>
                    lang.label("Fifty-move rule claimed", "Đòi hòa theo luật 50 nước"),
                chess_core::TerminationReason::FivefoldRepetition => lang.label(
                    "Automatic draw by fivefold repetition",
                    "Tự động hòa do lặp thế năm lần"
                ),
                chess_core::TerminationReason::SeventyFiveMove => lang.label(
                    "Automatic draw by the 75-move rule",
                    "Tự động hòa theo luật 75 nước"
                ),
                chess_core::TerminationReason::Stalemate =>
                    lang.label("Stalemate", "Hết nước đi hợp lệ"),
                chess_core::TerminationReason::DeadPosition =>
                    lang.label("Dead position", "Thế cờ không thể chiếu hết"),
                chess_core::TerminationReason::Imported =>
                    lang.label("Imported result", "Kết quả nhập từ tệp"),
                chess_core::TerminationReason::AdjudicationUncertain { .. } => lang.label(
                    "Time expired · Result not adjudicated",
                    "Hết giờ · Chưa phân xử kết quả"
                ),
            }
        )
    });
    let id = game_id(board.id());
    let review = format!("#review/{id}");
    let history = board
        .moves()
        .map(|mv| (mv.ply.0 as usize, mv.san.clone()))
        .collect::<Vec<_>>();
    let plies = history.len();
    let undo = ongoing && plies > 0 && (human.is_none() || human_turn && plies > 1);
    let mode = match game.route {
        Some(AiRoute::Challenge) => lang.label("Direct AI challenge", "Thách đấu AI trực tiếp"),
        Some(AiRoute::RequestedBand) => lang.label("AI practice", "Đấu tập AI"),
        Some(AiRoute::OtherBand) => {
            lang.label("AI practice · Alternate band", "Đấu tập AI · Nhóm thay thế")
        }
        Some(AiRoute::WidenedPractice) => {
            lang.label("AI practice · Widened range", "Đấu tập AI · Mở rộng khoảng")
        }
        None if human.is_some() => lang.label("AI practice", "Đấu tập AI"),
        None => lang.label("Local two players", "Hai người tại chỗ"),
    };
    view! {
        <h3>{format!("{} · {mode}", lang.variant(board.variant()))}</h3>
        {paused.then(|| view! {
            <button id="resume-game" on:click=move |_| {
                arena.audio.unlock();
                arena.apply(time_now(), Action::Resume);
            }>{lang.label("Resume game", "Tiếp tục ván cờ")}</button>
        })}
        {human_turn.then(|| view! {
            <label class="field">{lang.label("Legal moves", "Nước đi hợp lệ")}
                <select id="practice-move" disabled=move || arena.cursor.get().is_some() || arena.save_error.get().is_some() || arena.confirm.get().is_some()
                    on:change=move |event| arena.human_move(&event_target_value(&event))>
                    <option value="">{lang.label("Choose move", "Chọn nước đi")}</option>
                    {moves}
                </select>
            </label>
        })}
        {ongoing.then(|| view! {
            <div class="button-row">
                <button class="secondary" id="resign-practice" on:click=move |_| arena.confirm.set(Some(Action::Resign { side: player }))>{lang.label("Resign", "Đầu hàng")}</button>
                {human_turn.then_some(view! {
                    <button id="offer-draw" disabled=offer.is_some()
                        on:click=move |_| arena.apply(time_now(), Action::OfferDraw { side: player })>{lang.label("Offer draw", "Đề nghị hòa")}</button>
                })}
                {(human.is_none() && offer.is_some()).then(|| view! {
                    <button id="accept-draw" on:click=move |_| {
                        if let Some(by) = offer { arena.apply(time_now(), Action::AcceptDraw { side: !by }); }
                    }>{lang.label("Accept draw", "Chấp nhận hòa")}</button>
                })}
                {human_turn.then(|| claim_dialog(arena, ContextKey::for_game(board)))}
                {undo.then(|| view! {
                    <button id="undo-move" on:click=move |_| {
                        arena.cursor.set(None);
                        arena.apply(time_now(), Action::Undo);
                        if human.is_some() { arena.apply(time_now(), Action::Undo); }
                        arena.search();
                    }>{lang.label("Undo", "Đi lại")}</button>
                })}
                {(human.is_some() && !human_turn).then(|| view! {
                    <button id="retry-ai" on:click=move |_| arena.search()>{lang.label("Retry AI", "Thử lại AI")}</button>
                })}
            </div>
        })}
        {((ongoing || paused) && plies < 2).then(|| view! {
            <button id="abort-game" on:click=move |_| arena.confirm.set(Some(Action::Abort))>{lang.label("Abort game", "Hủy ván")}</button>
        })}
        {move || arena.confirm.get().map(|action| view! {
            <div class="panel" role="alertdialog" aria-label=lang.label("Confirm end of game", "Xác nhận kết thúc ván")>
                <p>{if matches!(action, Action::Abort) { lang.label("Abort this game?", "Hủy ván cờ này?") } else { lang.label("Resign this game?", "Đầu hàng ván cờ này?") }}</p>
                <button id="confirm-end-game" on:click=move |_| {
                    arena.confirm.set(None);
                    arena.apply(time_now(), action);
                }>{lang.label("Confirm", "Xác nhận")}</button>
                <button autofocus on:click=move |_| arena.confirm.set(None)>{lang.label("Keep playing", "Chơi tiếp")}</button>
            </div>
        })}
        {verdict.map(|verdict| view! {
            <section class="game-result">
            <p id="local-verdict" role="status">{verdict}" · "{lang.label("Unrated", "Không tính Elo")}</p>
            <button id="rematch-bot" disabled=move || !arena.ready_for_game()
                on:click=move |_| arena.request(StartChoice::Rematch)>
                {lang.label("Rematch", "Đấu lại")}
            </button>
            {move || (!arena.temporary.get() && arena.ready_for_game()).then(|| view! { <a id="review-game" href=review.clone()>{lang.label("Review game", "Xem lại ván")}</a> })}
            <a href="#opponents-heading">{lang.label("New game","Ván mới")}</a>
            <a href="#library">{lang.label("Game archive","Kho ván cờ")}</a>
            </section>
        })}
        <h4>{lang.label("Move history", "Biên bản nước đi")}</h4>
        {move || arena.cursor.get().map(|_| view! {
            <button id="return-live" on:click=move |_| browse(arena, None)>{lang.label("Return to live", "Về nước hiện tại")}</button>
        })}
        <div class="local-moves">
            <button on:click=move |_| browse(arena, Some(0))>{lang.label("Start position", "Thế cờ đầu")}</button>
            <ol class="moves">{history.into_iter().map(|(ply, san)| view! {
                <li><button aria-pressed=move || (arena.cursor.get() == Some(ply)).to_string()
                    on:click=move |_| browse(arena, Some(ply))>{san}</button></li>
            }).collect_view()}</ol>
        </div>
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
    let lang = crate::settings::display_language();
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
        <button id="claim-draw" disabled=blocked on:click=move |_| {
            opened.set(true);
            if let Some(d) = dialog.get_untracked() && d.show_modal().is_err() {
                opened.set(false);
                arena.message.set(lang.label("Cannot open draw options", "Không mở được tùy chọn hòa"));
            }
        }>{title}</button>
        <dialog class="panel" node_ref=dialog aria-label=title on:close=move |_| { opened.set(false); selected.set(String::new()); }>
            <label>{title}
                <select id="claim-move" prop:value=selected autofocus on:change=move |ev| selected.set(event_target_value(&ev))>
                    <option value="">{lang.label("Current position", "Thế cờ hiện tại")}</option>
                    {move || opened.get().then(|| arena.game.with_untracked(|game| {
                        let board = &game.as_ref()?.board;
                        Some(move_options(board.position()))
                    }))}
                </select>
            </label>
            <p>{lang.label("The move will not be played.", "Nước dự định sẽ không được đi.")}</p>
            <span role="timer">{move || remaining().map(|time|format!("{} {time}",lang.label("Clock running","Đồng hồ đang chạy")))}</span>
            <div class="button-row"><button id="submit-claim" disabled=move || blocked() || preview().is_none() on:click=move |_| {
                if let Some(d) = dialog.get_untracked() && d.open() && !untrack(blocked)
                    && let Some((action,_)) = untrack(preview) {
                    d.close();
                    arena.apply(time_now(), action);
                }
            }>{move || preview().map_or_else(||lang.label("Claim unavailable","Chưa đủ điều kiện").to_owned(), |(_,label)| label)}</button>
            <button on:click=move |_| if let Some(d) = dialog.get_untracked() { d.close(); }>{lang.label("Cancel","Hủy")}</button></div>
        </dialog>
    }
}
