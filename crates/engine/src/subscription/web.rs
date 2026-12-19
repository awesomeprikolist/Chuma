//! Some subscription links serve a short HTML hand-off before the actual file.
//! Render only the provider's own first-party page with the installed Windows
//! runtime. No Tauri bridge, script injection, account cookies or desktop UI.
use super::{DEFAULT_AGENT, Download, MAX_INPUT, Result, Url, download};
use reqwest::header::{HeaderMap, HeaderValue};
use std::{
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};
use webview2_com::{
    BasicAuthenticationRequestedEventHandler, ClientCertificateRequestedEventHandler,
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DownloadStartingEventHandler,
    LaunchingExternalUriSchemeEventHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, WebResourceRequestedEventHandler,
    WebResourceResponseReceivedEventHandler, WebResourceResponseViewGetContentCompletedHandler,
    take_pwstr,
};
use windows::{
    Win32::{
        Foundation::{E_ABORT, E_FAIL},
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, IStream},
        UI::WindowsAndMessaging::{
            DispatchMessageW, HWND_MESSAGE, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx,
            PM_REMOVE, PeekMessageW, QS_ALLINPUT, TranslateMessage, WM_QUIT,
        },
    },
    core::{Error, HSTRING, Interface, PCWSTR, PWSTR, Result as WinResult, w},
};

const FAILED: &str = "StealthSurf пока не вернул конфигурацию. Повторите позже или вставьте прямую ссылку vless:// из карточки конфига.";
const BLOCKED: &str =
    "Сервис предложил переход на другой адрес. Ссылка не передавалась на другие сайты.";
const LARGE: &str = "Размер подписки превышает 8 МБ.";
const HOST: &str = "connect.stealthsurf.io";

fn is_provider(u: &Url) -> bool {
    u.scheme() == "https"
        && u.host_str() == Some(HOST)
        && u.port().is_none()
        && u.username().is_empty()
        && u.password().is_none()
}

pub(super) fn supported(u: &Url) -> bool {
    is_provider(u)
        && u.query().is_none()
        && u.fragment().is_none()
        && u.path().strip_prefix("/to/").is_some_and(|id| {
            (8..=128).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        })
}

pub(super) fn load(url: Url, agent: &str, proxy: Option<u16>) -> Result<Download> {
    if !supported(&url) && !(cfg!(test) && url.host_str() == Some("127.0.0.1")) {
        return Err(BLOCKED.into());
    }
    let agent = if agent.is_empty() {
        DEFAULT_AGENT
    } else {
        agent
    }
    .to_owned();
    std::thread::Builder::new()
        .name("subscription".into())
        .spawn(move || {
            // COM objects never leave this thread, even when the caller uses async I/O.
            let _apartment = Apartment::new().map_err(|_| FAILED)?;
            let dir = tempfile::Builder::new()
                .prefix("chuma-web-")
                .tempdir()
                .map_err(|_| FAILED)?;
            let deadline = Instant::now() + Duration::from_secs(18);
            let controller =
                controller(&dir.path().to_string_lossy(), proxy, deadline, url.origin())
                    .map_err(|_| FAILED)?;
            let result = read_page(&controller, url, &agent, deadline);
            // SAFETY: the controller is alive and on its owning apartment thread.
            unsafe {
                let _ = controller.Close();
            }
            drop(controller);
            result
        })
        .map_err(|_| FAILED)?
        .join()
        .map_err(|_| FAILED)?
}

struct Apartment;
impl Apartment {
    fn new() -> WinResult<Self> {
        // SAFETY: fresh dedicated thread with no existing COM apartment.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: each successful CoInitializeEx is matched on this thread.
        unsafe { CoUninitialize() };
    }
}

