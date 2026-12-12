use chess_core::{Color, GameId, Move, Position, Revision, ScharnaglIndex};
use chess_store::{
    ipc::Request,
    opening::{Filter, Index, IndexError, Source, Start, VERSION},
    records::Data,
    web::{library_generation, local_page},
};
use chess_ui::interaction::{BoardInteraction, ContextKey, Mode, MoveRequest};
use leptos::{prelude::*, task::spawn_local};
use wasm_bindgen::JsValue;

use crate::{
    board::{self, Access, Controls, Frame},
    settings::Settings,
};

#[derive(Clone, Copy)]
struct Build {
    index: StoredValue<Index>,
    ready: RwSignal<bool>,
    busy: RwSignal<bool>,
    checked: RwSignal<usize>,
    attempt: StoredValue<u64>,
    status: RwSignal<&'static str>,
}

impl Build {
    fn rebuild(self) {
        self.attempt.update_value(|attempt| *attempt += 1);
        let attempt = self.attempt.get_value();
        self.index.set_value(Index::default());
        self.ready.set(false);
        self.busy.set(true);
        self.checked.set(0);
        self.status.set("Reading the local library");
        spawn_local(async move {
            let result = self.scan(attempt).await;
            if self.attempt.try_get_value() != Some(attempt) {
                return;
            }
            self.busy.set(false);
            match result {
                Ok(Some((index, full))) => {
                    self.index.set_value(index);
                    self.ready.set(true);
                    self.status.set(if full {
                        "Local index ready"
                    } else {
                        "Partial index. The memory limit was reached. Counts cover only the scanned records."
                    });
                }
                Ok(None) => (),
                Err(reason) => self.status.set(reason),
            }
        });
    }

    fn cancel(self) {
        self.attempt.update_value(|attempt| *attempt += 1);
        self.busy.set(false);
        self.status.set("Index rebuild cancelled");
    }

    async fn scan(self, attempt: u64) -> Result<Option<(Index, bool)>, &'static str> {
        const UNREADABLE: &str = "Could not read the local library. Rebuild to retry.";
        const INVALID: &str =
            "A local source failed replay validation. The library was kept. Rebuild to retry.";
        let generation = library_generation().await.map_err(|_| UNREADABLE)?;
        let mut index = Index::default();
        let mut after = None;
        let mut checked = 0;
        let mut full = true;
        'library: loop {
            let page = local_page(Request::OpeningGames { after })
                .await
                .map_err(|_| UNREADABLE)?;
            if self.attempt.try_get_value() != Some(attempt) {
                return Ok(None);
            }
            for record in &page.records {
                let Data::Game(game) = &record.data else {
                    continue;
                };
                match self
                    .index_game(&mut index, game, Source::of(game), attempt)
                    .await
                {
                    Ok(true) => checked += 1,
                    Ok(false) => return Ok(None),
                    Err(IndexError::Capacity) => {
                        full = false;
                        break 'library;
                    }
                    Err(IndexError::InvalidReplay) => return Err(INVALID),
                }
            }
            self.checked.set(checked);
            after = page.next;
            if after.is_none() {
                break;
            }
            yield_to_input().await;
        }
        if full {
            let corpus = crate::history::archive()
                .map_err(|_| "The bundled corpus could not be verified.")?;
            'corpus: for page in 0..corpus
                .count(None, None)
                .div_ceil(chess_core::corpus::PAGE_SIZE)
            {
                for summary in corpus.page(None, None, page) {
                    if self.attempt.try_get_value() != Some(attempt) {
                        return Ok(None);
                    }
                    let game = corpus
                        .game(&summary.id)
                        .map_err(|_| "A simulated game failed verification.")?;
                    match self
                        .index_game(&mut index, game.record().dto(), Source::Simulated, attempt)
                        .await
                    {
                        Ok(true) => checked += 1,
                        Ok(false) => return Ok(None),
                        Err(IndexError::Capacity) => {
                            full = false;
                            break 'corpus;
                        }
                        Err(IndexError::InvalidReplay) => return Err(INVALID),
                    }
                    self.checked.set(checked);
                    yield_to_input().await;
                }
            }
        }
        if library_generation().await.map_err(|_| UNREADABLE)? != generation {
            return Err("The library changed during indexing. Rebuild to use the latest records.");
        }
        if self.attempt.try_get_value() != Some(attempt) {
            return Ok(None);
        }
        self.checked.set(checked);
        Ok(Some((index, full)))
    }

    async fn index_game(
        self,
        index: &mut Index,
        game: &chess_core::GameRecordDto,
        source: Source,
        attempt: u64,
    ) -> Result<bool, IndexError> {
        let mut pending = index.begin(game, source);
        while let Some(game) = pending {
            if self.attempt.try_get_value() != Some(attempt) {
                return Ok(false);
            }
            pending = game.step()?;
            if pending.is_some() {
                yield_to_input().await;
            }
        }
        Ok(true)
    }
}

