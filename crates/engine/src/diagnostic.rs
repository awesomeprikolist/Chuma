//! Internal errors and events stay renderable in either language, including
//! messages created before a language switch, on a worker, or in a saved group.
//! Only known diagnostics enter this catalog. Never translate arbitrary profile
//! data, URLs, credentials or user-provided names.
use chuma_model::Language;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Diagnostic {
    // Older backups store the last subscription error as a string.
    Text(String),
    Formatted { ru: String, en: String },
}

impl Default for Diagnostic {
    fn default() -> Self {
        Self::Text(String::new())
    }
}

impl Diagnostic {
    pub fn format(f: impl Fn(Language) -> String) -> Self {
        Self::Formatted {
            ru: f(Language::Russian),
            en: f(Language::English),
        }
    }

    pub fn translated(&self, language: Language) -> &str {
        match self {
            Self::Text(text) => translate(language, text),
            Self::Formatted { ru, en } => language.text(ru, en),
        }
    }

    pub fn json(line: usize, column: usize) -> Self {
        Self::Formatted {
            ru: format!("Ошибка JSON в строке {line}, столбец {column}."),
            en: format!("JSON error on line {line}, column {column}."),
        }
    }

    pub fn http(status: u16) -> Self {
        Self::Formatted {
            ru: format!("Сервер подписки вернул HTTP {status}."),
            en: format!("The subscription server returned HTTP {status}."),
        }
    }
}

impl From<String> for Diagnostic {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}
impl From<&str> for Diagnostic {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}
impl From<&String> for Diagnostic {
    fn from(value: &String) -> Self {
        Self::from(value.as_str())
    }
}
impl From<&Diagnostic> for Diagnostic {
    fn from(value: &Diagnostic) -> Self {
        value.clone()
    }
}
impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.translated(Language::Russian))
    }
}
impl std::error::Error for Diagnostic {}

