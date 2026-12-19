//! Integration test with a real local SOCKS5 peer. No network outside loopback.
use chuma_engine::{
    import::parse,
    runtime::{Cores, Session, free_port},
};
use chuma_model::*;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

fn peer(mut stream: TcpStream, count: Arc<AtomicUsize>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    let mut buf = [0u8; 4096];
    stream.read_exact(&mut buf[..2])?;
    if buf[0] != 5 {
        return Ok(());
    }
    let methods = usize::from(buf[1]);
    stream.read_exact(&mut buf[..methods])?;
    stream.write_all(&[5, 0])?;
    stream.read_exact(&mut buf[..4])?;
    match buf[3] {
        1 => stream.read_exact(&mut buf[..4])?,
        3 => {
            stream.read_exact(&mut buf[..1])?;
            let n = buf[0] as usize;
            stream.read_exact(&mut buf[..n])?;
        }
        4 => stream.read_exact(&mut buf[..16])?,
        _ => return Ok(()),
    }
    stream.read_exact(&mut buf[..2])?;
    stream.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80])?;
    let n = stream.read(&mut buf)?;
    if buf[..n].starts_with(b"GET ") || buf[..n].starts_with(b"HEAD ") {
        count.fetch_add(1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(12)); // provide predictable local test latency
        stream.write_all(
            b"HTTP/1.1 204 No Content\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        )?;
    }
    Ok(())
}

#[test]
#[ignore = "runs real sing-box and Xray children on random loopback ports"]
fn verified_delay_traffic_and_shutdown() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let count = Arc::new(AtomicUsize::new(0));
    let cnt = count.clone();
    thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let cnt = cnt.clone();
            thread::spawn(move || {
                let _ = peer(socket, cnt);
            });
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../runtime")
        .canonicalize()
        .unwrap();
    let files = Cores::find(folder);
    assert!(files.version.is_some(), "{:?}", files.error);
    assert!(files.xray);
    for input in [
        format!("socks5://127.0.0.1:{port}#Local"),
        serde_json::json!({"protocol":"socks","tag":"Local Xray","settings":{"servers":[{"address":"127.0.0.1","port":port}]}}).to_string(),
    ]{
        let initial=count.load(Ordering::SeqCst);
        let s=Settings{mode:Mode::Local,port:free_port().unwrap(),test_url:"http://192.0.2.1/ok".into(),..Default::default()};
        let r=Route{bypass_lan:false,..Default::default()};
        let p=parse(&input).unwrap().profiles.remove(0);
        let mut session=Session::start(&files,dir.path(),&p,None,&s,&r).unwrap();
        assert!(session.alive());
        let proxy=reqwest::Proxy::all(format!("socks5h://127.0.0.1:{}",s.port)).unwrap();
        let http=reqwest::blocking::Client::builder().no_proxy().proxy(proxy).timeout(Duration::from_secs(5)).build().unwrap();
        assert_eq!(http.get(&s.test_url).send().unwrap().status(),204);
        let delay=session.monitor.delay(&s.test_url).unwrap_or_else(|e|panic!("{e}. Requests {} (initial {initial})", count.load(Ordering::SeqCst)));
        assert!(delay<8000);
        assert!(count.load(Ordering::SeqCst)>=initial+2);
        let stats=session.monitor.traffic().unwrap();
        assert!(stats.upload>0 && stats.download>0,"{stats:?}");
        assert!(Session::start(&files,dir.path(),&p,None,&s,&r).is_err(),"occupied local port");
        session.stop().unwrap();
        assert!(TcpListener::bind(("127.0.0.1",s.port)).is_ok());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(),0);
    }
}

