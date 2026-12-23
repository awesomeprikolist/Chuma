//! Single source of truth for routes, DNS, DNS bootstrap, chains and core configs.
use crate::{
    Result,
    import::{self, Profile},
    label,
};
use chuma_model::*;
use ipnet::IpNet;
use serde_json::{Value, json};
use std::net::IpAddr;
use url::Url;

pub fn validate_settings(s: &Settings) -> Result<()> {
    if s.port < 1024 {
        return Err("Порт прокси должен быть в диапазоне 1024–65535.".into());
    }
    if !(1280..=9000).contains(&s.mtu) {
        return Err("MTU должен быть в диапазоне 1280–9000.".into());
    }
    if s.dns == DnsMode::Custom && s.dns_server.parse::<IpAddr>().is_err() {
        return Err("Для собственного DNS нужен IP-адрес.".into());
    }
    if !(1..=60).contains(&s.test_timeout) {
        return Err("Время ожидания должно быть от 1 до 60 секунд.".into());
    }
    if !(1..=32).contains(&s.test_concurrency) {
        return Err("Выберите от 1 до 32 одновременных проверок.".into());
    }
    let test = Url::parse(&s.test_url).map_err(|_| "Укажите полный URL для проверки.")?;
    if !matches!(test.scheme(), "https" | "http")
        || !test.has_host()
        || !test.username().is_empty()
        || test.password().is_some()
        || s.test_url.len() > 2048
    {
        return Err("Адрес проверки должен начинаться с http:// или https:// и не содержать логин и пароль.".into());
    }
    Ok(())
}
pub fn validate_routing(routes: &Routing) -> Result<()> {
    let custom = routes
        .profiles
        .iter()
        .filter(|r| r.id != Route::RUSSIA_ID)
        .count();
    if routes.active().is_none() || !(1..=32).contains(&custom) {
        return Err("Выберите один из профилей маршрутизации. Допустимо до 32 профилей.".into());
    }
    let mut ids = std::collections::HashSet::new();
    for route in &routes.profiles {
        label(&route.name)?;
        if route.id.is_empty() || route.id.len() > 128 || !ids.insert(&route.id) {
            return Err("Идентификаторы маршрутов должны быть уникальны.".into());
        }
        if route.id == Route::RUSSIA_ID
            && (route.fallback != Policy::Proxy
                || !route.bypass_lan
                || !route.other_rules.is_empty())
        {
            return Err(crate::Diagnostic::Formatted {
                ru: "Для Bypass Russia нужны прокси по умолчанию и прямой доступ к локальной сети."
                    .into(),
                en: "Bypass Russia requires a proxy by default and direct LAN access.".into(),
            });
        }
        if route.fallback == Policy::Reject {
            return Err("Выберите прокси или прямое соединение для остальных адресов.".into());
        }
        for (mode, list) in [
            (route.fallback, &route.rules),
            (route.exception_policy(), &route.other_rules),
        ] {
            if list.len() > 512 {
                return Err("В каждом режиме доступно до 512 правил.".into());
            }
            for (i, r) in list.iter().enumerate() {
                rule(r).map_err(|e| {
                    crate::Diagnostic::format(|language| {
                        let direction = if mode == Policy::Proxy {
                            language.text("через прокси", "via proxy")
                        } else {
                            language.text("напрямую", "direct")
                        };
                        let name = route.display_name(language);
                        let number = i + 1;
                        let detail = e.translated(language);
                        match language {
                            Language::Russian => {
                                format!("«{name}», {direction}, правило {number}. {detail}")
                            }
                            Language::English => {
                                format!("“{name}”, {direction}, rule {number}. {detail}")
                            }
                        }
                    })
                })?;
            }
        }
    }
    Ok(())
}

