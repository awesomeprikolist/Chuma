use super::*;
pub(super) fn rule_name(lang: Language, kind: RuleKind) -> &'static str {
    match kind {
        RuleKind::Domain => lang.exact_domain(),
        RuleKind::Suffix => lang.domain_and_subdomains(),
        RuleKind::Keyword => lang.domain_keyword(),
        RuleKind::Cidr => lang.ip_subnet(),
        RuleKind::Process => lang.app(),
        RuleKind::Port => lang.port(),
        RuleKind::Network => lang.network_protocol(),
    }
}
pub(super) fn policy_name(lang: Language, p: Policy) -> &'static str {
    match p {
        Policy::Proxy => lang.via_proxy(),
        Policy::Direct => lang.direct(),
        Policy::Reject => lang.block(),
    }
}
impl App {
    pub(super) fn route_edit(&mut self, change: impl FnOnce(&mut Route)) {
        if let Some(active) = self.routing.active_mut() {
            change(active);
            self.route_dirty = self.routing != self.data.routing
        }
    }

    pub(super) fn routes(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let locked = self.live.busy() || self.pending;
        let Some(active) = self.routing.active() else {
            return Html::default();
        };
        let connected = self.live.running() || (self.live.busy() && self.live.server.is_some());
        let via_proxy = active.fallback == Policy::Proxy;
        let tools = html! {<>
            <select class="input route-profile" aria-label={lang.routing_profile()} onchange={ctx.link().callback(|e|edit(move|a|{a.routing.selected=value(e);a.route_dirty=a.routing!=a.data.routing}))}>
                {for self.routing.profiles.iter().map(|r|html!{<option selected={r.id==self.routing.selected} value={r.id.clone()}>{r.display_name(lang).to_owned()}</option>})}
            </select>
            <button type="button" class="icon-btn outline" title={lang.routing_profiles()} aria-label={lang.routing_profiles()} onclick={open(ctx,Dialog::RouteProfiles)}>{icon("ellipsis")}</button>
            if self.route_dirty{
                <button class="button secondary" type="button" onclick={click(ctx,|a|{a.routing=a.data.routing.clone();a.route_dirty=false})}>{lang.discard()}</button>
                <button type="button" class="button primary" disabled={locked} onclick={ctx.link().callback(|_|Msg::ApplyRoutes)}>
                    {loading(self.pending,if connected{"refresh-cw"}else{"check"})}{if connected{lang.apply_reconnect()}else{lang.save()}}
                </button>
            }
        </>};
        let default_path = |policy: Policy| {
            let n = active.count_for(policy);
            html! {
                <button type="button" class={classes!("tab",(active.fallback==policy).then_some("current"))}
                    aria-label={policy_name(lang, policy)}
                    aria-pressed={(active.fallback==policy).to_string()}
                    disabled={self.live.busy() && !self.route_dirty}
                    onclick={ctx.link().callback(move |_| Msg::Pick(Choice::Route(policy)))}>
                    {policy_name(lang, policy)}
                    if n>0 {<span class="mode-total" aria-hidden="true">{n}</span>}
                </button>
            }
        };
        let add = |kind: RuleKind| {
            click(ctx, move |a| {
                a.open(Dialog::Rule(None));
                if let Some(rule) = &mut a.form.rule {
                    rule.kind = kind;
                }
            })
        };
        html! {<fieldset class="route-fields" disabled={self.pending}>
            {self.header(tools)}
            if connected && self.route_dirty{
                <div class="info-line">{icon("info")}{lang.reconnect_hint()}</div>
            }
            <section class="surface route-base">
                <div class="route-default">
                    <span>{lang.default_label()}</span>
                    <div class="tabs" role="group" aria-label={lang.default_route()}>
                        {default_path(Policy::Direct)}{default_path(Policy::Proxy)}
                    </div>
                </div>
                if via_proxy {
                    <div class="lan-setting">
                        <span>{lang.bypass_lan()}</span>
                        {switch(active.bypass_lan,lang.bypass_lan(),click(ctx,|a|a.route_edit(|r|r.bypass_lan = !r.bypass_lan)),false)}
                    </div>
                }
                <p class="route-summary" aria-live="polite">
                    {if via_proxy && active.bypass_lan {lang.proxy_lan_hint()}
                     else if via_proxy {lang.proxy_hint()}
                     else {lang.direct_hint()}}
                </p>
            </section>
            <div class="section-title rules-title">
                <h2>{lang.exceptions()}<span class="count">{active.rules.len()}</span></h2>
                <div class="actions">
                    <button class="button secondary" type="button" onclick={add(RuleKind::Suffix)}>{icon("plus")}{lang.add_rule()}</button>
                    <button class="button secondary add-ip" type="button" onclick={add(RuleKind::Cidr)}>{icon("globe")}{lang.ip_addresses()}</button>
                    <button class="button primary" type="button" onclick={add(RuleKind::Process)}>{icon("panels-top-left")}{lang.apps()}</button>
                </div>
            </div>
            <section class="surface rule-list" key={format!("{}-{}",active.id,via_proxy)}>
                if active.rules.is_empty(){
                    <div class="empty-note empty-rules">
                        <span class="hint-icon">{icon("split")}</span>
                        <strong>{if via_proxy{lang.direct_exceptions()}else{lang.proxy_exceptions()}}</strong>
                        <p>{lang.exceptions_hint()}</p>
                    </div>
                }
                {for active.rules.iter().enumerate().map(|(i,r)|{
                    let summary = r.values.split([',',';','\n']).map(str::trim).filter(|v|!v.is_empty()).collect::<Vec<_>>().join(" · ");
                    let summary = if r.kind==RuleKind::Network {summary.to_uppercase()}else{summary};
                    let toggle=click(ctx,move|a|a.route_edit(|route|if let Some(row)=route.rules.get_mut(i){row.enabled = !row.enabled}));
                    let shift=|up:bool|click(ctx,move|a|a.route_edit(|route|{
                        let target=if up{i.saturating_sub(1)}else{i+1};
                        if i<route.rules.len()&&target<route.rules.len(){route.rules.swap(i,target)}
                    }));
                    html!{
                        <div class={classes!("rule-row",(!r.enabled).then_some("disabled"))}>
                            {switch(r.enabled,&lang.rule_summary(i+1,rule_name(lang, r.kind)),toggle,false)}
                            <button class="rule-desc" type="button" onclick={open(ctx,Dialog::Rule(Some(i)))}>
                                <strong>{rule_name(lang, r.kind)}</strong><small title={r.values.clone()}>{summary}</small>
                            </button>
                            <select aria-label={lang.rule_action(i+1)} class={classes!("input","policy",(r.policy==Policy::Reject).then_some("error-text"))}
                                onchange={ctx.link().callback(move|event|edit(move|a|{
                                    let p=to_policy(&value(event));
                                    a.route_edit(|route|if let Some(row)=route.rules.get_mut(i){row.policy=p})
                                }))}>
                                {policies(lang, r.policy)}
                            </select>
                            <div class="row-actions">
                                <button type="button" class="icon-btn" title={lang.move_up()} aria-label={lang.move_up()} disabled={i==0} onclick={shift(true)}>{icon("arrow-up")}</button>
                                <button type="button" class="icon-btn" title={lang.move_down()} aria-label={lang.move_down()} disabled={i+1==active.rules.len()} onclick={shift(false)}>{icon("arrow-down")}</button>
                                <button type="button" class="icon-btn" title={lang.edit()} aria-label={lang.edit_rule()} onclick={open(ctx,Dialog::Rule(Some(i)))}>{icon("pencil")}</button>
                                <button type="button" class="icon-btn danger-text" title={lang.remove()} aria-label={lang.remove_rule()} onclick={click(ctx,move|a|a.route_edit(|route|{if i<route.rules.len(){route.rules.remove(i);}}))}>{icon("trash-2")}</button>
                            </div>
                        </div>
                    }
                })}
            </section>
            if !active.rules.is_empty(){<p class="footnote">{lang.rules_hint()}</p>}
        </fieldset>}
    }
}

