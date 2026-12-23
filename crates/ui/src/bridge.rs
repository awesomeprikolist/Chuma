use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch,js_name=chumaInvoke)]
    async fn exchange(payload: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch,js_name=chumaCheckUpdate)]
    async fn check_app_update() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch,js_name=chumaInstallUpdate)]
    async fn install_app_update(
        version: &str,
        disconnect_server: Option<String>,
        progress: &js_sys::Function,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch,js_name=chumaClipboard)]
    async fn read_clipboard() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch,js_name=chumaBackup)]
    async fn save_backup(encoded: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch,js_name=chumaRouteApps)]
    async fn route_apps(browse: bool) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name=chumaWindow)]
    pub fn window_command(operation: &str);
}

pub async fn check_update() -> Result<Option<String>, String> {
    check_app_update()
        .await
        .map(|v| v.as_string())
        .map_err(|e| {
            e.as_string()
                .unwrap_or_else(|| "Ошибка проверки обновлений.".into())
        })
}
pub async fn install_update(
    version: &str,
    disconnect_server: Option<String>,
    progress: yew::Callback<u8>,
) -> Result<(), String> {
    let cb = Closure::<dyn FnMut(u8)>::new(move |n| progress.emit(n));
    let result = install_app_update(version, disconnect_server, cb.as_ref().unchecked_ref()).await;
    drop(cb);
    result.map(|_| ()).map_err(|e| {
        e.as_string()
            .unwrap_or_else(|| "Ошибка установки обновления.".into())
    })
}

pub async fn call(request: Request) -> Result<Reply, String> {
    let json = serde_json::to_string(&request).map_err(|_| "Ошибка операции.")?;
    let result = exchange(&json).await.map_err(|e| {
        e.as_string()
            .unwrap_or_else(|| "Нет связи с приложением Chuma Connect.".into())
    })?;
    serde_json::from_str(&result.as_string().ok_or("Нет ответа от приложения.")?)
        .map_err(|_| "Ошибка чтения данных Chuma Connect.".into())
}
pub async fn applications(browse: bool) -> Result<Vec<RouteApp>, String> {
    let response = route_apps(browse).await.map_err(|error| {
        error
            .as_string()
            .unwrap_or_else(|| "Не удалось получить список приложений.".into())
    })?;
    js_sys::JSON::stringify(&response)
        .ok()
        .and_then(|s| s.as_string())
        .and_then(|s| serde_json::from_str(&s).ok())
        .ok_or_else(|| "Не удалось получить список приложений.".into())
}
pub async fn save(encoded: String) -> Result<String, String> {
    let saved = save_backup(&encoded).await.map_err(|e| {
        e.as_string()
            .unwrap_or_else(|| "Не удалось сохранить копию.".into())
    })?;
    Ok(if saved.as_bool() == Some(true) {
        "Копия сохранена.".into()
    } else {
        String::new()
    })
}
pub async fn copy(text: String) -> Result<String, String> {
    let clipboard = win().navigator().clipboard();
    JsFuture::from(clipboard.write_text(&text))
        .await
        .map_err(|_| "Не удалось скопировать. Выделите текст и нажмите Ctrl+C.")?;
    Ok("Скопировано в буфер обмена.".into())
}
pub async fn paste() -> Result<String, String> {
    let value = read_clipboard().await.map_err(|e| {
        e.as_string()
            .unwrap_or_else(|| "Не удалось прочитать буфер. Нажмите Ctrl+V в поле импорта.".into())
    })?;
    value
        .as_string()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "В буфере обмена нет текста.".into())
}

pub async fn file(file: web_sys::File, backup: bool) -> Result<String, String> {
    let image = file.type_().starts_with("image/")
        || matches!(
            file.name().to_ascii_lowercase().rsplit('.').next(),
            Some("jpg" | "jpeg" | "png" | "webp")
        );
    let max = if backup {
        MAX_BACKUP
    } else if image {
        MAX_IMAGE
    } else {
        MAX_INPUT
    };
    if file.size() as usize > max {
        return Err("Файл слишком большой.".into());
    }
    let buffer = JsFuture::from(file.array_buffer())
        .await
        .map_err(|_| "Не удалось прочитать файл.")?;
    let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
    if backup {
        return Ok(STANDARD.encode(bytes));
    }
    if image {
        let Reply::Text(text) = call(Request::DecodeQr {
            encoded: STANDARD.encode(bytes),
        })
        .await?
        else {
            return Err("Ошибка распознавания QR-кода.".into());
        };
        Ok(text)
    } else {
        String::from_utf8(bytes).map_err(|_| "Файл должен быть сохранён в UTF-8.".into())
    }
}
