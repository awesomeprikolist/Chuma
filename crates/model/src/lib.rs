//! Public boundary between the local engine, the desktop window and chumactl.
//! Snapshots deliberately exclude credentials, subscription URLs and core configs.
mod language;
pub use language::Language;
use serde::{Deserialize, Serialize};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MAX_INPUT: usize = 8 * 1024 * 1024;
pub const MAX_NODES: usize = 4096;
pub const MAX_BOOK: usize = 32 * 1024 * 1024;
pub const MAX_BACKUP: usize = MAX_BOOK + 128;
pub const MAX_IMAGE: usize = 10 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Local,
    System,
    Tun,
}

impl Mode {
    pub fn desktop_default(system_proxy: bool) -> Self {
        if system_proxy {
            Self::System
        } else {
            Self::Tun
        }
    }

    pub fn label(self) -> &'static str {
        Language::Russian.mode(self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Dark,
    Light,
    Wine,
    Auto,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum AppIcon {
    Ruby,
    Burgundy,
    Garnet,
    Ivory,
    #[default]
    Onyx,
    Sapphire,
    Malachite,
    Plum,
}

impl AppIcon {
    pub fn asset(self) -> &'static str {
        match self {
            Self::Ruby => "img/app-icons/ruby.png",
            Self::Burgundy => "img/app-icons/burgundy.png",
            Self::Garnet => "img/app-icons/garnet.png",
            Self::Ivory => "img/app-icons/ivory.png",
            Self::Onyx => "img/app-icons/onyx.png",
            Self::Sapphire => "img/app-icons/sapphire.png",
            Self::Malachite => "img/app-icons/malachite.png",
            Self::Plum => "img/app-icons/plum.png",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum DnsMode {
    #[default]
    Remote,
    Cloudflare,
    System,
    Custom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Stack {
    #[default]
    Mixed,
    System,
    Gvisor,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub app_icon: AppIcon,
    pub language: Language,
    pub motion: bool,
    pub mode: Mode,
    pub port: u16,
    pub dns: DnsMode,
    pub dns_server: String,
    pub ipv6: bool,
    pub sniff: bool,
    pub strict_route: bool,
    pub mtu: u16,
    pub stack: Stack,
    pub tray: bool,
    pub autostart: bool,
    pub auto_connect: bool,
    pub verify_connection: bool,
    pub test_url: String,
    pub test_timeout: u8,
    pub test_concurrency: u8,
    pub allow_insecure: bool,
    pub via: Option<String>,
    pub update_via_proxy: bool,
    pub mask_hosts: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            app_icon: AppIcon::default(),
            language: Language::default(),
            motion: true,
            mode: Mode::Local,
            port: 2080,
            dns: DnsMode::Remote,
            dns_server: "8.8.8.8".into(),
            ipv6: false,
            sniff: true,
            strict_route: true,
            mtu: 1500,
            stack: Stack::Mixed,
            tray: false,
            autostart: false,
            auto_connect: false,
            verify_connection: true,
            test_url: "https://cp.cloudflare.com/generate_204".into(),
            test_timeout: 5,
            test_concurrency: 10,
            allow_insecure: false,
            via: None,
            update_via_proxy: false,
            mask_hosts: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleKind {
    Domain,
    Suffix,
    Keyword,
    Cidr,
    Process,
    Port,
    Network,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Policy {
    #[default]
    Proxy,
    Direct,
    Reject,
}

/// Transient picker data. Rules store executable basenames only.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RouteApp {
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub kind: RuleKind,
    pub values: String,
    pub policy: Policy,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    pub id: String,
    pub name: String,
    pub fallback: Policy,
    pub bypass_lan: bool,
    /// Ordered rules for the current default. Keep the original field so that
    /// existing profiles and backups retain their exact routing behaviour.
    pub rules: Vec<Rule>,
    /// The other set is compiled behind a separate mode when running the managed core.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_rules: Vec<Rule>,
}

impl Route {
    /// Reserved identity for the built-in profile. User profiles with the
    /// same display name never acquire geographic rules by accident.
    pub const RUSSIA_ID: &'static str = "chuma:bypass-russia";

    pub fn bypass_russia() -> Self {
        Self {
            id: Self::RUSSIA_ID.into(),
            name: "Bypass Russia".into(),
            bypass_lan: true,
            ..Self::default()
        }
    }

    pub fn display_name(&self, language: Language) -> &str {
        if self.id == "default" && self.name == "Основной" {
            language.text("Основной", "Default")
        } else {
            &self.name
        }
    }

    pub fn select_default(&mut self, policy: Policy) {
        if self.id == Self::RUSSIA_ID {
            return;
        }
        if self.fallback != policy && policy != Policy::Reject {
            std::mem::swap(&mut self.rules, &mut self.other_rules);
            self.fallback = policy;
        }
    }

    pub fn exception_policy(&self) -> Policy {
        if self.fallback == Policy::Direct {
            Policy::Proxy
        } else {
            Policy::Direct
        }
    }

    pub fn count_for(&self, policy: Policy) -> usize {
        if self.fallback == policy {
            self.rules.len()
        } else {
            self.other_rules.len()
        }
    }

    pub fn new_exception(&self, kind: RuleKind) -> Rule {
        Rule {
            kind,
            values: String::new(),
            policy: self.exception_policy(),
            enabled: true,
        }
    }
}

impl Default for Route {
    fn default() -> Self {
        Self {
            id: "default".into(),
            name: "Основной".into(),
            fallback: Policy::Proxy,
            bypass_lan: false,
            rules: Vec::new(),
            other_rules: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Routing {
    pub selected: String,
    pub profiles: Vec<Route>,
}
impl Default for Routing {
    fn default() -> Self {
        let route = Route::default();
        Self {
            selected: route.id.clone(),
            profiles: vec![route],
        }
    }
}
impl Routing {
    pub fn active(&self) -> Option<&Route> {
        self.profiles.iter().find(|r| r.id == self.selected)
    }
    pub fn active_mut(&mut self) -> Option<&mut Route> {
        self.profiles.iter_mut().find(|r| r.id == self.selected)
    }
}

#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub struct Usage {
    pub upload: u64,
    pub download: u64,
    pub total: Option<u64>,
    pub expires: Option<u64>,
}

#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub host: Option<String>,
    pub updated: u64,
    pub refresh_hours: u16,
    pub count: usize,
    pub skipped: usize,
    pub usage: Option<Usage>,
    pub last_error: Option<String>,
    pub agent: String,
}

#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub struct Server {
    pub id: String,
    pub source: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub protocol: String,
    pub transport: String,
    pub tls: String,
    pub country: Option<String>,
    pub favorite: bool,
    pub insecure: bool,
    pub latency: Option<i32>,
    pub tested: Option<TestKind>,
    pub bytes_per_s: Option<u64>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Severity {
    Info,
    Warn,
    Error,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Event<M = String> {
    pub time: u64,
    pub level: Severity,
    pub text: M,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Idle,
    Starting,
    Ready,
    Verified,
    Unverified,
    Stopping,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum TestKind {
    Tcp,
    Url,
    Speed,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Progress {
    pub test: TestKind,
    pub completed: usize,
    pub total: usize,
    pub successful: usize,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Live<M = String> {
    pub phase: Phase,
    pub server: Option<String>,
    pub message: M,
    pub elapsed: u64,
    pub upload: u64,
    pub download: u64,
    pub up_rate: u64,
    pub down_rate: u64,
    pub connections: usize,
    pub test: Option<Progress>,
    pub updating: Vec<String>,
}
impl<M> Live<M> {
    /// Keep a typed diagnostic in the engine, but expose a single localized
    /// string to the UI without changing the existing IPC format.
    pub fn map_message<N>(&self, render: impl FnOnce(&M) -> N) -> Live<N> {
        Live {
            phase: self.phase,
            server: self.server.clone(),
            message: render(&self.message),
            elapsed: self.elapsed,
            upload: self.upload,
            download: self.download,
            up_rate: self.up_rate,
            down_rate: self.down_rate,
            connections: self.connections,
            test: self.test.clone(),
            updating: self.updating.clone(),
        }
    }

    pub fn running(&self) -> bool {
        matches!(
            self.phase,
            Phase::Ready | Phase::Verified | Phase::Unverified
        )
    }
    pub fn busy(&self) -> bool {
        matches!(self.phase, Phase::Starting | Phase::Stopping)
    }
}

#[derive(Clone, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub struct Capabilities {
    pub suggested_port: u16,
    pub core: Option<String>,
    pub xray: bool,
    pub system_proxy: bool,
    pub elevated: bool,
    pub autostart: bool,
    pub tray: bool,
    pub vault: String,
}

#[derive(Clone, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub revision: u64,
    pub sources: Vec<Source>,
    pub servers: Vec<Server>,
    pub selected: Option<String>,
    pub settings: Settings,
    pub routing: Routing,
    pub events: Vec<Event>,
    pub capabilities: Capabilities,
}
impl Snapshot {
    pub fn server(&self, id: &str) -> Option<&Server> {
        self.servers.iter().find(|s| s.id == id)
    }
    pub fn selected_server(&self) -> Option<&Server> {
        self.server(self.selected.as_deref()?)
    }
    pub fn source(&self, id: &str) -> Option<&Source> {
        self.sources.iter().find(|s| s.id == id)
    }
}

#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Import {
    /// An existing source for a replace operation. A new source otherwise.
    pub source: Option<String>,
    pub name: String,
    pub remote: bool,
    pub content: String,
    pub refresh_hours: u16,
    pub agent: String,
}

#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Preview {
    pub ticket: String,
    pub name: String,
    pub host: Option<String>,
    pub count: usize,
    pub skipped: usize,
    pub duplicates: usize,
    pub protocols: Vec<(String, usize)>,
    pub sample: Vec<String>,
    pub warnings: Vec<String>,
    pub usage: Option<Usage>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportKind {
    Json,
    Link,
    Qr,
    Configuration,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    Poll {
        revision: u64,
    },
    Preview(Import),
    Commit {
        ticket: String,
        name: String,
    },
    Discard {
        ticket: String,
    },
    Update {
        source: Option<String>,
    },
    EditSource {
        id: String,
        name: String,
        refresh_hours: u16,
        agent: String,
    },
    DeleteSource {
        id: String,
    },
    Select {
        id: String,
    },
    Favorite {
        id: String,
    },
    Rename {
        id: String,
        name: String,
    },
    EditServer {
        id: String,
        json: String,
    },
    Duplicate {
        id: String,
    },
    DeleteServers {
        ids: Vec<String>,
    },
    Export {
        id: String,
        kind: ExportKind,
    },
    Test {
        ids: Vec<String>,
        kind: TestKind,
    },
    CancelTest,
    Connect {
        id: String,
    },
    Disconnect,
    Verify,
    CheckTun(Settings),
    NormalizeRule(Rule),
    Configure(Settings),
    SetTheme(Theme),
    SetAppIcon(AppIcon),
    SetLanguage(Language),
    /// Switch the current profile's saved rules, without sending a rule editor draft.
    SetRouteMode {
        profile: String,
        policy: Policy,
    },
    SaveRouting(Routing),
    /// Issued exclusively by the explicit save-and-reconnect action.
    ReconnectRouting {
        server: String,
        routing: Routing,
    },
    ClearEvents,
    DecodeQr {
        encoded: String,
    },
    Backup {
        password: String,
    },
    Restore {
        password: String,
        encoded: String,
    },
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply {
    State {
        snapshot: Option<Box<Snapshot>>,
        live: Live,
    },
    Preview(Preview),
    Text(String),
    Rule(Rule),
    Done(String),
}

pub fn bytes(n: u64) -> String {
    Language::Russian.bytes(n)
}

pub fn duration(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

pub fn server_count(n: usize) -> String {
    Language::Russian.server_count(n)
}

/// Client-specific subscription wrappers accepted in all import entry points.
/// Do not classify arbitrary custom URL schemes as network requests.
pub fn subscription_wrapper(input: &str) -> Option<(&str, &str, &str)> {
    let (scheme, tail) = input.split_once("://")?;
    let end = tail.find(['/', '?', '#']).unwrap_or(tail.len());
    let (command, rest) = tail.split_at(end);
    let known = match scheme.to_ascii_lowercase().as_str() {
        "throne" => command.eq_ignore_ascii_case("addsub"),
        "happ" | "hiddify" | "streisand" | "v2raytun" | "v2rayng" => {
            matches!(
                command.to_ascii_lowercase().as_str(),
                "add" | "import" | "subscription"
            )
        }
        "sing-box" => command.eq_ignore_ascii_case("import-remote-profile"),
        "clash" | "clash-verge" => command.eq_ignore_ascii_case("install-config"),
        _ => false,
    };
    known.then_some((scheme, command, rest))
}

/// Copying from a messenger may wrap a link in angle brackets, quotes or code
/// marks. Unwrap only an explicit URI, never an HTML tag or an embedded link.
pub fn import_text(input: &str) -> &str {
    let raw =
        input.trim_matches(|c: char| c.is_whitespace() || matches!(c, '\u{feff}' | '\u{200b}'));
    if !matches!(
        raw.as_bytes().first(),
        Some(b'<' | b'"' | b'\'' | b'`' | b'[')
    ) || raw.contains(['\n', '\r'])
    {
        return raw;
    }
    let markdown = raw.starts_with('[');
    let inner = if markdown {
        raw.strip_suffix(')')
            .and_then(|s| s.split_once("](").map(|(_, url)| url))
    } else {
        let start = raw.as_bytes()[0] as char;
        let end = if start == '<' { '>' } else { start };
        raw.strip_prefix(start).and_then(|s| s.strip_suffix(end))
    };
    if let Some(link) = inner.map(str::trim)
        && let Some((scheme, _)) = link.split_once("://")
        && !link.contains(['<','>'])
        && uri_scheme(scheme)
        // Do not download a hidden URL just because its markdown label was pasted.
        && (!markdown || is_local_uri(link))
    {
        return link;
    }
    raw
}

fn uri_scheme(scheme: &str) -> bool {
    scheme
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphabetic)
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

/// Send non-subscription URIs to the offline parser. It validates the protocol
/// and configuration. This function never launches a protocol handler.
fn is_local_uri(s: &str) -> bool {
    s.split_once("://").is_some_and(|(scheme, _)| {
        uri_scheme(scheme)
            && !scheme.eq_ignore_ascii_case("https")
            && !scheme.eq_ignore_ascii_case("http")
            && subscription_wrapper(s).is_none()
    })
}

pub fn looks_like_profile(input: &str) -> bool {
    let s = import_text(input);
    !s.contains(['\n', '\r']) && is_local_uri(s)
}

impl Import {
    /// The subscription textbox can receive a direct share URL. Never attempt
    /// an HTTP fetch for that URL or require an active update proxy for it.
    pub fn downloads(&self) -> bool {
        self.remote && (self.source.is_some() || !looks_like_profile(&self.content))
    }
}

pub fn looks_like_subscription(raw: &str) -> bool {
    let data = import_text(raw);
    if data.contains(['\n', '\r']) {
        return false;
    }
    if subscription_wrapper(data).is_some() {
        return true;
    }
    let Some((scheme, rest)) = data.split_once("://") else {
        return false;
    };
    matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https")
        && !rest
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .contains('@')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copied_links_have_unambiguous_destinations() {
        let local = "VLESS://user@example.com:443?security=tls#Example";
        for text in [
            local.to_owned(),
            format!("\u{feff} <{local}> \u{200b}"),
            format!("[Server]({local})"),
            format!("\"{local}\""),
        ] {
            assert_eq!(import_text(&text), local);
            assert!(looks_like_profile(&text));
            assert!(!looks_like_subscription(&text));
            let import = Import {
                content: text,
                remote: true,
                ..Default::default()
            };
            assert!(!import.downloads());
        }
        let url = "https://example.org/sub?id=%2FAb+C%3D&ref=1";
        assert!(looks_like_subscription(&format!(" <{url}> ")));
        assert_eq!(import_text(&format!("<{url}>")), url);
        for text in [
            format!("[Click]({url})"),
            format!("<a href=\"{url}\">Test</a>"),
            format!("{url}\n{local}"),
        ] {
            assert!(!looks_like_subscription(&text));
            assert!(!looks_like_profile(&text));
        }
    }

    #[test]
    fn original_route_json_retains_its_rules_in_the_current_mode() {
        for (start, alt) in [
            (Policy::Direct, Policy::Proxy),
            (Policy::Proxy, Policy::Direct),
        ] {
            let json = format!(
                r#"{{"id":"old","name":"Старый","fallback":"{start:?}","bypass_lan":true,"rules":[{{"kind":"Suffix","policy":"{alt:?}","enabled":true,"values":"example.org"}}]}}"#
            );
            let mut route: Route = serde_json::from_str(&json).unwrap();
            let old = route.clone();
            assert!(route.bypass_lan);
            assert_eq!(route.rules.len(), 1);
            assert_eq!(route.new_exception(RuleKind::Process).policy, alt);
            route.select_default(alt);
            assert_eq!(route.count_for(start), 1);
            assert_eq!(route.count_for(alt), 0);
            assert!(route.rules.is_empty());
            assert_eq!(route.new_exception(RuleKind::Cidr).policy, start);
            route.select_default(alt);
            route.select_default(Policy::Reject);
            assert_eq!(route.fallback, alt);
            route.select_default(start);
            assert_eq!(route, old);
        }
    }

    #[test]
    fn russian_formatting() {
        assert_eq!(server_count(111), "111 серверов");
        assert_eq!(server_count(121), "121 сервер");
        assert_eq!(server_count(123), "123 сервера");
        assert_eq!(bytes(1536), "1,5 КБ");
        assert_eq!(duration(90000), "25:00:00");
    }
}
