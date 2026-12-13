//! Browser transport and bounded priority scheduler. Only the worker searches.

use std::{cell::RefCell, rc::Rc, time::Duration};

use chess_core::{
    Position,
    review_data::{self, browser_job},
    worker::{self, Body, Cancel, Identity, Message, Outcome, Profile, Progress, SearchResult},
};
use js_sys::JsString;
use leptos::{
    leptos_dom::helpers::set_interval_with_handle, prelude::on_cleanup, task::spawn_local,
};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Event, MessageEvent, Performance, Worker, WorkerOptions, WorkerType};

const STARTUP_MS: u64 = 2500;

pub(crate) type Handle = Rc<RefCell<Client>>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Priority {
    Play,
    Review,
}

pub(crate) enum Notice {
    Ready(f64),
    Started(Priority, Progress),
    Finished(Priority, SearchResult),
    Practice(String, worker::BotResponse),
    Cancelled,
    Failed(&'static str),
}

struct Job {
    priority: Priority,
    root: Position,
    identity: Identity,
    request: worker::Search,
    hard_deadline: u64,
    bot: Option<worker::BotOptions>,
    decision: Option<worker::BotResponse>,
    sent: bool,
    progress: Progress,
}

impl Job {
    fn same_position(&self, next: &Self) -> bool {
        self.identity.game_id == next.identity.game_id
            && self.identity.position_key == next.identity.position_key
    }
}

#[derive(PartialEq, Eq)]
enum Stage {
    Loading,
    Handshake,
    Ready,
}

struct Link {
    worker: Worker,
    stage: Stage,
    serial: u64,
    started: f64,
    _message: Closure<dyn FnMut(MessageEvent)>,
    _error: Closure<dyn FnMut(Event)>,
}

impl Drop for Link {
    fn drop(&mut self) {
        self.worker.set_onmessage(None);
        self.worker.set_onmessageerror(None);
        self.worker.set_onerror(None);
        self.worker.terminate();
    }
}

type ReviewReply = Box<dyn FnOnce(Option<review_data::Checkpoint>)>;

pub(crate) struct Client {
    post_game: Option<(u64, u64, ReviewReply)>,
    clock: Performance,
    notify: Box<dyn Fn(Notice)>,
    link: Option<Link>,
    link_serial: u64,
    generation: u64,
    active: Option<Job>,
    play: Option<Job>,
    review: Option<Job>,
}

impl Client {
    pub fn mount(clock: Performance, notify: impl Fn(Notice) + 'static) -> Option<Handle> {
        let handle = Rc::new(RefCell::new(Self {
            post_game: None,
            clock,
            notify: Box::new(notify),
            link: None,
            link_serial: 0,
            generation: 0,
            active: None,
            play: None,
            review: None,
        }));
        let weak = Rc::downgrade(&handle);
        let timer = set_interval_with_handle(
            move || {
                if let Some(handle) = weak.upgrade() {
                    Self::tick(&handle);
                }
            },
            Duration::from_millis(20),
        )
        .ok()?;
        on_cleanup(move || timer.clear());
        Self::connect(&handle);
        Some(handle)
    }

    fn now(&self) -> u64 {
        (self.clock.time_origin() + self.clock.now()) as u64
    }

    pub fn enqueue(
        handle: &Handle,
        priority: Priority,
        game_id: String,
        root: Position,
        mut request: worker::Search,
        mut bot: Option<worker::BotOptions>,
    ) {
        {
            let mut client = handle.borrow_mut();
            if client.generation == worker::SAFE_INTEGER {
                (client.notify)(Notice::Failed("Request sequence exhausted"));
                return;
            }
            client.generation += 1;
            let generation = client.generation;
            let now = client.now();
            if let Some(options) = &mut bot
                && options.turn_started_ms == 0
            {
                options.turn_started_ms = now;
            }
            let hard_deadline = request
                .budget
                .deadline_ms
                .unwrap_or(u64::MAX)
                .min(now.saturating_add(worker::JOB_LIMIT_MS))
                .min(
                    bot.and_then(|options| options.flag_at_ms)
                        .unwrap_or(u64::MAX),
                );
            request.budget.deadline_ms = Some(hard_deadline);
            let job = Job {
                priority,
                identity: Identity {
                    request_id: generation.to_string(),
                    game_id,
                    generation,
                    position_key: request.position_key(),
                },
                request,
                root,
                hard_deadline,
                bot,
                decision: None,
                sent: false,
                progress: Progress::default(),
            };
            if client.active.as_ref().is_some_and(|active| {
                (active.priority == Priority::Review && priority == Priority::Play)
                    || (active.priority == priority && active.same_position(&job))
            }) {
                client.abort_active();
                (client.notify)(Notice::Cancelled);
            }
            match priority {
                Priority::Play => client.play = Some(job),
                Priority::Review => client.review = Some(job),
            }
        }
        Self::advance(handle);
    }

