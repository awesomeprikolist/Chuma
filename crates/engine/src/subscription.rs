use crate::{
    Result, clean,
    import::{self, Parsed, Profile},
    label, new_id, now,
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD},
};
use chuma_model::*;
use reqwest::{
    blocking::Client,
    header::{HeaderMap, HeaderValue},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::{io::Read, time::Duration};
use url::Url;

#[cfg(windows)]
mod web;

pub const DEFAULT_AGENT: &str = concat!(
    "Chuma/",
    env!("CARGO_PKG_VERSION"),
    " (sing-box; compatible)"
);
#[derive(Clone, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub url: Option<String>,
    pub updated: u64,
    pub last_attempt: u64,
    pub refresh_hours: u16,
    pub agent: String,
    pub usage: Option<Usage>,
    pub skipped: usize,
    pub last_error: Option<crate::Diagnostic>,
    pub profiles: Vec<Profile>,
}
impl Group {
    pub fn local(name: String) -> Self {
        Self {
            id: new_id(),
            name,
            url: None,
            updated: now(),
            last_attempt: 0,
            refresh_hours: 0,
            agent: String::new(),
            usage: None,
            skipped: 0,
            last_error: None,
            profiles: vec![],
        }
    }
    pub fn info(&self, mask: bool) -> Source {
        self.info_in(mask, Language::Russian)
    }
    pub(crate) fn info_in(&self, mask: bool, language: Language) -> Source {
        let host = self.url.as_deref().and_then(|u| source_host(u, false));
        let mut name = self.name.clone();
        if mask {
            if let Some(host) = &host {
                name = import::mask_host(&name, host)
            }
            if let Some(p) = self.profiles.first()
                && name == p.name
            {
                name = import::mask_host(&name, &import::address(&p.config).unwrap_or_default().0);
            }
        }
        Source {
            id: self.id.clone(),
            name,
            host: host.map(|s| if mask { "••••••".into() } else { s }),
            updated: self.updated,
            refresh_hours: self.refresh_hours,
            agent: self.agent.clone(),
            usage: self.usage.clone(),
            count: self.profiles.len(),
            skipped: self.skipped,
            last_error: self
                .last_error
                .as_ref()
                .map(|e| e.translated(language).to_owned()),
        }
    }
    pub fn due(&self, t: u64) -> bool {
        self.url.is_some()
            && self.refresh_hours > 0
            && t.saturating_sub(self.updated) >= self.refresh_hours as u64 * 3600
            && t.saturating_sub(self.last_attempt) >= 15 * 60
    }
    pub fn draft(&self) -> Import {
        Import {
            source: Some(self.id.clone()),
            name: self.name.clone(),
            remote: true,
            content: self.url.clone().unwrap_or_default(),
            refresh_hours: self.refresh_hours,
            agent: self.agent.clone(),
        }
    }
    // Preserve decisions across updates. A key rotation keeps the selected server
    // only if (name, protocol, host, port) identifies a unique old and new entry.
    pub fn reconcile(&mut self, old: &Group) {
        let stable = |p: &Profile| {
            (
                p.name.clone(),
                import::protocol(&p.config),
                import::address(&p.config).ok(),
            )
        };
        let exact: HashMap<_, _> = old.profiles.iter().map(|p| (p.fingerprint(), p)).collect();
        let mut old_keys = HashMap::new();
        let mut new_keys = HashMap::new();
        for p in &old.profiles {
            old_keys
                .entry(stable(p))
                .and_modify(|v| *v = None)
                .or_insert(Some(p));
        }
        for p in &self.profiles {
            *new_keys.entry(stable(p)).or_insert(0usize) += 1;
        }
        let existing: HashSet<_> = self.profiles.iter().map(Profile::fingerprint).collect();
        for p in &mut self.profiles {
            let identity = stable(p);
            let fp = p.fingerprint();
            let candidate = exact.get(&fp).copied().or_else(|| {
                if new_keys.get(&identity) != Some(&1) {
                    return None;
                }
                old_keys
                    .get(&identity)
                    .copied()
                    .flatten()
                    .filter(|o| !existing.contains(&o.fingerprint()))
            });
            if let Some(prev) = candidate {
                p.id = prev.id.clone();
                p.favorite = prev.favorite;
                p.nickname = prev.nickname.clone();
                if fp == prev.fingerprint() {
                    p.latency = prev.latency;
                    p.tested = prev.tested;
                    p.bytes_per_s = prev.bytes_per_s;
                }
            }
        }
        self.id = old.id.clone();
    }
}

