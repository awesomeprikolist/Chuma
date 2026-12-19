use super::*;

#[derive(Default)]
pub(crate) struct Apps {
    names: Vec<String>,
    search: String,
    request: Option<f64>,
}

// Rules store only executable names. Removing a chip and toggling a listed
// application update the same ordered set, including items added from disk.
fn values(list: &str) -> Vec<&str> {
    list.split([',', ';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}
fn update_selection(rule: &mut Rule, name: &str, add: bool) {
    let mut list = values(&rule.values);
    if add {
        if !list.iter().any(|q| q.eq_ignore_ascii_case(name)) {
            list.push(name)
        }
    } else {
        list.retain(|q| !q.eq_ignore_ascii_case(name))
    }
    rule.values = list.join("\n")
}

impl App {
    fn add_named_apps(&mut self) {
        let Some(rule) = self.form.rule.as_mut() else {
            return;
        };
        let apps = &mut self.form.apps;
        let typed = std::mem::take(&mut apps.search);
        // Keep the casing returned by Windows. Enter also accepts a pasted list
        // of absolute paths, but only executable basenames enter the rule.
        let mut selected: Vec<_> = values(&rule.values)
            .into_iter()
            .map(str::to_owned)
            .collect();
        let mut seen: HashSet<_> = selected.iter().map(|name| name.to_lowercase()).collect();
        for token in values(&typed) {
            let name = token
                .trim_matches('"')
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                continue;
            }
            let name = if name.contains('.') {
                name.to_string()
            } else {
                format!("{name}.exe")
            };
            let key = name.to_lowercase();
            if seen.insert(key.clone()) {
                let name = apps
                    .names
                    .iter()
                    .find(|app| app.to_lowercase() == key)
                    .cloned()
                    .unwrap_or(name);
                selected.push(name);
            }
        }
        rule.values = selected.join("\n");
        self.error.clear();
    }

    pub(crate) fn load_apps(&mut self, ctx: &Ctx, browse: bool) {
        if self.form.apps.request.is_some()
            || !self
                .form
                .rule
                .as_ref()
                .is_some_and(|r| r.kind == RuleKind::Process)
        {
            return;
        }
        self.error.clear();
        let token = js_sys::Date::now();
        self.form.apps.request = Some(token);
        let link = ctx.link().clone();
        spawn_local(async move {
            let reply = bridge::applications(browse).await;
            link.send_message(edit(move |a| {
                if a.form.apps.request != Some(token) {
                    return;
                }
                a.form.apps.request = None;
                let Some(rule) = a.form.rule.as_mut().filter(|r| r.kind == RuleKind::Process)
                else {
                    return;
                };
                match reply {
                    Ok(names) if browse => {
                        for name in names {
                            update_selection(rule, &name, true)
                        }
                        a.form.apps.search.clear();
                    }
                    Ok(names) => a.form.apps.names = names,
                    Err(message) => a.error = message,
                }
            }))
        });
    }

    fn applications_ui(&self, ctx: &Ctx, r: &Rule) -> Html {
        let apps = &self.form.apps;
        let searching = apps.search.trim().to_lowercase();
        let filtered: Vec<_> = apps
            .names
            .iter()
            .filter(|n| n.to_lowercase().contains(&searching))
            .collect();
        let selected = values(&r.values);
        let busy = apps.request.is_some();
        let toggle = |name: &str, on: bool| {
            let name = name.to_owned();
            click(ctx, move |a| {
                if let Some(rule) = a.form.rule.as_mut() {
                    update_selection(rule, &name, on);
                    a.error.clear()
                }
            })
        };
        let add_custom = click(ctx, App::add_named_apps);
        let on_enter = ctx.link().batch_callback(|event: KeyboardEvent| {
            if event.key() != "Enter" || event.is_composing() {
                return None;
            }
            event.prevent_default();
            Some(edit(App::add_named_apps))
        });
        html! {<div class="app-picker">
            <div class="app-search">
                <label class="input-icon">{icon("search")}
                    <input type="search" data-focus="true" autocomplete="off" spellcheck="false" maxlength="8192"
                        onkeydown={on_enter} title="Введите одно или несколько имён через запятую и нажмите Enter"
                        placeholder="Поиск или имя программы.exe" aria-label="Поиск приложений" value={apps.search.clone()}
                        oninput={ctx.link().callback(|e|edit(move|a|a.form.apps.search=int_value(e)))}/>
                </label>
                <button type="button" class="button secondary" disabled={busy} onclick={ctx.link().callback(|_|Msg::LoadApps(true))}>{icon("folder-open")}{"Выбрать .exe"}</button>
            </div>
            if !selected.is_empty(){
                <div class="app-chips">
                    {for selected.iter().map(|name|html!{
                        <button class="filter-chip" type="button" aria-label={format!("Убрать {name}")} onclick={toggle(name,false)}><span>{*name}</span>{icon("x")}</button>
                    })}
                </div>
            }
            <div class="between apps-label">
                <span>{"Открытые приложения"}</span>
                <button class="text-btn" type="button" onclick={ctx.link().callback(|_|Msg::LoadApps(false))} disabled={busy}>{loading(busy,"refresh-cw")}{"Обновить"}</button>
            </div>
            <div class="app-choices">
                {for filtered.iter().map(|name|{
                    let selected=selected.iter().any(|s|s.eq_ignore_ascii_case(name));
                    html!{
                        <button class={classes!("app-choice",selected.then_some("added"))} type="button"
                            aria-pressed={selected.to_string()} onclick={toggle(name,!selected)}>
                            {icon("panels-top-left")}<span>{name.as_str()}</span>{icon(if selected{"check"}else{"plus"})}
                        </button>
                    }
                })}
                if !searching.is_empty() && !apps.names.iter().any(|s|s.eq_ignore_ascii_case(&searching)){
                    <button class="app-choice manual-choice" type="button" onclick={add_custom}>
                        {icon("plus")}<span>{format!("Добавить «{}» по имени",apps.search.trim())}</span>
                    </button>
                }else if filtered.is_empty() && !busy{
                    <span class="footnote">{"Откройте приложение, укажите имя или выберите файл."}</span>
                }
            </div>
            <p class="footnote">{"Правило действует для всех процессов с этим именем."}
                if self.data.settings.mode!=Mode::Tun {{" Для программ без поддержки прокси используйте VPN · TUN."}}
            </p>
        </div>}
    }

    pub(crate) fn rule_form(&self, ctx: &Ctx, i: Option<usize>) -> Html {
        let Some(r) = &self.form.rule else {
            return html! {};
        };
        let kinds = [
            RuleKind::Suffix,
            RuleKind::Domain,
            RuleKind::Keyword,
            RuleKind::Cidr,
            RuleKind::Port,
            RuleKind::Process,
            RuleKind::Network,
        ];
        let kind_change = ctx.link().callback(move |event| {
            let kind = value(event)
                .parse::<usize>()
                .ok()
                .and_then(|n| kinds.get(n))
                .copied()
                .unwrap_or(RuleKind::Suffix);
            Msg::SetRuleKind(kind)
        });
        let policy_change = ctx.link().callback(move |e| {
            edit(move |a| {
                if let Some(rule) = a.form.rule.as_mut() {
                    rule.policy = to_policy(&value(e))
                }
            })
        });
        let (label, placeholder) = match r.kind {
            RuleKind::Suffix | RuleKind::Domain => {
                ("Домены или ссылки", "example.org, https://example.net/page")
            }
            RuleKind::Keyword => ("Фрагменты доменов", "cdn, media"),
            RuleKind::Port => ("Порты и диапазоны", "443, 8000-8100"),
            RuleKind::Cidr => ("IP-адреса и подсети", "192.168.0.0/16"),
            _ => ("", ""),
        };
        let protocol = |name: &'static str| {
            let checked = values(&r.values)
                .iter()
                .any(|v| v.eq_ignore_ascii_case(name));
            html! {<button class={classes!("tab",checked.then_some("current"))} aria-pressed={checked.to_string()}
            type="button" onclick={click(ctx,move|a|if let Some(r)=a.form.rule.as_mut(){update_selection(r,name,!checked)})}>{name.to_uppercase()}</button>}
        };
        let submit = cmd(ctx, Request::NormalizeRule(r.clone()), After::Rule(i));
        html! {<div class="stack">
            <div class="two-col">
                <label class="field"><span>{"Условие"}</span><select class="input" aria-label="Условие" onchange={kind_change}>
                    {for kinds.into_iter().enumerate().map(|(i,k)|html!{<option value={i.to_string()} selected={r.kind==k}>{rule_name(k)}</option>})}
                </select></label>
                <label class="field"><span>{"Действие"}</span><select class="input" aria-label="Действие" onchange={policy_change}>{policies(r.policy)}</select></label>
            </div>
            if r.kind==RuleKind::Process{
                {self.applications_ui(ctx,r)}
            }else if r.kind==RuleKind::Network{
                <div role="group" aria-label="Протоколы" class="tabs transport-tabs">{protocol("tcp")}{protocol("udp")}</div>
            }else{
                <label class="field"><span>{label}</span>
                    <textarea class="input code" data-focus="true" rows="4" {placeholder} spellcheck="false" value={r.values.clone()}
                        oninput={ctx.link().callback(|e|edit(move|a|if let Some(r)=&mut a.form.rule{r.values=text_value(e);a.error.clear()}))}/>
                    <small class="dim">{"По одному в строке или через запятую."}
                        if matches!(r.kind,RuleKind::Suffix|RuleKind::Domain){{" Из ссылок сохранится только домен."}}
                    </small>
                </label>
            }
            <div class="buttons">{self.cancel(ctx)}
                <button type="button" class="button primary" disabled={self.pending||r.values.trim().is_empty()||self.form.apps.request.is_some()} onclick={submit}>
                    {if i.is_some(){"Изменить"}else{"Добавить"}}
                </button>
            </div>
        </div>}
    }
}