fn target(policy: Policy) -> &'static str {
    match policy {
        Policy::Direct => "direct",
        Policy::Proxy => "proxy",
        Policy::Reject => "reject",
    }
}
/// Use distinct core modes, independent of the display labels and language.
pub(crate) fn core_mode(policy: Policy) -> Result<&'static str> {
    match policy {
        Policy::Proxy => Ok("chuma-proxy"),
        Policy::Direct => Ok("chuma-direct"),
        Policy::Reject => {
            Err("Выберите прокси или прямое соединение для остальных адресов.".into())
        }
    }
}

fn rule(r: &Rule) -> Result<Value> {
    let mut obj = match r.policy {
        Policy::Reject => json!({"action":"reject"}),
        _ => json!({"action":"route","outbound":target(r.policy)}),
    };
    let parts: Vec<&str> = r
        .values
        .split([',', '\n', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() || parts.len() > 2048 || r.values.len() > 65536 {
        return Err("Введите от 1 до 2048 значений.".into());
    }
    match r.kind {
        RuleKind::Domain | RuleKind::Suffix => {
            let mut names = vec![];
            for s in parts {
                let s = if r.kind == RuleKind::Suffix {
                    s.trim_start_matches("*.").trim_start_matches('.')
                } else {
                    s
                };
                if s.is_empty()
                    || s.len() > 253
                    || s.starts_with('.')
                    || s.contains("..")
                    || s.chars()
                        .any(|c| !c.is_alphanumeric() && !matches!(c, '.' | '-' | '_'))
                {
                    return Err("Укажите домен без протокола и пути.".into());
                }
                names.push(
                    url::Host::parse(s)
                        .map_err(|_| "Некорректный домен.")?
                        .to_string(),
                );
            }
            obj[if r.kind == RuleKind::Suffix {
                "domain_suffix"
            } else {
                "domain"
            }] = json!(names)
        }
        RuleKind::Cidr => {
            let mut ips = vec![];
            for s in parts {
                let net = s
                    .parse::<IpNet>()
                    .or_else(|_| s.parse::<IpAddr>().map(IpNet::from))
                    .map_err(|_| "Укажите IP или подсеть, например 10.0.0.0/8.")?;
                ips.push(net.to_string());
            }
            obj["ip_cidr"] = json!(ips)
        }
        RuleKind::Network => {
            if parts.iter().any(|s| !matches!(*s, "tcp" | "udp")) {
                return Err("Допустимы tcp и udp.".into());
            }
            obj["network"] = json!(parts)
        }
        RuleKind::Keyword => obj["domain_keyword"] = json!(parts),
        RuleKind::Process => obj["process_name"] = json!(parts),
        RuleKind::Port => {
            let port = |s: &str| {
                s.parse::<u16>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("Недопустимый порт.")
            };
            let mut ranges = vec![];
            let mut ports = vec![];
            for p in parts {
                if let Some((a, b)) = p.split_once(['-', ':']) {
                    let (a, b) = (port(a.trim())?, port(b.trim())?);
                    if a > b {
                        return Err("Начальный порт больше конечного.".into());
                    }
                    ranges.push(format!("{a}:{b}"))
                } else {
                    ports.push(port(p)?)
                }
            }
            if !ports.is_empty() {
                obj["port"] = json!(ports)
            }
            if !ranges.is_empty() {
                obj["port_range"] = json!(ranges)
            }
        }
    }
    Ok(obj)
}

pub struct Control<'a> {
    pub api_port: u16,
    pub probe_port: u16,
    pub secret: &'a str,
    pub xray_port: u16,
}
pub struct Plan {
    pub sing: Value,
    pub xray: Option<Value>,
}

fn check_profile(p: &Profile, s: &Settings) -> Result<()> {
    import::check(&p.config)?;
    if !s.allow_insecure && import::describe(&p.config).1 {
        return Err("Профиль отключает проверку сертификата. Исправьте его параметры TLS или явно разрешите это в настройках.".into());
    }
    let (host, port) = import::address(&p.config)?;
    if port == s.port
        && (host.eq_ignore_ascii_case("localhost")
            || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()))
    {
        return Err("Внешний сервер не может указывать на локальный порт Chuma Connect.".into());
    }
    Ok(())
}

