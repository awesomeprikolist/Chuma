use super::*;
mod manual;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ImportTab {
    Subscription,
    Configuration,
    Manual,
}

impl App {
    pub(super) fn set_import_tab(&mut self, tab: ImportTab) {
        self.form.import.remote = tab == ImportTab::Subscription;
        self.form.manual = tab == ImportTab::Manual;
        self.error.clear();
        if self.form.manual && self.form.method.is_empty() {
            self.form.method = "vless".into();
            self.form.port = "443".into();
            self.form.tls = true;
        }
    }

    pub(super) fn modal(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let d = &self.dialog;
        let update_title;
        let (heading, content) = match d {
            Dialog::None => return Html::default(),
            Dialog::Release => {
                update_title =
                    lang.update_title(self.releases.available.as_deref().unwrap_or_default());
                (update_title.as_str(), self.update_dialog(ctx))
            }
            Dialog::Sources => (lang.sources(), self.sources(ctx)),
            Dialog::Import => (
                if self.form.import.source.is_some() {
                    lang.replace_link()
                } else {
                    lang.new_source()
                },
                self.import_form(ctx),
            ),
            Dialog::Preview => (lang.import_preview(), self.preview(ctx)),
            Dialog::Server(id) => (lang.server_details(), self.details(ctx, id)),
            Dialog::Export(id, kind) => (
                match kind {
                    ExportKind::Json => lang.server_config(),
                    ExportKind::Link => lang.server_link(),
                    ExportKind::Qr => lang.server_qr(),
                    ExportKind::Configuration => lang.sing_box_config(),
                },
                self.share(ctx, id, kind),
            ),
            Dialog::Rename(id) => (lang.rename_server(), self.rename(ctx, id)),
            Dialog::EditSource(id) => (lang.group_settings(), self.edit_source(ctx, id)),
            Dialog::DeleteSource(id) => (
                lang.delete_group(),
                self.confirm(
                    ctx,
                    &lang.delete_group_hint(
                        self.data
                            .source(id)
                            .map(|g| g.name.as_str())
                            .unwrap_or_default(),
                    ),
                    Request::DeleteSource { id: id.clone() },
                    lang.delete(),
                    After::Close,
                ),
            ),
            Dialog::DeleteServers(ids) => (
                lang.delete_servers(),
                self.confirm(
                    ctx,
                    &lang.delete_servers_hint(lang.server_count(ids.len())),
                    Request::DeleteServers { ids: ids.clone() },
                    lang.delete(),
                    After::Close,
                ),
            ),
            Dialog::Test(ids) => (lang.test_servers(), self.test_dialog(ctx, ids)),
            Dialog::Backup(restore) => (
                if *restore {
                    lang.restore_backup()
                } else {
                    lang.new_backup()
                },
                self.backup(ctx, *restore),
            ),
            Dialog::ConfirmRestore => (
                lang.replace_profiles(),
                self.confirm(
                    ctx,
                    lang.restore_hint(),
                    Request::Restore {
                        password: self.form.password.clone(),
                        encoded: self.form.backup.clone(),
                    },
                    lang.restore(),
                    After::Imported,
                ),
            ),
            Dialog::Rule(i) => (
                if i.is_some() {
                    lang.edit_rule()
                } else if self
                    .form
                    .rule
                    .as_ref()
                    .is_some_and(|r| r.kind == RuleKind::Process)
                {
                    lang.add_apps()
                } else {
                    lang.add_rule()
                },
                self.rule_form(ctx, *i),
            ),
            Dialog::AddRoute => (lang.new_profile(), self.new_route(ctx)),
            Dialog::RouteProfiles => (lang.routing_profiles(), self.profile_options(ctx)),
            Dialog::DeleteRoute => (lang.remove_profile(), self.remove_route(ctx)),
            Dialog::RouteJson => (lang.profiles_json(), self.routes_json(ctx)),
        };
        let wide = (matches!(d, Dialog::Import) && self.form.manual)
            || matches!(
                d,
                Dialog::Rule(_)
                    | Dialog::Sources
                    | Dialog::RouteJson
                    | Dialog::Export(_, ExportKind::Json | ExportKind::Configuration)
            );
        let oncancel = ctx.link().callback(|event: Event| {
            event.prevent_default();
            Msg::Close
        });
        let onclick = ctx.link().batch_callback(|e: MouseEvent| {
            let d = e.target()?.dyn_into::<web_sys::HtmlDialogElement>().ok()?;
            let bounds = d.get_bounding_client_rect();
            let (x, y) = (e.client_x() as f64, e.client_y() as f64);
            (x < bounds.left() || x > bounds.right() || y < bounds.top() || y > bounds.bottom())
                .then_some(Msg::Close)
        });
        html! {<dialog class={classes!("modal",wide.then_some("wide"))} ref={self.dialog_ref.clone()} aria-labelledby="modal-heading" {oncancel} {onclick}>
            <div class="modal-head">
                if matches!(self.dialog,Dialog::Import|Dialog::Preview|Dialog::Backup(_)|Dialog::ConfirmRestore){<span class="import-seal" aria-hidden="true"/>}
                <h2 id="modal-heading">{heading}</h2>
                <button type="button" class="icon-btn" aria-label={lang.close_dialog()} onclick={ctx.link().callback(|_|Msg::Close)} disabled={self.pending}>{icon("x")}</button>
            </div>
            <div class="modal-body">
                if !self.error.is_empty(){<div role="alert" class="warning">{icon("triangle-alert")}<span>{strings::feedback(lang, &self.error).to_owned()}</span></div>}
                {content}
            </div>
            {self.toast(ctx)}
        </dialog>}
    }
    pub(super) fn cancel(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        html! {<button class="button secondary" type="button" disabled={self.pending} onclick={ctx.link().callback(|_|Msg::Close)}>{lang.cancel()}</button>}
    }
    fn confirm(
        &self,
        ctx: &Ctx,
        message: &str,
        request: Request,
        label: &str,
        after: After,
    ) -> Html {
        html! {<>
            <p class="lead">{message.to_owned()}</p>
            <div class="buttons">{self.cancel(ctx)}
                <button type="button" class="button primary" disabled={self.pending} onclick={cmd(ctx,request,after)}>{label.to_owned()}</button>
            </div>
        </>}
    }
    fn input_name(&self, ctx: &Ctx, label: &str) -> Html {
        html! {<label class="field"><span>{label.to_owned()}</span>
            <input class="input" type="text" data-focus="true" value={self.form.name.clone()} maxlength="120" oninput={ctx.link().callback(|e|edit(move|a|a.form.name=int_value(e)))}/>
        </label>}
    }
    fn hours(&self, ctx: &Ctx, import: bool) -> Html {
        let lang = self.lang();
        let n = if import {
            self.form.import.refresh_hours
        } else {
            self.form.hours
        };
        let onchange = ctx.link().callback(move |event| {
            edit(move |a| {
                let t = value(event).parse().unwrap_or(0);
                if import {
                    a.form.import.refresh_hours = t
                } else {
                    a.form.hours = t
                }
            })
        });
        let agent = if import {
            &self.form.import.agent
        } else {
            &self.form.agent
        };
        html! {<div class="source-options">
            <label class="field"><span>{lang.refresh_interval()}</span><select class="input" aria-label={lang.refresh_interval()} {onchange}>
                {for [(0,lang.manual()),(1,lang.hourly()),(3,lang.every_three_hours()),(6,lang.every_six_hours()),(12,lang.every_twelve_hours()),(24,lang.daily()),(72,lang.every_three_days()),(168,lang.weekly())].into_iter().map(|(h,title)|html!{
                    <option value={h.to_string()} selected={h==n}>{title}</option>
                })}
                if import{<option value={u16::MAX.to_string()} selected={n==u16::MAX}>{lang.provider_interval()}</option>}
                if n!=u16::MAX && ![0,1,3,6,12,24,72,168].contains(&n){<option selected=true value={n.to_string()}>{lang.every_hours(n)}</option>}
            </select></label>
            <label class="field"><span>{"User-Agent"}</span><input type="text" class="input" value={agent.clone()} placeholder={lang.default_agent()} maxlength="256" oninput={ctx.link().callback(move|e|edit(move|a|{
                if import{a.form.import.agent=int_value(e)}else{a.form.agent=int_value(e)}
            }))}/></label>
        </div>}
    }