#[derive(Clone)]
pub struct Prepared {
    pub group: Group,
    pub preview: Preview,
    pub replaces: Option<String>,
}
pub fn validate_agent(agent: &str) -> Result<()> {
    if agent.len() > 256 || (!agent.is_empty() && HeaderValue::from_str(agent).is_err()) {
        return Err("Проверьте значение User-Agent. Допустимо до 256 байт.".into());
    }
    Ok(())
}
pub fn source_host(raw: &str, mask: bool) -> Option<String> {
    let url = Url::parse(raw).ok()?;
    Some(if mask {
        "••••••".into()
    } else {
        url.host_str()?.to_owned()
    })
}
pub fn url_for(input: &str) -> Result<Url> {
    use percent_encoding::percent_decode_str;
    let input = import_text(input);
    if input.len() > 32 * 1024 || input.chars().any(|c| c.is_control()) {
        return Err("Проверьте длину и формат адреса подписки.".into());
    }
    let decode = |s: &str| {
        percent_decode_str(s)
            .decode_utf8()
            .map(|s| s.into_owned())
            .map_err(|_| "Неверная кодировка ссылки.")
    };
    let mut name = None;
    let mut raw = input.to_owned();
    if let Some((scheme, _, rest)) = subscription_wrapper(input) {
        let (body, fragment) = rest.split_once('#').unwrap_or((rest, ""));
        if !fragment.is_empty() {
            name = Some(decode(fragment)?)
        }
        let payload = body.strip_prefix('/').unwrap_or(body);
        if let Some(query) = payload.strip_prefix('?') {
            let mut url = None;
            for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
                match key.as_ref() {
                    "url" | "link" | "config" if url.is_none() => url = Some(value.into_owned()),
                    "name" | "title" | "remarks" if name.is_none() => {
                        name = Some(value.into_owned())
                    }
                    _ => (),
                }
            }
            raw = url.ok_or("В ссылке пропущен адрес подписки.")?;
        } else if payload.contains("://") {
            // Embedded URLs may contain a signed query. Never decode it twice.
            raw = payload.to_owned();
        } else {
            raw = decode(payload.split('?').next().unwrap_or(""))?;
            if !raw.contains("://") && scheme.eq_ignore_ascii_case("throne") {
                let encoded = raw.trim_end_matches('=');
                let bytes = STANDARD_NO_PAD
                    .decode(encoded)
                    .or_else(|_| URL_SAFE_NO_PAD.decode(encoded))
                    .map_err(|_| "Не удалось прочитать ссылку Throne.")?;
                raw =
                    String::from_utf8(bytes).map_err(|_| "Не удалось прочитать адрес подписки.")?;
            }
        }
    }
    let raw = raw.trim();
    let mut u = Url::parse(raw).map_err(|_| "Введите полную ссылку на подписку.")?;
    if raw.len() > 8192
        || raw.chars().any(|c| c.is_control())
        || !matches!(u.scheme(), "http" | "https")
        || !u.has_host()
        || !u.username().is_empty()
        || u.password().is_some()
    {
        return Err(
            "Для подписки нужна ссылка HTTP или HTTPS без логина и пароля в адресе.".into(),
        );
    }
    if let Some(name) = name.filter(|s| !s.trim().is_empty()) {
        u.set_fragment(Some(&name.replace('%', "%25")));
    }
    Ok(u)
}
fn quota(header: &str) -> Usage {
    let mut usage = Usage::default();
    for piece in header.split(';') {
        if let Some((key, value)) = piece.split_once('=')
            && let Ok(n) = value.trim().parse::<u64>()
        {
            match key.trim().to_ascii_lowercase().as_str() {
                "total" if n != 0 => usage.total = Some(n),
                "expire" if n != 0 => usage.expires = Some(n),
                "download" => usage.download = n,
                "upload" => usage.upload = n,
                _ => {}
            }
        }
    }
    usage
}
fn header(map: &HeaderMap, key: &str) -> Option<String> {
    let s = map.get(key)?.to_str().ok()?;
    if let Some(raw) = s.strip_prefix("base64:") {
        let data = STANDARD_NO_PAD.decode(raw.trim_end_matches('=')).ok()?;
        String::from_utf8(data).ok()
    } else {
        Some(s.into())
    }
}
struct Download {
    body: String,
    name: Option<String>,
    usage: Option<Usage>,
    hours: Option<u16>,
}
fn is_page(body: &str) -> bool {
    let start = import_text(body);
    start.starts_with('<') && !start.lines().next().is_some_and(looks_like_profile)
}

