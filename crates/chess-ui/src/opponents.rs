use std::{collections::BTreeSet, time::Duration};

use chess_bot::{
    AiChoice, AiPlay, AiRequest, AiRoute, ColorChoice,
    universe::{PendingPractice, PracticeGame},
};
use chess_core::{
    Action, BotId, Color, GameCommand, GameId, GameResult, GameStatus, GameTransition, MonotonicMs,
    MoveProvenance, RealtimePreset, Variant,
    universe::{BotProfile, OpponentProfiles, ROSTER},
    worker,
};
use chess_store::ProfileUpdate;
use chess_ui::interaction::{BoardContext, BoardInteraction, ContextKey, Mode, MoveRequest};
use leptos::{
    ev,
    leptos_dom::helpers::{set_interval_with_handle, window_event_listener},
    prelude::*,
    task::spawn_local,
};
use wasm_bindgen::JsValue;

use crate::worker_client::{Client, Handle, Priority};
use crate::{
    board::{self, Frame, Material, Player},
    board_model::record_transition,
    settings::Settings,
};

const PAGE_SIZE: usize = 12;

#[derive(Clone, Copy)]
enum StartChoice {
    Find,
    Challenge(BotId),
    Rematch,
}

type WorkerDecision = Option<(String, worker::BotResponse)>;

#[derive(Clone, Copy)]
struct Arena {
    worker: StoredValue<Option<Handle>, LocalStorage>,
    active: RwSignal<bool>,
    pending: RwSignal<Option<PendingPractice>>,
    game: RwSignal<Option<PracticeGame>>,
    now: RwSignal<MonotonicMs>,
    variant: RwSignal<Variant>,
    time: RwSignal<Option<RealtimePreset>>,
    color: RwSignal<ColorChoice>,
    message: RwSignal<&'static str>,
    route: RwSignal<&'static str>,
    profiles: RwSignal<Option<OpponentProfiles>>,
    writing: RwSignal<bool>,
    unsaved: RwSignal<bool>,
    previous: RwSignal<Option<worker::BotPrevious>>,
    interaction: RwSignal<BoardInteraction>,
}

fn practice_context(game: &PracticeGame) -> BoardContext<'_> {
    BoardContext {
        key: ContextKey::for_game(game.game()),
        position: game.game().position(),
        mode: Mode::Practice(game.human()),
        available: game.game().status() == GameStatus::Ongoing,
    }
}

fn time_now() -> MonotonicMs {
    window().performance().map_or(MonotonicMs(0), |clock| {
        MonotonicMs((clock.time_origin() + clock.now()) as u64)
    })
}

fn opponent_path() -> &'static str {
    let path = window().location().pathname().unwrap_or_default();
    let Some(slug) = path.strip_prefix("/opponents/") else {
        return "";
    };
    BotProfile::by_slug(slug).map_or("missing", |bot| bot.slug)
}

impl Arena {
    fn open(self, slug: &'static str) {
        let path = if slug.is_empty() {
            "/".into()
        } else {
            format!("/opponents/{slug}")
        };
        let _ = window()
            .history()
            .and_then(|history| history.push_state_with_url(&JsValue::NULL, "", Some(&path)));
        self.interaction
            .update(|input| input.position_changed(false));
        self.route.set(slug);
    }

