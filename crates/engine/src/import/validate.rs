use super::*;
use std::net::IpAddr;

pub fn address(v: &Value) -> Result<(String, u16)> {
    let (host, port) = match text(v, "type") {
        "wireguard" => (
            text(&v["peers"][0], "address"),
            number(&v["peers"][0]["port"]),
        ),
        "openconnect" => {
            let url =
                Url::parse(text(v, "server")).map_err(|_| "Нужен адрес HTTPS для OpenConnect.")?;
            if url.scheme() != "https" || !url.username().is_empty() {
                return Err("OpenConnect требует HTTPS без данных входа в адресе.".into());
            }
            if url.password().is_some() {
                return Err("Уберите пароль из адреса OpenConnect.".into());
            }
            return valid_address(&super::host(&url)?, url.port_or_known_default());
        }
        "xray" => return xray::address(&v["outbound"]),
        "mieru" | "hysteria" | "hysteria2" => (text(v, "server"), advanced::primary_port(v)),
        "dnstt" | "masterdns" => (
            v["domain"]
                .as_str()
                .or_else(|| v["domain"][0].as_str())
                .unwrap_or(""),
            Some(53),
        ),
        _ => (text(v, "server"), number(&v["server_port"])),
    };
    valid_address(host, port)
}
pub(super) fn valid_address(host: &str, port: Option<u16>) -> Result<(String, u16)> {
    let host = host.trim_matches(['[', ']']);
    if host.is_empty()
        || host.len() > 253
        || (host.parse::<IpAddr>().is_err()
            && (host
                .chars()
                .any(|c| !c.is_alphanumeric() && !matches!(c, '.' | '-' | '_'))
                || host.starts_with('.')
                || host.contains("..")))
    {
        return Err("Некорректный адрес сервера.".into());
    }
    Ok((
        host.into(),
        port.filter(|v| *v != 0)
            .ok_or("Порт должен быть от 1 до 65535.")?,
    ))
}

// Imported data cannot request file I/O, override the dialer, start additional
// listeners or provide processes. Also applied to edits and restored backups.
fn safe_shape(v: &Value, depth: usize) -> Result<()> {
    if depth > 20 {
        return Err("Слишком глубокая вложенность JSON.".into());
    }
    match v {
        Value::Array(a) => {
            for item in a {
                safe_shape(item, depth + 1)?
            }
        }
        Value::Object(o) => {
            for (key, child) in o {
                let k = key.to_ascii_lowercase();
                if k.ends_with("_path")
                    || k.ends_with("_file")
                    || k.ends_with("file")
                        && matches!(
                            k.as_str(),
                            "certificatefile" | "keyfile" | "publickeyfile" | "masterkeylogfile"
                        )
                    || matches!(
                        k.as_str(),
                        "executable"
                            | "executable_path"
                            | "extra_args"
                            | "detour"
                            | "bind_interface"
                            | "inet4_bind_address"
                            | "inet6_bind_address"
                            | "routing_mark"
                            | "domain_resolver"
                            | "netns"
                            | "listen"
                            | "listen_port"
                            | "command"
                            | "script"
                            | "csd"
                            | "hip"
                            | "tncc"
                            | "fortinet_host_check"
                            | "realm"
                            | "path_to_key"
                            | "access"
                            | "outbounds"
                            | "inbounds"
                            | "proxysettings"
                            | "sockopt"
                            | "downloadsettings"
                            | "certificates"
                            | "masterkeylog"
                            | "keylogfile"
                            | "finalmask"
                    )
                    || (k == "system" && child != false)
                {
                    return Err("Профиль содержит запрещённые системные параметры, внешние файлы или зависимость от другого выхода.".into());
                }
                safe_shape(child, depth + 1)?
            }
        }
        Value::String(s) if s.contains('\0') => return Err("В профиле недопустимый символ.".into()),
        _ => (),
    }
    Ok(())
}

