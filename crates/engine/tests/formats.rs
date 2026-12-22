use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use chuma_engine::{
    config::{self, Control},
    import::{self, parse},
};
use chuma_model::*;
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const ID: &str = "590342f1-50e1-48f6-8a33-62bed77240b6";

fn fixtures() -> Vec<String> {
    let vmess = json!({"v":"2","ps":"東京","add":"example.org","port":"443","id":ID,"aid":"0","scy":"auto","net":"ws","type":"none","host":"cdn.example.org","path":"/ws","tls":"tls","sni":"example.org"});
    let key = STANDARD.encode([14u8; 32]);
    let remote = STANDARD.encode([42u8; 32]);
    // Synthetic EC key for parsing the MASQUE fixture. No account is associated with it.
    let warp = "MHcCAQEEIJ3UrjAbsbtgmuLdUtkPSBoZRS9PCSWBxUsINnIydx8ioAoGCCqGSM49AwEHoUQDQgAEsVclKTtyu5Ns6vFgYNlcpnlt797Eylo/BEwyPGxDtHY6H4NlNlMK51r2rdX/LqnI7cMCfKk6k4rBbaT+D+EYyg==";
    vec![
        format!("vless://{ID}@example.org:443?security=tls&type=ws&host=edge.example.org&path=%2Fservice&alpn=h2%2Chttp%2F1.1#%D0%9F%D0%B0%D1%80%D0%B8%D0%B6"),
        format!("vless://{ID}@example.org:443?security=reality&type=tcp&flow=xtls-rprx-vision&sni=example.org&pbk={}&fp=chrome&sid=aa32#Berlin",URL_SAFE_NO_PAD.encode([34u8;32])),
        format!("vless://{ID}@example.org:443?security=tls&type=xhttp&path=%2Fproxy&sni=example.org#Wien"),
        format!("vmess://{}",STANDARD.encode(vmess.to_string())),
        format!("ss://{}@example.org:8388#SIP002",URL_SAFE_NO_PAD.encode("aes-256-gcm:test")),
        format!("ss://{}#legacy",STANDARD.encode("chacha20-ietf-poly1305:test:pass@example.org:8389")),
        "trojan://demo%40pass@example.org:8443?type=grpc&serviceName=demo&sni=example.org#Stockholm".into(),
        "socks5://usr:p%40ss%3Aword@[::1]:9998#Local".into(),
        "socks4://127.0.0.1:1080#SOCKS4".into(),
        "http://example.org:3128#HTTP".into(),
        "https://u:pass@example.org:443#HTTPS".into(),
        "hy2://password@example.org:443?obfs=salamander&obfs-password=orange&sni=example.org#Seoul".into(),
        "hysteria://example.org:443?auth=foo&upmbps=10&downmbps=20&peer=example.org#Hysteria".into(),
        format!("tuic://{ID}:pass@example.org:443?congestion_control=bbr&alpn=h3#Sydney"),
        "anytls://password@example.org:443?sni=example.org#AnyTLS".into(),
        "ssh://demo:password@example.org:22#SSH".into(),
        "shadowtls://password@example.org:443?sni=example.org&version=3#ShadowTLS".into(),
        "naive+https://user:password@example.org:443#Naive".into(),
        format!("[Interface]\nPrivateKey = {key}\nAddress = 10.77.0.2/32\n[Peer]\nPublicKey = {remote}\nAllowedIPs = 0.0.0.0/0, ::/0\nEndpoint = 192.0.2.10:51820\nPersistentKeepalive = 25"),
        format!("proxies:\n  - name: Riga\n    type: vless\n    server: example.org\n    port: 443\n    uuid: {ID}\n    network: ws\n    tls: true\n    ws-opts:\n      path: /test\n      headers:\n        Host: cdn.example.org"),
        r#"{"outbounds":[{"type":"direct","tag":"direct"},{"type":"socks","tag":"Berlin","server":"example.org","server_port":10000}]}"#.into(),
        r#"{"outbounds":[{"protocol":"socks","tag":"Via Xray","settings":{"servers":[{"address":"example.org","port":1080}]}}]}"#.into(),
        r#"{"type":"openconnect","server":"https://example.org/","username":"demo","password":"test"}"#.into(),
        "snell://s3cret@example.org:443?version=4&obfs=tls&obfs-host=example.org#Snell4".into(),
        "snell://example.org:443?version=5&psk=s3cret#Snell5".into(),
        "proxies:\n- {name: Snell6, type: snell, version: 6, server: example.org, port: 443, psk: s3cret, mode: default}".into(),
        "hysteria2://secret@[2001:db8::23]:443,2000-2100/?sni=example.org&hopInterval=20#Ports".into(),
        "hy2://secret@example.org:443/?mport=443,1443,8000-8100#MorePorts".into(),
        format!("client\nproto udp\nremote 192.0.2.34 1194\nremote-cert-tls server\npeer-fingerprint {}\n<auth-user-pass>\nuser\nsecret\n</auth-user-pass>\n",["AA";32].join(":")),
        "mierus://alice:pass@example.org?profile=Frankfurt&port=443&protocol=TCP&port=5000-5012&protocol=UDP".into(),
        "proxies:\n- {name: Tokyo, type: mieru, server: example.org, port: 443, transport: tcp, username: test, password: test}".into(),
        "tt://usr:pass@example.org:443?sni=example.org&quic=true#TrustTunnel".into(),
        "proxies:\n- {name: Dubai, type: trusttunnel, server: example.org, port: 443, username: user, password: pass, sni: example.org}".into(),
        "ikev2://test:pass@example.org?remote_id=example.org#Office".into(),
        "masque://user:pass@example.org:443/vpn?sni=example.org&alpn=h2#Masque".into(),
        format!("warp://{warp}@192.0.2.1:443?address=192.0.2.3&masquesni=example.org#Warp"),
        format!("awg://{}@192.0.2.21:51820?address=192.0.2.23&peer_pk={}&jc=3&jmin=16&jmax=40&s1=47&s2=54&h1=1234567&h2=1234568&h3=1234569&h4=1234570#Riga",STANDARD.encode([255u8;32]),STANDARD.encode([251u8;32])),
        format!("# Name = Helsinki\n[Interface]\nPrivateKey = {key}\nAddress = 10.77.0.2\nJc = 3\nJmin = 16\nJmax = 40\nS1 = 47\nS2 = 54\nH1 = 1234567\nH2 = 1234568\nH3 = 1234569\nH4 = 1234570\n[Peer]\nPublicKey = {remote}\nAllowedIPs = 0.0.0.0/0, ::/0\nEndpoint = 192.0.2.10:51820"),
        json!({"type":"dnstt","domain":"example.org","public_key":"ab".repeat(32),"resolvers":[{"type":"system"}]}).to_string(),
        json!({"type":"masterdns","domain":["example.org"],"resolvers":["192.0.2.1:53"],"mode":"socks5","encryption_method":"aes-256-gcm","encryption_key":"a".repeat(32)}).to_string(),
    ]
}

