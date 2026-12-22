# Компоненты Chuma

Исходный код клиента распространяется по [GPL-3.0-or-later](../LICENSE). Названия проектов ниже обозначают используемые компоненты или ориентиры совместимости.

## Сетевое ядро

- [sing-box с изменениями проекта Throne](https://github.com/throneproj/sing-box/tree/fa289a3b5448), ревизия `fa289a3b5448`. Программа собирается отдельно из исходного кода. Условия приложены в `runtime/LICENSE`. Версия Go, SHA-256 исходных архивов и флаги сборки зафиксированы в `scripts/fetch-runtime.ps1`.
- [Xray-core 26.11.9](https://github.com/XTLS/Xray-core/releases/tag/v26.11.9), сборка для Windows x64. В поставке присутствует `runtime/LICENSE-Xray`.
- [cronet-go](https://github.com/SagerNet/cronet-go), библиотека `libcronet.dll` для зависимостей браузерного транспорта. Версия модуля `v0.0.0-20261213052827-e565c81beeef`. Условия в [cronet-go.txt](../licenses/cronet-go.txt).

## Интерфейс и ресурсы

- Окно построено на [Tauri](https://github.com/tauri-apps/tauri), интерфейс написан на Rust с [Yew](https://github.com/yewstack/yew). Зависимости зафиксированы в `Cargo.lock`.
- В GNU-сборку входит Microsoft WebView2Loader из пакета Microsoft.Web.WebView2 версии 1.0.3800.47. См. [лицензию](../licenses/WebView2-LICENSE.txt) и [уведомления](../licenses/WebView2-NOTICE.txt). Установщик включает загрузчик Microsoft WebView2 для компьютеров, где среда отсутствует.
- Интерфейсный шрифт Manrope Variable с кириллицей поставляется локально. См. [SIL Open Font License](../licenses/Manrope-OFL.txt).
- Для надписи Chuma используется установленный в Windows Priestacy или включённый в поставку Allison. См. [лицензию Allison](../licenses/Allison-OFL.txt). Priestacy в публичную сборку и репозиторий не входит. Для его встраивания в собственную сборку нужна соответствующая лицензия.
- Установщик собран средствами [Tauri и NSIS](https://v2.tauri.app/distribute/windows-installer/). Обновления проверяет [модуль Tauri Updater](https://v2.tauri.app/plugin/updater/). Открытый ключ встроен в приложение.
- Значки подготовлены из [Lucide](https://lucide.dev/) по [лицензии ISC](../licenses/lucide-ISC.txt). Изображения флагов подготовлены из [flag-icons](https://github.com/lipis/flag-icons) по [лицензии MIT](../licenses/flag-icons-MIT.txt).
- Иллюстрация на главной странице и миниатюры разделов созданы для проекта встроенным ImageGen. В окне нет загрузки внешних картинок или веб-шрифтов. Символ приложения находится в `assets/chuma.svg` исходного архива.

## Bypass Russia

Профиль следует [набору правил Throne](https://github.com/throneproj/routeprofiles/blob/c0b4aafeda58d85bb607c7895f39dcdeb3e943ba/Bypass_Russia.json). Источники указаны в [каталоге Throne](https://github.com/throneproj/routeprofiles/blob/rule-set/srslist.h). Данные распространяются под GPL-3.0, текст лицензии находится в [LICENSE](../LICENSE). В `crates/engine/src/bypass-russia.json` хранятся открытые списки в формате inline. Исходные SRS преобразованы командой `sing-box rule-set decompile` без изменения правил. Для обновления проверьте источники, замените массивы `rules` и запустите тесты `russia_preset`.

| Набор и источник | SHA-256 исходного SRS |
| --- | --- |
| [geoip-ru · MetaCubeX](https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/sing/geo/geoip/ru.srs) | `0d084f49ccfabc3533ec655341e6b6ec04f403a9140fb667d11d5fcac2fba330` |
| [geosite-ru · Hiddify](https://raw.githubusercontent.com/hiddify/hiddify-geo/rule-set/country/geosite-ru.srs) | `65820349884e646cb2b63739193f5ac9b10560c1e758208bb913729ba4da8194` |
| [geosite-category-ru · MetaCubeX](https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/sing/geo/geosite/category-ru.srs) | `3d442bb975b49f4e02767f936bb9dfba8b05f3018e03decee86b47571eab6cb6` |
| [geosite-ru-available-only-inside · Runet Freedom](https://raw.githubusercontent.com/runetfreedom/russia-v2ray-rules-dat/release/sing-box/rule-set-geosite/geosite-ru-available-only-inside.srs) | `367afcc91be1290d80c0fd346a166fe6ea31e8050f3567362bf7aad361fbbef1` |

## Инструменты

Точные версии инструментов подготовки ресурсов и тестов указаны в `package-lock.json`. Node.js нужен для этих задач только разработчику.
