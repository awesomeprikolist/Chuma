//! GitHub is checked by the native updater. The interface only handles versions
//! and progress. It cannot provide a URL, a program path or an update key.
use super::*;

#[derive(Default)]
pub(super) struct Releases {
    pub available: Option<String>,
    checking: bool,
    checked: bool,
    error: Option<String>,
    progress: Option<u8>,
}
pub(super) enum Action {
    Check(bool),
    Checked(bool, Result<Option<String>, String>),
    Install,
    Progress(u8),
    Failed(String),
}

impl App {
    pub(super) fn release_action(&mut self, ctx: &Ctx, action: Action) -> bool {
        let link = ctx.link().clone();
        match action {
            Action::Check(manual) => {
                if self.releases.checking
                    || self.releases.progress.is_some()
                    || (!manual && self.dialog == Dialog::Release)
                {
                    return false;
                }
                self.releases.checking = true;
                self.releases.error = None;
                spawn_local(async move {
                    let result = bridge::check_update().await;
                    link.send_message(Msg::Release(Action::Checked(manual, result)));
                });
            }
            Action::Checked(manual, result) => {
                self.releases.checking = false;
                match result {
                    Err(e) => {
                        if manual {
                            self.releases.error = Some(e);
                        }
                    }
                    Ok(version) => {
                        self.releases.checked = true;
                        if let Some(v) = &version
                            && self.releases.available != version
                            && !manual
                            && self.page != Page::Settings
                            && self.dialog == Dialog::None
                        {
                            self.notify(ctx, format!("В настройках доступна Chuma {v}."), false);
                        }
                        self.releases.available = version;
                    }
                }
            }
            Action::Install => {
                let Some(version) = self.releases.available.clone() else {
                    return false;
                };
                if self.pending || self.dialog != Dialog::Release || self.update_blocker().is_some()
                {
                    return false;
                }
                self.pending = true;
                self.error.clear();
                self.releases.progress = Some(0);
                let progress = link.callback(|n| Msg::Release(Action::Progress(n)));
                spawn_local(async move {
                    if let Err(e) = bridge::install_update(&version, progress).await {
                        link.send_message(Msg::Release(Action::Failed(e)));
                    }
                });
            }
            Action::Progress(percent) => {
                if self.releases.progress.is_none() {
                    return false;
                }
                self.releases.progress = Some(percent.min(100));
            }
            Action::Failed(message) => {
                self.pending = false;
                self.releases.progress = None;
                self.failure(ctx, message);
            }
        }
        true
    }

    fn update_blocker(&self) -> Option<&'static str> {
        if self.live.running() || self.live.busy() {
            Some("Перед установкой отключитесь от сервера.")
        } else if self.live.test.is_some() || !self.live.updating.is_empty() || self.updating {
            Some("Дождитесь окончания проверок и обновления подписок.")
        } else if self.route_dirty
            || self.settings != self.data.settings
            || self.port != self.settings.port.to_string()
            || self.mtu != self.settings.mtu.to_string()
        {
            Some("Сохраните или отмените незавершённые изменения перед установкой.")
        } else {
            None
        }
    }

    pub(super) fn update_row(&self, ctx: &Ctx) -> Html {
        let r = &self.releases;
        let mut detail = if r.checked {
            "Установлена последняя версия.".to_owned()
        } else {
            "Проверка при запуске и каждые 4 часа.".to_owned()
        };
        if let Some(version) = &r.available {
            detail = format!("Доступна версия {version}.");
        }
        if let Some(message) = &r.error {
            detail = message.clone();
        }
        if r.checking {
            detail = "Проверяем новые версии на GitHub…".into();
        }
        let button = if r.available.is_some() {
            html! {<button class="button primary compact" type="button" disabled={self.pending||r.checking}
            onclick={open(ctx,Dialog::Release)}>{icon("download")}{"Обновить"}</button>}
        } else {
            html! {<button class="button secondary compact" type="button" disabled={r.checking||self.pending}
                onclick={ctx.link().callback(|_|Msg::Release(Action::Check(true)))}>
                {loading(r.checking,"refresh-cw")}{"Проверить обновления"}
            </button>}
        };
        html! {<div class="surface fields app-release" aria-live="polite">
            {field_row(&format!("Chuma {VERSION}"),&detail,button)}
        </div>}
    }

    pub(super) fn update_dialog(&self, ctx: &Ctx) -> Html {
        let version = self.releases.available.as_deref().unwrap_or_default();
        let blocker = self.update_blocker();
        html! {<div class="stack">
            <p class="lead">{format!("Chuma {version} загрузится с GitHub. После проверки подписи приложение установит обновление и перезапустится. Подписки и настройки сохранятся.")}</p>
            if let Some(percent)=self.releases.progress {
                <div role="status" class="stack">
                    <span>{if percent>=100 {"Запускаем установщик…".to_string()}else if percent==0{"Начинаем загрузку…".to_string()}else{format!("Загрузка · {percent}%")}}</span>
                    <div class="progress"><div style={format!("width:{percent}%")}/></div>
                </div>
            } else if let Some(reason)=blocker {
                <div class="info-line">{icon("info")}<span>{reason}</span></div>
            }
            <div class="buttons">
                <button class="button secondary" type="button" disabled={self.pending} onclick={ctx.link().callback(|_|Msg::Close)}>{"Позже"}</button>
                <button class="button primary" type="button" disabled={self.pending||blocker.is_some()||version.is_empty()}
                    onclick={ctx.link().callback(|_|Msg::Release(Action::Install))}>{loading(self.pending,"download")}{"Установить и перезапустить"}</button>
            </div>
        </div>}
    }
}
