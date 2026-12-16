use chess_core::{
    Color, GameRecordDto, GameResult, RealtimePreset, TerminationReason, TimeControl,
    review_data::Eval, worker::PlayStyle,
};
use leptos::{either::Either, prelude::*};

use crate::settings::DisplayLanguage;

pub(crate) const ICON_HOME: &str =
    "M3 10.5L12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1z";
pub(crate) const ICON_PLAY: &str = "M6 4l14 8-14 8z";
pub(crate) const ICON_BOT: &str = "M12 2v3M7 8h10a3 3 0 0 1 3 3v6a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3v-6a3 3 0 0 1 3-3zm2 5h.01M15 13h.01M9 17h6";
pub(crate) const ICON_USERS: &str = "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zm13 10v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75";
pub(crate) const ICON_PUZZLE: &str =
    "M12 2v4M12 18v4M2 12h4M18 12h4M12 6a6 6 0 1 0 0 12 6 6 0 0 0 0-12z";
pub(crate) const ICON_LEARN: &str = "M12 6.5C9.5 4.5 5.5 4.2 3 5.5v13C5.5 17.2 9.5 17.5 12 19.5c2.5-2 6.5-2.3 9-1v-13c-2.5-1.3-6.5-1-9 1zm0 0v13";
pub(crate) const ICON_ANALYSIS: &str = "M3 3v18h18M7 14l4-4 4 3 5-6";
pub(crate) const ICON_GAMES: &str = "M4 5h16M4 10h16M4 15h10M4 20h10M18 15l3 3-3 3";
pub(crate) const ICON_PROFILE: &str =
    "M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z";
pub(crate) const ICON_SETTINGS: &str = "M4 7h6m4 0h6M4 17h10m4 0h2M12 7a2 2 0 1 1-4 0 2 2 0 0 1 4 0zm6 10a2 2 0 1 1-4 0 2 2 0 0 1 4 0z";
pub(crate) const ICON_MORE: &str = "M5 12h.01M12 12h.01M19 12h.01";
pub(crate) const ICON_FLIP: &str = "M7 4v16m0 0-3-3m3 3 3-3M17 20V4m0 0-3 3m3-3 3 3";
pub(crate) const ICON_ZEN: &str = "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5";
pub(crate) const ICON_FIRST: &str = "M6 5v14M18 6l-8 6 8 6z";
pub(crate) const ICON_PREV: &str = "M15 6l-6 6 6 6";
pub(crate) const ICON_NEXT: &str = "M9 6l6 6-6 6";
pub(crate) const ICON_LAST: &str = "M18 5v14M6 6l8 6-8 6z";
pub(crate) const ICON_STAR: &str =
    "M12 2l3.1 6.3 6.9 1-5 4.9 1.2 6.8L12 17.8 5.8 21l1.2-6.8-5-4.9 6.9-1z";
pub(crate) const ICON_FLAG: &str = "M5 21V4m0 0h11l-2 4.5L16 13H5";
pub(crate) const ICON_HANDSHAKE: &str =
    "M11 17l-4-4a2.8 2.8 0 0 1 4-4l1 1 1-1a2.8 2.8 0 0 1 4 4l-4 4m-5-1 2 2";
pub(crate) const ICON_UNDO: &str = "M9 14L4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11";
pub(crate) const ICON_SUN_MOON: &str = "M12 3v2M12 19v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M3 12h2M19 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10z";
pub(crate) const ICON_CLOCK: &str = "M12 7v5l3 2M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z";
pub(crate) const ICON_ARROW_RIGHT: &str = "M5 12h14m-6-6 6 6-6 6";

pub(crate) fn icon(path: &'static str, size: u32) -> impl IntoView {
    view! {
        <svg class="ui-icon" viewBox="0 0 24 24" width=size height=size aria-hidden="true">
            <path d=path />
        </svg>
    }
}

