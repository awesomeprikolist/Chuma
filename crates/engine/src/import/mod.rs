//! Convert untrusted data into individual outbound profiles. Neither the provider's
//! inbounds, DNS, UI, routing, experimental settings nor external commands survive.
mod advanced;
mod formats;
mod links;
mod validate;
pub mod xray;
use crate::{Result, clean, new_id};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD},
};
use chuma_model::{MAX_INPUT, MAX_NODES, Server, TestKind};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use url::Url;
pub use validate::{address, check, describe, protocol, transport};

#[derive(Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub nickname: Option<String>,
    pub config: Value,
    pub link: Option<String>,
    pub favorite: bool,
    #[serde(default)]
    pub latency: Option<i32>,
    #[serde(default)]
    pub tested: Option<TestKind>,
    #[serde(default)]
    pub bytes_per_s: Option<u64>,
}

impl Profile {
    pub fn new(name: &str, mut config: Value, link: Option<&str>) -> Result<Self> {
        if let Some(obj) = config.as_object_mut() {
            obj.remove("tag");
        }
        check(&config)?;
        let name = clean(name, 120);
        let name = if name.is_empty() {
            let (host, port) = address(&config)?;
            format!("{host}:{port}")
        } else {
            name
        };
        Ok(Self {
            id: new_id(),
            name,
            nickname: None,
            config,
            link: link.map(str::to_string),
            favorite: false,
            latency: None,
            tested: None,
            bytes_per_s: None,
        })
    }
    pub fn title(&self) -> &str {
        self.nickname.as_deref().unwrap_or(&self.name)
    }
    pub fn fingerprint(&self) -> [u8; 32] {
        // serde_json maps are sorted. Credentials and transports are part of the identity.
        Sha256::digest(serde_json::to_vec(&self.config).unwrap_or_default()).into()
    }
    pub fn info(&self, source: &str, mask: bool) -> Server {
        let (host, port) = address(&self.config).unwrap_or_default();
        let title = self.title();
        let name = if mask {
            mask_host(title, &host)
        } else {
            title.to_owned()
        };
        let (tls, insecure) = describe(&self.config);
        Server {
            id: self.id.clone(),
            source: source.into(),
            name,
            host: if mask {
                "••••••".into()
            } else {
                host
            },
            port,
            protocol: protocol(&self.config).into(),
            transport: transport(&self.config),
            tls,
            country: country(title).or_else(|| country(&self.name)),
            favorite: self.favorite,
            insecure,
            latency: self.latency,
            tested: self.tested,
            bytes_per_s: self.bytes_per_s,
        }
    }

    pub fn export_config(&self) -> Value {
        let mut v = self.config.clone();
        v["tag"] = json!(self.title());
        v
    }
    pub fn share(&self) -> String {
        if let Some(link) = &self.link {
            return link.clone();
        }
        format!(
            "chuma://profile/{}",
            URL_SAFE_NO_PAD.encode(self.export_config().to_string())
        )
    }
}

pub(crate) fn mask_host(title: &str, host: &str) -> String {
    if host.is_empty() {
        return title.to_owned();
    }
    // ASCII folding preserves byte offsets, including non-Latin profile names.
    let mut result = title.to_owned();
    let lower = title.to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    let offsets = lower
        .match_indices(&host)
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    for i in offsets.into_iter().rev() {
        result.replace_range(i..i + host.len(), "••••")
    }
    result
}