    fn request(self, choice: StartChoice) {
        if self.active.get_untracked() || self.unsaved.get_untracked() {
            return;
        }
        if self.worker.with_value(Option::is_none) {
            self.message.set("AI worker unavailable");
            return;
        }
        let mut random = [0_u8; 48];
        if window()
            .crypto()
            .and_then(|crypto| crypto.get_random_values_with_u8_array(&mut random))
            .is_err()
        {
            self.message.set("Could not create a game ID");
            return;
        }
        let (id, seed) = random.split_at(16);
        let (Ok(id), Ok(seed)) = (id.try_into(), seed.try_into()) else {
            return;
        };
        let id = GameId(u128::from_le_bytes(id));
        let now = time_now();
        let pending = self.game.with_untracked(|game| {
            if let StartChoice::Rematch = choice {
                return game
                    .as_ref()
                    .ok_or(chess_bot::universe::PracticeError::Unavailable)?
                    .rematch(id, seed, now);
            }
            let request = AiRequest {
                variant: self.variant.get_untracked(),
                play: AiPlay::Practice {
                    last_confirmed: None,
                },
                choice: match choice {
                    StartChoice::Challenge(id) => AiChoice::Challenge(id),
                    _ => AiChoice::Matchmake,
                },
                color: self.color.get_untracked(),
                previous_bot: game.as_ref().map(|game| game.opponent().id()),
            };
            let empty = BTreeSet::new();
            self.profiles.with_untracked(|profiles| {
                PendingPractice::new(
                    request,
                    self.time.get_untracked(),
                    id,
                    seed,
                    now,
                    profiles
                        .as_ref()
                        .map_or(&empty, OpponentProfiles::favorites),
                )
            })
        });
        let Ok(pending) = pending else {
            self.message.set("No eligible AI opponent");
            return;
        };
        self.active.set(true);
        self.worker.with_value(|worker| {
            if let Some(worker) = worker {
                Client::stop(worker);
            }
        });
        self.message.set(match pending.match_details().route {
            AiRoute::Challenge => "Preparing direct AI challenge",
            AiRoute::RequestedBand => "Finding a practice AI",
            AiRoute::OtherBand => "Selected from the other practice band",
            AiRoute::WidenedPractice => "Widened practice selection",
        });
        self.pending.set(Some(pending));
    }

    fn tick(self) {
        let now = time_now();
        self.now.set(now);
        if self
            .pending
            .with_untracked(|pending| pending.as_ref().is_some_and(|p| p.ready(now)))
        {
            let pending = self.pending.try_update(Option::take).flatten();
            if let Some(Ok(game)) = pending.map(|pending| pending.start(now)) {
                let bot_to_move = game.human() == Color::Black;
                self.interaction.set(BoardInteraction::default());
                self.game.set(Some(game));
                self.previous.set(None);
                self.message.set("AI practice started");
                if bot_to_move {
                    self.search();
                }
            } else {
                self.active.set(false);
                self.message.set("Could not start practice");
            }
        }
        if self.game.with_untracked(|game| {
            game.as_ref().is_some_and(|game| {
                game.game().status() == GameStatus::Ongoing
                    && game
                        .game()
                        .clock_view(now)
                        .ok()
                        .flatten()
                        .and_then(|clock| clock.deadline)
                        .is_some_and(|deadline| now.0 >= deadline.0)
            })
        }) {
            self.apply(now, Action::Flag);
        }
    }

    fn search(self) {
        self.game.with_untracked(|game| {
            let Some(game) = game else { return };
            let board = game.game();
            let clock = board.clock_view(time_now()).ok().flatten();
            let (policy_version, target, style, seed) = game.opponent().policy();
            let request = worker::Search {
                variant: board.variant().into(),
                initial_fen: board.initial_position().to_string(),
                history: board.moves().map(|mv| mv.uci.clone()).collect(),
                budget: worker::Budget {
                    max_nodes: 80_000,
                    max_depth: 7,
                    deadline_ms: None,
                    multi_pv: 5,
                    memory_cap_bytes: (1 << 20) + (1 << 18),
                    thread_cap: 1,
                },
            };
            let options = worker::BotOptions {
                policy_version,
                target,
                style,
                seed,
                turn_started_ms: board
                    .clock()
                    .and_then(|clock| clock.anchor())
                    .map_or(0, |t| t.0),
                flag_at_ms: clock.and_then(|clock| clock.deadline).map(|d| d.0),
                opponent_ms: clock.map(|clock| clock.remaining_ms[game.human() as usize]),
                offered_draw: board.draw_offer() == Some(game.human()),
                previous: self.previous.get_untracked(),
            };
            self.worker.with_value(|worker| {
                if let Some(worker) = worker {
                    Client::enqueue(
                        worker,
                        Priority::Play,
                        format!("{:032x}", board.id().0),
                        board.position().clone(),
                        request,
                        Some(options),
                    );
                }
            });
        });
    }