#[test]
fn vectors_round_trip_and_mask_secrets() {
    for (i, input) in fixtures().iter().enumerate() {
        let mut parsed = parse(input).unwrap_or_else(|e| panic!("fixture {i}: {e}"));
        assert_eq!(parsed.profiles.len(), 1);
        let p = parsed.profiles.pop().unwrap();
        let exported = p.share();
        let again = parse(&exported).unwrap_or_else(|e| panic!("reimport {i}: {e}"));
        assert_eq!(again.profiles[0].config, p.config, "fixture {i}");
        let snapshot = serde_json::to_string(&p.info("local", true)).unwrap();
        for secret in ["demo@pass", "p@ss:word", "example.org", ID, "password"] {
            assert!(!snapshot.contains(secret), "leak in fixture {i}");
        }
    }
}

#[test]
fn mixed_subscription_has_a_deterministic_preview() {
    let f = fixtures();
    let raw = format!(
        "\u{feff}{}\n{}\n{}\n# comment\nbad\n{}\n",
        f[0], f[1], f[0], f[6]
    );
    let list = parse(&URL_SAFE_NO_PAD.encode(raw)).unwrap();
    assert_eq!(list.profiles.len(), 3);
    assert_eq!(list.skipped, 1);
    assert_eq!(list.duplicates, 1);
    let p = &list.profiles[0];
    assert_eq!(p.name, "Париж");
    assert_eq!(p.info("id", false).country.as_deref(), Some("fr"));
    assert_eq!(p.config["transport"]["path"], "/service");
    assert_eq!(list.profiles[2].config["password"], "demo@pass");
}