    pub fn review_ply(
        handle: &Handle,
        mut request: browser_job::Request,
        callback: impl FnOnce(Option<review_data::Checkpoint>) + 'static,
    ) -> bool {
        Self::connect(handle);
        let mut client = handle.borrow_mut();
        let Some(link) = client
            .link
            .as_ref()
            .filter(|link| link.stage == Stage::Ready)
        else {
            return false;
        };
        if client.post_game.is_some()
            || client.active.is_some()
            || client.generation == worker::SAFE_INTEGER
        {
            return false;
        }
        request.sequence = client.generation + 1;
        let Some(frame) = browser_job::encode(&request) else {
            return false;
        };
        if link
            .worker
            .post_message(&JsValue::from_str(&frame))
            .is_err()
        {
            return false;
        }
        client.generation = request.sequence;
        let deadline = client
            .now()
            .saturating_add(request.profile.limits().wall_ms + 10_000);
        client.post_game = Some((request.sequence, deadline, Box::new(callback)));
        true
    }

    pub fn stop(handle: &Handle) {
        let had_active = {
            let mut client = handle.borrow_mut();
            client.play = None;
            client.review = None;
            let had_active = client.abort_active();
            (client.notify)(Notice::Cancelled);
            had_active
        };
        if had_active {
            Self::connect(handle);
        }
    }

    fn abort_active(&mut self) -> bool {
        let Some(job) = self.active.take() else {
            return false;
        };
        if let Some(link) = self.link.take()
            && job.sent
            && let Ok(cancel) = Message::new(job.identity, Body::Cancel(Cancel {})).encode()
        {
            let _ = link.worker.post_message(&JsValue::from_str(&cancel));
        }
        true
    }

    fn connect(handle: &Handle) {
        let mut client = handle.borrow_mut();
        if client.link.is_some() {
            return;
        }
        let options = WorkerOptions::new();
        options.set_type(WorkerType::Module);
        let loader = leptos::prelude::document()
            .get_element_by_id("offline-preview")
            .and_then(|meta| meta.get_attribute("content"))
            .unwrap_or_else(|| "/compat-worker_loader.js".into());
        let Ok(worker) = Worker::new_with_options(&loader, &options) else {
            client.fail_link("Worker unavailable");
            return;
        };
        client.link_serial += 1;
        let serial = client.link_serial;
        let weak = Rc::downgrade(handle);
        let message = Closure::new(move |event: MessageEvent| {
            let weak = weak.clone();
            spawn_local(async move {
                if let Some(handle) = weak.upgrade() {
                    Self::receive(&handle, serial, event.data());
                }
            });
        });
        let weak = Rc::downgrade(handle);
        let error = Closure::new(move |_: Event| {
            let weak = weak.clone();
            spawn_local(async move {
                if let Some(handle) = weak.upgrade() {
                    let mut client = handle.borrow_mut();
                    if client
                        .link
                        .as_ref()
                        .is_some_and(|link| link.serial == serial)
                    {
                        client.fail_link("Worker failed");
                    }
                }
            });
        });
        worker.set_onmessage(Some(message.as_ref().unchecked_ref()));
        worker.set_onerror(Some(error.as_ref().unchecked_ref()));
        worker.set_onmessageerror(Some(error.as_ref().unchecked_ref()));
        let started = client.clock.now();
        client.link = Some(Link {
            worker,
            stage: Stage::Loading,
            serial,
            started,
            _message: message,
            _error: error,
        });
    }

    fn fail_link(&mut self, reason: &'static str) {
        self.link = None;
        self.active = None;
        self.play = None;
        self.review = None;
        if let Some((_, _, callback)) = self.post_game.take() {
            callback(None);
        }
        (self.notify)(Notice::Failed(reason));
    }