fn country(name: &str) -> Option<String> {
    let flag: Vec<_> = name
        .chars()
        .filter(|c| matches!(c, '🇦'..='🇿'))
        .take(2)
        .collect();
    if flag.len() == 2 {
        return Some(
            flag.iter()
                .filter_map(|&c| char::from_u32(c as u32 - '🇦' as u32 + 'a' as u32))
                .collect(),
        );
    }
    let s = name.to_lowercase();
    let first = s
        .split(|c: char| !c.is_alphanumeric())
        .find(|v| !v.is_empty())
        .unwrap_or("");
    for (code, words) in [
        ("de", "germany|berlin|frankfurt|германи|франкфурт|берлин"),
        ("nl", "netherlands|amsterdam|нидерланд|амстердам|голланди"),
        (
            "us",
            "united states|new york|los angeles|сша|нью-йорк|usa|чикаго",
        ),
        ("gb", "united kingdom|london|лондон|британи|англи"),
        ("fr", "france|paris|франци|париж"),
        ("fi", "finland|helsinki|финлянди|хельсинки"),
        ("jp", "japan|tokyo|япони|токио"),
        ("sg", "singapore|сингапур"),
        ("kr", "seoul|сеул|корея"),
        ("hk", "hong kong|гонконг"),
        ("ca", "canada|toronto|канад|торонто"),
        ("ru", "russia|moscow|росси|москва|петербург"),
        ("se", "sweden|stockholm|швеци|стокгольм"),
        ("pl", "warsaw|poland|польша|варшава"),
        ("tr", "turkey|türkiye|istanbul|турци|стамбул"),
        ("ch", "switzerland|zurich|швейцари|цюрих"),
        ("at", "austria|vienna|австри|вена"),
        ("kz", "kazakhstan|almaty|казахстан|алмат"),
        ("es", "spain|madrid|испан|мадрид"),
        ("it", "italy|milan|итали|милан"),
        ("lv", "latvia|riga|латви|рига"),
        ("ee", "estonia|tallinn|эстони|таллин"),
        ("lt", "lithuania|vilnius|литва|вильнюс"),
        ("cz", "czech|prague|чехи|прага"),
        ("au", "australia|sydney|австрали|сидней"),
        ("ua", "ukraine|kyiv|украин|киев"),
        ("ae", "dubai|дубай|оаэ"),
        ("no", "norway|oslo|норвеги|осло"),
        ("in", "india|mumbai|индия|мумбаи"),
        ("il", "israel|израил"),
        ("br", "brazil|бразил"),
        ("ro", "romania|румыни"),
        ("bg", "bulgaria|болгари"),
        ("am", "armenia|армени|ереван"),
        ("ge", "georgia|грузи|тбилиси"),
        ("md", "moldova|молдова"),
        ("dk", "denmark|дания"),
    ] {
        if first == code
            || (first == "uk" && code == "gb")
            || words.split('|').any(|w| s.contains(w))
        {
            return Some(code.into());
        }
    }
    None
}

#[derive(Default)]
pub struct Parsed {
    pub profiles: Vec<Profile>,
    pub skipped: usize,
    pub duplicates: usize,
    pub warnings: Vec<crate::Diagnostic>,
    seen: HashSet<[u8; 32]>,
}
impl Parsed {
    fn push(&mut self, entry: Result<Profile>) -> Result<()> {
        if self.profiles.len() + self.skipped + self.duplicates >= MAX_NODES {
            return Err(crate::Diagnostic::Formatted {
                ru: format!("В одной группе допустимо до {MAX_NODES} записей."),
                en: format!("A group can contain up to {MAX_NODES} entries."),
            });
        }
        match entry {
            Ok(p) if self.seen.insert(p.fingerprint()) => {
                self.profiles.push(p);
            }
            Ok(_) => self.duplicates += 1,
            Err(e) => {
                self.skipped += 1;
                self.warn(e);
            }
        }
        Ok(())
    }
    fn warn(&mut self, message: crate::Diagnostic) {
        if self.warnings.len() < 6 && !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }
}

fn decode(s: &str) -> Result<String> {
    let s: String = s.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let s = s.trim_end_matches('=');
    STANDARD_NO_PAD
        .decode(s)
        .or_else(|_| URL_SAFE_NO_PAD.decode(s))
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| "Не удалось прочитать Base64.".into())
}
fn unescape(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().to_string()
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn number(v: &Value) -> Option<u16> {
    v.as_u64()
        .and_then(|n| u16::try_from(n).ok())
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|n| *n != 0)
}
fn host(u: &Url) -> Result<String> {
    u.host_str()
        .map(|s| s.trim_matches(['[', ']']).into())
        .ok_or_else(|| "Не указан адрес сервера.".into())
}

