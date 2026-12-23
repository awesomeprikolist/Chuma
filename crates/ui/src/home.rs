use super::*;
use dialogs::ImportTab;

// Keep the rows shared between timer/traffic frames and modal edits. The
// snapshot handler drops this cache on every change to profiles or settings.
pub(super) struct Table {
    search: String,
    group: String,
    favorites: bool,
    sort: Sort,
    reverse: bool,
    checked: HashSet<String>,
    limit: usize,
    active: Option<String>,
    test: Option<Progress>,
    pending: bool,
    clipboard_pending: bool,
    view: Html,
}
impl Table {
    fn matches(&self, app: &App) -> bool {
        self.search == app.search
            && self.group == app.group
            && self.favorites == app.favorites
            && self.sort == app.sort
            && self.reverse == app.reverse
            && self.limit == app.limit
            && self.active.as_deref() == app.active_server_id()
            && self.test == app.live.test
            && self.pending == app.pending
            && self.clipboard_pending == app.clipboard_pending
            && self.checked == app.checked
    }
}

impl App {
    pub(super) fn home(&self, ctx: &Ctx) -> Html {
        let empty = self.data.servers.is_empty();
        if empty {
            self.welcome(ctx)
        } else {
            html! {<>
                {self.hero(ctx)}
                {self.servers(ctx)}
            </>}
        }
    }

    fn fresco(&self) -> Html {
        html! {<div class="fresco" aria-hidden="true">
            <img class="evening" src="img/chuma-evening.png" alt="" width="1962" height="801" draggable="false"/>
        </div>}
    }

    pub(super) fn mode_options(&self, mode: Mode) -> Html {
        let lang = self.lang();
        html! {<>
            if self.data.capabilities.system_proxy {
                <option value="system" selected={mode==Mode::System}>{lang.mode(Mode::System)}</option>
            }
            <option value="tun" selected={mode==Mode::Tun}>{lang.mode(Mode::Tun)}</option>
        </>}
    }

    pub(super) fn selected_mode(event: Event) -> Mode {
        if value(event) == "tun" {
            Mode::Tun
        } else {
            Mode::System
        }
    }

    fn mode_select(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let settings = self.data.settings.clone();
        let mode = settings.mode;
        let onchange = ctx.link().callback(move |event: Event| {
            let mut s = settings.clone();
            s.mode = Self::selected_mode(event);
            Msg::Send(Request::Configure(s), After::Stay)
        });
        let locked = self.live.busy() || self.live.running() || self.pending;
        html! {<label class={classes!("mode-select","picker",locked.then_some("locked"))} title={if self.live.running(){lang.disconnect_to_switch()}else{lang.mode_hint(mode)}}>
            {icon(if mode==Mode::Tun{"shield"}else{"globe"})}
            <span>{lang.mode(mode)}</span>{icon("chevron-down")}
            <select aria-label={lang.connection_mode()} {onchange} disabled={locked}>
                {self.mode_options(mode)}
            </select>
        </label>}
    }

