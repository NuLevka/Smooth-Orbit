<div align="center">
<img src="docs/logo.png" width="84" alt="Smooth Orbit">

# Smooth Orbit

**Лёгкий модульный хаб и плавающая панель для Windows 11 x64**

[![Release](https://img.shields.io/github/v/release/NuLevka/Smooth-Orbit?style=flat-square&color=7aa2f7)](https://github.com/NuLevka/Smooth-Orbit/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/NuLevka/Smooth-Orbit/release.yml?style=flat-square&label=MSVC%20build)](https://github.com/NuLevka/Smooth-Orbit/actions/workflows/release.yml)
[![License](https://img.shields.io/badge/license-GPL--3.0-blue?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?style=flat-square)](https://github.com/NuLevka/Smooth-Orbit/releases/latest)
[![Provenance](https://img.shields.io/badge/provenance-Sigstore-34d399?style=flat-square)](CODE_SIGNING.md)

[**Скачать установщик (~2.5 МБ)**](https://github.com/NuLevka/Smooth-Orbit/releases/latest/download/Smooth-Orbit-Setup.exe) · [Что нового в 1.3.5](RELEASE_NOTES.md) · [Все выпуски](https://github.com/NuLevka/Smooth-Orbit/releases) · [Сообщить об ошибке](https://github.com/NuLevka/Smooth-Orbit/issues/new?template=bug.yml)

</div>

![Панель Smooth Orbit с едиными иконками Lucide](docs/dock.png)

**Smooth Orbit** объединяет приложения, поиск, предпросмотр, буфер обмена, передачу файлов, конвертер, датчики железа и заряд беспроводных устройств в одном плавающем интерфейсе.

Базовое ядро и установщик весят около **2.5 МБ**. Дополнительные функции выбираются при установке, **дозагружаются в один клик** в настройках или **удаляются**, освобождая место на диске.

## Установка

1. Скачай [Smooth-Orbit-Setup.exe](https://github.com/NuLevka/Smooth-Orbit/releases/latest/download/Smooth-Orbit-Setup.exe) (~2.5 МБ).
2. Выбери профиль **Лёгкий старт (~5 МБ)** или **Установить всё (~191 МБ)**, либо отметь каждый модуль и встроенный виджет отдельно.
3. После запуска открой **Настройки → Модули и фичи**, чтобы включать, дозагружать или удалять компоненты.

<p align="center"><img src="docs/installer.png" width="560" alt="Модульный установщик Smooth Orbit 1.3.5"></p>

## 6 независимых модулей

![Каталог модулей с дозагрузкой и управлением](docs/modules.png)

| Модуль | Пакет | Размер | Описание |
| --- | --- | --- | --- |
| **Ядро Orbit** | `Smooth-Orbit-Core.zip` | ~2.4 МБ | Панель, капсула, системные датчики и температура GPU, лимиты ИИ, буфер обмена, погода, календарь, поиск Windows и встроенный предпросмотр `Ctrl + Space` (картинки, папки, текст и код) + вставка из буфера в файл. |
| **Заряд устройств** | `Orbit-Battery.zip` | ~45 МБ | Отдельный модуль беспроводных мышей, гарнитур и геймпадов с прогнозом времени и защитой от скачков напряжения (без WPF и FFmpeg). |
| **Конвертер файлов** | `Orbit-Converter.zip` | ~95 МБ | Отдельный конвертер фото, PDF, Office, видео и аудио (FFmpeg) + предпросмотр обложек PDF. |
| **Передача файлов** | `Orbit-Transfer.zip` | ~3.2 МБ | Локальный обмен файлами (совместимо с LocalSend v2 на Windows, macOS, Android и iOS), своё имя ПК в сети. |
| **Ускоренный поиск** | `Orbit-Search.zip` | ~1.8 МБ | Фоновый индекс Everything 1.4.1 с отключёнными сторонними обновлениями и без лишних ярлыков. |
| **Температура CPU** | `Orbit-CpuTemp.zip` | ~54 МБ | Датчик процессора и официальный PawnIO 2.2.0 (права администратора запрашиваются отдельно). |
| **Синхронизация папок** | `Orbit-Sync.zip` | ~14 МБ | Изолированный Syncthing 2.2.0 для синхронизации между ПК и сервером. [Инструкция](Syncthing.md). |
| **Incy VPN** | По запросу | ~150 МБ | Внешний портативный клиент (можно указать уже установленный `incy.exe`). Нужна собственная подписка. |

Каждый загружаемый архив проверяется по **SHA-256** до распаковки. После установки вместо кнопки загрузки появляются живой переключатель и переход к настройкам.

## Передача файлов и Конвертер

| Передача файлов | Конвертер |
| --- | --- |
| ![Окно передачи файлов](docs/localsend.png) | ![Окно конвертера файлов](docs/converter.png) |
| Чистый интерфейс: видимость ПК, отправка файлов и шестерёнка настроек. Папка «Загрузки» находится в настройках модуля. | Компактный интерфейс с группами форматов, перетаскиванием файлов и быстрым переходом к настройкам. |

## Лимиты ИИ и оформление

| Лимиты ИИ | Оформление |
| --- | --- |
| ![Демонстрационные лимиты ИИ](docs/ai.png) | ![Настройки оформления](docs/settings-look.png) |
| Локальные источники Codex и Antigravity с русскими интервалами и ровными метками темпа. Gemini отображается отдельно от Claude + GPT при наличии авторизованного Antigravity CLI. Данные демонстрационные. | 4 сбалансированные группы настроек (3+3+3+2): «Лимиты ИИ» и «Погода и ленты» вынесены в «Расширения», возврат `Esc`, палитра RGB/HEX и плавные анимации. |

<details>
<summary>О программе и проверка обновлений</summary>

![Версия и обновления](docs/about.png)
</details>

## Безопасность и проверка сборок

- Профиль хранится в `%LOCALAPPDATA%\SmoothOrbit`. В дистрибутиве нет подписок, аккаунтов, ключей и телеметрии.
- Проверить контрольные суммы можно командой `Get-FileHash .\Smooth-Orbit-Setup.exe -Algorithm SHA256`, сравнив результат с `SHA256SUMS.txt`.
- Происхождение всех релизных файлов подтверждается **GitHub Artifact Attestations** (`gh attestation verify Smooth-Orbit-Setup.exe --repo NuLevka/Smooth-Orbit`).
- Все бинарники содержат полные Win32-метаданные, собираются через MSVC с `/DEBUG:NONE` и проверяются **Microsoft Defender**. Подробнее о подписи кода: [CODE_SIGNING.md](CODE_SIGNING.md).
- Для офлайн-установки и обновления с `1.0.5–1.2.0` доступны архивы `Smooth-Orbit-Standard-Full.zip` и `Smooth-Orbit-Enhanced-Full.zip`.

## Разработка и лицензии

[Сборка](BUILD.md) · [История версий](CHANGELOG.md) · [Политика безопасности](SECURITY.md) · [Подпись кода](CODE_SIGNING.md) · [Уведомления и лицензии](NOTICE.md)

Smooth Orbit — независимый форк [Smooth](https://github.com/fursonek/smooth) под лицензией [GPL-3.0-only](LICENSE).
