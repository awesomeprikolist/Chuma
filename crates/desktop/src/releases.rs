//! Public releases only. The WebView never picks a URL, installer path or key.
use crate::Result;
use chuma_engine::Engine;
use chuma_model::Live;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tauri::{AppHandle, State, ipc::Channel};
use tauri_plugin_updater::{Update, UpdaterExt};

const RELEASES: &str = "https://github.com/awesomeprikolist/Chuma/releases/download";

#[derive(Default)]
pub struct Releases {
    current: Mutex<Option<Update>>,
    installing: AtomicBool,
}

impl Releases {
    pub fn installing(&self) -> bool {
        self.installing.load(Ordering::Acquire)
    }
}

fn expected_asset(version: &str, url: &str) -> bool {
    version.len() <= 48
        && version.split('.').count() == 3
        && version
            .split('.')
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        && url == format!("{RELEASES}/v{version}/Chuma-Setup-x64.exe")
}

#[tauri::command]
pub async fn check_app_update(
    app: AppHandle,
    releases: State<'_, Releases>,
) -> Result<Option<String>> {
    if releases.installing() {
        return Err("Обновление уже загружается.".into());
    }
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(14))
        .restart_after_install(true)
        .build()
        .map_err(|_| "Не удалось подготовить проверку обновлений.")?;
    let candidate = updater
        .check()
        .await
        .map_err(|_| "Не удалось проверить обновления на GitHub. Повторите позже.")?;
    if let Some(release) = &candidate
        && !expected_asset(&release.version, release.download_url.as_str())
    {
        return Err("В релизе нет подходящего установщика Chuma Connect.".into());
    }
    let version = candidate.as_ref().map(|u| u.version.clone());
    *releases.current.lock().unwrap_or_else(|e| e.into_inner()) = candidate;
    Ok(version)
}

