use super::*;
use crate::board::{self, Access, Controls, Frame, Material, Player};
use chess_core::Position;
use chess_store::receipt::{Mode as MatchMode, Outcome, RatingStatus};
use chess_ui::interaction::{Mode, MoveRequest};

fn time(preset: RealtimePreset) -> String {
    let clock = preset.time_control();
    format!("{} + {}", clock.base_ms / 60000, clock.increment_ms / 1000)
}

pub(super) fn layout(a: Online, settings: Settings) -> impl IntoView {
    view! {
        <div class="app online" data-theme=move||settings.theme() data-palette=move||settings.palette()>
            <header>
                <a class="brand-link wordmark" aria-label="ChessRust" href="/"><h1>"Chess"<span>"Rust"</span></h1></a>
                <a href="/account.html">{move||if a.identity.get().is_empty(){t("Account","Tài khoản").to_string()}else{a.identity.get()}}</a>
                <button class="btn-ghost btn-sm" on:click=move |_|settings.cycle_theme()>{t("Theme","Giao diện")}</button>
            </header>
            <main>
                <p class="online-notice" role="status" id="notice">{a.message}</p>
                <article class="game-workspace">
                    <div class="workspace">
                        {playing_board(a,settings)}
                        <section class="side-panel card game-panel">
                            {move||match a.screen.get(){
                                Screen::Login=>view!{
                                    <h2>{t("Play Online","Chơi trực tuyến")}</h2>
                                    <a href="/account.html" class="btn-primary">{t("Sign in or play as guest","Đăng nhập hoặc chơi với tư cách khách")}</a>
                                    <button class="btn-secondary" disabled=a.busy on:click=move |_|a.lobby("status",None)>{t("Check session","Kiểm tra phiên")}</button>
                                }.into_any(),
                                Screen::Setup=>setup(a).into_any(),
                                Screen::Waiting=>waiting(a).into_any(),
                                Screen::Game=>a.game.with(|r|r.as_ref().map(|r|actions(a,r))).into_any()
                            }}
                            <div class="online-tools">
                                {board::flip_button(settings)}
                                {settings.controls()}
                            </div>
                            <a href="/">{t("Play offline","Chơi ngoại tuyến")}</a>
                        </section>
                    </div>
                </article>
            </main>
        </div>
    }
}

fn setup(a: Online) -> impl IntoView {
    let input = NodeRef::<leptos::html::Input>::new();
    let lang = display_language();
    view! {
        <h2>{t("Play Online","Chơi trực tuyến")}</h2>
        <div class="online-pair">
            <button id="public" class="btn-secondary" aria-pressed=move||(!a.private.get()).to_string() on:click=move |_|a.private.set(false)>{t("Find a game","Tìm ván đấu")}</button>
            <button id="friend" class="btn-secondary" aria-pressed=move||a.private.get().to_string() on:click=move |_|a.private.set(true)>{t("Play a Friend","Chơi với bạn")}</button>
        </div>
        <label class="field">{t("Variant","Biến thể")}
            <select id="variant" on:change=move|ev|a.variant.set(if event_target_value(&ev)=="960"{Variant::Chess960}else{Variant::Standard})>
                <option value="standard" selected=move||a.variant.get()==Variant::Standard>{lang.variant(Variant::Standard)}</option>
                <option value="960" selected=move||a.variant.get()==Variant::Chess960>"Chess960"</option>
            </select>
        </label>
        <fieldset class="online-presets">
            <legend>{t("Minutes + seconds per move","Phút + giây mỗi nước")}</legend>
            {RealtimePreset::ALL.into_iter().map(|preset|view!{
                <button class="btn-secondary" id=preset.control_id() aria-pressed=move||(a.preset.get()==preset).to_string() on:click=move |_|a.preset.set(preset)>{time(preset)}</button>
            }).collect_view()}
        </fieldset>
        {move||if a.identity.get().is_empty(){
            view!{<p>{t("Guest · Casual games only","Khách · Chỉ chơi không tính Elo")}</p>}.into_any()
        }else{
            view!{<label class="tool-toggle"><input id="ranked" type="checkbox" prop:checked=a.ranked on:change=move |e|a.ranked.set(event_target_checked(&e))/>{t("Rated game","Tính Elo")}</label>}.into_any()
        }}
        {move||if a.private.get(){
            view!{
                <button id="create-room" class="btn-primary" disabled=a.busy on:click=move |_|a.lobby("create",None)>{t("Create room","Tạo phòng")}</button>
                <label class="field">{t("Choose matching rules and enter a code","Chọn cùng cài đặt và nhập mã")}
                    <input node_ref=input id="invite" autocomplete="off" spellcheck="false" maxlength="43"/>
                </label>
                <button id="join" class="btn-secondary" disabled=a.busy on:click=move |_|if let Some(el)=input.get_untracked(){a.lobby("join",Some(el.value().trim().into()));el.set_value("");}>{t("Join room","Vào phòng")}</button>
            }.into_any()
        }else{
            view!{<button class="btn-primary" id="queue" disabled=a.busy on:click=move |_|a.lobby("queue",None)>{t("Play","Chơi")}</button>}.into_any()
        }}
        <button class="btn-ghost btn-sm" disabled=a.busy on:click=move |_|a.lobby("status",None)>{t("Resume last game","Trở lại ván gần nhất")}</button>
    }
}

