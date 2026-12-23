//! Own child lifetimes, authenticated loopback control and proxy restoration.
//! Core configuration is written once to stdin. It is never a CLI argument or file.
use crate::{
    Result,
    config::{self, Control},
    import::Profile,
    platform,
};
use chuma_model::{Language, Mode, Route, Settings};
use reqwest::blocking::Client;
use serde_json::Value;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const START_TIMEOUT: Duration = Duration::from_secs(8);
const SING: &str = "sing-box";
const XRAY: &str = "xray";
#[derive(Clone)]
pub struct Cores {
    pub folder: PathBuf,
    pub version: Option<String>,
    pub xray: bool,
    pub error: Option<String>,
}
fn binary(folder: &Path, core: &str) -> PathBuf {
    folder.join(format!("{core}{}", std::env::consts::EXE_SUFFIX))
}
pub fn bundled_dir() -> Result<PathBuf> {
    let exe = std::env::current_exe().map_err(|_| "Не удалось определить путь к приложению.")?;
    let dir = exe
        .parent()
        .ok_or("Не найден каталог приложения.")?
        .join("runtime");
    if dir.exists() {
        return Ok(dir);
    }
    #[cfg(debug_assertions)]
    {
        let local = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../runtime");
        if local.exists() {
            return local
                .canonicalize()
                .map_err(|_| "Ошибка пути к ядру.".into());
        }
    }
    Ok(dir)
}
fn command(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    if let Some(dir) = path.parent() {
        cmd.current_dir(dir);
    }
    cmd
}
#[cfg(all(windows, target_arch = "x86_64"))]
fn verify_binary(path: &Path, digest: &str) -> bool {
    use sha2::{Digest, Sha256};
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut hasher = Sha256::new();
    if std::io::copy(&mut f, &mut hasher).is_err() {
        return false;
    }
    format!("{:x}", hasher.finalize()) == digest
}
impl Cores {
    pub fn find(folder: PathBuf) -> Self {
        let mut files = Self {
            folder,
            version: None,
            xray: false,
            error: None,
        };
        let sing = binary(&files.folder, SING);
        if !sing.is_file() {
            files.error =
                Some("Ядро не найдено. Проверьте папку runtime рядом с Chuma Connect.".into());
            return files;
        }
        #[cfg(all(windows, target_arch = "x86_64"))]
        {
            if !verify_binary(
                &sing,
                "e1cf3c1d5bb05f6e750dc1308420f857c0df2a862d43cd4f21100b4d835f576d",
            ) || !verify_binary(
                &files.folder.join("libcronet.dll"),
                "855f9f3e493cbdc35a6f0a977b5aeeb06043e49b9a01b50dc819bd0dcceedd85",
            ) {
                files.error=Some("Контрольная сумма sing-box или libcronet.dll не совпадает. Восстановите папку runtime из сборки.".into());
                return files;
            }
            files.xray = verify_binary(
                &binary(&files.folder, XRAY),
                "1ca7a2cf61ba2c5d20b21a80d405b57933939751081cb289f07bd8ddf7cc3185",
            );
        }
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        {
            files.xray = binary(&files.folder, XRAY).is_file();
        }
        files.version = command(&sing)
            .arg("version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .next()
                    .and_then(|s| s.strip_prefix("sing-box version "))
                    .map(str::to_owned)
            });
        if files.version.is_none() {
            files.error = Some("Не удалось запустить sing-box.".into())
        }
        files
    }
    pub fn path(&self, name: &str) -> Result<PathBuf> {
        if let Some(reason) = &self.error {
            return Err(reason.into());
        }
        if name == XRAY && !self.xray {
            return Err(
                "Профиль требует Xray. Проверьте runtime/xray.exe и версию поставки.".into(),
            );
        }
        Ok(binary(&self.folder, name))
    }
}