fn fetch(url: Url, agent: &str, proxy: Option<u16>) -> Result<Download> {
    let result = direct(url.clone(), agent, proxy)?;
    if is_page(&result.body) {
        #[cfg(windows)]
        if web::supported(&url)
            && result
                .body
                .as_bytes()
                .windows(7)
                .any(|s| s.eq_ignore_ascii_case(b"<script"))
        {
            return web::load(url, agent, proxy);
        }
        return Err("Сервис вернул страницу сайта. Скопируйте ссылку подписки для VPN-клиентов или прямой ключ vless://.".into());
    }
    Ok(result)
}

fn direct(url: Url, agent: &str, proxy: Option<u16>) -> Result<Download> {
    let mut builder = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(22))
        .connect_timeout(Duration::from_secs(9))
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.error("redirect limit");
            }
            if attempt
                .previous()
                .first()
                .is_none_or(|first| first.origin() != attempt.url().origin())
            {
                return attempt.stop();
            }
            attempt.follow()
        }))
        .user_agent(if agent.is_empty() {
            DEFAULT_AGENT
        } else {
            agent
        });
    if let Some(port) = proxy {
        builder = builder.proxy(
            reqwest::Proxy::all(format!("http://127.0.0.1:{port}"))
                .map_err(|_| "Прокси недоступен.")?,
        );
    }
    let client = builder
        .build()
        .map_err(|_| "Не удалось создать HTTP-клиент.")?;
    let response = client
        .get(url)
        .header(
            reqwest::header::ACCEPT,
            "text/plain, application/json, application/yaml, application/octet-stream, */*;q=0.1",
        )
        .send()
        .map_err(|e| {
            if e.is_timeout() {
                "Подписка не ответила за 22 секунды."
            } else {
                "Не удалось загрузить подписку. Проверьте сеть, адрес и сертификат."
            }
        })?;
    if response.status().is_redirection() {
        return Err(
            "Провайдер перенаправил запрос на другой адрес. Используйте конечную ссылку.".into(),
        );
    }
    if !response.status().is_success() {
        return Err(crate::Diagnostic::http(response.status().as_u16()));
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_INPUT as u64)
    {
        return Err("Размер подписки превышает 8 МБ.".into());
    }
    let headers = response.headers().clone();
    let mut bytes = Vec::new();
    response
        .take(MAX_INPUT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Ошибка чтения подписки.")?;
    download(&headers, bytes)
}

fn download(headers: &HeaderMap, bytes: Vec<u8>) -> Result<Download> {
    let usage = header(headers, "subscription-userinfo").map(|s| quota(&s));
    let name = header(headers, "profile-title")
        .map(|s| clean(&s, 120))
        .filter(|s| !s.is_empty());
    let hours = header(headers, "profile-update-interval")
        .or_else(|| header(headers, "x-profile-update-interval"))
        .and_then(|v| v.parse().ok())
        .filter(|n| (1..=720).contains(n));
    if bytes.len() > MAX_INPUT {
        return Err("Размер подписки превышает 8 МБ.".into());
    }
    let body = String::from_utf8(bytes).map_err(|_| "Ожидался текст подписки UTF-8.")?;
    Ok(Download {
        body,
        name,
        usage,
        hours,
    })
}

pub fn prepare(draft: Import, proxy: Option<u16>) -> Result<Prepared> {
    prepare_in(draft, proxy, Language::Russian)
}

