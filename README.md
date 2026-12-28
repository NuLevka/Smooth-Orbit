<p align="center"><img src="docs/logo.png" width="92" alt="Smooth Orbit"></p>
<h1 align="center">Smooth Orbit</h1>
<p align="center">Модульная плавающая панель задач и док для Windows 11 · x64 · v1.0.5</p>
<p align="center">
  <img src="https://img.shields.io/badge/Windows-11%20x64-0078D4?style=flat-square" alt="Windows 11 x64">
  <img src="https://img.shields.io/badge/Release-v1.0.5-FF791A?style=flat-square" alt="Release v1.0.5">
  <img src="https://img.shields.io/badge/License-GPL--3.0-4C8DFF?style=flat-square" alt="GPL-3.0">
</p>
<p align="center">
  <a href="https://github.com/NuLevka/Smooth-Orbit/releases/latest/download/Smooth-Orbit-Standard.zip"><b>Скачать Standard</b></a>
  ·
  <a href="https://github.com/NuLevka/Smooth-Orbit/releases/latest/download/Smooth-Orbit-Enhanced.zip"><b>Скачать Enhanced</b></a>
  ·
  <a href="CHANGELOG.md">Что нового</a>
</p>

<p align="center"><img src="docs/dock.png" alt="Панель Smooth Orbit с виджетами"></p>

<details>
<summary><b>English overview</b></summary>