pub(crate) fn player_names(dto: &GameRecordDto, lang: DisplayLanguage) -> (String, String) {
    let from_parts = dto.metadata.participants.as_ref().map(|[w, b]| {
        (
            w.label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            b.label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
        )
    });
    let tag_val = |name: &str| {
        dto.tags
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))
            .map(|t| t.value.trim())
            .filter(|s| !s.is_empty() && *s != "?")
            .map(str::to_owned)
    };
    let white = from_parts
        .as_ref()
        .and_then(|(w, _)| w.clone())
        .or_else(|| tag_val("White"))
        .unwrap_or_else(|| lang.color(Color::White).into());
    let black = from_parts
        .and_then(|(_, b)| b)
        .or_else(|| tag_val("Black"))
        .unwrap_or_else(|| lang.color(Color::Black).into());
    (white, black)
}

pub(crate) fn format_time_control(tc: Option<TimeControl>, lang: DisplayLanguage) -> String {
    tc.map_or_else(
        || lang.label("Untimed", "Không đồng hồ").into(),
        |tc| {
            let mins = tc.base_ms / 60_000;
            let rem_secs = (tc.base_ms % 60_000) / 1_000;
            let inc = tc.increment_ms / 1_000;
            if rem_secs == 0 {
                format!("{mins}+{inc}")
            } else {
                format!("{mins}:{rem_secs:02}+{inc}")
            }
        },
    )
}

pub(crate) fn speed_category(preset: RealtimePreset, lang: DisplayLanguage) -> &'static str {
    match preset {
        RealtimePreset::Bullet1_0 => lang.label("Bullet", "Siêu chớp"),
        RealtimePreset::Blitz3_0
        | RealtimePreset::Blitz3_2
        | RealtimePreset::Blitz5_0
        | RealtimePreset::Blitz5_3 => lang.label("Blitz", "Cờ chớp"),
        RealtimePreset::Rapid10_0
        | RealtimePreset::Rapid10_5
        | RealtimePreset::Rapid15_10
        | RealtimePreset::Rapid30_0 => lang.label("Rapid", "Cờ nhanh"),
    }
}

pub(crate) fn format_move_count(plies: usize, lang: DisplayLanguage) -> String {
    let moves = plies.div_ceil(2);
    match (moves, lang) {
        (0, DisplayLanguage::English) => "0 moves".into(),
        (1, DisplayLanguage::English) => "1 move".into(),
        (_, DisplayLanguage::English) => format!("{moves} moves"),
        (_, DisplayLanguage::Vietnamese) => format!("{moves} nước"),
    }
}

pub(crate) fn termination_label(reason: TerminationReason, lang: DisplayLanguage) -> &'static str {
    match reason {
        TerminationReason::Checkmate => lang.label("Checkmate", "Chiếu hết"),
        TerminationReason::Stalemate => lang.label("Stalemate", "Hết nước đi"),
        TerminationReason::DeadPosition => {
            lang.label("Insufficient material", "Không đủ lực lượng")
        }
        TerminationReason::Claimed(chess_core::DrawClaim::ThreefoldRepetition) => {
            lang.label("Threefold repetition", "Lặp thế ba lần")
        }
        TerminationReason::Claimed(chess_core::DrawClaim::FiftyMove) => {
            lang.label("Fifty-move rule", "Luật 50 nước")
        }
        TerminationReason::FivefoldRepetition => {
            lang.label("Fivefold repetition", "Lặp thế năm lần")
        }
        TerminationReason::SeventyFiveMove => lang.label("75-move rule", "Luật 75 nước"),
        TerminationReason::Timeout { .. } => lang.label("Time expired", "Hết giờ"),
        TerminationReason::Resignation { .. } => lang.label("Resignation", "Đầu hàng"),
        TerminationReason::AgreedDraw => lang.label("Agreed draw", "Hòa thỏa thuận"),
        TerminationReason::Aborted => lang.label("Aborted", "Đã hủy"),
        TerminationReason::Imported => lang.label("Imported result", "Kết quả nhập"),
        TerminationReason::AdjudicationUncertain { .. } => {
            lang.label("Time expired · Uncertain", "Hết giờ · Chưa phân xử")
        }
    }
}

