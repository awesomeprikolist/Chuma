use super::*;

impl App {
    pub(super) fn settings_page(&self, ctx: &Ctx) -> Html {
        let d = &self.settings;
        let s = &self.data.settings;
        let invalid = self.port.parse::<u16>().is_err() || self.mtu.parse::<u16>().is_err();
        let dirty =
            d != s || invalid || self.port != s.port.to_string() || self.mtu != s.mtu.to_string();
        let mut next = d.clone();
        next.port = self.port.parse().unwrap_or(0);
        next.mtu = self.mtu.parse().unwrap_or(0);
        let restored = click(ctx, |a| {
            let old = &a.settings;
            a.settings = Settings {
                port: a.data.capabilities.suggested_port,
                mode: Mode::desktop_default(a.data.capabilities.system_proxy),
                theme: old.theme,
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
            if dirty{<button class="button secondary" onclick={click(ctx,|a|a.go(Page::Settings))}>{"Отменить"}</button>}
            <button type="button" class="button primary" disabled={!dirty||self.pending} onclick={cmd(ctx,Request::Configure(next.clone()),After::Settings)}>
                {loading(self.pending,"check")}{"Сохранить"}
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
            <div class="tabs page-tabs">{options(Tab::General,"Основные")}{options(Tab::Network,"Подключение")}{options(Tab::More,"Дополнительно")}</div>
            if self.releases.available.is_some() {{self.update_row(ctx)}}
            if self.tab==Tab::General{
                <div class="section-title"><h2>{"Тема оформления"}</h2></div>
                <div class="themes">
                    {theme(Theme::Dark,"sample-dark","Тёмная","moon")}
                    {theme(Theme::Light,"sample-light","Светлая","sun")}
                    {theme(Theme::Wine,"sample-wine","Бордовая","wine")}
                    {theme(Theme::Auto,"sample-auto","Системная","monitor")}
                </div>
                <div class="section-title"><h2>{"Запуск и окно"}</h2></div>
                <div class="surface fields">
                    {flip!("Запускать при входе в систему","",autostart,!caps.autostart)}
                    {flip!("Подключаться при запуске","Используется последний выбранный сервер.",auto_connect,false)}
                    {flip!("Сворачивать в трей при закрытии","Для полного выхода используйте меню значка Chuma.",tray,!caps.tray)}
                    {flip!("Плавные переходы","Учитывают системные настройки анимации.",motion,false)}
                    {flip!("Скрывать адреса","Маскировать адреса серверов и источников в списках.",mask_hosts,false)}
                </div>
                if self.releases.available.is_none() {{self.update_row(ctx)}}
                <p class="footnote">{format!("sing-box {}   ·   {}",caps.core.as_deref().unwrap_or("—"),caps.vault)}</p>
            }
            if self.tab==Tab::Network{
                if locked{<div class="info-line">{icon("info")}{"Отключитесь, чтобы изменить сетевые параметры."}</div>}
                <div class="section-title"><h2>{"Прокси и VPN"}</h2>
                    <button class="text-btn" type="button" disabled={locked||self.pending} onclick={restored} title="Вернуть исходные параметры сети и проверок. Изменения применятся после сохранения.">{icon("rotate-ccw")}{"По умолчанию"}</button>
                </div>
                <div class="surface fields">
                    {field_row("Режим",d.mode.hint(),html!{
                        <select class="input" aria-label="Режим" disabled={locked} onchange={ctx.link().callback(|e|edit(move|a|a.settings.mode=Self::selected_mode(e)))}>
                            {self.mode_options(d.mode)}
                        </select>
                    })}
                    {field_row("Локальный порт","HTTP и SOCKS5 на 127.0.0.1",html!{
                        <input type="number" class="input number" aria-label="Локальный порт" min="1024" max="65535" disabled={locked} value={self.port.clone()}
                            oninput={ctx.link().callback(|e|edit(move|a|a.port=int_value(e)))}/>
                    })}
                    {field_row("Первый сервер цепочки","Сначала трафик идёт через этот сервер, затем через выбранный на главной странице.",html!{
                        <select class="input" aria-label="Первый сервер цепочки" disabled={locked} onchange={ctx.link().callback(|e|edit(move|a|{let v=value(e);a.settings.via=if v.is_empty(){None}else{Some(v)}}))}>
                            <option value="" selected={d.via.is_none()}>{"Без цепочки"}</option>
                            {for self.data.servers.iter().filter(|s|!s.protocol.contains("Xray")).map(|p|html!{
                                <option value={p.id.clone()} selected={d.via.as_ref()==Some(&p.id)}>{&p.name}</option>
                            })}
                        </select>
                    })}
                    {flip!("Определять домены по трафику","Для маршрутизации по домену в режиме TUN.",sniff,locked)}
                </div>
                <div class="section-title"><h2>{"DNS и адаптер TUN"}</h2>
                    <button class="button secondary compact" type="button" disabled={locked||self.pending||invalid}
                        onclick={cmd(ctx,Request::CheckTun(next.clone()),After::TunCheck(Box::new(next.clone())))}>
                        {icon("shield-check")}{"Проверить TUN"}
                    </button>
                </div>
                if let Some((_,note))=self.tun_check.as_ref().filter(|(options,_)|options==&next){
                    <div class="info-line tun-result" role="status">{icon("circle-check")}<span>{note}</span></div>
                }else if d.mode==Mode::Tun && !caps.elevated{
                    <div class="info-line tun-result">{icon("shield-alert")}<span>{"Для создания виртуального адаптера откройте Chuma от имени администратора."}</span></div>
                }
                <div class="surface fields">
                    {field_row("DNS","Для разрешения адреса самого VPN-сервера используется системный DNS.",html!{
                        <select class="input" aria-label="DNS" disabled={locked} onchange={ctx.link().callback(|e|edit(move|a|a.settings.dns=match value(e).as_str(){"1"=>DnsMode::System,"2"=>DnsMode::Custom,"3"=>DnsMode::Cloudflare,_=>DnsMode::Remote}))}>
                            <option value="0" selected={d.dns==DnsMode::Remote}>{"Google · DoH через прокси"}</option>
                            <option value="3" selected={d.dns==DnsMode::Cloudflare}>{"Cloudflare · DoH через прокси"}</option>
                            <option value="1" selected={d.dns==DnsMode::System}>{"Системный"}</option>
                            <option value="2" selected={d.dns==DnsMode::Custom}>{"Свой · UDP через прокси"}</option>
                        </select>
                    })}
                    if d.dns==DnsMode::Custom{
                        {field_row("Сервер DNS","IPv4 или IPv6",html!{<input class="input" aria-label="Сервер DNS" disabled={locked} value={d.dns_server.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.settings.dns_server=int_value(e)))}/>})}
                    }
                    {flip!("IPv6 в TUN","Добавить IPv6-адрес виртуальному адаптеру. По умолчанию включён только IPv4.",ipv6,locked)}
                    {flip!("Строгая маршрутизация TUN","Применять системные ограничения маршрутов при работающем туннеле.",strict_route,locked)}
                    {field_row("Стек TUN","",html!{
                        <select class="input" aria-label="Стек TUN" disabled={locked} onchange={ctx.link().callback(|e|edit(move|a|a.settings.stack=match value(e).as_str(){"system"=>Stack::System,"gvisor"=>Stack::Gvisor,_=>Stack::Mixed}))}>
                            <option value="mixed" selected={d.stack==Stack::Mixed}>{"Mixed"}</option>
                            <option value="system" selected={d.stack==Stack::System}>{"System"}</option>
                            <option value="gvisor" selected={d.stack==Stack::Gvisor}>{"gVisor"}</option>
                        </select>
                    })}
                    {field_row("MTU","1280–9000 байт",html!{<input class="input number" aria-label="MTU" type="number" min="1280" max="9000" value={self.mtu.clone()} disabled={locked} oninput={ctx.link().callback(|e|edit(move|a|a.mtu=int_value(e)))}/>})}
                </div>
            }
            if self.tab==Tab::More {
                <div class="section-title"><h2>{"Проверки и обновления"}</h2></div>
                <div class="surface fields">
                    {flip!("Проверять доступ при подключении","Запрос к тестовому адресу через выбранный сервер.",verify_connection,false)}
                    {field_row("Адрес проверки","Укажите адрес, который отвечает кодом 2xx.",html!{
                        <input type="url" aria-label="Адрес проверки" class="input url" disabled={locked} value={d.test_url.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.settings.test_url=int_value(e)))}/>
                    })}
                    {field_row("Время ожидания","Для одного подключения, запроса или загрузки тестового файла.",html!{
                        <select class="input" aria-label="Время ожидания" disabled={locked}
                            onchange={ctx.link().callback(|e|edit(move|a|a.settings.test_timeout=value(e).parse().unwrap_or(5)))}>
                            {for [1,3,5,8,10,15,20,30,45,60].into_iter().map(|n|html!{
                                <option value={n.to_string()} selected={d.test_timeout==n}>{format!("{n} с")}</option>
                            })}
                        </select>
                    })}
                    {field_row("Одновременные проверки","Для TCP. Через URL проверяем до трёх серверов сразу, скорость измеряем по очереди.",html!{
                        <select class="input" aria-label="Одновременные проверки" disabled={locked}
                            onchange={ctx.link().callback(|e|edit(move|a|a.settings.test_concurrency=value(e).parse().unwrap_or(10)))}>
                            {for [1,2,3,5,8,10,16,20,24,32].into_iter().map(|n|html!{
                                <option value={n.to_string()} selected={d.test_concurrency==n}>{n}</option>
                            })}
                        </select>
                    })}
                    {flip!("Обновлять подписки через прокси","Если прокси отключён, загрузка будет отложена.",update_via_proxy,false)}
                    {flip!("Разрешить профили без проверки TLS","Небезопасно. Оставьте выключенным, если провайдер не требует обратного.",allow_insecure,locked)}
                </div>
                <div class="section-title"><h2>{"Резервная копия"}</h2></div>
                <div class="surface fields">
                    {field_row("Подписки, серверы и настройки","Переносимый файл .chuma, защищённый паролем.",html!{<div class="actions">
                        <button class="button secondary" onclick={open(ctx,Dialog::Backup(true))} disabled={locked}>{icon("upload")}{"Открыть"}</button>
                        <button class="button secondary" onclick={open(ctx,Dialog::Backup(false))}>{icon("download")}{"Сохранить"}</button>
                    </div>})}
                </div>
                <div class="section-title"><h2>{"Компоненты"}</h2></div>
                <div class="surface fields">
                    {field_row("Xray", "Дополнительное ядро для XHTTP и конфигураций Xray.",html!{<span>{if caps.xray{"Доступно"}else{"Не найдено"}}</span>})}
                    {field_row("Права для TUN", "",html!{<span>{if caps.elevated{"Администратор"}else{"Обычный пользователь"}}</span>})}
                    {field_row("Хранилище","",html!{<span>{&caps.vault}</span>})}
                </div>
            }
        </>}
    }
}