pub(crate) fn prepare_in(
    draft: Import,
    proxy: Option<u16>,
    language: Language,
) -> Result<Prepared> {
    validate_agent(&draft.agent)?;
    if draft.refresh_hours > 720 && draft.refresh_hours != u16::MAX {
        return Err("Период обновления не может превышать 720 часов.".into());
    }
    let mut group = Group::local(clean(&draft.name, 120));
    let input = if draft.downloads() {
        let mut u = url_for(&draft.content)?;
        let suggested = u
            .fragment()
            .map(|s| {
                percent_encoding::percent_decode_str(s)
                    .decode_utf8_lossy()
                    .to_string()
            })
            .unwrap_or_default();
        u.set_fragment(None);
        let dl = fetch(u.clone(), &draft.agent, proxy)?;
        if group.name.is_empty() {
            group.name = if !suggested.trim().is_empty() {
                label(&suggested)?
            } else {
                dl.name.unwrap_or_else(|| {
                    u.host_str()
                        .unwrap_or(language.text("Подписка", "Subscription"))
                        .to_string()
                })
            }
        }
        group.url = Some(u.to_string());
        group.usage = dl.usage;
        group.refresh_hours = if draft.refresh_hours == u16::MAX {
            dl.hours.unwrap_or(24)
        } else {
            draft.refresh_hours
        };
        group.agent = draft.agent;
        dl.body
    } else {
        draft.content
    };
    let Parsed {
        profiles,
        skipped,
        duplicates,
        mut warnings,
        ..
    } = import::parse(&input)?;
    if group.name.is_empty() {
        group.name = if profiles.len() == 1 {
            profiles[0].name.clone()
        } else {
            language.text("Локальные серверы", "Local servers").into()
        }
    }
    if group.url.as_ref().is_some_and(|s| s.starts_with("http://")) {
        warnings.push("Подписка передаётся по HTTP без шифрования.".into())
    }
    let mut protocols = BTreeMap::new();
    for p in &profiles {
        *protocols
            .entry(import::protocol(&p.config).to_owned())
            .or_default() += 1usize;
    }
    let preview = Preview {
        ticket: new_id(),
        name: group.name.clone(),
        host: group.url.as_ref().and_then(|s| source_host(s, false)),
        count: profiles.len(),
        skipped,
        duplicates,
        protocols: protocols.into_iter().collect(),
        sample: profiles.iter().take(6).map(|p| p.name.clone()).collect(),
        warnings: warnings
            .iter()
            .map(|e| e.translated(language).to_owned())
            .collect(),
        usage: group.usage.clone(),
    };
    group.profiles = profiles;
    group.skipped = skipped;
    group.updated = now();
    group.last_attempt = now();
    Ok(Prepared {
        group,
        preview,
        replaces: draft.source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrappers_keep_signed_queries_and_optional_titles() {
        let expected = "https://sub.example.org/i/abc?token=%2FAb+C%3D&v=1";
        let encoded =
            percent_encoding::utf8_percent_encode(expected, percent_encoding::NON_ALPHANUMERIC)
                .to_string();
        for link in [
            format!("throne://addsub/{expected}#Paris"),
            format!(
                "throne://addsub/{}",
                URL_SAFE_NO_PAD.encode(format!("{expected}#Paris"))
            ),
            format!("THRONE://addsub/{encoded}#Paris"),
            format!("hiddify://import/{encoded}#Paris"),
            format!("streisand://import/{expected}#Paris"),
            format!("happ://add/{expected}#Paris"),
            format!("sing-box://import-remote-profile?url={encoded}&name=Paris"),
            format!("clash://install-config?url={encoded}&name=Paris"),
        ] {
            assert!(looks_like_subscription(&link));
            let url = url_for(&link).unwrap();
            assert_eq!(url.as_str(), format!("{expected}#Paris"));
        }
        for link in [
            "throne://addsub/file%3A%2F%2F%2Fa",
            "clash://install-config?url=ftp://example.org",
            "https://user:pass@example.org",
            "happ://crypt5/blob",
            "https://a.example\nhttps://b.example",
        ] {
            assert!(url_for(link).is_err())
        }
        assert!(!looks_like_subscription(
            "https://user:pass@example.org:443"
        ));
        assert!(!looks_like_subscription(
            "https://first.example\nsocks5://example.org"
        ));
    }
}