    fn human_move(self, uci: &str) {
        let request = self.game.with_untracked(|game| {
            let ctx = practice_context(game.as_ref()?);
            let mv = ctx.position.parse_uci(uci).ok()?;
            self.interaction
                .try_update(|input| input.choose_move(ctx, mv))
                .flatten()
        });
        if let Some(request) = request {
            self.play(request, time_now());
        }
    }

    fn play(self, request: MoveRequest, now: MonotonicMs) {
        let event = self
            .game
            .try_update(|game| request.apply_local(game.as_mut()?.game_mut(), now).ok())
            .flatten();
        if let Some(event) = event {
            self.committed(event);
            if event.status == GameStatus::Ongoing {
                self.search();
            }
        }
    }

    fn release_premove(self, key: ContextKey) {
        let now = time_now();
        let waiting_for_tick = self.game.with_untracked(|game| {
            game.as_ref().is_some_and(|game| {
                ContextKey::for_game(game.game()) == key
                    && game.game().clock().and_then(|clock| clock.anchor()) == Some(now)
                    && self
                        .interaction
                        .with_untracked(|input| input.queued_squares().is_some())
            })
        });
        if waiting_for_tick {
            // A millisecond clock may still report the opponent's commit time.
            // Wait for a measured tick rather than inserting elapsed time.
            leptos::leptos_dom::helpers::set_timeout(
                move || self.release_premove(key),
                Duration::from_millis(1),
            );
            return;
        }
        let request = self.game.with_untracked(|game| {
            let game = game.as_ref()?;
            let ctx = practice_context(game);
            if ctx.key != key {
                return None;
            }
            let clock = game.game().clock_view(now);
            let before_deadline = clock.is_ok_and(|view| {
                view.and_then(|clock| clock.deadline)
                    .is_none_or(|deadline| now.0 < deadline.0)
            });
            self.interaction
                .try_update(|input| input.release_premove(ctx, before_deadline))
                .flatten()
        });
        if let Some(request) = request {
            self.play(request, time_now());
        }
    }

