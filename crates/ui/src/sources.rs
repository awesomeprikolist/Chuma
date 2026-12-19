use super::*;
impl App {
    pub(super) fn sources(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let any = self.data.sources.iter().any(|g| g.host.is_some());
        let updating = self.updating || !self.live.updating.is_empty();
        html! {<div class="stack source-picker">
            <div class="between">
                <button class="button secondary" type="button" onclick={click(ctx,|a|{a.reset_filters();a.close()})}>{icon("layers")}{lang.all_servers()}</button>
                if any{
                    <button class="button secondary" title="Ctrl+U" disabled={updating} onclick={cmd(ctx,Request::Update{source:None},After::Updated)}>
                        {loading(updating,"refresh-cw")}{lang.refresh_all()}</button>
                }
            </div>
            if !self.form.body.is_empty()&&self.error.is_empty(){<p class="footnote" role="status">{&self.form.body}</p>}
            <div class="source-grid">{for self.data.sources.iter().map(|g|self.group_card(ctx,g))}</div>
            <div class="buttons">{self.always_add(ctx)}</div>
        </div>}
    }
    fn group_card(&self, ctx: &Ctx, g: &Source) -> Html {
        let lang = self.lang();
        let id = g.id.clone();
        let remote = g.host.is_some();
        let updating = self.live.updating.contains(&g.id);
        let interval = if g.refresh_hours == 0 {
            lang.auto_refresh_off().into()
        } else {
            lang.refresh_hours(g.refresh_hours)
        };
        html! {<section key={g.id.clone()} class="group-card surface">
            <div class="source-line">
                <span class="square-ico">{icon(if remote{"cloud-download"}else{"folder"})}</span>
                <div class="source-title"><h2 title={g.name.clone()}>{&g.name}</h2>
                    <span>{g.host.as_deref().unwrap_or(lang.on_device())}</span></div>
                <div class="row-actions">
                    if remote{<button class="icon-btn" title={lang.update()} aria-label={lang.refresh_subscription()} disabled={updating||self.updating}
                        onclick={cmd(ctx,Request::Update{source:Some(g.id.clone())},After::Updated)}>{loading(updating,"refresh-cw")}</button>}
                    <button class="icon-btn" title={lang.edit()} aria-label={lang.edit_group()} onclick={open(ctx,Dialog::EditSource(g.id.clone()))}>{icon("settings-2")}</button>
                    <button class="icon-btn danger-text" title={lang.delete()} aria-label={lang.remove_group()} onclick={open(ctx,Dialog::DeleteSource(g.id.clone()))}>{icon("trash-2")}</button>
                </div>
            </div>
            <div class="source-stats">
                <button type="button" class="server-count" onclick={click(ctx,move|a|{a.reset_filters();a.group=id.clone();a.close();})}>
                    {lang.server_count(g.count)}{icon("chevron-right")}
                </button>
                <span>{when(lang, g.updated)}</span>
                if remote{<span class="update-interval">{icon("clock")}{interval}</span>}
                if g.skipped>0 {<span class="error-text">{lang.skipped(g.skipped)}</span>}
            </div>
            if let Some(usage)=&g.usage{
                {usage_ui(lang, usage)}
            }
            if let Some(e)=&g.last_error{<div class="warning">{icon("triangle-alert")}<span>{e}</span></div>}
        </section>}
    }
}
pub(super) fn usage_ui(lang: Language, u: &Usage) -> Html {
    let used = u.upload.saturating_add(u.download);
    let expired = u
        .expires
        .is_some_and(|t| (t as f64) * 1000. < js_sys::Date::now());
    let text = if let Some(total) = u.total {
        lang.quota(lang.bytes(used), lang.bytes(total))
    } else {
        lang.bytes(used)
    };
    html! {<div class="quota">
        <div class="quota-top"><span>{text}</span>
            if let Some(t)=u.expires {<span class={expired.then_some("error-text")}>{format!("{} {}",if expired{lang.expired()}else{lang.expires()},when(lang, t))}</span>}
        </div>
        if let Some(total)=u.total {<div class="progress"><div style={format!("width:{}%",((used as f64)*100./(total.max(1) as f64)).min(100.))}/></div>}
    </div>}
}
