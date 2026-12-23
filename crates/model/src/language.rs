//! Language is a presentation preference. It never changes network identifiers,
//! credentials, profile names or the JSON that is sent to a networking core.
use crate::Mode;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    Russian,
    English,
}

impl Language {
    pub const fn code(self) -> &'static str {
        self.text("ru", "en")
    }

    pub const fn text<'a>(self, ru: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Russian => ru,
            Self::English => en,
        }
    }

    pub fn mode(self, mode: Mode) -> &'static str {
        match mode {
            Mode::Local => self.text("Локальный прокси", "Local proxy"),
            Mode::System => self.text("Системный прокси", "System proxy"),
            Mode::Tun => "VPN · TUN",
        }
    }

    pub fn mode_hint(self, mode: Mode) -> &'static str {
        match mode {
            Mode::Local => self.text(
                "Только приложения, в которых указан адрес прокси Chuma Connect.",
                "Only apps configured to use the Chuma Connect proxy address."
            ),
            Mode::System => self.text(
                "Приложения, которые используют настройки прокси Windows.",
                "For apps that use the Windows proxy settings."
            ),
            Mode::Tun => self.text(
                "Трафик устройства через виртуальный адаптер. Нужны права администратора.",
                "Routes device traffic through a virtual adapter. Requires administrator privileges."
            ),
        }
    }

    pub fn server_count(self, n: usize) -> String {
        let word = match self {
            Self::English if n == 1 => "server",
            Self::English => "servers",
            Self::Russian => match (n % 100, n % 10) {
                (11..=14, _) => "серверов",
                (_, 1) => "сервер",
                (_, 2..=4) => "сервера",
                _ => "серверов",
            },
        };
        format!("{n} {word}")
    }

    pub fn bytes(self, n: u64) -> String {
        let units = match self {
            Self::Russian => ["Б", "КБ", "МБ", "ГБ", "ТБ", "ПБ", "ЭБ"],
            Self::English => ["B", "KB", "MB", "GB", "TB", "PB", "EB"],
        };
        let mut value = n as f64;
        let mut unit = 0;
        while value >= 1024. && unit < units.len() - 1 {
            unit += 1;
            value /= 1024.;
        }
        if unit == 0 || value >= 100. {
            format!("{value:.0} {}", units[unit])
        } else {
            let result = format!("{value:.1} {}", units[unit]);
            match self {
                Self::Russian => result.replace('.', ","),
                Self::English => result,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Route, Settings};
    #[test]
    fn old_settings_keep_their_language_and_network_configuration() {
        let settings: Settings = serde_json::from_str(r#"{"port":7091,"mode":"Tun"}"#).unwrap();
        assert_eq!(settings.language, Language::Russian);
        assert_eq!(settings.port, 7091);
        assert_eq!(settings.mode, Mode::Tun);
        let english = Settings {
            language: Language::English,
            ..settings
        };
        assert_eq!(
            serde_json::from_str::<Settings>(&serde_json::to_string(&english).unwrap()).unwrap(),
            english
        );
    }

    #[test]
    fn language_changes_only_the_display_of_built_in_names() {
        let en = Language::English;
        assert_eq!(en.code(), "en");
        assert_eq!(en.mode(Mode::System), "System proxy");
        assert_eq!(en.server_count(0), "0 servers");
        assert_eq!(en.server_count(1), "1 server");
        assert_eq!(en.server_count(21), "21 servers");
        assert_eq!(en.bytes(0), "0 B");
        assert_eq!(en.bytes(1536), "1.5 KB");
        assert_eq!(en.bytes(1024 * 1024), "1.0 MB");
        let mut route = Route::default();
        assert_eq!(route.display_name(en), "Default");
        assert_eq!(route.name, "Основной");
        route.id = "custom".into();
        assert_eq!(route.display_name(en), "Основной");
    }
}