    fn receive(self, id: &str, decision: worker::BotResponse) {
        let now = time_now();
        let action = self.game.with_untracked(|game| {
            let game = game.as_ref()?;
            let board = game.game();
            if format!("{:032x}", board.id().0) != id
                || board.status() != GameStatus::Ongoing
                || board.position().side_to_move() == game.human()
                || now.0 >= decision.deadline_ms
            {
                return None;
            }
            let position = board.position();
            match decision.action {
                worker::BotAction::Play { r#move } => {
                    let mv = position.parse_uci(&r#move).ok()?;
                    self.previous.set(Some(worker::BotPrevious {
                        ply: board.moves().len(),
                        losing_streak: decision.losing_streak,
                    }));
                    Some(Action::Play {
                        mv,
                        provenance: MoveProvenance::Bot,
                    })
                }
                worker::BotAction::ClaimDraw { claim, proposed } => Some(Action::ClaimDraw {
                    claim,
                    proposed: proposed
                        .as_deref()
                        .and_then(|mv| position.parse_uci(mv).ok()),
                }),
                worker::BotAction::AcceptDraw {} => Some(Action::AcceptDraw {
                    side: !game.human(),
                }),
                worker::BotAction::Resign {} => Some(Action::Resign {
                    side: !game.human(),
                }),
                worker::BotAction::Terminal {} => None,
            }
        });
        if let Some(action) = action {
            self.apply(now, action);
        }
    }

    fn apply(self, now: MonotonicMs, action: Action) {
        let event = self
            .game
            .try_update(|game| {
                let board = game.as_mut()?.game_mut();
                board
                    .apply(GameCommand {
                        game_id: board.id(),
                        expected_revision: board.revision(),
                        now,
                        action,
                    })
                    .ok()
            })
            .flatten();
        if let Some(event) = event {
            self.committed(event);
        }
    }

    fn committed(self, event: GameTransition) {
        let pending = self.game.with_untracked(|game| {
            let ctx = practice_context(game.as_ref()?);
            self.interaction
                .try_update(|input| input.acknowledge(ctx, event))
                .unwrap_or(false)
                .then_some(ctx.key)
        });
        if let Some(key) = pending {
            self.release_premove(key);
        }
        if let GameStatus::Finished(outcome) = event.status {
            self.active.set(false);
            self.worker.with_value(|worker| {
                if let Some(worker) = worker {
                    Client::stop(worker);
                }
            });
            let scored = outcome.result != GameResult::Unfinished;
            self.message.set(if scored {
                "Practice finished"
            } else {
                "Practice cancelled"
            });
            if scored {
                self.unsaved.set(true);
                self.save();
            }
        }
    }

    fn save(self) {
        if self.writing.get_untracked() {
            return;
        }
        let record = self.game.with_untracked(|game| {
            game.as_ref()
                .map(|game| (game.game().clone(), game.opponent().clone(), game.human()))
        });
        if let Some((game, opponent, human)) = record {
            self.writing.set(true);
            spawn_local(async move {
                let update = ProfileUpdate::Completed {
                    game: &game,
                    opponent,
                    human,
                };
                match chess_store::web::profiles(Some(update)).await {
                    Ok(profiles) => {
                        self.profiles.set(Some(profiles));
                        self.unsaved.set(false);
                    }
                    Err(_) => self
                        .message
                        .set("Could not save the completed practice game"),
                }
                self.writing.set(false);
            });
        }
    }

    fn favorite(self, id: BotId) {
        if self.writing.get_untracked() {
            return;
        }
        let selected = self.profiles.with_untracked(|p| {
            p.as_ref()
                .map(|profiles| !profiles.favorites().contains(&id))
        });
        if let Some(selected) = selected {
            self.writing.set(true);
            spawn_local(async move {
                let update = ProfileUpdate::Favorite { bot: id, selected };
                match chess_store::web::profiles(Some(update)).await {
                    Ok(profiles) => self.profiles.set(Some(profiles)),
                    Err(_) => self.message.set("Could not save favorite"),
                }
                self.writing.set(false);
                if self.unsaved.get_untracked() {
                    self.save();
                }
            });
        }
    }
}

pub fn view(
    worker: Option<Handle>,
    active: RwSignal<bool>,
    decision: RwSignal<WorkerDecision>,
) -> impl IntoView {
    let arena = Arena {
        worker: StoredValue::new_local(worker),
        active,
        pending: RwSignal::new(None),
        game: RwSignal::new(None),
        now: RwSignal::new(time_now()),
        variant: RwSignal::new(Variant::Standard),
        time: RwSignal::new(None),
        color: RwSignal::new(ColorChoice::White),
        message: RwSignal::new(""),
        route: RwSignal::new(opponent_path()),
        profiles: RwSignal::new(None),
        writing: RwSignal::new(false),
        unsaved: RwSignal::new(false),
        previous: RwSignal::new(None),
        interaction: RwSignal::new(BoardInteraction::default()),
    };
    let listener = window_event_listener(ev::popstate, move |_| {
        arena
            .interaction
            .update(|input| input.position_changed(false));
        arena.route.set(opponent_path());
    });
    let hidden = window_event_listener(ev::pagehide, move |_| {
        arena
            .interaction
            .update(|input| input.position_changed(false));
    });
    on_cleanup(move || {
        listener.remove();
        hidden.remove();
    });
    if let Ok(timer) = set_interval_with_handle(move || arena.tick(), Duration::from_millis(50)) {
        on_cleanup(move || timer.clear());
    }
    spawn_local(async move {
        match chess_store::web::profiles(None).await {
            Ok(profiles) => arena.profiles.set(Some(profiles)),
            Err(_) => arena.message.set("Local opponent profiles unavailable"),
        }
    });
    Effect::new(move |_| {
        let available = decision.with(Option::is_some);
        if available
            && let Some((id, decision)) = decision.try_update_untracked(Option::take).flatten()
        {
            spawn_local(async move {
                arena.receive(&id, decision);
            });
        }
    });
    let route_change = window_event_listener(ev::hashchange, move |_| {
        arena
            .interaction
            .update(|input| input.position_changed(false));
    });
    on_cleanup(move || route_change.remove());
    let page = RwSignal::new(0);
    let displayed_game = Memo::new(move |_| arena.game.with(|g| g.as_ref().map(|g| g.game().id())));

    view! {
        <section id="opponents" aria-labelledby="opponents-heading">
            <h2 id="opponents-heading">"AI opponents"</h2>
            <div class="practice-setup panel">
                <label for="opponent-variant">"Practice variant"</label>
                <select id="opponent-variant" on:change=move |event| {
                    arena.variant.set(if event_target_value(&event) == "960" { Variant::Chess960 } else { Variant::Standard });
                }>
                    <option value="standard">"Standard"</option><option value="960">"Chess960"</option>
                </select>
                <label for="opponent-time">"Time"</label>
                <select id="opponent-time" on:change=move |event| {
                    arena.time.set(event_target_value(&event).parse::<usize>().ok()
                        .and_then(|index| RealtimePreset::ALL.get(index).copied()));
                }>
                    <option value="">"Untimed"</option>
                    {RealtimePreset::ALL.into_iter().enumerate().map(|(index, preset)| {
                        let t = preset.time_control();
                        view! { <option value=index.to_string()>{format!("{}+{}", t.base_ms / 60_000, t.increment_ms / 1000)}</option> }
                    }).collect_view()}
                </select>
                <label for="opponent-color">"Play as"</label>
                <select id="opponent-color" on:change=move |event| {
                    arena.color.set(match event_target_value(&event).as_str() {
                        "black" => ColorChoice::Black,
                        "random" => ColorChoice::Random,
                        _ => ColorChoice::White,
                    });
                }>
                    <option value="white">"White"</option>
                    <option value="black">"Black"</option>
                    <option value="random">"Random"</option>
                </select>
                <button id="find-opponent" disabled=move || active.get() || arena.unsaved.get() on:click=move |_| arena.request(StartChoice::Find)>"Find practice AI"</button>
                <button id="cancel-opponent" disabled=move || !active.get() on:click=move |_| {
                    if arena.pending.with_untracked(Option::is_some) {
                        arena.pending.set(None);
                        arena.active.set(false);
                        arena.message.set("Practice cancelled");
                    } else { arena.apply(time_now(), Action::Abort); }
                }>"Cancel practice"</button>
            </div>
            <p id="arena-status" aria-live="polite">{arena.message}</p>
            {move || arena.unsaved.get().then(|| view! {
                <button disabled=move || arena.writing.get() on:click=move |_| arena.save()>"Retry save"</button>
            })}
            {move || displayed_game.get().and_then(|id| arena.game.with_untracked(|game| {
                let game = game.as_ref()?;
                Some(game_view(arena, id, game.human()))
            }))}
            {move || match arena.route.get() {
                "" => view! {
                    <ul id="bot-roster">
                        {ROSTER.iter().skip(page.get() * PAGE_SIZE).take(PAGE_SIZE).map(|bot| view! {
                            <li><button on:click=move |_| arena.open(bot.slug)>{bot.handle}</button></li>
                        }).collect_view()}
                    </ul>
                    <button disabled=move || page.get() == 0 on:click=move |_| page.update(|p| *p -= 1)>"Previous opponents"</button>
                    <button disabled={move || (page.get() + 1) * PAGE_SIZE >= ROSTER.len()} on:click=move |_| page.update(|p| *p += 1)>"More opponents"</button>
                    {move || arena.profiles.with(|profiles| {
                        let rivals = profiles.as_ref().map(OpponentProfiles::rivals).unwrap_or_default();
                        (!rivals.is_empty()).then(|| view! {
                            <h3>"Practice rivals"</h3>
                            <ul id="practice-rivals">{rivals.into_iter().filter_map(BotProfile::by_id).map(|bot| view! {
                                <li><button on:click=move |_| arena.open(bot.slug)>{bot.handle}</button></li>
                            }).collect_view()}</ul>
                        })
                    })}
                }.into_any(),
                slug => view! {
                    <button on:click=move |_| arena.open("")>"All opponents"</button>
                    {BotProfile::by_slug(slug).map_or_else(
                        || view! { <p>"Opponent unavailable"</p> }.into_any(),
                        |bot| profile(arena, bot).into_any(),
                    )}
                }.into_any(),
            }}
            {crate::history::view(arena.route, move |slug| arena.open(slug))}
        </section>
    }
}

pub(crate) fn avatar(bot: &BotProfile) -> String {
    // The browser encodes only immutable ASCII SVG resources embedded at build time.
    let svg = window().btoa(bot.avatar).unwrap_or_default();
    format!("data:image/svg+xml;base64,{svg}")
}

fn profile(arena: Arena, bot: &'static BotProfile) -> impl IntoView {
    view! {
        <article id="bot-profile">
            <img src=avatar(bot) alt="" width="88" height="88"/>
            <h3>{bot.handle}</h3>
            <p>"Fictional AI · Practice difficulty "{bot.difficulty()}</p>
            <p>{bot.style.label()}" · "{bot.description}</p>
            <p>"Configured repertoire: "{bot.repertoire}</p>
            <p>"Standard and Chess960 · Untimed, Bullet, Blitz and Rapid"</p>
            <button id="challenge-bot" disabled=move || arena.active.get() || arena.unsaved.get()
                on:click=move |_| arena.request(StartChoice::Challenge(bot.id))>"Challenge AI"</button>
            <button id="favorite-bot" disabled=move || arena.writing.get() || arena.profiles.with(Option::is_none)
                on:click=move |_| arena.favorite(bot.id)>
                {move || arena.profiles.with(|profiles| {
                    if profiles.as_ref().is_some_and(|p| p.favorites().contains(&bot.id)) {
                        "Remove favorite"
                    } else { "Add favorite" }
                })}
            </button>
            <p id="personal-history">{move || arena.profiles.with(|profiles| {
                let variant = arena.variant.get();
                let Some(profiles) = profiles.as_ref() else { return "Local history unavailable".into() };
                let totals = profiles.head_to_head(bot.id, variant);
                if totals.games() == 0 { "No completed personal games for this variant".into() }
                else { format!("Personal practice · {} games · {} wins · {} draws · {} losses",
                    totals.games(), totals.wins, totals.draws, totals.losses) }
            })}</p>
        </article>
    }
}

fn game_view(arena: Arena, id: GameId, human: Color) -> impl IntoView + use<> {
    let settings = expect_context::<Settings>();
    let facing = board::facing(human, settings);
    let frame = Signal::derive(move || {
        arena.game.with(|game| {
            let game = game.as_ref()?;
            let board = game.game();
            (board.id() == id).then(|| Frame {
                position: board.position().clone(),
                transition: board
                    .moves()
                    .last()
                    .and_then(|mv| record_transition(board.variant(), &mv.fen_before, mv.mv)),
                inspect_targets: board.status() == GameStatus::Ongoing
                    && board.position().side_to_move() == human,
            })
        })
    });
    let controls = board::Controls {
        access: Signal::derive(move || {
            arena.game.with(|game| {
                let ctx = practice_context(game.as_ref()?);
                (ctx.key.game == id).then_some(board::Access {
                    key: ctx.key,
                    mode: ctx.mode,
                    available: ctx.available,
                })
            })
        }),
        interaction: arena.interaction,
        play: Callback::new(move |request| arena.play(request, time_now())),
        premove: true,
        save: None,
    };
    let material = Signal::derive(move || {
        arena.game.with(|game| {
            game.as_ref().map_or_else(Material::default, |game| {
                let board = game.game();
                Material::new(
                    board.position(),
                    board
                        .moves()
                        .filter_map(|mv| record_transition(board.variant(), &mv.fen_before, mv.mv)),
                )
            })
        })
    });
    let clock = Memo::new(move |_| {
        let now = arena.now.get();
        arena.game.with(|g| {
            g.as_ref()
                .and_then(|g| g.game().clock_view(now).ok().flatten())
        })
    });
    let player = move |color| {
        let profile = arena.game.with_untracked(|g| {
            let g = g.as_ref()?;
            let bot = (color != human)
                .then(|| BotProfile::by_id(g.opponent().id()))
                .flatten();
            Some(if color == human {
                Player {
                    name: "You".into(),
                    rating_label: "Unrated",
                    avatar: None,
                    open: None,
                    clock_id: "player-clock",
                }
            } else {
                Player {
                    name: format!("{} · AI", g.opponent().handle()),
                    rating_label: "Practice only",
                    avatar: bot.map(avatar),
                    open: bot.map(|bot| Callback::new(move |()| arena.open(bot.slug))),
                    clock_id: "opponent-clock",
                }
            })
        });
        profile.map(|player| board::strip(color, player, material, clock.into()))
    };
    view! {
        <article id="practice-game" data-game-id=format!("{:032x}", id.0)>
            <div class="workspace">
                <div class="board-column">
                    {move || player(!facing.get())}
                    {board::interactive_board(frame, facing, controls)}
                    {move || player(facing.get())}
                </div>
                <div class="side-panel panel">
                    <h3>{move || frame.with(|f| f.as_ref().map(|f| format!("{:?} practice", f.position.variant())))}</h3>
                    {board::flip_button(settings)}
                    <details>
                        <summary>"Board keyboard help"</summary>
                        <p>"Arrow keys move focus. Enter or Space selects a square. Escape clears selection. F flips the focused board."</p>
                    </details>
                    {move || arena.game.with(|game| game.as_ref().map(|game| game_actions(arena, game)))}
                </div>
            </div>
        </article>
    }
}

fn game_actions(arena: Arena, game: &PracticeGame) -> impl IntoView + use<> {
    let board = game.game();
    let human = game.human();
    let route = match game.route() {
        AiRoute::Challenge => "Direct AI challenge",
        AiRoute::RequestedBand => "Practice matchmaking",
        AiRoute::OtherBand => "Practice matchmaking · alternate band",
        AiRoute::WidenedPractice => "Practice matchmaking · widened range",
    };
    let ongoing = board.status() == GameStatus::Ongoing;
    let human_turn = ongoing && board.position().side_to_move() == human;
    let moves = if human_turn {
        board
            .position()
            .legal_moves()
            .into_iter()
            .filter_map(|mv| {
                Some((
                    board.position().uci(mv).ok()?,
                    board.position().san(mv).ok()?,
                ))
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let verdict = board
        .finalized_record()
        .map(|record| match record.outcome().result {
            GameResult::Unfinished => "Cancelled",
            GameResult::Draw => "Draw",
            GameResult::Win(winner) if winner == human => "You won",
            GameResult::Win(_) => "AI won",
        });
    let history = board
        .moves()
        .skip(board.moves().len().saturating_sub(40))
        .map(|mv| mv.san.clone())
        .collect::<Vec<_>>();
    view! {
        <p class="muted">{route}</p>
        {human_turn.then(|| view! {
            <label class="field">"Your move"
                <select id="practice-move" on:change=move |event| arena.human_move(&event_target_value(&event))>
                    <option value="">"Choose move"</option>
                    {moves.into_iter().map(|(uci, san)| view! { <option value=uci>{san}</option> }).collect_view()}
                </select>
            </label>
        })}
        {ongoing.then(|| view! {
            <button class="secondary" id="resign-practice" on:click=move |_| { arena.apply(time_now(), Action::Resign { side: human }); }>"Resign"</button>
        })}
        {verdict.map(|verdict| view! {
            <p>{verdict}</p>
            <button id="rematch-bot" disabled=move || arena.active.get() || arena.unsaved.get()
                on:click=move |_| arena.request(StartChoice::Rematch)>"Rematch AI"</button>
        })}
        <h4>"Recent moves"</h4>
        {if history.is_empty() {
            view! { <p class="muted">"No moves yet."</p> }.into_any()
        } else {
            view! { <ol class="moves">{history.into_iter().map(|san| view! { <li>{san}</li> }).collect_view()}</ol> }.into_any()
        }}
    }
}