// Exact matches only. User content is passed separately as format arguments.
pub(crate) fn translate(language: Language, text: &str) -> &str {
    if language == Language::Russian {
        return text;
    }
    match text {
        // book.rs
        "Сервер используется как первый узел цепочки. Выберите другой узел или отключите цепочку в настройках подключения." => {
            "This server is the first hop in a chain. Choose another first hop or turn off chaining in Connection settings."
        }
        "Не удалось прочитать профили Chuma Connect. Файл оставлен без изменений." => {
            "Couldn’t read Chuma Connect profiles. The file is unchanged."
        }
        "Версия хранилища не поддерживается." => {
            "This storage version is unsupported."
        }
        "Некорректная запись подписки." => "Invalid subscription entry.",
        "Повторяющийся идентификатор профиля." => {
            "Duplicate profile ID."
        }
        "Группа не найдена." => "Group not found.",
        "Сервер не найден." => "Server not found.",
        "Не выбран профиль маршрутизации." => {
            "Select a routing profile."
        }
        "Эта подписка уже добавлена. Обновите её в разделе «Источники»." => {
            "This subscription is already in Sources. Refresh it there."
        }
        "Сначала создайте локальную копию сервера из подписки." => {
            "Make a local copy of this subscription server first."
        }
        "Конфигурация превышает 512 КБ." => {
            "The configuration exceeds 512 KB."
        }
        "Мои серверы" => "My servers",
        "Выберите существующий сервер." => "Select an existing server.",
        // config.rs
        "Порт прокси должен быть в диапазоне 1024–65535." => {
            "The proxy port must be between 1024 and 65535."
        }
        "MTU должен быть в диапазоне 1280–9000." => {
            "MTU must be between 1280 and 9000."
        }
        "Для собственного DNS нужен IP-адрес." => {
            "Enter an IP address for the custom DNS server."
        }
        "Время ожидания должно быть от 1 до 60 секунд." => {
            "Choose a timeout between 1 and 60 seconds."
        }
        "Выберите от 1 до 32 одновременных проверок." => {
            "Choose between 1 and 32 concurrent tests."
        }
        "Укажите полный URL для проверки." => "Enter the full test URL.",
        "Адрес проверки должен начинаться с http:// или https:// и не содержать логин и пароль." => {
            "The test URL must start with http:// or https:// and must not contain credentials."
        }
        "Выберите один из профилей маршрутизации. Допустимо до 32 профилей." => {
            "Select a routing profile. You can have up to 32 profiles."
        }
        "Идентификаторы маршрутов должны быть уникальны." => {
            "Routing profile IDs must be unique."
        }
        "Выберите прокси или прямое соединение для остальных адресов." => {
            "Choose Proxy or Direct for unmatched traffic."
        }
        "В каждом режиме доступно до 512 правил." => {
            "Each mode supports up to 512 rules."
        }
        "через прокси" => "via proxy",
        "напрямую" => "direct",
        "Введите от 1 до 2048 значений." => "Enter between 1 and 2,048 values.",
        "Укажите домен без протокола и пути." => {
            "Enter a domain without a protocol or path."
        }
        "Некорректный домен." => "Invalid domain.",
        "Укажите IP или подсеть, например 10.0.0.0/8." => {
            "Enter an IP address or subnet, such as 10.0.0.0/8."
        }
        "Допустимы tcp и udp." => "Use TCP or UDP.",
        "Недопустимый порт." => "Invalid port.",
        "Начальный порт больше конечного." => {
            "The first port exceeds the last port."
        }
        "Профиль отключает проверку сертификата. Исправьте его параметры TLS или явно разрешите это в настройках." => {
            "This profile disables certificate verification. Check its TLS settings or explicitly allow unverified profiles in Settings."
        }
        "Внешний сервер не может указывать на локальный порт Chuma Connect." => {
            "A remote server cannot point to Chuma Connect’s local port."
        }
        "Неверное действие по умолчанию." => "Invalid default action.",
        "Для запуска Xray нужны оба ядра. Экспортируйте сам профиль." => {
            "Xray requires both cores. Export the server profile instead."
        }
        "Нужен локальный порт Xray." => "Enter a local port for Xray.",
        "Для цепочки нужны два разных сервера." => {
            "Select two different servers for the chain."
        }
        "Цепочки пока доступны только между профилями sing-box." => {
            "Chaining is currently available only for sing-box profiles."
        }
        "Список условий превышает 64 КБ." => {
            "The list of conditions exceeds 64 KB."
        }
        "Для приложения укажите имя исполняемого файла." => {
            "Enter the app’s executable file name."
        }
        "Для маски *.example.org выберите «Домен и поддомены»." => {
            "Choose “Domain and subdomains” for patterns like *.example.org."
        }
        "Проверьте домен или ссылку." => "Check the domain or URL.",
        "Укажите домен или ссылку HTTP(S) без данных входа." => {
            "Enter a domain or an HTTP(S) URL without credentials."
        }
        "Для IP-адреса выберите «IP или подсеть»." => {
            "Choose “IP or subnet” for an IP address."
        }
        // import/advanced.rs
        "Проверьте IP-адрес интерфейса и длину префикса." => {
            "Check the interface IP address and prefix length."
        }
        "В полях J и S AmneziaWG нужны целые неотрицательные значения." => {
            "The J and S fields in AmneziaWG require nonnegative integers."
        }
        "Укажите порт Mieru." => "Enter a Mieru port.",
        "Проверьте список портов и протоколов Mieru." => {
            "Check the Mieru ports and protocols."
        }
        "В Mieru используются TCP или UDP." => "Mieru uses TCP or UDP.",
        "Проверьте порт Mieru." => "Check the Mieru port.",
        "Укажите порты Mieru отдельными параметрами port." => {
            "Specify each Mieru port in a separate port parameter."
        }
        "Заголовки MASQUE должны быть в JSON." => {
            "MASQUE headers must be in JSON format."
        }
        "Для заголовков MASQUE нужен объект." => {
            "MASQUE headers must be a JSON object."
        }
        // import/formats.rs
        "Слишком много уровней JSON." => "Too many levels of JSON nesting.",
        "Из конфигурации будут взяты только серверы. Входы, DNS и маршруты задаются в Chuma Connect." => {
            "Only servers will be imported. Configure inbounds, DNS and routes in Chuma Connect."
        }
        "У записи Clash нет порта." => "The Clash entry has no port.",
        "Плагин Shadowsocks из Clash не поддерживается." => {
            "This Shadowsocks plugin from Clash is unsupported."
        }
        "Для WireGuard нельзя запускать внешние скрипты." => {
            "WireGuard cannot run external scripts."
        }
        "Неверный Endpoint WireGuard." => "Invalid WireGuard endpoint.",
        "В WireGuard нет поля Address." => {
            "The WireGuard profile is missing the Address field."
        }
        "Профиль OpenVPN содержит неподдерживаемый блок." => {
            "The OpenVPN profile contains an unsupported block."
        }
        "Порт OpenVPN должен быть числом." => {
            "The OpenVPN port must be a number."
        }
        "Поддерживаются только устройства OpenVPN TUN." => {
            "Only OpenVPN TUN devices are supported."
        }
        "Неверный отпечаток SHA-256 в OpenVPN." => {
            "Invalid OpenVPN SHA-256 fingerprint."
        }
        "OpenVPN требует встроенные ключи и сертификаты без скриптов и внешних файлов." => {
            "OpenVPN requires embedded keys and certificates without scripts or external files."
        }
        "Незакрытый блок OpenVPN." => "Unclosed OpenVPN block.",
        "Укажите встроенный блок <ca> или peer-fingerprint в OpenVPN." => {
            "Include a <ca> block or peer-fingerprint in the OpenVPN configuration."
        }
        "Вставьте логин и пароль внутрь блока <auth-user-pass>." => {
            "Enter the username and password inside the <auth-user-pass> block."
        }
        // import/links.rs
        "Диапазон должен содержать порты от 1 до 65535 в возрастающем порядке." => {
            "Enter ports from 1 to 65535 in ascending order."
        }
        "Неверный адрес Hysteria." => "Invalid Hysteria address.",
        "Параметр TLS не поддерживается." => "Unsupported TLS parameter.",
        "Неизвестный транспорт сервера." => "Unknown server transport.",
        "Пропущена строка без протокола." => {
            "Skipped a line without a protocol."
        }
        "Неверная ссылка SOCKS." => "Invalid SOCKS link.",
        "Неизвестная схема ссылки." => "Unknown link scheme.",
        "Не удалось разобрать адрес сервера." => {
            "Couldn’t parse the server address."
        }
        "Неверная версия Snell." => "Invalid Snell version.",
        "Неверное поле reserved." => "Invalid reserved field.",
        "Для WireGuard укажите внутренний IP-адрес." => {
            "Enter an internal IP address for WireGuard."
        }
        "Неверный VMess JSON." => "Invalid VMess JSON.",
        "Некорректный порт VMess." => "Invalid VMess port.",
        "В Shadowsocks нет адреса сервера." => {
            "The Shadowsocks server address is missing."
        }
        "Нужны шифр и пароль Shadowsocks." => {
            "Enter the Shadowsocks cipher and password."
        }
        "Неверный адрес Shadowsocks." => "Invalid Shadowsocks address.",
        "Нужен порт Shadowsocks." => "Enter a Shadowsocks port.",
        // import/mod.rs
        "Не удалось прочитать Base64." => "Couldn’t decode Base64.",
        "Не указан адрес сервера." => "The server address is missing.",
        "Размер подписки превышает 8 МБ." => {
            "The subscription exceeds 8 MB."
        }
        "Нет данных для импорта." => "Nothing to import.",
        "В источнике нет поддерживаемых серверов." => {
            "This source contains no supported servers."
        }
        "Часть профилей отключает проверку сертификатов. Запуск таких профилей по умолчанию запрещён." => {
            "Some profiles disable certificate verification. Chuma Connect blocks these profiles by default."
        }
        "Слишком много вложенных форматов." => {
            "Too many nested formats."
        }
        "Вместо конфигурации получен HTML. Вставьте прямую ссылку vless:// или выберите файл конфигурации." => {
            "Received HTML instead of a configuration. Paste a direct vless:// link or choose a configuration file."
        }
        "Неверный формат Clash YAML." => "Invalid Clash YAML.",
        "Используйте ссылку, список серверов, Base64, JSON, Clash YAML, .ovpn или .conf." => {
            "Use a link, a server list, Base64, JSON, Clash YAML, an .ovpn file or a .conf file."
        }
        "Один профиль превышает 512 КБ." => "A profile exceeds 512 KB.",
        // import/validate.rs
        "Нужен адрес HTTPS для OpenConnect." => "Enter an HTTPS URL for OpenConnect.",
        "OpenConnect требует HTTPS без данных входа в адресе." => {
            "OpenConnect requires an HTTPS URL without embedded credentials."
        }
        "Уберите пароль из адреса OpenConnect." => {
            "Remove the password from the OpenConnect URL."
        }
        "Некорректный адрес сервера." => "Invalid server address.",
        // ui/src/dialogs/manual.rs
        "Порт должен быть от 1 до 65535." => {
            "The port must be between 1 and 65535."
        }
        // import/validate.rs
        "Слишком глубокая вложенность JSON." => {
            "JSON nesting is too deep."
        }
        "Профиль содержит запрещённые системные параметры, внешние файлы или зависимость от другого выхода." => {
            "The profile contains restricted system settings, external files or a dependency on another outbound."
        }
        "В профиле недопустимый символ." => {
            "The profile contains an invalid character."
        }
        "Нужен JSON-объект профиля до 512 КБ." => {
            "Enter a JSON profile object up to 512 KB."
        }
        "Этот тип выхода не поддерживается." => {
            "This outbound type is unsupported."
        }
        "Не хватает обязательных полей для выбранного протокола." => {
            "Required fields are missing for the selected protocol."
        }
        "В профиле указан некорректный UUID." => {
            "The profile contains an invalid UUID."
        }
        "Для SSH укажите пароль или встроенный ключ." => {
            "Enter a password or an embedded key for SSH."
        }
        "Для IKEv2 укажите имя и пароль, общий ключ или клиентский сертификат с ключом." => {
            "For IKEv2, enter a username and password, a shared key, or a client certificate and key."
        }
        "Для WARP MASQUE нужен адрес и приватный ключ в формате DER/Base64 или PEM." => {
            "WARP MASQUE requires an address and a private key in DER/Base64 or PEM format."
        }
        "Выбранный тип соединения требует TLS." => {
            "This connection type requires TLS."
        }
        "Укажите версию Snell." => "Specify the Snell version.",
        "Для Snell укажите версию 4, 5 или 6." => {
            "Choose Snell version 4, 5 or 6."
        }
        "Поле mode относится к Snell 6, а obfs к версиям 4 и 5." => {
            "The mode field applies to Snell 6. The obfs field applies to versions 4 and 5."
        }
        "Неподдерживаемый режим Snell." => "Unsupported Snell mode.",
        "Разрешены только встроенные плагины Shadowsocks." => {
            "Only built-in Shadowsocks plugins are allowed."
        }
        "Отсутствуют пиры WireGuard." => "WireGuard peers are missing.",
        "Не указан публичный ключ пира WireGuard." => {
            "The WireGuard peer’s public key is missing."
        }
        "Укажите адрес интерфейса WireGuard с префиксом." => {
            "Enter a WireGuard interface address with a prefix length."
        }
        "Для REALITY нужен публичный ключ (pbk)." => {
            "REALITY requires a public key (pbk)."
        }
        "Параметр проверки TLS должен быть логическим." => {
            "The TLS verification setting must be a boolean."
        }
        // import/xray.rs
        "Неизвестный выход Xray." => "Unknown Xray outbound.",
        "У выхода Xray есть неподдерживаемые параметры." => {
            "This Xray outbound contains unsupported parameters."
        }
        "Параметры транспорта Xray не поддерживаются." => {
            "Unsupported Xray transport parameters."
        }
        "Режим защиты Xray не поддерживается." => {
            "Unsupported Xray security mode."
        }
        "Локальные сокеты Xray запрещены." => {
            "Local Xray sockets are disabled."
        }
        "Укажите один сервер на каждый выход Xray." => {
            "Specify one server per Xray outbound."
        }
        "Некорректный параметр extra у XHTTP." => {
            "Invalid XHTTP extra parameter."
        }
        "В extra нужен JSON-объект." => "The extra parameter must be a JSON object.",
        "Неподдерживаемый тип транспорта Xray." => {
            "Unsupported Xray transport."
        }
        // lib.rs
        "Укажите название." => "Enter a name.",
        // platform/mod.rs
        "Системный прокси доступен в версии для Windows." => {
            "System proxy is available on Windows."
        }
        // platform/windows.rs
        "Не удалось создать группу процессов Windows." => {
            "Couldn’t create a Windows job object."
        }
        "Не удалось установить контроль завершения ядра Windows." => {
            "Couldn’t configure Windows to stop the core on exit."
        }
        "Не удалось прочитать текущие настройки прокси Windows." => {
            "Couldn’t read the current Windows proxy settings."
        }
        "Windows не удалось изменить системный прокси." => {
            "Windows couldn’t change the system proxy."
        }
        "Повреждена запись о восстановлении прокси. Проверьте параметры Windows." => {
            "The saved proxy settings are corrupted. Check your Windows settings."
        }
        "Не удалось удалить запись о восстановлении прокси." => {
            "Couldn’t delete the saved proxy settings."
        }
        "Ошибка сохранения параметров прокси." => {
            "Couldn’t save the proxy settings."
        }
        "Windows не подтвердила параметры системного прокси. Проверьте системные настройки." => {
            "Windows didn’t confirm the system proxy settings. Check your system settings."
        }
        // qr.rs
        "Профиль слишком большой для QR-кода. Скопируйте JSON." => {
            "This profile is too large for a QR code. Copy the JSON instead."
        }
        "Размер изображения превышает 10 МБ." => {
            "The image exceeds 10 MB."
        }
        "Не удалось прочитать изображение." => {
            "Couldn’t read the image."
        }
        "Неизвестный тип файла." => "Unknown file type.",
        "Выберите PNG, JPEG или WebP размером до 5000 × 5000." => {
            "Choose a PNG, JPEG or WebP image up to 5000 × 5000 pixels."
        }
        "Не удалось распознать QR-код. Попробуйте более крупное изображение." => {
            "Couldn’t read the QR code. Try a larger image."
        }
        // runtime.rs
        "Не удалось определить путь к приложению." => {
            "Couldn’t determine the application path."
        }
        "Не найден каталог приложения." => "Application folder not found.",
        "Ошибка пути к ядру." => "Invalid core path.",
        "Ядро не найдено. Проверьте папку runtime рядом с Chuma Connect." => {
            "Core not found. Check the runtime folder next to Chuma Connect."
        }
        "Контрольная сумма sing-box или libcronet.dll не совпадает. Восстановите папку runtime из сборки." => {
            "The checksum for sing-box or libcronet.dll doesn’t match. Restore the runtime folder from the original package."
        }
        "Не удалось запустить sing-box." => "Couldn’t start sing-box.",
        "Профиль требует Xray. Проверьте runtime/xray.exe и версию поставки." => {
            "This profile requires Xray. Check runtime/xray.exe and the installed version."
        }
        "Не удалось собрать профиль." => "Couldn’t build the profile.",
        "Ядро не открыло входной поток." => {
            "The core didn’t open its input stream."
        }
        "Ошибка проверки процесса." => "Couldn’t check the process.",
        "в конфигурации есть неизвестное поле" => {
            "the configuration contains an unknown field"
        }
        "проверьте публичный ключ" => "check the public key",
        "проверьте Short ID" => "check the Short ID",
        "проверьте закрытый ключ" => "check the private key",
        "проверьте UUID" => "check the UUID",
        "проверьте сертификаты" => "check the certificates",
        "неподдерживаемый метод шифрования" => "unsupported cipher",
        "проверьте отпечаток TLS" => "check the TLS fingerprint",
        "проверьте параметры TLS" => "check the TLS settings",
        "не поддерживается транспорт" => "unsupported transport",
        "проверьте адрес, ключи, транспорт и параметры протокола" => {
            "check the address, keys, transport and protocol settings"
        }
        "Не удалось открыть интерфейс управления." => {
            "Couldn’t open the control interface."
        }
        "Не удалось задать адрес пробы." => {
            "Couldn’t set the probe address."
        }
        "Не удалось создать клиент проверки." => {
            "Couldn’t create the test client."
        }
        "Ядро не подтвердило смену маршрута." => {
            "The core didn’t confirm the route change."
        }
        "Проверочный адрес не ответил через выбранный сервер." => {
            "The test URL didn’t respond through the selected server."
        }
        "Не удалось проверить адрес через сервер." => {
            "Couldn’t check the URL through the server."
        }
        "Права администратора есть." => {
            "Administrator privileges are available."
        }
        "Для запуска откройте Chuma Connect от имени администратора." => {
            "Run Chuma Connect as administrator to start TUN."
        }
        "Не удалось выделить локальный порт." => {
            "Couldn’t allocate a local port."
        }
        "Для TUN закройте Chuma Connect и запустите программу от имени администратора." => {
            "To use TUN, close Chuma Connect and run it as administrator."
        }
        "Не удалось выделить порт для проверки." => {
            "Couldn’t allocate a test port."
        }
        "Не удалось выделить порт управления." => {
            "Couldn’t allocate a control port."
        }
        "Не удалось выделить порт Xray." => {
            "Couldn’t allocate a port for Xray."
        }
        "Xray не открыл локальный порт." => "Xray didn’t open its local port.",
        "Ядро не смогло создать TUN. Проверьте права, драйвер и конфликты с другими VPN." => {
            "The core couldn’t create the TUN adapter. Check permissions, the driver and other active VPNs."
        }
        "Ядро завершилось до запуска. Проверьте порт и конфигурацию сервера." => {
            "The core exited during startup. Check the port and server configuration."
        }
        "Ядро не ответило при запуске." => {
            "The core didn’t respond at startup."
        }
        "Тестовый файл недоступен." => "The test file is unavailable.",
        "Загрузка прервана." => "Download interrupted.",
        "Для измерения нужен файл не менее 64 КБ." => {
            "The test file must be at least 64 KB."
        }
        // service/connection.rs
        "Сначала выберите сервер." => "Select a server first.",
        "Дождитесь завершения подключения." => {
            "Wait for the connection to finish."
        }
        "Профиль маршрутов изменился. Выберите режим ещё раз." => {
            "The routing profile has changed. Select the mode again."
        }
        "Профиль не найден." => "Profile not found.",
        "Не удалось подтвердить текущий маршрут. Переподключитесь к серверу." => {
            "Couldn’t confirm the current route. Reconnect to the server."
        }
        "Приложение закрывается." => "Chuma Connect is closing.",
        "Маршруты сохранены." => "Routes saved.",
        "Маршруты применены. Подключение возобновлено." => {
            "Routes applied. Reconnected."
        }
        "Уже есть активное подключение. Сначала отключитесь." => {
            "A connection is already active. Disconnect first."
        }
        "Подождите завершения текущей операции." => {
            "Wait for the current operation to finish."
        }
        "Активное подключение изменилось. Сохраните маршруты ещё раз." => {
            "The active connection has changed. Save the routes again."
        }
        "Подключение остановлено." => "Disconnected.",
        "Проверка уже запущена." => "A test is already running.",
        "Прокси не запущен." => "The proxy isn’t running.",
        "Проверяем доступ через сервер…" => {
            "Checking connectivity through the server…"
        }
        "Ядро неожиданно завершилось. Соединение остановлено." => {
            "The core exited unexpectedly. Disconnected."
        }
        // service/mod.rs
        "Сначала отключитесь. Обновление меняет используемый сейчас сервер." => {
            "Disconnect first. This update changes the active server."
        }
        "Отключитесь перед изменением сетевых параметров." => {
            "Disconnect before changing network settings."
        }
        "Не удалось сохранить данные профилей." => {
            "Couldn’t save profile data."
        }
        "Восстановлены предыдущие параметры системного прокси." => {
            "Previous system proxy settings restored."
        }
        "Включите подключение для обновления через прокси." => {
            "Connect first to update subscriptions through the proxy."
        }
        "Предпросмотр устарел. Проверьте подписку ещё раз." => {
            "This preview has expired. Check the subscription again."
        }
        "Интервал не более 720 часов." => {
            "The interval cannot exceed 720 hours."
        }
        "Группа изменена." => "Group updated.",
        "Группа удалена." => "Group deleted.",
        "Сервер переименован." => "Server renamed.",
        "Копия сохранена в группе «Мои серверы»." => {
            "Copy saved to “My servers”."
        }
        "Конфигурация сохранена." => "Configuration saved.",
        "Выбранные серверы удалены." => "Selected servers deleted.",
        "Проверка останавливается." => "Stopping the test…",
        "Отключитесь перед проверкой TUN." => {
            "Disconnect before checking TUN."
        }
        "Не удалось прочитать данные." => "Couldn’t read the data.",
        "Архив слишком большой." => "The archive is too large.",
        "Некорректный архив." => "Invalid archive.",
        "Отключитесь и дождитесь завершения проверок перед восстановлением." => {
            "Disconnect and wait for all tests to finish before restoring a backup."
        }
        "Резервная копия восстановлена." => "Backup restored.",
        "Данные восстановлены. Автоподключение выключено." => {
            "Data restored. Auto-connect is off."
        }
        "Ошибка JSON." => "JSON error.",
        // service/tasks.rs
        "Нет подписок для обновления или обновление уже идёт." => {
            "No subscriptions to update, or an update is already running."
        }
        "Не указан источник." => "No source specified.",
        "Источник изменён. Повторите обновление." => {
            "The source changed. Try refreshing it again."
        }
        "Часть записей не удалось прочитать. Проверьте обновление в редакторе подписки." => {
            "Some entries couldn’t be read. Review the update in the subscription editor."
        }
        "Нет серверов TCP. Выберите проверку по URL." => {
            "No TCP servers. Try a URL test."
        }
        "Нет серверов для проверки." => "No servers to test.",
        "Установите ядро для проверки через прокси." => {
            "Install the core to test through the proxy."
        }
        "Остановите TUN для независимого тестирования серверов." => {
            "Turn off TUN to test servers independently."
        }
        "Проверка остановлена" => "Test stopped",
        "Проверка завершена" => "Test complete",
        "Ошибка DNS." => "DNS error.",
        "Не удалось установить TCP-соединение." => {
            "Couldn’t establish a TCP connection."
        }
        // subscription.rs
        "Проверьте значение User-Agent. Допустимо до 256 байт." => {
            "Check the User-Agent value. The limit is 256 bytes."
        }
        "Проверьте длину и формат адреса подписки." => {
            "Check the length and format of the subscription URL."
        }
        "Неверная кодировка ссылки." => "Invalid link encoding.",
        "В ссылке пропущен адрес подписки." => {
            "The link is missing the subscription URL."
        }
        "Не удалось прочитать ссылку Throne." => {
            "Couldn’t read the Throne link."
        }
        "Не удалось прочитать адрес подписки." => {
            "Couldn’t read the subscription URL."
        }
        "Введите полную ссылку на подписку." => {
            "Enter the full subscription URL."
        }
        "Для подписки нужна ссылка HTTP или HTTPS без логина и пароля в адресе." => {
            "Use an HTTP or HTTPS subscription URL without embedded credentials."
        }
        "Сервис вернул страницу сайта. Скопируйте ссылку подписки для VPN-клиентов или прямой ключ vless://." => {
            "The service returned a web page. Copy its VPN subscription URL or a direct vless:// link."
        }
        "Прокси недоступен." => "The proxy is unavailable.",
        "Не удалось создать HTTP-клиент." => {
            "Couldn’t create the HTTP client."
        }
        "Подписка не ответила за 22 секунды." => {
            "The subscription server didn’t respond within 22 seconds."
        }
        "Не удалось загрузить подписку. Проверьте сеть, адрес и сертификат." => {
            "Couldn’t download the subscription. Check your connection, the URL and the certificate."
        }
        "Провайдер перенаправил запрос на другой адрес. Используйте конечную ссылку." => {
            "The provider redirected the request. Use the final URL."
        }
        "Ошибка чтения подписки." => "Couldn’t read the subscription.",
        "Ожидался текст подписки UTF-8." => "Expected a UTF-8 subscription.",
        "Период обновления не может превышать 720 часов." => {
            "The refresh interval cannot exceed 720 hours."
        }
        // ui/src/dialogs.rs
        "Подписка" => "Subscription",
        // subscription.rs
        "Локальные серверы" => "Local servers",
        "Подписка передаётся по HTTP без шифрования." => {
            "This subscription is sent over unencrypted HTTP."
        }
        // subscription/web.rs
        "StealthSurf пока не вернул конфигурацию. Повторите позже или вставьте прямую ссылку vless:// из карточки конфига." => {
            "StealthSurf hasn’t returned the configuration yet. Try again later or paste a direct vless:// link from the configuration page."
        }
        "Сервис предложил переход на другой адрес. Ссылка не передавалась на другие сайты." => {
            "The service requested a redirect. Chuma Connect didn’t share the link with other sites."
        }
        // vault.rs
        "Слишком большой файл." => "The file is too large.",
        "Windows не удалось открыть или защитить данные DPAPI. Проверьте учётную запись Windows." => {
            "Windows couldn’t read or protect your data with DPAPI. Check your Windows account."
        }
        "Путь CHUMA_DATA_DIR должен быть абсолютным." => {
            "CHUMA_DATA_DIR must be an absolute path."
        }
        "Не удалось определить каталог данных пользователя." => {
            "Couldn’t find the user data folder."
        }
        "Не удалось создать каталог Chuma Connect." => {
            "Couldn’t create the Chuma Connect folder."
        }
        "Нет доступа к каталогу Chuma Connect." => {
            "Access to the Chuma Connect folder was denied."
        }
        "Chuma Connect уже использует эти данные. Закройте второй экземпляр приложения или chumactl." => {
            "Chuma Connect is already using this data. Close the other instance of Chuma Connect or chumactl."
        }
        "Файл 0600" => "File mode 0600",
        "Объём сохранённых профилей превысил 32 МБ." => {
            "Saved profiles exceed 32 MB."
        }
        "Некорректный путь." => "Invalid path.",
        "Невозможно создать временный файл." => {
            "Couldn’t create a temporary file."
        }
        "Ошибка сохранения. Проверьте свободное место." => {
            "Couldn’t save. Check the available disk space."
        }
        "Не удалось заменить файл данных. Предыдущая версия сохранена." => {
            "Couldn’t replace the data file. The previous version is intact."
        }
        "Не удалось прочитать файл данных." => {
            "Couldn’t read the data file."
        }
        "Ошибка чтения хранилища." => "Couldn’t read storage.",
        "Размер хранилища некорректен. Файл оставлен без изменений." => {
            "Invalid storage size. The file is unchanged."
        }
        "Пароль должен содержать не менее 10 символов и занимать до 1024 байт." => {
            "Use a password with at least 10 characters and no more than 1024 bytes."
        }
        "Ошибка параметров Argon2id." => "Invalid Argon2id parameters.",
        "Ошибка получения ключа." => "Couldn’t derive the key.",
        "Слишком большой архив." => "The archive is too large.",
        "Генератор случайных чисел недоступен." => {
            "The random number generator is unavailable."
        }
        "Не удалось защитить резервную копию." => {
            "Couldn’t protect the backup."
        }
        "Это не резервная копия Chuma Connect версии 1." => {
            "This file isn’t a version 1 Chuma Connect backup."
        }
        "Неверный пароль или файл повреждён." => {
            "Wrong password or damaged file."
        }
        // desktop/src/main.rs
        "Значок в области уведомлений недоступен. Закрытие окна завершит работу." => {
            "The tray icon is unavailable. Closing the window will exit Chuma Connect."
        }
        // cli/src/main.rs
        "Не удалось открыть файл." => "Couldn’t open the file.",
        "Ожидался файл UTF-8." => "Expected a UTF-8 file.",
        "Проверьте папку runtime рядом с программой." => {
            "Check the runtime folder next to the executable."
        }
        "Не удалось привязать Ctrl+C." => "Couldn’t set up Ctrl+C.",
        _ => text,
    }
}