async fn yield_to_input() {
    let tick = js_sys::Promise::new(&mut |resolve, reject| {
        if window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0)
            .is_err()
        {
            let _ = reject.call0(&JsValue::UNDEFINED);
        }
    });
    let _ = js_sys::futures::JsFuture::from(tick).await;
}

pub(crate) fn view() -> impl IntoView {
    let build = Build {
        index: StoredValue::new(Index::default()),
        ready: RwSignal::new(false),
        busy: RwSignal::new(false),
        checked: RwSignal::new(0),
        attempt: StoredValue::new(0),
        status: RwSignal::new(""),
    };
    let initial = RwSignal::new(Start::Standard);
    let position = RwSignal::new(Position::default());
    let filter = RwSignal::new(Filter::Personal);
    let after = RwSignal::new(None::<String>);
    let prefix = StoredValue::new(Vec::<Position>::new());
    let revision = RwSignal::new(Revision(0));
    let index_input = RwSignal::new("518".to_owned());
    let invalid_index = RwSignal::new(false);
    let interaction = RwSignal::new(BoardInteraction::default());
    let refresh = move |pos: Position| {
        revision.update(|rev| rev.0 += 1);
        position.set(pos);
        after.set(None);
        interaction.update(|input| input.position_changed(true));
    };
    let move_to = move |mv: Move| {
        let pos = position.get_untracked();
        if let Ok(next) = pos.after(mv) {
            prefix.update_value(|line| {
                if line.len() == 256 {
                    line.remove(0);
                }
                line.push(pos);
            });
            refresh(next);
        }
    };
    let reset = move |start| {
        initial.set(start);
        prefix.set_value(Vec::new());
        refresh(initial.get_untracked().position());
    };
    let access = Signal::derive(move || {
        Some(Access {
            key: ContextKey {
                game: GameId(0),
                revision: revision.get(),
                variant: position.with(Position::variant),
            },
            mode: Mode::Analysis,
            available: true,
        })
    });
    let play = Callback::new(move |request: MoveRequest| {
        if access
            .get_untracked()
            .is_some_and(|current| current.key == request.key)
        {
            move_to(request.mv);
        }
    });
    build.rebuild();
    let settings = expect_context::<Settings>();
    view! {
        <section id="explorer" class="panel">
            <div class="actions"><a href="#study">"Studies"</a></div>
            <h2>"Opening Explorer"</h2>
            <div class="workspace">
                <div class="board-column">
                    {board::interactive_board(
                        Signal::derive(move || Some(Frame { position: position.get(), transition: None, inspect_targets: true })),
                        board::facing(Color::White, settings),
                        Controls { access, interaction, play, premove: false, save: None, suggestions: None },
                    )}
                    <div class="actions">
                        {board::flip_button(settings)}
                        <button disabled=move || { revision.get(); prefix.with_value(Vec::is_empty) } on:click=move |_| {
                            let mut parent = None;
                            prefix.update_value(|line| parent = line.pop());
                            if let Some(parent) = parent { refresh(parent); }
                        }>"Previous position"</button>
                        <button on:click=move |_| reset(initial.get_untracked())>"Reset position"</button>
                    </div>
                </div>
                <div class="side-panel panel">
                    <form class="study-form" on:submit=move |event| {
                        event.prevent_default();
                        let id = index_input.get_untracked().parse::<u16>().ok()
                            .and_then(|id| ScharnaglIndex::new(id).ok());
                        invalid_index.set(id.is_none());
                        if let Some(id) = id { reset(Start::Chess960(id)); }
                    }>
                        <button type="button" on:click=move |_| { invalid_index.set(false); reset(Start::Standard); }>"Standard start"</button>
                        <label for="explorer-start">"Chess960 start number (0–959)"</label>
                        <input id="explorer-start" type="number" min="0" max="959" required prop:value=index_input
                            on:input=move |event| index_input.set(event_target_value(&event))/>
                        <button>"Open Chess960 start"</button>
                        <p role="status">{move || invalid_index.get().then_some("Enter a Chess960 start from 0 through 959.")}</p>
                    </form>
                    <p>{move || match initial.get() {
                        Start::Standard => "Standard starting position".to_owned(),
                        Start::Chess960(id) => format!("Chess960 start {}", id.get()),
                    }}</p>
                    <label for="explorer-source">"Game source"</label>
                    <select id="explorer-source" on:change=move |event| {
                        filter.set(match event_target_value(&event).as_str() {
                            "ai" => Filter::Only(Source::PersonalAi),
                            "hotseat" => Filter::Only(Source::Hotseat),
                            "private" => Filter::Only(Source::Private),
                            "imported" => Filter::Only(Source::Imported),
                            "simulated" => Filter::Only(Source::Simulated),
                            "official" => Filter::Only(Source::Official),
                            _ => Filter::Personal,
                        });
                        after.set(None);
                    }>
                        <option value="">"Personal games"</option>
                        <option value="ai">"Personal AI games"</option>
                        <option value="hotseat">"Local two-player games"</option>
                        <option value="private">"Private games"</option>
                        <option value="imported">"Imported PGN"</option>
                        <option value="simulated">"Verified simulated AI corpus"</option>
                        <option value="official">"Official history"</option>
                    </select>
                    <p role="status">{move || format!("{} · {} source records checked · Index v{VERSION}", build.status.get(), build.checked.get())}</p>
                    <div class="actions">
                        <button disabled=build.busy on:click=move |_| { after.set(None); build.rebuild(); }>"Rebuild local index"</button>
                        <button disabled=move || !build.busy.get() on:click=move |_| build.cancel()>"Cancel rebuild"</button>
                    </div>
                    {move || build.ready.get().then(|| {
                        let displayed_revision = revision.get();
                        let pos = position.get();
                        let page = build.index.with_value(|index| index.page(initial.get(), &pos, filter.get(), after.get().as_deref()));
                        let samples = page.samples;
                        let rows = page.moves.into_iter().filter_map(|(uci, count)| {
                            let mv = pos.parse_uci(&uci).ok()?;
                            let san = pos.san(mv).ok()?;
                            Some(view! {
                                <li>
                                    <button on:click=move |_| {
                                        if displayed_revision == revision.get_untracked() { move_to(mv); }
                                    }>{san}</button>
                                    <span>{format!("{} games · White wins {} · Draws {} · Black wins {} · Unfinished {} · Finished denominator {}",
                                                   count.total(), count.white, count.draw, count.black, count.unfinished, count.finished())}</span>
                                </li>
                            })
                        }).collect_view();
                        let next = page.next;
                        view! {
                            <p id="explorer-sample" role="status">{format!("{} matching games · {} finished", samples.total(), samples.finished())}</p>
                            {(samples.total() == 0).then_some("No local games match this position and source.")}
                            {(samples.total() > 0 && samples.total() < 10).then_some("Small sample. These are historical counts.")}
                            <ul class="library-list">{rows}</ul>
                            <div class="actions">
                                {move || after.with(Option::is_some).then(|| view! {
                                    <button on:click=move |_| after.set(None)>"First moves"</button>
                                })}
                                {next.map(|next| view! {
                                    <button on:click=move |_| after.set(Some(next.clone()))>"Next moves"</button>
                                })}
                            </div>
                        }
                    })}
                    <h3>"World Explorer"</h3>
                    <p>"Unavailable. No compatible licensed dataset or qualified opt-in provider is configured. Opening Explorer uses local games and the verified simulated corpus."</p>
                </div>
            </div>
        </section>
    }
}