struct Process {
    child: Child,
    _job: platform::Job,
}
impl Process {
    fn spawn(files: &Cores, core: &str, config: &Value, check: bool) -> Result<Self> {
        let path = files.path(core)?;
        let mut cmd = command(&path);
        if core == SING {
            cmd.args([
                if check { "check" } else { "run" },
                "--disable-color",
                "-c",
                "stdin",
            ]);
        } else {
            cmd.arg("run");
            if check {
                cmd.arg("-test");
            }
            cmd.args(["-config", "stdin:"]);
        }
        let io = || if check { Stdio::piped() } else { Stdio::null() };
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(io())
            .stderr(io())
            .spawn()
            .map_err(|_| crate::Diagnostic::Formatted {
                ru: format!("Не удалось запустить {core}. Проверьте файлы программы."),
                en: format!("Couldn’t start {core}. Check the application files."),
            })?;
        let job = match platform::Job::attach(&child) {
            Ok(job) => job,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        let mut process = Self { child, _job: job };
        let bytes =
            Zeroizing::new(serde_json::to_vec(config).map_err(|_| "Не удалось собрать профиль.")?);
        process
            .child
            .stdin
            .take()
            .ok_or("Ядро не открыло входной поток.")?
            .write_all(&bytes)
            .map_err(|_| crate::Diagnostic::Formatted {
                ru: format!("Не удалось передать параметры {core}."),
                en: format!("Couldn’t send settings to {core}."),
            })?;
        Ok(process)
    }
    fn check(files: &Cores, core: &str, config: &Value) -> Result<()> {
        let mut proc = Self::spawn(files, core, config, true)?;
        let start = Instant::now();
        while start.elapsed() < START_TIMEOUT {
            if let Some(exit) = proc
                .child
                .try_wait()
                .map_err(|_| "Ошибка проверки процесса.")?
            {
                if exit.success() {
                    return Ok(());
                }
                let mut reason = String::new();
                if let Some(e) = proc.child.stderr.take() {
                    let _ = e.take(8192).read_to_string(&mut reason);
                }
                if let Some(o) = proc.child.stdout.take() {
                    let _ = o.take(8192).read_to_string(&mut reason);
                }
                // Core diagnostics can contain UUIDs, hostnames, keys and URLs.
                // Return only locally authored categories.
                let message = match reason.to_lowercase().as_str() {
                    s if s.contains("unknown field") => "в конфигурации есть неизвестное поле",
                    s if s.contains("public_key") || s.contains("public key") => {
                        "проверьте публичный ключ"
                    }
                    s if s.contains("short_id") || s.contains("short id") => "проверьте Short ID",
                    s if s.contains("private_key") || s.contains("private key") => {
                        "проверьте закрытый ключ"
                    }
                    s if s.contains("uuid") => "проверьте UUID",
                    s if s.contains("certificate") => "проверьте сертификаты",
                    s if s.contains("cipher") || s.contains("method") => {
                        "неподдерживаемый метод шифрования"
                    }
                    s if s.contains("fingerprint") => "проверьте отпечаток TLS",
                    s if s.contains("tls") => "проверьте параметры TLS",
                    s if s.contains("transport") => "не поддерживается транспорт",
                    _ => "проверьте адрес, ключи, транспорт и параметры протокола",
                };
                return Err(crate::Diagnostic::format(|language| {
                    let message = crate::diagnostic::translate(language, message);
                    match language {
                        Language::Russian => format!("{core} отклонил конфигурацию — {message}."),
                        Language::English => {
                            format!("{core} rejected the configuration — {message}.")
                        }
                    }
                }));
            }
            thread::sleep(Duration::from_millis(12));
        }
        Err(crate::Diagnostic::Formatted {
            ru: format!("Истекло время проверки {core}."),
            en: format!("The {core} check timed out."),
        })
    }
    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        if self.alive() {
            #[cfg(unix)]
            {
                // SAFETY: this is our own live, unreaped child process.
                unsafe {
                    libc::kill(self.child.id() as i32, libc::SIGTERM);
                }
                for _ in 0..12 {
                    if !self.alive() {
                        return;
                    }
                    thread::sleep(Duration::from_millis(25))
                }
            }
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

#[derive(Clone)]
pub struct Monitor {
    api: String,
    secret: String,
    http: Client,
    probe: Client,
}
#[derive(Default, Debug)]
pub struct Traffic {
    pub upload: u64,
    pub download: u64,
    pub count: usize,
}
impl Monitor {
    fn new(port: u16, probe_port: u16, secret: String, test_timeout: u8) -> Result<Self> {
        let http = Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_millis(400))
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(2))
            .build()
            .map_err(|_| "Не удалось открыть интерфейс управления.")?;
        let proxy = reqwest::Proxy::all(format!("http://127.0.0.1:{probe_port}"))
            .map_err(|_| "Не удалось задать адрес пробы.")?
            .basic_auth("verify", &secret);
        let probe = Client::builder()
            .no_proxy()
            .proxy(proxy)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(u64::from(test_timeout)))
            .pool_max_idle_per_host(0)
            .build()
            .map_err(|_| "Не удалось создать клиент проверки.")?;
        Ok(Self {
            api: format!("http://127.0.0.1:{port}"),
            secret,
            http,
            probe,
        })
    }
    fn get(&self, endpoint: &str) -> reqwest::blocking::RequestBuilder {
        self.http
            .get(format!("{}/{}", self.api, endpoint))
            .bearer_auth(&self.secret)
    }
    fn ready(&self) -> bool {
        self.get("version")
            .timeout(Duration::from_millis(450))
            .send()
            .is_ok_and(|r| r.status().is_success())
    }
    /// Only the two precompiled modes can be selected. Always verify which
    /// mode the core accepted, including when a PATCH response was interrupted.
    pub(crate) fn set_route_mode(&self, policy: chuma_model::Policy) -> Result<()> {
        let name = config::core_mode(policy)?;
        let url = format!("{}/configs", self.api);
        let timeout = Duration::from_millis(650);
        let _ = self
            .http
            .patch(url)
            .timeout(timeout)
            .bearer_auth(&self.secret)
            .json(&serde_json::json!({"mode":name}))
            .send();
        let response = self
            .get("configs")
            .timeout(timeout)
            .send()
            .ok()
            .filter(|r| r.status().is_success())
            .and_then(|r| serde_json::from_reader::<_, Value>(r.take(64 * 1024)).ok());
        if response.as_ref().and_then(|c| c["mode"].as_str()) != Some(name) {
            return Err("Ядро не подтвердило смену маршрута.".into());
        }
        Ok(())
    }
    pub fn traffic(&self) -> Option<Traffic> {
        let response = self
            .get("connections")
            .send()
            .ok()?
            .error_for_status()
            .ok()?;
        let v: Value = serde_json::from_reader(response.take(8 * 1024 * 1024)).ok()?;
        Some(Traffic {
            upload: v["uploadTotal"].as_u64()?,
            download: v["downloadTotal"].as_u64()?,
            count: v["connections"]
                .as_array()
                .map(Vec::len)
                .unwrap_or_default(),
        })
    }
    /// Force the request through the selected outbound, even if a routing
    /// profile would send the test URL directly.
    pub fn delay(&self, url: &str) -> Result<u32> {
        let started = Instant::now();
        let response = self
            .probe
            .head(url)
            .send()
            .map_err(|_| "Проверочный адрес не ответил через выбранный сервер.")?;
        let response = if response.status().as_u16() == 405 {
            self.probe
                .get(url)
                .header("Range", "bytes=0-0")
                .send()
                .map_err(|_| "Не удалось проверить адрес через сервер.")?
        } else {
            response
        };
        if !response.status().is_success() {
            let status = response.status().as_u16();
            return Err(crate::Diagnostic::Formatted {
                ru: format!("Проверочный адрес вернул HTTP {status}."),
                en: format!("The test URL returned HTTP {status}."),
            });
        }
        Ok(started.elapsed().as_millis().clamp(1, u32::MAX as u128) as u32)
    }
}
/// Validate exactly the TUN config we would run, without starting an adapter,
/// changing routes, or asking Windows for elevation. Supports an empty library.
pub(crate) fn check_tun(
    files: &Cores,
    profile: Option<&Profile>,
    entry: Option<&Profile>,
    settings: &Settings,
    route: &Route,
) -> Result<String> {
    let settings = Settings {
        mode: Mode::Tun,
        ..settings.clone()
    };
    let placeholder;
    let profile = match profile {
        Some(p) => p,
        None => {
            // A reference endpoint, used only with 'check' and never dialled.
            placeholder = Profile::new(
                "TUN",
                serde_json::json!({"type":"socks","server":"192.0.2.1","server_port":1080}),
                None,
            )?;
            &placeholder
        }
    };
    let plan = config::compile(
        profile,
        entry,
        &settings,
        route,
        Some(Control {
            api_port: 49001,
            probe_port: 49002,
            xray_port: 49003,
            secret: &crate::new_id(),
        }),
    )?;
    Process::check(files, SING, &plan.sing)?;
    if let Some(x) = &plan.xray {
        Process::check(files, XRAY, x)?
    }
    let _local = reserve(settings.port)?;
    let language = settings.language;
    let access = if platform::elevated() {
        language.text(
            "Права администратора есть.",
            "Administrator privileges are available.",
        )
    } else {
        language.text(
            "Для запуска откройте Chuma Connect от имени администратора.",
            "Run Chuma Connect as administrator to start TUN.",
        )
    };
    Ok(match language {
        Language::Russian => format!(
            "Ядро приняло конфигурацию TUN. Порт {} свободен. {access} Сеть не изменялась.",
            settings.port
        ),
        Language::English => format!(
            "The core accepted the TUN configuration. Port {} is available. {access} Network settings are unchanged.",
            settings.port
        ),
    })
}

