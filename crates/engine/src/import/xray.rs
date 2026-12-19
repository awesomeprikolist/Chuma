//! Only one controlled outbound is sent to Xray. Never accept a provider's
//! log paths, inbound sockets, routers, DNS, policy or arbitrary execution.
use super::links::{Query, query, set};
use super::*;
pub(super) fn address(ob: &Value) -> Result<(String, u16)> {
    let s = &ob["settings"];
    let remote = if !s["vnext"].is_null() {
        &s["vnext"][0]
    } else if !s["servers"].is_null() {
        &s["servers"][0]
    } else {
        s
    };
    validate::valid_address(text(remote, "address"), number(&remote["port"]))
}

pub fn validate(ob: &Value) -> Result<()> {
    if !matches!(
        text(ob, "protocol"),
        "vless" | "vmess" | "trojan" | "shadowsocks" | "http" | "socks"
    ) {
        return Err("Неизвестный выход Xray.".into());
    }
    if ob.as_object().is_none_or(|o| {
        o.keys().any(|k| {
            !matches!(
                k.as_str(),
                "protocol" | "settings" | "streamSettings" | "mux" | "tag"
            )
        })
    }) {
        return Err("У выхода Xray есть неподдерживаемые параметры.".into());
    }
    let stream = &ob["streamSettings"];
    if stream.as_object().is_some_and(|o| {
        o.keys().any(|k| {
            !matches!(
                k.as_str(),
                "network"
                    | "security"
                    | "tlsSettings"
                    | "realitySettings"
                    | "wsSettings"
                    | "grpcSettings"
                    | "xhttpSettings"
                    | "splithttpSettings"
                    | "tcpSettings"
                    | "rawSettings"
                    | "kcpSettings"
                    | "httpupgradeSettings"
                    | "xdriveSettings"
            )
        })
    }) {
        return Err("Параметры транспорта Xray не поддерживаются.".into());
    }
    if !matches!(text(stream, "security"), "" | "none" | "tls" | "reality") {
        return Err("Режим защиты Xray не поддерживается.".into());
    }
    if text(stream, "network").eq_ignore_ascii_case("domainsocket") {
        return Err("Локальные сокеты Xray запрещены.".into());
    }
    for key in ["servers", "vnext"] {
        if ob["settings"][key].as_array().is_some_and(|a| a.len() != 1) {
            return Err("Укажите один сервер на каждый выход Xray.".into());
        }
    }
    address(ob)?;
    Ok(())
}

pub(super) fn from_link(kind: &str, h: &str, port: u16, id: &str, q: &Query) -> Result<Value> {
    let get = |key: &str| query(q, &[key]);
    let mut user = json!({"id":id});
    if kind == "vless" {
        user["encryption"] = json!(match get("encryption") {
            "" => "none",
            s => s,
        });
        set(&mut user, "flow", get("flow"));
    } else {
        user["security"] = json!(match get("scy") {
            "" => "auto",
            s => s,
        });
    }
    let network = match get("type") {
        "splithttp" => "xhttp",
        "" => "raw",
        v => v,
    };
    let sec = match get("security") {
        "" => "none",
        v => v,
    };
    let mut stream = json!({"network":network,"security":sec});
    let mut tls = json!({});
    set(&mut tls, "serverName", get("sni"));
    set(&mut tls, "fingerprint", get("fp"));
    if sec == "reality" {
        set(&mut tls, "publicKey", get("pbk"));
        set(&mut tls, "shortId", get("sid"));
        set(&mut tls, "spiderX", get("spx"));
        if tls["fingerprint"].is_null() {
            tls["fingerprint"] = json!("chrome")
        }
        stream["realitySettings"] = tls
    } else if sec == "tls" {
        if !get("alpn").is_empty() {
            tls["alpn"] = json!(get("alpn").split(',').collect::<Vec<_>>())
        }
        if matches!(get("allowinsecure"), "1" | "true") {
            tls["allowInsecure"] = json!(true)
        }
        stream["tlsSettings"] = tls
    }
    let mut opts = json!({});
    match network {
        "xhttp" | "xdrive" => {
            set(&mut opts, "host", get("host"));
            set(&mut opts, "path", get("path"));
            set(&mut opts, "mode", get("mode"));
            if !get("extra").is_empty() {
                let extra: Value = serde_json::from_str(get("extra"))
                    .map_err(|_| "Некорректный параметр extra у XHTTP.")?;
                if !extra.is_object() {
                    return Err("В extra нужен JSON-объект.".into());
                }
                opts["extra"] = extra;
            }
        }
        "kcp" => set(&mut opts, "seed", get("seed")),
        "ws" | "httpupgrade" => {
            set(&mut opts, "host", get("host"));
            set(&mut opts, "path", get("path"))
        }
        "grpc" => set(&mut opts, "serviceName", get("servicename")),
        "tcp" | "raw" => {}
        _ => return Err("Неподдерживаемый тип транспорта Xray.".into()),
    }
    if opts.as_object().is_some_and(|o| !o.is_empty()) {
        stream[format!("{network}Settings")] = opts
    }
    Ok(
        json!({"protocol":kind,"settings":{"vnext":[{"address":h,"port":port,"users":[user]}]},"streamSettings":stream}),
    )
}
