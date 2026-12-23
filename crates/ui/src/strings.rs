//! All UI copy is selected at render time. A language change keeps controls,
//! focus, drafts and application data intact. Format arguments are never
//! interpreted as translation keys.
use chuma_model::Language;
use std::fmt::Display;

macro_rules! labels {
    ($($key:ident: $ru:literal => $en:literal;)*) => {
        $(fn $key(self) -> &'static str { self.language().text($ru, $en) })*
    };
}

macro_rules! messages {
    ($($key:ident($($arg:ident),+): $ru:literal => $en:literal;)*) => {
        $(fn $key(self, $($arg: impl Display),+) -> String {
            match self.language() {
                Language::Russian => format!($ru, $($arg=$arg),+),
                Language::English => format!($en, $($arg=$arg),+),
            }
        })*
    };
}

pub(super) trait Labels: Copy {
    fn language(self) -> Language;

    labels! {
        language_label: "Язык" => "Language";
        review: "Проверить" => "Review";
        default_agent: "По умолчанию" => "Default";
        reset_defaults: "По умолчанию" => "Reset to defaults";

        // Activity
        copy: "Копировать" => "Copy";
        clear: "Очистить" => "Clear";
        search_events: "Поиск по событиям" => "Search events";
        event_level: "Уровень события" => "Event level";
        all_events: "Все события" => "All events";
        information: "Информация" => "Information";
        warnings: "Предупреждения" => "Warnings";
        errors: "Ошибки" => "Errors";
        no_events: "Событий нет" => "No events yet";
        events_hint: "Записи появляются при подключении, обновлении подписок и проверке серверов." => "Connect to a server, refresh a subscription or run a test to see events here.";
        event: "Событие" => "Info";
        warning: "Внимание" => "Warning";
        error: "Ошибка" => "Error";
        log_hint: "Последние 250 событий текущего запуска. Журнал хранится в памяти." => "The last 250 events from this session are kept in memory.";
        check_connection: "Проверить связь" => "Test connection";
        session_time: "Время сеанса" => "Session time";
        per_second: "/с" => "/s";
        received: "Получено" => "Download";
        sent: "Отправлено" => "Upload";
        speed_chart: "Скорость за последние две минуты" => "Transfer rates over the last two minutes";
        chart_hint: "График появится после подключения" => "Connect to see live traffic";
        two_minutes_ago: "2 мин назад" => "2 min ago";
        one_minute: "1 мин" => "1 min";
        now: "Сейчас" => "Now";
        session: "Сеанс" => "Session";
        server: "Сервер" => "Server";
        no_connection: "Нет подключения" => "No connection";
        mode_label: "Режим" => "Mode";
        routing_profile: "Профиль маршрутов" => "Routing profile";
        usage_hint: "Счётчики относятся к текущему процессу sing-box. Расход по тарифу указан в «Источниках», если провайдер передаёт эти данные." => "Totals cover the current sing-box process. Check Sources for plan usage if your provider reports it.";

        // Dialogs
        sources: "Источники" => "Sources";
        replace_link: "Заменить ссылку" => "Replace link";
        new_source: "Новый источник" => "New source";
        import_preview: "Проверка импорта" => "Review import";
        server_details: "Параметры сервера" => "Server details";
        server_config: "Конфигурация сервера" => "Server configuration";
        server_link: "Ссылка на сервер" => "Server link";
        server_qr: "QR-код сервера" => "Server QR code";
        sing_box_config: "Конфигурация sing-box" => "sing-box configuration";
        rename_server: "Переименовать сервер" => "Rename server";
        group_settings: "Параметры группы" => "Group settings";
        delete_group: "Удалить группу?" => "Delete group?";
        delete: "Удалить" => "Delete";
        delete_servers: "Удалить выбранные серверы?" => "Delete selected servers?";
        test_servers: "Проверить серверы" => "Test servers";
        restore_backup: "Восстановить из копии" => "Restore from backup";
        new_backup: "Новая резервная копия" => "Create backup";
        replace_profiles: "Заменить текущие профили?" => "Replace current profiles?";
        restore_hint: "Все локальные группы, подписки, правила и настройки будут заменены данными из файла. Автоподключение будет выключено." => "This file will replace your local groups, subscriptions, rules and settings. Auto-connect will be turned off.";
        restore: "Восстановить" => "Restore";
        edit_rule: "Изменить правило" => "Edit rule";
        add_apps: "Добавить приложения" => "Add apps";
        add_rule: "Добавить правило" => "Add rule";
        new_profile: "Новый профиль маршрутов" => "New routing profile";
        routing_profiles: "Профили маршрутов" => "Routing profiles";
        remove_profile: "Убрать профиль маршрутов?" => "Remove routing profile?";
        profiles_json: "Профили маршрутов · JSON" => "Routing profiles · JSON";
        close_dialog: "Закрыть диалог" => "Close dialog";
        cancel: "Отмена" => "Cancel";
        refresh_interval: "Обновление" => "Refresh interval";
        manual: "Вручную" => "Manually";
        manual_entry: "Вручную" => "Manual";
        hourly: "Каждый час" => "Every hour";
        every_three_hours: "Раз в 3 часа" => "Every 3 hours";
        every_six_hours: "Раз в 6 часов" => "Every 6 hours";
        every_twelve_hours: "Раз в 12 часов" => "Every 12 hours";
        daily: "Каждый день" => "Daily";
        every_three_days: "Раз в 3 дня" => "Every 3 days";
        weekly: "Раз в неделю" => "Weekly";
        provider_interval: "Как у провайдера" => "Use provider settings";
        subscription: "Подписка" => "Subscription";
        configuration: "Конфигурация" => "Configuration";
        subscription_url: "Ссылка на подписку" => "Subscription URL";
        url_placeholder: "https:// или vless://" => "https:// or vless://";
        direct_link_hint: "Прямая ссылка на сервер. Проверка пройдёт локально." => "Direct server link. Chuma Connect will check it locally.";
        http_warning: "HTTP передаёт ссылку без шифрования. Используйте HTTPS, если он доступен." => "HTTP sends this link without encryption. Use HTTPS if available.";
        link_or_config: "Ссылка или конфигурация" => "Link or configuration";
        config_example: "vless://…\ntrojan://…\n\nJSON, Base64, Clash YAML, WireGuard или OpenVPN" => "vless://…\ntrojan://…\n\nJSON, Base64, Clash YAML, WireGuard or OpenVPN";
        paste: "Вставить" => "Paste";
        file_import: "Из файла" => "From file";
        qr: "QR-код" => "QR code";
        test: "Проверить" => "Test";
        hide: "Скрыть" => "Hide";
        show: "Показать" => "Show";
        group_name: "Название группы" => "Group name";
        back: "Назад" => "Back";
        save: "Сохранить" => "Save";
        server_gone: "Сервер больше не доступен." => "This server is no longer available.";
        rename: "Переименовать" => "Rename";
        group: "Группа" => "Group";
        address: "Адрес" => "Address";
        protocol: "Протокол" => "Protocol";
        transport: "Транспорт" => "Transport";
        tcp_latency: "Задержка TCP" => "TCP latency";
        url_latency: "Задержка URL" => "URL latency";
        no_response: "Нет ответа" => "No response";
        speed: "Скорость" => "Speed";
        tls_disabled: "Отключена проверка TLS" => "TLS verification is off";
        link: "Ссылка" => "Link";
        test_label: "Проверка" => "Test";
        duplicate: "Создать копию" => "Make a copy";
        sing_box_file: "Файл sing-box" => "sing-box file";
        select: "Выбрать" => "Select";
        connect: "Подключить" => "Connect";
        share_warning: "Здесь есть данные для подключения. Передавайте их только тем, кому доверяете." => "This includes connection credentials. Share it only with people you trust.";
        qr_alt: "QR-код для импорта сервера" => "QR code for importing this server";
        show_link: "Показать ссылку" => "Show link";
        profile_data: "Данные профиля" => "Profile data";
        duplicate_hint: "Чтобы изменить профиль из подписки, создайте его локальную копию." => "Make a local copy to edit a profile from a subscription.";
        back_to_server: "К серверу" => "Back to server";
        server_name: "Имя сервера" => "Server name";
        tcp_hint: "Проверяет доступность порта. Пропускает UDP и QUIC." => "Checks whether the port is reachable. Skips UDP and QUIC.";
        url_test: "Запрос через сервер" => "Request through server";
        url_hint: "Проверяет доступ к адресу из настроек." => "Checks access to the URL in Settings.";
        download_speed: "Скорость загрузки" => "Download speed";
        speed_hint: "До 5 МБ с Cloudflare на каждый сервер." => "Downloads up to 5 MB from Cloudflare per server.";
        test_hint: "URL и скорость проверяются по отдельности для каждого сервера без цепочки и пользовательских правил." => "URL and speed tests run on each server individually, without chaining or custom rules.";
        choose_backup: "Выберите файл .chuma" => "Choose a .chuma file";
        backup_hint: "В копию войдут настройки, подписки и ключи серверов. Сохраните пароль в надёжном месте — восстановить его нельзя." => "The backup includes settings, subscriptions and server keys. Keep the password safe. It can’t be recovered.";
        backup_password: "Пароль резервной копии" => "Backup password";
        password_hint: "Не менее 10 символов" => "At least 10 characters";
        continue_button: "Продолжить" => "Continue";
        profile_name: "Название профиля" => "Profile name";
        create: "Создать" => "Create";
        delete_profile_hint: "Профиль и его правила будут удалены после сохранения изменений." => "The profile and its rules will be removed when you save your changes.";
        remove: "Убрать" => "Remove";
        json_error: "Проверьте синтаксис и идентификатор активного профиля." => "Check the syntax and the active profile ID.";
        route_format: "Формат Chuma Connect. Импорт заменит список профилей после сохранения." => "Chuma Connect format. Saving will replace your current profiles with the imported list.";
        route_json: "JSON маршрутов" => "Routing JSON";
        apply_to_draft: "Применить к черновику" => "Apply to draft";

        // Manual input
        invalid_port: "Порт должен быть от 1 до 65535." => "The port must be between 1 and 65535.";
        enter_address: "Введите адрес сервера." => "Enter the server address.";
        short_id_hint: "Для Short ID нужны от 0 до 8 пар шестнадцатеричных цифр." => "Use up to 8 pairs of hexadecimal digits for the Short ID.";
        port: "Порт" => "Port";
        cipher: "Метод шифрования" => "Cipher";
        username: "Пользователь" => "Username";
        shared_key: "Общий ключ" => "Shared key";
        password: "Пароль" => "Password";
        security: "Защита соединения" => "Connection security";
        no_tls: "Без TLS" => "No TLS";
        grpc_service: "Имя службы gRPC" => "gRPC service name";
        path: "Путь" => "Path";
        host_header: "Заголовок Host" => "Host header";
        optional: "Необязательно" => "Optional";
        tls_sni: "Имя сервера TLS (SNI)" => "TLS server name (SNI)";
        use_server_address: "По адресу сервера" => "Use server address";
        reality_key: "Публичный ключ REALITY" => "REALITY public key";

        // Home
        disconnect_to_switch: "Для смены режима отключитесь" => "Disconnect to switch modes";
        connection_mode: "Режим подключения" => "Connection mode";
        adding_servers: "Добавляем серверы…" => "Adding servers…";
        subscription_or_server: "Ссылка на подписку или сервер" => "Subscription or server link";
        provider_link_hint: "Вставьте ссылку от вашего VPN-провайдера." => "Paste the link from your VPN provider.";
        add: "Добавить" => "Add";
        clipboard_import: "Из буфера обмена" => "From clipboard";
        clipboard_hint: "Добавить подписку или серверы · Ctrl+V" => "Add subscription or servers · Ctrl+V";
        file_types: "JSON, YAML, TXT, CONF или OVPN" => "JSON, YAML, TXT, CONF or OVPN";
        disconnected: "Не подключено" => "Disconnected";
        connecting: "Подключение…" => "Connecting…";
        connection_failed: "Ошибка подключения" => "Connection failed";
        connected: "Подключено" => "Connected";
        proxy_running: "Прокси запущен" => "Proxy running";
        checking_connection: "Проверка соединения…" => "Checking connection…";
        server_unresponsive: "Нет ответа от сервера" => "No response from server";
        disconnecting: "Отключение…" => "Disconnecting…";
        address_hidden: "Адрес скрыт" => "Address hidden";
        disconnect: "Отключить" => "Disconnect";
        session_stats: "Статистика сеанса" => "Session statistics";
        retry: "Повторить" => "Retry";
        discard: "Отменить" => "Cancel";
        all_servers: "Все серверы" => "All servers";
        favorites: "Избранное" => "Favorites";
        search_servers: "Поиск серверов" => "Search servers";
        search: "Поиск" => "Search";
        sources_hint: "Источники и группы серверов" => "Sources and server groups";
        stop: "Стоп" => "Stop";
        paste_hint: "Добавить из буфера обмена · Ctrl+V" => "Add from clipboard · Ctrl+V";
        import_methods: "Способы импорта" => "Import options";
        qr_file: "QR-код из файла" => "QR code from file";
        deselect: "Снять выделение" => "Deselect all";
        by_speed: "По скорости" => "By speed";
        select_all: "Выбрать все" => "Select all";
        latency: "Задержка" => "Latency";
        no_favorites: "Пока нет избранных" => "No favorites yet";
        nothing_found: "Серверы не найдены" => "No servers found";
        favorites_hint: "Нажмите звезду рядом с сервером, чтобы добавить его сюда." => "Select the star next to a server to add it here.";
        search_hint: "Проверьте запрос или сбросьте фильтры." => "Check your search or clear the filters.";
        tcp_time: "Время соединения TCP" => "TCP connection time";
        url_through_server: "Проверка URL через сервер" => "URL test through this server";
        active_server: "Активный сервер" => "Active server";
        in_use: "Сейчас" => "Current";
        up_next: "Следующий" => "Next";
        not_tested: "Ещё не проверяли" => "Not tested yet";
        unfavorite: "Убрать из избранного" => "Remove from favorites";
        favorite: "В избранное" => "Add to favorites";
        server_actions: "Действия с сервером" => "Server actions";

        // Navigation
        connection: "Подключение" => "Connection";
        routes: "Маршруты" => "Routes";
        traffic: "Трафик" => "Traffic";
        log: "Журнал" => "Log";
        settings: "Настройки" => "Settings";
        update_available: "Доступно обновление" => "Update available";
        minimize: "Свернуть" => "Minimize";
        maximize: "Развернуть или восстановить" => "Maximize or restore";
        close: "Закрыть" => "Close";
        missing_core: "Ядро недоступно. Убедитесь, что папка runtime находится рядом с Chuma Connect." => "Core unavailable. Check that the runtime folder is next to Chuma Connect.";
        main_menu: "Основное меню" => "Main menu";
        waiting: "Ожидание…" => "Waiting…";
        drop_file: "Отпустите файл для импорта" => "Drop file to import";
        add_hint: "Добавить · Ctrl+I" => "Add · Ctrl+I";

        // Updates
        wait_for_connection: "Дождитесь завершения операции с подключением." => "Wait for the connection to finish changing.";
        disconnect_notice: "После проверки подписи Chuma Connect отключится от сервера для установки обновления." => "Once the signature is verified, Chuma Connect will disconnect from the server to install the update.";
        disconnect_and_update: "Отключиться и обновить" => "Disconnect and update";
        wait_for_tests: "Дождитесь окончания проверок и обновления подписок." => "Wait for tests and subscription updates to finish.";
        finish_setting: "Завершите ввод перед установкой." => "Finish editing the field before installing.";
        save_routes_before_update: "Сначала сохраните или отмените изменения в разделе «Маршруты»." => "Save or discard your changes in Routes before installing.";
        complete_import_before_update: "Сначала добавьте ссылку или очистите поле в разделе «Подключение»." => "Add the link or clear the input on the Connection screen before installing.";
        up_to_date: "Установлена последняя версия." => "You’re up to date.";
        update_schedule: "Проверка при запуске и каждые 30 минут." => "Checks at startup and every 30 minutes.";
        checking_updates: "Проверяем новые версии на GitHub…" => "Checking GitHub for updates…";
        update: "Обновить" => "Update";
        check_updates: "Проверить обновления" => "Check for updates";
        launching_installer: "Запускаем установщик…" => "Starting the installer…";
        starting_download: "Начинаем загрузку…" => "Starting download…";
        later: "Позже" => "Later";
        update_now: "Обновить сейчас" => "Update now";
        update_details: "Chuma Connect скачает обновление с GitHub, проверит подпись и перезапустится после установки. Подписки и настройки сохранятся." => "Chuma Connect will download the update from GitHub, verify its signature and restart after installation. Your subscriptions and settings will be preserved.";

        // Routing
        exact_domain: "Точный домен" => "Exact domain";
        domain_and_subdomains: "Домен и поддомены" => "Domain and subdomains";
        domain_keyword: "Часть домена" => "Domain keyword";
        ip_subnet: "IP или подсеть" => "IP or subnet";
        app: "Приложение" => "App";
        network_protocol: "Сетевой протокол" => "Network protocol";
        via_proxy: "Через прокси" => "Via proxy";
        direct: "Напрямую" => "Direct";
        block: "Блокировать" => "Block";
        apply_reconnect: "Применить и переподключить" => "Apply and reconnect";
        reconnect_hint: "При применении правил соединение с текущим сервером ненадолго прервётся." => "Applying these rules will briefly interrupt your connection.";
        bypass_lan: "Локальная сеть напрямую" => "Bypass proxy for LAN";
        proxy_lan_hint: "Через прокси пойдёт весь трафик, кроме локальной сети и исключений из списка." => "All traffic goes through the proxy except local network traffic and the exceptions below.";
        russia_hint: "Российские домены, IP-адреса и локальная сеть идут напрямую. Остальной трафик идёт через прокси. Исключения ниже имеют приоритет." => "Russian domains, Russian IPs and local networks connect directly. Other traffic uses the proxy. The exceptions below take priority.";
        proxy_hint: "Через прокси пойдёт весь трафик, кроме исключений из списка." => "All traffic goes through the proxy except the items below.";
        direct_hint: "Через прокси пойдут только выбранные приложения и адреса. Остальной трафик идёт напрямую." => "Only selected apps and addresses use the proxy. All other traffic goes directly.";
        exceptions: "Исключения" => "Exceptions";
        ip_addresses: "IP-адреса" => "IP addresses";
        apps: "Приложения" => "Apps";
        direct_exceptions: "Что подключать напрямую?" => "What should bypass the proxy?";
        proxy_exceptions: "Что подключать через прокси?" => "What should use the proxy?";
        exceptions_hint: "Выберите приложения, укажите IP-адреса или добавьте правило для сайтов, портов и протоколов." => "Choose apps, enter IP addresses or add a rule for websites, ports or protocols.";
        edit: "Изменить" => "Edit";
        remove_rule: "Убрать правило" => "Remove rule";
        rules_hint: "Действует первое совпадение сверху вниз. У каждого режима свой список." => "The first matching rule wins, from top to bottom. Each mode has its own list.";
        create_profile: "Создать профиль" => "Create profile";
        edit_json: "Редактировать JSON" => "Edit JSON";
        delete_current_profile: "Удалить текущий профиль" => "Delete current profile";

        // Rule editor
        add_by_name_hint: "Введите одно или несколько имён через запятую и нажмите Enter" => "Enter one or more names separated by commas and press Enter";
        app_search_placeholder: "Поиск или имя программы.exe" => "Search or enter app.exe";
        search_apps: "Поиск приложений" => "Search apps";
        choose_exe: "Выбрать .exe" => "Choose .exe";
        running_apps: "Установленные и открытые" => "Installed and running";
        no_apps: "Укажите имя приложения или выберите файл .exe." => "Enter an app name or choose an .exe file.";
        process_hint: "Правило действует для всех процессов с этим именем." => "This rule applies to all processes with this name.";
        tun_hint: " Для программ без поддержки прокси используйте VPN · TUN." => " Use VPN · TUN for apps without proxy support.";
        domains: "Домены или ссылки" => "Domains or URLs";
        keywords: "Фрагменты доменов" => "Domain keywords";
        port_ranges: "Порты и диапазоны" => "Ports and ranges";
        subnets: "IP-адреса и подсети" => "IP addresses and subnets";
        condition: "Условие" => "Condition";
        action: "Действие" => "Action";
        protocols: "Протоколы" => "Protocols";
        values_hint: "По одному в строке или через запятую." => "Enter one per line or separate with commas.";
        domains_hint: " Из ссылок сохранится только домен." => " Only the domain is kept from a URL.";

        // Settings
        general: "Основные" => "General";
        advanced: "Дополнительно" => "Advanced";
        appearance_language: "Внешний вид и язык" => "Appearance and language";
        saves_automatically: "Сохраняется автоматически" => "Saved automatically";
        theme: "Тема оформления" => "Theme";
        dark: "Тёмная" => "Dark";
        light: "Светлая" => "Light";
        wine: "Бордовая" => "Burgundy";
        system: "Системная" => "System";
        startup_window: "Запуск и окно" => "Startup and window";
        autostart: "Запускать при входе в систему" => "Start at sign-in";
        auto_connect: "Подключаться при запуске" => "Connect on startup";
        auto_connect_hint: "Используется последний выбранный сервер." => "Uses the last selected server.";
        close_to_tray: "Сворачивать в трей при закрытии" => "Minimize to tray on close";
        close_to_tray_hint: "Для полного выхода используйте меню значка Chuma Connect." => "To quit Chuma Connect, use the tray icon menu.";
        smooth_transitions: "Плавные переходы" => "Smooth transitions";
        motion_hint: "Анимации в Chuma Connect работают независимо от настроек Windows." => "Animations in Chuma Connect are independent of Windows settings.";
        hide_addresses: "Скрывать адреса" => "Hide addresses";
        hide_addresses_hint: "Маскировать адреса серверов и источников в списках." => "Mask server and source addresses in lists.";
        disconnect_for_network: "Отключитесь, чтобы изменить сетевые параметры." => "Disconnect to change network settings.";
        proxy_vpn: "Прокси и VPN" => "Proxy and VPN";
        reset_network_hint: "Сразу восстановить исходные параметры сети и проверок." => "Restore the default network and test settings immediately.";
        local_port: "Локальный порт" => "Local port";
        local_port_hint: "HTTP и SOCKS5 на 127.0.0.1" => "HTTP and SOCKS5 on 127.0.0.1";
        first_hop: "Первый сервер цепочки" => "First hop";
        first_hop_hint: "Сначала трафик идёт через этот сервер, затем через выбранный на главной странице." => "Traffic goes through this server first, then through the server selected on the home screen.";
        no_chain: "Без цепочки" => "No chain";
        sniff: "Определять домены по трафику" => "Detect domains from traffic";
        sniff_hint: "Для маршрутизации по домену в режиме TUN." => "Use detected domains for routing in TUN mode.";
        dns_tun: "DNS и адаптер TUN" => "DNS and TUN adapter";
        check_tun: "Проверить TUN" => "Check TUN";
        run_as_admin: "Для создания виртуального адаптера откройте Chuma Connect от имени администратора." => "Run Chuma Connect as administrator to create the virtual adapter.";
        dns_hint: "Для разрешения адреса самого VPN-сервера используется системный DNS." => "System DNS resolves the VPN server’s own address.";
        google_dns: "Google · DoH через прокси" => "Google · DoH via proxy";
        cloudflare_dns: "Cloudflare · DoH через прокси" => "Cloudflare · DoH via proxy";
        system_dns: "Системный" => "System";
        custom_dns: "Свой · UDP через прокси" => "Custom · UDP via proxy";
        dns_server: "Сервер DNS" => "DNS server";
        ip_hint: "IPv4 или IPv6" => "IPv4 or IPv6";
        ipv6_tun: "IPv6 в TUN" => "IPv6 in TUN";
        ipv6_hint: "Добавить IPv6-адрес виртуальному адаптеру. По умолчанию включён только IPv4." => "Add an IPv6 address to the virtual adapter. Only IPv4 is on by default.";
        strict_route: "Строгая маршрутизация TUN" => "Strict TUN routing";
        strict_hint: "Применять системные ограничения маршрутов при работающем туннеле." => "Enforce system routing restrictions while the tunnel is active.";
        stack: "Стек TUN" => "TUN stack";
        mtu_range: "1280–9000 байт" => "1280–9000 bytes";
        tests_updates: "Проверки и обновления" => "Tests and updates";
        verify_connection: "Проверять доступ при подключении" => "Verify connectivity on connect";
        verify_hint: "Запрос к тестовому адресу через выбранный сервер." => "Request the test URL through the selected server.";
        test_url: "Адрес проверки" => "Test URL";
        test_url_hint: "Укажите адрес, который отвечает кодом 2xx." => "Use a URL that returns a 2xx status code.";
        timeout: "Время ожидания" => "Timeout";
        timeout_hint: "Для одного подключения, запроса или загрузки тестового файла." => "Applies to each connection, request or test file download.";
        concurrency: "Одновременные проверки" => "Concurrent tests";
        concurrency_hint: "Для TCP. Через URL проверяем до трёх серверов сразу, скорость измеряем по очереди." => "For TCP tests. URL tests run up to three at a time. Speed tests run one at a time.";
        proxy_updates: "Обновлять подписки через прокси" => "Refresh subscriptions via proxy";
        proxy_updates_hint: "Если прокси отключён, загрузка будет отложена." => "Refreshes are deferred until the proxy is connected.";
        allow_insecure: "Разрешить профили без проверки TLS" => "Allow profiles without TLS verification";
        insecure_hint: "Небезопасно. Оставьте выключенным, если провайдер не требует обратного." => "This is unsafe. Leave it off unless your provider requires it.";
        backup: "Резервная копия" => "Backup";
        backup_content: "Подписки, серверы и настройки" => "Subscriptions, servers and settings";
        backup_format: "Переносимый файл .chuma, защищённый паролем." => "A portable, password-protected .chuma file.";
        open: "Открыть" => "Open";
        components: "Компоненты" => "Components";
        xray_hint: "Дополнительное ядро для XHTTP и конфигураций Xray." => "Additional core for XHTTP and Xray configurations.";
        available: "Доступно" => "Available";
        not_found: "Не найдено" => "Not found";
        tun_permissions: "Права для TUN" => "TUN permissions";
        admin: "Администратор" => "Administrator";
        standard_user: "Обычный пользователь" => "Standard user";
        storage: "Хранилище" => "Storage";

        // Sources
        refresh_all: "Обновить все" => "Refresh all";
        auto_refresh_off: "Автообновление выключено" => "Auto-refresh is off";
        on_device: "На этом устройстве" => "On this device";
        refresh_subscription: "Обновить подписку" => "Refresh subscription";
        edit_group: "Изменить группу" => "Edit group";
        remove_group: "Удалить группу" => "Delete group";
        expired: "Истекла" => "Expired";
        expires: "До" => "Expires";
    }

    messages! {
        connections(count): "Соединений — {count}" => "Connections — {count}";
        total(value): "Всего {value}" => "Total {value}";
        rate(value): "{value}/с" => "{value}/s";
        delete_group_hint(name): "Из списка исчезнет группа «{name}» вместе с её серверами. Подписка у провайдера останется активной." => "This will remove “{name}” and its servers from Chuma Connect. Your subscription with the provider will stay active.";
        delete_servers_hint(count): "Будет удалено — {count}. Серверы из подписок могут вернуться при следующем обновлении." => "This will remove {count}. Servers from subscriptions may return on the next refresh.";
        every_hours(n): "Раз в {n} ч" => "Every {n} h";
        replace_link_hint(name): "Новая ссылка для группы «{name}». Перед заменой вы увидите список серверов." => "New link for “{name}”. Review the servers before replacing the link.";
        more_items(count): "И ещё {count}" => "And {count} more";
        import_summary(skipped, duplicates): "Пропущено — {skipped} · повторов — {duplicates}" => "Skipped — {skipped} · duplicates — {duplicates}";
        latency_ms(n): "{n} мс" => "{n} ms";
        selected_servers(count): "В выборке — {count}." => "{count} selected.";
        response_ms(ms): "{ms} мс" => "{ms} ms";
        next_server(server): "После отключения будет выбран сервер «{server}»." => "“{server}” will be selected after you disconnect.";
        selected(count): "Выбрано — {count}" => "Selected — {count}";
        test_progress(tested, total, passed): "Проверено {tested} из {total} · ответили {passed}" => "Tested {tested} of {total} · {passed} responded";
        show_more(count): "Показать ещё · осталось {count}" => "Show more · {count} remaining";
        select_server(name): "Отметить {name}" => "Select {name}";
        favorite_name(name): "Избранное · {name}" => "Favorite · {name}";
        actions_for(name): "Действия · {name}" => "Actions · {name}";
        update_title(v): "Доступна Chuma Connect {v}" => "Chuma Connect {v} is available";
        new_version(version): "Доступна версия {version}." => "Version {version} is available.";
        downloading(percent): "Загрузка · {percent}%" => "Downloading · {percent}%";
        rule_summary(index, condition): "Правило {index} · {condition}" => "Rule {index} · {condition}";
        rule_action(index): "Действие · правило {index}" => "Action · rule {index}";
        remove_named(name): "Убрать {name}" => "Remove {name}";
        add_named(name): "Добавить «{name}» по имени" => "Add “{name}” by name";
        seconds(n): "{n} с" => "{n} s";
        refresh_hours(hours): "Каждые {hours} ч" => "Every {hours} h";
        skipped(count): "Пропущено — {count}" => "Skipped — {count}";
        quota(used, total): "{used} из {total}" => "{used} of {total}";
    }
}

impl Labels for Language {
    fn language(self) -> Language {
        self
    }
}

// Errors from WebView2 or a native command may arrive between two renders.
// Resolve only known messages. Never search or replace text in imported data.
pub(super) fn feedback(language: Language, message: &str) -> &str {
    if language == Language::Russian {
        return message;
    }
    match message {
        "Ошибка проверки обновлений." => "Couldn’t check for updates.",
        "Ошибка установки обновления." => "Couldn’t install the update.",
        "Ошибка операции." => "Operation failed.",
        "Нет связи с приложением Chuma Connect." => {
            "Can’t reach Chuma Connect."
        }
        "Нет ответа от приложения." => "No response from the app.",
        "Ошибка чтения данных Chuma Connect." => {
            "Couldn’t read data from Chuma Connect."
        }
        "Не удалось получить список приложений." => {
            "Couldn’t load the app list."
        }
        "Не удалось сохранить копию." => "Couldn’t save the backup.",
        "Копия сохранена." => "Backup saved.",
        "Не удалось скопировать. Выделите текст и нажмите Ctrl+C." => {
            "Couldn’t copy. Select the text and press Ctrl+C."
        }
        "Скопировано в буфер обмена." => "Copied to clipboard.",
        "Не удалось прочитать буфер. Нажмите Ctrl+V в поле импорта." => {
            "Couldn’t read the clipboard. Press Ctrl+V in the import field."
        }
        "В буфере обмена нет текста." => "No text on the clipboard.",
        "Файл слишком большой." => "The file is too large.",
        "Не удалось прочитать файл." => "Couldn’t read the file.",
        "Ошибка распознавания QR-кода." => "Couldn’t read the QR code.",
        "Файл должен быть сохранён в UTF-8." => "Save the file in UTF-8.",
        "Выберите файлы .exe без запятых и точек с запятой в имени." => {
            "Select .exe files without commas or semicolons in their names."
        }
        "Список приложений недоступен. Выберите файл .exe." => {
            "The app list is unavailable. Choose an .exe file."
        }
        "Не удалось открыть список программ." => {
            "Couldn’t open the app list."
        }
        "Для вставки вернитесь в окно Chuma Connect." => {
            "Return to Chuma Connect to paste."
        }
        "Не удалось прочитать буфер обмена." => {
            "Couldn’t read the clipboard."
        }
        "В буфере обмена некорректный текст." => {
            "The clipboard contains invalid text."
        }
        "Размер подписки превышает 8 МБ." => {
            "The subscription exceeds 8 MB."
        }
        "Буфер обмена занят. Повторите вставку." => {
            "The clipboard is busy. Try pasting again."
        }
        "Слишком большой запрос." => "The request is too large.",
        "Неизвестный запрос к клиенту." => "Unknown client request.",
        "Дождитесь завершения обновления Chuma Connect." => {
            "Wait for Chuma Connect to finish updating."
        }
        "Не удалось изменить автозапуск." => {
            "Couldn’t change the startup setting."
        }
        "Ошибка чтения ответа." => "Couldn’t read the response.",
        "Внутренняя ошибка рабочего потока." => {
            "Internal worker error."
        }
        "Превышен размер файла." => "The file exceeds the size limit.",
        "Некорректный архив." => "Invalid archive.",
        "Неверный формат резервной копии." => "Invalid backup format.",
        "Для резервной копии выберите расширение .chuma." => {
            "Use the .chuma extension for backups."
        }
        "Выберите новое имя файла и папку с правом записи." => {
            "Choose a new file name and a folder you can write to."
        }
        "Не удалось записать резервную копию." => {
            "Couldn’t write the backup."
        }
        "Обновление уже загружается." => {
            "An update is already downloading."
        }
        "Не удалось подготовить проверку обновлений." => {
            "Couldn’t prepare the update check."
        }
        "Не удалось проверить обновления на GitHub. Повторите позже." => {
            "Couldn’t check GitHub for updates. Try again later."
        }
        "В релизе нет подходящего установщика Chuma Connect." => {
            "This release has no compatible Chuma Connect installer."
        }
        "Подключение изменилось. Проверьте его состояние и повторите попытку." => {
            "The connection changed. Check its status and try again."
        }
        "Не удалось отключиться от сервера. Установка отменена." => {
            "Couldn’t disconnect from the server. Installation canceled."
        }
        "Дождитесь завершения проверок и обновления подписок." => {
            "Wait for tests and subscription updates to finish."
        }
        "Сначала проверьте доступную версию Chuma Connect." => {
            "Check for a newer version of Chuma Connect first."
        }
        "Не удалось загрузить обновление или подтвердить его подпись. Установка отменена." => {
            "Couldn’t download the update or verify its signature. Installation canceled."
        }
        "Не удалось запустить установщик. Проверьте права Windows и повторите попытку." => {
            "Couldn’t start the installer. Check your Windows permissions and try again."
        }
        _ => message,
    }
}