**Smooth Orbit** is an independent GPL-3.0 fork of [Smooth](https://github.com/fursonek/smooth) by **Nulevka** for Windows 11 x64. It replaces or complements the taskbar with floating glass islands: centered app dock, dynamic pill (media/timer/notifications/2FA codes), independent system meters (RAM, CPU, GPU, Network, Disk), AI usage rings & 7-day chart, clipboard stash, **Halo Battery** peripheral monitor, built-in **LocalSend v2** two-way file transfer, unified RGB/HEX accent picker, and draggable settings.

- **Standard** (`Smooth-Orbit-Standard.zip`) — standalone desktop panel with all core features, LocalSend v2, and optional Incy VPN integration.
- **Enhanced** (`Smooth-Orbit-Enhanced.zip`) — everything in Standard plus optional **Syncthing** launcher and guides (`LAN.txt`, `Server.txt`) for building a private cross-device **AI-Memory** (Obsidian + Syncthing) vault for AI coding assistants.
- **Install**: download a ZIP from [Releases](https://github.com/NuLevka/Smooth-Orbit/releases/latest), verify its SHA-256 against `SHA256SUMS.txt`, extract into a clean folder, and run `Install.cmd` (no admin rights required). Full setup commands, firewall rules, and update safety table are below.
- **Attribution**: based on [fursonek/smooth](https://github.com/fursonek/smooth). Source and build instructions: [BUILD.md](BUILD.md) · [NOTICE.md](NOTICE.md).

</details>

---

## Что это и зачем

**Smooth Orbit** — современная модульная панель для **Windows 11 x64**, написанная на Rust (Direct2D / DirectComposition). Она заменяет штатную панель задач (или работает рядом с ней) и собирает в одном аккуратном ряду всё, что обычно разбросано по десяти разным программам и окнам:

- запуск и переключение приложений, поиск и калькулятор прямо по нажатию `Win`;
- мониторинг железа и расхода лимитов ИИ без открытия диспетчера задач и браузера;
- мгновенная отправка и приём файлов с телефона по Wi-Fi (**LocalSend v2**);
- быстрая история буфера обмена, скриншоты, таймеры фокуса, погода, календарь и заряд беспроводной периферии.

Это независимый форк [Smooth](https://github.com/fursonek/smooth) от **Nulevka** под лицензией [GPL-3.0](LICENSE) — спасибо `fursonek` и контрибьюторам оригинального проекта. Подробная история и список отличий: [NOTICE.md](NOTICE.md) и [CHANGELOG.md](CHANGELOG.md).

---

## Из чего состоит панель (что за что отвечает)

Каждый блок — отдельный островок. Их можно включать, скрывать, перетаскивать мышью по панели и **закреплять в нужной позиции по ПКМ**.

| Островок / функция | Для чего нужен и как работает |
| --- | --- |
| **Капсула (Pill)** | Умный центр событий: показывает текущий трек и обложку (если ничего не играет — может сам прятаться), таймер фокуса, громкость, уведомления, одноразовые коды входа и свежие скриншоты. Клик открывает главную панель. |
| **Док приложений + «Пуск»** | Закреплённые и открытые окна, превью при наведении, белый знак Windows. По нажатию `Win` открывается быстрый поиск программ и файлов (поддерживает **Everything**), встроенный калькулятор, `timer 10` и быстрые запросы (`yt`, `gh`, `wiki`, `maps`). |
| **Системный виджет** | Независимые датчики **RAM, CPU, GPU, Сеть и Диски** плюс опциональная **температура CPU и GPU** (`Выкл` / `В плашке` / `Везде`). Можно показывать в одном общем островке или раздельно, менять порядок блоков, число колонок (`Авто` / `1` / `2` / `3`), стиль (`Компактный` / `Стандарт` / `Подробный`), масштаб и размер окна. |
| **Лимиты ИИ** | Кольца остатка лимитов для установленных у тебя ИИ-инструментов (**Codex**, **Claude Code**, **T3 Code**, пользовательские JSON/HTTPS-источники). Поддерживает двойные кольца (**5 ч + 7 д**), фирменные цвета, монохромные логотипы внутри колец, красную подсветку при остатке ≤ 20% и **7-дневный график расхода токенов**. |
| **LocalSend v2** | Двусторонняя передача файлов по локальной сети между **Windows, macOS, Android и iOS**. Включи **«Видимость ПК»** — другие устройства увидят компьютер, файлы приходят в `Загрузки` с подтверждением и без перезаписи одноимённых файлов. Если перетащить файлы на значок — откроется отправка и конвертация форматов через **Circularity**. |
| **Stash (буфер обмена)** | История скопированного текста, картинок, файлов и скриншотов с поиском и закреплением (пароли из менеджеров пропускаются). В базовом профиле выключен до ручного включения в «Конфиденциальности». |
| **Halo Battery** | Заряд всех подключённых беспроводных устройств (мыши, гарнитуры, геймпады DualSense / Xbox) прямо на панели (можно встроить внутрь островка статуса) с прогнозом времени до разрядки и **до 100% зарядки**. Спящие дубликаты DualSense из трея отфильтровываются автоматически. |
| **Статус и планировщик** | Погода (Open-Meteo), Wi-Fi, звук с микшером приложений, батарея ноутбука, часы, приватный календарь `.ics`, задачи, заметки и быстрые настройки (`Win + A`). |
| **Оформление и гибкость** | В **«Оформлении»** — **единая карточка цвета**: авто-акцент из обоев (`A`), цвет Windows (`W`), 8 пресетов, живой индикатор HEX, кнопка **«Палитра RGB»** (системная матрица) и ввод `#FF791A` или `255, 121, 26`. Окно настроек свободно **перетаскивается за заголовок**. |

<p align="center"><img src="docs/settings-look.png" alt="Настройки оформления и единая карточка акцентного цвета"></p>

<p align="center"><img src="docs/localsend.png" alt="Панель LocalSend — Windows, macOS, Android и iOS"></p>

---

## Standard vs Enhanced и нейропамять (AI-Memory)

Обе редакции собраны из одного дерева исходников и используют **один профиль** (`%LOCALAPPDATA%\SmoothOrbit`), поэтому между ними можно переходить без потери настроек.

| Возможность | Standard | Enhanced |
| --- | :---: | :---: |
| Вся панель, виджеты, датчики, единая RGB/HEX-палитра, лимиты ИИ | ✓ | ✓ |
| Двусторонняя передача файлов **LocalSend v2** и мост **Circularity** | ✓ | ✓ |
| Опциональная интеграция с **Incy VPN** (список серверов, пинг, запуск в трее) | По выбору | По выбору |
| Кнопка **Syncthing** и руководства для **LAN** и **VPS/VDS** (база **AI-Memory**) | — | По выбору |

### Зачем нужна редакция Enhanced: проект нейропамяти **AI-Memory**

Если ты работаешь с несколькими ИИ-агентами (**Codex**, **Antigravity**, **Claude Code**, **OpenCode** и др.) на разных устройствах (домашний ПК, ноутбук, телефон), то обычно каждый агент «забывает» контекст, а заметки разбросаны по разным чатам.

В **Enhanced** заложена связка **Syncthing + Obsidian** для создания твоей личной **нейропамяти (AI-Memory)**:
- **Obsidian** хранит единую базу знаний в обычных Markdown-файлах (`Identity/`, карточки проектов, `Handoff.md`, `Decisions/`, документация).
- **Syncthing** напрямую и с шифрованием синхронизирует эту папку (и общие скиллы агентов) между твоими устройствами **без стороннего облака** — либо напрямую в локальной сети ([LAN.txt](LAN.txt)), либо через **твой собственный VPS/VDS** как узел 24/7 ([Server.txt](Server.txt)).
- **Smooth Orbit (Enhanced)** добавляет кнопку быстрого доступа к панели Syncthing. Orbit **не** читает API-ключи, **не** поставляет чужих серверов и **не** требует чат-бота для настройки — все устройства и папки ты подтверждаешь сам в интерфейсе Syncthing.

---

## Установка и готовые команды PowerShell

### 1. Базовая установка (права администратора НЕ нужны)

1. Скачай **`Smooth-Orbit-Standard.zip`** или **`Smooth-Orbit-Enhanced.zip`** из [последнего релиза](https://github.com/NuLevka/Smooth-Orbit/releases/latest) (архив `Source code` нужен только для сборки из исходников).
2. Распакуй архив в **новую пустую папку** и закрой другие версии Smooth.
3. При желании проверь хэш (сравни с `SHA256SUMS.txt` из релиза) и сними метку Windows «из интернета» в **обычном PowerShell**:

```powershell
# Проверка SHA-256 (подставь имя скачанного файла)
Get-FileHash .\Smooth-Orbit-Standard.zip -Algorithm SHA256

# Снять блокировку SmartScreen с распакованных файлов (из папки архива)
Get-ChildItem -Recurse | Unblock-File
```

4. Запусти **`Install.cmd`**, отметь автозапуск и нужные модули (`Incy VPN`, `Syncthing`), нажми **«Установить и запустить»**.

> [!NOTE]
> **Про SmartScreen и Microsoft Defender (`!ml`):** бинарные файлы собираются открыто через **GitHub Actions (`windows-latest` / MSVC)** прямо из исходного кода этого репозитория, но пока не имеют платной коммерческой подписи. Поскольку панель использует перехват клавиш (`Win`, `Alt+Tab`), буфер обмена (Stash) и скрытие штатной панели задач, при первом запуске SmartScreen или облачная эвристика Defender (`!ml`, например `Bearfoos.A!ml`) иногда срабатывают ложно.
>
> Всегда сверяй SHA-256 архива с `SHA256SUMS.txt` на странице релиза (или собери EXE сам по [BUILD.md](BUILD.md)). Если Defender всё же помещает `smooth.exe` в карантин после проверки хэша, добавь папку `%LOCALAPPDATA%\Programs\SmoothOrbit` в исключения: *Безопасность Windows → Защита от вирусов и угроз → Управление настройками → Исключения*.

#### Что уже внутри архива (зависимости)

Smooth Orbit запускается на **чистой Windows 11 x64** без доустановки рантаймов — основные компоненты уже лежат в архиве:

- `bin/smooth.exe` — автономный нативный бинарник Windows 11 x64 (внешние DLL/рантаймы для самой панели не требуются).
- `bin/Silky/send.exe` — автономный модуль **LocalSend v2** (работает сразу; для приёма файлов от телефона/Mac нужно только открыть порт `53317` в брандмауэре — см. шаг 3).
- `bin/Silky/Silky.dll` (+ `.deps.json`, `.runtimeconfig.json`) — готовый мост конвертации для Circularity.
- `modules/servers.py` — скрипт списка серверов для опционального модуля Incy VPN.
- `Install.cmd`, `Install.ps1`, `SHA256SUMS`, базовый `config.toml` (+ `Syncthing.md`, `LAN.txt`, `Server.txt` в редакции Enhanced).

---

### 2. Необходимые и дополнительные программы (с прямыми ссылками)

> [!IMPORTANT]
> **Про VPN при скачивании:** для загрузки **Everything** (`voidtools.com`), части пакетов через `winget`, а также отдельных утилит и релизов GitHub в зависимости от региона и провайдера **может потребоваться включённый VPN**.

#### Базовый контур (рекомендуется поставить сразу, чтобы работали все основные фишки)

| Программа | Для чего нужна | Где скачать и как поставить |
| --- | --- | --- |
| **Everything** | Мгновенный поиск файлов по всему диску из «Пуска» (`Win`) | `winget install --id voidtools.Everything -e` · [voidtools.com](https://www.voidtools.com/) *(может потребоваться VPN)* |
| **LocalSend** | Приложение на телефон, Mac или второй ПК для двустороннего обмена с панелью | `winget install --id LocalSend.LocalSend -e` · [localsend.org](https://localsend.org/) · [GitHub Releases](https://github.com/localsend/localsend/releases) |
| **.NET Desktop Runtime 10** | Рантайм для моста конвертации `Silky.dll` | `winget install --id Microsoft.DotNet.DesktopRuntime.10 -e` · [dotnet.microsoft.com](https://dotnet.microsoft.com/download/dotnet/10.0) |
| **Circularity `v0.8.1`** | Конвертация PNG / WebP / PDF / MP4 / MP3 прямо в панели LocalSend | [GitHub v0.8.1](https://github.com/AtharvGogia/Circularity-for-Windows/releases/tag/v0.8.1) *(ставить в `%LOCALAPPDATA%\Programs\Circularity`, отключить автообновление внутри Circularity — см. таблицу обновлений ниже)* |
| **Halo Battery** | Заряд всех беспроводных мышей, гарнитур и геймпадов DualSense / Xbox + прогноз до 100% | [GitHub Releases](https://github.com/HeyOkay/HaloBattery/releases) · [halobattery.app](https://halobattery.app/) *(поставь `HaloBattery-*-setup.exe` и запусти — Orbit сам подхватит `%APPDATA%\HaloBattery\status.json`)* |

Установка базовых `winget`-пакетов одной командой (в **обычном PowerShell**):

```powershell
winget install --id voidtools.Everything -e
winget install --id LocalSend.LocalSend -e
winget install --id Microsoft.DotNet.DesktopRuntime.10 -e
```

#### Для редакции Enhanced (единая нейропамять AI-Memory)

| Программа | Для чего нужна | Где скачать и как поставить |
| --- | --- | --- |
| **Syncthing** | P2P-синхронизация папки `AI-Memory` между устройствами без стороннего облака | `winget install --id Syncthing.Syncthing -e` · [syncthing.net](https://syncthing.net/) · [GitHub Releases](https://github.com/syncthing/syncthing/releases) |
| **Obsidian** | Единая база знаний, карточек проектов и контекста ИИ-агентов | `winget install --id Obsidian.Obsidian -e` · [obsidian.md](https://obsidian.md/) |

```powershell
winget install --id Syncthing.Syncthing -e
winget install --id Obsidian.Obsidian -e
```

#### Дополнительно (по желанию)

- **Раскладка клавиатуры.** Рядом с часами виден язык активного окна. Нажми на код языка для перехода к настройкам Windows. Отключить индикатор можно в настройках панели.
- **Температура CPU.** Скачай [CPU-Temp.exe](https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.0.5/CPU-Temp.exe) отдельно для любой редакции. Запусти из своей учётной записи администратора, подтверди UAC и установку драйвера [PawnIO 2.2.0](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0), если его ещё нет. В системном виджете выбери «Температура ЦП» → «В плашке» или «Везде». Дополнительные приложения мониторинга не нужны.
  - Модуль запускается с повышенными правами при входе через Планировщик и каждые две секунды передаёт максимальную температуру датчиков CPU через HKCU. Через восемь секунд без обновления Orbit вернётся к доступным источникам HWiNFO64, MSI Afterburner, Core Temp или ACPI. Поддержка зависит от процессора и драйвера.
  - Для отключения запусти CPU-Temp.exe повторно и выбери «Нет». Путь к оставшейся папке будет показан после удаления задачи. PawnIO можно удалить отдельно через установленные приложения, если другие программы его не используют. Стандартная установка Orbit и автообновление не устанавливают модуль или драйвер.

- **Incy VPN** ([incy.cc](https://incy.cc/) · [GitHub Releases](https://github.com/INCY-DEV/incy-platforms/releases)) + **Python 3** (`winget install --id Python.Python.3.13 -e` · [python.org](https://www.python.org/downloads/)) — управление VPN и выбор серверов прямо с панели (установи клиент, добавь свой профиль, закрой Incy через трей, затем включи интеграцию в `Install.cmd`).
- **Microsoft PowerToys** (`winget install --id Microsoft.PowerToys -e` · [GitHub Releases](https://github.com/microsoft/PowerToys/releases)) — быстрый предпросмотр файлов (Peek) из результатов поиска.
- **PasteIntoFile `v5.6.2`** ([GitHub v5.6.2](https://github.com/eltos/PasteIntoFile/releases/tag/v5.6.2)) — быстрая вставка из буфера прямо в папку (положи `PasteIntoFile-5.6.2\PasteIntoFile.exe` рядом с `smooth.exe`).

---

### 3. Брандмауэр Windows для LocalSend v2 (чтобы телефон видел ПК)

Выполни в **PowerShell от имени администратора** (один раз после установки Smooth Orbit):

```powershell
$sendExe = "$env:LOCALAPPDATA\Programs\SmoothOrbit\Silky\send.exe"

New-NetFirewallRule -DisplayName "Smooth Orbit LocalSend (TCP 53317)" `
  -Direction Inbound -Action Allow -Protocol TCP -LocalPort 53317 `
  -Program $sendExe -Profile Private,Public

New-NetFirewallRule -DisplayName "Smooth Orbit LocalSend (UDP 53317)" `
  -Direction Inbound -Action Allow -Protocol UDP -LocalPort 53317 `
  -Program $sendExe -Profile Private,Public
```

После этого нажми на иконку волн на панели Smooth Orbit → включи **«Видимость ПК»**. Включай видимость только в доверенной Wi-Fi / LAN-сети. Если телефон всё равно не видит ПК — проверь, что оба устройства в одной подсети (не в гостевом Wi-Fi с изоляцией клиентов).

Чтобы позже удалить эти правила (от администратора):

```powershell
Get-NetFirewallRule -DisplayName "Smooth Orbit LocalSend (*" | Remove-NetFirewallRule
```

---

### 4. Быстрый автозапуск через Планировщик заданий (альтернатива `HKCU\Run`)

Мастер `Install.cmd` умеет добавлять автозапуск через реестр (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`). Если нужен максимально быстрый старт без задержки проводника (как на эталонной сборке), выполни в **обычном PowerShell**:

```powershell
$exe = "$env:LOCALAPPDATA\Programs\SmoothOrbit\smooth.exe"
$action = New-ScheduledTaskAction -Execute $exe -WorkingDirectory (Split-Path $exe)
$trigger = New-ScheduledTaskTrigger -AtLogOn -User "$env:USERDOMAIN\$env:USERNAME"
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero)
$principal = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Limited

Register-ScheduledTask -TaskName "SmoothOrbit-QuickStart" `
  -Action $action -Trigger $trigger -Settings $settings -Principal $principal -Force
```

Удалить задачу:

```powershell
Unregister-ScheduledTask -TaskName "SmoothOrbit-QuickStart" -Confirm:$false
```

---

### 5. Выход, обновление и удаление

- **Вернуть стандартную панель Windows:** ПКМ по панели → **«Выход»**.
- **Обновить Smooth Orbit:** встроенная кнопка **«Проверить обновления» / «Обновить сейчас»** в разделе `Настройки → О программе` (работает через публичные релизы GitHub, токен не нужен) **либо** скачать новый ZIP и снова запустить `Install.cmd` — настройки и закрепления сохранятся.
- **Полностью удалить:**

```powershell
& "$env:LOCALAPPDATA\Programs\SmoothOrbit\smooth.exe" --uninstall
```

*(Если подключал автозапуск Incy, сначала сними галочку в мастере `Install.cmd`. Профиль `%LOCALAPPDATA%\SmoothOrbit` удаляй только после резервной копии, если хочешь сбросить настройки.)*

---

## Что можно обновлять самостоятельно, а что — нет

Чтобы ничего случайно не сломать в контуре Smooth Orbit:

| Компонент | Можно обновлять сам? | Почему и на что смотреть |
| --- | :---: | --- |
| **Everything** | **Да, безопасно** | Стабильный IPC-интерфейс, обновления не влияют на поиск из «Пуска». |
| **LocalSend** (на телефоне / другом ПК) | **Да, безопасно** | Используется открытый протокол LocalSend v2 (TCP/UDP `53317`). |
| **Syncthing** | **Да, безопасно** | Открывается штатный веб-интерфейс `syncthing.exe browser`. |
| **Obsidian** | **Да, безопасно** | Работает с обычными Markdown-файлами в твоей папке `AI-Memory`. |
| **Python 3** | **Да, безопасно** | Используется только стандартная библиотека (`sqlite3`, `json`, `socket`) в `servers.py`. |
| **.NET Desktop Runtime 10** | **Да, безопасно** | Минорные обновления рантайма обратно совместимы. |
| **PowerToys (Peek)** | **Да, безопасно** | Опциональный предпросмотр по пробелу/кнопке из поиска. |
| **Halo Battery** | **С осторожностью** | Smooth Orbit читает `status.json`, `history.json` и `day-history.json`. Если формат JSON изменится в мажорной версии — может потребоваться патч Smooth Orbit. |
| **Incy VPN** | **С осторожностью** | Интеграция опирается на `preferences.json`, `incy.db` и URI `incy://toggle`. Режим TUN и Hiddify не поддерживаются. |
| **Circularity** (`v0.8.1`) | **Не обновлять вслепую** | Мост `Silky.dll` обращается к внутренним классам `Circularity.Engine.*` через reflection. Отключи автообновление внутри Circularity — мажорное обновление может сломать конвертацию до выхода обновления `Silky.dll` ([Circularity v0.8.1](https://github.com/AtharvGogia/Circularity-for-Windows/releases/tag/v0.8.1)). |
| **Smooth Orbit** (не путать с оригиналом!) | **Только из `NuLevka/Smooth-Orbit`** | **Не ставь поверх оригинальный `fursonek/smooth`** — он перезапишет панель и удалит все функции Orbit (виджеты, LocalSend v2, RGB-карточку, Halo Battery, AI-график). Обновляйся только кнопкой в «О программе» или из релизов этого репозитория. |

---

## Приватность и безопасность

- **Без аккаунтов, телеметрии и скрытых запросов.** Профиль, заметки, история буфера и экранное время лежат локально в `%LOCALAPPDATA%\SmoothOrbit`.
- **Локальный приём файлов** выключен по умолчанию, принимает только адреса из локальной/приватной сети, проверяет размер и имя файла (защита от path traversal и зарезервированных имён Windows) и всегда спрашивает подтверждение.
- **Автообновление** проверяет SHA-256 по `SHA256SUMS.txt` нативно через **Windows CNG (`BCrypt`)** в памяти до записи файла на диск, ограничивает загрузки доверенными HTTPS-доменами GitHub и распаковывает архив с проверкой **Zip-Slip**.
- **Подлинность сборок:** релизы собираются в GitHub Actions (`windows-latest` / MSVC) и заверяются **GitHub Artifact Attestation** (`gh attestation verify Smooth-Orbit-Standard.zip --repo NuLevka/Smooth-Orbit`). Политика подписи кода: [CODE_SIGNING.md](CODE_SIGNING.md).
- **В сеть уходит только то, что ты включил сам:** проверка публичных релизов GitHub, погода (Open-Meteo), добавленные `.ics`-календари и публичный график GitHub.
- Если включить 7-дневный график ИИ, Orbit локально (read-only) читает журналы совместимых ИИ-клиентов на этом ПК — наружу они не отправляются.

---

## Сборка, документация и обратная связь

- [BUILD.md](BUILD.md) — полная инструкция сборки из исходников (Rust, Go, .NET 10, Python)
- [CHANGELOG.md](CHANGELOG.md) — история версий
- [NOTICE.md](NOTICE.md) — происхождение форка и лицензии
- [CODE_SIGNING.md](CODE_SIGNING.md) — политика подписи кода и проверка `gh attestation verify`
- [Syncthing.md](Syncthing.md) · [LAN.txt](LAN.txt) · [Server.txt](Server.txt) — настройка синхронизации и AI-Memory
- [Сообщить об ошибке](https://github.com/NuLevka/Smooth-Orbit/issues) — приложи версию Windows, редакцию (`Standard` / `Enhanced`), масштаб экрана и шаги воспроизведения (не публикуй личные пути и конфиги).
