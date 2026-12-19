//! GitHub is checked by the native updater. The interface only handles versions
//! and progress. It cannot provide a URL, a program path or an update key.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CheckOrigin {
    Background,
    Manual,
}

#[derive(Default)]
pub(super) struct Releases {
    pub available: Option<String>,
    pub offer_pending: Option<CheckOrigin>,
    checking: bool,
    checked: bool,
    error: Option<String>,
    progress: Option<u8>,
}
pub(super) enum Action {
    Check(CheckOrigin),
    Checked(CheckOrigin, Result<Option<String>, String>),
    Install,
    Progress(u8),
    Failed(String),
}

impl App {
    // A user who explicitly asked for a result should see it immediately.
    // Installation still has its own guard, including for unsaved changes.
    pub(super) fn offer_update(&mut self) -> bool {
        let Some(origin) = self.releases.offer_pending else {
            return false;
        };
        if !self.ready
            || self.dialog != Dialog::None
            || self.pending
            || self.clipboard_pending
            || self.drag
            || doc().hidden()
        {
            return false;
        }
        let manual = origin == CheckOrigin::Manual && self.page == Page::Settings;
        if !manual
            && (self.notice.as_ref().is_some_and(|n| n.error) || self.update_blocker().is_some())
        {
            return false;
        }
        self.open(Dialog::Release);
        // The check button temporarily loses focus while the request runs.
        if manual && let Some(button) = element("app-update-action") {
            self.focus_back = Some(button);
        }
        true
    }

    pub(super) fn release_action(&mut self, ctx: &Ctx, action: Action) -> bool {
        let link = ctx.link().clone();
        match action {
            Action::Check(origin) => {
                if self.releases.checking
                    || self.releases.progress.is_some()
                    || self.dialog == Dialog::Release
                {
                    return false;
                }
                self.releases.checking = true;
                self.releases.error = None;
                spawn_local(async move {
                    let result = bridge::check_update().await;
                    link.send_message(Msg::Release(Action::Checked(origin, result)));
                });
            }
            Action::Checked(origin, result) => {
                self.releases.checking = false;
                match result {
                    Err(e) => {
                        if origin == CheckOrigin::Manual {
                            self.releases.error = Some(e);
                        }
                    }
                    Ok(version) => {
                        self.releases.checked = true;
                        if self.releases.available != version || origin == CheckOrigin::Manual {
                            self.releases.offer_pending = version.as_ref().map(|_| origin);
                        }
                        self.releases.available = version;
                        self.offer_update();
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
                let disconnect_server = if self.live.running() {
                    self.live.server.clone()
                } else {
                    None
                };
                let progress = link.callback(|n| Msg::Release(Action::Progress(n)));
                spawn_local(async move {
                    if let Err(e) =
                        bridge::install_update(&version, disconnect_server, progress).await
                    {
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
        let lang = self.lang();
        if self.live.busy() || (self.live.running() && self.live.server.is_none()) {
            Some(lang.wait_for_connection())
        } else if self.live.test.is_some() || !self.live.updating.is_empty() || self.updating {
            Some(lang.wait_for_tests())
        } else if self.route_dirty {
            Some(lang.save_routes_before_update())
        } else if self.page == Page::Settings && self.settings_dirty() {
            Some(lang.save_before_update())
        } else if !self.link.trim().is_empty() {
            Some(lang.complete_import_before_update())
        } else {
            None
        }
    }

    pub(super) fn update_row(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let r = &self.releases;
        let mut detail = if r.checked {
            lang.up_to_date().to_owned()
        } else {
            lang.update_schedule().to_owned()
        };
        if let Some(version) = &r.available {
            detail = lang.new_version(version);
        }
        if let Some(message) = &r.error {
            detail = strings::feedback(lang, message).to_owned();
        }
        if r.checking {
            detail = lang.checking_updates().into();
        }
        let (style, glyph, label, onclick) = if r.available.is_some() {
            (
                "primary",
                "download",
                lang.update(),
                open(ctx, Dialog::Release),
            )
        } else {
            (
                "secondary",
                "refresh-cw",
                lang.check_updates(),
                ctx.link()
                    .callback(|_| Msg::Release(Action::Check(CheckOrigin::Manual))),
            )
        };
        let button = html! {
            <button id="app-update-action" class={classes!("button", style, "compact")}
                type="button" disabled={self.pending || r.checking} {onclick}>
                {loading(r.checking, glyph)}{label}
            </button>
        };
        html! {<div class="surface fields app-release" aria-live="polite">
            {field_row(&format!("Chuma {VERSION}"),&detail,button)}
        </div>}
    }

    pub(super) fn update_dialog(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let blocker = self.update_blocker();
        html! {<div class="stack">
            <p class="lead">{lang.update_details()}</p>
            if let Some(percent)=self.releases.progress {
                <div role="status" class="stack">
                    <span>{if percent>=100 {lang.launching_installer().to_string()}else if percent==0{lang.starting_download().to_string()}else{lang.downloading(percent)}}</span>
                    <div class="progress"><div style={format!("width:{percent}%")}/></div>
                </div>
            } else if let Some(reason)=blocker {
                <div class="info-line">{icon("info")}<span>{reason}</span></div>
            } else if self.live.running() {
                <div class="info-line">{icon("info")}<span>{lang.disconnect_notice()}</span></div>
            }
            <div class="buttons">
                <button class="button secondary" type="button" data-focus="" disabled={self.pending} onclick={ctx.link().callback(|_|Msg::Close)}>{lang.later()}</button>
                <button class="button primary" type="button" disabled={self.pending||blocker.is_some()||self.releases.available.is_none()}
                    onclick={ctx.link().callback(|_|Msg::Release(Action::Install))}>{loading(self.pending,"download")}{if self.live.running(){lang.disconnect_and_update()}else{lang.update_now()}}</button>
            </div>
        </div>}
    }
}
