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
    ui::page_header,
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
        let lang = crate::settings::display_language();
        self.attempt.update_value(|attempt| *attempt += 1);
        let attempt = self.attempt.get_value();
        self.index.set_value(Index::default());
        self.ready.set(false);
        self.busy.set(true);
        self.checked.set(0);
        self.status
            .set(lang.label("Reading the local library", "Đang đọc thư viện cục bộ"));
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
                        lang.label("Local index ready", "Chỉ mục cục bộ đã sẵn sàng")
                    } else {
                        lang.label(
                            "Partial index. The memory limit was reached. Counts cover only the scanned records.",
                            "Chỉ mục một phần do chạm giới hạn bộ nhớ. Số liệu chỉ tính các bản ghi đã quét.",
                        )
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
        self.status.set(
            crate::settings::display_language()
                .label("Index rebuild cancelled", "Đã hủy lập lại chỉ mục"),
        );
    }

    async fn scan(self, attempt: u64) -> Result<Option<(Index, bool)>, &'static str> {
        let lang = crate::settings::display_language();
        let unreadable = lang.label(
            "Could not read the local library. Rebuild to retry.",
            "Không thể đọc thư viện cục bộ. Hãy lập lại chỉ mục.",
        );
        let invalid = lang.label(
            "A local source failed replay validation. The library was kept. Rebuild to retry.",
            "Một nguồn cục bộ không vượt qua kiểm tra phát lại. Thư viện vẫn được giữ nguyên. Hãy lập lại chỉ mục.",
        );
        let generation = library_generation().await.map_err(|_| unreadable)?;
        let mut index = Index::default();
        let mut after = None;
        let mut checked = 0;
        let mut full = true;
        'library: loop {
            let page = local_page(Request::OpeningGames { after })
                .await
                .map_err(|_| unreadable)?;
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
                    Err(IndexError::InvalidReplay) => return Err(invalid),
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
            let corpus = crate::history::archive().map_err(|_| {
                lang.label(
                    "The bundled corpus could not be verified.",
                    "Không thể xác minh kho ván cờ tích hợp.",
                )
            })?;
            'corpus: for page in 0..corpus
                .count(None, None)
                .div_ceil(chess_core::corpus::PAGE_SIZE)
            {
                for summary in corpus.page(None, None, page) {
                    if self.attempt.try_get_value() != Some(attempt) {
                        return Ok(None);
                    }
                    let game = corpus.game(&summary.id).map_err(|_| {
                        lang.label(
                            "A simulated game failed verification.",
                            "Một ván mô phỏng không vượt qua kiểm tra.",
                        )
                    })?;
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
                        Err(IndexError::InvalidReplay) => return Err(invalid),
                    }
                    self.checked.set(checked);
                    yield_to_input().await;
                }
            }
        }
        if library_generation().await.map_err(|_| unreadable)? != generation {
            return Err(lang.label(
                "The library changed during indexing. Rebuild to use the latest records.",
                "Thư viện đã thay đổi khi đang lập chỉ mục. Hãy lập lại để dùng dữ liệu mới nhất.",
            ));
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
    let lang = crate::settings::display_language();
    view! {
        <section id="explorer" class="workspace-page" aria-labelledby="explorer-heading">
            {page_header(
                "explorer-heading",
                lang.label("Opening Explorer", "Khai cuộc").into(),
                lang.label(
                    "Inspect move frequencies across your local games and verified simulated matches.",
                    "Xem thống kê các nước đi từ ván cục bộ và kho ván mô phỏng đã xác minh.",
                ).into(),
                view! {
                    <div class="segmented" role="navigation" aria-label=lang.label("Learn workspaces", "Không gian học")>
                        <a class="seg-btn" href="#study">{lang.label("Studies", "Bài học")}</a>
                        <a class="seg-btn" aria-current="page" href="#explorer">{lang.label("Opening Explorer", "Khai cuộc")}</a>
                    </div>
                }.into_any(),
            )}
            <div class="workspace">
                <div class="board-column">
                    {board::interactive_board(
                        Signal::derive(move || Some(Frame { position: position.get(), transition: None, inspect_targets: true })),
                        board::facing(Color::White, settings),
                        Controls { access, interaction, play, premove: false, save: None, suggestions: None },
                    )}
                    <div class="button-row">
                        {board::flip_button(settings)}
                        <button type="button" class="btn-secondary btn-sm" disabled=move || { revision.get(); prefix.with_value(Vec::is_empty) } on:click=move |_| {
                            let mut parent = None;
                            prefix.update_value(|line| parent = line.pop());
                            if let Some(parent) = parent { refresh(parent); }
                        }>{lang.label("Previous position", "Thế cờ trước")}</button>
                        <button type="button" class="btn-ghost btn-sm" on:click=move |_| reset(initial.get_untracked())>{lang.label("Reset position", "Đặt lại thế cờ")}</button>
                    </div>
                </div>
                <div class="side-panel card">
                    <form class="study-form" on:submit=move |event| {
                        event.prevent_default();
                        let id = index_input.get_untracked().parse::<u16>().ok()
                            .and_then(|id| ScharnaglIndex::new(id).ok());
                        invalid_index.set(id.is_none());
                        if let Some(id) = id { reset(Start::Chess960(id)); }
                    }>
                        <div class="button-row">
                            <button type="button" class="btn-secondary btn-sm" on:click=move |_| { invalid_index.set(false); reset(Start::Standard); }>{lang.label("Standard start", "Thế cờ tiêu chuẩn")}</button>
                            <button class="btn-secondary btn-sm">{lang.label("Open Chess960 start", "Mở thế cờ Chess960")}</button>
                        </div>
                        <label class="field" for="explorer-start">{lang.label("Chess960 start number (0–959)", "Số thế cờ Chess960 (0–959)")}
                            <input id="explorer-start" type="number" min="0" max="959" required prop:value=index_input
                                on:input=move |event| index_input.set(event_target_value(&event))/>
                        </label>
                        <p role="status" class="muted">{move || invalid_index.get().then_some(lang.label("Enter a Chess960 start from 0 through 959.", "Nhập mã Chess960 từ 0 đến 959."))}</p>
                    </form>
                    <span class="badge badge-neutral">{move || match initial.get() {
                        Start::Standard => lang.label("Standard starting position", "Thế cờ tiêu chuẩn ban đầu").to_owned(),
                        Start::Chess960(id) => format!("{} {}", lang.label("Chess960 start", "Thế cờ Chess960 số"), id.get()),
                    }}</span>
                    <label class="field" for="explorer-source">{lang.label("Game source", "Nguồn ván cờ")}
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
                            <option value="">{lang.label("Personal games", "Ván cá nhân")}</option>
                            <option value="ai">{lang.label("Personal AI games", "Ván tập AI cá nhân")}</option>
                            <option value="hotseat">{lang.label("Local two-player games", "Ván hai người tại chỗ")}</option>
                            <option value="private">{lang.label("Private games", "Ván riêng tư")}</option>
                            <option value="imported">{lang.label("Imported PGN", "PGN đã nhập")}</option>
                            <option value="simulated">{lang.label("Verified simulated AI corpus", "Kho ván AI mô phỏng đã xác minh")}</option>
                            <option value="official">{lang.label("Official history", "Lịch sử chính thức")}</option>
                        </select>
                    </label>
                    <p role="status" class="muted">{move || format!("{} · {} {} · {} v{VERSION}",
                        build.status.get(), build.checked.get(),
                        lang.label("source records checked", "bản ghi nguồn đã kiểm tra"),
                        lang.label("Index", "Chỉ mục"))}</p>
                    <div class="button-row">
                        <button type="button" class="btn-primary btn-sm" disabled=build.busy on:click=move |_| { after.set(None); build.rebuild(); }>{lang.label("Rebuild local index", "Lập lại chỉ mục cục bộ")}</button>
                        <button type="button" class="btn-ghost btn-sm" disabled=move || !build.busy.get() on:click=move |_| build.cancel()>{lang.label("Cancel rebuild", "Hủy lập chỉ mục")}</button>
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
                                <li class="library-row">
                                    <button type="button" class="btn-secondary btn-sm" on:click=move |_| {
                                        if displayed_revision == revision.get_untracked() { move_to(mv); }
                                    }>{san}</button>
                                    <span class="muted">{format!("{} {} · {} {} · {} {} · {} {} · {} {} · {} {}",
                                        count.total(), lang.label("games", "ván"),
                                        lang.label("White wins", "Trắng thắng"), count.white,
                                        lang.label("Draws", "Hòa"), count.draw,
                                        lang.label("Black wins", "Đen thắng"), count.black,
                                        lang.label("Unfinished", "Chưa xong"), count.unfinished,
                                        lang.label("Finished denominator", "Tổng đã kết thúc"), count.finished())}</span>
                                </li>
                            })
                        }).collect_view();
                        let next = page.next;
                        view! {
                            <p id="explorer-sample" role="status">{format!("{} {} · {} {}",
                                samples.total(), lang.label("matching games", "ván khớp"),
                                samples.finished(), lang.label("finished", "đã kết thúc"))}</p>
                            {(samples.total() == 0).then_some(lang.label(
                                "No local games match this position and source.",
                                "Không có ván cục bộ nào khớp thế cờ và nguồn này.",
                            ))}
                            {(samples.total() > 0 && samples.total() < 10).then_some(lang.label(
                                "Small sample. These are historical counts.",
                                "Mẫu nhỏ. Đây là số liệu thống kê lịch sử.",
                            ))}
                            <ul class="library-list">{rows}</ul>
                            <div class="button-row">
                                {move || after.with(Option::is_some).then(|| view! {
                                    <button type="button" class="btn-secondary btn-sm" on:click=move |_| after.set(None)>{lang.label("First moves", "Các nước đầu")}</button>
                                })}
                                {next.map(|next| view! {
                                    <button type="button" class="btn-secondary btn-sm" on:click=move |_| after.set(Some(next.clone()))>{lang.label("Next moves", "Các nước tiếp theo")}</button>
                                })}
                            </div>
                        }
                    })}
                    <section class="review-technical">
                        <h4>{lang.label("World Explorer", "Khám phá Thế giới")}</h4>
                        <p class="muted">{lang.label(
                            "Unavailable. No compatible licensed dataset or qualified opt-in provider is configured. Opening Explorer uses local games and the verified simulated corpus.",
                            "Chưa khả dụng. Chưa cấu hình bộ dữ liệu có bản quyền hoặc nhà cung cấp tham gia đạt chuẩn. Khai cuộc dùng ván cục bộ và kho ván mô phỏng đã xác minh.",
                        )}</p>
                    </section>
                </div>
            </div>
        </section>
    }
}