    fn welcome(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let onsubmit = ctx.link().callback(|e: SubmitEvent| {
            e.prevent_default();
            let input = doc()
                .get_element_by_id("quick-url")
                .unwrap()
                .unchecked_into::<web_sys::HtmlInputElement>();
            let draft = auto_import(input.value());
            Msg::Send(Request::Preview(draft), After::QuickImport)
        });
        let has_input = !self.link.trim().is_empty();
        let other = if lang == Language::Russian {
            Language::English
        } else {
            Language::Russian
        };
        let switch_label = other.text("Переключить на русский", "Switch to English");
        let item = |glyph: &'static str, title: &str, hint: &str, onclick: Callback<MouseEvent>| {
            let loading_clipboard = self.clipboard_pending && glyph == "clipboard-paste";
            html! {
                <button type="button" class="import-row" aria-busy={loading_clipboard.to_string()} disabled={self.pending} {onclick} title={hint.to_string()}>
                    {loading(loading_clipboard,glyph)}<span aria-live="polite">{if loading_clipboard{lang.adding_servers()}else{title}}</span>{icon("chevron-right")}
                </button>
            }
        };
        html! {<section class="welcome">
            {self.fresco()}
            <div class="frontispiece">
                <h1>{"Chuma Connect"}</h1>
                <button class="welcome-language" type="button" lang={other.code()} aria-label={switch_label}
                    title={switch_label} disabled={self.pending} onclick={ctx.link().callback(move |_| Msg::Pick(Choice::Language(other)))}>
                    {icon("globe")}{other.text("RU","EN")}
                </button>
                <form class="quick-url" {onsubmit}>
                    <label for="quick-url">{lang.subscription_or_server()}</label>
                    <div class="address-entry">
                        <input id="quick-url" aria-label={lang.subscription_or_server()} aria-describedby="provider-link-hint" placeholder={lang.url_placeholder()} autocapitalize="off" type="text"
                            autocomplete="off" spellcheck="false" required=true readonly={self.pending} value={self.link.clone()}
                            oninput={ctx.link().callback(|e|edit(move|a|a.link=int_value(e)))}/>
                        <button class="button ts-button primary" disabled={self.pending||!has_input} type="submit">
                            if self.pending && !self.clipboard_pending {{spin()}}{lang.add()}
                        </button>
                    </div>
                    <p id="provider-link-hint">{lang.provider_link_hint()}</p>
                </form>
                <div class="import-list">
                    {item("clipboard-paste",lang.clipboard_import(),lang.clipboard_hint(),ctx.link().callback(|_|Msg::Paste))}
                    {item("folder-open",lang.file_import(),lang.file_types(),Callback::from(|_|file_picker("import-file")))}
                </div>
                if !self.data.sources.is_empty(){
                    <button class="text-btn reopen-sources" type="button" onclick={open(ctx,Dialog::Sources)}>{icon("layers")}{lang.sources()}</button>
                }
            </div>
        </section>}
    }

    fn active_server_id(&self) -> Option<&str> {
        self.live.server.as_deref().filter(|_| self.live.running())
    }

    fn next_server(&self) -> Option<&Server> {
        let current = self.active_server_id()?;
        self.data.selected_server().filter(|s| s.id != current)
    }

    fn hero(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let Some(p) = self.primary() else {
            return Html::default();
        };
        let live = &self.live;
        let status = match live.phase {
            Phase::Idle => lang.disconnected(),
            Phase::Starting => lang.connecting(),
            Phase::Failed => lang.connection_failed(),
            Phase::Verified => lang.connected(),
            Phase::Ready if live.message.is_empty() => lang.proxy_running(),
            Phase::Ready => lang.checking_connection(),
            Phase::Unverified => lang.server_unresponsive(),
            Phase::Stopping => lang.disconnecting(),
        };
        let active = live.running();
        let error = matches!(live.phase, Phase::Unverified | Phase::Failed);
        let busy = live.busy() || self.pending;
        let connect = self.connection_cmd().unwrap_or(Request::Disconnect);
        let hint = if self.data.settings.mode == Mode::Local {
            format!("127.0.0.1:{} · HTTP / SOCKS5", self.data.settings.port)
        } else {
            lang.mode_hint(self.data.settings.mode).to_string()
        };
        let name = server_name(p);
        html! {<>
            <section class={classes!("hero",active.then_some("connected"))}>
                {self.fresco()}
                <div class="hero-content">
                    <div class="hero-summary">
                        <div class={classes!("status",(live.phase==Phase::Verified).then_some("verified"),error.then_some("failure"))} title={live.message.clone()}>
                            {connection_mark(live.phase)}
                            <span role="status">{status}</span>
                            if active {<span class="timer">{duration(live.elapsed)}</span>}
                        </div>
                        if active{
                            <button class="live-capsule" type="button" title={lang.session_stats()} onclick={ctx.link().callback(|_|Msg::Go(Page::Traffic))}>
                                {icon("arrow-down")}<span>{lang.rate(lang.bytes(live.down_rate))}</span><i/>{icon("arrow-up")}<span>{lang.rate(lang.bytes(live.up_rate))}</span>
                            </button>
                        }
                    </div>
                    <h2 class={classes!((name.chars().count()>15).then_some("lengthy"),(name.chars().count()>26).then_some("very-long"))} title={name.clone()}><span key={p.id.clone()}>{name}</span></h2>
                    <div class="hero-meta" key={p.id.clone()}><span>{protocol(p)}</span><i/>
                        if let Some(ms)=p.latency.filter(|ms|*ms>=0){<span>{lang.response_ms(ms)}</span><i/>}
                        <span class="host">{if self.data.settings.mask_hosts{lang.address_hidden().into()}else{format!("{} · {}",p.host,p.port)}}</span>
                    </div>
                    <div class="hero-actions">
                        <button type="button" class={classes!("button","ts-button","connect-btn",if active{"secondary"}else{"primary"})}
                            onclick={cmd(ctx,connect,After::Stay)} disabled={busy||(!active&&self.data.capabilities.core.is_none())}
                            title="Ctrl+Enter">{icon("power")}{if active||live.phase==Phase::Stopping{lang.disconnect()}else{lang.connect()}}</button>
                        if self.data.settings.mode != Mode::Local {{self.mode_select(ctx)}}
                    </div>
                    <div class="connection-line">
                        <button type="button" class="hero-info" title={lang.mode_hint(self.data.settings.mode)}
                            onclick={if self.data.settings.mode==Mode::Local{
                                let addr=format!("127.0.0.1:{}",self.data.settings.port);
                                ctx.link().callback(move|_|Msg::Copy(addr.clone()))
                            }else{ctx.link().callback(|_|edit(|a|{a.go(Page::Settings);a.tab=Tab::Network}))}}>
                            if self.data.settings.mode==Mode::Local{{icon("copy")}}else{{icon("info")}}
                            <span>{hint}</span>
                        </button>
                    </div>
                </div>
            </section>
            if error{<div class="warning">{icon("triangle-alert")}<span>{&live.message}</span>
                if live.running(){<button class="text-btn" onclick={cmd(ctx,Request::Verify,After::Stay)}>{lang.retry()}</button>}
            </div>}
            if let Some(next)=self.next_server(){
                <div class="info-line">{icon("info")}<span>{lang.next_server(server_name(next))}</span>
                    <button class="text-btn" onclick={cmd(ctx,Request::Select{id:p.id.clone()},After::Stay)}>{lang.discard()}</button>
                </div>
            }
        </>}
    }

    fn filtered(&self) -> Vec<&Server> {
        let q = self.search.to_lowercase();
        let mut rows: Vec<_> = self
            .data
            .servers
            .iter()
            .filter(|s| {
                (!self.favorites || s.favorite)
                    && (self.group.is_empty() || self.group == s.source)
                    && (q.is_empty()
                        || [
                            s.name.as_str(),
                            &s.host,
                            &s.protocol,
                            &s.transport,
                            &s.tls,
                            self.data
                                .source(&s.source)
                                .map(|g| g.name.as_str())
                                .unwrap_or_default(),
                        ]
                        .iter()
                        .any(|v| v.to_lowercase().contains(&q)))
            })
            .collect();
        match self.sort {
            Sort::Original => {}
            Sort::Name => rows.sort_by_cached_key(|s| server_name(s).to_lowercase()),
            Sort::Latency => {
                rows.sort_by_key(|s| s.latency.filter(|n| *n >= 0).unwrap_or(i32::MAX))
            }
            Sort::Speed => rows.sort_by_key(|s| std::cmp::Reverse(s.bytes_per_s.unwrap_or(0))),
        }
        if self.reverse {
            rows.reverse()
        }
        rows
    }

    pub(super) fn retain_visible_checks(&mut self) {
        if self.checked.is_empty() {
            return;
        }
        let visible: HashSet<_> = self
            .filtered()
            .into_iter()
            .filter(|s| self.checked.contains(&s.id))
            .map(|s| s.id.clone())
            .collect();
        self.checked = visible;
    }

    fn servers(&self, ctx: &Ctx) -> Html {
        if let Some(table) = self.table.borrow().as_ref().filter(|t| t.matches(self)) {
            return table.view.clone();
        }
        let view = self.build_servers(ctx);
        self.table.replace(Some(Table {
            search: self.search.clone(),
            group: self.group.clone(),
            favorites: self.favorites,
            sort: self.sort,
            reverse: self.reverse,
            checked: self.checked.clone(),
            limit: self.limit,
            active: self.active_server_id().map(str::to_owned),
            test: self.live.test.clone(),
            pending: self.pending,
            clipboard_pending: self.clipboard_pending,
            view: view.clone(),
        }));
        view
    }

    fn action_ids(&self) -> Vec<String> {
        self.filtered()
            .into_iter()
            .filter(|p| self.checked.is_empty() || self.checked.contains(&p.id))
            .map(|p| p.id.clone())
            .collect()
    }

    fn import_options(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let editor = |tab| {
            click(ctx, move |app| {
                app.open(Dialog::Import);
                app.set_import_tab(tab);
            })
        };
        let file = |id: &'static str| {
            Callback::from(move |_| {
                close_import_options();
                file_picker(id);
            })
        };
        html! {<>
            <button type="button" class="button import-trigger" id="import-trigger" popovertarget="import-options"
                title={lang.import_methods()} disabled={self.pending}>
                {lang.add()}{icon("chevron-down")}
            </button>
            <div class="import-options" id="import-options" role="group" aria-label={lang.import_methods()} popover="auto">
                <button type="button" onclick={editor(ImportTab::Subscription)}>{icon("link-2")}{lang.subscription()}</button>
                <button type="button" onclick={editor(ImportTab::Configuration)}>{icon("file-json")}{lang.configuration()}</button>
                <button type="button" onclick={editor(ImportTab::Manual)}>{icon("pencil")}{lang.manual_entry()}</button>
                <button type="button" onclick={file("import-file")}>{icon("folder-open")}{lang.file_import()}</button>
                <button type="button" onclick={file("qr-file")}>{icon("qr-code")}{lang.qr_file()}</button>
            </div>
        </>}
    }

    fn build_servers(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let rows = self.filtered();
        let saved = self.data.servers.iter().filter(|s| s.favorite).count();
        let n = rows.len();
        let checked = !self.checked.is_empty();
        let test_count = if checked { self.checked.len() } else { n };
        let switching = self.next_server().is_some();
        // Keep one moving surface behind the rows. A filter, a sort or a
        // distant jump should never sweep through unrelated server names.
        let visible = &rows[..n.min(self.limit)];
        let position = |id: &str| visible.iter().position(|s| s.id == id);
        let highlight = self
            .data
            .selected
            .as_deref()
            .and_then(position)
            .map(|index| {
                let slide = self
                    .previous_selection
                    .as_deref()
                    .and_then(position)
                    .is_some_and(|from| from.abs_diff(index) <= 5);
                html! {<span class={classes!("server-highlight",slide.then_some("sliding"))}
                aria-hidden="true" style={format!("transform:translateY({}%)", index * 100)}/>}
            });
        let sort = |sort: Sort, text: &str| {
            html! {
                <button class={classes!("column", (self.sort==sort).then_some("sorted"))} type="button" onclick={click(ctx,move|a|{
                    if a.sort==sort{if a.reverse{a.sort=Sort::Original;a.reverse=false}else{a.reverse=true}}
                    else{a.sort=sort;a.reverse=false;}
                })}>{text.to_owned()}{icon(if self.sort!=sort{"arrow-down-up"}else if self.reverse{"arrow-down"}else{"arrow-up"})}</button>
            }
        };
        let tabs = |fav: bool, text: &str, c: usize| {
            html! {
                <button class={classes!("tab",(self.favorites==fav).then_some("current"))} aria-pressed={(self.favorites==fav).to_string()}
                    onclick={click(ctx,move|a|{a.favorites=fav;a.checked.clear();a.limit=125;})}>
                    {text.to_owned()}<span class="count">{c}</span>
                </button>
            }
        };
        let all = n > 0 && self.checked.len() == n;
        html! {<section class="servers surface">
            <div class="tools">
                <div class="tabs">{tabs(false,lang.all_servers(),self.data.servers.len())}{tabs(true,lang.favorites(),saved)}</div>
                <div class="actions">
                    <label class="input-icon field-search">{icon("search")}<input type="search" aria-label={lang.search_servers()} id="search" placeholder={lang.search()} value={self.search.clone()}
                        oninput={ctx.link().callback(|e|edit(move|a|{a.search=int_value(e);a.limit=125;a.checked.clear()}))}/></label>
                    <button class={classes!("button","secondary","source-button",(!self.group.is_empty()).then_some("tinted"))}
                        title={lang.sources_hint()} aria-label={lang.sources()} onclick={open(ctx,Dialog::Sources)}>
                        {icon("layers")}<span>{lang.sources()}</span>
                    </button>
                    if self.live.test.is_some(){
                        <button class="button compact secondary test-action" onclick={cmd(ctx,Request::CancelTest,After::Stay)}>{icon("circle-stop")}{lang.stop()}</button>
                    }else{
                        <button class="button compact secondary test-action" disabled={test_count==0} aria-describedby="test-scope"
                            title={lang.server_count(test_count)} onclick={click(ctx,|a|a.open(Dialog::Test(a.action_ids())))}>
                            {icon("gauge")}{lang.test()}<span class="test-count" aria-hidden="true">{test_count}</span>
                            <span id="test-scope" hidden=true>{lang.server_count(test_count)}</span>
                        </button>
                    }
                    <button class="button secondary paste-action" type="button" title={lang.paste_hint()} aria-keyshortcuts="Control+v" aria-busy={self.clipboard_pending.to_string()}
                        disabled={self.pending} onclick={ctx.link().callback(|_|Msg::Paste)}>{loading(self.clipboard_pending,"clipboard-paste")}{lang.paste()}</button>
                    {self.always_add(ctx)}
                    {self.import_options(ctx)}
                </div>
            </div>
            if checked || !self.group.is_empty() || self.sort==Sort::Speed {
                <div class="selection">
                    if checked {
                        <span>{lang.selected(self.checked.len())}</span>
                        <button class="text-btn" onclick={click(ctx,|a|a.open(Dialog::DeleteServers(a.action_ids())))}>{icon("trash-2")}{lang.delete()}</button>
                        <button class="text-btn" onclick={click(ctx,|a|a.checked.clear())}>{lang.deselect()}</button>
                    }
                    if let Some(g)=self.data.source(&self.group) {
                        <button class="filter-chip" onclick={click(ctx,|a|{a.group.clear();a.checked.clear()})}>{&g.name}{icon("x")}</button>
                    }
                    if self.sort==Sort::Speed {<button class="filter-chip" onclick={click(ctx,|a|a.sort=Sort::Original)}>{lang.by_speed()}{icon("x")}</button>}
                </div>
            }
            if let Some(t)=&self.live.test{
                <div class="test-progress" role="status">{progress(t.completed as f64 / t.total.max(1) as f64)}
                    <span>{lang.test_progress(t.completed,t.total,t.successful)}</span></div>
            }
            <div class="server-table">
                if n>0{
                    <div class="server-grid columns">
                        <input type="checkbox" checked={all} aria-label={lang.select_all()} onclick={click(ctx,move|a|{
                            a.checked.clear();if !all{a.checked=a.action_ids().into_iter().collect()}
                        })}/>
                        {sort(Sort::Name,lang.server())}
                        <span class="source-column">{lang.group()}</span><span>{lang.protocol()}</span>{sort(Sort::Latency,lang.latency())}
                        <span class="speed-column">{sort(Sort::Speed,lang.speed())}</span>
                        <span/>
                    </div>
                    <div class="server-list">
                        {highlight}
                        {for visible.iter().map(|s|self.row(ctx,s,switching))}
                    </div>
                    if n>self.limit{<button class="button more" onclick={click(ctx,|a|a.limit+=125)}>{lang.show_more(n-self.limit)}</button>}
                }else{
                    {hint(if self.favorites&&saved==0{lang.no_favorites()}else{lang.nothing_found()},if self.favorites&&saved==0{lang.favorites_hint()}else{lang.search_hint()},"search")}
                    <div class="center"><button class="text-btn" onclick={click(ctx,|a|a.reset_filters())}>{lang.all_servers()}</button></div>
                }
            </div>
        </section>}
    }
}