pub fn check(v: &Value) -> Result<()> {
    if !v.is_object() || v.to_string().len() > 512 * 1024 {
        return Err("Нужен JSON-объект профиля до 512 КБ.".into());
    }
    safe_shape(v, 0)?;
    let kind = text(v, "type");
    if !matches!(
        kind,
        "socks"
            | "http"
            | "shadowsocks"
            | "trojan"
            | "vmess"
            | "vless"
            | "hysteria"
            | "hysteria2"
            | "tuic"
            | "anytls"
            | "naive"
            | "shadowtls"
            | "ssh"
            | "wireguard"
            | "openvpn-client"
            | "openconnect"
            | "xray"
            | "snell"
            | "mieru"
            | "trusttunnel"
            | "ikev2-client"
            | "masque"
            | "masque-client"
            | "dnstt"
            | "masterdns"
    ) {
        return Err("Этот тип выхода не поддерживается.".into());
    }
    address(v)?;
    let needed = match kind {
        "shadowsocks" => vec!["method", "password"],
        "snell" => vec!["psk"],
        "vless" | "vmess" => vec!["uuid"],
        "trojan" | "anytls" | "hysteria2" => vec!["password"],
        "tuic" => vec!["uuid", "password"],
        "wireguard" | "masque" => vec!["private_key"],
        "dnstt" => vec!["public_key"],
        "mieru" | "trusttunnel" => vec!["username", "password"],
        "ssh" => vec!["user"],
        _ => vec![],
    };
    if needed.iter().any(|k| text(v, k).is_empty()) {
        return Err("Не хватает обязательных полей для выбранного протокола.".into());
    }
    if matches!(kind, "vless" | "vmess" | "tuic") && uuid::Uuid::parse_str(text(v, "uuid")).is_err()
    {
        return Err("В профиле указан некорректный UUID.".into());
    }
    if kind == "ssh" && text(v, "password").is_empty() && v["private_key"].is_null() {
        return Err("Для SSH укажите пароль или встроенный ключ.".into());
    }
    if kind == "ikev2-client"
        && text(v, "pre_shared_key").is_empty()
        && (text(v, "username").is_empty() || text(v, "password").is_empty())
        && v["eap_tls"].is_null()
        && v["client_key"].is_null()
    {
        return Err(
            "Для IKEv2 укажите имя и пароль, общий ключ или клиентский сертификат с ключом.".into(),
        );
    }
    if kind == "masque" && (v["address"].is_null() || text(v, "private_key").len() < 80) {
        return Err(
            "Для WARP MASQUE нужен адрес и приватный ключ в формате DER/Base64 или PEM.".into(),
        );
    }
    if matches!(kind, "trusttunnel" | "masque" | "masque-client") && v["tls"]["enabled"] != true {
        return Err("Выбранный тип соединения требует TLS.".into());
    }
    if kind == "snell" {
        let version = v["version"].as_u64().ok_or("Укажите версию Snell.")?;
        if !(4..=6).contains(&version) {
            return Err("Для Snell укажите версию 4, 5 или 6.".into());
        }
        if version == 6 && (!v["obfs_mode"].is_null() || !v["obfs_host"].is_null())
            || version != 6 && !v["mode"].is_null()
        {
            return Err("Поле mode относится к Snell 6, а obfs к версиям 4 и 5.".into());
        }
        if !matches!(text(v, "obfs_mode"), "" | "http" | "tls" | "none")
            || !matches!(text(v, "mode"), "" | "default" | "unshaped" | "unsafe-raw")
        {
            return Err("Неподдерживаемый режим Snell.".into());
        }
    }
    if kind == "shadowsocks" && !matches!(text(v, "plugin"), "" | "obfs-local" | "v2ray-plugin") {
        return Err("Разрешены только встроенные плагины Shadowsocks.".into());
    }
    if kind == "wireguard" {
        let peers = v["peers"]
            .as_array()
            .filter(|a| !a.is_empty() && a.len() <= 16)
            .ok_or("Отсутствуют пиры WireGuard.")?;
        for p in peers {
            valid_address(text(p, "address"), number(&p["port"]))?;
            if text(p, "public_key").is_empty() {
                return Err("Не указан публичный ключ пира WireGuard.".into());
            }
        }
        let addrs: Vec<_> = if let Some(a) = v["address"].as_str() {
            vec![a]
        } else {
            v["address"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| a.as_str().unwrap_or(""))
                .collect()
        };
        if addrs.is_empty() || addrs.iter().any(|a| a.parse::<ipnet::IpNet>().is_err()) {
            return Err("Укажите адрес интерфейса WireGuard с префиксом.".into());
        }
    }
    if kind == "xray" {
        xray::validate(&v["outbound"])?
    }
    if v["tls"]["reality"]["enabled"] == true && text(&v["tls"]["reality"], "public_key").is_empty()
    {
        return Err("Для REALITY нужен публичный ключ (pbk).".into());
    }
    if v["tls"]["enabled"] == true
        && !v["tls"]["insecure"].is_null()
        && !v["tls"]["insecure"].is_boolean()
    {
        return Err("Параметр проверки TLS должен быть логическим.".into());
    }
    Ok(())
}

