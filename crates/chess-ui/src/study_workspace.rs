use chess_core::{AnalysisTree, GameId, Position, RecordedGame, Variant, import_pgn};
use chess_store::{
    Key, StorageError,
    ipc::Request,
    records::{Data, Kind, Record, Study},
    web::{local_game, local_page},
};
use leptos::{prelude::*, task::spawn_local};

pub(crate) fn route(route: &str, position: Signal<(Variant, String)>) -> AnyView {
    let tail = route.strip_prefix("#study/").unwrap_or_default();
    let inner = match (route, tail.split_once('/')) {
        ("#explorer", _) => return crate::explorer::view().into_any(),
        (_, Some(("from", game))) => catalogue(None, Some(game.to_owned())).into_any(),
        (_, Some(_)) => view! { <p>"Study not found."</p> }.into_any(),
        ("#study", _) => catalogue(None, None).into_any(),
        ("#study/position", _) => catalogue(Some(position.get_untracked()), None).into_any(),
        _ => open(tail.to_owned()).into_any(),
    };
    view! {
        <section id="study" class="panel">
            <div class="actions">
                <a href="#study">"Studies"</a>
                <a href="#explorer">"Opening Explorer"</a>
            </div>
            {inner}
        </section>
    }
    .into_any()
}

fn unique_id() -> Option<GameId> {
    let mut bytes = [0; 16];
    window()
        .crypto()
        .ok()?
        .get_random_values_with_u8_array(&mut bytes)
        .ok()?;
    Some(GameId(u128::from_be_bytes(bytes)))
}

async fn read(kind: Kind, id: &str) -> Option<Record> {
    local_game(Request::Read {
        key: Key::new(kind, id),
    })
    .await
    .ok()
    .flatten()
}

async fn load_game(id: &str) -> Option<RecordedGame> {
    let Data::Game(game) = read(Kind::Game, id).await?.data else {
        return None;
    };
    RecordedGame::from_dto(game).ok()
}

enum Source {
    Game(String),
    Position(Variant, String),
    Pgn(String),
}

async fn replay(id: GameId, source: Source) -> Option<(RecordedGame, AnalysisTree)> {
    match source {
        Source::Game(id) => {
            let game = load_game(&id).await?;
            let tree = if let Some(raw) = game.original_pgn() {
                let doc = import_pgn(raw, |_| game.id()).ok()?;
                doc.into_games().pop()?.into_parts().1
            } else {
                AnalysisTree::from_record(&game).ok()?
            };
            Some((game, tree))
        }
        Source::Position(variant, fen) => {
            let pos = if fen.trim().is_empty() {
                match variant {
                    Variant::Standard => Position::default(),
                    Variant::Chess960 => {
                        Position::chess960(chess_core::ScharnaglIndex::ORTHODOX_LAYOUT)
                    }
                }
            } else {
                Position::from_variant_fen(variant, fen.trim()).ok()?
            };
            let game = RecordedGame::study_position(id, &pos).ok()?;
            let tree = AnalysisTree::from_record(&game).ok()?;
            Some((game, tree))
        }
        Source::Pgn(pgn) => {
            let mut doc = import_pgn(pgn.as_bytes(), |_| id).ok()?.into_games();
            (doc.len() == 1)
                .then(|| doc.pop().map(|game| game.into_parts()))
                .flatten()
        }
    }
}