fn to_policy(value: &str) -> Policy {
    match value {
        "direct" => Policy::Direct,
        "block" => Policy::Reject,
        _ => Policy::Proxy,
    }
}
fn policies(lang: Language, active: Policy) -> Html {
    html! {<>
        {for [("proxy",Policy::Proxy),("direct",Policy::Direct),("block",Policy::Reject)].into_iter().map(|(key,p)|html!{
            <option value={key} selected={p==active}>{policy_name(lang, p)}</option>
        })}
    </>}
}

impl App {
    pub(super) fn profile_options(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        html! {<div class="stack">
            <div class="import-list">
                <button class="import-row" type="button" onclick={open(ctx,Dialog::AddRoute)}>
                    {icon("plus")}<span class="row-desc">{lang.create_profile()}</span>{chevron()}
                </button>
                <button class="import-row" type="button" onclick={open(ctx,Dialog::RouteJson)}>
                    {icon("braces")}<span class="row-desc">{lang.edit_json()}</span>{chevron()}
                </button>
                <button class="import-row error-text" type="button" disabled={self.routing.profiles.len()<=1} onclick={open(ctx,Dialog::DeleteRoute)}>
                    {icon("trash-2")}<span class="row-desc">{lang.delete_current_profile()}</span>{chevron()}
                </button>
            </div>
        </div>}
    }
}
mod editor;
pub(super) use editor::Apps;
