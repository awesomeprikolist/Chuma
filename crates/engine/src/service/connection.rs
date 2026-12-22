use super::*;

pub(super) fn network_changed(before: &Settings, after: &Settings) -> bool {
    let current = Settings {
        theme: after.theme,
        app_icon: after.app_icon,
        language: after.language,
        motion: after.motion,
        tray: after.tray,
        autostart: after.autostart,
        auto_connect: after.auto_connect,
        verify_connection: after.verify_connection,
        test_url: after.test_url.clone(),
        update_via_proxy: after.update_via_proxy,
        mask_hosts: after.mask_hosts,
        ..before.clone()
    };
    current != *after
}
impl Engine {
    pub fn connect_selected(&self) -> Result<Reply> {
        let id = self
            .state()
            .book
            .selected
            .clone()
            .ok_or("Сначала выберите сервер.")?;
        self.connect(&id)
    }

    pub(super) fn connect(&self, id: &str) -> Result<Reply> {
        self.start_locked(id, self.state())
    }

    pub(super) fn set_route_mode(&self, profile: &str, policy: Policy) -> Result<Reply> {
        config::core_mode(policy)?;
        let mut state = self.state();
        if state.live.busy() {
            return Err("Дождитесь завершения подключения.".into());
        }
        let current = state.book.active_route()?;
        if current.id != profile {
            return Err("Профиль маршрутов изменился. Выберите режим ещё раз.".into());
        }
        if current.id == Route::RUSSIA_ID && policy != Policy::Proxy {
            return Err(Diagnostic::Formatted {
                ru: "Для прямого соединения выберите другой профиль маршрутов.".into(),
                en: "Choose another routing profile to use a direct connection.".into(),
            });
        }
        let previous = current.fallback;
        if previous == policy {
            return Ok(Reply::Done(String::new()));
        }
        // Only swap the two already validated lists of the current profile.
        // No network setting, rule content or server can be supplied here.
        let mut next = state.book.clone();
        next.routing
            .active_mut()
            .ok_or("Профиль не найден.")?
            .select_default(policy);
        let monitor = state
            .session
            .as_ref()
            .map(|session| session.monitor.clone());
        // Serialize the short local control operation with tray connect/disconnect
        // and vault writes, so a new session cannot inherit the old mode midway.
        let result = monitor
            .as_ref()
            .map_or(Ok(()), |m| m.set_route_mode(policy))
            .and_then(|()| state.persist(&self.0.vault, next));
        if let Err(error) = result {
            if let Some(m) = monitor
                && m.set_route_mode(previous).is_err()
            {
                let reason = "Не удалось подтвердить текущий маршрут. Переподключитесь к серверу.";
                state.log(Severity::Error, reason);
                return Err(reason.into());
            }
            return Err(error);
        }
        Ok(Reply::Done(String::new()))
    }

    pub(super) fn reconnect_routing(&self, server: &str, routing: Routing) -> Result<Reply> {
        // Validate both lists before touching an active tunnel. The expected
        // server protects a newly opened session from stale UI requests.
        config::validate_routing(&routing)?;
        let mut s = self.stop_session(Some(server))?;
        if self.0.closed.load(Ordering::Acquire) {
            return Err("Приложение закрывается.".into());
        }
        let mut next = s.book.clone();
        next.routing = routing;
        s.save(&self.0.vault, next).map_err(|e| {
            Diagnostic::format(|language| {
                let e = e.translated(language);
                match language {
                    Language::Russian => {
                        format!("Подключение остановлено. Маршруты не сохранены. {e}")
                    }
                    Language::English => format!("Disconnected. Routes weren’t saved. {e}"),
                }
            })
        })?;
        s.log(Severity::Info, "Маршруты сохранены.");
        self.start_locked(server, s).map_err(|e| {
            Diagnostic::format(|language| {
                let e = e.translated(language);
                match language {
                    Language::Russian => {
                        format!("Маршруты сохранены. Не удалось переподключиться. {e}")
                    }
                    Language::English => format!("Routes saved. Couldn’t reconnect. {e}"),
                }
            })
        })?;
        Ok(Reply::Done(
            "Маршруты применены. Подключение возобновлено.".into(),
        ))
    }

    fn start_locked(&self, id: &str, mut s: MutexGuard<'_, State>) -> Result<Reply> {
        let (p, via, settings, route) = {
            if self.0.closed.load(Ordering::Acquire) {
                return Err("Приложение закрывается.".into());
            }
            if s.active() {
                return Err("Уже есть активное подключение. Сначала отключитесь.".into());
            }
            let b = &s.book;
            let data = (
                b.profile(id)?.clone(),
                b.via()?.cloned(),
                b.settings.clone(),
                b.active_route()?.clone(),
            );
            if b.selected.as_deref() != Some(id) {
                let mut next = b.clone();
                next.selected = Some(id.into());
                s.save(&self.0.vault, next)?;
            }
            s.live = Live {
                phase: Phase::Starting,
                server: Some(id.into()),
                test: s.live.test.take(),
                updating: std::mem::take(&mut s.live.updating),
                ..Default::default()
            };
            s.log(
                Severity::Info,
                Diagnostic::format(|language| {
                    let mode = language.mode(data.2.mode);
                    match language {
                        Language::Russian => format!("Запуск подключения · {mode}."),
                        Language::English => format!("Connecting · {mode}."),
                    }
                }),
            );
            data
        };
        drop(s);
        let result = Session::start(
            &self.0.files,
            self.0.vault.folder(),
            &p,
            via.as_ref(),
            &settings,
            &route,
        );
        let mut s = self.state();
        if self.0.closed.load(Ordering::Acquire) {
            s.live.phase = Phase::Idle;
            drop(s);
            drop(result);
            return Err("Приложение закрывается.".into());
        }
        let session = match result {
            Ok(session) => session,
            Err(e) => {
                s.live.phase = Phase::Failed;
                s.live.message = e.clone();
                s.live.server = None;
                s.log(Severity::Error, &e);
                return Err(e);
            }
        };
        s.session = Some(session);
        s.last_sample = None;
        s.live.phase = Phase::Ready;
        s.log(
            Severity::Info,
            Diagnostic::Formatted {
                ru: format!("Локальный HTTP/SOCKS5 слушает 127.0.0.1:{}.", settings.port),
                en: format!(
                    "Local HTTP/SOCKS5 proxy listening on 127.0.0.1:{}.",
                    settings.port
                ),
            },
        );
        drop(s);
        if settings.verify_connection {
            let engine = self.clone();
            thread::spawn(move || {
                let _ = engine.verify();
            });
        }
        Ok(Reply::Done(String::new()))
    }

