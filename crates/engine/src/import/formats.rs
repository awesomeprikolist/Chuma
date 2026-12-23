use super::links::{self, Query, set};
use super::*;

pub(super) fn json_import(v: &Value, out: &mut Parsed, depth: usize) -> Result<()> {
    if depth > 16 {
        return Err("Слишком много уровней JSON.".into());
    }
    if let Some(items) = v.as_array() {
        for item in items {
            json_import(item, out, depth + 1)?
        }
    } else if let Some(line) = v.as_str() {
        out.push(links::parse_link(line))?
    } else if let Some(items) = v["proxies"].as_array() {
        for p in items {
            out.push(clash(p))?
        }
    } else if v["outbounds"].is_array() || v["endpoints"].is_array() {
        out.warn(
            "Из конфигурации будут взяты только серверы. Входы, DNS и маршруты задаются в Chuma Connect."
                .into(),
        );
        for key in ["outbounds", "endpoints"] {
            if let Some(entries) = v[key].as_array() {
                for entry in entries {
                    json_import(entry, out, depth + 1)?
                }
            }
        }
    } else if let Some(items) = v["servers"].as_array().filter(|_| v["type"].is_null()) {
        for entry in items {
            json_import(entry, out, depth + 1)?
        }
    } else if v["protocol"].is_string() && !v["settings"].is_null() {
        if matches!(
            text(v, "protocol"),
            "freedom" | "blackhole" | "dns" | "loopback"
        ) {
            return Ok(());
        }
        let mut ob = v.clone();
        if let Some(obj) = ob.as_object_mut() {
            obj.remove("tag");
            obj.remove("sendThrough");
        }
        out.push(Profile::new(
            text(v, "tag"),
            json!({"type":"xray","outbound":ob}),
            None,
        ))?
    } else if v["method"].is_string() && v["type"].is_null() {
        let p = json!({"type":"shadowsocks","server":v["server"],"server_port":number(&v["server_port"]),"method":v["method"],"password":v["password"]});
        out.push(Profile::new(text(v, "remarks"), p, None))?
    } else if matches!(
        text(v, "type"),
        "direct" | "block" | "dns" | "selector" | "urltest"
    ) {
        // A group or a policy is not a remote endpoint.
    } else if v["name"].is_string() && v["port"].is_number() && v["server"].is_string() {
        out.push(clash(v))?
    } else if v["address"].is_string() && v["configType"].is_number() {
        let scheme = match v["configType"].as_i64() {
            Some(1) => "vmess",
            Some(3) => "shadowsocks",
            Some(4) => "socks",
            Some(5) => "vless",
            Some(6) => "trojan",
            Some(7) => "http",
            _ => "",
        };
        let clash_entry = json!({"type":scheme,"server":v["address"],"port":v["port"],"name":v["remarks"],
            "uuid":v["id"],"password":v["id"],"network":v["network"],"cipher":v["security"],"tls":v["streamSecurity"]=="tls"||v["streamSecurity"]=="reality",
            "servername":v["sni"],"flow":v["flow"],"client-fingerprint":v["fingerprint"],"reality-opts":{"public-key":v["publicKey"],"short-id":v["shortId"]},
            "ws-opts":{"path":v["path"],"headers":{"Host":v["requestHost"]}},"grpc-opts":{"grpc-service-name":v["path"]}});
        out.push(clash(&clash_entry))?
    } else if v["v"].is_string() && v["add"].is_string() && v["id"].is_string() {
        out.push(links::parse_link(&format!(
            "vmess://{}",
            STANDARD_NO_PAD.encode(v.to_string())
        )))?
    } else {
        let mut item = v.clone();
        if let Some(obj) = item.as_object_mut() {
            if let Some(n) = number(&v["server_port"]) {
                obj.insert("server_port".into(), json!(n));
            }
            if v["type"] == "wireguard" && v["peers"].is_null() {
                item = json!({"type":"wireguard","private_key":v["private_key"],"address":v["local_address"],
                    "peers":[{"address":v["server"],"port":v["server_port"],"public_key":v["peer_public_key"],"allowed_ips":["0.0.0.0/0","::/0"]}]});
                for key in ["reserved", "pre_shared_key"] {
                    if !v[key].is_null() {
                        item["peers"][0][key] = v[key].clone()
                    }
                }
                if !v["mtu"].is_null() {
                    item["mtu"] = v["mtu"].clone()
                }
            }
        }
        out.push(Profile::new(text(v, "tag"), item, None))?
    }
    Ok(())
}