    fn import_form(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let f = &self.form;
        let i = &f.import;
        let current = if i.remote {
            ImportTab::Subscription
        } else if f.manual {
            ImportTab::Manual
        } else {
            ImportTab::Configuration
        };
        let tab = |mode: ImportTab, name: &'static str| {
            html! {<button type="button" class={classes!("tab",(current==mode).then_some("current"))}
            aria-pressed={(current==mode).to_string()} onclick={click(ctx,move|a|a.set_import_tab(mode))}>{name}</button>}
        };
        let draft = i.clone();
        let data = if f.manual {
            self.manual_json()
        } else {
            Ok(i.content.clone())
        };
        let can_submit = f.manual || !i.content.trim().is_empty();
        let onsubmit = ctx.link().callback(move |e: SubmitEvent| {
            e.prevent_default();
            let mut input = draft.clone();
            match data.clone() {
                Ok(content) => {
                    input.content = content;
                    input.remote = input.downloads();
                    Msg::Send(Request::Preview(input), After::Preview)
                }
                Err(e) => edit(move |a| a.error = e),
            }
        });
        html! {<form class="stack" {onsubmit}>
            if i.source.is_none(){
                <div class="tabs dialog-tabs">
                    {tab(ImportTab::Subscription,lang.subscription())}
                    {tab(ImportTab::Configuration,lang.configuration())}
                    {tab(ImportTab::Manual,lang.manual_entry())}
                </div>
            }else{
                <p class="lead">{lang.replace_link_hint(&i.name)}</p>
            }
            if i.remote{
                <label class="field"><span>{lang.subscription_url()}</span>
                    <div class="input-icon">{icon("link-2")}<input id="subscription-url" type="text" autocomplete="off" data-focus="true" placeholder={if i.source.is_some(){"https://…"}else{lang.url_placeholder()}} required=true spellcheck="false"
                        value={i.content.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.import.content=int_value(e)))}/>
                    </div>
                </label>
                if i.downloads() {{self.hours(ctx,true)}}else{<p class="lead">{lang.direct_link_hint()}</p>}
                if i.content.starts_with("http://"){<p class="error-text">{lang.http_warning()}</p>}
            }else if f.manual{
                {self.manual(ctx)}
            }else{
                <label class="field"><span>{lang.link_or_config()}</span>
                    <textarea class="input code" data-focus="true" spellcheck="false" rows="6" required=true placeholder={lang.config_example()}
                        value={i.content.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.import.content=text_value(e)))}/>
                </label>
            }
            if !f.manual{
                <div class="inline-actions">
                    <button class="text-btn" type="button" onclick={ctx.link().callback(|_|Msg::Paste)}>{icon("clipboard-paste")}{lang.paste()}</button>
                    <button class="text-btn" type="button" onclick={Callback::from(|_|file_picker("import-file"))}>{icon("file-up")}{lang.file_import()}</button>
                    <button class="text-btn" type="button" onclick={Callback::from(|_|file_picker("qr-file"))}>{icon("qr-code")}{lang.qr()}</button>
                </div>
            }
            <div class="buttons">{self.cancel(ctx)}
                <button class="button primary" disabled={self.pending||!can_submit} type="submit">{if self.pending{spin()}else{Html::default()}}{lang.review()}</button>
            </div>
        </form>}
    }
    fn eye(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        html! {<button type="button" class="icon-btn" aria-label={if self.form.show{lang.hide()}else{lang.show()}} onclick={click(ctx,|a|a.form.show = !a.form.show)}>
            {icon(if self.form.show{"eye-off"}else{"eye"})}
        </button>}
    }

    fn preview(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let Some(p) = &self.form.preview else {
            return Html::default();
        };
        let r = Request::Commit {
            ticket: p.ticket.clone(),
            name: self.form.name.clone(),
        };
        let back = click(ctx, |a| {
            a.dialog = Dialog::Import;
            a.error.clear();
            a.modal_changed = true;
        });
        html! {<form class="stack" onsubmit={ctx.link().callback(move|e:SubmitEvent|{e.prevent_default();Msg::Send(r.clone(),After::Imported)})}>
            {self.input_name(ctx,lang.group_name())}
            if let Some(host)=&p.host{<p class="footnote">{host}</p>}
            <div class="preview-box">
                <h3>{lang.server_count(p.count)}</h3>
                <p>{p.protocols.iter().map(|(name,n)|format!("{name} × {n}")).collect::<Vec<_>>().join(" · ")}</p>
                <div class="sample-list">
                    {for p.sample.iter().map(|title|html!{<span>{title}</span>})}
                    if p.count>p.sample.len(){<small>{lang.more_items(p.count-p.sample.len())}</small>}
                </div>
                if p.skipped>0||p.duplicates>0{<p>{lang.import_summary(p.skipped,p.duplicates)}</p>}
                if let Some(usage)=&p.usage {{sources::usage_ui(lang, usage)}}
            </div>
            {for p.warnings.iter().map(|s|html!{<p class="footnote">{s}</p>})}
            <div class="buttons">
                <button class="button secondary" type="button" disabled={self.pending} onclick={back}>{lang.back()}</button>
                <button type="submit" class="button primary" disabled={self.pending||self.form.name.trim().is_empty()}>{loading(self.pending,"check")}{lang.save()}</button>
            </div>
        </form>}
    }
    fn details(&self, ctx: &Ctx, id: &str) -> Html {
        let lang = self.lang();
        let Some(p) = self.data.server(id) else {
            return html! {<p>{lang.server_gone()}</p>};
        };
        let group = self.data.source(&p.source);
        let action = |kind: ExportKind, ico: &str, label: &str| {
            html! {
                <button type="button" class="button secondary" disabled={self.pending}
                    onclick={cmd(ctx,Request::Export{id:id.into(),kind:kind.clone()},After::ServerText(id.into(),kind))}>
                    {icon(ico)}{label.to_owned()}
                </button>
            }
        };
        let row =
            |k: &str, v: String| html! {<div><span>{k.to_owned()}</span><strong>{v}</strong></div>};
        let active = self.live.server.as_deref() == Some(id);
        html! {<div class="stack">
            <div class="detail-title">{mark(p)}<h3>{server_name(p)}</h3>
                <button type="button" class="icon-btn" title={lang.rename()} aria-label={lang.rename()} onclick={open(ctx,Dialog::Rename(id.into()))}>{icon("pencil")}</button>
            </div>
            <div class="detail-lines">
                {row(lang.group(),group.map(|g|g.name.clone()).unwrap_or_default())}
                {row(lang.address(),format!("{} · {}",p.host,p.port))}
                {row(lang.protocol(),protocol(p))}
                {row(lang.transport(),p.transport.clone())}
                if let Some(n)=p.latency { {row(if p.tested==Some(TestKind::Tcp){lang.tcp_latency()}else{lang.url_latency()},if n<0{lang.no_response().into()}else{lang.latency_ms(n)})} }
                if let Some(n)=p.bytes_per_s { {row(lang.speed(),lang.rate(lang.bytes(n)))} }
            </div>
            if p.insecure{<div class="warning">{icon("triangle-alert")}{lang.tls_disabled()}</div>}
            <div class="action-grid">
                {action(ExportKind::Json,"braces",lang.configuration())}
                {action(ExportKind::Link,"link-2",lang.link())}
                {action(ExportKind::Qr,"qr-code",lang.qr())}
                <button type="button" class="button secondary" onclick={open(ctx,Dialog::Test(vec![id.into()]))}>{icon("gauge")}{lang.test_label()}</button>
                <button type="button" class="button secondary" onclick={cmd(ctx,Request::Duplicate{id:id.into()},After::Close)}>{icon("copy")}{lang.duplicate()}</button>
                if !p.protocol.contains("Xray"){{action(ExportKind::Configuration,"file-json",lang.sing_box_file())}}
            </div>
            <div class="buttons">
                <button type="button" class="text-btn danger-text push" disabled={active} onclick={open(ctx,Dialog::DeleteServers(vec![id.into()]))}>{icon("trash-2")}{lang.delete()}</button>
                if self.live.running(){
                    <button class="button primary" disabled={active} onclick={cmd(ctx,Request::Select{id:id.into()},After::Close)}>{lang.select()}</button>
                }else{
                    <button class="button primary" disabled={self.pending||self.live.busy()} onclick={cmd(ctx,Request::Connect{id:id.into()},After::Close)}>{icon("power")}{lang.connect()}</button>
                }
            </div>
        </div>}
    }

    fn share(&self, ctx: &Ctx, id: &str, kind: &ExportKind) -> Html {
        let lang = self.lang();
        let local = self
            .data
            .server(id)
            .and_then(|p| self.data.source(&p.source))
            .is_some_and(|g| g.host.is_none());
        let editable = local && *kind == ExportKind::Json;
        let code = &self.form.body;
        html! {<div class="stack">
            <div class="warning">{icon("lock-keyhole")}<span>{lang.share_warning()}</span></div>
            if *kind==ExportKind::Qr{
                <div class="qr"><img src={code.clone()} alt={lang.qr_alt()}/></div>
                <div class="center"><button type="button" class="button secondary" onclick={cmd(ctx,Request::Export{id:id.into(),kind:ExportKind::Link},After::ServerText(id.into(),ExportKind::Link))}>{icon("link-2")}{lang.show_link()}</button></div>
            }else{
                <textarea class="input code" aria-label={lang.profile_data()} spellcheck="false" rows={if *kind==ExportKind::Link{"4"}else{"14"}} readonly={!editable} value={code.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.body=text_value(e)))}/>
                if !local&&*kind==ExportKind::Json{<p class="footnote">{lang.duplicate_hint()}</p>}
            }
            <div class="buttons">
                <button type="button" class="text-btn push" onclick={open(ctx,Dialog::Server(id.into()))}>{icon("arrow-left")}{lang.back_to_server()}</button>
                if *kind!=ExportKind::Qr{{copy_button(ctx,code.clone(),lang.copy())}}
                if editable{<button class="button primary" disabled={self.pending} onclick={cmd(ctx,Request::EditServer{id:id.into(),json:code.clone()},After::Close)}>{lang.save()}</button>}
            </div>
        </div>}
    }

    fn rename(&self, ctx: &Ctx, id: &str) -> Html {
        let lang = self.lang();
        let request = Request::Rename {
            id: id.to_owned(),
            name: self.form.name.clone(),
        };
        html! {<form class="stack" onsubmit={ctx.link().callback(move|event:SubmitEvent|{event.prevent_default();Msg::Send(request.clone(),After::Close)})}>
            {self.input_name(ctx,lang.server_name())}
            <div class="buttons">{self.cancel(ctx)}
                <button type="submit" class="button primary" disabled={self.pending||self.form.name.trim().is_empty()}>{lang.save()}</button>
            </div>
        </form>}
    }
    fn edit_source(&self, ctx: &Ctx, id: &str) -> Html {
        let lang = self.lang();
        let Some(g) = self.data.source(id) else {
            return Html::default();
        };
        let r = Request::EditSource {
            id: id.into(),
            name: self.form.name.clone(),
            refresh_hours: self.form.hours,
            agent: self.form.agent.clone(),
        };
        let s = g.clone();
        let change = click(ctx, move |a| {
            a.open(Dialog::Import);
            a.form.import = Import {
                source: Some(s.id.clone()),
                name: s.name.clone(),
                remote: true,
                refresh_hours: s.refresh_hours,
                agent: s.agent.clone(),
                content: String::new(),
            };
        });
        html! {<form class="stack" onsubmit={ctx.link().callback(move|event:SubmitEvent|{event.prevent_default();Msg::Send(r.clone(),After::Close)})}>
            {self.input_name(ctx,lang.group_name())}
            if let Some(host)=&g.host{
                {self.hours(ctx,false)}
                <div class="between"><span class="subtle">{host}</span><button type="button" class="text-btn" onclick={change}>{icon("link-2")}{lang.replace_link()}</button></div>
            }
            <div class="buttons">{self.cancel(ctx)}<button type="submit" class="button primary" disabled={self.pending||self.form.name.trim().is_empty()}>{lang.save()}</button></div>
        </form>}
    }
    fn test_dialog(&self, ctx: &Ctx, ids: &[String]) -> Html {
        let lang = self.lang();
        let test = |kind: TestKind, ico: &str, label: &str, help: &str| {
            html! {
                <button type="button" class="import-row" disabled={self.live.test.is_some()||self.pending} onclick={cmd(ctx,Request::Test{ids:ids.to_vec(),kind},After::Test)}>
                    <span class="square-ico">{icon(ico)}</span><span class="row-desc"><strong>{label.to_owned()}</strong><small>{help.to_owned()}</small></span>{chevron()}
                </button>
            }
        };
        html! {<div class="stack">
            <p class="lead">{lang.selected_servers(lang.server_count(ids.len()))}</p>
            <div class="import-list surface">
                {test(TestKind::Tcp,"zap",lang.tcp_latency(),lang.tcp_hint())}
                {test(TestKind::Url,"globe",lang.url_test(),lang.url_hint())}
                {test(TestKind::Speed,"gauge",lang.download_speed(),lang.speed_hint())}
            </div>
            <p class="footnote">{lang.test_hint()}</p>
        </div>}
    }
    fn backup(&self, ctx: &Ctx, restore: bool) -> Html {
        let lang = self.lang();
        let action = if restore {
            open(ctx, Dialog::ConfirmRestore)
        } else {
            cmd(
                ctx,
                Request::Backup {
                    password: self.form.password.clone(),
                },
                After::Backup,
            )
        };
        html! {<div class="stack">
            if restore{
                <button type="button" class="button secondary" onclick={Callback::from(|_|file_picker("backup-file"))}>{icon("folder-open")}{if self.form.backup_name.is_empty(){lang.choose_backup().into()}else{self.form.backup_name.clone()}}</button>
            }else{
                <p class="lead">{lang.backup_hint()}</p>
            }
            <label class="field"><span>{lang.backup_password()}</span><div class="input-icon">
                <input type={if self.form.show{"text"}else{"password"}} data-focus="true" autocomplete="new-password" placeholder={lang.password_hint()} value={self.form.password.clone()}
                    oninput={ctx.link().callback(|e|edit(move|a|a.form.password=int_value(e)))}/>
                {self.eye(ctx)}
            </div></label>
            <div class="buttons">{self.cancel(ctx)}
                <button class="button primary" disabled={self.pending||self.form.password.chars().count()<10||(restore&&self.form.backup.is_empty())} onclick={action}>
                    {if self.pending{spin()}else{Html::default()}}{if restore{lang.continue_button()}else{lang.duplicate()}}
                </button>
            </div>
        </div>}
    }

    fn new_route(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let add = click(ctx, |a| {
            let id = format!("user-{}", js_sys::Date::now() as u64);
            a.routing.profiles.push(Route {
                id: id.clone(),
                name: a.form.name.trim().into(),
                ..Default::default()
            });
            a.routing.selected = id;
            a.route_dirty = true;
            a.close();
        });
        html! {<div class="stack">{self.input_name(ctx,lang.profile_name())}
            <div class="buttons">{self.cancel(ctx)}<button type="button" class="button primary" disabled={self.form.name.trim().is_empty()} onclick={add}>{lang.create()}</button></div>
        </div>}
    }
    fn remove_route(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let remove = click(ctx, |a| {
            if a.routing.profiles.len() > 1 {
                a.routing.profiles.retain(|p| p.id != a.routing.selected);
                a.routing.selected = a.routing.profiles[0].id.clone();
                a.route_dirty = true;
            }
            a.close();
        });
        html! {<><p class="lead">{lang.delete_profile_hint()}</p>
            <div class="buttons">{self.cancel(ctx)}<button type="button" class="button primary" onclick={remove}>{lang.remove()}</button></div>
        </>}
    }
    fn routes_json(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let read = click(ctx, move |a| {
            match serde_json::from_str::<Routing>(&a.form.body) {
                Ok(r) if r.active().is_some() => {
                    a.routing = r;
                    a.route_dirty = true;
                    a.close();
                }
                _ => a.error = lang.json_error().into(),
            }
        });
        html! {<div class="stack">
            <p class="footnote">{lang.route_format()}</p>
            <textarea class="input code" spellcheck="false" aria-label={lang.route_json()} rows="14" value={self.form.body.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.body=text_value(e)))}/>
            <div class="buttons">{copy_button(ctx,self.form.body.clone(),lang.copy())}<button class="button primary" onclick={read}>{lang.apply_to_draft()}</button></div>
        </div>}
    }
}
