use super::*;

pub(super) type Query = BTreeMap<String, String>;
pub(super) fn query<'a>(q: &'a Query, keys: &[&str]) -> &'a str {
    keys.iter()
        .find_map(|k| q.get(*k).map(String::as_str).filter(|s| !s.is_empty()))
        .unwrap_or("")
}
pub(super) fn flag(s: &str) -> bool {
    matches!(s.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}
pub(super) fn set(v: &mut Value, k: &str, data: &str) {
    if !data.is_empty() {
        v[k] = json!(data)
    }
}
fn to_list(s: &str) -> Vec<&str> {
    s.split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .collect()
}

/// Hysteria accepts single ports and ranges in its authority, which is not
/// RFC 3986 syntax. Keep the primary port for the UI and TCP diagnostics.
pub(super) fn port_list(raw: &str) -> Result<(u16, Vec<String>)> {
    let bad = "Диапазон должен содержать порты от 1 до 65535 в возрастающем порядке.";
    let port = |s: &str| s.trim().parse::<u16>().ok().filter(|n| *n > 0).ok_or(bad);
    let mut first = None;
    let mut ranges = vec![];
    for spec in raw.split(',') {
        let (a, b) = spec.split_once(['-', ':']).unwrap_or((spec, spec));
        let (a, b) = (port(a)?, port(b)?);
        if a > b || ranges.len() >= 128 {
            return Err(bad.into());
        }
        first.get_or_insert(a);
        ranges.push(format!("{a}:{b}"));
    }
    Ok((first.ok_or(bad)?, ranges))
}

fn hysteria_url(scheme: &str, payload: &str) -> Result<(Url, Option<Vec<String>>)> {
    let boundary = payload.find(['/', '?', '#']).unwrap_or(payload.len());
    let (authority, suffix) = payload.split_at(boundary);
    let mut url = format!("{scheme}://{payload}");
    let mut ranges = None;
    if let Some((head, raw)) = authority.rsplit_once(':')
        && !raw.contains(['@', ']'])
        && raw.contains(['-', ','])
    {
        let (port, list) = port_list(raw)?;
        url = format!("{scheme}://{head}:{port}{suffix}");
        ranges = Some(list);
    }
    Ok((
        Url::parse(&url).map_err(|_| "Неверный адрес Hysteria.")?,
        ranges,
    ))
}

pub(super) fn tls(q: &Query, required: bool) -> Result<Option<Value>> {
    let sec = query(q, &["security", "tls"]);
    if !matches!(
        sec,
        "" | "none" | "tls" | "reality" | "xtls" | "true" | "1" | "false" | "0"
    ) {
        return Err("Параметр TLS не поддерживается.".into());
    }
    if !required && matches!(sec, "" | "none" | "false" | "0") {
        return Ok(None);
    }
    let mut v = json!({"enabled":true});
    set(
        &mut v,
        "server_name",
        query(q, &["sni", "servername", "peer", "server_name"]),
    );
    if flag(query(q, &["allowinsecure", "insecure", "skip-cert-verify"])) {
        v["insecure"] = json!(true);
    }
    let alpn = query(q, &["alpn"]);
    if !alpn.is_empty() {
        v["alpn"] = json!(to_list(alpn))
    }
    let fp = query(q, &["fp", "fingerprint"]);
    if !fp.is_empty() || sec == "reality" {
        v["utls"] = json!({"enabled":true,"fingerprint":if fp.is_empty(){"chrome"}else{fp}})
    }
    if sec == "reality" {
        v["reality"] = json!({"enabled":true,"public_key":query(q,&["pbk","publickey","public-key"]),"short_id":query(q,&["sid","shortid","short-id"])})
    }
    Ok(Some(v))
}

pub(super) fn transport_for(q: &Query) -> Result<Option<Value>> {
    let net = query(q, &["type", "net", "network"]);
    let path = query(q, &["path"]);
    let host = query(q, &["host"]);
    let mut v = json!({"type":net});
    match net {
        "" | "tcp" | "raw" if !matches!(query(q, &["headertype"]), "http") => return Ok(None),
        "ws" | "websocket" => {
            v["type"] = json!("ws");
            let (path, early) = path.split_once("?ed=").unwrap_or((path, query(q, &["ed"])));
            if let Ok(n) = early.parse::<u32>() {
                v["max_early_data"] = json!(n);
                v["early_data_header_name"] = json!("Sec-WebSocket-Protocol");
            }
            set(&mut v, "path", path);
            if !host.is_empty() {
                v["headers"] = json!({"Host":host})
            }
        }
        "grpc" => {
            let service = query(q, &["servicename", "service_name", "path"]);
            set(&mut v, "service_name", service.trim_start_matches('/'));
        }
        "httpupgrade" => {
            set(&mut v, "path", path);
            set(&mut v, "host", host)
        }
        "http" | "h2" | "tcp" | "raw" | "" => {
            v["type"] = json!("http");
            set(&mut v, "path", path);
            if !host.is_empty() {
                v["host"] = json!(to_list(host))
            }
        }
        "quic" => {}
        _ => return Err("Неизвестный транспорт сервера.".into()),
    }
    Ok(Some(v))
}

pub(super) fn parse_link(line: &str) -> Result<Profile> {
    let (scheme, payload) = line
        .split_once("://")
        .ok_or("Пропущена строка без протокола.")?;
    let scheme = scheme.to_lowercase();
    if scheme == "ss" {
        return shadowsocks(line, payload);
    }
    if scheme == "vmess" && !payload.split('#').next().unwrap_or("").contains('@') {
        return vmess(line, payload);
    }
    if matches!(scheme.as_str(), "socks" | "socks5")
        && !payload.contains('@')
        && !payload.contains(':')
    {
        let data = decode(payload.split('#').next().unwrap_or(""))?;
        let label = line.split_once('#').map(|(_, n)| n).unwrap_or("");
        if !data.contains(':') {
            return Err("Неверная ссылка SOCKS.".into());
        }
        let mut p = parse_link(&format!("socks5://{data}#{label}"))?;
        p.link = Some(line.into());
        return Ok(p);
    }
    let kind = match scheme.as_str() {
        "https" | "http" => "http",
        "socks" | "socks4" | "socks4a" | "socks5" | "socks5h" => "socks",
        "hy2" | "hysteria2" => "hysteria2",
        "hy" | "hysteria" => "hysteria",
        "naive+https" | "naive+quic" | "naive" => "naive",
        "wg" | "wireguard" | "awg" | "amneziawg" => "wireguard",
        "mierus" | "mieru" => "mieru",
        "tt" | "trusttunnel" => "trusttunnel",
        "ikev2" | "ikev2-client" => "ikev2-client",
        "masque" | "masque-client" | "warp" => "masque",
        "vmess" | "vless" | "trojan" | "tuic" | "ssh" | "anytls" | "shadowtls" | "snell" => {
            scheme.as_str()
        }
        _ => return Err("Неизвестная схема ссылки.".into()),
    };
    let (url, ranges) = if matches!(kind, "hysteria" | "hysteria2") {
        hysteria_url(&scheme, payload)?
    } else {
        // Several clients put unescaped base64 private keys in the userinfo.
        let mut raw = std::borrow::Cow::Borrowed(line);
        if matches!(kind, "wireguard" | "masque")
            && let Some((userinfo, _)) = payload
                .split(['?', '#'])
                .next()
                .and_then(|s| s.rsplit_once('@'))
            && userinfo.contains('/')
        {
            raw = std::borrow::Cow::Owned(format!(
                "{scheme}://{}{}",
                userinfo.replace('/', "%2F"),
                &payload[userinfo.len()..]
            ));
        }
        (
            Url::parse(&raw).map_err(|_| "Не удалось разобрать адрес сервера.")?,
            None,
        )
    };
    let mut name = unescape(url.fragment().unwrap_or(""));
    let user = unescape(url.username());
    let pass = unescape(url.password().unwrap_or(""));
    let auth = if url.password().is_some() {
        format!("{user}:{pass}")
    } else {
        user.clone()
    };
    let h = host(&url)?;
    let port = url.port_or_known_default().unwrap_or(match kind {
        "ssh" => 22,
        "socks" => 1080,
        "wireguard" => 51820,
        "ikev2-client" => 500,
        _ => 443,
    });
    let q: Query = url
        .query_pairs()
        .map(|(k, v)| {
            let key = k.to_lowercase();
            let data = if matches!(kind, "masque" | "wireguard")
                && (key.contains("key")
                    || matches!(
                        &*key,
                        "psk" | "pub" | "peer" | "peer_pk" | "peerpk" | "peerpub"
                    )) {
                v.replace(' ', "+")
            } else {
                v.into_owned()
            };
            (key, data)
        })
        .collect();
    let get = |key: &str| query(&q, &[key]);
    let mut v = json!({"type":kind,"server":h,"server_port":port});
    match kind {
        "vmess" | "vless" => {
            if matches!(get("type"), "xhttp" | "splithttp" | "kcp" | "xdrive")
                || (kind == "vless" && !matches!(get("encryption"), "" | "none"))
            {
                let ob = xray::from_link(kind, &h, port, &user, &q)?;
                return Profile::new(&name, json!({"type":"xray","outbound":ob}), Some(line));
            }
            v["uuid"] = json!(user);
            if kind == "vless" {
                set(&mut v, "flow", get("flow").trim_end_matches("-udp443"));
            } else {
                v["security"] = json!(if get("scy").is_empty() {
                    "auto"
                } else {
                    get("scy")
                });
                v["alter_id"] = json!(get("aid").parse::<u32>().unwrap_or(0));
            }
            set(
                &mut v,
                "packet_encoding",
                query(&q, &["packetencoding", "packet_encoding"]),
            );
        }
        "http" | "socks" | "naive" => {
            set(&mut v, "username", &user);
            set(&mut v, "password", &pass);
            if kind == "socks" {
                v["version"] = json!(match scheme.as_str() {
                    "socks4" => "4",
                    "socks4a" => "4a",
                    _ => "5",
                })
            }
            if scheme == "naive+quic" {
                v["quic"] = json!(true)
            }
        }
        "ssh" => {
            v["user"] = json!(user);
            set(&mut v, "password", &pass);
            set(&mut v, "host_key", get("host_key"));
        }
        "snell" => {
            let version = if get("version").is_empty() {
                4
            } else {
                get("version")
                    .parse::<u8>()
                    .map_err(|_| "Неверная версия Snell.")?
            };
            v["version"] = json!(version);
            v["psk"] = json!(if auth.is_empty() { get("psk") } else { &auth });
            set(&mut v, "userkey", get("userkey"));
            if !get("reuse").is_empty() {
                v["reuse"] = json!(flag(get("reuse")))
            }
            if !matches!(get("network"), "" | "tcp,udp" | "udp,tcp" | "both") {
                set(&mut v, "network", get("network"))
            }
            set(&mut v, "obfs_mode", get("obfs"));
            set(&mut v, "obfs_host", get("obfs-host"));
            set(&mut v, "mode", get("mode"));
        }
        "trojan" | "anytls" | "shadowtls" => {
            v["password"] = json!(auth);
            if kind == "shadowtls" {
                v["version"] = json!(get("version").parse::<u8>().unwrap_or(3))
            }
        }
        "hysteria" | "hysteria2" => {
            if kind == "hysteria" {
                let secret = if get("auth").is_empty() {
                    &auth
                } else {
                    get("auth")
                };
                set(&mut v, "auth_str", secret);
                set(&mut v, "obfs", get("obfs"))
            } else {
                v["password"] = json!(auth);
                if !matches!(get("obfs"), "" | "none") {
                    v["obfs"] = json!({"type":get("obfs"),"password":query(&q,&["obfs-password","obfspassword"])});
                }
            }
            for (input, field) in [
                ("upmbps", "up_mbps"),
                ("downmbps", "down_mbps"),
                ("up", "up_mbps"),
                ("down", "down_mbps"),
            ] {
                if let Ok(n) = get(input).parse::<u32>() {
                    v[field] = json!(n)
                }
            }
            if let Some(ports) = ranges {
                v["server_ports"] = json!(ports);
            } else if !get("mport").is_empty() {
                v["server_ports"] = json!(port_list(get("mport"))?.1);
            }
            if let Ok(seconds) = query(&q, &["hopinterval", "hop-interval", "hop_interval"])
                .trim_end_matches('s')
                .parse::<u32>()
            {
                v["hop_interval"] = json!(format!("{seconds}s"));
            }
        }
        "tuic" => {
            v["uuid"] = json!(user);
            v["password"] = json!(pass);
            set(
                &mut v,
                "congestion_control",
                query(&q, &["congestion_control", "congestion-control"]),
            );
            set(&mut v, "udp_relay_mode", get("udp_relay_mode"));
        }
        "mieru" => {
            if name.is_empty() {
                name = get("profile").into()
            }
            set(&mut v, "username", &user);
            set(&mut v, "password", &pass);
            advanced::mieru(&mut v, &url, &q)?;
        }
        "trusttunnel" => {
            set(&mut v, "username", &user);
            set(&mut v, "password", &pass);
            if flag(get("quic")) || get("transport") == "quic" {
                v["quic"] = json!(true)
            }
            set(
                &mut v,
                "quic_congestion_control",
                query(
                    &q,
                    &[
                        "quic_congestion_control",
                        "congestion_control",
                        "congestion-control",
                    ],
                ),
            );
            set(&mut v, "custom_sni", get("custom_sni"));
            if flag(get("health_check")) {
                v["health_check"] = json!(true)
            }
        }
        "ikev2-client" => {
            set(&mut v, "username", &user);
            set(&mut v, "password", &pass);
            set(
                &mut v,
                "pre_shared_key",
                query(&q, &["psk", "pre_shared_key", "presharedkey"]),
            );
            set(&mut v, "local_id", query(&q, &["local_id", "localid"]));
            set(&mut v, "remote_id", query(&q, &["remote_id", "remoteid"]));
            set(&mut v, "transport", get("transport"));
        }
        "masque" => advanced::masque(&mut v, &url, &q, &user, &pass)?,
        "wireguard" => {
            let addr = query(
                &q,
                &[
                    "address",
                    "addresses",
                    "ip",
                    "local_address",
                    "localaddress",
                ],
            );
            let mut peer = json!({"address":h,"port":port,"public_key":query(&q,&["publickey","public_key","peer_public_key","peer_pk","peerpk","peerpublickey","pub","peerpub"]),"allowed_ips":["0.0.0.0/0","::/0"]});
            set(
                &mut peer,
                "pre_shared_key",
                query(&q, &["presharedkey", "pre_shared_key", "psk"]),
            );
            if !get("reserved").is_empty() {
                peer["reserved"] = json!(
                    to_list(get("reserved"))
                        .into_iter()
                        .map(|s| s.parse::<u8>())
                        .collect::<std::result::Result<Vec<_>, _>>()
                        .map_err(|_| "Неверное поле reserved.")?
                )
            }
            if addr.is_empty() {
                return Err("Для WireGuard укажите внутренний IP-адрес.".into());
            }
            if let Ok(n) = query(&q, &["keepalive", "persistentkeepalive"]).parse::<u16>() {
                peer["persistent_keepalive_interval"] = json!(n)
            }
            v = json!({"type":"wireguard","private_key":user,"address":advanced::addresses(addr)?,"peers":[peer]});
            advanced::awg(&mut v, &q)?;
            if let Ok(n) = get("mtu").parse::<u16>() {
                v["mtu"] = json!(n)
            }
        }
        _ => unreachable!(),
    }
    if matches!(kind, "vless" | "vmess" | "trojan")
        && let Some(t) = transport_for(&q)?
    {
        v["transport"] = t
    }
    if !matches!(
        kind,
        "wireguard" | "socks" | "ssh" | "snell" | "ikev2-client" | "masque" | "mieru"
    ) {
        let required = matches!(
            kind,
            "trusttunnel" | "anytls" | "shadowtls" | "hysteria" | "hysteria2" | "tuic" | "naive"
        ) || scheme == "https"
            || (kind == "trojan" && get("security") != "none");
        if let Some(t) = tls(&q, required)? {
            v["tls"] = t
        }
    }
    Profile::new(&name, v, Some(line))
}

fn vmess(line: &str, payload: &str) -> Result<Profile> {
    let d = decode(payload.split('#').next().unwrap_or(""))?;
    let data: Value = serde_json::from_str(&d).map_err(|_| "Неверный VMess JSON.")?;
    let host = text(&data, "add");
    let port = number(&data["port"]).ok_or("Некорректный порт VMess.")?;
    let id = text(&data, "id");
    let security = match text(&data, "scy") {
        "" => "auto",
        s => s,
    };
    let aid = data["aid"]
        .as_u64()
        .unwrap_or_else(|| text(&data, "aid").parse().unwrap_or_default());
    let mut v = json!({"type":"vmess","server":host,"server_port":port,"uuid":id,"security":security,"alter_id":aid});
    let mut q = Query::new();
    for (key, value) in data.as_object().ok_or("Неверный VMess JSON.")? {
        if let Some(s) = value.as_str() {
            q.insert(key.to_lowercase(), s.to_string());
        }
    }
    q.insert("headertype".into(), text(&data, "type").into());
    q.insert("type".into(), text(&data, "net").into());
    if let Some(t) = tls(&q, false)? {
        v["tls"] = t
    }
    if let Some(t) = transport_for(&q)? {
        v["transport"] = t
    }
    Profile::new(text(&data, "ps"), v, Some(line))
}

fn shadowsocks(line: &str, payload: &str) -> Result<Profile> {
    let (main, name) = payload.split_once('#').unwrap_or((payload, ""));
    let (main, params) = main.split_once('?').unwrap_or((main, ""));
    let main = main.trim_end_matches('/');
    let normalized = if main.contains('@') {
        main.into()
    } else {
        decode(&unescape(main))?
    };
    let (auth, server) = normalized
        .rsplit_once('@')
        .ok_or("В Shadowsocks нет адреса сервера.")?;
    let auth = unescape(auth);
    let auth = if auth.contains(':') {
        auth
    } else {
        decode(&auth)?
    };
    let (method, password) = auth
        .split_once(':')
        .ok_or("Нужны шифр и пароль Shadowsocks.")?;
    let url = Url::parse(&format!("ss://{server}")).map_err(|_| "Неверный адрес Shadowsocks.")?;
    let mut v = json!({"type":"shadowsocks","server":host(&url)?,"server_port":url.port().ok_or("Нужен порт Shadowsocks.")?,"method":method,"password":password});
    if let Some((_, plugin)) =
        url::form_urlencoded::parse(params.as_bytes()).find(|(k, _)| k == "plugin")
    {
        let (kind, opts) = plugin.split_once(';').unwrap_or((&plugin, ""));
        v["plugin"] = json!(if kind == "simple-obfs" {
            "obfs-local"
        } else {
            kind
        });
        set(&mut v, "plugin_opts", opts)
    }
    Profile::new(&unescape(name), v, Some(line))
}