// Bounded message pump for WebView2 completion callbacks. All callbacks run
// on this thread, and the same deadline covers startup and network activity.
fn wait<T>(rx: &Receiver<T>, deadline: Instant) -> WinResult<T> {
    loop {
        match rx.try_recv() {
            Ok(value) => return Ok(value),
            Err(mpsc::TryRecvError::Disconnected) => return Err(E_FAIL.into()),
            Err(mpsc::TryRecvError::Empty) => (),
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(E_ABORT.into());
        }
        let mut msg = MSG::default();
        // SAFETY: msg is a valid local MSG and no handles are borrowed.
        unsafe {
            if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Err(E_ABORT.into());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            } else {
                MsgWaitForMultipleObjectsEx(
                    None,
                    left.as_millis().min(250) as u32,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
            }
        }
    }
}

fn controller(
    folder: &str,
    proxy: Option<u16>,
    deadline: Instant,
    site: url::Origin,
) -> WinResult<ICoreWebView2Controller> {
    let (tx, rx) = mpsc::channel();
    let options = CoreWebView2EnvironmentOptions::default();
    let network = proxy.map_or_else(
        || "--no-proxy-server".to_string(),
        |port| format!("--proxy-server=http://127.0.0.1:{port}"),
    );
    // SAFETY: the environment, private controller, callbacks and their owned
    // arguments are created and released on the same STA with a message pump.
    unsafe {
        options.set_additional_browser_arguments(format!(
            "--disable-background-networking --disable-sync --no-first-run {network}"
        ));
        options.set_are_browser_extensions_enabled(false);
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(folder),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |status, env| {
                let _ = tx.send(status.and_then(|_| env.ok_or(Error::from(E_FAIL))));
                Ok(())
            })),
        )?;
        let env = wait(&rx, deadline)??.cast::<ICoreWebView2Environment10>()?;
        let private = env.CreateCoreWebView2ControllerOptions()?;
        private.SetIsInPrivateModeEnabled(true)?;
        let (tx, rx) = mpsc::channel();
        env.CreateCoreWebView2ControllerWithOptions(
            HWND_MESSAGE,
            &private,
            &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                move |status, controller| {
                    let _ = tx.send(status.and_then(|_| controller.ok_or(Error::from(E_FAIL))));
                    Ok(())
                },
            )),
        )?;
        let controller = wait(&rx, deadline)??;
        controller.SetIsVisible(false)?;
        let view = controller.CoreWebView2()?;
        restrict(&view, &env, site)?;
        Ok(controller)
    }
}

fn allowed(raw: &str, target: &url::Origin) -> bool {
    Url::parse(raw)
        .is_ok_and(|u| &u.origin() == target && u.username().is_empty() && u.password().is_none())
}

fn restrict(
    view: &ICoreWebView2,
    env: &ICoreWebView2Environment10,
    site: url::Origin,
) -> WinResult<()> {
    let mut event = 0;
    // SAFETY: all event arguments and objects are valid in this STA for the
    // duration of each callback. No application capabilities are registered.
    unsafe {
        let settings = view.Settings()?;
        settings.SetIsWebMessageEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        let forms = settings.cast::<ICoreWebView2Settings4>()?;
        forms.SetIsPasswordAutosaveEnabled(false)?;
        forms.SetIsGeneralAutofillEnabled(false)?;
        view.cast::<ICoreWebView2_8>()?.SetIsMuted(true)?;
        view.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                }
                Ok(())
            })),
            &mut event,
        )?;
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut event,
        )?;
        view.add_FrameNavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut event,
        )?;
        view.cast::<ICoreWebView2_18>()?
            .add_LaunchingExternalUriScheme(
                &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetCancel(true)?;
                    }
                    Ok(())
                })),
                &mut event,
            )?;
        view.cast::<ICoreWebView2_10>()?
            .add_BasicAuthenticationRequested(
                &BasicAuthenticationRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetCancel(true)?;
                    }
                    Ok(())
                })),
                &mut event,
            )?;
        view.cast::<ICoreWebView2_5>()?
            .add_ClientCertificateRequested(
                &ClientCertificateRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetCancel(true)?;
                        args.SetHandled(true)?;
                    }
                    Ok(())
                })),
                &mut event,
            )?;
        view.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetCancel(true)?;
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut event,
        )?;
        let denied =
            env.CreateWebResourceResponse(None, 403, w!("Denied"), w!("Content-Length: 0\r\n"))?;
        view.cast::<ICoreWebView2_22>()?
            .AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?;
        view.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let request = args.Request()?;
                    let mut raw = PWSTR::null();
                    request.Uri(&mut raw)?;
                    let url = take_pwstr(raw);
                    let mut verb = PWSTR::null();
                    request.Method(&mut verb)?;
                    let method = take_pwstr(verb);
                    if method != "GET" || !allowed(&url, &site) {
                        args.SetResponse(&denied)?;
                    }
                }
                Ok(())
            })),
            &mut event,
        )?;
    }
    Ok(())
}

