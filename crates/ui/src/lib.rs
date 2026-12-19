//! Native Chuma interface, compiled to WebAssembly.
mod activity;
mod bridge;
mod dialogs;
mod home;
mod releases;
mod routes;
mod settings;
mod sources;
mod widgets;

use chuma_model::*;
use gloo_events::EventListener;
use gloo_timers::callback::{Interval, Timeout};
use std::collections::{HashSet, VecDeque};
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::spawn_local;
use web_sys::Event;
use widgets::*;
use yew::prelude::*;

#[wasm_bindgen(start)]
pub fn init() {
    console_error_panic_hook::set_once();
    yew::Renderer::<App>::with_root(doc().get_element_by_id("root").unwrap()).render();
}

type Ctx = Context<App>;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum Page {
    #[default]
    Home,
    Routes,
    Traffic,
    Journal,
    Settings,
}
impl Page {
    const NAV: [Self; 5] = [
        Self::Home,
        Self::Routes,
        Self::Traffic,
        Self::Journal,
        Self::Settings,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Home => "Подключение",
            Self::Routes => "Маршруты",
            Self::Traffic => "Трафик",
            Self::Journal => "Журнал",
            Self::Settings => "Настройки",
        }
    }
    fn slug(self) -> &'static str {
        match self {
            Self::Home => "connect",
            Self::Routes => "routes",
            Self::Traffic => "traffic",
            Self::Journal => "journal",
            Self::Settings => "settings",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Home => "power",
            Self::Routes => "route",
            Self::Traffic => "activity",
            Self::Journal => "square-terminal",
            Self::Settings => "settings",
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
enum Dialog {
    #[default]
    None,
    Import,
    Sources,
    Preview,
    Server(String),
    Export(String, ExportKind),
    Rename(String),
    EditSource(String),
    DeleteSource(String),
    DeleteServers(Vec<String>),
    Test(Vec<String>),
    Rule(Option<usize>),
    RouteProfiles,
    AddRoute,
    DeleteRoute,
    RouteJson,
    Backup(bool),
    ConfirmRestore,
    Release,
}
#[derive(Clone, Copy)]
enum Choice {
    Theme(Theme),
    Route(Policy),
}
#[derive(Clone)]
enum After {
    Picked(Choice),
    Stay,
    Close,
    Preview,
    QuickImport,
    Imported,
    ServerText(String, ExportKind),
    Backup,
    Settings,
    Routes,
    Updated,
    TunCheck(Box<Settings>),
    Rule(Option<usize>),
    Test,
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Sort {
    #[default]
    Original,
    Name,
    Latency,
    Speed,
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    General,
    Network,
    More,
}
#[derive(Default)]
struct Form {
    import: Import,
    preview: Option<Preview>,
    name: String,
    body: String,
    agent: String,
    hours: u16,
    password: String,
    backup: String,
    backup_name: String,
    show: bool,
    rule: Option<Rule>,
    apps: routes::Apps,
    manual: bool,
    method: String,
    hostname: String,
    port: String,
    user: String,
    credential: String,
    tls: bool,
    sni: String,
    transport: String,
    endpoint_path: String,
    host_header: String,
    reality: bool,
    public_key: String,
    short_id: String,
    vision: bool,
}
struct Toast {
    text: String,
    error: bool,
    _timeout: Timeout,
}
#[derive(Default)]
struct App {
    data: Snapshot,
    table: std::cell::RefCell<Option<home::Table>>,
    live: Live,
    history: VecDeque<(u64, u64, u64)>,
    ready: bool,
    polling: bool,
    stale_poll: bool,
    next_pick: Option<Choice>,
    page: Page,
    backwards: bool,
    dialog: Dialog,
    form: Form,
    dialog_ref: NodeRef,
    modal_changed: bool,
    focus_back: Option<web_sys::HtmlElement>,
    focus_return: bool,
    notice: Option<Toast>,
    error: String,
    pending: bool,
    clipboard_pending: bool,
    updating: bool,
    search: String,
    group: String,
    favorites: bool,
    sort: Sort,
    reverse: bool,
    checked: HashSet<String>,
    limit: usize,
    link: String,
    log_filter: String,
    log_level: String,
    settings: Settings,
    tab: Tab,
    port: String,
    mtu: String,
    tun_check: Option<(Settings, String)>,
    routing: Routing,
    route_dirty: bool,
    releases: releases::Releases,
    _update_timer: Option<Interval>,
    _first_check: Option<Timeout>,
    _interval: Option<Interval>,
    _listeners: Vec<EventListener>,
    drag: bool,
}
enum Msg {
    Edit(Box<dyn FnOnce(&mut App)>),
    Go(Page),
    Open(Dialog),
    Close,
    Poll,
    State(Result<Reply, String>),
    Send(Request, After),
    Response(After, Result<Reply, String>),
    ImportData(Result<String, String>),
    Clipboard(Result<String, String>),
    File(web_sys::File, bool),
    FileChosen(String, String),
    Copy(String),
    Paste,
    Toast(String, bool),
    ClearToast,
    FocusSearch,
    KeyConnect,
    LoadApps(bool),
    SetRuleKind(RuleKind),
    Pick(Choice),
    Release(releases::Action),
    ApplyRoutes,
}
impl App {
    fn notify(&mut self, ctx: &Ctx, text: String, error: bool) {
        if text.is_empty() {
            return;
        }
        let link = ctx.link().clone();
        self.notice = Some(Toast {
            text,
            error,
            _timeout: Timeout::new(if error { 6500 } else { 3100 }, move || {
                link.send_message(Msg::ClearToast)
            }),
        });
    }
    fn failure(&mut self, ctx: &Ctx, text: String) {
        if self.dialog != Dialog::None {
            self.error = text
        } else {
            self.notify(ctx, text, true)
        }
    }
    fn go(&mut self, page: Page) {
        if self.page != page && self.notice.as_ref().is_some_and(|notice| !notice.error) {
            self.notice = None;
        }
        self.backwards = page < self.page;
        self.page = page;
        if page == Page::Settings {
            self.settings = self.data.settings.clone();
            self.port = self.settings.port.to_string();
            self.mtu = self.settings.mtu.to_string();
            self.tun_check = None;
        }
        if page == Page::Routes && !self.route_dirty {
            self.routing = self.data.routing.clone()
        }
        if let Some(view) = element("workspace") {
            view.set_scroll_top(0)
        }
    }
    fn open(&mut self, d: Dialog) {
        if self.dialog == Dialog::None {
            self.focus_back = doc().active_element().and_then(|e| e.dyn_into().ok());
        }
        self.error.clear();
        self.modal_changed = true;
        match &d {
            Dialog::Import => {
                self.form = Form {
                    import: Import {
                        content: self.link.clone(),
                        remote: !looks_like_profile(&self.link),
                        refresh_hours: 0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
            }
            Dialog::Rename(id) => {
                self.form.name = self
                    .data
                    .server(id)
                    .map(|p| p.name.clone())
                    .unwrap_or_default()
            }
            Dialog::EditSource(id) => {
                if let Some(source) = self.data.source(id) {
                    self.form.name = source.name.clone();
                    self.form.agent = source.agent.clone();
                    self.form.hours = source.refresh_hours;
                }
            }
            Dialog::Rule(i) => {
                self.form.rule = self.routing.active().map(|route| {
                    i.and_then(|index| route.rules.get(index).cloned())
                        .unwrap_or_else(|| route.new_exception(RuleKind::Suffix))
                });
            }
            Dialog::AddRoute => self.form.name.clear(),
            Dialog::RouteJson => {
                self.form.body = serde_json::to_string_pretty(&self.routing).unwrap_or_default()
            }
            Dialog::Backup(_) => self.form = Form::default(),
            Dialog::Export(..) => self.form.show = false,
            _ => {}
        }
        self.dialog = d;
    }
    fn close(&mut self) {
        if let Some(p) = self.form.preview.take() {
            spawn_local(async move {
                let _ = bridge::call(Request::Discard { ticket: p.ticket }).await;
            });
        }
        if let Some(d) = self.dialog_ref.cast::<web_sys::HtmlDialogElement>() {
            d.close()
        }
        self.dialog = Dialog::None;
        self.error.clear();
        self.form = Form::default();
        self.focus_return = true;
    }
    fn response(&mut self, ctx: &Ctx, after: After, result: Result<Reply, String>) {
        if matches!(after, After::Updated) {
            self.updating = false
        } else {
            self.pending = false;
            if let Some(choice) = self.next_pick.take() {
                ctx.link().send_message(Msg::Pick(choice));
            }
        }
        let reply = match result {
            Ok(r) => r,
            Err(e) => {
                if matches!(after, After::QuickImport | After::Imported) {
                    self.clipboard_pending = false;
                    if self.dialog == Dialog::None {
                        self.form.import.content.clear();
                    }
                }
                self.failure(ctx, e);
                ctx.link().send_message(Msg::Poll);
                return;
            }
        };
        match (after, reply) {
            (After::Picked(choice), Reply::Done(_)) => {
                // A poll already in flight can refer to the previous selection.
                self.stale_poll = self.polling;
                match choice {
                    Choice::Theme(theme) => {
                        self.data.settings.theme = theme;
                        self.settings.theme = theme;
                    }
                    Choice::Route(policy) => {
                        if let Some(active) = self.data.routing.active_mut() {
                            active.select_default(policy);
                        }
                        if let Some(active) = self.routing.active_mut() {
                            active.select_default(policy);
                        }
                    }
                }
            }
            (After::TunCheck(options), Reply::Text(text)) => {
                self.tun_check = Some((*options, text));
            }
            (After::Rule(i), Reply::Rule(rule)) => {
                self.route_edit(move |route| {
                    if let Some(i) = i
                        && i < route.rules.len()
                    {
                        route.rules[i] = rule
                    } else {
                        route.rules.push(rule)
                    }
                });
                self.close();
            }
            // A deliberate Add action still uses the engine's validation ticket.
            // Commit it immediately only for a complete, warning-free import.
            (After::QuickImport, Reply::Preview(p)) if p.skipped == 0 && p.warnings.is_empty() => {
                ctx.link().send_message(Msg::Send(
                    Request::Commit {
                        ticket: p.ticket,
                        name: p.name,
                    },
                    After::Imported,
                ));
                return;
            }
            (After::QuickImport | After::Preview, Reply::Preview(p)) => {
                self.clipboard_pending = false;
                self.form.name = p.name.clone();
                self.form.preview = Some(p);
                self.open(Dialog::Preview)
            }
            (After::ServerText(id, kind), Reply::Text(s)) => {
                self.form.body = s;
                self.open(Dialog::Export(id, kind))
            }
            (After::Backup, Reply::Text(s)) => {
                self.close();
                let link = ctx.link().clone();
                spawn_local(async move {
                    match bridge::save(s).await {
                        Ok(v) => link.send_message(Msg::Toast(v, false)),
                        Err(e) => link.send_message(Msg::Toast(e, true)),
                    }
                })
            }
            (after, Reply::Done(msg)) => {
                if matches!(after, After::Imported) && self.dialog == Dialog::ConfirmRestore {
                    self.route_dirty = false;
                }
                if matches!(after, After::Close | After::Imported | After::Test) {
                    self.close()
                }
                if matches!(after, After::Imported) {
                    self.clipboard_pending = false;
                    self.link.clear();
                    self.reset_filters();
                    self.go(Page::Home);
                }
                if matches!(after, After::Routes) {
                    self.route_dirty = false;
                }
                if matches!(after, After::Settings) {
                    self.settings.port = self.port.parse().unwrap_or(self.settings.port);
                    self.settings.mtu = self.mtu.parse().unwrap_or(self.settings.mtu);
                    self.notify(ctx, "Настройки сохранены.".into(), false)
                }
                if matches!(after, After::Test) {
                    self.checked.clear()
                }
                if matches!(after, After::Updated) && self.dialog == Dialog::Sources {
                    self.form.body = msg;
                } else {
                    self.notify(ctx, msg, false);
                }
            }
            _ => {}
        }
        ctx.link().send_message(Msg::Poll);
    }
    fn reset_filters(&mut self) {
        self.search.clear();
        self.group.clear();
        self.favorites = false;
        self.checked.clear();
        self.limit = 125;
    }
    fn primary(&self) -> Option<&Server> {
        self.live
            .server
            .as_deref()
            .and_then(|id| self.data.server(id))
            .or_else(|| self.data.selected_server())
    }
    fn connection_cmd(&self) -> Option<Request> {
        if self.live.busy() {
            return None;
        }
        if self.live.running() {
            Some(Request::Disconnect)
        } else {
            Some(Request::Connect {
                id: self.data.selected.clone()?,
            })
        }
    }
    fn theme(&self) -> &'static str {
        match self.data.settings.theme {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::Wine => "wine",
            Theme::Auto => "auto",
        }
    }
}

fn listen_keys(ctx: &Ctx) -> Vec<EventListener> {
    let link = ctx.link().clone();
    let key = EventListener::new_with_options(
        &win(),
        "keydown",
        gloo_events::EventListenerOptions::enable_prevent_default(),
        move |event| {
            let Some(e) = event.dyn_ref::<KeyboardEvent>() else {
                return;
            };
            if doc()
                .query_selector("dialog[open]")
                .ok()
                .flatten()
                .is_some()
            {
                return;
            }
            let tag = doc()
                .active_element()
                .map(|el| el.tag_name())
                .unwrap_or_default();
            if e.is_composing() || e.repeat() || e.alt_key() || e.shift_key() {
                return;
            }
            let ctrl = e.ctrl_key() || e.meta_key();
            // Physical codes keep shortcuts available in Cyrillic layouts.
            let msg = match e.code().as_str() {
                "KeyF" if ctrl => Msg::FocusSearch,
                "KeyI" if ctrl => Msg::Open(Dialog::Import),
                "Comma" if ctrl => Msg::Go(Page::Settings),
                "KeyU" if ctrl => Msg::Send(Request::Update { source: None }, After::Updated),
                "Enter" | "NumpadEnter" if ctrl => Msg::KeyConnect,
                "Escape" if tag == "INPUT" => edit(|a| {
                    a.search.clear();
                    a.checked.clear();
                }),
                _ => return,
            };
            e.prevent_default();
            link.send_message(msg)
        },
    );
    let link = ctx.link().clone();
    let paste = EventListener::new_with_options(
        &win(),
        "paste",
        gloo_events::EventListenerOptions::enable_prevent_default(),
        move |event| {
            // An HTML text input joins pasted lines without a separator. Hand
            // multiline profiles to the editor before the browser drops them.
            if let Some(active) = doc().active_element()
                && matches!(active.id().as_str(), "quick-url" | "subscription-url")
                && let Some(data) = event
                    .dyn_ref::<web_sys::ClipboardEvent>()
                    .and_then(|e| e.clipboard_data())
                && let Ok(raw) = data.get_data("text/plain")
                && import_text(&raw).contains(['\r', '\n'])
            {
                event.prevent_default();
                link.send_message(Msg::ImportData(Ok(raw)));
                return;
            }
            if doc()
                .query_selector("dialog[open]")
                .ok()
                .flatten()
                .is_some()
                || doc()
                    .active_element()
                    .is_some_and(|el| matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA"))
            {
                return;
            }
            if let Some(e) = event.dyn_ref::<web_sys::ClipboardEvent>()
                && let Some(data) = e.clipboard_data()
            {
                if let Some(file) = data.files().and_then(|f| f.item(0)) {
                    e.prevent_default();
                    link.send_message(Msg::File(file, false));
                } else if let Ok(raw) = data.get_data("text/plain")
                    && !raw.is_empty()
                {
                    e.prevent_default();
                    link.send_message(Msg::Clipboard(Ok(raw)))
                }
            }
        },
    );
    let link = ctx.link().clone();
    let visibility = EventListener::new(&doc(), "visibilitychange", move |_| {
        if !doc().hidden() {
            link.send_message(Msg::Poll)
        }
    });
    vec![key, paste, visibility]
}

impl Component for App {
    type Message = Msg;
    type Properties = ();
    fn create(ctx: &Ctx) -> Self {
        let link = ctx.link().clone();
        link.send_message(Msg::Poll);
        let startup = link.clone();
        let periodic = link.clone();
        Self {
            _first_check: Some(Timeout::new(7000, move || {
                startup.send_message(Msg::Release(releases::Action::Check(false)))
            })),
            _update_timer: Some(Interval::new(4 * 60 * 60 * 1000, move || {
                periodic.send_message(Msg::Release(releases::Action::Check(false)))
            })),
            limit: 125,
            _interval: Some(Interval::new(1000, move || link.send_message(Msg::Poll))),
            _listeners: listen_keys(ctx),
            ..Default::default()
        }
    }
    fn update(&mut self, ctx: &Ctx, msg: Msg) -> bool {
        let link = ctx.link().clone();
        match msg {
            Msg::Edit(f) => f(self),
            Msg::Release(action) => return self.release_action(ctx, action),
            Msg::LoadApps(browse) => self.load_apps(ctx, browse),
            Msg::Pick(choice) => {
                if self.pending {
                    self.next_pick = Some(choice);
                    return false;
                }
                let request = match choice {
                    Choice::Theme(theme) if self.data.settings.theme != theme => {
                        Request::SetTheme(theme)
                    }
                    Choice::Route(policy) => {
                        let Some(active) = self.routing.active() else {
                            return false;
                        };
                        if active.fallback == policy {
                            return false;
                        }
                        // A user already editing rules can browse both draft
                        // lists without accidentally applying an unfinished edit.
                        if self.route_dirty {
                            self.route_edit(|r| r.select_default(policy));
                            return true;
                        }
                        Request::SetRouteMode {
                            profile: active.id.clone(),
                            policy,
                        }
                    }
                    _ => return false,
                };
                link.send_message(Msg::Send(request, After::Picked(choice)));
                return false;
            }
            Msg::ApplyRoutes => {
                if self.pending || self.live.busy() || !self.route_dirty {
                    return false;
                }
                let routing = self.routing.clone();
                let request = if self.live.running() {
                    let Some(server) = self.live.server.clone() else {
                        return false;
                    };
                    Request::ReconnectRouting { server, routing }
                } else {
                    Request::SaveRouting(routing)
                };
                link.send_message(Msg::Send(request, After::Routes));
            }
            Msg::SetRuleKind(kind) => {
                if let Some(rule) = &mut self.form.rule
                    && rule.kind != kind
                {
                    rule.kind = kind;
                    rule.values.clear();
                    self.error.clear();
                    self.form.apps = routes::Apps::default();
                    if kind == RuleKind::Process {
                        self.load_apps(ctx, false)
                    }
                }
            }
            Msg::Go(page) => self.go(page),
            Msg::Open(d) => self.open(d),
            Msg::Close => {
                if !self.pending {
                    self.close()
                }
            }
            Msg::FocusSearch => {
                self.go(Page::Home);
                Timeout::new(30, || {
                    if element("search").is_some() {
                        focus("search")
                    } else {
                        focus("quick-url")
                    }
                })
                .forget();
            }
            Msg::KeyConnect => {
                if self.page == Page::Home
                    && let Some(r) = self.connection_cmd()
                {
                    link.send_message(Msg::Send(r, After::Stay))
                }
            }
            Msg::Poll => {
                // A tray or minimised window needs no visual updates.
                if self.polling || (self.ready && doc().hidden()) {
                    return false;
                }
                self.polling = true;
                let revision = self.data.revision;
                spawn_local(async move {
                    link.send_message(Msg::State(bridge::call(Request::Poll { revision }).await))
                });
                return false;
            }
            Msg::State(result) => {
                self.polling = false;
                if std::mem::take(&mut self.stale_poll) {
                    link.send_message(Msg::Poll);
                    return false;
                }
                match result {
                    Ok(Reply::State { snapshot, live }) => {
                        if snapshot.is_none() && live == self.live {
                            return false;
                        }
                        if let Some(s) = snapshot {
                            if !self.ready || self.page != Page::Settings {
                                self.settings = s.settings.clone();
                            }
                            if self.route_dirty && self.routing == s.routing {
                                self.route_dirty = false;
                            }
                            if !self.route_dirty {
                                self.routing = s.routing.clone();
                            }
                            if !self.group.is_empty() && s.source(&self.group).is_none() {
                                self.group.clear()
                            }
                            self.data = *s;
                            self.table.take();
                            self.retain_visible_checks();
                            self.ready = true;
                        }
                        if live.running()
                            && (!self.live.running() || live.elapsed != self.live.elapsed)
                        {
                            if !self.live.running()
                                || live.elapsed < self.live.elapsed
                                || live.server != self.live.server
                            {
                                self.history.clear();
                            }
                            self.history
                                .push_back((live.elapsed, live.down_rate, live.up_rate));
                            while self.history.front().is_some_and(|(t, _, _)| {
                                live.elapsed.saturating_sub(*t) > activity::CHART_SECONDS
                            }) {
                                self.history.pop_front();
                            }
                        } else if !live.running() {
                            self.history.clear();
                        }
                        self.live = live;
                    }
                    Err(e) => {
                        if !self.ready {
                            self.error = e
                        } else if self.notice.is_none() {
                            self.notify(ctx, e, true)
                        }
                    }
                    _ => {}
                }
            }
            Msg::Send(req, after) => {
                if matches!(after, After::Updated) {
                    if self.updating {
                        return false;
                    }
                    self.error.clear();
                    self.updating = true
                } else {
                    if self.pending {
                        return false;
                    }
                    self.pending = true;
                    self.error.clear();
                }
                if let Request::Preview(draft) = &req
                    && self.dialog == Dialog::None
                {
                    self.form.import = draft.clone();
                }
                let quiet = matches!(after, After::Picked(_));
                spawn_local(async move {
                    link.send_message(Msg::Response(after, bridge::call(req).await))
                });
                if quiet {
                    return false;
                }
            }
            Msg::Response(after, res) => self.response(ctx, after, res),
            Msg::Toast(text, error) => {
                if error {
                    self.failure(ctx, text)
                } else {
                    self.notify(ctx, text, false)
                }
            }
            Msg::ClearToast => self.notice = None,
            Msg::Copy(text) => spawn_local(async move {
                link.send_message(match bridge::copy(text).await {
                    Ok(v) => Msg::Toast(v, false),
                    Err(e) => Msg::Toast(e, true),
                })
            }),
            Msg::Paste => {
                spawn_local(async move { link.send_message(Msg::Clipboard(bridge::paste().await)) })
            }
            Msg::File(file, backup) => {
                let name = file.name();
                self.drag = false;
                spawn_local(async move {
                    let data = bridge::file(file, backup).await;
                    link.send_message(match data {
                        Ok(v) if backup => Msg::FileChosen(name, v),
                        v => Msg::ImportData(v),
                    })
                });
            }
            Msg::FileChosen(name, encoded) => {
                self.form.backup_name = name;
                self.form.backup = encoded;
            }
            Msg::Clipboard(data) => {
                if self.pending {
                    return false;
                }
                if self.page == Page::Home && self.dialog == Dialog::None {
                    match data {
                        Ok(content) => {
                            let draft = auto_import(content);
                            // A clipboard action does not need to expose the token
                            // onscreen or replace anything the user was typing.
                            self.clipboard_pending = true;
                            link.send_message(Msg::Send(
                                Request::Preview(draft),
                                After::QuickImport,
                            ));
                        }
                        Err(e) => self.failure(ctx, e),
                    }
                } else {
                    link.send_message(Msg::ImportData(data));
                }
            }
            Msg::ImportData(data) => match data {
                Ok(v) => {
                    self.drag = false;
                    if self.dialog == Dialog::Import {
                        let draft = auto_import(v);
                        self.form.import.content = draft.content;
                        self.form.import.remote = self.form.import.source.is_some() || draft.remote;
                        self.form.manual = false;
                        self.error.clear();
                    } else if self.page == Page::Home
                        && self.data.servers.is_empty()
                        && (looks_like_subscription(&v) || looks_like_profile(&v))
                    {
                        self.link = import_text(&v).to_owned();
                        focus("quick-url");
                    } else {
                        self.open(Dialog::Import);
                        self.form.import = auto_import(v);
                    }
                }
                Err(e) => self.failure(ctx, e),
            },
        }
        true
    }
    fn rendered(&mut self, ctx: &Ctx, _: bool) {
        if self.modal_changed {
            self.modal_changed = false;
            if matches!(self.dialog, Dialog::Rule(_))
                && self
                    .form
                    .rule
                    .as_ref()
                    .is_some_and(|r| r.kind == RuleKind::Process)
            {
                ctx.link().send_message(Msg::LoadApps(false));
            }
            if let Some(d) = self.dialog_ref.cast::<web_sys::HtmlDialogElement>() {
                if !d.open() {
                    let _ = d.show_modal();
                }
                d.set_scroll_top(0);
                if let Ok(Some(target)) = d.query_selector("[data-focus]")
                    && let Ok(e) = target.dyn_into::<web_sys::HtmlElement>()
                {
                    let _ = e.focus();
                }
            }
        }
        if self.focus_return {
            self.focus_return = false;
            if let Some(e) = self.focus_back.take()
                && e.is_connected()
            {
                let _ = e.focus();
            } else {
                focus("workspace")
            }
        }
    }
    fn view(&self, ctx: &Ctx) -> Html {
        if !self.ready {
            return html! {<div class="boot"><img alt="" src="img/chuma.svg"/><strong>{"Chuma"}</strong>
                if !self.error.is_empty(){<p>{&self.error}</p>}else{{spin()}}
            </div>};
        }
        let nav = |p: Page| {
            html! {
                <button type="button" class={classes!("nav", (self.page==p).then_some("active"))} aria-current={if self.page==p{"page"}else{"false"}}
                title={p.name()} aria-label={p.name()} onclick={ctx.link().callback(move|_|Msg::Go(p))}>
                    {icon(p.icon())}<span class="nav-name">{p.name()}</span>
                    if p==Page::Routes&&self.route_dirty{<span class="dot changed"/>}
                    if p==Page::Settings&&self.releases.available.is_some(){<span class="dot changed" title="Доступно обновление"/>}
                </button>
            }
        };
        let file = |backup: bool| {
            ctx.link().batch_callback(move |e: Event| {
                let input = e.target_unchecked_into::<web_sys::HtmlInputElement>();
                let f = input.files()?.item(0)?;
                input.set_value("");
                Some(Msg::File(f, backup))
            })
        };
        let ondragover = ctx.link().callback(|e: DragEvent| {
            e.prevent_default();
            edit(|a| a.drag = true)
        });
        let ondragleave = ctx.link().callback(|e: DragEvent| {
            let outside = e.related_target().is_none();
            edit(move |a| {
                if outside {
                    a.drag = false
                }
            })
        });
        let ondrop = ctx.link().callback(|e: DragEvent| {
            e.prevent_default();
            if let Some(d) = e.data_transfer() {
                if let Some(file) = d.files().and_then(|f| f.item(0)) {
                    return Msg::File(file, false);
                }
                if let Ok(text) = d.get_data("text/plain")
                    && !text.trim().is_empty()
                {
                    return Msg::ImportData(Ok(text));
                }
            }
            edit(|a| a.drag = false)
        });
        let winbtn = |op: &'static str, ico: &str, label: &str| {
            html! {
                <button type="button" class={classes!("win-button",(op=="close").then_some("close-win"))} title={label.to_string()} aria-label={label.to_string()}
                    onclick={Callback::from(move|_|bridge::window_command(op))}>{icon(ico)}</button>
            }
        };
        let page = match self.page {
            Page::Home => self.home(ctx),
            Page::Routes => self.routes(ctx),
            Page::Settings => self.settings_page(ctx),
            Page::Traffic => self.traffic(ctx),
            Page::Journal => self.journal(ctx),
        };
        let empty = self.page == Page::Home && self.data.servers.is_empty();
        html! {<div class={classes!("shell",self.theme(),self.page.slug(),empty.then_some("first-run"),(!(if self.page==Page::Settings {self.settings.motion}else{self.data.settings.motion})).then_some("no-motion"))} {ondragover} {ondragleave} {ondrop}>
            <div class="titlebar" data-tauri-drag-region="true">
                <div class="win-controls">{winbtn("minimize","minus","Свернуть")}{winbtn("toggleMaximize","square","Развернуть или восстановить")}{winbtn("close","x","Закрыть")}</div>
            </div>
            <div class="body">
                <section id="workspace" tabindex="-1" aria-label={self.page.name()}>
                <div class="content" key={self.page.name()}>
                    if self.data.capabilities.core.is_none(){
                        <div class="warning">{icon("triangle-alert")}{"Ядро недоступно. Убедитесь, что папка runtime находится рядом с Chuma."}</div>
                    }
                    {page}
                </div></section>
            </div>
            <footer class="dock" data-tauri-drag-region="true">
                <div class="brand" data-tauri-drag-region="true" title={format!("Chuma {}",VERSION)}>
                    if !empty {<span>{"Chuma"}</span>}
                </div>
                <nav aria-label="Основное меню" class={classes!(self.backwards.then_some("backwards"))}>{for Page::NAV.into_iter().map(nav)}</nav>
                if !empty {
                    <button class="dock-info live-summary" type="button" title={self.live.message.clone()} onclick={ctx.link().callback(|_|Msg::Go(Page::Home))}>
                        <span class={classes!("dot",self.live.running().then_some("live-nav"))}/>
                        <span>{match self.live.phase{
                            Phase::Verified=>duration(self.live.elapsed),
                            Phase::Starting|Phase::Stopping=>"Ожидание…".into(),
                            Phase::Ready=>"Прокси запущен".into(),
                            Phase::Unverified=>"Нет ответа".into(),
                            Phase::Failed=>"Ошибка".into(),
                            Phase::Idle=>"Не подключено".into(),
                        }}</span>
                    </button>
                }
            </footer>
            <input id="import-file" hidden=true type="file" accept=".txt,.json,.yml,.yaml,.conf,.ovpn,.list,.sub,.ini,.png,.jpeg,.jpg,.webp" onchange={file(false)}/>
            <input id="qr-file" hidden=true type="file" accept="image/png,image/jpeg,image/webp" onchange={file(false)}/>
            <input id="backup-file" hidden=true type="file" accept=".chuma" onchange={file(true)}/>
            {self.modal(ctx)}
            if self.dialog==Dialog::None{{self.toast(ctx)}}
            if self.drag {<div class="drop-cover">{icon("file-up")}{"Отпустите файл для импорта"}</div>}
        </div>}
    }
}
impl App {
    fn toast(&self, ctx: &Ctx) -> Html {
        let Some(n) = &self.notice else {
            return Html::default();
        };
        html! {<div class={classes!("toast",n.error.then_some("bad"))} role="status">{icon(if n.error{"triangle-alert"}else{"circle-check"})}
        <span>{&n.text}</span><button aria-label="Скрыть" class="icon-btn" type="button" onclick={ctx.link().callback(|_|Msg::ClearToast)}>{icon("x")}</button></div>}
    }
    fn header(&self, tools: Html) -> Html {
        html! {<header class="page-head">
            <div class="page-title"><span class="miniature" aria-hidden="true"/><h1>{self.page.name()}</h1></div>
            <div class="head-tools">{tools}</div>
        </header>}
    }
    fn always_add(&self, ctx: &Ctx) -> Html {
        html! {<button class="button bright" type="button" onclick={open(ctx,Dialog::Import)} title="Добавить · Ctrl+I">{icon("plus")}{"Добавить"}</button>}
    }
}
