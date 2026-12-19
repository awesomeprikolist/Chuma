//! Synchronous service facade for both the desktop's blocking pool and the CLI.
//! The mutex protects short state transitions. Downloading, checking a core,
//! testing an endpoint and deriving a backup key always happen outside it.
mod connection;
mod tasks;
use crate::{
    Diagnostic, Result,
    book::Book,
    config,
    import::Profile,
    label, now, platform, qr,
    runtime::{Cores, Session},
    subscription::{self, Prepared},
    vault::{self, Vault},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chuma_model::*;
use std::{
    collections::VecDeque,
    path::Path,
    sync::{
        Arc, Mutex, MutexGuard, Weak,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

#[derive(Clone)]
pub struct Engine(Arc<Inner>);
struct Inner {
    vault: Vault,
    files: Cores,
    state: Mutex<State>,
    closed: AtomicBool,
    cancel: AtomicBool,
    worker: AtomicBool,
}

struct State {
    book: Book,
    revision: u64,
    caps: Capabilities,
    live: Live<Diagnostic>,
    events: VecDeque<Event<Diagnostic>>,
    session: Option<Session>,
    pending: Option<(Instant, Prepared)>,
    verifying: bool,
    last_sample: Option<Instant>,
    testing_id: Option<String>,
    desktop: bool,
}
impl State {
    fn log(&mut self, level: Severity, msg: impl Into<Diagnostic>) {
        self.events.push_front(Event {
            time: now(),
            level,
            text: msg.into(),
        });
        self.events.truncate(500);
        self.revision += 1;
    }
    fn live(&self) -> Live {
        self.live
            .map_message(|m| m.translated(self.book.settings.language).to_owned())
    }
    fn snapshot(&self) -> Snapshot {
        let language = self.book.settings.language;
        let mut capabilities = self.caps.clone();
        capabilities.vault = crate::diagnostic::translate(language, &capabilities.vault).to_owned();
        Snapshot {
            revision: self.revision,
            events: self
                .events
                .iter()
                .map(|event| Event {
                    time: event.time,
                    level: event.level.clone(),
                    text: event.text.translated(language).to_owned(),
                })
                .collect(),
            capabilities,
            ..self.book.snapshot()
        }
    }
    fn active(&self) -> bool {
        self.live.running() || self.live.busy()
    }
    fn guard_update(&self, changed: &Book) -> Result<()> {
        if self.active() {
            let unchanged = |id: &str| {
                self.book
                    .profile(id)
                    .is_ok_and(|p| changed.profile(id).is_ok_and(|n| n.config == p.config))
            };
            if self.live.server.as_deref().is_some_and(|s| !unchanged(s))
                || self
                    .book
                    .settings
                    .via
                    .as_deref()
                    .is_some_and(|s| !unchanged(s))
            {
                return Err(
                    "Сначала отключитесь. Обновление меняет используемый сейчас сервер.".into(),
                );
            }
            if self.book.routing != changed.routing
                || connection::network_changed(&self.book.settings, &changed.settings)
            {
                return Err("Отключитесь перед изменением сетевых параметров.".into());
            }
        }
        Ok(())
    }
    fn save(&mut self, vault: &Vault, mut next: Book) -> Result<()> {
        next.require_entry()?;
        next.normalize();
        self.guard_update(&next)?;
        self.persist(vault, next)
    }
    fn persist(&mut self, vault: &Vault, next: Book) -> Result<()> {
        let bytes = Zeroizing::new(
            serde_json::to_vec(&next).map_err(|_| "Не удалось сохранить данные профилей.")?,
        );
        vault.save(&bytes)?;
        self.book = next;
        self.revision += 1;
        Ok(())
    }
}

impl Engine {
    pub fn open(dir: &Path, core_dir: &Path) -> Result<Self> {
        Self::open_with_language(dir, core_dir, Language::Russian)
    }

    /// Applies to a new profile only. Existing profiles keep their saved choice.
    pub fn open_with_language(
        dir: &Path,
        core_dir: &Path,
        initial_language: Language,
    ) -> Result<Self> {
        let vault = Vault::open(dir)?;
        let recovered = platform::recover(dir)?;
        let preferred = Settings::default().port;
        let suggested_port = crate::runtime::suggested_port(preferred);
        let mut fallback = false;
        let book = match vault.load()? {
            Some(bytes) => Book::from_bytes(&bytes)?,
            None => {
                let mut initial = Book::default();
                fallback = suggested_port != preferred;
                initial.settings.port = suggested_port;
                initial.settings.language = initial_language;
                initial
            }
        };
        let files = Cores::find(core_dir.to_path_buf());
        let caps = Capabilities {
            suggested_port,
            core: files.version.clone(),
            xray: files.xray,
            system_proxy: cfg!(windows),
            elevated: platform::elevated(),
            autostart: false,
            tray: false,
            vault: Vault::storage().into(),
        };
        let mut state = State {
            book,
            caps,
            live: Live::default(),
            revision: 1,
            events: VecDeque::new(),
            pending: None,
            session: None,
            verifying: false,
            last_sample: None,
            testing_id: None,
            desktop: false,
        };
        if fallback {
            state.log(
                Severity::Info,
                crate::Diagnostic::Formatted {
                    ru: format!(
                        "Порт {preferred} недоступен. Выбран локальный порт {suggested_port}."
                    ),
                    en: format!(
                        "Port {preferred} is unavailable. Switched to local port {suggested_port}."
                    ),
                },
            )
        }
        if recovered {
            state.log(
                Severity::Warn,
                "Восстановлены предыдущие параметры системного прокси.",
            )
        }
        if let Some(message) = &files.error {
            state.log(Severity::Error, message)
        } else {
            state.log(
                Severity::Info,
                Diagnostic::Formatted {
                    ru: format!(
                        "Загружено ядро sing-box {}.",
                        files.version.as_deref().unwrap_or_default()
                    ),
                    en: format!(
                        "Loaded sing-box {}.",
                        files.version.as_deref().unwrap_or_default()
                    ),
                },
            )
        }
        Ok(Self(Arc::new(Inner {
            vault,
            files,
            state: Mutex::new(state),
            closed: false.into(),
            cancel: false.into(),
            worker: false.into(),
        })))
    }

    pub fn open_default() -> Result<Self> {
        Self::open_default_with_language(Language::Russian)
    }

    pub fn open_default_with_language(language: Language) -> Result<Self> {
        Self::open_with_language(
            &vault::data_folder()?,
            &crate::runtime::bundled_dir()?,
            language,
        )
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn desktop(&self, tray: bool, autostart: Option<bool>) {
        let mut state = self.state();
        state.desktop = true;
        // The CLI can still use the loopback-only mode. Opening an older
        // desktop profile must not opt in to a system-wide connection on boot.
        if state.book.settings.mode == Mode::Local {
            state.book.settings.mode = Mode::desktop_default(state.caps.system_proxy);
            state.book.settings.auto_connect = false;
        }
        state.caps.tray = tray;
        state.caps.autostart = autostart.is_some();
        state.book.settings.autostart = autostart.unwrap_or(false);
        if !tray {
            state.book.settings.tray = false
        }
        state.revision += 1;
    }
    pub fn snapshot(&self) -> Snapshot {
        self.state().snapshot()
    }
    pub fn live(&self) -> Live {
        self.state().live()
    }
    pub fn settings(&self) -> Settings {
        self.state().book.settings.clone()
    }
    pub fn log(&self, level: Severity, msg: impl Into<Diagnostic>) {
        self.state().log(level, msg)
    }
    pub fn start_worker(&self) {
        if self.0.worker.swap(true, Ordering::AcqRel) {
            return;
        }
        let weak: Weak<Inner> = Arc::downgrade(&self.0);
        thread::spawn(move || {
            let mut tick = 0_u32;
            while let Some(inner) = weak.upgrade() {
                if inner.closed.load(Ordering::Acquire) {
                    break;
                }
                let engine = Engine(inner);
                engine.sample();
                if tick.is_multiple_of(60) {
                    engine.schedule_due();
                    let mut state = engine.state();
                    if state
                        .pending
                        .as_ref()
                        .is_some_and(|p| p.0.elapsed() > Duration::from_secs(600))
                    {
                        state.pending = None;
                    }
                }
                tick = tick.wrapping_add(1);
                drop(engine);
                thread::sleep(Duration::from_secs(1));
            }
        });
    }
    pub fn shutdown(&self) {
        self.0.closed.store(true, Ordering::Release);
        self.0.cancel.store(true, Ordering::Release);
        let _ = self.disconnect();
    }

    fn change(&self, edit: impl FnOnce(&mut Book) -> Result<()>, message: &str) -> Result<Reply> {
        let mut state = self.state();
        let mut next = state.book.clone();
        edit(&mut next)?;
        state.save(&self.0.vault, next)?;
        if !message.is_empty() {
            state.log(Severity::Info, message)
        }
        Ok(Reply::Done(message.into()))
    }

    fn proxy_for_updates(&self) -> Result<Option<u16>> {
        let state = self.state();
        if !state.book.settings.update_via_proxy {
            return Ok(None);
        }
        state
            .session
            .as_ref()
            .map(|s| Some(s.port))
            .ok_or_else(|| "Включите подключение для обновления через прокси.".into())
    }

    pub fn handle(&self, req: Request) -> Result<Reply> {
        let reply = self.dispatch(req)?;
        match reply {
            Reply::Done(text) if !text.is_empty() => {
                let language = self.state().book.settings.language;
                Ok(Reply::Done(
                    crate::diagnostic::translate(language, &text).to_owned(),
                ))
            }
            other => Ok(other),
        }
    }

    fn dispatch(&self, req: Request) -> Result<Reply> {
        if self.0.closed.load(Ordering::Acquire) {
            return Err("Приложение закрывается.".into());
        }
        match req {
            Request::Poll { revision } => {
                let state = self.state();
                Ok(Reply::State {
                    snapshot: (revision != state.revision).then(|| Box::new(state.snapshot())),
                    live: state.live(),
                })
            }
            Request::Preview(draft) => {
                let proxy = if draft.downloads() {
                    self.proxy_for_updates()?
                } else {
                    None
                };
                let language = self.settings().language;
                let prepared = subscription::prepare_in(draft, proxy, language)?;
                let preview = prepared.preview.clone();
                self.state().pending = Some((Instant::now(), prepared));
                Ok(Reply::Preview(preview))
            }
            Request::Discard { ticket } => {
                let mut s = self.state();
                if s.pending
                    .as_ref()
                    .is_some_and(|p| p.1.preview.ticket == ticket)
                {
                    s.pending = None
                }
                Ok(Reply::Done(String::new()))
            }
            Request::Commit { ticket, name } => {
                let mut s = self.state();
                if !s.pending.as_ref().is_some_and(|(t, p)| {
                    p.preview.ticket == ticket && t.elapsed() < Duration::from_secs(600)
                }) {
                    return Err("Предпросмотр устарел. Проверьте подписку ещё раз.".into());
                }
                let pending = s.pending.as_ref().unwrap();
                let n = pending.1.group.profiles.len();
                let mut next = s.book.clone();
                next.add(pending.1.clone(), &name)?;
                s.save(&self.0.vault, next)?;
                s.pending = None;
                let message = Diagnostic::format(|language| {
                    let count = language.server_count(n);
                    match language {
                        Language::Russian => format!("Сохранено — {count}."),
                        Language::English => format!("Saved {count}."),
                    }
                });
                s.log(Severity::Info, &message);
                Ok(Reply::Done(
                    message.translated(s.book.settings.language).to_owned(),
                ))
            }
            Request::Update { source } => self.update(source),
            Request::EditSource {
                id,
                name,
                refresh_hours,
                agent,
            } => self.change(
                |book| {
                    if refresh_hours > 720 {
                        return Err("Интервал не более 720 часов.".into());
                    }
                    subscription::validate_agent(&agent)?;
                    let group = book.group_mut(&id)?;
                    group.name = label(&name)?;
                    if group.url.is_some() {
                        group.refresh_hours = refresh_hours;
                        group.agent = agent
                    }
                    Ok(())
                },
                "Группа изменена.",
            ),
            Request::DeleteSource { id } => self.change(
                |b| {
                    b.group(&id)?;
                    b.groups.retain(|g| g.id != id);
                    Ok(())
                },
                "Группа удалена.",
            ),
            Request::Select { id } => self.change(
                |b| {
                    b.profile(&id)?;
                    b.selected = Some(id);
                    Ok(())
                },
                "",
            ),
            Request::Favorite { id } => self.change(
                |b| {
                    let p = b.profile_mut(&id)?;
                    p.favorite = !p.favorite;
                    Ok(())
                },
                "",
            ),
            Request::Rename { id, name } => self.change(
                |b| {
                    b.profile_mut(&id)?.nickname = Some(label(&name)?);
                    Ok(())
                },
                "Сервер переименован.",
            ),
            Request::Duplicate { id } => self.change(
                |b| b.duplicate(&id),
                "Копия сохранена в группе «Мои серверы».",
            ),
            Request::EditServer { id, json } => {
                self.change(|b| b.edit(&id, &json), "Конфигурация сохранена.")
            }
            Request::DeleteServers { ids } => {
                self.change(|b| b.delete(&ids), "Выбранные серверы удалены.")
            }
            Request::Export { id, kind } => self.export(&id, kind),
            Request::Test { ids, kind } => self.launch_tests(ids, kind),
            Request::CancelTest => {
                self.0.cancel.store(true, Ordering::Release);
                Ok(Reply::Done("Проверка останавливается.".into()))
            }
            Request::Connect { id } => self.connect(&id),
            Request::Disconnect => self.disconnect(),
            Request::Verify => self.verify(),
            Request::NormalizeRule(rule) => config::normalize_rule(rule).map(Reply::Rule),
            Request::CheckTun(settings) => {
                let (profile, entry, route) = {
                    let s = self.state();
                    if s.active() {
                        return Err("Отключитесь перед проверкой TUN.".into());
                    }
                    let b = &s.book;
                    (
                        b.selected
                            .as_deref()
                            .map(|id| b.profile(id))
                            .transpose()?
                            .cloned(),
                        settings
                            .via
                            .as_deref()
                            .map(|id| b.profile(id))
                            .transpose()?
                            .cloned(),
                        b.active_route()?.clone(),
                    )
                };
                crate::runtime::check_tun(
                    &self.0.files,
                    profile.as_ref(),
                    entry.as_ref(),
                    &settings,
                    &route,
                )
                .map(Reply::Text)
            }
            Request::SetLanguage(language) => self.change(
                |b| {
                    b.settings.language = language;
                    Ok(())
                },
                "",
            ),
            Request::SetAppIcon(icon) => self.change(
                |b| {
                    b.settings.app_icon = icon;
                    Ok(())
                },
                "",
            ),
            Request::SetTheme(theme) => self.change(
                |b| {
                    b.settings.theme = theme;
                    Ok(())
                },
                "",
            ),
            Request::Configure(settings) => self.change(
                |b| {
                    config::validate_settings(&settings)?;
                    if let Some(via) = &settings.via {
                        b.profile(via)?;
                    }
                    b.settings = settings;
                    Ok(())
                },
                "",
            ),
            Request::SetRouteMode { profile, policy } => self.set_route_mode(&profile, policy),
            Request::ReconnectRouting { server, routing } => {
                self.reconnect_routing(&server, routing)
            }
            Request::SaveRouting(routing) => self.change(
                |b| {
                    config::validate_routing(&routing)?;
                    b.routing = routing;
                    Ok(())
                },
                "Маршруты сохранены.",
            ),
            Request::ClearEvents => {
                let mut s = self.state();
                s.events.clear();
                s.revision += 1;
                Ok(Reply::Done(String::new()))
            }
            Request::DecodeQr { encoded } => Ok(Reply::Text(qr::decode(&encoded)?)),
            Request::Backup { password } => {
                let password = Zeroizing::new(password);
                let bytes = Zeroizing::new(
                    serde_json::to_vec(&self.state().book)
                        .map_err(|_| "Не удалось прочитать данные.")?,
                );
                Ok(Reply::Text(
                    STANDARD.encode(vault::backup(&bytes, &password)?),
                ))
            }
            Request::Restore { password, encoded } => {
                let password = Zeroizing::new(password);
                if encoded.len() > MAX_BACKUP.div_ceil(3) * 4 {
                    return Err("Архив слишком большой.".into());
                }
                let bytes = STANDARD
                    .decode(encoded)
                    .map_err(|_| "Некорректный архив.")?;
                let mut loaded = Book::from_bytes(&vault::restore(&bytes, &password)?)?;
                let mut state = self.state();
                if state.active() || state.live.test.is_some() || !state.live.updating.is_empty() {
                    return Err(
                        "Отключитесь и дождитесь завершения проверок перед восстановлением.".into(),
                    );
                }
                loaded.settings.autostart = state.book.settings.autostart;
                loaded.settings.auto_connect = false;
                if state.desktop && loaded.settings.mode == Mode::Local {
                    loaded.settings.mode = Mode::desktop_default(state.caps.system_proxy);
                }
                loaded.settings.allow_insecure = false;
                state.save(&self.0.vault, loaded)?;
                state.pending = None;
                state.log(Severity::Info, "Резервная копия восстановлена.");
                Ok(Reply::Done(
                    "Данные восстановлены. Автоподключение выключено.".into(),
                ))
            }
        }
    }

    fn export(&self, id: &str, kind: ExportKind) -> Result<Reply> {
        let state = self.state();
        let b = &state.book;
        let p = b.profile(id)?;
        let text = match kind {
            ExportKind::Json => {
                serde_json::to_string_pretty(&p.export_config()).map_err(|_| "Ошибка JSON.")?
            }
            ExportKind::Link => p.share(),
            ExportKind::Qr => qr::encode(&p.share())?,
            ExportKind::Configuration => {
                let plan = config::compile(p, b.via()?, &b.settings, b.active_route()?, None)?;
                serde_json::to_string_pretty(&plan.sing).map_err(|_| "Ошибка JSON.")?
            }
        };
        Ok(Reply::Text(text))
    }
}
