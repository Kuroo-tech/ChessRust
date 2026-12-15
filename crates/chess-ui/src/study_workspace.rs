use chess_core::{AnalysisTree, GameId, Position, RecordedGame, Variant, import_pgn};
use chess_store::{
    Key, StorageError,
    ipc::Request,
    records::{Data, Kind, Record, Study},
    web::{local_game, local_page},
};
use leptos::{either::Either, prelude::*, task::spawn_local};

use crate::ui::page_header;

pub(crate) fn route(route: &str, position: Signal<(Variant, String)>) -> AnyView {
    let lang = crate::settings::display_language();
    let tail = route.strip_prefix("#study/").unwrap_or_default();
    let inner = match (route, tail.split_once('/')) {
        ("#explorer", _) => return crate::explorer::view().into_any(),
        (_, Some(("from", game))) => catalogue(None, Some(game.to_owned())).into_any(),
        (_, Some(_)) => {
            view! { <p>{lang.label("Study not found.", "Không tìm thấy bài học.")}</p> }.into_any()
        }
        ("#study", _) => catalogue(None, None).into_any(),
        ("#study/position", _) => catalogue(Some(position.get_untracked()), None).into_any(),
        _ => open(tail.to_owned()).into_any(),
    };
    view! {
        <section id="study" class="workspace-page" aria-labelledby="study-heading">
            {page_header(
                "study-heading",
                lang.label("Learn · Offline Study", "Học · Bài học ngoại tuyến").into(),
                lang.label(
                    "Build personal opening repertoires, annotated lines and custom game notebooks.",
                    "Xây dựng kho khai cuộc cá nhân, các biến chú thích và sổ tay ván cờ.",
                ).into(),
                view! {
                    <div class="segmented" role="navigation" aria-label=lang.label("Learn workspaces", "Không gian học")>
                        <a class="seg-btn" aria-current="page" href="#study">{lang.label("Studies", "Bài học")}</a>
                        <a class="seg-btn" href="#explorer">{lang.label("Opening Explorer", "Khai cuộc")}</a>
                    </div>
                }.into_any(),
            )}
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
    let lang = crate::settings::display_language();
    let title = title.trim();
    if title.is_empty() || title.len() > 1024 {
        return Err(lang.label(
            "Enter a title of up to 1,024 bytes.",
            "Nhập tiêu đề tối đa 1.024 byte.",
        ));
    }
    let id = unique_id().ok_or(lang.label(
        "Could not create a study identifier.",
        "Không thể tạo mã bài học.",
    ))?;
    let (game, tree) = replay(id, source).await.ok_or(lang.label(
        "Could not read this game, FEN or single-game PGN. Use the Library to import multiple games.",
        "Không thể đọc ván cờ, FEN hoặc PGN đơn lẻ này. Dùng Thư viện để nhập nhiều ván.",
    ))?;
    let study_id = crate::local_game::game_id(id);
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
    .map_err(|_| {
        lang.label(
            "Study could not be saved. Check local storage and retry.",
            "Không thể lưu bài học. Kiểm tra bộ nhớ cục bộ và thử lại.",
        )
    })?;
    Ok(study_id)
}

fn catalogue(initial: Option<(Variant, String)>, game: Option<String>) -> impl IntoView {
    let lang = crate::settings::display_language();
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
        status.set(lang.label("Loading studies", "Đang tải bài học"));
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
                        lang.label("No matching studies", "Không có bài học phù hợp")
                    } else {
                        ""
                    });
                    rows.set(studies);
                    next.set(cursor);
                }
                Err(_) => status.set(lang.label(
                    "Could not load studies. Search again to retry.",
                    "Không thể tải bài học. Hãy tìm lại.",
                )),
            }
        });
    };
    load(None);
    view! {
        <div class="study-catalogue-grid">
            <form class="study-form card" on:submit=move |event| {
                event.prevent_default();
                if busy.get_untracked() { return; }
                let pgn = pgn.get_untracked();
                let source = if let Some(game) = source_game.get_value() {
                    Source::Game(game)
                } else if pgn.trim().is_empty() {
                    Source::Position(variant.get_untracked(), fen.get_untracked())
                } else if fen.with_untracked(|fen| !fen.trim().is_empty()) {
                    status.set(lang.label("Choose either a FEN or a PGN.", "Chỉ chọn FEN hoặc PGN."));
                    return;
                } else {
                    Source::Pgn(pgn)
                };
                let title = title.get_untracked();
                busy.set(true);
                status.set(lang.label("Saving study", "Đang lưu bài học"));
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
                <h3>{lang.label("Create a study", "Tạo bài học")}</h3>
                <label class="field" for="new-study-title">{lang.label("Title", "Tiêu đề")}
                    <input id="new-study-title" required maxlength="1024" on:input=move |e| title.set(event_target_value(&e))/>
                </label>
                {if from_game {
                    Either::Left(view! { <p class="muted">{lang.label("Create a study from this archived game.", "Tạo bài học từ ván cờ đã lưu này.")}</p> })
                } else {
                    Either::Right(view! {
                        <label class="field" for="new-study-variant">{lang.label("Variant for a starting position or FEN", "Biến thể cho thế cờ đầu hoặc FEN")}
                            <select id="new-study-variant" prop:value=move || if variant.get() == Variant::Standard { "standard" } else { "960" }
                                on:change=move |e| variant.set(if event_target_value(&e) == "960" { Variant::Chess960 } else { Variant::Standard })>
                                <option value="standard">{lang.label("Standard", "Tiêu chuẩn")}</option><option value="960">"Chess960"</option>
                            </select>
                        </label>
                        <p class="tree-mode">{lang.label("Custom positions are unrated. Only legal moves can extend the study.", "Thế cờ tùy chỉnh không tính Elo. Chỉ các nước hợp lệ mới mở rộng được bài học.")}</p>
                        <label class="field" for="new-study-fen">{lang.label("Custom FEN", "FEN tùy chỉnh")}
                            <input id="new-study-fen" maxlength="256" prop:value=fen on:input=move |e| fen.set(event_target_value(&e))/>
                        </label>
                        <label class="field" for="new-study-pgn">{lang.label("Single-game PGN", "PGN một ván")}
                            <textarea id="new-study-pgn" maxlength="524288" rows="4" on:input=move |e| pgn.set(event_target_value(&e))></textarea>
                        </label>
                        <a class="btn-ghost btn-sm" href="#library">{lang.label("Import multiple games in Library", "Nhập nhiều ván trong Thư viện")}</a>
                    })
                }}
                <button class="btn-primary" disabled=busy>{lang.label("Create study", "Tạo bài học")}</button>
            </form>
            <div class="card study-saved-card">
                <h3>{lang.label("Saved studies", "Bài học đã lưu")}</h3>
                <form class="study-form" on:submit=move |event| { event.prevent_default(); load(None); }>
                    <label class="field" for="study-search">{lang.label("Search titles and tags", "Tìm theo tiêu đề và thẻ")}
                        <input id="study-search" type="search" maxlength="128" on:input=move |e| query.set(event_target_value(&e))/>
                    </label>
                    <button class="btn-secondary btn-sm" disabled=busy>{lang.label("Search", "Tìm kiếm")}</button>
                </form>
                <p role="status" class="muted">{status}</p>
                <ul class="library-list">
                    {move || rows.get().into_iter().map(|study| view! {
                        <li class="library-row">
                            <a class="library-row-main" href=format!("#study/{}", study.id)>{study.title}</a>
                            {(!study.tags.is_empty()).then(|| view! { <span class="badge badge-muted">{study.tags.join(", ")}</span> })}
                        </li>
                    }).collect_view()}
                </ul>
                {move || (searched.get() && next.with(Option::is_some)).then(|| view! {
                    <button type="button" class="btn-secondary btn-sm" disabled=busy on:click=move |_| load(next.get_untracked())>{lang.label("Next studies", "Bài học tiếp theo")}</button>
                })}
            </div>
        </div>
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
    let lang = crate::settings::display_language();
    let contents = RwSignal::new(None::<(u64, Study, RecordedGame)>);
    let status = RwSignal::new(lang.label("Opening study", "Đang mở bài học"));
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
            status.set(lang.label("Study could not be opened.", "Không thể mở bài học."));
        }
    });
    view! {
        <p role="status">{status}</p>
        {move || contents.get().map(|(revision, study, game)| opened(revision, study, game))}
    }
}