    pub(super) fn disconnect(&self) -> Result<Reply> {
        drop(self.stop_session(None)?);
        Ok(Reply::Done(String::new()))
    }

    /// Honor consent for the server named at confirmation time only.
    pub fn disconnect_for_update(&self, server: &str) -> Result<()> {
        drop(self.stop_session(Some(server))?);
        Ok(())
    }

    // Return the state lock once the old session has released its ports. A
    // reconnect can then reserve the next session without a race with the tray.
    fn stop_session(&self, expected: Option<&str>) -> Result<MutexGuard<'_, State>> {
        let session = {
            let mut state = self.state();
            if state.live.busy() {
                return Err("Подождите завершения текущей операции.".into());
            }
            if let Some(server) = expected
                && (!state.live.running()
                    || state.live.server.as_deref() != Some(server)
                    || state.session.is_none())
            {
                return Err("Активное подключение изменилось. Сохраните маршруты ещё раз.".into());
            }
            let Some(session) = state.session.take() else {
                state.live.phase = Phase::Idle;
                state.live.message = Diagnostic::default();
                return Ok(state);
            };
            state.live.phase = Phase::Stopping;
            state.verifying = false;
            session
        };
        let result = session.stop();
        let mut s = self.state();
        s.live = Live {
            test: s.live.test.take(),
            updating: std::mem::take(&mut s.live.updating),
            ..Default::default()
        };
        if let Err(e) = result {
            s.live.phase = Phase::Failed;
            s.live.message = e.clone();
            s.log(Severity::Error, &e);
            return Err(e);
        }
        s.log(Severity::Info, "Подключение остановлено.");
        Ok(s)
    }

    pub(super) fn verify(&self) -> Result<Reply> {
        let (id, monitor, url) = {
            let mut state = self.state();
            if state.verifying {
                return Err("Проверка уже запущена.".into());
            }
            let session = state.session.as_ref().ok_or("Прокси не запущен.")?;
            let data = (
                session.id.clone(),
                session.monitor.clone(),
                state.book.settings.test_url.clone(),
            );
            state.live.phase = Phase::Ready;
            state.live.message = "Проверяем доступ через сервер…".into();
            state.verifying = true;
            data
        };
        let result = monitor.delay(&url);
        let mut state = self.state();
        if state
            .session
            .as_ref()
            .is_none_or(|session| session.id != id)
        {
            return Ok(Reply::Done(String::new()));
        }
        state.verifying = false;
        match result {
            Ok(ms) => {
                let text = crate::Diagnostic::Formatted {
                    ru: format!("Ответ через сервер за {ms} мс."),
                    en: format!("The server responded in {ms} ms."),
                };
                state.live.phase = Phase::Verified;
                state.live.message = text.clone();
                if let Some(server) = state.live.server.clone()
                    && let Ok(p) = state.book.profile_mut(&server)
                {
                    p.latency = Some(ms as i32);
                    p.tested = Some(TestKind::Url)
                }
                state.log(Severity::Info, &text);
                Ok(Reply::Done(
                    text.translated(state.book.settings.language).to_owned(),
                ))
            }
            Err(e) => {
                state.live.phase = Phase::Unverified;
                state.live.message = e.clone();
                state.log(Severity::Warn, &e);
                Err(e)
            }
        }
    }

    pub fn sample(&self) {
        let (id, monitor) = {
            let mut state = self.state();
            let Some(session) = state.session.as_mut() else {
                return;
            };
            if !session.alive() {
                let result = state.session.take().unwrap().stop();
                let msg = result.err().unwrap_or_else(|| {
                    "Ядро неожиданно завершилось. Соединение остановлено.".into()
                });
                state.verifying = false;
                state.live.server = None;
                state.live.phase = Phase::Failed;
                state.live.message = msg.clone();
                state.live.up_rate = 0;
                state.live.down_rate = 0;
                state.live.connections = 0;
                state.log(Severity::Error, msg);
                return;
            }
            (session.id.clone(), session.monitor.clone())
        };
        let traffic = monitor.traffic();
        let mut state = self.state();
        let Some(session) = state.session.as_ref().filter(|s| s.id == id) else {
            return;
        };
        state.live.elapsed = session.started.elapsed().as_secs();
        if let Some(t) = traffic {
            let period = state.last_sample.map(|t| t.elapsed().as_secs_f64());
            state.last_sample = Some(Instant::now());
            let speed = |total: u64, previous: u64| {
                period
                    .map(|dt| (total.saturating_sub(previous) as f64 / dt.max(0.01)) as u64)
                    .unwrap_or(0)
            };
            let live = &mut state.live;
            live.up_rate = speed(t.upload, live.upload);
            live.down_rate = speed(t.download, live.download);
            live.download = t.download;
            live.upload = t.upload;
            live.connections = t.count;
        }
    }
}