fn waiting(a: Online) -> impl IntoView {
    let room = a.private.get_untracked();
    view! {
        <h2 id="waiting" role="status">{if room{t("Waiting for a friend","Đang chờ bạn")}else{t("Searching for an opponent","Đang tìm đối thủ")}}</h2>
        <p>{display_language().variant(a.variant.get_untracked())}" · "{time(a.preset.get_untracked())}" · "{rated(a.ranked.get_untracked())}</p>
        <p class="muted">{t("Expires in five minutes. No computer substitutes.","Hết hạn sau năm phút. Không thay người chơi bằng máy.")}</p>
        {room.then(||view!{
            <p>{t("Share the settings and one-use code privately. Reloading hides the code.","Gửi riêng cài đặt và mã dùng một lần. Tải lại sẽ ẩn mã.")}</p>
            {move||a.code.get().map(|code|view!{
                <label>{t("Select and copy the invitation code","Chọn và sao chép mã mời")}
                <input aria-label=t("Invitation code","Mã mời") id="room-code" readonly value=code on:click=move|ev|{event_target::<web_sys::HtmlInputElement>(&ev).select();}/></label>
            })}
        })}
        <button class="btn-secondary" id="cancel" on:click=move |_|a.lobby("cancel",None) disabled=a.busy>{t("Cancel","Hủy")}</button>
    }
}

fn rated(ranked: bool) -> &'static str {
    if ranked {
        t("Rated", "Tính Elo")
    } else {
        t("Casual", "Không tính Elo")
    }
}

fn playing_board(a: Online, settings: Settings) -> impl IntoView {
    let orientation = board::facing(Color::White, settings);
    let facing = Signal::derive(move || {
        if a.side.get() == Color::White {
            orientation.get()
        } else {
            !orientation.get()
        }
    });
    let frame = Signal::derive(move || {
        a.game.with(|g| match g {
            None => Some(Frame {
                position: Position::default(),
                transition: None,
                inspect_targets: false,
            }),
            Some(r) => r.frames.get(a.cursor.get()).cloned(),
        })
    });
    let controls = Controls {
        access: Signal::derive(move || {
            a.game.with(|r| {
                let r = r.as_ref()?;
                Some(Access {
                    key: r.key,
                    mode: Mode::Realtime(a.side.get()),
                    available: a.live.get()
                        && a.pending.get().is_none()
                        && r.snapshot.state == Phase::Playing,
                })
            })
        }),
        play: Callback::new(move |request: MoveRequest| {
            if let Some(uci) = a.game.with_untracked(|r| {
                let r = r.as_ref()?;
                let (key, mv) = request.authority_intent()?;
                if key != r.key {
                    return None;
                }
                r.frames.last()?.position.uci(mv).ok()
            }) {
                a.send("move", json!({"uci":uci}));
            }
        }),
        ..board::inspection(frame, a.interaction, None)
    };
    let material = Signal::derive(move || {
        a.game.with(|g| {
            let Some(r) = g else {
                return Material::default();
            };
            let i = a.cursor.get();
            r.frames.get(i).map_or_else(Material::default, |f| {
                Material::new(
                    &f.position,
                    r.frames.iter().take(i + 1).filter_map(|f| f.transition),
                )
            })
        })
    });
    let clock = Signal::derive(move || a.game.with(|r| r.as_ref()?.clock(a.clock.get())));
    let player = move |color| {
        let (name, label) = a.game.with(|g| {
            if let Some(r) = g {
                let m = &r.snapshot.settings;
                let p = if color == Color::White {
                    &m.white
                } else {
                    &m.black
                };
                (p.handle.clone(), rated(m.mode != MatchMode::Casual))
            } else if color == a.side.get() {
                (
                    if a.identity.get().is_empty() {
                        t("You", "Bạn").into()
                    } else {
                        a.identity.get()
                    },
                    t("Online play", "Chơi trực tuyến"),
                )
            } else {
                (t("Opponent", "Đối thủ").into(), t("Human", "Người chơi"))
            }
        });
        let player = Player {
            name,
            rating_label: label,
            avatar: None,
            open: None,
            clock_id: if color == a.side.get() {
                "player-clock"
            } else {
                "opponent-clock"
            },
        };
        board::strip(color, player, material, clock)
    };
    view! {
        <div class="board-column">
            {move||player(!facing.get())}
            {board::interactive_board(frame,facing,controls)}
            {move||player(facing.get())}
        </div>
    }
}