async fn create(title: String, source: Source) -> Result<String, &'static str> {
    let title = title.trim();
    if title.is_empty() || title.len() > 1024 {
        return Err("Enter a title of up to 1,024 bytes.");
    }
    let id = unique_id().ok_or("Could not create a study identifier.")?;
    let (game, tree) = replay(id, source).await.ok_or(
        "Could not read this game, FEN or single-game PGN. Use the Library to import multiple games.",
    )?;
    let study_id = format!("{:032x}", id.0);
    let tree_id = format!("study-{study_id}");
    let now = js_sys::Date::now() as u64;
    let study = Study {
        id: study_id.clone(),
        title: title.to_owned(),
        initial_fen: game.dto().initial_fen.clone(),
        analysis_tree_id: tree_id.clone(),
        notes: String::new(),
        tags: Vec::new(),
        created_at_ms: Some(now),
        updated_at_ms: Some(now),
    };
    local_game(Request::CreateStudy {
        source: Box::new(game.dto().clone()),
        tree: Box::new(Record {
            id: tree_id,
            revision: 0,
            data: Data::AnalysisTree(tree.to_dto()),
        }),
        study: Box::new(Record {
            id: study_id.clone(),
            revision: 0,
            data: Data::Study(study),
        }),
    })
    .await
    .map_err(|_| "Study could not be saved. Check local storage and retry.")?;
    Ok(study_id)
}

fn catalogue(initial: Option<(Variant, String)>, game: Option<String>) -> impl IntoView {
    let (initial_variant, initial_fen) = initial.unwrap_or((Variant::Standard, String::new()));
    let variant = RwSignal::new(initial_variant);
    let fen = RwSignal::new(initial_fen);
    let title = RwSignal::new(String::new());
    let pgn = RwSignal::new(String::new());
    let source_game = StoredValue::new(game);
    let from_game = source_game.with_value(Option::is_some);
    let busy = RwSignal::new(false);
    let status = RwSignal::new("");
    let query = RwSignal::new(String::new());
    let rows = RwSignal::new(Vec::<Study>::new());
    let next = RwSignal::new(None::<String>);
    let searched = RwSignal::new(false);
    let load = move |after: Option<String>| {
        if busy.get_untracked() {
            return;
        }
        let query = query.get_untracked().to_lowercase();
        busy.set(true);
        status.set("Loading studies");
        spawn_local(async move {
            let found = find(&query, after).await;
            if busy.is_disposed() {
                return;
            }
            busy.set(false);
            searched.set(true);
            match found {
                Ok((studies, cursor)) => {
                    status.set(if studies.is_empty() {
                        "No matching studies"
                    } else {
                        ""
                    });
                    rows.set(studies);
                    next.set(cursor);
                }
                Err(_) => status.set("Could not load studies. Search again to retry."),
            }
        });
    };
    load(None);
    view! {
        <h2>"Offline Study"</h2>
        <form class="study-form" on:submit=move |event| {
            event.prevent_default();
            if busy.get_untracked() { return; }
            let pgn = pgn.get_untracked();
            let source = if let Some(game) = source_game.get_value() {
                Source::Game(game)
            } else if pgn.trim().is_empty() {
                Source::Position(variant.get_untracked(), fen.get_untracked())
            } else if fen.with_untracked(|fen| !fen.trim().is_empty()) {
                status.set("Choose either a FEN or a PGN.");
                return;
            } else {
                Source::Pgn(pgn)
            };
            let title = title.get_untracked();
            busy.set(true);
            status.set("Saving study");
            spawn_local(async move {
                let result = create(title, source).await;
                if busy.is_disposed() { return; }
                busy.set(false);
                match result {
                    Ok(id) => { let _ = window().location().set_hash(&format!("study/{id}")); }
                    Err(reason) => status.set(reason),
                }
            });
        }>
            <h3>"Create a study"</h3>
            <label for="new-study-title">"Title"</label>
            <input id="new-study-title" required maxlength="1024" on:input=move |e| title.set(event_target_value(&e))/>
            {if from_game {
                view! { <p>"Create a study from this archived game."</p> }.into_any()
            } else {
                view! {
                    <label for="new-study-variant">"Variant for a starting position or FEN"</label>
                    <select id="new-study-variant" prop:value=move || if variant.get() == Variant::Standard { "standard" } else { "960" }
                        on:change=move |e| variant.set(if event_target_value(&e) == "960" { Variant::Chess960 } else { Variant::Standard })>
                        <option value="standard">"Standard"</option><option value="960">"Chess960"</option>
                    </select>
                    <p class="tree-mode">"Custom positions are unrated. Only legal moves can extend the study."</p>
                    <label for="new-study-fen">"Custom FEN"</label>
                    <input id="new-study-fen" maxlength="256" prop:value=fen on:input=move |e| fen.set(event_target_value(&e))/>
                    <label for="new-study-pgn">"Single-game PGN"</label>
                    <textarea id="new-study-pgn" maxlength="524288" rows="4" on:input=move |e| pgn.set(event_target_value(&e))></textarea>
                    <a href="#library">"Import multiple games in Library"</a>
                }.into_any()
            }}
            <button disabled=busy>"Create study"</button>
        </form>
        <h3>"Saved studies"</h3>
        <form class="study-form" on:submit=move |event| { event.prevent_default(); load(None); }>
            <label for="study-search">"Search titles and tags"</label>
            <input id="study-search" type="search" maxlength="128" on:input=move |e| query.set(event_target_value(&e))/>
            <button disabled=busy>"Search"</button>
        </form>
        <p role="status">{status}</p>
        <ul class="library-list">
            {move || rows.get().into_iter().map(|study| view! {
                <li>
                    <a href=format!("#study/{}", study.id)>{study.title}</a>
                    {(!study.tags.is_empty()).then(|| study.tags.join(", "))}
                </li>
            }).collect_view()}
        </ul>
        {move || (searched.get() && next.with(Option::is_some)).then(|| view! {
            <button disabled=busy on:click=move |_| load(next.get_untracked())>"Next studies"</button>
        })}
    }
}

