//! Local, user-controlled VPN and proxy client engine. No listener for commands.
mod diagnostic;
pub use diagnostic::Diagnostic;
pub mod import;

pub type Result<T> = std::result::Result<T, Diagnostic>;
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn clean(value: &str, max: usize) -> String {
    value
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(max)
        .collect()
}
pub fn label(value: &str) -> Result<String> {
    let name = clean(value, 120);
    if name.is_empty() {
        return Err("Укажите название.".into());
    }
    Ok(name)
}
pub mod book;
pub mod config;
pub mod platform;
pub mod qr;
pub mod runtime;
pub mod service;
pub mod subscription;
pub mod vault;
pub use service::Engine;