fn opened(revision: u64, study: Study, game: RecordedGame) -> impl IntoView {
    let lang = crate::settings::display_language();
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
        <div class="workspace task20-workspace">
            {crate::study::named(game, tree_id)}
            <div class="side-panel card">
                <form class="study-form" on:submit=move |event| {
                    event.prevent_default();
                    if busy.get_untracked() { return; }
                    let (revision, mut edited) = stored.get_value();
                    edited.title = title.get_untracked().trim().to_owned();
                    if edited.title.is_empty() {
                        status.set(lang.label("Enter a study title.", "Nhập tiêu đề bài học."));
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
                            status.set(lang.label("Study details saved", "Đã lưu chi tiết bài học"));
                        } else {
                            status.set(lang.label("Could not save study details. Check limits or reload after a concurrent edit.", "Không thể lưu chi tiết bài học. Hãy kiểm tra giới hạn hoặc tải lại."));
                        }
                    });
                }>
                    <label class="field" for="study-title">{lang.label("Study title", "Tiêu đề bài học")}
                        <input id="study-title" required maxlength="1024" prop:value=title on:input=move |e| title.set(event_target_value(&e))/>
                    </label>
                    <label class="field" for="study-tags">{lang.label("Tags, separated by commas", "Thẻ, phân cách bằng dấu phẩy")}
                        <input id="study-tags" maxlength="4128" prop:value=tags on:input=move |e| tags.set(event_target_value(&e))/>
                    </label>
                    <label class="field" for="study-notes">{lang.label("Study notes", "Ghi chú bài học")}
                        <textarea id="study-notes" rows="5" maxlength="262144" prop:value=notes on:input=move |e| notes.set(event_target_value(&e))></textarea>
                    </label>
                    <button class="btn-primary btn-sm" disabled=busy>{lang.label("Save study details", "Lưu chi tiết bài học")}</button>
                </form>
                <p role="status" class="muted">{status}</p>
                <div class="button-row">
                    <button type="button" class="btn-secondary btn-sm" on:click=move |_| {
                        let result = original.with_value(|game| {
                            if let Some(bytes) = game.original_pgn() {
                                let text = std::str::from_utf8(bytes).map_err(|_| ())?;
                                crate::library::download("original.pgn", text).map_err(|_| ())
                            } else {
                                let text = game.export_canonical_pgn().map_err(|_| ())?;
                                crate::library::download("archive.pgn", &text).map_err(|_| ())
                            }
                        });
                        if result.is_err() { status.set(lang.label("Could not export the archived game.", "Không thể xuất ván đã lưu.")); }
                    }>{if original.with_value(|game| game.original_pgn().is_some()) { lang.label("Export original PGN", "Xuất PGN gốc") } else { lang.label("Export archive PGN", "Xuất PGN lưu trữ") }}</button>
                    <button type="button" class="btn-ghost btn-sm" disabled=busy on:click=move |_| confirm_delete.set(true)>{lang.label("Delete study", "Xóa bài học")}</button>
                </div>
                {move || confirm_delete.get().then(|| view! {
                    <div class="confirm-bar">
                        <p>{lang.label("Delete the study and its variations? The archived game will be kept.", "Xóa bài học và các biến? Ván đã lưu vẫn được giữ lại.")}</p>
                        <div class="button-row">
                            <button type="button" class="btn-destructive btn-sm" disabled=busy on:click=move |_| {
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
                                        status.set(lang.label("Could not delete the study. Reload before trying again.", "Không thể xóa bài học. Hãy tải lại trước khi thử tiếp."));
                                    }
                                });
                            }>{lang.label("Confirm delete study", "Xác nhận xóa bài học")}</button>
                            <button type="button" class="btn-ghost btn-sm" disabled=busy on:click=move |_| confirm_delete.set(false)>{lang.label("Keep study", "Giữ bài học")}</button>
                        </div>
                    </div>
                })}
            </div>
        </div>
    }
}
