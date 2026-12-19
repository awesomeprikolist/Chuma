//! Presentation preferences must not affect configuration, credentials or command IDs.
use chuma_engine::{Diagnostic, Engine, runtime::bundled_dir};
use chuma_model::{Import, Language, Policy, Reply, Request, Routing, Rule, RuleKind, Theme};

#[test]
fn language_persists_without_changing_user_values() {
    let dir = tempfile::tempdir().unwrap();
    let cores = bundled_dir().unwrap();
    let new = Engine::open_with_language(dir.path(), &cores, Language::English).unwrap();
    let start = new.settings();
    assert_eq!(start.language, Language::English);
    new.handle(Request::SetTheme(Theme::Wine)).unwrap();
    let draft = Import {
        name: "Подключение".into(),
        content: "socks5://example.org:443#Москва\nsocks5://example.net:8443#Lisbon".into(),
        ..Default::default()
    };
    let Reply::Preview(preview) = new.handle(Request::Preview(draft)).unwrap() else {
        panic!()
    };
    assert_eq!(preview.name, "Подключение");
    let Reply::Done(done) = new
        .handle(Request::Commit {
            ticket: preview.ticket,
            name: preview.name,
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(done, "Saved 2 servers.");
    let en = new.snapshot();
    assert_eq!(en.servers[0].name, "Москва");
    assert_eq!(en.events[0].text, done);
    new.handle(Request::SetLanguage(Language::Russian)).unwrap();
    let ru = new.snapshot();
    assert_eq!(ru.events[0].text, "Сохранено — 2 сервера.");
    assert_eq!(en.events[0].time, ru.events[0].time);
    assert_eq!(en.servers, ru.servers);
    assert_eq!(en.selected, ru.selected);
    assert_eq!(en.sources, ru.sources);
    assert_eq!(en.routing, ru.routing);
    drop(new);

    let reopened = Engine::open_with_language(dir.path(), &cores, Language::English).unwrap();
    assert_eq!(reopened.settings().language, Language::Russian);
    assert_eq!(reopened.settings().theme, Theme::Wine);
    assert_eq!(reopened.snapshot().servers, ru.servers);
    reopened
        .handle(Request::SetLanguage(Language::English))
        .unwrap();
    drop(reopened);
    let reopened = Engine::open(dir.path(), &cores).unwrap();
    assert_eq!(reopened.settings().language, Language::English);
    assert_eq!(reopened.snapshot().sources[0].name, "Подключение");
    assert_eq!(reopened.snapshot().servers, en.servers);
}

#[test]
fn parameters_are_formatted_without_translating_user_input() {
    let mut invalid = Routing::default();
    let route = &mut invalid.profiles[0];
    route.name = "Сервер не найден.".into();
    route.rules.push(Rule {
        kind: RuleKind::Cidr,
        values: "bad-ip".into(),
        policy: Policy::Direct,
        enabled: true,
    });
    let error = chuma_engine::config::validate_routing(&invalid).unwrap_err();
    let en = error.translated(Language::English);
    assert!(en.contains("Сервер не найден."));
    assert!(en.contains("rule 1"));
    assert!(en.contains("IP address or subnet"));
    assert!(error.translated(Language::Russian).contains("правило 1"));
    let json = serde_json::to_string(&error).unwrap();
    let loaded: Diagnostic = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded, error);
}

#[test]
fn legacy_errors_and_new_messages_remain_localizable() {
    let old: Diagnostic = serde_json::from_str(r#""Подписка не ответила за 22 секунды.""#).unwrap();
    assert_eq!(
        old.translated(Language::English),
        "The subscription server didn’t respond within 22 seconds."
    );
    let http = Diagnostic::http(404);
    assert_eq!(
        http.translated(Language::English),
        "The subscription server returned HTTP 404."
    );
    assert_eq!(
        http.translated(Language::Russian),
        "Сервер подписки вернул HTTP 404."
    );
}