// Never return focus to a hidden option after a file picker or modal closes.
pub(super) fn close_import_options() {
    if let Some(menu) = element("import-options")
        && menu.matches(":popover-open").unwrap_or(false)
    {
        let _ = menu.hide_popover();
        focus("import-trigger");
    }
}

impl App {
    fn row(&self, ctx: &Ctx, s: &Server, switching: bool) -> Html {
        let lang = self.lang();
        let selected = self.data.selected.as_deref() == Some(&s.id);
        let active = self.active_server_id() == Some(&s.id);
        let checked = self.checked.contains(&s.id);
        let name = server_name(s);
        let id = s.id.clone();
        let select = cmd(ctx, Request::Select { id: s.id.clone() }, After::Stay);
        let click_row = select.clone();
        let info = open(ctx, Dialog::Server(id.clone()));
        let details = info.clone();
        let title = self
            .data
            .source(&s.source)
            .map(|g| g.name.clone())
            .unwrap_or_default();
        let double_id = id.clone();
        let untested = || {
            html! {
                <span class="untested" role="img" aria-label={lang.not_tested()} title={lang.not_tested()}>{"—"}</span>
            }
        };
        let latency = match s.latency {
            Some(n) if n >= 0 => {
                html! {<span class="latency measured" title={if s.tested==Some(TestKind::Tcp){lang.tcp_time()}else{lang.url_through_server()}}>
                <span class={classes!("bars",(n>120).then_some("slow"),(n>300).then_some("poor"))}><i/><i/><i/><i/></span>{lang.latency_ms(n)}</span>}
            }
            Some(_) => html! {<span class="latency error-text">{lang.no_response()}</span>},
            _ => html! {<span class="latency dim">{untested()}</span>},
        };
        html! {<div key={s.id.clone()} class={classes!("server-grid","server-row",selected.then_some("selected"),active.then_some("running"),checked.then_some("checked"))}
            onclick={Callback::from(move|e:MouseEvent|{if e.target().and_then(|t|t.dyn_into::<web_sys::Element>().ok()).is_some_and(|el|el.closest("button,input").ok().flatten().is_none()){click_row.emit(e)}})}
            oncontextmenu={Callback::from(move|e:MouseEvent|{e.prevent_default();details.emit(e)})}>
            <input type="checkbox" aria-label={lang.select_server(&name)} checked={checked} onclick={click(ctx,move|a|{if !a.checked.remove(&id){a.checked.insert(id.clone());}})}/>
            <button type="button" class="server-name" aria-pressed={selected.to_string()} title={format!("{} · {}",s.name,s.host)}
                onclick={select} ondblclick={ctx.link().callback(move|_|Msg::Open(Dialog::Server(double_id.clone())))}>
                {mark(s)}
                <span class="server-label">
                    <span>{name.clone()}</span>
                    if switching && (active || selected) {
                        <small class="server-role">{if active{lang.in_use()}else{lang.up_next()}}</small>
                    }
                </span>
                if active && !switching{<span class="active-dot" title={lang.active_server()}/>}
            </button>
            <span class="group-name source-column" title={title.clone()}>{title}</span>
            <span class="method" title={protocol(s)}>{&s.protocol}
                if !s.tls.is_empty() && s.protocol!="HTTPS"{<small>{format!(" · {}",s.tls)}</small>}
                if s.insecure{{icon("triangle-alert")}}
            </span>
            {latency}
            <span class="speed-column">
                if let Some(rate)=s.bytes_per_s {{lang.rate(lang.bytes(rate))}}
                else if s.tested==Some(TestKind::Speed) {<span class="error-text">{lang.no_response()}</span>}
                else {{untested()}}
            </span>
            <div class="row-actions">
                <button type="button" class={classes!("icon-btn","star",s.favorite.then_some("fav"))}
                    title={if s.favorite{lang.unfavorite()}else{lang.favorite()}} aria-pressed={s.favorite.to_string()} aria-label={lang.favorite_name(&name)}
                    onclick={cmd(ctx,Request::Favorite{id:s.id.clone()},After::Stay)}>{icon("star")}</button>
                <button type="button" class="icon-btn" aria-label={lang.actions_for(&name)} title={lang.server_actions()} onclick={info}>{icon("ellipsis")}</button>
            </div>
        </div>}
    }
}