pub(crate) fn format_result(
    result: GameResult,
    reason: TerminationReason,
    perspective: Option<Color>,
    lang: DisplayLanguage,
) -> (&'static str, &'static str, String) {
    let (tone, headline) = match result {
        GameResult::Unfinished => (
            "neutral",
            lang.label("Aborted", "Không tính điểm").to_owned(),
        ),
        GameResult::Draw => ("neutral", lang.label("Draw", "Hòa").to_owned()),
        GameResult::Win(winner) => match perspective {
            Some(human) if winner == human => {
                ("win", lang.label("You won", "Bạn thắng").to_owned())
            }
            Some(_) => ("loss", lang.label("You lost", "Bạn thua").to_owned()),
            None => (
                "win",
                match winner {
                    Color::White => lang.label("White won", "Trắng thắng").to_owned(),
                    Color::Black => lang.label("Black won", "Đen thắng").to_owned(),
                },
            ),
        },
    };
    (tone, termination_label(reason, lang), headline)
}

pub(crate) fn bot_style_class(style: PlayStyle) -> &'static str {
    match style {
        PlayStyle::Aggressive => "style-aggressive",
        PlayStyle::Defensive => "style-defensive",
        PlayStyle::Tactical => "style-tactical",
        PlayStyle::Positional => "style-positional",
        PlayStyle::Endgame => "style-endgame",
        PlayStyle::Unorthodox => "style-unorthodox",
        PlayStyle::Balanced | PlayStyle::Quiet => "style-balanced",
    }
}

pub(crate) fn style_label(style: PlayStyle, lang: DisplayLanguage) -> &'static str {
    match style {
        PlayStyle::Balanced => lang.label("Balanced", "Cân bằng"),
        PlayStyle::Tactical => lang.label("Tactical", "Chiến thuật"),
        PlayStyle::Quiet => lang.label("Quiet", "Điềm tĩnh"),
        PlayStyle::Aggressive => lang.label("Aggressive", "Tấn công"),
        PlayStyle::Defensive => lang.label("Defensive", "Phòng thủ"),
        PlayStyle::Positional => lang.label("Positional", "Thế trận"),
        PlayStyle::Endgame => lang.label("Endgame", "Tàn cuộc"),
        PlayStyle::Unorthodox => lang.label("Unorthodox", "Phá cách"),
    }
}

pub(crate) fn eval_white_pct(eval: Option<Eval>) -> f64 {
    match eval {
        None => 50.0,
        Some(Eval::Cp(cp)) => (50.0 + 45.0 * (f64::from(cp) / 400.0).tanh()).clamp(5.0, 95.0),
        Some(Eval::Mate {
            side: Color::White, ..
        }) => 97.0,
        Some(Eval::Mate {
            side: Color::Black, ..
        }) => 3.0,
    }
}

pub(crate) fn eval_short_label(eval: Option<Eval>) -> String {
    match eval {
        None => "—".into(),
        Some(Eval::Cp(cp)) => format!("{:+.1}", f64::from(cp) / 100.0),
        Some(Eval::Mate { side, plies }) => {
            let moves = plies.div_ceil(2);
            let sign = if side == Color::White { "+" } else { "-" };
            format!("{sign}M{moves}")
        }
    }
}

