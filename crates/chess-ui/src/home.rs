use chess_core::{Color, GameStatus, ParticipantKind, RecordSource, universe::BotProfile};
use chess_store::{
    Page,
    ipc::{GameFilter, Request},
    records::Data,
    web::local_page,
};
use leptos::{either::Either, prelude::*, task::spawn_local};

use crate::{
    local_game::game_id,
    opponents::{Arena, StartChoice, avatar},
    router::Router,
    settings::display_language,
    ui::{
        ICON_ANALYSIS, ICON_ARROW_RIGHT, ICON_BOT, ICON_CLOCK, ICON_PLAY, ICON_PUZZLE, ICON_STAR,
        ICON_USERS, bot_style_class, format_move_count, format_result, format_time_control, icon,
        page_header,
    },
};

pub(crate) fn view(arena: Arena, router: Router) -> impl IntoView {
    let lang = display_language();
    let recent = RwSignal::new(None::<Result<Page, ()>>);
    spawn_local(async move {
        let res = local_page(Request::FilteredGames {
            after: None,
            limit: 5,
            filter: GameFilter::default(),
        })
        .await
        .map_err(|_| ());
        if !recent.is_disposed() {
            recent.set(Some(res));
        }
    });

    let live_summary = move || {
        arena.game.with(|g| {
            let game = g.as_ref()?;
            let board = &game.board;
            let ongoing = matches!(board.status(), GameStatus::Ongoing | GameStatus::Paused(_));
            ongoing.then(|| {
                let opponent = game.practice.as_ref().map_or_else(
                    || {
                        lang.label("Local two players", "Hai người tại chỗ")
                            .to_owned()
                    },
                    |p| p.opponent.handle().to_owned(),
                );
                let variant = lang.variant(board.variant());
                let moves = format_move_count(board.moves().len(), lang);
                let time = format_time_control(board.clock().map(|c| c.time_control()), lang);
                (opponent, variant, moves, time)
            })
        })
    };

    let recoverable = move || {
        let current = arena
            .game
            .with(|g| g.as_ref().map(|g| game_id(g.board.id())));
        arena.recovery.with(|page| {
            let page = page.as_ref()?;
            page.records.iter().find_map(|row| {
                if Some(&row.id) == current.as_ref() {
                    return None;
                }
                let Data::ActiveGame(snap) = &row.data else {
                    return None;
                };
                let opponent = snap.practice.as_ref().map_or_else(
                    || {
                        lang.label("Local two players", "Hai người tại chỗ")
                            .to_owned()
                    },
                    |p| p.opponent.handle().to_owned(),
                );
                Some((
                    row.id.clone(),
                    opponent,
                    lang.variant(snap.variant),
                    format_move_count(snap.moves.len(), lang),
                    format_time_control(snap.time_control, lang),
                ))
            })
        })
    };

    view! {
        <section id="home-workspace" class="workspace-page home-page" aria-labelledby="home-title">
            {page_header(
                "home-title",
                lang.label("Welcome to ChessRust", "Chào mừng đến ChessRust").into(),
                lang.label(
                    "Offline-first chess · Local computer practice, puzzles, review and analysis",
                    "Cờ vua ưu tiên ngoại tuyến · Đấu tập máy, bài tập, xem lại và phân tích",
                ).into(),
                view! {
                    <span class="badge badge-neutral">
                        {icon(ICON_CLOCK, 14)}
                        {lang.label("Offline Practice Ready", "Sẵn sàng ngoại tuyến")}
                    </span>
                }.into_any(),
            )}

            {move || live_summary().map(|(opponent, variant, moves, time)| Either::Left(view! {
                <div class="resume-banner card" role="region" aria-label=lang.label("Active game", "Ván đang chơi")>
                    <div class="resume-info">
                        <span class="badge badge-accent">{lang.label("Game in progress", "Đang thi đấu")}</span>
                        <strong>{format!("{opponent} · {variant}")}</strong>
                        <span class="muted">{format!("{time} · {moves}")}</span>
                    </div>
                    <button type="button" id="home-resume-live" class="btn-primary"
                        on:click=move |_| router.go("game")>
                        {icon(ICON_PLAY, 18)}
                        {lang.label("Resume game", "Tiếp tục ván")}
                    </button>
                </div>
            })).or_else(|| recoverable().map(|(id, opponent, variant, moves, time)| {
                let id_for_btn = id.clone();
                Either::Right(view! {
                    <div class="resume-banner card" role="region" aria-label=lang.label("Saved active game", "Ván đã lưu chưa xong")>
                        <div class="resume-info">
                            <span class="badge badge-info">{lang.label("Paused on this device", "Tạm dừng trên thiết bị")}</span>
                            <strong>{format!("{opponent} · {variant}")}</strong>
                            <span class="muted">{format!("{time} · {moves}")}</span>
                        </div>
                        <button type="button" id="home-resume-saved" class="btn-primary"
                            disabled=move || !arena.ready_for_game()
                            on:click=move |_| arena.recover(id_for_btn.clone())>
                            {icon(ICON_PLAY, 18)}
                            {lang.label("Resume game", "Tiếp tục ván")}
                        </button>
                    </div>
                })
            }))}

            <div class="home-actions-grid">
                {[
                    (
                        true,
                        ICON_BOT,
                        lang.label("Play Computer", "Đấu với máy"),
                        lang.label("Challenge 24 distinct AI personalities or quick-match by difficulty.", "Thách đấu 24 cá tính AI riêng biệt hoặc ghép nhanh theo độ khó."),
                        "home-play-computer",
                        "#play",
                        lang.label("Choose opponent", "Chọn đối thủ"),
                        Some(("home-quick-match", "", lang.label("Quick match", "Đấu nhanh"))),
                    ),
                    (
                        false,
                        ICON_USERS,
                        lang.label("Local Two Players", "Hai người tại chỗ"),
                        lang.label("Pass-and-play on a shared board with optional clocks and Chess960.", "Chơi luân phiên trên cùng bàn cờ với đồng hồ tùy chọn và Chess960."),
                        "home-play-local",
                        "#play/local",
                        lang.label("Set up local game", "Thiết lập ván tại chỗ"),
                        None,
                    ),
                    (
                        false,
                        ICON_PUZZLE,
                        lang.label("Puzzles", "Bài tập chiến thuật"),
                        lang.label("Practice mate-in-one exercises or review saved FSRS tactical cards.", "Luyện chiếu hết 1 nước hoặc ôn các thẻ chiến thuật FSRS đã lưu."),
                        "home-solve-puzzle",
                        "#train/mate",
                        lang.label("Solve puzzles", "Giải bài tập"),
                        Some(("home-fsrs-queue", "#train", lang.label("FSRS Queue", "Hàng đợi FSRS"))),
                    ),
                    (
                        false,
                        ICON_ANALYSIS,
                        lang.label("Analysis & Study", "Phân tích & Học"),
                        lang.label("Explore variations, evaluate lines locally and browse your opening tree.", "Khám phá biến cờ, đánh giá thế cờ cục bộ và xem cây khai cuộc."),
                        "home-open-analysis",
                        "#analysis",
                        lang.label("Analysis board", "Bàn phân tích"),
                        Some(("home-studies", "#study", lang.label("Studies", "Bài học"))),
                    ),
                ].into_iter().map(|(primary, ic, title, desc, cta_id, cta_href, cta_label, secondary)| view! {
                    <article class="card action-card" class:action-card-primary=primary>
                        <div class="action-card-head">
                            <span class="action-icon">{icon(ic, 22)}</span>
                            <div>
                                <h3>{title}</h3>
                                <p class="muted">{desc}</p>
                            </div>
                        </div>
                        <div class="action-card-footer">
                            <a id=cta_id class=if primary { "btn-primary" } else { "btn-secondary" } href=cta_href>
                                {cta_label}
                                {icon(ICON_ARROW_RIGHT, 16)}
                            </a>
                            {secondary.map(|(sec_id, sec_href, sec_label)| if sec_href.is_empty() {
                                Either::Left(view! {
                                    <button type="button" id=sec_id class="btn-secondary"
                                        disabled=move || !arena.ready_for_game()
                                        on:click=move |_| arena.request(StartChoice::Find)>
                                        {sec_label}
                                    </button>
                                })
                            } else {
                                Either::Right(view! { <a id=sec_id class="btn-ghost" href=sec_href>{sec_label}</a> })
                            })}
                        </div>
                    </article>
                }).collect_view()}
            </div>

            <div class="home-lower-grid">
                <section class="card home-section" aria-labelledby="home-recent-title">
                    <div class="section-head">
                        <h3 id="home-recent-title">{lang.label("Recent games", "Ván đấu gần đây")}</h3>
                        <a class="btn-ghost btn-sm" href="#games">{lang.label("All games", "Tất cả ván")}</a>
                    </div>
                    {move || match recent.get() {
                        None => view! {
                            <p class="muted">{lang.label("Loading local games…", "Đang tải ván cục bộ…")}</p>
                        }.into_any(),
                        Some(Err(())) => view! {
                            <p class="muted">{lang.label("Local archive unavailable.", "Kho ván cục bộ không khả dụng.")}</p>
                        }.into_any(),
                        Some(Ok(page)) if page.records.is_empty() => view! {
                            <div class="empty-state">
                                <p class="muted">{lang.label(
                                    "No completed games on this device yet. Play an AI match or solve a starter puzzle.",
                                    "Chưa có ván hoàn tất nào trên thiết bị này. Hãy đấu tập với AI hoặc giải bài tập mở đầu.",
                                )}</p>
                                <div class="button-row">
                                    <button type="button" class="btn-primary btn-sm" on:click=move |_| router.go("play")>
                                        {lang.label("Start a game", "Bắt đầu ván mới")}
                                    </button>
                                    <a class="btn-secondary btn-sm" href="#train/mate">{lang.label("Try a puzzle", "Thử bài tập")}</a>
                                </div>
                            </div>
                        }.into_any(),
                        Some(Ok(page)) => {
                            let rows = page.records.iter().filter_map(|record| {
                                let Data::Game(game) = &record.data else { return None; };
                                let id = game.id.clone();
                                let perspective = game.metadata.participants.as_ref().and_then(|parts| {
                                    let w_bot = parts[0].kind == ParticipantKind::Bot;
                                    let b_bot = parts[1].kind == ParticipantKind::Bot;
                                    match (w_bot, b_bot) {
                                        (false, true) => Some(Color::White),
                                        (true, false) => Some(Color::Black),
                                        _ => None,
                                    }
                                });
                                let title = game.metadata.participants.as_ref().map_or_else(
                                    || match game.source {
                                        RecordSource::ImportedPgn => lang.label("Imported PGN", "PGN đã nhập").to_owned(),
                                        _ => lang.label("Local match", "Ván tại chỗ").to_owned(),
                                    },
                                    |parts| {
                                        let opponent = match perspective {
                                            Some(Color::White) => parts[1].label.as_deref(),
                                            Some(Color::Black) => parts[0].label.as_deref(),
                                            None => None,
                                        };
                                        opponent.map_or_else(
                                            || format!(
                                                "{} vs {}",
                                                parts[0].label.as_deref().unwrap_or("White"),
                                                parts[1].label.as_deref().unwrap_or("Black"),
                                            ),
                                            |name| format!("vs {name}"),
                                        )
                                    },
                                );
                                let (tone, reason, headline) = format_result(
                                    game.outcome.result,
                                    game.outcome.reason,
                                    perspective,
                                    lang,
                                );
                                let badge_class = match tone {
                                    "win" => "badge badge-success",
                                    "loss" => "badge badge-danger",
                                    _ => "badge badge-neutral",
                                };
                                let meta = format!(
                                    "{} · {} · {} · {reason}",
                                    lang.variant(game.variant),
                                    format_time_control(game.time_control, lang),
                                    format_move_count(game.moves.len(), lang),
                                );
                                let review_href = format!("#review/{id}");
                                Some(view! {
                                    <li class="recent-game-row">
                                        <div class="recent-game-main">
                                            <span class=badge_class>{headline}</span>
                                            <div class="recent-game-text">
                                                <strong>{title}</strong>
                                                <small class="muted">{meta}</small>
                                            </div>
                                        </div>
                                        <a class="btn-ghost btn-sm" href=review_href>{lang.label("Review", "Xem lại")}</a>
                                    </li>
                                })
                            }).collect_view();
                            view! { <ul class="recent-games-list">{rows}</ul> }.into_any()
                        }
                    }}
                </section>

                <section class="card home-section" aria-labelledby="home-progress-title">
                    <div class="section-head">
                        <h3 id="home-progress-title">{lang.label("Practice progress", "Tiến độ luyện tập")}</h3>
                        <a class="btn-ghost btn-sm" href="#profile">{lang.label("Profile & Stats", "Hồ sơ & Thống kê")}</a>
                    </div>
                    {move || arena.profiles.with(|profiles| {
                        let Some(profiles) = profiles.as_ref() else {
                            return Either::Left(view! {
                                <p class="muted">{lang.label("Loading local practice record…", "Đang tải hồ sơ luyện tập…")}</p>
                            });
                        };
                        let (mut wins, mut draws, mut losses) = (0_usize, 0_usize, 0_usize);
                        for g in profiles.games(None) {
                            match g.result {
                                chess_core::GameResult::Win(c) if c == g.human => wins += 1,
                                chess_core::GameResult::Win(_) => losses += 1,
                                chess_core::GameResult::Draw => draws += 1,
                                chess_core::GameResult::Unfinished => {}
                            }
                        }
                        let total = wins + draws + losses;
                        let favorites = profiles.favorites().iter().copied()
                            .filter_map(BotProfile::by_id)
                            .take(4)
                            .collect::<Vec<_>>();
                        Either::Right(view! {
                            <div class="stats-summary">
                                {[
                                    ("stat-pill", total, lang.label("AI games", "Ván AI")),
                                    ("stat-pill stat-win", wins, lang.label("Wins", "Thắng")),
                                    ("stat-pill", draws, lang.label("Draws", "Hòa")),
                                    ("stat-pill stat-loss", losses, lang.label("Losses", "Thua")),
                                ].into_iter().map(|(cls, val, label)| view! {
                                    <div class=cls>
                                        <span class="stat-value">{val}</span>
                                        <span class="stat-label">{label}</span>
                                    </div>
                                }).collect_view()}
                            </div>
                            {(!favorites.is_empty()).then(|| view! {
                                <div class="home-favorites">
                                    <span class="muted">{icon(ICON_STAR, 14)} " " {lang.label("Favorite opponents", "Đối thủ yêu thích")}</span>
                                    <div class="chip-row">
                                        {favorites.into_iter().map(|bot| view! {
                                            <button type="button" class="chip-btn"
                                                on:click=move |_| router.open_bot(bot.slug)>
                                                <img class=format!("avatar-mini {}", bot_style_class(bot.style)) src=avatar(bot) alt="" width="24" height="24"/>
                                                {bot.handle}
                                            </button>
                                        }).collect_view()}
                                    </div>
                                </div>
                            })}
                            <p class="muted home-pool-note">{lang.label(
                                "Computer and local games are unrated practice. Independent ranked Elo pools (Bullet, Blitz, Rapid, Daily, Chess960) activate with online matchmaking.",
                                "Ván với máy và tại chỗ là đấu tập không tính Elo. Các bảng Elo xếp hạng độc lập sẽ kích hoạt khi đấu trực tuyến.",
                            )}</p>
                        })
                    })}
                </section>
            </div>
        </section>
    }
}
