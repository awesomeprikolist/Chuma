use super::*;
pub fn win() -> web_sys::Window {
    web_sys::window().expect("WebView")
}
pub fn doc() -> web_sys::Document {
    win().document().expect("WebView document")
}
pub fn element(id: &str) -> Option<web_sys::HtmlElement> {
    doc().get_element_by_id(id)?.dyn_into().ok()
}
pub fn focus(id: &str) {
    if let Some(e) = element(id) {
        let _ = e.focus();
    }
}
pub fn file_picker(id: &str) {
    if let Some(e) = element(id) {
        e.click()
    }
}
pub fn icon(id: &str) -> Html {
    html! {<svg class="icon" aria-hidden="true" focusable="false" viewBox="0 0 24 24"><use href={format!("img/icons.svg#{id}")}/></svg>}
}

pub fn spin() -> Html {
    html! {<span class="spin">{icon("loader-circle")}</span>}
}
pub fn connection_mark(phase: Phase) -> Html {
    match phase {
        Phase::Verified => icon("circle-check"),
        Phase::Failed | Phase::Unverified => icon("triangle-alert"),
        Phase::Starting | Phase::Stopping => spin(),
        Phase::Idle | Phase::Ready => html! {<i class="dot"/>},
    }
}

pub fn progress(fraction: f64) -> Html {
    let fill = fraction.clamp(0.0, 1.0);
    html! {<div class="progress"><div style={format!("transform:scaleX({fill})")}/></div>}
}

pub fn mark(server: &Server) -> Html {
    if let Some(country) = &server.country {
        html! {<img class="flag" alt="" src={format!("flags/{country}.png")}/>}
    } else {
        html! {<span class="flag-unknown">{icon("globe")}</span>}
    }
}
pub fn server_name(s: &Server) -> String {
    let name = s
        .name
        .trim_start_matches(|c: char| matches!(c, '🇦'..='🇿') || c.is_whitespace())
        .trim();
    if name.is_empty() {
        s.name.clone()
    } else {
        name.into()
    }
}
pub fn protocol(s: &Server) -> String {
    let mut parts = vec![s.protocol.clone()];
    if !s.tls.is_empty() && s.protocol != "HTTPS" {
        parts.push(s.tls.clone())
    }
    if !s.transport.is_empty() && !matches!(s.transport.as_str(), "TCP" | "UDP") {
        parts.push(s.transport.clone())
    }
    parts.join(" · ")
}
pub fn when(lang: Language, t: u64) -> String {
    if t == 0 {
        return "—".into();
    }
    let d = js_sys::Date::new(&JsValue::from_f64(t as f64 * 1000.));
    let day = d.get_date();
    let month = d.get_month() + 1;
    let year = d.get_full_year();
    let time = format!("{:02}:{:02}", d.get_hours(), d.get_minutes());
    match lang {
        Language::Russian => format!("{day:02}.{month:02}.{year} · {time}"),
        Language::English => {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let Some(name) = MONTHS.get(d.get_month() as usize) else {
                return "—".into();
            };
            format!("{day} {name} {year} · {time}")
        }
    }
}
pub fn short_time(t: u64) -> String {
    let d = js_sys::Date::new(&JsValue::from_f64(t as f64 * 1000.));
    format!(
        "{:02}:{:02}:{:02}",
        d.get_hours(),
        d.get_minutes(),
        d.get_seconds()
    )
}
pub fn int_value(e: InputEvent) -> String {
    e.target_unchecked_into::<web_sys::HtmlInputElement>()
        .value()
}
pub fn value(e: Event) -> String {
    e.target_unchecked_into::<web_sys::HtmlSelectElement>()
        .value()
}
pub fn text_value(e: InputEvent) -> String {
    e.target_unchecked_into::<web_sys::HtmlTextAreaElement>()
        .value()
}

pub fn edit(f: impl FnOnce(&mut App) + 'static) -> Msg {
    Msg::Edit(Box::new(f))
}
pub fn click(ctx: &Ctx, f: impl Fn(&mut App) + Clone + 'static) -> Callback<MouseEvent> {
    ctx.link().callback(move |_| edit(f.clone()))
}
pub fn cmd(ctx: &Ctx, r: Request, after: After) -> Callback<MouseEvent> {
    ctx.link()
        .callback(move |_| Msg::Send(r.clone(), after.clone()))
}
pub fn open(ctx: &Ctx, d: Dialog) -> Callback<MouseEvent> {
    ctx.link().callback(move |_| Msg::Open(d.clone()))
}
pub fn switch(on: bool, label: &str, onclick: Callback<MouseEvent>, disabled: bool) -> Html {
    html! {<button class={classes!("switch",on.then_some("on"))} type="button" aria-label={label.to_string()} role="switch" aria-checked={on.to_string()} {onclick} {disabled}><span/></button>}
}
pub fn field_row(title: &str, subtitle: &str, control: Html) -> Html {
    html! {<div class="field-row"><div class="field-descr"><div>{title.to_owned()}</div>
    if !subtitle.is_empty(){<p>{subtitle.to_owned()}</p>}
    </div><div class="field-control">{control}</div></div>}
}
pub fn auto_import(data: String) -> Import {
    let data = import_text(&data).to_owned();
    let remote = looks_like_subscription(&data);
    Import {
        content: data,
        remote,
        refresh_hours: 0,
        ..Default::default()
    }
}
pub fn chevron() -> Html {
    html! {<span class="arrow">{icon("chevron-right")}</span>}
}
pub fn hint(title: &str, desc: &str, kind: &str) -> Html {
    html! {<div class="empty-note"><span class="hint-icon">{icon(kind)}</span><strong>{title.to_string()}</strong><p>{desc.to_string()}</p></div>}
}
pub fn copy_button(ctx: &Ctx, text: String, label: &str) -> Html {
    html! {<button type="button" class="button secondary" onclick={ctx.link().callback(move|_|Msg::Copy(text.clone()))}>{icon("copy")}{label.to_string()}</button>}
}
pub fn loading(disabled: bool, ico: &str) -> Html {
    if disabled { spin() } else { icon(ico) }
}