pub fn protocol(v: &Value) -> &'static str {
    match text(v, "type") {
        "http" if v["tls"]["enabled"] == true => "HTTPS",
        "http" => "HTTP",
        "socks" => match text(v, "version") {
            "4" => "SOCKS4",
            "4a" => "SOCKS4a",
            _ => "SOCKS5",
        },
        "shadowsocks" => "Shadowsocks",
        "vless" => "VLESS",
        "vmess" => "VMess",
        "trojan" => "Trojan",
        "hysteria" => "Hysteria",
        "hysteria2" => "Hysteria2",
        "tuic" => "TUIC",
        "anytls" => "AnyTLS",
        "naive" => "Naïve",
        "ssh" => "SSH",
        "shadowtls" => "ShadowTLS",
        "openvpn-client" => "OpenVPN",
        "openconnect" => "OpenConnect",
        "snell" => "Snell",
        "mieru" => "Mieru",
        "trusttunnel" => "TrustTunnel",
        "ikev2-client" => "IKEv2",
        "masque" => "WARP MASQUE",
        "masque-client" => "MASQUE",
        "dnstt" => "DNSTT",
        "masterdns" => "MasterDNS",
        "wireguard" if v["amnezia_wg"].is_object() => "AmneziaWG",
        "wireguard" => "WireGuard",
        "xray" => match text(&v["outbound"], "protocol") {
            "vless" => "VLESS · Xray",
            "vmess" => "VMess · Xray",
            "trojan" => "Trojan · Xray",
            "shadowsocks" => "SS · Xray",
            "socks" => "SOCKS · Xray",
            "http" => "HTTP · Xray",
            _ => "Xray",
        },
        _ => "—",
    }
}
pub fn transport(v: &Value) -> String {
    let kind = text(v, "type");
    let net = if kind == "xray" {
        text(&v["outbound"]["streamSettings"], "network")
    } else {
        text(&v["transport"], "type")
    };
    match kind {
        "dnstt" | "masterdns" => return "DNS".into(),
        "mieru" => {
            return v["transport"]
                .as_str()
                .or_else(|| v["port_bindings"][0]["transport"].as_str())
                .unwrap_or("TCP")
                .to_uppercase();
        }
        "ikev2-client" => {
            return if v["transport"] == "tcp" {
                "TCP"
            } else {
                "UDP"
            }
            .into();
        }
        "masque" | "masque-client" => {
            return if v["http_version"] == 2 || matches!(number(&v["version"]), Some(1 | 2)) {
                "TCP"
            } else {
                "QUIC"
            }
            .into();
        }
        "naive" | "trusttunnel" if v["quic"] == true => return "QUIC".into(),
        _ => (),
    }
    match net {
        "grpc" => "gRPC".into(),
        "ws" => "WS".into(),
        "httpupgrade" => "HTTPUpgrade".into(),
        "" if matches!(kind, "hysteria" | "hysteria2" | "tuic") => "QUIC".into(),
        "" if kind == "wireguard" || v["network"] == "udp" => "UDP".into(),
        "" | "raw" => "TCP".into(),
        s => clean(s, 18).to_uppercase(),
    }
}
fn disabled_verification(v: &Value) -> bool {
    match v {
        Value::Array(values) => values.iter().any(disabled_verification),
        Value::Object(obj) => obj.iter().any(|(key, value)| {
            (matches!(
                key.to_ascii_lowercase().as_str(),
                "insecure" | "allowinsecure" | "skip_cert_verify"
            ) && value != false)
                || disabled_verification(value)
        }),
        _ => false,
    }
}

pub fn describe(v: &Value) -> (String, bool) {
    if v["type"] == "xray" {
        let stream = &v["outbound"]["streamSettings"];
        return (
            text(stream, "security").to_uppercase(),
            disabled_verification(v),
        );
    }
    let tls = &v["tls"];
    let name = if tls["reality"]["enabled"] == true {
        "REALITY"
    } else if tls["enabled"] == true {
        "TLS"
    } else {
        ""
    };
    (name.into(), disabled_verification(v))
}