fn actions(a: Online, r: &Record) -> impl IntoView + use<> {
    let snap = &r.snapshot;
    let phase = snap.state;
    let me = a.side.get_untracked();
    let ready = if me == Color::White {
        snap.white_ready
    } else {
        snap.black_ready
    };
    let turn = snap.clock.active_side == Some(me.into());
    let offer = snap.draw_offer_id.clone();
    let locked = move || !a.live.get() || a.pending.get().is_some();
    let count = snap.moves.len();
    let confirm = RwSignal::new(false);
    let heading = match phase {
        Phase::Waiting | Phase::Ready if ready => t("Waiting for opponent", "Đang chờ đối thủ"),
        Phase::Waiting | Phase::Ready => t("Match found", "Đã tìm thấy đối thủ"),
        Phase::Playing if turn => t("Your move", "Đến lượt bạn"),
        Phase::Playing => t("Opponent’s move", "Đến lượt đối thủ"),
        Phase::Finished => t("Game complete", "Ván đấu kết thúc"),
    };
    view! {
        <h2 id="phase" data-ply=count data-cursor=move || a.cursor.get() data-side=format!("{me:?}")>{heading}</h2>
        <p class="game-meta">{display_language().variant(snap.settings.variant)}" · "{time(r.preset)}" · "{rated(snap.settings.mode!=MatchMode::Casual)}</p>
        {(phase!=Phase::Finished).then(||view!{
            <div role="status" id="online-state" data-live=move||a.live.get().to_string()>{move||if a.pending.get().is_some(){t("Awaiting confirmation…","Đang chờ xác nhận…")}else if a.live.get(){t("Connected","Đã kết nối")}else{t("Synchronizing…","Đang đồng bộ…")}}</div>
        })}
        {match phase{
            Phase::Waiting|Phase::Ready=>view!{
                <p>{t("Both players must accept within 60 seconds.","Hai người chơi cần xác nhận trong 60 giây.")}</p>
                {(!ready).then(||view!{<button class="btn-primary" id="ready" disabled=locked on:click=move |_|a.send("ready",json!({}))>{t("Accept","Chấp nhận")}</button>})}
                <button id="abort" class="btn-secondary" disabled=locked on:click=move |_|a.send("abort",json!({}))>{t("Abort game","Hủy ván")}</button>
            }.into_any(),
            Phase::Playing=>view!{
                <div class="game-actions-bar">
                    {if let Some(id)=offer{
                        if turn{view!{<span>{t("Draw offered","Đã đề nghị hòa")}</span>}.into_any()}else{view!{<button class="btn-primary" id="accept-draw" disabled=locked on:click=move |_|a.send("accept_draw",json!({"offer_id":id}))>{t("Accept draw","Đồng ý hòa")}</button>}.into_any()}
                    }else{view!{<button id="offer" class="btn-secondary" disabled=move||!turn||locked() on:click=move |_|a.send("offer_draw",json!({}))>{t("Offer draw","Đề nghị hòa")}</button>}.into_any()}}
                    <button class="btn-ghost" id="resign" disabled=locked on:click=move |_|confirm.set(true)>{t("Resign","Đầu hàng")}</button>
                </div>
                {move||confirm.get().then(||view!{
                    <div class="confirm-bar"><button class="btn-danger" id="confirm-resign" disabled=locked on:click=move |_|a.send("resign",json!({}))>{t("Confirm resignation","Xác nhận đầu hàng")}</button>
                    <button class="btn-ghost" on:click=move |_|confirm.set(false)>{t("Cancel","Hủy")}</button></div>
                })}
                <button class="btn-ghost btn-sm" disabled=move||!turn||locked() on:click=move |_|a.send("claim_draw",json!({"proposed_uci":null}))>{t("Claim draw by rule","Yêu cầu hòa theo luật")}</button>
            }.into_any(),
            Phase::Finished=>snap.terminal.as_ref().map(|f|{
                let result=match f.result{
                    Outcome::WhiteWin=>t("White wins","Trắng thắng"),
                    Outcome::BlackWin=>t("Black wins","Đen thắng"),
                    Outcome::Draw=>t("Draw","Hòa"),
                    Outcome::Aborted=>t("Game aborted · No Elo","Ván bị hủy · Không tính Elo"),
                    Outcome::Unresolved=>t("Unresolved","Chưa phân định"),
                };
                view!{
                    <div class="game-result"><div class="result-headline"><strong id="result">{result}</strong>
                    <span>{match f.termination.as_str(){
                        "checkmate"=>t("Checkmate","Chiếu hết"),
                        "resignation"=>t("Resignation","Đầu hàng"),
                        "timeout"=>t("Time expired","Hết giờ"),
                        "agreed_draw"=>t("Draw by agreement","Hòa theo thỏa thuận"),
                        "stalemate"=>t("Stalemate","Hết nước đi"),
                        "aborted"=>t("Cancelled or clock continuity lost","Đã hủy hoặc mất đồng bộ đồng hồ"),
                        "threefold_repetition"|"fivefold_repetition"=>t("Repeated position","Lặp lại thế cờ"),
                        "fifty_move"|"seventy_five_move"=>t("Move limit","Giới hạn nước đi"),
                        "dead_position"=>t("Dead position","Thế cờ chết"),
                        _=>t("Awaiting adjudication","Chờ phân xử")
                    }}</span></div>
                    <p id="rating">{r.result.clone().unwrap_or_else(||if f.rating_status==RatingStatus::Rated{t("Receipt unverified · Reload to retry","Chưa xác minh biên nhận · Tải lại để thử lại").into()}else{rated(false).into()})}</p>
                    <button class="btn-primary" id="again" on:click=move |_|{
                        a.screen.set(Screen::Setup);a.game.set(None);a.cursor.set(0);a.message.set("");a.interaction.set(BoardInteraction::default());
                    }>{t("New game","Ván mới")}</button></div>
                }
            }).into_any()
        }}
        <div class="online-moves" role="group" aria-label=t("Moves","Nước đi")>
            {snap.moves.iter().enumerate().map(|(index,m)|{
                let label=if index%2==0{format!("{}. {}",index/2+1,m.san)}else{m.san.clone()};
                view!{<button class="btn-ghost btn-sm" disabled=phase!=Phase::Finished aria-pressed=move||(a.cursor.get()==index+1).to_string() on:click=move |_|a.cursor.set(index+1)>{label}</button>}
            }).collect_view()}
        </div>
        {(phase==Phase::Finished&&count>0).then(||view!{
            <div class="online-pair replay-controls">
                <button class="btn-secondary" id="replay-previous" disabled={move || a.cursor.get() == 0} on:click=move |_|a.cursor.update(|p|*p=p.saturating_sub(1))>{t("Previous","Trước")}</button>
                <button class="btn-secondary" id="replay-next" disabled={move || a.cursor.get() >= count} on:click=move |_|a.cursor.update(|p|*p=(*p+1).min(count))>{t("Next","Tiếp")}</button>
            </div>
        })}
    }
}