fn read_page(
    controller: &ICoreWebView2Controller,
    url: Url,
    agent: &str,
    deadline: Instant,
) -> Result<Download> {
    let (tx, rx) = mpsc::channel();
    // SAFETY: this controller is live on the current apartment thread.
    let view = unsafe { controller.CoreWebView2() }.map_err(|_| FAILED)?;
    listen(&view, &url, agent, tx).map_err(|_| FAILED)?;
    wait(&rx, deadline).map_err(|_| FAILED)?
}

fn response_headers(headers: &ICoreWebView2HttpResponseHeaders) -> HeaderMap {
    let mut out = HeaderMap::new();
    for key in [
        "content-length",
        "profile-title",
        "profile-update-interval",
        "x-profile-update-interval",
        "subscription-userinfo",
    ] {
        let mut raw = PWSTR::null();
        // SAFETY: take_pwstr consumes the COM allocation exactly once.
        if unsafe { headers.GetHeader(&HSTRING::from(key), &mut raw) }.is_ok()
            && let Ok(v) = HeaderValue::from_str(&take_pwstr(raw))
        {
            out.insert(key, v);
        }
    }
    out
}

fn read_body(stream: IStream, headers: &HeaderMap) -> Result<Download> {
    let mut body = Vec::new();
    let mut chunk = [0_u8; 16 * 1024];
    loop {
        let mut n = 0;
        // SAFETY: the count is limited to the exact capacity of chunk.
        unsafe { stream.Read(chunk.as_mut_ptr().cast(), chunk.len() as u32, Some(&mut n)) }
            .ok()
            .map_err(|_| FAILED)?;
        if n == 0 {
            break;
        }
        if body.len() + n as usize > MAX_INPUT {
            return Err(LARGE.into());
        }
        body.extend_from_slice(&chunk[..n as usize]);
    }
    if body.is_empty() {
        return Err(FAILED.into());
    }
    download(headers, body)
}