async fn find(
    query: &str,
    mut after: Option<String>,
) -> Result<(Vec<Study>, Option<String>), StorageError> {
    loop {
        let page = local_page(Request::Records {
            kind: Kind::Study,
            after,
            limit: 20,
        })
        .await?;
        let found = page
            .records
            .into_iter()
            .filter_map(|record| {
                let Data::Study(study) = record.data else {
                    return None;
                };
                (study.title.to_lowercase().contains(query)
                    || study
                        .tags
                        .iter()
                        .any(|tag| tag.to_lowercase().contains(query)))
                .then_some(study)
            })
            .collect::<Vec<_>>();
        if !found.is_empty() || page.next.is_none() {
            return Ok((found, page.next));
        }
        after = page.next;
    }
}

fn open(id: String) -> impl IntoView {
    let contents = RwSignal::new(None::<(u64, Study, RecordedGame)>);
    let status = RwSignal::new("Opening study");
    spawn_local(async move {
        let loaded = async {
            let record = read(Kind::Study, &id).await?;
            let Data::Study(study) = record.data else {
                return None;
            };
            let Data::AnalysisTree(tree) = read(Kind::AnalysisTree, &study.analysis_tree_id)
                .await?
                .data
            else {
                return None;
            };
            let game = load_game(&tree.game_id).await?;
            Some((record.revision, study, game))
        }
        .await;
        if contents.is_disposed() {
            return;
        }
        if loaded.is_some() {
            status.set("");
            contents.set(loaded);
        } else {
            status.set("Study could not be opened.");
        }
    });
    view! {
        <p role="status">{status}</p>
        {move || contents.get().map(|(revision, study, game)| opened(revision, study, game))}
    }
}

