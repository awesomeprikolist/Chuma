use super::*;
use std::{borrow::Cow, rc::Rc};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Field {
    Port,
    Mtu,
    Dns,
    TestUrl,
}

fn setting(change: impl Fn(&mut Settings) + 'static) -> Msg {
    Msg::Pick(Choice::Setting(Rc::new(change)))
}

impl App {
    // Apply pending edits to the preview immediately. Only an acknowledged
    // change enters the saved snapshot, so a failed write rolls back on its own.
    pub(super) fn preferences(&self) -> Cow<'_, Settings> {
        let mut d = Cow::Borrowed(&self.data.settings);
        for choice in &self.picks {
            if let Choice::Setting(change) = choice {
                change(d.to_mut());
            }
        }
        d
    }

    // Serialize writes. Rebase each field on the latest saved settings instead
    // of submitting an old copy over a preceding icon, language or network edit.
    pub(super) fn flush_picks(&mut self, ctx: &Ctx) {
        if self.pending {
            return;
        }
        while let Some(choice) = self.picks.front().cloned() {
            let saved = &self.data.settings;
            let request = match choice {
                Choice::Language(l) if l != saved.language => Some(Request::SetLanguage(l)),
                Choice::Theme(t) if t != saved.theme => Some(Request::SetTheme(t)),
                Choice::AppIcon(i) if i != saved.app_icon => Some(Request::SetAppIcon(i)),
                Choice::Setting(ref change) => {
                    let mut next = saved.clone();
                    change(&mut next);
                    (next != *saved).then_some(Request::Configure(next))
                }
                Choice::Route(policy) => {
                    if let Some(active) = self.routing.active()
                        && active.fallback != policy
                    {
                        if self.route_dirty {
                            self.route_edit(|r| r.select_default(policy));
                            None
                        } else {
                            Some(Request::SetRouteMode {
                                profile: active.id.clone(),
                                policy,
                            })
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(request) = request {
                self.pending = true;
                let link = ctx.link().clone();
                spawn_local(async move {
                    link.send_message(Msg::Response(
                        After::Picked(choice),
                        bridge::call(request).await,
                    ))
                });
                break;
            }
            self.picks.pop_front();
        }
    }

    pub(super) fn finish_field(&mut self, ctx: &Ctx) {
        let Some((field, text)) = self.editing.take() else {
            return;
        };
        let text = text.trim().to_owned();
        self.picks
            .push_back(Choice::Setting(Rc::new(move |d| match field {
                Field::Port => d.port = text.parse().unwrap_or(0),
                Field::Mtu => d.mtu = text.parse().unwrap_or(0),
                Field::Dns => d.dns_server.clone_from(&text),
                Field::TestUrl => d.test_url.clone_from(&text),
            })));
        self.flush_picks(ctx);
    }

    fn preference_input(&self, ctx: &Ctx, field: Field, d: &Settings, disabled: bool) -> Html {
        let lang = self.lang();
        let (label, kind, class, min, max, saved) = match field {
            Field::Port => (
                lang.local_port(),
                "number",
                "input number",
                Some("1024"),
                Some("65535"),
                d.port.to_string(),
            ),
            Field::Mtu => (
                "MTU",
                "number",
                "input number",
                Some("1280"),
                Some("9000"),
                d.mtu.to_string(),
            ),
            Field::Dns => (
                lang.dns_server(),
                "text",
                "input",
                None,
                None,
                d.dns_server.clone(),
            ),
            Field::TestUrl => (
                lang.test_url(),
                "url",
                "input url",
                None,
                None,
                d.test_url.clone(),
            ),
        };
        let value = self
            .editing
            .as_ref()
            .filter(|(f, _)| *f == field)
            .map(|(_, value)| value.clone())
            .unwrap_or(saved);
        let oninput = ctx.link().callback(move |e| {
            let value = int_value(e);
            edit(move |a| a.editing = Some((field, value)))
        });
        let onkeydown = Callback::from(|e: KeyboardEvent| {
            if e.key() == "Enter" && !e.is_composing() {
                e.prevent_default();
                let _ = e
                    .target_unchecked_into::<web_sys::HtmlInputElement>()
                    .blur();
            }
        });
        html! {<input type={kind} aria-label={label} {class} {min} {max} {disabled} {value}
        {oninput} {onkeydown} onblur={ctx.link().callback(|_| Msg::FinishField)}/>}
    }

    fn app_icon_picker(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let title = lang.text("Значок приложения", "App icon");
        let options = [
            (AppIcon::Ruby, "Рубин", "Ruby"),
            (AppIcon::Burgundy, "Бургунди", "Burgundy"),
            (AppIcon::Garnet, "Гранат", "Garnet"),
            (AppIcon::Ivory, "Айвори", "Ivory"),
            (AppIcon::Onyx, "Оникс", "Onyx"),
            (AppIcon::Sapphire, "Сапфир", "Sapphire"),
            (AppIcon::Malachite, "Малахит", "Malachite"),
            (AppIcon::Plum, "Слива", "Plum"),
        ];
        html! {<>
            <h3 id="app-icon-title">{title}</h3>
            <p class="save-hint" id="app-icon-hint">{lang.text(
                "Если цвет на панели задач не меняется, открепите Chuma Connect.",
                "If the color stays the same on the taskbar, unpin Chuma Connect.",
            )}</p>
            <div class="app-icons" role="group" aria-labelledby="app-icon-title" aria-describedby="app-icon-hint">
                {for options.into_iter().map(|(variant, ru, en)| {
                    let name = lang.text(ru, en);
                    let selected = self.data.settings.app_icon == variant;
                    html! {
                        <button type="button" class="app-icon-option" aria-pressed={selected.to_string()}
                            aria-label={format!("{title} · {name}")}
                            onclick={ctx.link().callback(move |_| Msg::Pick(Choice::AppIcon(variant)))}>
                            <span class="app-icon-preview">
                                <img src={variant.asset()} alt="" draggable="false"/>
                                if selected {<span class="app-icon-check">{icon("check")}</span>}
                            </span>
                            {name}
                        </button>
                    }
                })}
            </div>
        </>}
    }

    pub(super) fn settings_page(&self, ctx: &Ctx, d: &Settings) -> Html {
        let lang = self.lang();
        let port = self.data.capabilities.suggested_port;
        let mode = Mode::desktop_default(self.data.capabilities.system_proxy);
        let restored = ctx.link().callback(move |_| {
            setting(move |old| {
                *old = Settings {
                    port,
                    mode,
                    theme: old.theme,
                    app_icon: old.app_icon,
                    language: old.language,
                    motion: old.motion,
                    autostart: old.autostart,
                    auto_connect: old.auto_connect,
                    tray: old.tray,
                    mask_hosts: old.mask_hosts,
                    ..Settings::default()
                };
            })
        });
        let locked = self.live.running() || self.live.busy();

        let caps = &self.data.capabilities;
        let tabs = [
            (Tab::General, lang.general()),
            (Tab::Network, lang.connection()),
            (Tab::More, lang.advanced()),
        ];
        let options = |(tab, name): (Tab, &'static str)| {
            html! {
                <button type="button" aria-pressed={(self.tab==tab).to_string()} class={classes!("tab",(self.tab==tab).then_some("current"))}
                    onclick={click(ctx,move|a|{
                        a.back_tab = (tab as usize) < (a.tab as usize);
                        a.tab = tab;
                    })}>{name}</button>
            }
        };
        let theme = |t: Theme, class: &str, name: &str, glyph: &str| {
            html! {
                <button type="button" class={classes!("theme-option",class.to_string(),(d.theme==t).then_some("chosen"))} onclick={ctx.link().callback(move |_|Msg::Pick(Choice::Theme(t)))} aria-pressed={(d.theme==t).to_string()}>
                    <div class="theme-sample" aria-hidden="true"><div class="sample-art"/><div class="sample-caption">{"Chuma Connect"}</div><span class="sample-dock"><i/><i/><i/><i/><i/></span></div>
                    <span>{icon(glyph)}{name.to_owned()}if d.theme==t{{icon("check")}}</span>
                </button>
            }
        };
        macro_rules! flip {
            ($name:expr,$help:expr,$key:ident,$off:expr) => {{
                let enabled = d.$key;
                field_row(
                    $name,
                    $help,
                    switch(
                        enabled,
                        $name,
                        ctx.link()
                            .callback(move |_| setting(move |s| s.$key = !enabled)),
                        $off,
                    ),
                )
            }};
        }
        let language = html! {
            <label class="locale-field">
                <span>{lang.language_label()}</span>
                <span class="picker locale-picker">
                    {icon("globe")}<span>{lang.text("Русский","English")}</span>{icon("chevron-down")}
                    <select id="ui-language" aria-label={lang.language_label()}
                        onchange={ctx.link().callback(|event| Msg::Pick(Choice::Language(
                            if value(event)=="en" {Language::English} else {Language::Russian}
                        )))}>
                        <option lang="ru" value="ru" selected={lang==Language::Russian}>{"Русский"}</option>
                        <option lang="en" value="en" selected={lang==Language::English}>{"English"}</option>
                    </select>
                </span>
            </label>
        };
        html! {<>
            {self.header(Html::default())}
            <div class="settings-bar">
                <div class="tabs page-tabs">
                    {for tabs.into_iter().map(options)}
                    <span class="tab-highlight" aria-hidden="true" style={format!("--index:{}",self.tab as usize)}>
                        {for tabs.into_iter().map(|(_,name)|html!{<span data-label={name}/>})}
                    </span>
                </div>
                if self.tab!=Tab::General {{language.clone()}}
            </div>
            <div class="settings-pane" key={self.tab as usize} data-back={self.back_tab.to_string()}>
            if self.tab==Tab::General{
                <section class="appearance" aria-labelledby="appearance-heading" aria-describedby="auto-save">
                    <div class="section-title">
                        <div>
                            <h2 id="appearance-heading">{lang.appearance_language()}</h2>
                            <p id="auto-save" class="save-hint">{icon("circle-check")}{lang.saves_automatically()}</p>
                        </div>
                        {language}
                    </div>
                    <div class="themes" role="group" aria-label={lang.theme()}>
                        {theme(Theme::Dark,"sample-dark",lang.dark(),"moon")}
                        {theme(Theme::Light,"sample-light",lang.light(),"sun")}
                        {theme(Theme::Wine,"sample-wine",lang.wine(),"wine")}
                        {theme(Theme::Auto,"sample-auto",lang.system(),"monitor")}
                    </div>
                    {self.app_icon_picker(ctx)}
                    <div class="surface fields motion-setting">
                        {flip!(lang.smooth_transitions(),lang.motion_hint(),motion,false)}
                    </div>
                </section>
                <div class="section-title"><h2>{lang.startup_window()}</h2></div>
                <div class="surface fields">
                    {flip!(lang.autostart(),"",autostart,!caps.autostart)}
                    {flip!(lang.auto_connect(),lang.auto_connect_hint(),auto_connect,false)}
                    {flip!(lang.close_to_tray(),lang.close_to_tray_hint(),tray,!caps.tray)}
                    {flip!(lang.hide_addresses(),lang.hide_addresses_hint(),mask_hosts,false)}
                </div>
                {self.update_row(ctx)}
                <p class="footnote">{format!("sing-box {}   ·   {}",caps.core.as_deref().unwrap_or("—"),caps.vault)}</p>
            }
            if self.tab==Tab::Network{
                if locked{<div class="info-line">{icon("info")}{lang.disconnect_for_network()}</div>}
                <div class="section-title"><h2>{lang.proxy_vpn()}</h2>
                    <button class="text-btn" type="button" disabled={locked||self.pending} onclick={restored} title={lang.reset_network_hint()}>{icon("rotate-ccw")}{lang.reset_defaults()}</button>
                </div>
                <div class="surface fields">
                    {field_row(lang.mode_label(),lang.mode_hint(d.mode),html!{
                        <select class="input" aria-label={lang.mode_label()} disabled={locked} onchange={ctx.link().callback(|e|{
                            let mode=Self::selected_mode(e);setting(move|s|s.mode=mode)
                        })}>
                            {self.mode_options(d.mode)}
                        </select>
                    })}
                    {field_row(lang.local_port(),lang.local_port_hint(),self.preference_input(ctx,Field::Port,d,locked))}
                    {field_row(lang.first_hop(),lang.first_hop_hint(),html!{
                        <select class="input" aria-label={lang.first_hop()} disabled={locked} onchange={ctx.link().callback(|e|{
                            let v=value(e);setting(move|s|s.via=(!v.is_empty()).then(||v.clone()))
                        })}>
                            <option value="" selected={d.via.is_none()}>{lang.no_chain()}</option>
                            {for self.data.servers.iter().filter(|s|!s.protocol.contains("Xray")).map(|p|html!{
                                <option value={p.id.clone()} selected={d.via.as_ref()==Some(&p.id)}>{&p.name}</option>
                            })}
                        </select>
                    })}
                    {flip!(lang.sniff(),lang.sniff_hint(),sniff,locked)}
                </div>
                <div class="section-title"><h2>{lang.dns_tun()}</h2>
                    <button class="button secondary compact" type="button" disabled={locked||self.pending}
                        onclick={cmd(ctx,Request::CheckTun(d.clone()),After::TunCheck(Box::new(d.clone())))}>
                        {icon("shield-check")}{lang.check_tun()}
                    </button>
                </div>
                if let Some((_,note))=self.tun_check.as_ref().filter(|(options,_)|options==d){
                    <div class="info-line tun-result" role="status">{icon("circle-check")}<span>{note}</span></div>
                }else if d.mode==Mode::Tun && !caps.elevated{
                    <div class="info-line tun-result">{icon("shield-alert")}<span>{lang.run_as_admin()}</span></div>
                }
                <div class="surface fields">
                    {field_row("DNS",lang.dns_hint(),html!{
                        <select class="input" aria-label="DNS" disabled={locked} onchange={ctx.link().callback(|e|{
                            let dns=match value(e).as_str(){"1"=>DnsMode::System,"2"=>DnsMode::Custom,"3"=>DnsMode::Cloudflare,_=>DnsMode::Remote};
                            setting(move|s|s.dns=dns)
                        })}>
                            <option value="0" selected={d.dns==DnsMode::Remote}>{lang.google_dns()}</option>
                            <option value="3" selected={d.dns==DnsMode::Cloudflare}>{lang.cloudflare_dns()}</option>
                            <option value="1" selected={d.dns==DnsMode::System}>{lang.system_dns()}</option>
                            <option value="2" selected={d.dns==DnsMode::Custom}>{lang.custom_dns()}</option>
                        </select>
                    })}
                    if d.dns==DnsMode::Custom{
                        {field_row(lang.dns_server(),lang.ip_hint(),self.preference_input(ctx,Field::Dns,d,locked))}
                    }
                    {flip!(lang.ipv6_tun(),lang.ipv6_hint(),ipv6,locked)}
                    {flip!(lang.strict_route(),lang.strict_hint(),strict_route,locked)}
                    {field_row(lang.stack(),"",html!{
                        <select class="input" aria-label={lang.stack()} disabled={locked} onchange={ctx.link().callback(|e|{
                            let stack=match value(e).as_str(){"system"=>Stack::System,"gvisor"=>Stack::Gvisor,_=>Stack::Mixed};
                            setting(move|s|s.stack=stack)
                        })}>
                            <option value="mixed" selected={d.stack==Stack::Mixed}>{"Mixed"}</option>
                            <option value="system" selected={d.stack==Stack::System}>{"System"}</option>
                            <option value="gvisor" selected={d.stack==Stack::Gvisor}>{"gVisor"}</option>
                        </select>
                    })}
                    {field_row("MTU",lang.mtu_range(),self.preference_input(ctx,Field::Mtu,d,locked))}
                </div>
            }
            if self.tab==Tab::More {
                <div class="section-title"><h2>{lang.tests_updates()}</h2></div>
                <div class="surface fields">
                    {flip!(lang.verify_connection(),lang.verify_hint(),verify_connection,false)}
                    {field_row(lang.test_url(),lang.test_url_hint(),self.preference_input(ctx,Field::TestUrl,d,locked))}
                    {field_row(lang.timeout(),lang.timeout_hint(),html!{
                        <select class="input" aria-label={lang.timeout()} disabled={locked}
                            onchange={ctx.link().callback(|e|{let n=value(e).parse().unwrap_or(5);setting(move|s|s.test_timeout=n)})}>
                            {for [1,3,5,8,10,15,20,30,45,60].into_iter().map(|n|html!{
                                <option value={n.to_string()} selected={d.test_timeout==n}>{lang.seconds(n)}</option>
                            })}
                        </select>
                    })}
                    {field_row(lang.concurrency(),lang.concurrency_hint(),html!{
                        <select class="input" aria-label={lang.concurrency()} disabled={locked}
                            onchange={ctx.link().callback(|e|{let n=value(e).parse().unwrap_or(10);setting(move|s|s.test_concurrency=n)})}>
                            {for [1,2,3,5,8,10,16,20,24,32].into_iter().map(|n|html!{
                                <option value={n.to_string()} selected={d.test_concurrency==n}>{n}</option>
                            })}
                        </select>
                    })}
                    {flip!(lang.proxy_updates(),lang.proxy_updates_hint(),update_via_proxy,false)}
                    {flip!(lang.allow_insecure(),lang.insecure_hint(),allow_insecure,locked)}
                </div>
                <div class="section-title"><h2>{lang.backup()}</h2></div>
                <div class="surface fields">
                    {field_row(lang.backup_content(),lang.backup_format(),html!{<div class="actions">
                        <button class="button secondary" onclick={open(ctx,Dialog::Backup(true))} disabled={locked}>{icon("upload")}{lang.open()}</button>
                        <button class="button secondary" onclick={open(ctx,Dialog::Backup(false))}>{icon("download")}{lang.new_backup()}</button>
                    </div>})}
                </div>
                <div class="section-title"><h2>{lang.components()}</h2></div>
                <div class="surface fields">
                    {field_row("Xray", lang.xray_hint(),html!{<span>{if caps.xray{lang.available()}else{lang.not_found()}}</span>})}
                    {field_row(lang.tun_permissions(), "",html!{<span>{if caps.elevated{lang.admin()}else{lang.standard_user()}}</span>})}
                    {field_row(lang.storage(),"",html!{<span>{&caps.vault}</span>})}
                </div>
            }
            </div>
        </>}
    }
}
