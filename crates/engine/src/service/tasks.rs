use super::*;
use crate::runtime::free_port;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::AtomicUsize;

const SPEED_URL: &str = "https://speed.cloudflare.com/__down?bytes=5242880";

impl Engine {
    pub(super) fn schedule_due(&self) {
        let s = self.state();
        if s.book.settings.update_via_proxy && !s.live.running() {
            return;
        }
        let due: Vec<_> = s
            .book
            .groups
            .iter()
            .filter(|g| g.due(now()) && !s.live.updating.contains(&g.id))
            .map(|g| g.id.clone())
            .collect();
        if due.is_empty() {
            return;
        }
        drop(s);
        let service = self.clone();
        thread::spawn(move || {
            for id in due {
                if service.0.closed.load(Ordering::Acquire) {
                    break;
                }
                let _ = service.update(Some(id));
            }
        });
    }

    pub(super) fn update(&self, source: Option<String>) -> Result<Reply> {
        let proxy = self.proxy_for_updates()?;
        let drafts: Vec<Import> = {
            let mut s = self.state();
            let items: Vec<_> = s
                .book
                .groups
                .iter()
                .filter(|g| {
                    g.url.is_some()
                        && source.as_ref().is_none_or(|id| id == &g.id)
                        && !s.live.updating.contains(&g.id)
                })
                .map(|g| g.draft())
                .collect();
            if items.is_empty() {
                return Err("Нет подписок для обновления или обновление уже идёт.".into());
            }
            s.live
                .updating
                .extend(items.iter().filter_map(|d| d.source.clone()));
            items
        };
        let mut updated = 0;
        let mut errors = vec![];
        for draft in drafts {
            if self.0.closed.load(Ordering::Acquire) {
                return Err("Приложение закрывается.".into());
            }
            let id = draft.source.clone().ok_or("Не указан источник.")?;
            let result = subscription::prepare_in(draft.clone(), proxy, self.settings().language);
            let mut state = self.state();
            state.live.updating.retain(|v| v != &id);
            if state.book.group(&id).is_err() {
                continue;
            }
            let update = (|| -> Result<()> {
                let mut prepared = result?;
                let current = state.book.group(&id)?;
                if current.url.as_deref() != Some(&draft.content) || current.agent != draft.agent {
                    return Err("Источник изменён. Повторите обновление.".into());
                }
                if prepared.group.skipped > 0
                    && prepared.group.profiles.len() < current.profiles.len()
                {
                    return Err("Часть записей не удалось прочитать. Проверьте обновление в редакторе подписки.".into());
                }
                prepared.group.refresh_hours = current.refresh_hours;
                let mut next = state.book.clone();
                next.add(prepared, &current.name)?;
                state.save(&self.0.vault, next)
            })();
            match update {
                Ok(()) => {
                    updated += 1;
                    let count = state.book.group(&id)?.profiles.len();
                    state.log(
                        Severity::Info,
                        Diagnostic::format(|language| {
                            let count = language.server_count(count);
                            match language {
                                Language::Russian => format!("Подписка обновлена · {count}."),
                                Language::English => format!("Subscription updated · {count}."),
                            }
                        }),
                    );
                }
                Err(e) => {
                    if let Ok(g) = state.book.group_mut(&id) {
                        g.last_error = Some(e.clone());
                        g.last_attempt = now();
                    }
                    state.log(
                        Severity::Warn,
                        Diagnostic::format(|language| {
                            let e = e.translated(language);
                            match language {
                                Language::Russian => {
                                    format!("Сохранена предыдущая версия подписки. {e}")
                                }
                                Language::English => format!("Kept the previous subscription. {e}"),
                            }
                        }),
                    );
                    errors.push(e)
                }
            }
        }
        if updated == 0 && !errors.is_empty() {
            return Err(errors.remove(0));
        }
        Ok(Reply::Done(
            match (self.settings().language, errors.len()) {
                (Language::Russian, 0) => format!("Обновлено подписок — {updated}."),
                (Language::Russian, n) => format!("Обновлено — {updated}. Ошибок — {n}."),
                (Language::English, 0) => format!("Subscriptions updated — {updated}."),
                (Language::English, n) => format!("Updated — {updated}. Errors — {n}."),
            },
        ))
    }

