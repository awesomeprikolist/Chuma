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

Точные версии инструментов подготовки ресурсов и тестов указаны в `package-lock.json`. Node.js нужен для этих задач только разработчику.
