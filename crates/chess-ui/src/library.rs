use chess_core::{RecordSource, RecordedGame, Variant, trainer::ReviewEventId};
use chess_store::{
    Key, Page, StorageError,
    ipc::{GameFilter, GameSource, ImportPreview, Request},
    records::{Data, Kind, Record},
    web::{export_local, import_local, local_game, local_page},
};
use leptos::{ev, leptos_dom::helpers::window_event_listener, prelude::*, task::spawn_local};
use wasm_bindgen::{JsCast, JsValue, prelude::Closure};
use web_sys::{Blob, File, HtmlAnchorElement, HtmlInputElement, Url};

pub(crate) fn download(name: &str, contents: &str) -> Result<(), JsValue> {
    let parts = js_sys::Array::of1(&JsValue::from_str(contents));
    let blob = Blob::new_with_str_sequence(&parts)?;
    let url = Url::create_object_url_with_blob(&blob)?;
    let anchor = document()
        .create_element("a")?
        .dyn_into::<HtmlAnchorElement>()?;
    anchor.set_href(&url);
    anchor.set_download(name);
    anchor.click();
    let release = Closure::once_into_js(move || {
        let _ = Url::revoke_object_url(&url);
    });
    window()
        .set_timeout_with_callback_and_timeout_and_arguments_0(release.unchecked_ref(), 1000)?;
    Ok(())
}