    fn receive(handle: &Handle, serial: u64, data: JsValue) {
        let Ok(value) = data.dyn_into::<JsString>() else {
            return;
        };
        if value.length() as usize > browser_job::MAX_BYTES {
            return;
        }
        let Some(text) = value.as_string() else {
            return;
        };
        if let Some(reply) = browser_job::decode::<browser_job::Reply>(&text) {
            let callback = {
                let mut client = handle.borrow_mut();
                if client
                    .link
                    .as_ref()
                    .is_some_and(|link| link.serial == serial)
                    && client
                        .post_game
                        .as_ref()
                        .is_some_and(|(sequence, _, _)| *sequence == reply.sequence)
                {
                    client.post_game.take().map(|(_, _, callback)| callback)
                } else {
                    None
                }
            };
            if let Some(callback) = callback {
                callback(reply.checkpoint);
                Self::advance(handle);
            }
            return;
        }
        if text.len() > worker::MESSAGE_BYTES {
            return;
        }
        {
            let mut client = handle.borrow_mut();
            let Some(link) = client.link.as_mut().filter(|link| link.serial == serial) else {
                return;
            };
            match link.stage {
                Stage::Loading if text == worker::LOADED => {
                    if link
                        .worker
                        .post_message(&JsValue::from_str(worker::HELLO))
                        .is_ok()
                    {
                        link.stage = Stage::Handshake;
                    } else {
                        client.fail_link("Worker handshake failed");
                    }
                    return;
                }
                Stage::Handshake if text == worker::ready_frame() => {
                    let started = link.started;
                    link.stage = Stage::Ready;
                    (client.notify)(Notice::Ready(client.clock.now() - started));
                }
                Stage::Ready => {
                    let Ok(message) = Message::decode(&text) else {
                        return;
                    };
                    let now = client.now();
                    let Some(job) = client.active.as_mut().filter(|job| {
                        job.sent && message.identity == job.identity && now < job.hard_deadline
                    }) else {
                        return;
                    };
                    let priority = job.priority;
                    match message.body {
                        Body::Progress(progress)
                            if progress.within(job.request.budget)
                                && progress.nodes >= job.progress.nodes
                                && progress.completed_depth >= job.progress.completed_depth =>
                        {
                            job.progress = progress;
                            (client.notify)(Notice::Started(priority, progress));
                            return;
                        }
                        Body::Result(result)
                            if job.bot.is_none()
                                && result.runtime_profile == Profile::Compat
                                && result.engine_version == worker::ENGINE_VERSION
                                && result.eval_version == worker::EVAL_VERSION
                                && result.asset_version == worker::NO_ASSET
                                && result.outcome != Outcome::Cancelled
                                && result.nodes >= job.progress.nodes
                                && result.completed_depth >= job.progress.completed_depth
                                && result.valid_for(&job.root, job.request.budget) =>
                        {
                            client.active = None;
                            (client.notify)(Notice::Finished(priority, result));
                        }
                        Body::BotDecision(decision)
                            if job.bot.is_some_and(|options| {
                                decision.play_at_ms >= options.turn_started_ms
                            }) && job.decision.is_none()
                                && decision.nodes >= job.progress.nodes
                                && decision.completed_depth >= job.progress.completed_depth
                                && decision.valid_for(
                                    &job.root,
                                    job.request.budget,
                                    job.hard_deadline,
                                ) =>
                        {
                            job.hard_deadline = decision.deadline_ms;
                            job.decision = Some(decision);
                        }
                        Body::Error(_) => {
                            client.active = None;
                            (client.notify)(Notice::Failed("Search rejected"));
                        }
                        _ => return,
                    }
                }
                _ => {
                    client.fail_link("Worker handshake mismatch");
                    return;
                }
            }
        }
        Self::advance(handle);
    }

    fn advance(handle: &Handle) {
        {
            let mut client = handle.borrow_mut();
            if client.active.is_none() {
                client.active = client.play.take().or_else(|| client.review.take());
            }
            if client.active.is_none() {
                return;
            }
        }
        Self::connect(handle);
        let mut client = handle.borrow_mut();
        let now = client.now();
        let Some(link) = client
            .link
            .as_ref()
            .filter(|link| link.stage == Stage::Ready)
        else {
            return;
        };
        let worker = link.worker.clone();
        let Some(job) = client
            .active
            .as_mut()
            .filter(|job| !job.sent && now < job.hard_deadline)
        else {
            return;
        };
        // Move the request onto the wire without retaining a second history.
        let message = encode_search(job);
        match message.and_then(|wire| worker.post_message(&JsValue::from_str(&wire)).ok()) {
            Some(()) => job.sent = true,
            None => client.fail_link("Could not dispatch search"),
        }
    }

    fn tick(handle: &Handle) {
        let timeout = {
            let mut client = handle.borrow_mut();
            if client
                .post_game
                .as_ref()
                .is_some_and(|(_, deadline, _)| client.now() >= *deadline)
            {
                client.post_game.take().map(|(_, _, callback)| callback)
            } else {
                None
            }
        };
        if let Some(callback) = timeout {
            callback(None);
        }
        {
            let mut client = handle.borrow_mut();
            if client.link.as_ref().is_some_and(|link| {
                link.stage != Stage::Ready && client.clock.now() - link.started >= STARTUP_MS as f64
            }) {
                client.fail_link("Worker startup timed out");
                return;
            }
            let now = client.now();
            let Some(job) = client.active.as_mut() else {
                return;
            };
            if now >= job.hard_deadline {
                client.abort_active();
                (client.notify)(Notice::Failed("Search timed out"));
            } else if job
                .decision
                .as_ref()
                .is_some_and(|decision| now >= decision.play_at_ms)
                && let Some(decision) = job.decision.take()
            {
                let game_id = std::mem::take(&mut job.identity.game_id);
                client.active = None;
                (client.notify)(Notice::Practice(game_id, decision));
            } else {
                return;
            }
        }
        Self::advance(handle);
    }
}

fn encode_search(job: &mut Job) -> Option<String> {
    let request = worker::Search {
        variant: job.request.variant,
        initial_fen: std::mem::take(&mut job.request.initial_fen),
        history: std::mem::take(&mut job.request.history),
        budget: job.request.budget,
    };
    let body = match job.bot {
        Some(options) => Body::BotTurn(worker::BotRequest {
            search: request,
            options,
        }),
        None => Body::Search(request),
    };
    Message::new(job.identity.clone(), body).encode().ok()
}
