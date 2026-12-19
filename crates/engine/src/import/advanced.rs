//! Adapters for additional outbound and endpoint types present in the
//! Throne build of sing-box. Use its standard client implementations.
use super::{
    links::{self, Query, query, set},
    *,
};

pub(super) fn with_prefix(addr: &str) -> Result<String> {
    if let Ok(net) = addr.trim().parse::<ipnet::IpNet>() {
        return Ok(net.to_string());
    }
    addr.trim()
        .parse::<std::net::IpAddr>()
        .map(|ip| ipnet::IpNet::from(ip).to_string())
        .map_err(|_| "Проверьте IP-адрес интерфейса и длину префикса.".into())
}
pub(super) fn addresses(raw: &str) -> Result<Vec<String>> {
    raw.split([',', ';'])
        .filter(|s| !s.trim().is_empty())
        .map(with_prefix)
        .collect()
}
pub(super) fn awg(v: &mut Value, fields: &Query) -> Result<()> {
    for (key, s) in fields {
        let normalized = key.to_lowercase().replace(['-', '_'], "");
        let (field, val) = match normalized.as_str() {
            "jc" | "jmin" | "jmax" | "s1" | "s2" | "s3" | "s4" => {
                let n = s
                    .parse::<u16>()
                    .map_err(|_| "В полях J и S AmneziaWG нужны целые неотрицательные значения.")?;
                (normalized.as_str(), json!(n))
            }
            "h1" | "h2" | "h3" | "h4" | "i1" | "i2" | "i3" | "i4" | "i5" => {
                (normalized.as_str(), json!(s))
            }
            "headerprotectionkey" => ("header_protection_key", json!(s)),
            "contentpaddingaddition" => ("content_padding_addition", json!(s)),
            "rekeyaftertime" => ("rekey_after_time", json!(s)),
            "rekeytimeout" => ("rekey_timeout", json!(s)),
            "rejectaftertime" => ("reject_after_time", json!(s)),
            "keepalivetimeout" => ("keepalive_timeout", json!(s)),
            "maxhandshakeattempts" => ("max_handshake_attempts", json!(s)),
            "randomtrailers" => ("random_trailers", json!(links::flag(s))),
            "disablecookies" => ("disable_cookies", json!(links::flag(s))),
            _ => continue,
        };
        v["amnezia_wg"][field] = val;
    }
    Ok(())
}

pub(super) fn mieru(v: &mut Value, url: &Url, q: &Query) -> Result<()> {
    let values = |key: &str| {
        url.query_pairs()
            .filter_map(|(k, s)| k.eq_ignore_ascii_case(key).then(|| s.into_owned()))
            .collect::<Vec<_>>()
    };
    let mut ports = values("port");
    let protocols = values("protocol");
    if ports.is_empty() {
        ports.push(url.port().ok_or("Укажите порт Mieru.")?.to_string())
    }
    if ports.len() > 64 || protocols.len() > ports.len() {
        return Err("Проверьте список портов и протоколов Mieru.".into());
    }
    let mut bindings = Vec::new();
    for (i, p) in ports.iter().enumerate() {
        let transport = protocols
            .get(i)
            .or_else(|| protocols.first())
            .map(|s| s.to_uppercase())
            .unwrap_or_else(|| "TCP".into());
        if !matches!(transport.as_str(), "UDP" | "TCP") {
            return Err("В Mieru используются TCP или UDP.".into());
        }
        let mut b = json!({"transport":transport});
        let (port, range) = links::port_list(p).map_err(|_| "Проверьте порт Mieru.")?;
        if range.len() != 1 {
            return Err("Укажите порты Mieru отдельными параметрами port.".into());
        }
        if p.contains('-') {
            b["port_range"] = json!(p)
        } else {
            b["port"] = json!(port)
        }
        bindings.push(b)
    }
    v.as_object_mut().unwrap().remove("server_port");
    v["port_bindings"] = json!(bindings);
    set(
        v,
        "multiplexing",
        &query(q, &["multiplexing"]).to_uppercase(),
    );
    set(
        v,
        "handshake_mode",
        &query(q, &["handshake-mode", "handshake_mode"]).to_uppercase(),
    );
    set(
        v,
        "traffic_pattern",
        query(q, &["traffic-pattern", "traffic_pattern"]),
    );
    if let Ok(mtu) = query(q, &["mtu"]).parse::<u16>() {
        v["mtu"] = json!(mtu)
    }
    Ok(())
}

pub(super) fn masque(
    v: &mut Value,
    url: &Url,
    q: &Query,
    user: &str,
    password: &str,
) -> Result<()> {
    let get = |key: &str| query(q, &[key]);
    let key = query(q, &["privatekey", "private_key", "key"]);
    let addresses = addresses(query(
        q,
        &[
            "address",
            "addresses",
            "ip",
            "local_address",
            "localaddress",
        ],
    ))?;
    let mut tls = links::tls(q, true)?.unwrap_or_else(|| json!({"enabled":true}));
    let carrier = query(q, &["transport", "vhttp", "alpn"]);
    tls.as_object_mut().unwrap().remove("alpn");
    if !addresses.is_empty() {
        v["address"] = json!(addresses)
    }
    if let Ok(mtu) = get("mtu").parse::<u16>() {
        v["mtu"] = json!(mtu)
    }
    if url.scheme() == "warp" || !key.is_empty() || (password.is_empty() && user.len() > 80) {
        v["type"] = json!("masque");
        v["private_key"] = json!(if key.is_empty() { user } else { key });
        set(
            v,
            "peer_public_key",
            query(
                q,
                &[
                    "peer",
                    "peerpublickey",
                    "peer_public_key",
                    "publickey",
                    "endpointpublickey",
                ],
            ),
        );
        if matches!(carrier, "2" | "h2") || links::flag(get("h2")) {
            v["http_version"] = json!(2)
        }
        if links::flag(get("masqueinsecure")) {
            tls["insecure"] = json!(true)
        }
        set(&mut tls, "server_name", get("masquesni"));
    } else {
        v["type"] = json!("masque-client");
        set(v, "username", user);
        set(v, "password", password);
        set(
            v,
            "path",
            if !get("path").is_empty() {
                get("path")
            } else {
                url.path()
            },
        );
        set(v, "protocol", get("protocol"));
        if matches!(carrier, "h2" | "http/1.1") {
            v["version"] = json!(if carrier == "h2" { 2 } else { 1 });
            v["disable_version_fallback"] = json!(true)
        }
        if !get("headers").is_empty() {
            let headers: Value = serde_json::from_str(get("headers"))
                .map_err(|_| "Заголовки MASQUE должны быть в JSON.")?;
            if !headers.is_object() {
                return Err("Для заголовков MASQUE нужен объект.".into());
            }
            v["headers"] = headers
        }
    }
    v["tls"] = tls;
    Ok(())
}

/// Decode the first port when an endpoint has a list instead of server_port.
pub(super) fn primary_port(v: &Value) -> Option<u16> {
    let binding = &v["port_bindings"][0];
    number(&v["server_port"])
        .or_else(|| number(&binding["port"]))
        .or_else(|| {
            let p = &v["server_ports"];
            let range = binding["port_range"]
                .as_str()
                .or_else(|| p.as_str())
                .or_else(|| p[0].as_str())?;
            links::port_list(range).ok().map(|(n, _)| n)
        })
}
