use super::*;

impl App {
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
            <div class="section-title"><h2 id="app-icon-title">{title}</h2></div>
            <div class="app-icons" role="group" aria-labelledby="app-icon-title">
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

    pub(super) fn settings_dirty(&self) -> bool {
        let saved = &self.data.settings;
        self.settings != *saved
            || self.port != saved.port.to_string()
            || self.mtu != saved.mtu.to_string()
    }

    pub(super) fn settings_page(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let d = &self.settings;
        let invalid = self.port.parse::<u16>().is_err() || self.mtu.parse::<u16>().is_err();
        let dirty = self.settings_dirty();
        let mut next = d.clone();
        next.port = self.port.parse().unwrap_or(0);
        next.mtu = self.mtu.parse().unwrap_or(0);
        let restored = click(ctx, |a| {
            let old = &a.settings;
            a.settings = Settings {
                port: a.data.capabilities.suggested_port,
                mode: Mode::desktop_default(a.data.capabilities.system_proxy),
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
            a.port = a.settings.port.to_string();
            a.mtu = a.settings.mtu.to_string();
            a.tun_check = None;
        });
        let locked = self.live.running() || self.live.busy();
        let tools = html! {<>
            if dirty{<button class="button secondary" onclick={click(ctx,|a|a.go(Page::Settings))}>{lang.discard()}</button>}
            <button type="button" class="button primary" disabled={!dirty||self.pending} onclick={cmd(ctx,Request::Configure(next.clone()),After::Settings)}>
                {loading(self.pending,"check")}{lang.save()}
            </button>
        </>};
        let caps = &self.data.capabilities;
        let options = |tab: Tab, name: &'static str| {
            html! {
                <button type="button" aria-pressed={(self.tab==tab).to_string()} class={classes!("tab",(self.tab==tab).then_some("current"))} onclick={click(ctx,move|a|a.tab=tab)}>{name}</button>
            }
        };
        let theme = |t: Theme, class: &str, name: &str, glyph: &str| {
            html! {
                <button type="button" class={classes!("theme-option",class.to_string(),(d.theme==t).then_some("chosen"))} onclick={ctx.link().callback(move |_|Msg::Pick(Choice::Theme(t)))} aria-pressed={(d.theme==t).to_string()}>
                    <div class="theme-sample" aria-hidden="true"><div class="sample-art"/><div class="sample-caption">{"Chuma"}</div><span class="sample-dock"><i/><i/><i/><i/><i/></span></div>
                    <span>{icon(glyph)}{name.to_owned()}if d.theme==t{{icon("check")}}</span>
                </button>
            }
        };
        macro_rules! flip {
            ($name:expr,$help:expr,$key:ident,$off:expr) => {
                field_row(
                    $name,
                    $help,
                    switch(
                        d.$key,
                        $name,
                        click(ctx, |a| a.settings.$key = !a.settings.$key),
                        $off,
                    ),
                )
            };
        }
        html! {<>
            {self.header(tools)}
            <div class="settings-bar">
                <div class="tabs page-tabs">{options(Tab::General,lang.general())}{options(Tab::Network,lang.connection())}{options(Tab::More,lang.advanced())}</div>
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
            </div>
            if self.tab==Tab::General{
                <div class="section-title"><h2>{lang.theme()}</h2></div>
                <div class="themes">
                    {theme(Theme::Dark,"sample-dark",lang.dark(),"moon")}
                    {theme(Theme::Light,"sample-light",lang.light(),"sun")}
                    {theme(Theme::Wine,"sample-wine",lang.wine(),"wine")}
                    {theme(Theme::Auto,"sample-auto",lang.system(),"monitor")}
                </div>
                {self.app_icon_picker(ctx)}
                <div class="section-title"><h2>{lang.startup_window()}</h2></div>
                <div class="surface fields">
                    {flip!(lang.autostart(),"",autostart,!caps.autostart)}
                    {flip!(lang.auto_connect(),lang.auto_connect_hint(),auto_connect,false)}
                    {flip!(lang.close_to_tray(),lang.close_to_tray_hint(),tray,!caps.tray)}
                    {flip!(lang.smooth_transitions(),lang.motion_hint(),motion,false)}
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
                        <select class="input" aria-label={lang.mode_label()} disabled={locked} onchange={ctx.link().callback(|e|edit(move|a|a.settings.mode=Self::selected_mode(e)))}>
                            {self.mode_options(d.mode)}
                        </select>
                    })}
                    {field_row(lang.local_port(),lang.local_port_hint(),html!{
                        <input type="number" class="input number" aria-label={lang.local_port()} min="1024" max="65535" disabled={locked} value={self.port.clone()}
                            oninput={ctx.link().callback(|e|edit(move|a|a.port=int_value(e)))}/>
                    })}
                    {field_row(lang.first_hop(),lang.first_hop_hint(),html!{
                        <select class="input" aria-label={lang.first_hop()} disabled={locked} onchange={ctx.link().callback(|e|edit(move|a|{let v=value(e);a.settings.via=if v.is_empty(){None}else{Some(v)}}))}>
                            <option value="" selected={d.via.is_none()}>{lang.no_chain()}</option>
                            {for self.data.servers.iter().filter(|s|!s.protocol.contains("Xray")).map(|p|html!{
                                <option value={p.id.clone()} selected={d.via.as_ref()==Some(&p.id)}>{&p.name}</option>
                            })}
                        </select>
                    })}
                    {flip!(lang.sniff(),lang.sniff_hint(),sniff,locked)}
                </div>
                <div class="section-title"><h2>{lang.dns_tun()}</h2>
                    <button class="button secondary compact" type="button" disabled={locked||self.pending||invalid}
                        onclick={cmd(ctx,Request::CheckTun(next.clone()),After::TunCheck(Box::new(next.clone())))}>
                        {icon("shield-check")}{lang.check_tun()}
                    </button>
                </div>
                if let Some((_,note))=self.tun_check.as_ref().filter(|(options,_)|options==&next){
                    <div class="info-line tun-result" role="status">{icon("circle-check")}<span>{note}</span></div>
                }else if d.mode==Mode::Tun && !caps.elevated{
                    <div class="info-line tun-result">{icon("shield-alert")}<span>{lang.run_as_admin()}</span></div>
                }
                <div class="surface fields">
                    {field_row("DNS",lang.dns_hint(),html!{
                        <select class="input" aria-label="DNS" disabled={locked} onchange={ctx.link().callback(|e|edit(move|a|a.settings.dns=match value(e).as_str(){"1"=>DnsMode::System,"2"=>DnsMode::Custom,"3"=>DnsMode::Cloudflare,_=>DnsMode::Remote}))}>
                            <option value="0" selected={d.dns==DnsMode::Remote}>{lang.google_dns()}</option>
                            <option value="3" selected={d.dns==DnsMode::Cloudflare}>{lang.cloudflare_dns()}</option>
                            <option value="1" selected={d.dns==DnsMode::System}>{lang.system_dns()}</option>
                            <option value="2" selected={d.dns==DnsMode::Custom}>{lang.custom_dns()}</option>
                        </select>
                    })}
                    if d.dns==DnsMode::Custom{
                        {field_row(lang.dns_server(),lang.ip_hint(),html!{<input class="input" aria-label={lang.dns_server()} disabled={locked} value={d.dns_server.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.settings.dns_server=int_value(e)))}/>})}
                    }
                    {flip!(lang.ipv6_tun(),lang.ipv6_hint(),ipv6,locked)}
                    {flip!(lang.strict_route(),lang.strict_hint(),strict_route,locked)}
                    {field_row(lang.stack(),"",html!{
                        <select class="input" aria-label={lang.stack()} disabled={locked} onchange={ctx.link().callback(|e|edit(move|a|a.settings.stack=match value(e).as_str(){"system"=>Stack::System,"gvisor"=>Stack::Gvisor,_=>Stack::Mixed}))}>
                            <option value="mixed" selected={d.stack==Stack::Mixed}>{"Mixed"}</option>
                            <option value="system" selected={d.stack==Stack::System}>{"System"}</option>
                            <option value="gvisor" selected={d.stack==Stack::Gvisor}>{"gVisor"}</option>
                        </select>
                    })}
                    {field_row("MTU",lang.mtu_range(),html!{<input class="input number" aria-label="MTU" type="number" min="1280" max="9000" value={self.mtu.clone()} disabled={locked} oninput={ctx.link().callback(|e|edit(move|a|a.mtu=int_value(e)))}/>})}
                </div>
            }
            if self.tab==Tab::More {
                <div class="section-title"><h2>{lang.tests_updates()}</h2></div>
                <div class="surface fields">
                    {flip!(lang.verify_connection(),lang.verify_hint(),verify_connection,false)}
                    {field_row(lang.test_url(),lang.test_url_hint(),html!{
                        <input type="url" aria-label={lang.test_url()} class="input url" disabled={locked} value={d.test_url.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.settings.test_url=int_value(e)))}/>
                    })}
                    {field_row(lang.timeout(),lang.timeout_hint(),html!{
                        <select class="input" aria-label={lang.timeout()} disabled={locked}
                            onchange={ctx.link().callback(|e|edit(move|a|a.settings.test_timeout=value(e).parse().unwrap_or(5)))}>
                            {for [1,3,5,8,10,15,20,30,45,60].into_iter().map(|n|html!{
                                <option value={n.to_string()} selected={d.test_timeout==n}>{lang.seconds(n)}</option>
                            })}
                        </select>
                    })}
                    {field_row(lang.concurrency(),lang.concurrency_hint(),html!{
                        <select class="input" aria-label={lang.concurrency()} disabled={locked}
                            onchange={ctx.link().callback(|e|edit(move|a|a.settings.test_concurrency=value(e).parse().unwrap_or(10)))}>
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
                        <button class="button secondary" onclick={open(ctx,Dialog::Backup(false))}>{icon("download")}{lang.save()}</button>
                    </div>})}
                </div>
                <div class="section-title"><h2>{lang.components()}</h2></div>
                <div class="surface fields">
                    {field_row("Xray", lang.xray_hint(),html!{<span>{if caps.xray{lang.available()}else{lang.not_found()}}</span>})}
                    {field_row(lang.tun_permissions(), "",html!{<span>{if caps.elevated{lang.admin()}else{lang.standard_user()}}</span>})}
                    {field_row(lang.storage(),"",html!{<span>{&caps.vault}</span>})}
                </div>
            }
        </>}
    }
}