pub struct Session {
    lease: Option<platform::Lease>,
    sing: Process,
    xray: Option<Process>,
    pub monitor: Monitor,
    pub started: Instant,
    pub id: String,
    pub port: u16,
}
pub fn free_port() -> Result<u16> {
    reserve(0)?
        .local_addr()
        .map(|s| s.port())
        .map_err(|_| "Не удалось выделить локальный порт.".into())
}
/// Probe only a loopback bind. Never connect to or change the service that
/// already owns the preferred port. Persist the choice on the first save.
pub(crate) fn suggested_port(preferred: u16) -> u16 {
    (preferred..=preferred.saturating_add(9))
        .find(|&port| reserve(port).is_ok())
        .or_else(|| free_port().ok())
        .unwrap_or(preferred)
}
fn reserve(port: u16) -> Result<TcpListener> {
    TcpListener::bind(("127.0.0.1", port)).map_err(|_| crate::Diagnostic::Formatted {
        ru: format!("Порт {port} занят или недоступен. Выберите другой порт в настройках."),
        en: format!("Port {port} is busy or unavailable. Choose another port in Settings."),
    })
}
fn listening(port: u16) -> bool {
    TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(110),
    )
    .is_ok()
}
impl Session {
    pub fn start(
        files: &Cores,
        folder: &Path,
        p: &Profile,
        via: Option<&Profile>,
        s: &Settings,
        route: &Route,
    ) -> Result<Self> {
        if s.mode == Mode::Tun && !platform::elevated() {
            return Err(
                "Для TUN закройте Chuma Connect и запустите программу от имени администратора."
                    .into(),
            );
        }
        let local = reserve(s.port)?;
        let probe = reserve(0)?;
        let probe_port = probe
            .local_addr()
            .map_err(|_| "Не удалось выделить порт для проверки.")?
            .port();
        let api = reserve(0)?;
        let api_port = api
            .local_addr()
            .map_err(|_| "Не удалось выделить порт управления.")?
            .port();
        let other = reserve(0)?;
        let xray_port = other
            .local_addr()
            .map_err(|_| "Не удалось выделить порт Xray.")?
            .port();
        let secret = crate::new_id();
        let plan = config::compile(
            p,
            via,
            s,
            route,
            Some(Control {
                api_port,
                probe_port,
                secret: &secret,
                xray_port,
            }),
        )?;
        let monitor = Monitor::new(api_port, probe_port, secret, s.test_timeout)?;
        Process::check(files, SING, &plan.sing)?;
        let mut xray = if let Some(ob) = plan.xray {
            Process::check(files, XRAY, &ob)?;
            drop(other);
            let mut proc = Process::spawn(files, XRAY, &ob, false)?;
            let t = Instant::now();
            while !listening(xray_port) {
                if !proc.alive() || t.elapsed() > START_TIMEOUT {
                    return Err("Xray не открыл локальный порт.".into());
                }
                thread::sleep(Duration::from_millis(35))
            }
            Some(proc)
        } else {
            None
        };
        drop(local);
        drop(api);
        drop(probe);
        let mut sing = Process::spawn(files, SING, &plan.sing, false)?;
        let t = Instant::now();
        loop {
            if !sing.alive() || xray.as_mut().is_some_and(|p| !p.alive()) {
                return Err(if s.mode==Mode::Tun{"Ядро не смогло создать TUN. Проверьте права, драйвер и конфликты с другими VPN."}
                    else{"Ядро завершилось до запуска. Проверьте порт и конфигурацию сервера."}.into());
            }
            if monitor.ready() && listening(s.port) {
                break;
            }
            if t.elapsed() > START_TIMEOUT {
                return Err("Ядро не ответило при запуске.".into());
            }
            thread::sleep(Duration::from_millis(40))
        }
        let lease = if s.mode == Mode::System {
            Some(platform::Lease::acquire(folder, s.port)?)
        } else {
            None
        };
        Ok(Self {
            lease,
            sing,
            xray,
            monitor,
            started: Instant::now(),
            id: crate::new_id(),
            port: s.port,
        })
    }
    pub fn alive(&mut self) -> bool {
        self.sing.alive() && self.xray.as_mut().is_none_or(|p| p.alive())
    }
    pub fn stop(mut self) -> Result<()> {
        if let Some(lease) = &mut self.lease {
            lease.restore()?;
        }
        drop(self);
        Ok(())
    }
    pub fn measure(&self, url: &str) -> Result<u64> {
        let response = self
            .monitor
            .probe
            .get(url)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|_| "Тестовый файл недоступен.")?;
        let start = Instant::now();
        let amount = std::io::copy(&mut response.take(5 * 1024 * 1024), &mut std::io::sink())
            .map_err(|_| "Загрузка прервана.")?;
        if amount < 64 * 1024 {
            return Err("Для измерения нужен файл не менее 64 КБ.".into());
        }
        Ok((amount as f64 / start.elapsed().as_secs_f64().max(0.001)) as u64)
    }
}