#[test]
fn refuses_dangerous_or_invalid_input() {
    for raw in [
        r#"{"type":"ssh","server":"foo","server_port":22,"user":"a","private_key_path":"anything"}"#,
        r#"{"type":"tor","executable_path":"program.exe"}"#,
        r#"{"type":"direct","tag":"sys"}"#,
        r#"{"type":"http","server":"one","server_port":12,"tls":{"certificate_path":"x"}}"#,
        "vless://bad@example.org:100",
        "mierus://a:p@example.org?port=900-10&protocol=TCP",
        "mierus://a:p@example.org?port=443&protocol=UNKNOWN",
        "warp://not-a-key@example.org?address=192.0.2.33",
        "ikev2://example.org",
        "wg://x@example.org?address=192.0.2.1&peer_pk=a&jc=-2",
        "hy2://a@localhost:443,2000-1000/",
        "snell://secret@example.org:444?version=3",
        "snell://secret@example.org:444?version=6&obfs=tls",
        "client\nremote example.org 123\nca external.crt",
        "client\nremote example.org 123\npeer-fingerprint FFFF",
        "ss://@@@@",
        "https://",
        "<html>no</html>",
        "",
        "socks5://localhost:0",
        "[Interface]\nPostUp = internal\n[Peer]\nEndpoint = 1.1.1.1:80",
        "proxies:\n- {name: Malformed, type: unknown, server: addr, port: 123}",
    ] {
        assert!(parse(raw).is_err(), "accepted {raw}")
    }
    let p = parse("trojan://demo@example.org:443?allowInsecure=1")
        .unwrap()
        .profiles
        .remove(0);
    assert!(config::compile(&p, None, &Settings::default(), &Route::default(), None).is_err());
    let p=parse(r#"{"log":{"output":"f.txt"},"inbounds":[{"type":"mixed","listen":"::"}],"outbounds":[{"type":"socks","server":"a","server_port":8080}]}"#).unwrap().profiles.remove(0);
    assert!(!p.config.to_string().contains("listen"));
    assert_eq!(import::address(&p.config).unwrap().1, 8080);
}

#[test]
fn checks_route_and_chain() {
    let f = fixtures();
    let a = parse(&f[0]).unwrap().profiles.remove(0);
    let b = parse(&f[7]).unwrap().profiles.remove(0);
    let mut r = Routing::default();
    let route = &mut r.profiles[0];
    route.rules.push(Rule {
        kind: RuleKind::Port,
        values: "10-8".into(),
        enabled: true,
        policy: Policy::Reject,
    });
    assert!(config::validate_routing(&r).is_err());
    r.profiles[0].rules[0].values = "53, 4000-5000".into();
    config::validate_routing(&r).unwrap();
    let s = Settings {
        mode: Mode::Tun,
        ..Default::default()
    };
    let c = config::compile(&a, Some(&b), &s, &r.profiles[0], None).unwrap();
    assert_eq!(c.sing["inbounds"][1]["type"], "tun");
    assert_eq!(c.sing["outbounds"][1]["detour"], "entry");
    assert!(config::compile(&a, Some(&a), &s, &r.profiles[0], None).is_err());
}

fn check(core: &str, args: &[&str], v: &serde_json::Value) -> Result<(), String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../runtime")
        .join(format!("{core}{}", std::env::consts::EXE_SUFFIX));
    let mut child = Command::new(path)
        .args(args)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Install runtime first");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(v.to_string().as_bytes())
        .unwrap();
    let res = child.wait_with_output().unwrap();
    if res.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{}{}",
            String::from_utf8_lossy(&res.stderr),
            String::from_utf8_lossy(&res.stdout)
        ))
    }
}