pub fn compile(
    p: &Profile,
    via: Option<&Profile>,
    s: &Settings,
    route: &Route,
    control: Option<Control<'_>>,
) -> Result<Plan> {
    validate_settings(s)?;
    check_profile(p, s)?;
    if route.fallback == Policy::Reject {
        return Err("Неверное действие по умолчанию.".into());
    }
    let mut main = core_outbound(p);
    let mut xray = None;
    let mut outs = vec![];
    let mut endpoints = vec![];
    let mut inbounds =
        vec![json!({"type":"mixed","tag":"mixed-in","listen":"127.0.0.1","listen_port":s.port})];
    let mut rules = vec![];
    if let Some(ctrl) = &control {
        inbounds.push(json!({"type":"mixed","tag":"verify-in","listen":"127.0.0.1","listen_port":ctrl.probe_port,
            "users":[{"username":"verify","password":ctrl.secret}]}));
        rules.push(json!({"inbound":["verify-in"],"action":"route","outbound":"proxy"}));
    }
    let tun = s.mode == Mode::Tun;
    if tun {
        let stack = match s.stack {
            Stack::Mixed => "mixed",
            Stack::System => "system",
            Stack::Gvisor => "gvisor",
        };
        let mut addresses = vec!["172.19.0.1/24"];
        if s.ipv6 {
            addresses.push("fdfe:dcba:9876::1/96")
        }
        let mut adapter = json!({"type":"tun","tag":"tun-in","address":addresses,"mtu":s.mtu,
            "auto_route":true,"strict_route":s.strict_route,"stack":stack,"dns_mode":"hijack"});
        if cfg!(target_os = "windows") {
            adapter["interface_name"] = json!("Chuma")
        }
        inbounds.push(adapter);
    }
    if s.sniff {
        rules.push(json!({"action":"sniff","timeout":"300ms"}))
    }
    let russia = route.id == Route::RUSSIA_ID;
    if (tun || russia) && s.sniff {
        rules.push(json!({"protocol":"dns","action":"hijack-dns"}))
    }
    if tun {
        rules.push(json!({"port":53,"action":"hijack-dns"}));
        if !s.ipv6 {
            rules.push(json!({"ip_version":6,"action":"reject"}))
        }
    }
    if main["type"] == "xray" {
        let c = control
            .as_ref()
            .ok_or("Для запуска Xray нужны оба ядра. Экспортируйте сам профиль.")?;
        if c.xray_port == 0 {
            return Err("Нужен локальный порт Xray.".into());
        }
        let mut outbound = main["outbound"].clone();
        outbound["tag"] = json!("remote");
        let pwd = crate::new_id();
        xray = Some(
            json!({"log":{"loglevel":"warning"},"inbounds":[{"listen":"127.0.0.1","port":c.xray_port,"protocol":"socks",
            "settings":{"auth":"password","accounts":[{"user":"chuma","pass":pwd}],"udp":true}}],"outbounds":[outbound]}),
        );
        main = json!({"type":"socks","server":"127.0.0.1","server_port":c.xray_port,"username":"chuma","password":pwd,"version":"5"});
        if tun {
            rules.push(
                json!({"process_name":["xray.exe","xray"],"action":"route","outbound":"direct"}),
            );
        }
    }
    if let Some(hop) = via {
        check_profile(hop, s)?;
        if p.id == hop.id || p.fingerprint() == hop.fingerprint() {
            return Err("Для цепочки нужны два разных сервера.".into());
        }
        if xray.is_some() || hop.config["type"] == "xray" {
            return Err("Цепочки пока доступны только между профилями sing-box.".into());
        }
        let mut v = core_outbound(hop);
        v["tag"] = json!("entry");
        if is_endpoint(&v) {
            endpoints.push(v)
        } else {
            outs.push(v)
        }
        main["detour"] = json!("entry");
    }
    main["tag"] = json!("proxy");
    if is_endpoint(&main) {
        endpoints.push(main)
    } else {
        outs.push(main)
    }
    outs.push(json!({"type":"direct","tag":"direct"}));
    // Common rules (verification, DNS and tunnel protection) always run first.
    // The local controller can change which saved list is active atomically.
    // Standalone exports have no controller and contain only the selected list.
    // Keep exports self-contained and use the exact same data for offline starts.
    // The four inline sing-box rule sets and their sources are in THIRD-PARTY.md.
    let sets: Vec<Value> = if russia {
        serde_json::from_str(include_str!("bypass-russia.json"))
            .expect("bundled Bypass Russia rule sets")
    } else {
        Vec::new()
    };
    let mut find_process = xray.is_some() && tun;
    for (policy, list) in [
        (route.fallback, &route.rules),
        (route.exception_policy(), &route.other_rules),
    ] {
        if control.is_none() && policy != route.fallback {
            break;
        }
        let start = rules.len();
        for r in list.iter().filter(|r| r.enabled) {
            find_process |= r.kind == RuleKind::Process;
            rules.push(rule(r)?);
        }
        if route.bypass_lan && policy == Policy::Proxy {
            rules.push(json!({"ip_is_private":true,"action":"route","outbound":"direct"}))
        }
        if russia && policy == Policy::Proxy {
            let tags: Vec<_> = sets.iter().map(|set| &set["tag"]).collect();
            rules.push(json!({"rule_set":tags,"action":"route","outbound":"direct"}));
        }
        if control.is_some() {
            rules.push(json!({"action":"route","outbound":target(policy)}));
            let mode = core_mode(policy)?;
            for item in &mut rules[start..] {
                item["clash_mode"] = json!(mode);
            }
        }
    }
    let mut dns_servers = vec![json!({"type":"local","tag":"bootstrap"})];
    match s.dns{
        DnsMode::Remote=>dns_servers.push(json!({"type":"https","tag":"remote","server":"8.8.8.8","path":"/dns-query","tls":{"enabled":true,"server_name":"dns.google"},"detour":"proxy"})),
        DnsMode::Cloudflare=>dns_servers.push(json!({"type":"https","tag":"remote","server":"1.1.1.1","tls":{"enabled":true,"server_name":"cloudflare-dns.com"},"detour":"proxy"})),
        DnsMode::Custom=>dns_servers.push(json!({"type":"udp","tag":"remote","server":s.dns_server,"detour":"proxy"})),
        DnsMode::System=>{}
    }
    let mut doc = json!({
        "log":{"level":"warn","timestamp":false},
        "dns":{"servers":dns_servers,"final":if s.dns==DnsMode::System{"bootstrap"}else{"remote"},"strategy":if tun && !s.ipv6{"ipv4_only"}else{"prefer_ipv4"},"cache_capacity":65536},
        "inbounds":inbounds,"outbounds":outs,
        "route":{"rules":rules,"find_process":find_process,"auto_detect_interface":tun,"default_domain_resolver":"bootstrap","final":if control.is_some(){"proxy"}else{target(route.fallback)}}
    });
    if russia {
        doc["route"]["rule_set"] = Value::Array(sets);
    }
    if !endpoints.is_empty() {
        doc["endpoints"] = json!(endpoints)
    }
    if let Some(c) = control {
        doc["experimental"] = json!({"clash_api":{"external_controller":format!("127.0.0.1:{}",c.api_port),"secret":c.secret,"default_mode":core_mode(route.fallback)?}})
    }
    Ok(Plan { sing: doc, xray })
}