fn clash(p: &Value) -> Result<Profile> {
    let kind = match text(p, "type") {
        "ss" => "shadowsocks",
        "socks5" | "socks4" => "socks",
        "hy2" => "hysteria2",
        "trust-tunnel" => "trusttunnel",
        "awg" | "amneziawg" => "wireguard",
        k => k,
    };
    let port = number(&p["port"]).ok_or("У записи Clash нет порта.")?;
    let name = text(p, "name");
    let mut v = json!({"type":kind,"server":p["server"],"server_port":port});
    let string = |key: &str| {
        p[key]
            .as_str()
            .map(str::to_owned)
            .or_else(|| p[key].as_i64().map(|n| n.to_string()))
            .unwrap_or_default()
    };
    for key in ["username", "password", "uuid", "flow", "user"] {
        if (key == "uuid" && !matches!(kind, "vless" | "vmess" | "tuic"))
            || (key == "password" && matches!(kind, "vless" | "vmess"))
        {
            continue;
        }
        set(&mut v, key, &string(key));
    }
    match kind {
        "shadowsocks" => {
            v["method"] = p["cipher"].clone();
            let opts = &p["plugin-opts"];
            match text(p, "plugin") {
                "" => {}
                "obfs" | "obfs-local" => {
                    v["plugin"] = json!("obfs-local");
                    v["plugin_opts"] = json!(format!(
                        "obfs={};obfs-host={}",
                        text(opts, "mode"),
                        text(opts, "host")
                    ));
                }
                "v2ray-plugin" => {
                    v["plugin"] = json!("v2ray-plugin");
                    let mut opts_s = format!(
                        "mode={};host={};path={}",
                        text(opts, "mode"),
                        text(opts, "host"),
                        text(opts, "path")
                    );
                    if opts["tls"] == true {
                        opts_s.push_str(";tls")
                    }
                    v["plugin_opts"] = json!(opts_s);
                }
                _ => return Err("Плагин Shadowsocks из Clash не поддерживается.".into()),
            }
        }
        "socks" => v["version"] = json!(if p["type"] == "socks4" { "4" } else { "5" }),
        "mieru" => {
            let t = if text(p, "transport").is_empty() {
                text(p, "network")
            } else {
                text(p, "transport")
            };
            set(&mut v, "transport", &t.to_uppercase());
            set(
                &mut v,
                "multiplexing",
                &text(p, "multiplexing").to_uppercase(),
            );
            set(
                &mut v,
                "handshake_mode",
                &text(p, "handshake-mode").to_uppercase(),
            );
            set(&mut v, "traffic_pattern", text(p, "traffic-pattern"));
        }
        "trusttunnel" => {
            if p["quic"] == true || text(p, "network") == "quic" {
                v["quic"] = json!(true)
            }
            set(
                &mut v,
                "quic_congestion_control",
                text(p, "quic-congestion-control"),
            );
        }
        "snell" => {
            v["version"] = json!(number(&p["version"]).unwrap_or(4));
            set(&mut v, "psk", &string("psk"));
            set(&mut v, "userkey", &string("userkey"));
            set(&mut v, "obfs_mode", text(&p["obfs-opts"], "mode"));
            set(&mut v, "obfs_host", text(&p["obfs-opts"], "host"));
            set(&mut v, "mode", text(p, "mode"));
            if p["reuse"].is_boolean() {
                v["reuse"] = p["reuse"].clone()
            }
        }
        "vmess" => {
            v["security"] = json!(if text(p, "cipher").is_empty() {
                "auto"
            } else {
                text(p, "cipher")
            });
            v["alter_id"] = json!(number(&p["alterId"]).unwrap_or(0))
        }
        "hysteria2" if p["obfs"].is_string() => {
            v["obfs"] = json!({"type":p["obfs"],"password":p["obfs-password"]})
        }
        "hysteria" => {
            set(&mut v, "auth_str", text(p, "auth-str"));
            set(&mut v, "obfs", text(p, "obfs"))
        }
        "tuic" => {
            set(
                &mut v,
                "congestion_control",
                text(p, "congestion-controller"),
            );
            set(&mut v, "udp_relay_mode", text(p, "udp-relay-mode"));
        }
        "wireguard" => {
            let mut addrs = Vec::new();
            for (key, suffix) in [("ip", "/32"), ("ipv6", "/128")] {
                if let Some(addr) = p[key].as_str() {
                    addrs.push(if addr.contains('/') {
                        addr.to_owned()
                    } else {
                        format!("{addr}{suffix}")
                    })
                }
            }
            v = json!({"type":"wireguard","address":addrs,"private_key":p["private-key"],
                "peers":[{"address":p["server"],"port":port,"public_key":p["public-key"],"allowed_ips":["0.0.0.0/0","::/0"]}]});
            set(
                &mut v["peers"][0],
                "pre_shared_key",
                text(p, "pre-shared-key"),
            );
            if p["reserved"].is_array() {
                v["peers"][0]["reserved"] = p["reserved"].clone()
            }
            if let Some(mtu) = number(&p["mtu"]) {
                v["mtu"] = json!(mtu)
            }
            if let Some(o) = p["amnezia-wg-option"]
                .as_object()
                .or_else(|| p["amnezia-wg"].as_object())
            {
                let opts = o
                    .iter()
                    .map(|(k, v)| {
                        (
                            k.to_owned(),
                            v.as_str()
                                .map(str::to_string)
                                .unwrap_or_else(|| v.to_string()),
                        )
                    })
                    .collect();
                advanced::awg(&mut v, &opts)?
            }
        }
        _ => {}
    }
    if matches!(kind, "hysteria2" | "hysteria") && !text(p, "ports").is_empty() {
        v["server_ports"] = json!(links::port_list(text(p, "ports"))?.1);
        if let Some(interval) = number(&p["hop-interval"]) {
            v["hop_interval"] = json!(format!("{interval}s"))
        }
    }
    let mut q = Query::new();
    let reality = &p["reality-opts"];
    if !text(reality, "public-key").is_empty() {
        q.insert("security".into(), "reality".into());
        q.insert("pbk".into(), text(reality, "public-key").into());
        q.insert("sid".into(), text(reality, "short-id").into());
    } else if p["tls"] == true {
        q.insert("security".into(), "tls".into());
    }
    for (from, to) in [
        ("sni", "sni"),
        ("servername", "sni"),
        ("client-fingerprint", "fp"),
        ("network", "type"),
    ] {
        if !text(p, from).is_empty() {
            q.insert(to.into(), text(p, from).into());
        }
    }
    if p["skip-cert-verify"] == true {
        q.insert("insecure".into(), "1".into());
    }
    if let Some(alpn) = p["alpn"].as_array() {
        q.insert(
            "alpn".into(),
            alpn.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    if matches!(kind, "vless" | "trojan" | "vmess") {
        let ws = &p["ws-opts"];
        let h2 = &p["h2-opts"];
        q.insert(
            "path".into(),
            ws["path"]
                .as_str()
                .or(h2["path"].as_str())
                .unwrap_or_default()
                .into(),
        );
        q.insert(
            "host".into(),
            ws["headers"]["Host"]
                .as_str()
                .or(ws["headers"]["host"].as_str())
                .or(h2["host"][0].as_str())
                .unwrap_or_default()
                .into(),
        );
        q.insert(
            "servicename".into(),
            text(&p["grpc-opts"], "grpc-service-name").into(),
        );
        if let Some(t) = links::transport_for(&q)? {
            v["transport"] = t
        }
    }
    if let Some(t) = links::tls(
        &q,
        matches!(
            kind,
            "trojan" | "tuic" | "hysteria" | "hysteria2" | "anytls" | "naive" | "trusttunnel"
        ),
    )? {
        v["tls"] = t
    }
    Profile::new(name, v, None)
}

pub(super) fn wireguard(input: &str) -> Result<Profile> {
    let mut interface = Query::new();
    let mut peers = Vec::new();
    let mut peer = Query::new();
    let mut in_peer = false;
    let mut name = String::new();
    for line in input.lines().map(str::trim) {
        if let Some(s) = line.strip_prefix("# Name = ") {
            name = s.to_string()
        }
        let line = line.split('#').next().unwrap_or("").trim();
        if line.eq_ignore_ascii_case("[Interface]") {
            continue;
        }
        if line.eq_ignore_ascii_case("[Peer]") {
            if in_peer {
                peers.push(std::mem::take(&mut peer));
            }
            in_peer = true;
            continue;
        }
        let Some((k, value)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim().to_ascii_lowercase();
        if matches!(&*k, "postup" | "postdown" | "preup" | "predown") {
            return Err("Для WireGuard нельзя запускать внешние скрипты.".into());
        }
        let fields = if in_peer { &mut peer } else { &mut interface };
        fields
            .entry(k)
            .and_modify(|s| {
                s.push(',');
                s.push_str(value.trim())
            })
            .or_insert_with(|| value.trim().to_string());
    }
    if in_peer {
        peers.push(peer)
    }
    let mut endpoints = vec![];
    for p in peers {
        let endpoint = links::query(&p, &["endpoint"]);
        let url =
            Url::parse(&format!("wg://{endpoint}")).map_err(|_| "Неверный Endpoint WireGuard.")?;
        let mut item = json!({"address":host(&url)?,"port":url.port(),"public_key":links::query(&p,&["publickey"])});
        set(
            &mut item,
            "pre_shared_key",
            links::query(&p, &["presharedkey"]),
        );
        if let Some(ips) = p.get("allowedips") {
            item["allowed_ips"] = json!(ips.split(',').map(str::trim).collect::<Vec<_>>())
        }
        if let Some(n) = p
            .get("persistentkeepalive")
            .and_then(|s| s.parse::<u16>().ok())
        {
            item["persistent_keepalive_interval"] = json!(n)
        }
        endpoints.push(item)
    }
    let addrs = advanced::addresses(
        interface
            .get("address")
            .ok_or("В WireGuard нет поля Address.")?,
    )?;
    let mut v = json!({"type":"wireguard","private_key":links::query(&interface,&["privatekey"]),"address":addrs,"peers":endpoints});
    advanced::awg(&mut v, &interface)?;
    if let Some(mtu) = interface.get("mtu").and_then(|s| s.parse::<u16>().ok()) {
        v["mtu"] = json!(mtu)
    }
    Profile::new(&name, v, None)
}

pub(super) fn openvpn(input: &str) -> Result<Profile> {
    let mut v =
        json!({"type":"openvpn-client","mode":"tls","network":"udp","server_port":1194,"tls":{}});
    let mut block = String::new();
    let mut lines = vec![];
    let mut direction = None;
    let mut ask_pass = false;
    for line in input.lines().map(str::trim) {
        if line.starts_with('#') || line.starts_with(';') || line.is_empty() {
            continue;
        }
        if !block.is_empty() {
            if line == format!("</{block}>") {
                let content = lines.join("\n") + "\n";
                match &*block {
                    "ca" => v["tls"]["certificate"] = json!(content),
                    "cert" => v["tls"]["client_certificate"] = json!(content),
                    "key" => v["tls"]["client_key"] = json!(content),
                    "tls-auth" | "tls-crypt" | "tls-crypt-v2" => {
                        v["tls"]["control_wrap"] =
                            json!({"type":block.replace('-',"_"),"key":content})
                    }
                    "auth-user-pass" if lines.len() >= 2 => {
                        v["username"] = json!(lines[0]);
                        v["password"] = json!(lines[1]);
                    }
                    _ => return Err("Профиль OpenVPN содержит неподдерживаемый блок.".into()),
                }
                block.clear();
                lines.clear();
            } else {
                lines.push(line)
            }
            continue;
        }
        if line.starts_with('<') && line.ends_with('>') {
            block = line[1..line.len() - 1].to_owned();
            continue;
        }
        let mut parts = line.split_whitespace();
        let key = parts.next().unwrap_or_default();
        let arg = parts.next().unwrap_or_default().trim_matches('"');
        match key {
            "remote" if v["server"].is_null() => {
                v["server"] = json!(arg);
                if let Some(port) = parts.next() {
                    v["server_port"] = json!(
                        port.parse::<u16>()
                            .map_err(|_| "Порт OpenVPN должен быть числом.")?
                    )
                }
                if let Some(proto) = parts.next() {
                    v["network"] = json!(proto.trim_end_matches("-client"))
                }
            }
            "proto" => v["network"] = json!(arg.trim_end_matches("-client")),
            "dev" if arg.starts_with("tap") => {
                return Err("Поддерживаются только устройства OpenVPN TUN.".into());
            }
            "cipher" | "auth" => v[key] = json!(arg),
            "data-ciphers" | "ncp-ciphers" => {
                v["data_ciphers"] = json!(arg.split(':').collect::<Vec<_>>())
            }
            "remote-cert-tls" => v["tls"]["remote_certificate_tls"] = json!(arg),
            "verify-x509-name" => {
                v["tls"]["server_name"] = json!(arg);
                v["tls"]["server_name_type"] = json!(parts.next().unwrap_or("subject"));
            }
            "peer-fingerprint" => {
                let hex = arg.replace(':', "").to_ascii_lowercase();
                if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err("Неверный отпечаток SHA-256 в OpenVPN.".into());
                }
                if v["tls"]["peer_fingerprint"].is_null() {
                    v["tls"]["peer_fingerprint"] = json!([])
                }
                v["tls"]["peer_fingerprint"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(hex))
            }
            "tls-version-min" => v["tls"]["version_min"] = json!(arg),
            "tls-version-max" => v["tls"]["version_max"] = json!(arg),
            "tls-cipher" => v["tls"]["cipher"] = json!(arg),
            "key-direction" => direction = Some(if arg == "1" { "client" } else { "server" }),
            "tun-mtu" => {
                if let Ok(n) = arg.parse::<u16>() {
                    v["mtu"] = json!(n)
                }
            }
            "auth-user-pass" if arg.is_empty() => ask_pass = true,
            "up" | "down" | "route-up" | "script-security" | "plugin" | "auth-user-pass" | "ca"
            | "cert" | "key" | "pkcs12" | "tls-crypt" | "tls-auth" | "tls-crypt-v2" => {
                return Err(
                    "OpenVPN требует встроенные ключи и сертификаты без скриптов и внешних файлов."
                        .into(),
                );
            }
            _ => {}
        }
    }
    if !block.is_empty() {
        return Err("Незакрытый блок OpenVPN.".into());
    }
    if v["tls"]["certificate"].is_null() && v["tls"]["peer_fingerprint"].is_null() {
        return Err("Укажите встроенный блок <ca> или peer-fingerprint в OpenVPN.".into());
    }
    if ask_pass && v["username"].is_null() {
        return Err("Вставьте логин и пароль внутрь блока <auth-user-pass>.".into());
    }
    if let Some(d) = direction
        && !v["tls"]["control_wrap"].is_null()
    {
        v["tls"]["control_wrap"]["direction"] = json!(d)
    }
    Profile::new("", v, None)
}