struct DownloadGuard<'a>(&'a AtomicBool);
impl Drop for DownloadGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn can_install(live: &Live, disconnect_server: Option<&str>) -> Result<()> {
    if live.busy()
        || (live.running()
            && (disconnect_server.is_none() || live.server.as_deref() != disconnect_server))
    {
        return Err("Подключение изменилось. Проверьте его состояние и повторите попытку.".into());
    }
    if live.test.is_some() || !live.updating.is_empty() {
        return Err("Дождитесь завершения проверок и обновления подписок.".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn install_app_update(
    version: String,
    disconnect_server: Option<String>,
    progress: Channel<u8>,
    service: State<'_, Engine>,
    releases: State<'_, Releases>,
) -> Result<()> {
    if releases.installing.swap(true, Ordering::AcqRel) {
        return Err("Обновление уже загружается.".into());
    }
    let _guard = DownloadGuard(&releases.installing);
    let confirmed = disconnect_server.as_deref();
    can_install(&service.live(), confirmed)?;
    let mut update = releases
        .current
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .filter(|update| {
            update.version == version && expected_asset(&version, update.download_url.as_str())
        })
        .ok_or("Сначала проверьте доступную версию Chuma Connect.")?;
    update.timeout = Some(Duration::from_secs(300));
    let mut done = 0u64;
    let mut last = 0;
    // Tauri verifies both the signed file and its signed version before returning it.
    let bytes = update
        .download(
            |size, total| {
                done = done.saturating_add(size as u64);
                if let Some(length) = total.filter(|n| *n > 0) {
                    let percent = (done.saturating_mul(100) / length).min(99) as u8;
                    if percent > last {
                        last = percent;
                        let _ = progress.send(percent);
                    }
                }
            },
            || {},
        )
        .await
        .map_err(
            |_| "Не удалось загрузить обновление или подтвердить его подпись. Установка отменена.",
        )?;
    // Keep the connection alive during the entire verified download, even
    // when the proxy is the only way for this user to reach GitHub.
    let live = service.live();
    can_install(&live, confirmed)?;
    if live.running()
        && let Some(server) = confirmed
    {
        let engine = service.inner().clone();
        let server = server.to_owned();
        tauri::async_runtime::spawn_blocking(move || engine.disconnect_for_update(&server))
            .await
            .ok()
            .and_then(std::result::Result::ok)
            .ok_or("Не удалось отключиться от сервера. Установка отменена.")?;
    }
    can_install(&service.live(), None)?;
    let _ = progress.send(100);
    update.install(bytes).map_err(|_| {
        "Не удалось запустить установщик. Проверьте права Windows и повторите попытку.".into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_requires_consent_for_the_same_active_server() {
        use chuma_model::Phase;
        let mut live = Live::default();
        assert!(can_install(&live, None).is_ok());
        live.phase = Phase::Starting;
        assert!(can_install(&live, None).is_err());
        live.phase = Phase::Verified;
        live.server = Some("selected".into());
        assert!(can_install(&live, None).is_err());
        assert!(can_install(&live, Some("previous")).is_err());
        assert!(can_install(&live, Some("selected")).is_ok());
        live.updating.push("source".into());
        assert!(can_install(&live, Some("selected")).is_err());
        live.updating.clear();
        live.phase = Phase::Stopping;
        assert!(can_install(&live, Some("selected")).is_err());
    }

    #[test]
    fn only_versioned_release_assets_are_accepted() {
        let v = "1.2.3";
        let url = format!("{RELEASES}/v{v}/Chuma-Setup-x64.exe");
        assert!(expected_asset(v, &url));
        for other in [
            &url.replace("https:", "http:"),
            &url.replace("github.com", "github.com.example.org"),
            &url.replace("Chuma/", "Other/"),
            &url.replace("v1.2.3", "v2.0.0"),
            &format!("{url}?override"),
        ] {
            assert!(!expected_asset(v, other));
        }
        assert!(!expected_asset("1.2.3-rc", &url));
        assert!(!expected_asset("1/2/3", &url));
    }
}

// Opt in only for release verification. No window is created and neither test
// invokes update.install(). The public test downloads the bytes just released.
#[cfg(all(test, feature = "release-check", windows))]
mod release_check {
    use super::*;
    use std::{fs, path::PathBuf};
    use tauri::test::{mock_builder, mock_context, noop_assets};
    use tauri_plugin_updater::Updater;

    fn workspace() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn updater(version: &str, host: Option<String>) -> Updater {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let mut ctx = mock_context(noop_assets());
        ctx.package_info_mut().version = version.parse().unwrap();
        ctx.config_mut()
            .plugins
            .0
            .insert("updater".into(), config["plugins"]["updater"].clone());
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(ctx)
            .unwrap();
        let mut builder = app.updater_builder().timeout(Duration::from_secs(120));
        if let Some(host) = host {
            builder = builder
                .endpoints(vec![host.parse().unwrap()])
                .unwrap()
                .no_proxy();
        }
        builder.build().unwrap()
    }

    #[test]
    fn verify_local_release() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let version = chuma_model::VERSION;
        let manifest =
            fs::read(workspace().join(format!(".tools/release/{version}/latest.json"))).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/latest.json", listener.local_addr().unwrap());
        let peer = std::thread::spawn(move || {
            let (mut client, _) = listener.accept().unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut request = [0; 4096];
            let n = client.read(&mut request).unwrap();
            assert!(request[..n].starts_with(b"GET /latest.json "));
            write!(client,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",manifest.len()).unwrap();
            client.write_all(&manifest).unwrap();
        });
        let app = updater("0.0.0", Some(endpoint));
        let mut package = tauri::async_runtime::block_on(app.check())
            .unwrap()
            .unwrap();
        peer.join().unwrap();
        assert_eq!(package.version, version);
        assert!(expected_asset(version, package.download_url.as_str()));
        let mut bytes = fs::read(workspace().join("dist/Chuma-Connect-Setup.exe")).unwrap();
        package.verify(&bytes).unwrap();
        bytes[0] ^= 1;
        assert!(package.verify(&bytes).is_err());
        bytes[0] ^= 1;
        package.version = "0.0.0".into();
        assert!(package.verify(&bytes).is_err());
    }

    #[test]
    #[ignore = "requires a published release"]
    fn verify_github_release() {
        let version = chuma_model::VERSION;
        let old = updater("0.0.0", None);
        let current = updater(version, None);
        tauri::async_runtime::block_on(async {
            let package = old
                .check()
                .await
                .unwrap()
                .expect("new release for an old app");
            assert_eq!(package.version, version);
            assert!(expected_asset(version, package.download_url.as_str()));
            let bytes = package.download(|_, _| {}, || {}).await.unwrap();
            assert!(bytes == fs::read(workspace().join("dist/Chuma-Connect-Setup.exe")).unwrap());
            assert!(current.check().await.unwrap().is_none(), "no update loop");
        });
    }
}