pub(crate) fn routes(active: RwSignal<bool>, position: Signal<(Variant, String)>) -> impl IntoView {
    let fragment = || window().location().hash().unwrap_or_default();
    let route = RwSignal::new(fragment());
    let listener = window_event_listener(ev::hashchange, move |_| route.set(fragment()));
    on_cleanup(move || listener.remove());
    let lang = crate::settings::display_language();
    move || {
        route.with(|route| {
            if route == "#library" {
                return Some(library().into_any());
            }
            if route == "#study" || route.starts_with("#study/") || route == "#explorer" {
                if active.get() {
                    return Some(
                        view! { <p role="status">{lang.label(
                            "Finish the active game before opening Study or Explorer.",
                            "Hãy hoàn tất ván đang chơi trước khi mở Học hoặc Khai cuộc.",
                        )}</p> }
                        .into_any(),
                    );
                }
                return Some(crate::study_workspace::route(route, position).into_any());
            }
            let initial = if route == "#train" {
                None
            } else {
                Some(route.strip_prefix("#train/")?.to_owned())
            };
            if active.get() {
                return Some(
                    view! { <p role="status">{lang.label(
                        "Finish the active game before opening Trainer.",
                        "Hãy hoàn tất ván đang chơi trước khi mở Luyện tập.",
                    )}</p> }
                    .into_any(),
                );
            }
            if initial.as_deref() == Some("mate") {
                return Some(crate::trainer::mates().into_any());
            }
            Some(crate::trainer::view(initial).into_any())
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Games,
    Studies,
    Puzzles,
}

#[derive(Clone, Copy)]
struct Library {
    tab: RwSignal<Tab>,
    cursors: RwSignal<Vec<Option<String>>>,
    page: RwSignal<Option<Page>>,
    status: RwSignal<&'static str>,
    busy: RwSignal<bool>,
    request: StoredValue<u64>,
    filter: RwSignal<GameFilter>,
}

impl Library {
    fn load(self) {
        let tab = self.tab.get_untracked();
        let after = self
            .cursors
            .with_untracked(|cursors| cursors.last().cloned().flatten());
        self.request.update_value(|request| *request += 1);
        let id = self.request.get_value();
        self.busy.set(true);
        self.page.set(None);
        let request = match tab {
            Tab::Games => Request::FilteredGames {
                after,
                limit: 20,
                filter: self.filter.get_untracked(),
            },
            Tab::Studies => Request::Records {
                kind: Kind::AnalysisTree,
                after,
                limit: 20,
            },
            Tab::Puzzles => Request::Records {
                kind: Kind::Puzzle,
                after,
                limit: 20,
            },
        };
        spawn_local(async move {
            let page = local_page(request).await;
            if self.request.try_get_value() != Some(id) {
                return;
            }
            self.busy.set(false);
            match page {
                Ok(page) => {
                    self.status.set("");
                    self.page.set(Some(page));
                }
                Err(_) => self.status.set(crate::settings::display_language().label(
                    "This page could not be read. Retry loading.",
                    "Không thể đọc trang này. Hãy tải lại.",
                )),
            }
        });
    }

    fn reset(self) {
        self.cursors.set(vec![None]);
        self.load();
    }
}

fn library() -> impl IntoView {
    let library = Library {
        tab: RwSignal::new(Tab::Games),
        cursors: RwSignal::new(vec![None]),
        page: RwSignal::new(None),
        status: RwSignal::new(""),
        busy: RwSignal::new(false),
        request: StoredValue::new(0),
        filter: RwSignal::new(GameFilter::default()),
    };
    library.load();
    let lang = crate::settings::display_language();
    view! {
        <section id="library" class="panel">
            <h3>{lang.label("Personal library", "Thư viện cá nhân")}</h3>
            <a href="#study">{lang.label("Open Study workspace", "Mở không gian Học")}</a>
            <div class="actions" role="group" aria-label=lang.label("Library collection", "Bộ sưu tập thư viện")>
                {[
                    (Tab::Games, lang.label("Games", "Ván cờ")),
                    (Tab::Studies, lang.label("Studies", "Bài học")),
                    (Tab::Puzzles, lang.label("Puzzles", "Bài tập")),
                ]
                    .into_iter().map(|(tab, label)| view! {
                        <button aria-pressed=move || (library.tab.get() == tab).to_string()
                            on:click=move |_| { library.filter.set(GameFilter::default()); library.tab.set(tab); library.reset(); }>{label}</button>
                    }).collect_view()}
            </div>
            {move || (library.tab.get() == Tab::Games).then(|| view! {
                <div class="actions" aria-label=lang.label("Game filters", "Bộ lọc ván cờ")>
                    <label for="library-variant">{lang.label("Variant", "Biến thể")}</label><select id="library-variant" on:change=move |event| {
                        library.filter.update(|filter| filter.variant = match event_target_value(&event).as_str() {
                            "standard" => Some(Variant::Standard), "960" => Some(Variant::Chess960), _ => None,
                        });
                        library.reset();
                    }>
                        <option value="">{lang.label("All", "Tất cả")}</option><option value="standard">{lang.label("Standard", "Tiêu chuẩn")}</option>
                        <option value="960">"Chess960"</option>
                    </select>
                    <label for="library-source">{lang.label("Source", "Nguồn")}</label><select id="library-source" on:change=move |event| {
                        library.filter.update(|filter| filter.source = match event_target_value(&event).as_str() {
                            "local" => Some(GameSource::Local), "pgn" => Some(GameSource::Pgn),
                            "official" => Some(GameSource::Official), _ => None,
                        });
                        library.reset();
                    }>
                        <option value="">{lang.label("All", "Tất cả")}</option><option value="local">{lang.label("Local", "Cục bộ")}</option>
                        <option value="pgn">{lang.label("Imported PGN", "PGN đã nhập")}</option><option value="official">{lang.label("Official history", "Lịch sử chính thức")}</option>
                    </select>
                    <label for="library-time">{lang.label("Time control", "Nhịp thời gian")}</label><select id="library-time" on:change=move |event| {
                        library.filter.update(|filter| filter.timed = match event_target_value(&event).as_str() {
                            "timed" => Some(true), "untimed" => Some(false), _ => None,
                        });
                        library.reset();
                    }>
                        <option value="">{lang.label("All", "Tất cả")}</option><option value="timed">{lang.label("Timed", "Có đồng hồ")}</option>
                        <option value="untimed">{lang.label("Untimed", "Không đồng hồ")}</option>
                    </select>
                </div>
            })}
            <p role="status">{move || if library.busy.get() { lang.label("Loading library", "Đang tải thư viện") } else { library.status.get() }}</p>
            {move || library.page.with(|page| page.as_ref().map(|page| {
                let rows = page.records.iter().map(|record| row(record, library.status)).collect::<Vec<_>>();
                view! {
                    {rows.is_empty().then(|| view! {
                        <div class="empty-library">
                            <p>{lang.label(
                                "No matching records on this page. Check your filters or open Import and backup below.",
                                "Không có bản ghi phù hợp trên trang này. Hãy kiểm tra bộ lọc hoặc mở Nhập và sao lưu bên dưới.",
                            )}</p>
                            <a href="#opponents">{lang.label("Play offline", "Chơi ngoại tuyến")}</a>
                        </div>
                    })}
                    <ul class="library-list">{rows}</ul>
                }
            }))}
            <div class="actions">
                <button disabled=move || library.busy.get() || library.cursors.with(Vec::len) <= 1
                    on:click=move |_| { library.cursors.update(|cursors| { cursors.pop(); }); library.load(); }>{lang.label("Previous page", "Trang trước")}</button>
                <button disabled=move || library.busy.get() || library.page.with(|page| page.as_ref().is_none_or(|page| page.next.is_none()))
                    on:click=move |_| {
                        if let Some(next) = library.page.with_untracked(|page| page.as_ref()?.next.clone()) {
                            library.cursors.update(|cursors| cursors.push(Some(next)));
                            library.load();
                        }
                    }>{lang.label("Next page", "Trang sau")}</button>
                <button disabled=library.busy on:click=move |_| library.load()>{lang.label("Reload library", "Tải lại thư viện")}</button>
            </div>
            {transfer(library)}
        </section>
    }
}

fn row(record: &Record, status: RwSignal<&'static str>) -> impl IntoView + use<> {
    let lang = crate::settings::display_language();
    match &record.data {
        Data::Game(game) => {
            let id = game.id.clone();
            if game.source == RecordSource::Local
                && matches!(game.outcome.reason,chess_core::TerminationReason::Claimed(_))
                && matches!(RecordedGame::from_dto(game.clone()),Err(chess_core::RecordError::ImpossibleClaim))
            {
                return view! {
                    <li>{lang.label("Draw claim cannot be verified. Keep the original using Import and backup.", "Không xác minh được yêu cầu hòa. Hãy giữ bản gốc bằng Nhập và sao lưu.")} <code>{id}</code></li>
                }.into_any();
            }
            let href = format!("#review/{id}");
            let study = format!("study/from/{id}");
            let source = match game.source {
                RecordSource::Local => lang.label("Local", "Cục bộ"),
                RecordSource::ImportedPgn => lang.label("Imported PGN", "PGN đã nhập"),
                RecordSource::OfficialMatch { .. } => lang.label("Official history", "Lịch sử chính thức"),
            };
            view! {
                <li>
                    <a href=href>{format!("{} · {:?} · {} {} · ", lang.variant(game.variant), game.outcome.result, game.moves.len(), lang.label("plies", "nước"))}<span class="record-source">{source}</span></a>
                    <button on:click=move |_| { let _ = window().location().set_hash(&study); }>{lang.label("Study game", "Học ván này")}</button>
                    <button on:click=move |_| {
                        let key = Key::new(Kind::Game, &id);
                        spawn_local(async move {
                            let result = local_game(Request::Read { key }).await;
                            let exported = result.ok().flatten().and_then(|record| match record.data {
                                Data::Game(dto) => RecordedGame::from_dto(dto).ok(),
                                _ => None,
                            }).and_then(|game| {
                                let pgn = game.original_pgn()
                                    .and_then(|bytes| std::str::from_utf8(bytes).ok()).map(str::to_owned)
                                    .or_else(|| game.export_canonical_pgn().ok())?;
                                download("game.pgn", &pgn).ok()
                            });
                            if exported.is_none() { status.try_set(lang.label("Could not export the game", "Không thể xuất ván cờ")); }
                        });
                    }>{lang.label("Export PGN", "Xuất PGN")}</button>
                </li>
            }.into_any()
        }
        Data::AnalysisTree(tree) => view! {
            <li><a href=format!("#review/{}", tree.game_id)>{format!("{} · {} {} · {}", lang.label("Study", "Bài học"), tree.nodes.len(), lang.label("positions", "thế cờ"), tree.game_id)}</a></li>
        }.into_any(),
        Data::Puzzle(puzzle) => view! {
            <li><a href=format!("#train/{}", record.id)>{format!("{} {} · {} {}", lang.variant(puzzle.variant), lang.label("puzzle", "bài tập"), lang.label("Ply", "Nước thứ"), puzzle.ply + 1)}</a></li>
        }.into_any(),
        _ => ().into_any(),
    }
}

#[derive(Clone)]
enum Input {
    Pgn(String),
    Backup(Vec<String>),
}

impl Input {
    fn request(self, generation: Option<u64>) -> Request {
        match self {
            Self::Pgn(text) => Request::ImportPgn { text, generation },
            Self::Backup(files) => Request::ImportLocal { files, generation },
        }
    }
}

async fn read_files(mut files: Vec<File>, pgn: bool) -> Result<Input, StorageError> {
    const MAX_BYTES: f64 = 64.0 * 1024.0 * 1024.0;
    if files.is_empty()
        || files.len() > 1000
        || (pgn && files.len() != 1)
        || files.iter().map(|file| file.size()).sum::<f64>() > MAX_BYTES
    {
        return Err(StorageError::Capacity);
    }
    files.sort_by_key(File::name);
    let mut contents = Vec::with_capacity(files.len());
    for file in files {
        let bytes = js_sys::Uint8Array::new(
            &js_sys::futures::JsFuture::from(file.array_buffer())
                .await
                .map_err(|_| StorageError::Unavailable)?,
        );
        contents.push(String::from_utf8(bytes.to_vec()).map_err(|_| StorageError::Invalid)?);
    }
    if pgn {
        contents.pop().map(Input::Pgn).ok_or(StorageError::Invalid)
    } else {
        Ok(Input::Backup(contents))
    }
}

fn transfer(library: Library) -> impl IntoView {
    let lang = crate::settings::display_language();
    let pending = expect_context::<crate::update::browser::Pending>();
    let message = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let preview = RwSignal::new(None::<ImportPreview>);
    let preview_guard = StoredValue::new(None);
    let incoming = StoredValue::new(None::<Input>);
    let exports = RwSignal::new(Vec::<String>::new());
    let open = move |event: ev::Event, pgn: bool| {
        let Some(input) = event
            .target()
            .and_then(|el| el.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(files) = input.files() else { return };
        let files = (0..files.length())
            .filter_map(|index| files.get(index))
            .collect::<Vec<_>>();
        input.set_value("");
        message.set(
            lang.label(
                "Checking files on this device…",
                "Đang kiểm tra tệp trên thiết bị này…",
            )
            .into(),
        );
        busy.set(true);
        let write = crate::update::browser::begin(pending);
        preview.set(None);
        incoming.set_value(None);
        preview_guard.set_value(None);
        spawn_local(async move {
            let _write = write;
            let result = async {
                let input = read_files(files, pgn).await?;
                let preview = import_local(input.clone().request(None))
                    .await?
                    .ok_or(StorageError::Invalid)?;
                Ok::<_, StorageError>((input, preview))
            }
            .await;
            if busy.is_disposed() {
                return;
            }
            busy.set(false);
            match result {
                Ok((input, details)) => {
                    preview_guard.set_value(Some(crate::update::browser::begin(pending)));
                    incoming.set_value(Some(input));
                    preview.set(Some(details));
                    message.set(
                        lang.label(
                            "Preview ready. Existing conflicts will be kept.",
                            "Bản xem trước sẵn sàng. Xung đột hiện có sẽ được giữ lại.",
                        )
                        .into(),
                    );
                }
                Err(error) => message.set(format!(
                    "{} ({error:?}).",
                    lang.label("Import preview failed", "Xem trước bản nhập thất bại")
                )),
            }
        });
    };
    let commit = move |_| {
        let Some(details) = preview.get_untracked() else {
            return;
        };
        let Some(input) = incoming.get_value() else {
            return;
        };
        preview.set(None);
        incoming.set_value(None);
        preview_guard.set_value(None);
        message.set(
            lang.label(
                "Saving records on this device…",
                "Đang lưu bản ghi trên thiết bị này…",
            )
            .into(),
        );
        busy.set(true);
        let write = crate::update::browser::begin(pending);
        spawn_local(async move {
            let _write = write;
            let result = import_local(input.request(Some(details.generation))).await;
            if busy.is_disposed() {
                return;
            }
            busy.set(false);
            match result {
                Ok(None) => {
                    message.set(lang.label("Import committed", "Đã ghi dữ liệu nhập").into());
                    library.reset();
                }
                _ => message.set(
                    lang.label(
                        "Import failed or the library changed. Open a new preview.",
                        "Nhập thất bại hoặc thư viện đã thay đổi. Hãy mở bản xem trước mới.",
                    )
                    .into(),
                ),
            }
        });
    };
    view! {
        <details id="library-transfer">
            <summary>{lang.label("Import and backup", "Nhập và sao lưu")}</summary>
            <p>{lang.label(
                "Backups can contain private games and annotations. Files stay on this device until you share them.",
                "Bản sao lưu có thể chứa ván cờ và chú thích riêng tư. Tệp chỉ nằm trên thiết bị này cho đến khi bạn chia sẻ.",
            )}</p>
            <label>{lang.label("Preview PGN import ", "Xem trước nhập PGN ")}<input type="file" accept=".pgn" disabled=busy on:change=move |event| open(event, true) /></label>
            <label>{lang.label("Preview backup recovery ", "Xem trước khôi phục sao lưu ")}<input type="file" accept=".json" multiple disabled=busy on:change=move |event| open(event, false) /></label>
            <p role="status" id="library-transfer-status">{message}</p>
            {move || preview.get().map(|details| view! {
                <p>{format!("{} {} · {} {} · {} {}",
                    details.records, lang.label("records", "bản ghi"),
                    details.identical, lang.label("already present", "đã có"),
                    details.conflicts, lang.label("conflicts", "xung đột"))}</p>
                <button on:click=commit>{lang.label("Confirm import and keep existing conflicts", "Xác nhận nhập và giữ xung đột hiện có")}</button>
                <button on:click=move |_| { preview.set(None); incoming.set_value(None); preview_guard.set_value(None); message.set(lang.label("Import cancelled", "Đã hủy nhập").into()); }>{lang.label("Cancel import", "Hủy nhập")}</button>
            })}
            <button disabled=busy on:click=move |_| {
                let Ok(id) = ReviewEventId::generate() else { return };
                let created_at = js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default();
                busy.set(true);
                let write = crate::update::browser::begin(pending);
                exports.set(Vec::new());
                spawn_local(async move {
                    let _write = write;
                    let result = export_local(crate::trainer::hex(&id.bytes()), created_at).await;
                    if busy.is_disposed() { return }
                    busy.set(false);
                    match result {
                        Ok(files) => {
                            exports.set(files);
                            message.set(lang.label("Backup generated", "Đã tạo bản sao lưu").into());
                        }
                        Err(error) => message.set(format!("{} ({error:?}).", lang.label("Backup failed", "Sao lưu thất bại"))),
                    }
                });
            }>{lang.label("Prepare local backup", "Chuẩn bị sao lưu cục bộ")}</button>
            {move || exports.with(|files| (0..files.len()).map(|index| {
                let filename = if files.len() == 1 { "chessrust-backup.json".into() } else {
                    format!("chessrust-backup-{index:04}.json")
                };
                let label = format!("{} {filename}", lang.label("Download", "Tải xuống"));
                view! { <button on:click=move |_| exports.with_untracked(|files| {
                    if let Some(contents) = files.get(index) && download(&filename, contents).is_err() {
                        message.set(lang.label("Could not download backup file", "Không thể tải tệp sao lưu").into());
                    }
                })>{label}</button> }
            }).collect_view())}
        </details>
    }
}