fn core_outbound(p: &Profile) -> Value {
    let mut v = p.config.clone();
    // Both clients use the v4 outbound for Snell 5, which negotiates the
    // server's features. Keep the original value visible when exporting.
    if v["type"] == "snell" && v["version"] == 5 {
        v["version"] = json!(4)
    }
    v
}

fn is_endpoint(v: &Value) -> bool {
    matches!(
        v["type"].as_str(),
        Some(
            "wireguard"
                | "openvpn-client"
                | "openconnect"
                | "ikev2-client"
                | "masque"
                | "masque-client"
        )
    )
}

/// Convert pasted browser URLs and Windows paths to the exact fields understood
/// by sing-box. Show errors while the rule editor is still open.
pub fn normalize_rule(mut draft: Rule) -> Result<Rule> {
    use std::collections::HashSet;
    if draft.values.len() > 65536 {
        return Err("Список условий превышает 64 КБ.".into());
    }
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for token in draft
        .values
        .lines()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        for item in token
            .split([',', ';'])
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            let val = match draft.kind {
                RuleKind::Process => {
                    let name = item
                        .trim_matches('"')
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap_or("")
                        .trim();
                    if name.is_empty()
                        || name.contains([':', '?', '*', '"'])
                        || name.chars().any(char::is_control)
                    {
                        return Err("Для приложения укажите имя исполняемого файла.".into());
                    }
                    if cfg!(windows) && !name.contains('.') {
                        format!("{name}.exe")
                    } else {
                        name.to_string()
                    }
                }
                RuleKind::Suffix | RuleKind::Domain => {
                    let raw = if draft.kind == RuleKind::Suffix {
                        item.trim_start_matches("*.").trim_start_matches('.')
                    } else {
                        item
                    };
                    if raw.contains('*') {
                        return Err("Для маски *.example.org выберите «Домен и поддомены».".into());
                    }
                    let input = if raw.contains("://") {
                        raw.to_owned()
                    } else {
                        format!("https://{raw}")
                    };
                    let host = Url::parse(&input).map_err(|_| "Проверьте домен или ссылку.")?;
                    if !matches!(host.scheme(), "http" | "https")
                        || !host.username().is_empty()
                        || host.password().is_some()
                    {
                        return Err("Укажите домен или ссылку HTTP(S) без данных входа.".into());
                    }
                    match host.host() {
                        Some(url::Host::Domain(name)) => name.trim_end_matches('.').to_lowercase(),
                        _ => return Err("Для IP-адреса выберите «IP или подсеть».".into()),
                    }
                }
                RuleKind::Network => item.to_ascii_lowercase(),
                RuleKind::Cidr => item
                    .parse::<IpNet>()
                    .map(|n| n.trunc().to_string())
                    .unwrap_or_else(|_| item.to_string()),
                _ => item.to_owned(),
            };
            let key = if draft.kind == RuleKind::Process {
                val.to_lowercase()
            } else {
                val.clone()
            };
            if seen.insert(key) {
                result.push(val)
            }
        }
    }
    draft.values = result.join("\n");
    rule(&draft)?;
    Ok(draft)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draft(kind: RuleKind, s: &str) -> Rule {
        Rule {
            kind,
            values: s.to_owned(),
            policy: Policy::Direct,
            enabled: true,
        }
    }
    #[test]
    fn editor_accepts_full_urls_windows_files_and_duplicate_domains() {
        let sites = normalize_rule(draft(
            RuleKind::Suffix,
            "https://Example.org/web?q=1, *.example.org\n.example.net",
        ))
        .unwrap();
        assert_eq!(sites.values, "example.org\nexample.net");
        let programs = normalize_rule(draft(
            RuleKind::Process,
            r#""C:\My apps\Browser.exe";browser.exe,One App.exe"#,
        ))
        .unwrap();
        assert_eq!(programs.values, "Browser.exe\nOne App.exe");
        let rule = rule(&programs).unwrap();
        assert_eq!(rule["process_name"], json!(["Browser.exe", "One App.exe"]));
        assert_eq!(rule["outbound"], "direct");
        assert!(normalize_rule(draft(RuleKind::Port, "600-100")).is_err());
        assert!(normalize_rule(draft(RuleKind::Domain, "https://user:pass@host/")).is_err());
        assert!(normalize_rule(draft(RuleKind::Suffix, "https://127.0.0.1")).is_err());
        assert!(normalize_rule(draft(RuleKind::Process, "*.exe")).is_err());
    }
}