#[test]
#[ignore = "uses locally installed sing-box and Xray, does not alter networking"]
fn official_core_matrix() {
    let mut errors = vec![];
    let mut route = Route::default();
    for (kind, values, policy) in [
        (RuleKind::Suffix, "example.com, .test", Policy::Proxy),
        (RuleKind::Process, "browser.exe", Policy::Direct),
        (RuleKind::Network, "udp", Policy::Proxy),
        (RuleKind::Port, "80, 1100-1200", Policy::Reject),
        (RuleKind::Cidr, "192.0.2.1,10.0.0.0/8", Policy::Direct),
    ] {
        route.rules.push(Rule {
            kind,
            values: values.into(),
            enabled: true,
            policy,
        });
    }
    for (i, input) in fixtures().iter().enumerate() {
        let p = parse(input).unwrap().profiles.remove(0);
        let s = Settings {
            mode: Mode::Tun,
            ..Default::default()
        };
        let plan = config::compile(
            &p,
            None,
            &s,
            &route,
            Some(Control {
                api_port: 49100,
                probe_port: 49102,
                secret: "local-test",
                xray_port: 49101,
            }),
        )
        .unwrap();
        if let Err(e) = check(
            "sing-box",
            &["check", "-c", "stdin", "--disable-color"],
            &plan.sing,
        ) {
            errors.push(format!("sing {i}: {e}"))
        }
        if let Some(x) = plan.xray
            && let Err(e) = check("xray", &["run", "-test", "-config", "stdin:"], &x)
        {
            errors.push(format!("xray {i}: {e}"))
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn import_throne_wrappers_and_tls_validation() {
    let p = json!({"type":"socks","tag":"Frankfurt","server":"example.org","server_port":1080})
        .to_string();
    let data = URL_SAFE_NO_PAD.encode(&p);
    for line in [
        format!("throne://add/{data}"),
        format!("json://socks#{data}"),
    ] {
        let profiles = parse(&line).unwrap().profiles;
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "Frankfurt");
    }
    let raw=json!({"type":"dnstt","domain":"example.org","public_key":"ab".repeat(32),"resolvers":[{"type":"https","server":"example.org","tls":{"enabled":true,"insecure":true}}]}).to_string();
    let p = parse(&raw).unwrap().profiles.remove(0);
    assert!(import::describe(&p.config).1);
    assert!(config::compile(&p, None, &Settings::default(), &Route::default(), None).is_err());
}

#[test]
fn russia_preset_is_offline_and_explicit_rules_win() {
    let p = parse("socks5://192.0.2.1:1080#Example")
        .unwrap()
        .profiles
        .remove(0);
    let mut profile = Route::bypass_russia();
    profile.rules.push(Rule {
        kind: RuleKind::Suffix,
        values: "example.ru".into(),
        policy: Policy::Proxy,
        enabled: true,
    });
    let settings = Settings {
        sniff: true,
        ..Settings::default()
    };
    let ordinary = config::compile(&p, None, &settings, &Route::default(), None).unwrap();
    assert!(ordinary.sing["route"].get("rule_set").is_none());
    for controlled in [false, true] {
        let control = controlled.then_some(Control {
            api_port: 12000,
            probe_port: 12001,
            secret: "example",
            xray_port: 12002,
        });
        let plan = config::compile(&p, None, &settings, &profile, control).unwrap();
        let route = &plan.sing["route"];
        let sets = route["rule_set"].as_array().unwrap();
        assert_eq!(sets.len(), 4);
        assert!(
            sets.iter()
                .all(|s| s["type"] == "inline" && !s["rules"].as_array().unwrap().is_empty())
        );
        assert!(sets[0]["rules"][0]["ip_cidr"].as_array().unwrap().len() > 10000);
        assert!(sets.iter().any(|s| {
            s["rules"][0]["domain_suffix"]
                .as_array()
                .is_some_and(|v| v.contains(&json!("ru")))
        }));
        let rules = route["rules"].as_array().unwrap();
        let ru = rules
            .iter()
            .position(|r| r.get("rule_set").is_some())
            .unwrap();
        assert!(rules[..ru].iter().any(|r| r["action"] == "hijack-dns"));
        assert!(
            rules[..ru]
                .iter()
                .any(|r| r["domain_suffix"] == json!(["example.ru"]) && r["outbound"] == "proxy")
        );
        assert_eq!(rules[ru - 1]["ip_is_private"], true);
        assert_eq!(rules[ru]["outbound"], "direct");
        assert_eq!(
            rules[ru]["rule_set"],
            json!([
                "geoip-ru",
                "geosite-ru",
                "geosite-category-ru",
                "geosite-ru-available-only-inside"
            ])
        );
        assert_eq!(route["final"], "proxy");
        if controlled {
            assert_eq!(rules[ru]["clash_mode"], "chuma-proxy");
        }
    }
}

#[test]
#[ignore = "checks Bypass Russia with the bundled core offline"]
fn russia_preset_core_check() {
    let p = parse("socks5://192.0.2.1:1080#Example")
        .unwrap()
        .profiles
        .remove(0);
    for mode in [Mode::Local, Mode::Tun] {
        let plan = config::compile(
            &p,
            None,
            &Settings {
                mode,
                ..Default::default()
            },
            &Route::bypass_russia(),
            Some(Control {
                api_port: 12000,
                probe_port: 12001,
                secret: "example",
                xray_port: 12002,
            }),
        )
        .unwrap();
        check(
            "sing-box",
            &["check", "-c", "stdin", "--disable-color"],
            &plan.sing,
        )
        .unwrap();
    }
}

#[test]
#[ignore = "checks the shipped TUN stacks without creating an adapter"]
fn tun_stack_and_ip_matrix() {
    let p = parse("socks5://192.0.2.1:1080#Example")
        .unwrap()
        .profiles
        .remove(0);
    let route = Route {
        rules: vec![Rule {
            kind: RuleKind::Process,
            values: "Browser.exe\nMy Music.exe".into(),
            policy: Policy::Direct,
            enabled: true,
        }],
        ..Route::default()
    };
    for (stack, expected) in [
        (Stack::Mixed, "mixed"),
        (Stack::System, "system"),
        (Stack::Gvisor, "gvisor"),
    ] {
        for ipv6 in [false, true] {
            let s = Settings {
                mode: Mode::Tun,
                stack,
                ipv6,
                ..Default::default()
            };
            let plan = config::compile(&p, None, &s, &route, None).unwrap();
            let config = &plan.sing;
            let adapter = config["inbounds"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["type"] == "tun")
                .unwrap();
            assert_eq!(adapter["address"][0], "172.19.0.1/24");
            if ipv6 {
                assert_eq!(adapter["address"][1], "fdfe:dcba:9876::1/96");
            } else {
                assert_eq!(adapter["address"].as_array().unwrap().len(), 1);
                assert_eq!(config["dns"]["strategy"], "ipv4_only");
            }
            assert_eq!(adapter["mtu"], 1500);
            assert_eq!(adapter["stack"], expected);
            assert_eq!(adapter["strict_route"], true);
            assert_eq!(adapter["auto_route"], true);
            assert_eq!(config["route"]["auto_detect_interface"], true);
            assert_eq!(config["route"]["find_process"], true);
            let rules = config["route"]["rules"].as_array().unwrap();
            assert!(rules.iter().any(|r| r["process_name"]
                == json!(["Browser.exe", "My Music.exe"])
                && r["outbound"] == "direct"));
            assert!(rules.iter().any(|r| r["action"] == "hijack-dns"));
            check(
                "sing-box",
                &["check", "-c", "stdin", "--disable-color"],
                config,
            )
            .unwrap();
        }
    }
}

#[test]
fn direct_vless_is_always_local_in_a_new_import() {
    use chuma_engine::subscription;
    let first = format!(
        "vless://{ID}@vpn.example.org:443?security=tls&type=ws&path=%2Fa%3Fx%3D1%26y%3D2#Paris"
    );
    let other = format!("VLESS://{ID}@second.example.org:443?security=tls#Oslo");
    for link in [
        first.clone(),
        format!("\u{feff}<{first}>\u{00a0}"),
        format!("[Paris]({first})"),
    ] {
        let prepared = subscription::prepare(
            Import {
                content: link,
                remote: true,
                refresh_hours: 24,
                ..Default::default()
            },
            Some(0),
        )
        .unwrap();
        assert_eq!(prepared.preview.protocols, vec![("VLESS".to_owned(), 1)]);
        assert_eq!(prepared.preview.name, "Paris");
        assert_eq!(prepared.group.profiles[0].share(), first);
        assert!(prepared.group.url.is_none());
        assert_eq!(prepared.group.refresh_hours, 0);
    }
    let list = format!("<{first}>\r\n<{other}>");
    assert_eq!(parse(&list).unwrap().profiles.len(), 2);
    assert_eq!(parse(&STANDARD.encode(list)).unwrap().profiles.len(), 2);
    for text in [
        format!("<html><script>window.location='{first}'</script></html>"),
        format!("<script>bad()</script>\n{first}"),
        "<html>Invalid subscription</html>".into(),
    ] {
        assert!(parse(&text).is_err());
    }
    let replace = Import {
        remote: true,
        content: first,
        source: Some("existing".into()),
        ..Default::default()
    };
    assert!(
        subscription::prepare(replace, None).is_err(),
        "an update must still point to a subscription"
    );
}
