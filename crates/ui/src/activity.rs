use super::*;

pub(super) const CHART_SECONDS: u64 = 120;
impl App {
    pub(super) fn journal(&self, ctx: &Ctx) -> Html {
        let filter = self.log_filter.to_lowercase();
        let events: Vec<_> = self
            .data
            .events
            .iter()
            .filter(|e| {
                e.text.to_lowercase().contains(&filter)
                    && match self.log_level.as_str() {
                        "warn" => e.level == Severity::Warn,
                        "error" => e.level == Severity::Error,
                        "info" => e.level == Severity::Info,
                        _ => true,
                    }
            })
            .collect();
        let text = events
            .iter()
            .map(|e| format!("[{}] {}", when(e.time), e.text))
            .collect::<Vec<_>>()
            .join("\n");
        let tools = html! {<>
            if !events.is_empty(){{copy_button(ctx,text,"Копировать")}}
            <button type="button" class="button secondary" disabled={self.data.events.is_empty()} onclick={cmd(ctx,Request::ClearEvents,After::Stay)}>{icon("trash-2")}{"Очистить"}</button>
        </>};
        html! {<>
            {self.header(tools)}
            <div class="log-filters">
                <label class="input-icon field-search">{icon("search")}<input type="search" placeholder="Поиск по событиям" aria-label="Поиск по событиям" value={self.log_filter.clone()}
                    oninput={ctx.link().callback(|e|edit(move|a|a.log_filter=int_value(e)))}/></label>
                <select class="input" aria-label="Уровень события" onchange={ctx.link().callback(|e|edit(move|a|a.log_level=value(e)))}>
                    {for [("","Все события"),("info","Информация"),("warn","Предупреждения"),("error","Ошибки")].into_iter().map(|(key,title)|html!{
                        <option selected={self.log_level==key} value={key}>{title}</option>
                    })}
                </select>
            </div>
            <div class="log surface">
                if events.is_empty(){{hint("Событий нет","Записи появляются при подключении, обновлении подписок и проверке серверов.","history")}}
                {for events.iter().map(|e|{
                    let (l,name)=match e.level{Severity::Info=>("info","Событие"),Severity::Warn=>("warn","Внимание"),Severity::Error=>("error","Ошибка")};
                    html!{<div class="event"><time title={when(e.time)}>{short_time(e.time)}</time><span class={l}>{name}</span><span>{&e.text}</span></div>}
                })}
            </div>
            <p class="footnote">{"Последние 250 событий текущего запуска. Журнал хранится в памяти."}</p>
        </>}
    }
    pub(super) fn traffic(&self, ctx: &Ctx) -> Html {
        let live = &self.live;
        let tools = if live.running() {
            html! {<button class="button secondary" type="button" onclick={cmd(ctx,Request::Verify,After::Stay)} disabled={self.pending}>{loading(self.pending,"gauge")}{"Проверить связь"}</button>}
        } else {
            html! {}
        };
        let peak = self
            .history
            .iter()
            .flat_map(|&(_, d, u)| [d, u])
            .max()
            .unwrap_or_default()
            .max(1024);
        // Keep real timestamps. Gaps after minimising the window are left blank.
        // Horizontal tangents through samples smooth the graph without overshoot.
        let line = |down: bool| {
            use std::fmt::Write;
            let mut path = String::new();
            let mut previous: Option<(u64, f64, f64)> = None;
            for &(at, d, u) in &self.history {
                let v = if down { d } else { u };
                let age = live.elapsed.saturating_sub(at);
                let x = (CHART_SECONDS.saturating_sub(age)) as f64 * 900. / CHART_SECONDS as f64;
                let y = 200. - v as f64 / peak as f64 * 184.;
                if let Some((_, px, py)) = previous.filter(|(t, _, _)| at == t + 1) {
                    let mid = (px + x) * 0.5;
                    let _ = write!(path, " C{mid:.1} {py:.1} {mid:.1} {y:.1} {x:.1} {y:.1}");
                } else {
                    let _ = write!(path, " M{x:.1} {y:.1}");
                }
                previous = Some((at, x, y));
            }
            path
        };
        let seconds = (live.elapsed % 60) as u32;
        // A complete rotation represents one minute of the current session.
        let dial = html! {
            <div class="session-dial">
                <svg class="dial-face" viewBox="0 0 180 180" aria-hidden="true">
                    {for (0..60).map(|i: u32|{
                        let major = i.is_multiple_of(5);
                        let active = live.running() && i < seconds;
                        let current = live.running() && i == seconds;
                        html!{<line class={classes!(active.then_some("elapsed"),current.then_some("now"),major.then_some("major"))}
                            transform={format!("rotate({} 90 90)",i*6)} x1="90" x2="90" y1="5"
                            y2={if current{"21"}else if major{"17"}else{"12"}}/>}
                    })}
                </svg>
                <div class="session-time"><span>{"Время сеанса"}</span><strong>{duration(live.elapsed)}</strong>
                    <span>{format!("Соединений — {}",live.connections)}</span>
                </div>
            </div>
        };
        let meter = |name: &str, ico: &str, rate: u64, total: u64| {
            html! {
                <div class="meter"><div>{icon(ico)}{name.to_owned()}</div><strong>{bytes(rate)}<small>{"/с"}</small></strong><span>{format!("Всего {}",bytes(total))}</span></div>
            }
        };
        html! {<>
            {self.header(tools)}
            <div class="traffic surface">
                {dial}
                <div class="meter-row">{meter("Получено","arrow-down",live.down_rate,live.download)}
                    {meter("Отправлено","arrow-up",live.up_rate,live.upload)}
                </div>
                <div class="graph">
                    <div class="graph-label">{format!("{}/с",bytes(peak))}</div>
                    <svg class="graph-svg" viewBox="0 0 900 204" preserveAspectRatio="none" aria-label="Скорость за последние две минуты" role="img">
                        {for (0..5).map(|i|html!{<line class="axis" x1="0" x2="900" y1={(i*50).to_string()} y2={(i*50).to_string()}/>})}
                        if live.running(){
                            <path class="chart-down" d={line(true)}/>
                            <path class="chart-up" d={line(false)}/>
                        }
                    </svg>
                    if !live.running(){<div class="graph-empty">{"График появится после подключения"}</div>}
                    <div class="axis-labels"><span>{"2 мин назад"}</span><span>{"1 мин"}</span><span>{"Сейчас"}</span></div>
                </div>
            </div>
            <div class="section-title"><h2>{"Сеанс"}</h2></div>
            <div class="surface fields">
                {field_row("Сервер","",html!{<span>{self.live.server.as_deref().and_then(|id|self.data.server(id)).map(server_name).unwrap_or_else(||"Нет подключения".into())}</span>})}
                {field_row("Режим","",html!{<span>{self.data.settings.mode.label()}</span>})}
                {field_row("Профиль маршрутов","",html!{<span>{self.data.routing.active().map(|r|r.name.clone()).unwrap_or_default()}</span>})}
            </div>
            <p class="footnote">{"Счётчики относятся к текущему процессу sing-box. Расход по тарифу указан в «Источниках», если провайдер передаёт эти данные."}</p>
        </>}
    }
}
