use super::*;
mod manual;

impl App {
    pub(super) fn modal(&self, ctx: &Ctx) -> Html {
        let d = &self.dialog;
        let (heading,content)=match d{
            Dialog::None=>return Html::default(),
            Dialog::Release=>("Обновление Chuma",self.update_dialog(ctx)),
            Dialog::Sources=>("Источники",self.sources(ctx)),
            Dialog::Import=>(if self.form.import.source.is_some(){"Заменить ссылку"}else{"Новый источник"},self.import_form(ctx)),
            Dialog::Preview=>("Проверка импорта",self.preview(ctx)),
            Dialog::Server(id)=>("Параметры сервера",self.details(ctx,id)),
            Dialog::Export(id,kind)=>(match kind{ExportKind::Json=>"Конфигурация сервера",ExportKind::Link=>"Ссылка на сервер",ExportKind::Qr=>"QR-код сервера",ExportKind::Configuration=>"Конфигурация sing-box"},self.share(ctx,id,kind)),
            Dialog::Rename(id)=>("Переименовать сервер",self.rename(ctx,id)),
            Dialog::EditSource(id)=>("Параметры группы",self.edit_source(ctx,id)),
            Dialog::DeleteSource(id)=>("Удалить группу?",self.confirm(ctx,&format!("Из списка исчезнет группа «{}» вместе с её серверами. Подписка у провайдера останется активной.",self.data.source(id).map(|g|g.name.as_str()).unwrap_or_default()),Request::DeleteSource{id:id.clone()},"Удалить",After::Close)),
            Dialog::DeleteServers(ids)=>("Удалить выбранные серверы?",self.confirm(ctx,&format!("Будет удалено — {}. Серверы из подписок могут вернуться при следующем обновлении.",server_count(ids.len())),Request::DeleteServers{ids:ids.clone()},"Удалить",After::Close)),
            Dialog::Test(ids)=>("Проверить серверы",self.test_dialog(ctx,ids)),
            Dialog::Backup(restore)=>(if *restore{"Восстановить из копии"}else{"Новая резервная копия"},self.backup(ctx,*restore)),
            Dialog::ConfirmRestore=>("Заменить текущие профили?",self.confirm(ctx,"Все локальные группы, подписки, правила и настройки будут заменены данными из файла. Автоподключение будет выключено.",Request::Restore{password:self.form.password.clone(),encoded:self.form.backup.clone()},"Восстановить",After::Imported)),
            Dialog::Rule(i)=>(if i.is_some(){"Изменить правило"}else if self.form.rule.as_ref().is_some_and(|r|r.kind==RuleKind::Process){"Добавить приложения"}else{"Добавить правило"},self.rule_form(ctx,*i)),
            Dialog::AddRoute=>("Новый профиль маршрутов",self.new_route(ctx)),
            Dialog::RouteProfiles=>("Профили маршрутов",self.profile_options(ctx)),
            Dialog::DeleteRoute=>("Убрать профиль маршрутов?",self.remove_route(ctx)),
            Dialog::RouteJson=>("Профили маршрутов · JSON",self.routes_json(ctx)),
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
                <button type="button" class="icon-btn" aria-label="Закрыть диалог" onclick={ctx.link().callback(|_|Msg::Close)} disabled={self.pending}>{icon("x")}</button>
            </div>
            <div class="modal-body">
                if !self.error.is_empty(){<div role="alert" class="warning">{icon("triangle-alert")}<span>{&self.error}</span></div>}
                {content}
            </div>
            {self.toast(ctx)}
        </dialog>}
    }
    pub(super) fn cancel(&self, ctx: &Ctx) -> Html {
        html! {<button class="button secondary" type="button" disabled={self.pending} onclick={ctx.link().callback(|_|Msg::Close)}>{"Отмена"}</button>}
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
            <label class="field"><span>{"Обновление"}</span><select class="input" aria-label="Обновление" {onchange}>
                {for [(0,"Вручную"),(1,"Каждый час"),(3,"Раз в 3 часа"),(6,"Раз в 6 часов"),(12,"Раз в 12 часов"),(24,"Каждый день"),(72,"Раз в 3 дня"),(168,"Раз в неделю")].into_iter().map(|(h,title)|html!{
                    <option value={h.to_string()} selected={h==n}>{title}</option>
                })}
                if import{<option value={u16::MAX.to_string()} selected={n==u16::MAX}>{"Как у провайдера"}</option>}
                if n!=u16::MAX && ![0,1,3,6,12,24,72,168].contains(&n){<option selected=true value={n.to_string()}>{format!("Раз в {n} ч")}</option>}
            </select></label>
            <label class="field"><span>{"User-Agent"}</span><input type="text" class="input" value={agent.clone()} placeholder="Chuma" maxlength="256" oninput={ctx.link().callback(move|e|edit(move|a|{
                if import{a.form.import.agent=int_value(e)}else{a.form.agent=int_value(e)}
            }))}/></label>
        </div>}
    }

    fn import_form(&self, ctx: &Ctx) -> Html {
        let f = &self.form;
        let i = &f.import;
        let tab = |num: u8, name: &'static str| {
            html! {<button type="button" class={classes!("tab",(if i.remote{0}else if f.manual{2}else{1}==num).then_some("current"))}
            onclick={click(ctx,move|a|{
                a.form.import.remote=num==0;a.form.manual=num==2;a.error.clear();
                if num==2&&a.form.method.is_empty(){a.form.method="vless".into();a.form.port="443".into();a.form.tls=true;}
            })}>{name}</button>}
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
                    {tab(0,"Подписка")}{tab(1,"Конфигурация")}{tab(2,"Вручную")}
                </div>
            }else{
                <p class="lead">{format!("Новая ссылка для группы «{}». Перед заменой вы увидите список серверов.",i.name)}</p>
            }
            if i.remote{
                <label class="field"><span>{"Ссылка на подписку"}</span>
                    <div class="input-icon">{icon("link-2")}<input id="subscription-url" type="text" autocomplete="off" data-focus="true" placeholder={if i.source.is_some(){"https://…"}else{"https:// или vless://"}} required=true spellcheck="false"
                        value={i.content.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.import.content=int_value(e)))}/>
                    </div>
                </label>
                if i.downloads() {{self.hours(ctx,true)}}else{<p class="lead">{"Прямая ссылка на сервер. Проверка пройдёт локально."}</p>}
                if i.content.starts_with("http://"){<p class="error-text">{"HTTP передаёт ссылку без шифрования. Используйте HTTPS, если он доступен."}</p>}
            }else if f.manual{
                {self.manual(ctx)}
            }else{
                <label class="field"><span>{"Ссылка или конфигурация"}</span>
                    <textarea class="input code" data-focus="true" spellcheck="false" rows="6" required=true placeholder={"vless://…\ntrojan://…\n\nJSON, Base64, Clash YAML, WireGuard или OpenVPN"}
                        value={i.content.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.import.content=text_value(e)))}/>
                </label>
            }
            if !f.manual{
                <div class="inline-actions">
                    <button class="text-btn" type="button" onclick={ctx.link().callback(|_|Msg::Paste)}>{icon("clipboard-paste")}{"Вставить"}</button>
                    <button class="text-btn" type="button" onclick={Callback::from(|_|file_picker("import-file"))}>{icon("file-up")}{"Из файла"}</button>
                    <button class="text-btn" type="button" onclick={Callback::from(|_|file_picker("qr-file"))}>{icon("qr-code")}{"QR-код"}</button>
                </div>
            }
            <div class="buttons">{self.cancel(ctx)}
                <button class="button primary" disabled={self.pending||!can_submit} type="submit">{if self.pending{spin()}else{Html::default()}}{"Проверить"}</button>
            </div>
        </form>}
    }
    fn eye(&self, ctx: &Ctx) -> Html {
        html! {<button type="button" class="icon-btn" aria-label={if self.form.show{"Скрыть"}else{"Показать"}} onclick={click(ctx,|a|a.form.show = !a.form.show)}>
            {icon(if self.form.show{"eye-off"}else{"eye"})}
        </button>}
    }

    fn preview(&self, ctx: &Ctx) -> Html {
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
            {self.input_name(ctx,"Название группы")}
            if let Some(host)=&p.host{<p class="footnote">{host}</p>}
            <div class="preview-box">
                <h3>{server_count(p.count)}</h3>
                <p>{p.protocols.iter().map(|(name,n)|format!("{name} × {n}")).collect::<Vec<_>>().join(" · ")}</p>
                <div class="sample-list">
                    {for p.sample.iter().map(|title|html!{<span>{title}</span>})}
                    if p.count>p.sample.len(){<small>{format!("И ещё {}",p.count-p.sample.len())}</small>}
                </div>
                if p.skipped>0||p.duplicates>0{<p>{format!("Пропущено — {} · повторов — {}",p.skipped,p.duplicates)}</p>}
                if let Some(usage)=&p.usage {{sources::usage_ui(usage)}}
            </div>
            {for p.warnings.iter().map(|s|html!{<p class="footnote">{s}</p>})}
            <div class="buttons">
                <button class="button secondary" type="button" disabled={self.pending} onclick={back}>{"Назад"}</button>
                <button type="submit" class="button primary" disabled={self.pending||self.form.name.trim().is_empty()}>{loading(self.pending,"check")}{"Сохранить"}</button>
            </div>
        </form>}
    }
    fn details(&self, ctx: &Ctx, id: &str) -> Html {
        let Some(p) = self.data.server(id) else {
            return html! {<p>{"Сервер больше не доступен."}</p>};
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
                <button type="button" class="icon-btn" title="Переименовать" aria-label="Переименовать" onclick={open(ctx,Dialog::Rename(id.into()))}>{icon("pencil")}</button>
            </div>
            <div class="detail-lines">
                {row("Группа",group.map(|g|g.name.clone()).unwrap_or_default())}
                {row("Адрес",format!("{} · {}",p.host,p.port))}
                {row("Протокол",protocol(p))}
                {row("Транспорт",p.transport.clone())}
                if let Some(n)=p.latency { {row(if p.tested==Some(TestKind::Tcp){"Задержка TCP"}else{"Задержка URL"},if n<0{"Нет ответа".into()}else{format!("{n} мс")})} }
                if let Some(n)=p.bytes_per_s { {row("Скорость",format!("{}/с",bytes(n)))} }
            </div>
            if p.insecure{<div class="warning">{icon("triangle-alert")}{"Отключена проверка TLS"}</div>}
            <div class="action-grid">
                {action(ExportKind::Json,"braces","Конфигурация")}
                {action(ExportKind::Link,"link-2","Ссылка")}
                {action(ExportKind::Qr,"qr-code","QR-код")}
                <button type="button" class="button secondary" onclick={open(ctx,Dialog::Test(vec![id.into()]))}>{icon("gauge")}{"Проверка"}</button>
                <button type="button" class="button secondary" onclick={cmd(ctx,Request::Duplicate{id:id.into()},After::Close)}>{icon("copy")}{"Создать копию"}</button>
                if !p.protocol.contains("Xray"){{action(ExportKind::Configuration,"file-json","Файл sing-box")}}
            </div>
            <div class="buttons">
                <button type="button" class="text-btn danger-text push" disabled={active} onclick={open(ctx,Dialog::DeleteServers(vec![id.into()]))}>{icon("trash-2")}{"Удалить"}</button>
                if self.live.running(){
                    <button class="button primary" disabled={active} onclick={cmd(ctx,Request::Select{id:id.into()},After::Close)}>{"Выбрать"}</button>
                }else{
                    <button class="button primary" disabled={self.pending||self.live.busy()} onclick={cmd(ctx,Request::Connect{id:id.into()},After::Close)}>{icon("power")}{"Подключить"}</button>
                }
            </div>
        </div>}
    }

    fn share(&self, ctx: &Ctx, id: &str, kind: &ExportKind) -> Html {
        let local = self
            .data
            .server(id)
            .and_then(|p| self.data.source(&p.source))
            .is_some_and(|g| g.host.is_none());
        let editable = local && *kind == ExportKind::Json;
        let code = &self.form.body;
        html! {<div class="stack">
            <div class="warning">{icon("lock-keyhole")}<span>{"Здесь есть данные для подключения. Передавайте их только тем, кому доверяете."}</span></div>
            if *kind==ExportKind::Qr{
                <div class="qr"><img src={code.clone()} alt="QR-код для импорта сервера"/></div>
                <div class="center"><button type="button" class="button secondary" onclick={cmd(ctx,Request::Export{id:id.into(),kind:ExportKind::Link},After::ServerText(id.into(),ExportKind::Link))}>{icon("link-2")}{"Показать ссылку"}</button></div>
            }else{
                <textarea class="input code" aria-label="Данные профиля" spellcheck="false" rows={if *kind==ExportKind::Link{"4"}else{"14"}} readonly={!editable} value={code.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.body=text_value(e)))}/>
                if !local&&*kind==ExportKind::Json{<p class="footnote">{"Чтобы изменить профиль из подписки, создайте его локальную копию."}</p>}
            }
            <div class="buttons">
                <button type="button" class="text-btn push" onclick={open(ctx,Dialog::Server(id.into()))}>{icon("arrow-left")}{"К серверу"}</button>
                if *kind!=ExportKind::Qr{{copy_button(ctx,code.clone(),"Копировать")}}
                if editable{<button class="button primary" disabled={self.pending} onclick={cmd(ctx,Request::EditServer{id:id.into(),json:code.clone()},After::Close)}>{"Сохранить"}</button>}
            </div>
        </div>}
    }

    fn rename(&self, ctx: &Ctx, id: &str) -> Html {
        let request = Request::Rename {
            id: id.to_owned(),
            name: self.form.name.clone(),
        };
        html! {<form class="stack" onsubmit={ctx.link().callback(move|event:SubmitEvent|{event.prevent_default();Msg::Send(request.clone(),After::Close)})}>
            {self.input_name(ctx,"Имя сервера")}
            <div class="buttons">{self.cancel(ctx)}
                <button type="submit" class="button primary" disabled={self.pending||self.form.name.trim().is_empty()}>{"Сохранить"}</button>
            </div>
        </form>}
    }
    fn edit_source(&self, ctx: &Ctx, id: &str) -> Html {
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
            {self.input_name(ctx,"Название группы")}
            if let Some(host)=&g.host{
                {self.hours(ctx,false)}
                <div class="between"><span class="subtle">{host}</span><button type="button" class="text-btn" onclick={change}>{icon("link-2")}{"Заменить ссылку"}</button></div>
            }
            <div class="buttons">{self.cancel(ctx)}<button type="submit" class="button primary" disabled={self.pending||self.form.name.trim().is_empty()}>{"Сохранить"}</button></div>
        </form>}
    }
    fn test_dialog(&self, ctx: &Ctx, ids: &[String]) -> Html {
        let test = |kind: TestKind, ico: &str, label: &str, help: &str| {
            html! {
                <button type="button" class="import-row" disabled={self.live.test.is_some()||self.pending} onclick={cmd(ctx,Request::Test{ids:ids.to_vec(),kind},After::Test)}>
                    <span class="square-ico">{icon(ico)}</span><span class="row-desc"><strong>{label.to_owned()}</strong><small>{help.to_owned()}</small></span>{chevron()}
                </button>
            }
        };
        html! {<div class="stack">
            <p class="lead">{format!("В выборке — {}.",server_count(ids.len()))}</p>
            <div class="import-list surface">
                {test(TestKind::Tcp,"zap","Задержка TCP","Проверяет доступность порта. Пропускает UDP и QUIC.")}
                {test(TestKind::Url,"globe","Запрос через сервер","Проверяет доступ к адресу из настроек.")}
                {test(TestKind::Speed,"gauge","Скорость загрузки","До 5 МБ с Cloudflare на каждый сервер.")}
            </div>
            <p class="footnote">{"URL и скорость проверяются по отдельности для каждого сервера без цепочки и пользовательских правил."}</p>
        </div>}
    }
    fn backup(&self, ctx: &Ctx, restore: bool) -> Html {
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
                <button type="button" class="button secondary" onclick={Callback::from(|_|file_picker("backup-file"))}>{icon("folder-open")}{if self.form.backup_name.is_empty(){"Выберите файл .chuma".into()}else{self.form.backup_name.clone()}}</button>
            }else{
                <p class="lead">{"В копию войдут настройки, подписки и ключи серверов. Сохраните пароль в надёжном месте — восстановить его нельзя."}</p>
            }
            <label class="field"><span>{"Пароль резервной копии"}</span><div class="input-icon">
                <input type={if self.form.show{"text"}else{"password"}} data-focus="true" autocomplete="new-password" placeholder="Не менее 10 символов" value={self.form.password.clone()}
                    oninput={ctx.link().callback(|e|edit(move|a|a.form.password=int_value(e)))}/>
                {self.eye(ctx)}
            </div></label>
            <div class="buttons">{self.cancel(ctx)}
                <button class="button primary" disabled={self.pending||self.form.password.chars().count()<10||(restore&&self.form.backup.is_empty())} onclick={action}>
                    {if self.pending{spin()}else{Html::default()}}{if restore{"Продолжить"}else{"Создать копию"}}
                </button>
            </div>
        </div>}
    }

    fn new_route(&self, ctx: &Ctx) -> Html {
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
        html! {<div class="stack">{self.input_name(ctx,"Название профиля")}
            <div class="buttons">{self.cancel(ctx)}<button type="button" class="button primary" disabled={self.form.name.trim().is_empty()} onclick={add}>{"Создать"}</button></div>
        </div>}
    }
    fn remove_route(&self, ctx: &Ctx) -> Html {
        let remove = click(ctx, |a| {
            if a.routing.profiles.len() > 1 {
                a.routing.profiles.retain(|p| p.id != a.routing.selected);
                a.routing.selected = a.routing.profiles[0].id.clone();
                a.route_dirty = true;
            }
            a.close();
        });
        html! {<><p class="lead">{"Профиль и его правила будут удалены после сохранения изменений."}</p>
            <div class="buttons">{self.cancel(ctx)}<button type="button" class="button primary" onclick={remove}>{"Убрать"}</button></div>
        </>}
    }
    fn routes_json(&self, ctx: &Ctx) -> Html {
        let read = click(ctx, |a| {
            match serde_json::from_str::<Routing>(&a.form.body) {
                Ok(r) if r.active().is_some() => {
                    a.routing = r;
                    a.route_dirty = true;
                    a.close();
                }
                _ => a.error = "Проверьте синтаксис и идентификатор активного профиля.".into(),
            }
        });
        html! {<div class="stack">
            <p class="footnote">{"Формат Chuma. Импорт заменит список профилей после сохранения."}</p>
            <textarea class="input code" spellcheck="false" aria-label="JSON маршрутов" rows="14" value={self.form.body.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.body=text_value(e)))}/>
            <div class="buttons">{copy_button(ctx,self.form.body.clone(),"Копировать")}<button class="button primary" onclick={read}>{"Применить к черновику"}</button></div>
        </div>}
    }
}