fn listen(
    view: &ICoreWebView2,
    url: &Url,
    agent: &str,
    out: Sender<Result<Download>>,
) -> WinResult<()> {
    let mut token = 0;
    let cancel = out.clone();
    let path = url.path().to_string();
    let target = url.origin();
    let expected = target.clone();
    let mut hops = 0;
    // SAFETY: event callbacks run synchronously on the controller's STA and
    // only send owned data, never COM objects or borrowed pointers.
    unsafe {
        view.Settings()?
            .cast::<ICoreWebView2Settings2>()?
            .SetUserAgent(&HSTRING::from(agent))?;
        view.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut raw = PWSTR::null();
                    args.Uri(&mut raw)?;
                    let dest = take_pwstr(raw);
                    hops += 1;
                    if !allowed(&dest, &target) || hops > 6 {
                        args.SetCancel(true)?;
                        let _ =
                            cancel.send(Err(if hops > 6 { FAILED } else { BLOCKED }.to_owned()));
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.cast::<ICoreWebView2_2>()?
            .add_WebResourceResponseReceived(
                &WebResourceResponseReceivedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut raw = PWSTR::null();
                    args.Request()?.Uri(&mut raw)?;
                    let Ok(u) = Url::parse(&take_pwstr(raw)) else {
                        return Ok(());
                    };
                    if u.origin() != expected || u.path() != path {
                        return Ok(());
                    }
                    let response = args.Response()?;
                    let mut status = 0;
                    response.StatusCode(&mut status)?;
                    if (300..400).contains(&status) {
                        return Ok(());
                    }
                    if !(200..300).contains(&status) {
                        let _ = out.send(Err(format!("Сервер подписки вернул HTTP {status}.")));
                        return Ok(());
                    }
                    let headers = response_headers(&response.Headers()?);
                    // The provider can mark both the intermediate document and
                    // the final list of links as text/html. Inspect the bytes.
                    if headers
                        .get("content-length")
                        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
                        .is_some_and(|n| n > MAX_INPUT as u64)
                    {
                        let _ = out.send(Err(LARGE.to_owned()));
                        return Ok(());
                    }
                    let result = out.clone();
                    response.GetContent(
                        &WebResourceResponseViewGetContentCompletedHandler::create(Box::new(
                            move |status, stream| {
                                let body = status
                                    .ok()
                                    .and(stream)
                                    .ok_or_else(|| FAILED.to_string())
                                    .and_then(|s| read_body(s, &headers));
                                if matches!(&body,Ok(data) if super::is_page(&data.body)) {
                                    return Ok(());
                                }
                                let _ = result.send(body);
                                Ok(())
                            },
                        )),
                    )?;
                    Ok(())
                })),
                &mut token,
            )?;
        view.Navigate(&HSTRING::from(url.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    #[test]
    fn only_explicit_https_links_use_the_embedded_reader() {
        for url in [
            "http://connect.stealthsurf.io/to/abcdef1234",
            "https://connect.stealthsurf.io:9443/to/abcdef1234",
            "https://connect.stealthsurf.io.evil.example/to/abcdef1234",
            "https://user@example.com/to/abcdef1234",
            "https://connect.stealthsurf.io/to/abcdef1234?key=example",
            "https://connect.stealthsurf.io/to/abcdef1234/next",
            "https://connect.stealthsurf.io/other/abcdef1234",
        ] {
            assert!(!supported(&Url::parse(url).unwrap()));
        }
        assert!(supported(
            &Url::parse("https://connect.stealthsurf.io/to/abcdef1234").unwrap()
        ));
    }

    #[test]
    #[ignore = "Uses WebView2 with two loopback-only test servers"]
    fn read_in_memory_and_reject_external_requests() {
        let local = TcpListener::bind("127.0.0.1:0").unwrap();
        let other = TcpListener::bind("127.0.0.1:0").unwrap();
        local.set_nonblocking(true).unwrap();
        other.set_nonblocking(true).unwrap();
        let url = Url::parse(&format!(
            "http://{}/to/abcdef1234",
            local.local_addr().unwrap()
        ))
        .unwrap();
        let external = other.local_addr().unwrap();
        let server = thread::spawn(move || {
            let stop = Instant::now() + Duration::from_secs(20);
            let mut steps = 0;
            while Instant::now() < stop {
                let Ok((mut client, _)) = local.accept() else {
                    thread::sleep(Duration::from_millis(15));
                    continue;
                };
                client
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut buf = [0; 8192];
                let Ok(n) = client.read(&mut buf) else {
                    continue;
                };
                let request = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
                let (mime, body) = if request.starts_with("get /to/abcdef1234 ") {
                    steps += 1;
                    (
                        "text/html",
                        format!(
                            "<html><body><img src='http://{external}/hidden'><script>setTimeout(()=>location.assign('?result'),210)</script></body></html>"
                        ),
                    )
                } else if request.starts_with("get /to/abcdef1234?result ") {
                    steps += 1;
                    ("text/html","vless://00000000-0000-4000-8000-000000000022@vpn.example.org:443?security=tls#Test".into())
                } else {
                    ("text/plain", String::new())
                };
                let _ = write!(
                    client,
                    "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nProfile-Title: Demo\r\nSubscription-Userinfo: total=900\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                if steps == 2 {
                    break;
                }
            }
            steps
        });
        let file = load(url, "", None).unwrap();
        assert_eq!(server.join().unwrap(), 2);
        assert!(other.accept().is_err());
        assert_eq!(file.name.as_deref(), Some("Demo"));
        assert_eq!(file.usage.unwrap().total, Some(900));
        assert_eq!(crate::import::parse(&file.body).unwrap().profiles.len(), 1);
    }
}