fn opened(revision: u64, study: Study, game: RecordedGame) -> impl IntoView {
    let tree_id = study.analysis_tree_id.clone();
    let original = StoredValue::new(game.clone());
    let title = RwSignal::new(study.title.clone());
    let notes = RwSignal::new(study.notes.clone());
    let tags = RwSignal::new(study.tags.join(", "));
    let stored = StoredValue::new((revision, study));
    let busy = RwSignal::new(false);
    let status = RwSignal::new("");
    let confirm_delete = RwSignal::new(false);
    view! {
        <h2>"Offline Study"</h2>
        <div class="workspace task20-workspace">
            {crate::study::named(game, tree_id)}
            <div class="side-panel panel">
                <form class="study-form" on:submit=move |event| {
                    event.prevent_default();
                    if busy.get_untracked() { return; }
                    let (revision, mut edited) = stored.get_value();
                    edited.title = title.get_untracked().trim().to_owned();
                    if edited.title.is_empty() {
                        status.set("Enter a study title.");
                        return;
                    }
                    edited.notes = notes.get_untracked();
                    let mut unique = Vec::new();
                    for tag in tags.get_untracked().split(',').map(str::trim).filter(|tag| !tag.is_empty()) {
                        if !unique.iter().any(|other: &String| other == tag) {
                            unique.push(tag.to_owned());
                        }
                    }
                    edited.tags = unique;
                    let timestamp = js_sys::Date::now() as u64;
                    edited.created_at_ms = Some(edited.created_at_ms.unwrap_or(timestamp));
                    edited.updated_at_ms = Some(timestamp.max(edited.updated_at_ms.unwrap_or(0)));
                    let record = Record { id: edited.id.clone(), revision: revision + 1, data: Data::Study(edited.clone()) };
                    busy.set(true);
                    spawn_local(async move {
                        let result = local_game(Request::Persist { expected_revision: Some(revision), record: Box::new(record) }).await;
                        if busy.is_disposed() { return; }
                        busy.set(false);
                        if result.is_ok() {
                            stored.set_value((revision + 1, edited));
                            status.set("Study details saved");
                        } else {
                            status.set("Could not save study details. Check limits or reload after a concurrent edit.");
                        }
                    });
                }>
                    <label for="study-title">"Study title"</label>
                    <input id="study-title" required maxlength="1024" prop:value=title on:input=move |e| title.set(event_target_value(&e))/>
                    <label for="study-tags">"Tags, separated by commas"</label>
                    <input id="study-tags" maxlength="4128" prop:value=tags on:input=move |e| tags.set(event_target_value(&e))/>
                    <label for="study-notes">"Study notes"</label>
                    <textarea id="study-notes" rows="6" maxlength="262144" prop:value=notes on:input=move |e| notes.set(event_target_value(&e))></textarea>
                    <button disabled=busy>"Save study details"</button>
                </form>
                <p role="status">{status}</p>
                <button on:click=move |_| {
                    let result = original.with_value(|game| {
                        if let Some(bytes) = game.original_pgn() {
                            let text = std::str::from_utf8(bytes).map_err(|_| ())?;
                            crate::library::download("original.pgn", text).map_err(|_| ())
                        } else {
                            let text = game.export_canonical_pgn().map_err(|_| ())?;
                            crate::library::download("archive.pgn", &text).map_err(|_| ())
                        }
                    });
                    if result.is_err() { status.set("Could not export the archived game."); }
                }>{if original.with_value(|game| game.original_pgn().is_some()) { "Export original PGN" } else { "Export archive PGN" }}</button>
                <div class="actions">
                    <button disabled=busy on:click=move |_| confirm_delete.set(true)>"Delete study"</button>
                    {move || confirm_delete.get().then(|| view! {
                        <p>"Delete the study and its variations? The archived game will be kept."</p>
                        <button disabled=busy on:click=move |_| {
                            if busy.get_untracked() { return; }
                            let (revision, study) = stored.get_value();
                            busy.set(true);
                            spawn_local(async move {
                                let result = local_game(Request::DeleteStudy { id: study.id, expected_revision: revision }).await;
                                if busy.is_disposed() { return; }
                                busy.set(false);
                                if result.is_ok() {
                                    let _ = window().location().set_hash("study");
                                } else {
                                    status.set("Could not delete the study. Reload before trying again.");
                                }
                            });
                        }>"Confirm delete study"</button>
                        <button disabled=busy on:click=move |_| confirm_delete.set(false)>"Keep study"</button>
                    })}
                </div>
            </div>
        </div>
    }
}