pub(crate) fn eval_bar(white_pct: Signal<f64>, label: Signal<String>) -> impl IntoView {
    view! {
        <div class="eval-bar" role="img" aria-label=move || format!("{} {}", crate::settings::display_language().label("Evaluation for White", "Đánh giá cho Trắng"), label.get())>
            <div class="eval-fill" style:height=move || format!("{:.1}%", white_pct.get())></div>
            <span class="eval-readout">{label}</span>
        </div>
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct NotationMove {
    pub id: usize,
    pub move_no: u64,
    pub is_white: bool,
    pub san: String,
    pub active: bool,
    pub dot: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    First,
    Prev,
    Next,
    Last,
}

pub(crate) fn page_header_plain(
    title_id: &'static str,
    title: &'static str,
    subtitle: &'static str,
) -> impl IntoView {
    view! {
        <header class="page-header">
            <div>
                <h2 id=title_id>{title}</h2>
                <p class="page-subtitle">{subtitle}</p>
            </div>
        </header>
    }
}

pub(crate) fn page_header(
    title_id: &'static str,
    title: String,
    subtitle: String,
    right: AnyView,
) -> impl IntoView {
    view! {
        <header class="page-header">
            <div>
                <h2 id=title_id>{title}</h2>
                <p class="page-subtitle">{subtitle}</p>
            </div>
            {right}
        </header>
    }
}

pub(crate) fn action_button(
    id: Option<&'static str>,
    cls: &'static str,
    label: &'static str,
    icon_path: Option<&'static str>,
    disabled: Signal<bool>,
    on_click: Callback<()>,
) -> impl IntoView {
    view! {
        <button type="button" id=id class=cls disabled=disabled on:click=move |_| on_click.run(())>
            {icon_path.map(|p| icon(p, 16))}
            {label}
        </button>
    }
}

pub(crate) fn transport_bar(
    labels: [&'static str; 4],
    can_prev: Signal<bool>,
    can_next: Signal<bool>,
    on_step: Callback<Step>,
    trailing: Option<AnyView>,
) -> impl IntoView {
    let items = [
        (Step::First, ICON_FIRST, labels[0], can_prev),
        (Step::Prev, ICON_PREV, labels[1], can_prev),
        (Step::Next, ICON_NEXT, labels[2], can_next),
        (Step::Last, ICON_LAST, labels[3], can_next),
    ];
    view! {
        <div class="notation-transport">
            {items.into_iter().map(|(step, ic, label, enabled)| view! {
                <button type="button" class="btn-icon btn-sm"
                    aria-label=label title=label
                    disabled=move || !enabled.get()
                    on:click=move |_| on_step.run(step)>
                    {icon(ic, 16)}
                </button>
            }).collect_view()}
            {trailing}
        </div>
    }
}

pub(crate) fn notation_grid(
    moves: Signal<Vec<NotationMove>>,
    empty_text: &'static str,
    on_select: Callback<usize>,
) -> impl IntoView {
    let render_cell = move |m: NotationMove| {
        let num = m.is_white.then(|| format!("{}.", m.move_no));
        let id = m.id;
        let active = m.active;
        view! {
            <li class="ply-cell" class:ply-white=m.is_white data-num=num>
                <button type="button" class="move-btn"
                    class:active-move=active
                    aria-pressed=if active { "true" } else { "false" }
                    on:click=move |_| on_select.run(id)>
                    <span>{m.san}</span>
                    {m.dot.map(|cls| view! {
                        <span class=format!("review-class-dot {cls}") aria-hidden="true"></span>
                    })}
                </button>
            </li>
        }
    };

    // Keep the current move visible without scrolling the board or its ancestors.
    let list = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        moves.track();
        leptos::leptos_dom::helpers::request_animation_frame(move || {
            let Some(list) = list.try_get_untracked().flatten() else {
                return;
            };
            if let Ok(Some(current)) = list.query_selector(".active-move") {
                let viewport = list.get_bounding_client_rect();
                let row = current.get_bounding_client_rect();
                let delta = (row.top() - viewport.top()).min(0.0)
                    + (row.bottom() - viewport.bottom()).max(0.0);
                list.set_scroll_top(list.scroll_top() + delta.round() as i32);
            }
        });
    });
    view! {
        <div class="local-moves" node_ref=list>
            {move || {
                let items = moves.get();
                if items.is_empty() {
                    Either::Left(view! { <p class="notation-empty muted">{empty_text}</p> })
                } else {
                    Either::Right(view! {
                        <ol class="moves notation-grid">{items.into_iter().map(render_cell).collect_view()}</ol>
                    })
                }
            }}
        </div>
    }
}
