use super::*;

#[derive(Default)]
pub(crate) struct Apps {
    entries: Vec<RouteApp>,
    search: String,
    request: Option<f64>,
}

impl Apps {
    fn find(&self, name: &str) -> Option<&RouteApp> {
        self.entries
            .iter()
            .find(|app| app.name.eq_ignore_ascii_case(name))
    }
    fn matches<'a>(&'a self, query: &str) -> impl Iterator<Item = &'a RouteApp> {
        self.entries.iter().filter(move |app| {
            app.name.to_lowercase().contains(query) || app.label.to_lowercase().contains(query)
        })
    }
    fn completion(&self, input: &str) -> Option<&RouteApp> {
        let q = input.trim().to_lowercase();
        if q.is_empty() || q.contains(['/', '\\', ',', ';', '\n']) {
            return None;
        }
        if let Some(app) = self.entries.iter().find(|a| {
            let name = a.name.to_lowercase();
            name == q || name.strip_suffix(".exe") == Some(&q) || a.label.to_lowercase() == q
        }) {
            return Some(app);
        }
        let mut matches = self.matches(&q);
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }
}

fn app_icon(app: Option<&RouteApp>) -> Html {
    if let Some(src) = app
        .and_then(|app| app.icon.as_ref())
        .filter(|s| s.starts_with("data:image/png;base64,"))
    {
        html! {<img class="program-icon" src={src.clone()} alt="" draggable="false"/>}
    } else {
        icon("panels-top-left")
    }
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
    fn add_named_apps(&mut self, complete: bool) {
        let Some(rule) = self.form.rule.as_mut() else {
            return;
        };
        let apps = &mut self.form.apps;
        let typed = std::mem::take(&mut apps.search);
        if complete && let Some(app) = apps.completion(&typed) {
            update_selection(rule, &app.name, true);
            self.error.clear();
            return;
        }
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
                let name = apps.find(&name).map(|app| app.name.clone()).unwrap_or(name);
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
                        for app in names {
                            update_selection(rule, &app.name, true);
                            if a.form.apps.find(&app.name).is_none() {
                                a.form.apps.entries.push(app);
                            }
                        }
                        a.form.apps.search.clear();
                    }
                    Ok(names) => a.form.apps.entries = names,
                    Err(message) => a.error = message,
                }
            }))
        });
    }

    fn applications_ui(&self, ctx: &Ctx, r: &Rule) -> Html {
        let lang = self.lang();
        let apps = &self.form.apps;
        let searching = apps.search.trim().to_lowercase();
        let filtered: Vec<_> = apps.matches(&searching).collect();
        let completion = apps.completion(&searching);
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
        let add_custom = click(ctx, |a| a.add_named_apps(false));
        let on_enter = ctx.link().batch_callback(|event: KeyboardEvent| {
            if event.key() == "Tab" && !event.shift_key() && !event.is_composing() {
                return Some(edit(|a| {
                    let apps = &mut a.form.apps;
                    if let Some(app) = apps.completion(&apps.search) {
                        apps.search = app.name.clone();
                    }
                }));
            }
            if event.key() != "Enter" || event.is_composing() {
                return None;
            }
            event.prevent_default();
            Some(edit(|a| a.add_named_apps(true)))
        });
        html! {<div class="app-picker">
            <div class="app-search">
                <label class="input-icon">{icon("search")}
                    <input type="search" data-focus="true" autocomplete="off" spellcheck="false" maxlength="8192"
                        onkeydown={on_enter} title={lang.add_by_name_hint()}
                        placeholder={lang.app_search_placeholder()} aria-label={lang.search_apps()} value={apps.search.clone()}
                        oninput={ctx.link().callback(|e|edit(move|a|a.form.apps.search=int_value(e)))}/>
                </label>
                <button type="button" class="button secondary" disabled={busy} onclick={ctx.link().callback(|_|Msg::LoadApps(true))}>{icon("folder-open")}{lang.choose_exe()}</button>
            </div>
            if !selected.is_empty(){
                <div class="app-chips">
                    {for selected.iter().map(|name|html!{
                        <button class="filter-chip" type="button" aria-label={lang.remove_named(name)} onclick={toggle(name,false)}>{app_icon(apps.find(name))}<span>{*name}</span>{icon("x")}</button>
                    })}
                </div>
            }
            <div class="between apps-label">
                <span>{lang.running_apps()}</span>
                <button class="text-btn" type="button" onclick={ctx.link().callback(|_|Msg::LoadApps(false))} disabled={busy}>{loading(busy,"refresh-cw")}{lang.update()}</button>
            </div>
            <div class="app-choices">
                {for filtered.iter().map(|app|{
                    let name=&app.name;
                    let selected=selected.iter().any(|s|s.eq_ignore_ascii_case(name));
                    let suggested=completion.is_some_and(|a|a.name==*name);
                    html!{
                        <button key={name.clone()} class={classes!("app-choice",selected.then_some("added"),suggested.then_some("suggestion"))} type="button" title={app.label.clone()} aria-label={name.clone()}
                            aria-pressed={selected.to_string()} onclick={toggle(name,!selected)}>
                            {app_icon(Some(app))}<span>{name.as_str()}</span>
                            if suggested && !selected { <kbd>{"Enter"}</kbd> }else{{icon(if selected{"check"}else{"plus"})}}
                        </button>
                    }
                })}
                if !searching.is_empty() && apps.find(&searching).is_none(){
                    <button class="app-choice manual-choice" type="button" onclick={add_custom}>
                        {icon("plus")}<span>{lang.add_named(apps.search.trim())}</span>
                    </button>
                }else if filtered.is_empty() && !busy{
                    <span class="footnote">{lang.no_apps()}</span>
                }
            </div>
            <p class="footnote">{lang.process_hint()}
                if self.data.settings.mode!=Mode::Tun {{lang.tun_hint()}}
            </p>
        </div>}
    }

    pub(crate) fn rule_form(&self, ctx: &Ctx, i: Option<usize>) -> Html {
        let lang = self.lang();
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
                (lang.domains(), "example.org, https://example.net/page")
            }
            RuleKind::Keyword => (lang.keywords(), "cdn, media"),
            RuleKind::Port => (lang.port_ranges(), "443, 8000-8100"),
            RuleKind::Cidr => (lang.subnets(), "192.168.0.0/16"),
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
                <label class="field"><span>{lang.condition()}</span><select class="input" aria-label={lang.condition()} onchange={kind_change}>
                    {for kinds.into_iter().enumerate().map(|(i,k)|html!{<option value={i.to_string()} selected={r.kind==k}>{rule_name(lang, k)}</option>})}
                </select></label>
                <label class="field"><span>{lang.action()}</span><select class="input" aria-label={lang.action()} onchange={policy_change}>{policies(lang, r.policy)}</select></label>
            </div>
            if r.kind==RuleKind::Process{
                {self.applications_ui(ctx,r)}
            }else if r.kind==RuleKind::Network{
                <div role="group" aria-label={lang.protocols()} class="tabs transport-tabs">{protocol("tcp")}{protocol("udp")}</div>
            }else{
                <label class="field"><span>{label}</span>
                    <textarea class="input code" data-focus="true" rows="4" {placeholder} spellcheck="false" value={r.values.clone()}
                        oninput={ctx.link().callback(|e|edit(move|a|if let Some(r)=&mut a.form.rule{r.values=text_value(e);a.error.clear()}))}/>
                    <small class="dim">{lang.values_hint()}
                        if matches!(r.kind,RuleKind::Suffix|RuleKind::Domain){{lang.domains_hint()}}
                    </small>
                </label>
            }
            <div class="buttons">{self.cancel(ctx)}
                <button type="button" class="button primary" disabled={self.pending||r.values.trim().is_empty()||self.form.apps.request.is_some()} onclick={submit}>
                    {if i.is_some(){lang.edit()}else{lang.add()}}
                </button>
            </div>
        </div>}
    }
}