    pub(super) fn launch_tests(&self, ids: Vec<String>, kind: TestKind) -> Result<Reply> {
        let mut state = self.state();
        if state.live.test.is_some() {
            return Err("Проверка уже запущена.".into());
        }
        let selected: std::collections::HashSet<_> = ids.into_iter().collect();
        let profiles: Vec<_> = state
            .book
            .groups
            .iter()
            .flat_map(|g| &g.profiles)
            .filter(|p| selected.contains(&p.id))
            .filter(|p| {
                kind != TestKind::Tcp
                    || !matches!(
                        crate::import::transport(&p.config).as_str(),
                        "DNS" | "UDP" | "QUIC"
                    )
            })
            .cloned()
            .collect();
        if profiles.is_empty() {
            return Err(if kind == TestKind::Tcp {
                "Нет серверов TCP. Выберите проверку по URL."
            } else {
                "Нет серверов для проверки."
            }
            .into());
        }
        if kind != TestKind::Tcp && self.0.files.version.is_none() {
            return Err("Установите ядро для проверки через прокси.".into());
        }
        if state.live.running() && state.book.settings.mode == Mode::Tun && kind != TestKind::Tcp {
            return Err("Остановите TUN для независимого тестирования серверов.".into());
        }
        let settings = state.book.settings.clone();
        let n = profiles.len();
        let job = crate::new_id();
        self.0.cancel.store(false, Ordering::Release);
        state.testing_id = Some(job.clone());
        state.live.test = Some(Progress {
            test: kind,
            total: n,
            completed: 0,
            successful: 0,
        });
        state.log(
            Severity::Info,
            Diagnostic::format(|language| {
                let count = language.server_count(n);
                match language {
                    Language::Russian => format!("Запущена проверка · {count}."),
                    Language::English => format!("Testing · {count}."),
                }
            }),
        );
        drop(state);
        let engine = self.clone();
        thread::spawn(move || {
            let next = AtomicUsize::new(0);
            let workers = match kind {
                TestKind::Tcp => usize::from(settings.test_concurrency),
                TestKind::Url => usize::from(settings.test_concurrency.min(3)),
                TestKind::Speed => 1,
            };
            thread::scope(|scope| {
                for _ in 0..workers.min(n) {
                    scope.spawn(|| {
                        while !engine.0.cancel.load(Ordering::Acquire) {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(p) = profiles.get(i) else { break };
                            let result = engine.measure(p, &settings, kind);
                            let mut state = engine.state();
                            if state.testing_id.as_deref() != Some(&job) {
                                break;
                            }
                            if let Some(progress) = state.live.test.as_mut() {
                                progress.completed += 1;
                                if result.is_ok() {
                                    progress.successful += 1
                                }
                            }
                            if let Ok(profile) = state.book.profile_mut(&p.id)
                                && profile.config == p.config
                            {
                                let (latency, speed) = result.unwrap_or((-1, None));
                                profile.tested = Some(kind);
                                profile.latency = Some(latency);
                                if kind == TestKind::Speed {
                                    profile.bytes_per_s = speed
                                }
                            }
                            state.revision += 1;
                        }
                    });
                }
            });
            let mut state = engine.state();
            if let Some(progress) = state.live.test.take() {
                let action = if engine.0.cancel.load(Ordering::Acquire) {
                    "Проверка остановлена"
                } else {
                    "Проверка завершена"
                };
                let message = Diagnostic::format(|language| {
                    let action = crate::diagnostic::translate(language, action);
                    let responses = progress.successful;
                    let total = progress.completed;
                    match language {
                        Language::Russian => format!(
                            "{action}. Ответили {responses} из {total} проверенных серверов."
                        ),
                        Language::English => format!(
                            "{action}. Responses received from {responses} of {total} servers."
                        ),
                    }
                });
                state.log(Severity::Info, message);
                let next = state.book.clone();
                if let Err(e) = state.save(&engine.0.vault, next) {
                    state.log(Severity::Error, e);
                }
            }
            state.testing_id = None;
        });
        Ok(Reply::Done(String::new()))
    }

    fn measure(&self, p: &Profile, s: &Settings, kind: TestKind) -> Result<(i32, Option<u64>)> {
        if kind == TestKind::Tcp {
            let (host, port) = crate::import::address(&p.config)?;
            let sockets = (host.as_str(), port)
                .to_socket_addrs()
                .map_err(|_| "Ошибка DNS.")?;
            let deadline = Instant::now() + Duration::from_secs(u64::from(s.test_timeout));
            for addr in sockets.take(3) {
                let start = Instant::now();
                let remaining = deadline.saturating_duration_since(start);
                if remaining.is_zero() {
                    break;
                }
                if TcpStream::connect_timeout(&addr, remaining).is_ok() {
                    return Ok((start.elapsed().as_millis().max(1) as i32, None));
                }
            }
            return Err("Не удалось установить TCP-соединение.".into());
        }
        let settings = Settings {
            mode: Mode::Local,
            port: free_port()?,
            via: None,
            ..s.clone()
        };
        let route = Route {
            bypass_lan: false,
            ..Default::default()
        };
        let session = Session::start(
            &self.0.files,
            self.0.vault.folder(),
            p,
            None,
            &settings,
            &route,
        )?;
        let ms = session.monitor.delay(&s.test_url)?;
        let speed = if kind == TestKind::Speed {
            Some(session.measure(SPEED_URL)?)
        } else {
            None
        };
        session.stop()?;
        Ok((ms as i32, speed))
    }
}