pub fn parse(input: &str) -> Result<Parsed> {
    if input.len() > MAX_INPUT {
        return Err("Размер подписки превышает 8 МБ.".into());
    }
    let input = chuma_model::import_text(input);
    if input.is_empty() {
        return Err("Нет данных для импорта.".into());
    }
    let mut out = Parsed::default();
    parse_inner(input, &mut out, 0)?;
    if out.profiles.is_empty() {
        return Err(out
            .warnings
            .first()
            .cloned()
            .unwrap_or_else(|| "В источнике нет поддерживаемых серверов.".into()));
    }
    if out.profiles.iter().any(|p| describe(&p.config).1) {
        out.warn("Часть профилей отключает проверку сертификатов. Запуск таких профилей по умолчанию запрещён.".into());
    }
    Ok(out)
}

fn parse_inner(input: &str, out: &mut Parsed, depth: usize) -> Result<()> {
    if depth > 4 {
        return Err("Слишком много вложенных форматов.".into());
    }
    let input = chuma_model::import_text(input);
    let first = input
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with(['#', ';']))
        .unwrap_or_default();
    if first.eq_ignore_ascii_case("[interface]") {
        return out.push(formats::wireguard(input));
    }
    if input
        .lines()
        .any(|l| matches!(l.trim(), "client" | "tls-client"))
        && input.lines().any(|l| l.trim().starts_with("remote "))
    {
        return out.push(formats::openvpn(input));
    }
    if input.starts_with('<') && !chuma_model::looks_like_profile(first) {
        return Err("Вместо конфигурации получен HTML. Вставьте прямую ссылку vless:// или выберите файл конфигурации.".into());
    }
    if input.starts_with(['[', '{']) {
        let docs = serde_json::Deserializer::from_str(input).into_iter::<Value>();
        for doc in docs {
            let v = doc.map_err(|e| crate::Diagnostic::json(e.line(), e.column()))?;
            formats::json_import(&v, out, depth + 1)?;
        }
        return Ok(());
    }
    if input
        .lines()
        .any(|l| l.trim_start().starts_with("proxies:"))
    {
        let v: Value = serde_yaml_ng::from_str(input).map_err(|_| "Неверный формат Clash YAML.")?;
        return formats::json_import(&v, out, depth + 1);
    }
    if !input.contains("://") {
        let data = decode(input).map_err(
            |_| "Используйте ссылку, список серверов, Base64, JSON, Clash YAML, .ovpn или .conf.",
        )?;
        return parse_inner(&data, out, depth + 1);
    }
    for line in input
        .lines()
        .map(chuma_model::import_text)
        .filter(|s| !s.is_empty() && !s.starts_with(['#', ';']))
    {
        if line.len() > 512 * 1024 {
            return Err("Один профиль превышает 512 КБ.".into());
        }
        let payload = if line
            .get(..7)
            .is_some_and(|s| s.eq_ignore_ascii_case("json://"))
        {
            Some(line.split_once('#').map(|(_, data)| data).unwrap_or(""))
        } else {
            line.strip_prefix("chuma://profile/")
                .or_else(|| line.strip_prefix("throne://add/"))
                .and_then(|data| data.split(['?', '#']).next())
        };
        if let Some(data) = payload {
            match decode(&unescape(data)) {
                Ok(d) => {
                    if let Err(e) = parse_inner(&d, out, depth + 1) {
                        out.push(Err(e))?
                    }
                }
                Err(e) => out.push(Err(e))?,
            }
        } else {
            out.push(links::parse_link(line))?;
        }
    }
    Ok(())
}