#[test]
#[ignore = "talks only to a loopback subscription fixture"]
fn subscription_refresh_retains_last_good_state() {
    use chuma_engine::Engine;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = listener.local_addr().unwrap();
    let thread = thread::spawn(move || {
        for body in [
            "socks5://u:pass@127.0.0.1:30001#Tokyo",
            "socks5://u:changed@127.0.0.1:30001#Tokyo\nsocks5://127.0.0.1:30002#Bonn",
            "socks5://u:changed@127.0.0.1:30001#Tokyo\nvless://invalid@bad.example.org",
            "<html>failed</html>",
        ] {
            let (mut client, _) = listener.accept().unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut buf = [0; 4096];
            let n = client.read(&mut buf).unwrap();
            let s = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
            assert!(s.contains("user-agent: chuma-fixture"));
            assert!(s.contains("get /subscription?token=test-token "));
            write!(client,"HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\nProfile-Title: base64:Q2h1bWE=\r\nProfile-Update-Interval: 12\r\nSubscription-Userinfo: upload=30; download=40; total=100; expire=3000000000\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let e = Engine::open(dir.path(), dir.path()).unwrap();
    let Reply::Preview(preview) = e
        .handle(Request::Preview(Import {
            remote: true,
            content: format!("throne://addsub/http://{host}/subscription?token=test-token"),
            agent: "chuma-fixture".into(),
            refresh_hours: u16::MAX,
            ..Default::default()
        }))
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(preview.name, "Chuma");
    assert!(e.snapshot().sources.is_empty());
    assert_eq!(
        preview.usage.unwrap(),
        Usage {
            upload: 30,
            download: 40,
            total: Some(100),
            expires: Some(3000000000)
        }
    );
    e.handle(Request::Commit {
        ticket: preview.ticket,
        name: preview.name,
    })
    .unwrap();
    let s = e.snapshot();
    assert_eq!(s.sources[0].refresh_hours, 12);
    let id = s.selected.unwrap();
    e.handle(Request::Favorite { id: id.clone() }).unwrap();
    e.handle(Request::Update { source: None }).unwrap();
    assert_eq!(e.snapshot().servers.len(), 2);
    assert!(e.snapshot().server(&id).unwrap().favorite);
    assert!(e.handle(Request::Update { source: None }).is_err());
    assert_eq!(
        e.snapshot().servers.len(),
        2,
        "partial update discarded valid servers"
    );
    assert!(e.handle(Request::Update { source: None }).is_err());
    let latest = e.snapshot();
    assert_eq!(latest.servers.len(), 2);
    assert!(latest.sources[0].last_error.is_some());
    let report = serde_json::to_string(&latest).unwrap();
    assert!(!report.contains("test-token") && !report.contains("changed"));
    thread.join().unwrap();
    drop(e);
    let e = Engine::open(dir.path(), dir.path()).unwrap();
    assert_eq!(e.snapshot().servers, latest.servers);
    let test = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = test.local_addr().unwrap().port();
    let Reply::Preview(local) = e
        .handle(Request::Preview(Import {
            content: format!("socks5://localhost:{port}#Local test"),
            ..Default::default()
        }))
        .unwrap()
    else {
        panic!()
    };
    e.handle(Request::Commit {
        ticket: local.ticket,
        name: local.name,
    })
    .unwrap();
    let server = e.snapshot().servers.last().unwrap().id.clone();
    e.handle(Request::Test {
        ids: vec![server.clone()],
        kind: TestKind::Tcp,
    })
    .unwrap();
    for _ in 0..100 {
        if e.live().test.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        e.snapshot()
            .server(&server)
            .unwrap()
            .latency
            .is_some_and(|n| n > 0)
    );
}

/// A local sing-box instance terminates each client protocol. It can reach only
/// the fixture's HTTP responder (via SOCKS), or its own loopback inbounds.
/// The test endpoint is deliberately unbound so a direct request cannot pass.
#[test]
#[ignore = "uses the pinned sing-box executable and random loopback ports"]
fn local_protocols_and_two_hop_route() {
    use chuma_engine::{new_id, platform::Job};
    use serde_json::json;
    use std::process::{Command, Stdio};

    struct PeerProcess(std::process::Child);
    impl Drop for PeerProcess {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let target = listener.local_addr().unwrap().port();
    let count = Arc::new(AtomicUsize::new(0));
    let cnt = count.clone();
    thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let cnt = cnt.clone();
            thread::spawn(move || {
                let _ = peer(socket, cnt);
            });
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../runtime")
        .canonicalize()
        .unwrap();
    let files = Cores::find(folder.clone());
    let id = uuid::Uuid::new_v4().to_string();
    let pwd = new_id();
    let listeners: [TcpListener; 5] =
        std::array::from_fn(|_| TcpListener::bind("127.0.0.1:0").unwrap());
    let [entry_port, ss_port, vless_port, vmess_port, origin] =
        listeners.each_ref().map(|l| l.local_addr().unwrap().port());
    let cfg = json!({
        "log":{"level":"error"},
        "inbounds":[
            {"type":"socks","tag":"entry","listen":"127.0.0.1","listen_port":entry_port,"users":[{"username":"fixture","password":pwd}]},
            {"type":"shadowsocks","tag":"ss","listen":"127.0.0.1","listen_port":ss_port,"method":"aes-256-gcm","password":pwd},
            {"type":"vless","tag":"vl","listen":"127.0.0.1","listen_port":vless_port,"users":[{"name":"local","uuid":id}]},
            {"type":"vmess","tag":"vm","listen":"127.0.0.1","listen_port":vmess_port,"users":[{"name":"local","uuid":id}]}
        ],
        "outbounds":[
            {"type":"socks","tag":"fixture","server":"127.0.0.1","server_port":target,"version":"5"},
            {"type":"direct","tag":"local"}
        ],
        "route":{
            "rules":[
                {"inbound":["entry"],"ip_cidr":"127.0.0.1/32","port":[ss_port,vless_port,vmess_port],"action":"route","outbound":"local"},
                {"inbound":["entry"],"action":"reject"}
            ],
            "final":"fixture"
        }
    });
    let mut cmd = Command::new(files.path("sing-box").unwrap());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    drop(listeners);
    let mut server = PeerProcess(
        cmd.args(["run", "-c", "stdin", "--disable-color"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let _job = Job::attach(&server.0).unwrap();
    server
        .0
        .stdin
        .take()
        .unwrap()
        .write_all(cfg.to_string().as_bytes())
        .unwrap();
    for _ in 0..150 {
        assert!(
            server.0.try_wait().unwrap().is_none(),
            "local test receiver exited"
        );
        if TcpStream::connect(("127.0.0.1", entry_port)).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(TcpStream::connect(("127.0.0.1", entry_port)).is_ok());
    let entry = parse(&format!("socks5://fixture:{pwd}@127.0.0.1:{entry_port}"))
        .unwrap()
        .profiles
        .remove(0);
    for (name, input, chained) in [
        (
            "Shadowsocks",
            format!("ss://aes-256-gcm:{pwd}@127.0.0.1:{ss_port}"),
            false,
        ),
        (
            "VLESS",
            format!("vless://{id}@127.0.0.1:{vless_port}?encryption=none&security=none"),
            false,
        ),
        (
            "VMess",
            format!("vmess://{id}@127.0.0.1:{vmess_port}"),
            false,
        ),
        (
            "SOCKS5 + VLESS",
            format!("vless://{id}@127.0.0.1:{vless_port}"),
            true,
        ),
    ] {
        let initial = count.load(Ordering::SeqCst);
        let s = Settings {
            mode: Mode::Local,
            port: free_port().unwrap(),
            test_url: format!("http://127.0.0.1:{origin}/check"),
            ..Default::default()
        };
        let r = Route {
            bypass_lan: false,
            ..Default::default()
        };
        let profile = parse(&input).unwrap().profiles.remove(0);
        let session = Session::start(
            &files,
            dir.path(),
            &profile,
            chained.then_some(&entry),
            &s,
            &r,
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        let proxy = reqwest::Proxy::all(format!("http://127.0.0.1:{}", s.port)).unwrap();
        let http = reqwest::blocking::Client::builder()
            .no_proxy()
            .proxy(proxy)
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        assert_eq!(
            http.get(&s.test_url)
                .send()
                .unwrap_or_else(|e| panic!("{name}: {e}"))
                .status(),
            204,
            "{name}"
        );
        session
            .monitor
            .delay(&s.test_url)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(count.load(Ordering::SeqCst) >= initial + 2, "{name}");
        session.stop().unwrap();
        assert!(TcpListener::bind(("127.0.0.1", s.port)).is_ok());
    }
    exercise_vless_routes(
        &folder,
        format!("vless://{id}@127.0.0.1:{vless_port}?encryption=none&security=none"),
    );
}

#[test]
#[ignore = "requires bundled core, loopback and an isolated profile"]
fn tun_preflight_is_read_only_and_respects_saved_port() {
    use chuma_engine::Engine;
    let dir = tempfile::tempdir().unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../runtime")
        .canonicalize()
        .unwrap();
    let e = Engine::open(dir.path(), &folder).unwrap();
    let before = e.snapshot();
    assert_eq!(before.settings.mode, Mode::Local);
    assert_eq!(before.settings.port, before.capabilities.suggested_port);
    let probe = Settings {
        port: free_port().unwrap(),
        ..before.settings.clone()
    };
    let Reply::Text(text) = e.handle(Request::CheckTun(probe.clone())).unwrap() else {
        panic!("no preflight report")
    };
    assert!(text.contains("Ядро приняло конфигурацию TUN"));
    assert_eq!(e.snapshot().settings, before.settings);
    assert_eq!(e.snapshot().revision, before.revision);
    let listener = TcpListener::bind(("127.0.0.1", probe.port)).unwrap();
    let Err(err) = e.handle(Request::CheckTun(probe.clone())) else {
        panic!("expected busy port")
    };
    assert!(err.translated(Language::Russian).contains("Порт"));
    e.handle(Request::Configure(probe.clone())).unwrap();
    drop(e);
    let e = Engine::open(dir.path(), &folder).unwrap();
    assert_eq!(e.snapshot().settings.port, probe.port);
    drop(listener);
    assert!(e.handle(Request::CheckTun(probe)).is_ok());
}

#[test]
#[cfg(windows)]
#[ignore = "tests process routing on the local mixed listener without changing system settings"]
fn process_rule_selects_the_correct_app_on_windows() {
    // When this test process is matched, the mock next hop returns HTTP 204.
    // The unmatched path can only reach a loopback port with no listener.
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let socks = server.local_addr().unwrap().port();
    let requests = Arc::new(AtomicUsize::new(0));
    let count = requests.clone();
    let running = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let keep = running.clone();
    let worker = thread::spawn(move || {
        server.set_nonblocking(true).unwrap();
        while keep.load(Ordering::Relaxed) {
            match server.accept() {
                Ok((socket, _)) => {
                    socket.set_nonblocking(false).unwrap();
                    let _ = peer(socket, count.clone());
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(8))
                }
                Err(e) => panic!("{e}"),
            }
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../runtime")
        .canonicalize()
        .unwrap();
    let files = Cores::find(root);
    let config = parse(&format!("socks5://127.0.0.1:{socks}#Local"))
        .unwrap()
        .profiles
        .remove(0);
    let current = std::env::current_exe()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();
    for (name, expected) in [
        ("unrelated-fixture.exe".to_string(), false),
        (current, true),
    ] {
        let s = Settings {
            mode: Mode::Local,
            port: free_port().unwrap(),
            ..Default::default()
        };
        let r = Route {
            fallback: Policy::Direct,
            bypass_lan: false,
            rules: vec![Rule {
                kind: RuleKind::Process,
                values: name,
                enabled: true,
                policy: Policy::Proxy,
            }],
            ..Default::default()
        };
        let session = Session::start(&files, dir.path(), &config, None, &s, &r).unwrap();
        let proxy = reqwest::Proxy::all(format!("socks5h://127.0.0.1:{}", s.port)).unwrap();
        let http = reqwest::blocking::Client::builder()
            .no_proxy()
            .proxy(proxy)
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let response = http
            .get(format!("http://127.0.0.1:{}/ok", free_port().unwrap()))
            .send();
        assert_eq!(response.is_ok_and(|r| r.status().as_u16() == 204), expected);
        session.stop().unwrap();
    }
    running.store(false, Ordering::Relaxed);
    worker.join().unwrap();
    assert_eq!(requests.load(Ordering::SeqCst), 1);
}

/// A direct request reaches the local HTTP server (200). A VLESS request is
/// answered by the SOCKS fixture upstream (204). Both stay on loopback.
fn exercise_vless_routes(folder: &Path, link: String) {
    use chuma_engine::Engine;
    let local = TcpListener::bind("127.0.0.1:0").unwrap();
    let dest = local.local_addr().unwrap();
    let live = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let run = live.clone();
    let worker = thread::spawn(move || {
        local.set_nonblocking(true).unwrap();
        let limit = std::time::Instant::now() + Duration::from_secs(60);
        let mut direct = 0;
        while run.load(Ordering::Acquire) && std::time::Instant::now() < limit {
            let Ok((mut stream, _)) = local.accept() else {
                thread::sleep(Duration::from_millis(8));
                continue;
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut req = [0; 1024];
            if let Ok(n) = stream.read(&mut req)
                && req[..n].starts_with(b"GET ")
            {
                direct += 1;
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .unwrap();
            }
        }
        direct
    });
    let dir = tempfile::tempdir().unwrap();
    let e = Engine::open(dir.path(), folder).unwrap();
    let Reply::Preview(preview) = e
        .handle(Request::Preview(Import {
            content: link,
            ..Default::default()
        }))
        .unwrap()
    else {
        panic!()
    };
    e.handle(Request::Commit {
        ticket: preview.ticket,
        name: "VLESS local".into(),
    })
    .unwrap();
    let id = e.snapshot().selected.unwrap();
    let port = free_port().unwrap();
    e.handle(Request::Configure(Settings {
        port,
        mode: Mode::Local,
        verify_connection: false,
        dns: DnsMode::System,
        ..Default::default()
    }))
    .unwrap();
    let mut routes = Routing::default();
    let probe = || {
        let http = reqwest::blocking::Client::builder()
            .no_proxy()
            .proxy(reqwest::Proxy::all(format!("socks5h://127.0.0.1:{port}")).unwrap())
            .timeout(Duration::from_secs(4))
            .build()
            .unwrap();
        http.get(format!("http://{dest}/path"))
            .send()
            .unwrap()
            .status()
            .as_u16()
    };
    let apply = |r: &Routing| {
        e.handle(Request::ReconnectRouting {
            server: id.clone(),
            routing: r.clone(),
        })
        .unwrap();
        assert_eq!(e.snapshot().selected.as_deref(), Some(id.as_str()));
        assert_eq!(e.snapshot().routing, *r);
    };
    let switch = |policy| {
        let start_count = || {
            e.snapshot()
                .events
                .iter()
                .filter(|v| v.text.starts_with("Запуск подключения"))
                .count()
        };
        let before = start_count();
        e.handle(Request::SetRouteMode {
            profile: "default".into(),
            policy,
        })
        .unwrap();
        assert_eq!(e.snapshot().routing.active().unwrap().fallback, policy);
        assert_eq!(start_count(), before, "the session must not have restarted");
    };
    switch(Policy::Direct);
    switch(Policy::Proxy);
    e.handle(Request::Connect { id: id.clone() }).unwrap();
    assert_eq!(probe(), 204, "proxy mode must proxy unlisted destinations");
    let last = e.snapshot().revision;
    assert!(
        e.handle(Request::SetRouteMode {
            profile: "stale".into(),
            policy: Policy::Direct
        })
        .is_err()
    );
    assert!(
        e.handle(Request::SetRouteMode {
            profile: "default".into(),
            policy: Policy::Reject
        })
        .is_err()
    );
    switch(Policy::Proxy);
    assert_eq!(last, e.snapshot().revision, "a repeated choice is a no-op");
    switch(Policy::Direct);
    assert_eq!(
        probe(),
        200,
        "switched default to direct with the same core"
    );
    switch(Policy::Proxy);
    assert_eq!(
        probe(),
        204,
        "switched default back without restarting VLESS"
    );
    e.handle(Request::SetTheme(Theme::Light)).unwrap();
    assert_eq!(e.snapshot().settings.theme, Theme::Light);
    e.handle(Request::SetAppIcon(AppIcon::Sapphire)).unwrap();
    assert_eq!(e.snapshot().settings.app_icon, AppIcon::Sapphire);
    assert_eq!(e.live().server.as_deref(), Some(id.as_str()));
    let before = e.snapshot();
    e.handle(Request::SetLanguage(Language::English)).unwrap();
    let en = e.snapshot();
    assert_eq!(en.events.len(), before.events.len());
    assert!(en.events.iter().any(|e| e.text.starts_with("Connecting ·")));
    assert_eq!(en.routing, before.routing);
    assert_eq!(en.servers, before.servers);
    assert_eq!(e.live().server.as_deref(), Some(id.as_str()));
    assert_eq!(probe(), 204, "language switch kept the active VLESS route");
    e.handle(Request::SetLanguage(Language::Russian)).unwrap();
    assert_eq!(e.snapshot().events, before.events);
    assert_eq!(e.snapshot().settings, before.settings);
    let mut invalid = routes.clone();
    invalid.profiles[0].other_rules.push(Rule {
        kind: RuleKind::Cidr,
        values: "wrong-address".into(),
        enabled: true,
        policy: Policy::Proxy,
    });
    assert!(
        e.handle(Request::ReconnectRouting {
            server: id.clone(),
            routing: invalid
        })
        .is_err()
    );
    assert!(
        e.handle(Request::ReconnectRouting {
            server: "stale".into(),
            routing: routes.clone()
        })
        .is_err()
    );
    assert_eq!(probe(), 204, "invalid edits must leave the session intact");

    let mut ip = routes.profiles[0].new_exception(RuleKind::Cidr);
    ip.values = "127.0.0.1".into();
    routes.profiles[0].rules.push(ip.clone());
    apply(&routes);
    assert_eq!(probe(), 200, "explicit IP bypasses VLESS");
    routes.profiles[0].select_default(Policy::Direct);
    assert!(routes.profiles[0].rules.is_empty());
    switch(Policy::Direct);
    assert_eq!(probe(), 200, "direct mode leaves unmatched traffic direct");

    #[cfg(windows)]
    let (kind, name) = (
        RuleKind::Process,
        std::env::current_exe()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string(),
    );
    #[cfg(not(windows))]
    let (kind, name) = (RuleKind::Port, dest.port().to_string());
    let mut app = routes.profiles[0].new_exception(kind);
    app.values = name;
    routes.profiles[0].rules.push(app.clone());
    apply(&routes);
    assert_eq!(
        probe(),
        204,
        "an allowed application or port goes through VLESS"
    );

    routes.profiles[0].select_default(Policy::Proxy);
    assert_eq!(routes.profiles[0].rules, vec![ip]);
    switch(Policy::Proxy);
    assert_eq!(probe(), 200, "restores IP exceptions");
    routes.profiles[0].select_default(Policy::Direct);
    assert_eq!(routes.profiles[0].rules, vec![app]);
    switch(Policy::Direct);
    assert_eq!(probe(), 204, "restores proxy exceptions");
    assert!(e.disconnect_for_update("other-server").is_err());
    assert_eq!(
        probe(),
        204,
        "a stale update prompt cannot disconnect a different server"
    );
    e.disconnect_for_update(&id).unwrap();
    assert!(!e.live().running());
    e.shutdown();
    drop(e);
    let reopened = Engine::open(dir.path(), folder).unwrap();
    assert_eq!(reopened.snapshot().routing, routes);
    assert_eq!(reopened.settings().theme, Theme::Light);
    assert_eq!(reopened.settings().app_icon, AppIcon::Sapphire);
    reopened.shutdown();
    live.store(false, Ordering::Release);
    assert_eq!(worker.join().unwrap(), 4);
}

#[test]
#[cfg(windows)]
fn desktop_mode_migrates_local_without_enabling_autoconnect() {
    use chuma_engine::Engine;
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("no-runtime-needed");
    let e = Engine::open(dir.path(), &folder).unwrap();
    e.handle(Request::Configure(Settings {
        mode: Mode::Local,
        auto_connect: true,
        ..Default::default()
    }))
    .unwrap();
    e.desktop(true, Some(false));
    assert_eq!(e.settings().mode, Mode::System);
    assert!(!e.settings().auto_connect);
    e.handle(Request::Configure(Settings {
        mode: Mode::Tun,
        auto_connect: true,
        ..Default::default()
    }))
    .unwrap();
    e.desktop(true, Some(false));
    assert_eq!(e.settings().mode, Mode::Tun);
    assert!(e.settings().auto_connect);
    e.shutdown();
}
