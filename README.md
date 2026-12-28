# Smooth Orbit 1.1.0

Открой **Smooth-Orbit-Setup.exe** и выбери Standard или Enhanced. В Enhanced добавлен Syncthing для автоматической синхронизации папок. Для перехода между редакциями запусти тот же установщик. В обеих редакциях есть раздел «Настройки → Модули».

- Встроены Halo Battery, Circularity, FFmpeg, LocalSend, предпросмотр, сохранение из буфера и портативный Everything. Для первого запуска Everything открой его страницу в «Модулях». Пока индекс недоступен, работает поиск Windows.
- CPU Temp устанавливается по выбору с подтверждением Windows. Интеграция Incy использует установленный клиент или загружает проверенный официальный архив с GitHub (150 МБ) по запросу. Нужна собственная подписка. При импорте через Orbit ссылка передаётся в аргументах запуска Incy. Если на ПК ведётся журнал команд, вводи ссылку в самом Incy.
- В разделе «Лимиты ИИ» можно подключить установленный и авторизованный agy. Gemini и Claude + GPT отображаются отдельно. Сведения аккаунтов в комплект не входят.
- ZIP Full остались для обновления и автономной установки. Компактные ZIP скачивают среду выполнения. Старые инструкции для 1.0.5 ниже относятся к предыдущей версии.

<p align="center"><img src="docs/logo.png" width="92" alt="Smooth Orbit"></p>
<h1 align="center">Smooth Orbit</h1>
<p align="center">Модульная плавающая панель задач и док для Windows 11 · x64 · v1.0.5</p>
<p align="center">
  <img src="https://img.shields.io/badge/Windows-11%20x64-0078D4?style=flat-square" alt="Windows 11 x64">
  <img src="https://img.shields.io/badge/Release-v1.0.5-FF791A?style=flat-square" alt="Release v1.0.5">
  <img src="https://img.shields.io/badge/License-GPL--3.0-4C8DFF?style=flat-square" alt="GPL-3.0">
</p>
<p align="center">
  <a href="https://github.com/NuLevka/Smooth-Orbit/releases/latest/download/Smooth-Orbit-Standard-Full.zip"><b>Скачать Standard</b></a>
  ·
  <a href="https://github.com/NuLevka/Smooth-Orbit/releases/latest/download/Smooth-Orbit-Enhanced-Full.zip"><b>Скачать Enhanced</b></a>
  ·
  <a href="CHANGELOG.md">Что нового</a>
</p>

<p align="center"><img src="docs/dock.png" alt="Панель Smooth Orbit с виджетами"></p>

<details>
<summary><b>English overview</b></summary>

**Smooth Orbit** is an independent GPL-3.0 fork of [Smooth](https://github.com/fursonek/smooth) by **Nulevka** for Windows 11 x64. It replaces or complements the taskbar with floating glass islands: centered app dock, dynamic pill (media/timer/notifications/2FA codes), independent system meters (RAM, CPU, GPU, Network, Disk), AI usage rings & 7-day chart, clipboard stash, **Halo Battery** peripheral monitor, built-in **LocalSend v2** two-way file transfer, unified RGB/HEX accent picker, and draggable settings.

- **Standard** (`Smooth-Orbit-Standard-Full.zip`) — standalone desktop panel with all core features, LocalSend v2, and optional Incy VPN integration.
- **Enhanced** (`Smooth-Orbit-Enhanced-Full.zip`) — everything in Standard plus bundled **Syncthing 2.2.0** and guides (`LAN.txt`, `Server.txt`) for building a private cross-device **AI-Memory** (Obsidian + Syncthing) vault for AI coding assistants.
- **Install**: download a ZIP from [Releases](https://github.com/NuLevka/Smooth-Orbit/releases/latest), verify its SHA-256 against `SHA256SUMS.txt`, extract into a clean folder, and run `Install.cmd` (optional CPU Temp requests elevation). Full setup commands, firewall rules, and update safety table are below.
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
| Двусторонняя передача файлов **LocalSend v2** и встроенная конвертация **Circularity** | ✓ | ✓ |
| Опциональная интеграция с **Incy VPN** (список серверов, пинг, запуск в трее) | По выбору | По выбору |
| Кнопка **Syncthing** и руководства для **LAN** и **VPS/VDS** (база **AI-Memory**) | — | По выбору |

### Зачем нужна редакция Enhanced: проект нейропамяти **AI-Memory**

Если ты работаешь с несколькими ИИ-агентами (**Codex**, **Antigravity**, **Claude Code**, **OpenCode** и др.) на разных устройствах (домашний ПК, ноутбук, телефон), то обычно каждый агент «забывает» контекст, а заметки разбросаны по разным чатам.

В **Enhanced** заложена связка **Syncthing + Obsidian** для создания твоей личной **нейропамяти (AI-Memory)**:
- **Obsidian** хранит единую базу знаний в обычных Markdown-файлах (`Identity/`, карточки проектов, `Handoff.md`, `Decisions/`, документация).
- **Syncthing** напрямую и с шифрованием синхронизирует эту папку (и общие скиллы агентов) между твоими устройствами **без стороннего облака** — либо напрямую в локальной сети ([LAN.txt](LAN.txt)), либо через **твой собственный VPS/VDS** как узел 24/7 ([Server.txt](Server.txt)).
- **Smooth Orbit (Enhanced)** добавляет кнопку быстрого доступа к панели Syncthing. Orbit **не** читает API-ключи, **не** поставляет чужих серверов и **не** требует чат-бота для настройки — все устройства и папки ты подтверждаешь сам в интерфейсе Syncthing.

---

## Обратная связь

[Предложить улучшение](https://github.com/NuLevka/Smooth-Orbit/issues/new?template=feature.yml) · [Сообщить об ошибке](https://github.com/NuLevka/Smooth-Orbit/issues/new?template=bug.yml) · [Приватно сообщить об уязвимости](https://github.com/NuLevka/Smooth-Orbit/security/advisories/new)

## Установка и состав пакетов

### 1. Установка

1. Скачай [Standard Full](https://github.com/NuLevka/Smooth-Orbit/releases/latest/download/Smooth-Orbit-Standard-Full.zip) или [Enhanced Full](https://github.com/NuLevka/Smooth-Orbit/releases/latest/download/Smooth-Orbit-Enhanced-Full.zip). Full работает без интернета. ZIP без Full нужен для совместимости с автообновлением 1.0.4. Он загружает `Orbit-Runtime.zip` с той же страницы релиза и проверяет его SHA-256. Вручную скачивать этот файл не нужно.
2. Сравни результат `Get-FileHash .\Smooth-Orbit-Standard-Full.zip -Algorithm SHA256` с `SHA256SUMS.txt`, подставив имя своего архива. Распакуй ZIP в пустую папку. Закрой другие редакции Smooth.
3. Запусти **Install.cmd** и выбери модули. Для самой панели достаточно обычных прав. Только при выборе CPU Temp установщик запрашивает повышение прав Windows для CPU Temp и драйвера [PawnIO 2.2.0](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0). Подтверждай запрос только для проверенного дистрибутива.
4. Температуру можно включить в «Настройки → Системный виджет → Температура ЦП». При отказе от UAC панель продолжит работу с доступными датчиками. Для повторной установки или удаления задания открой CPU Temp там же. Драйвер можно удалить через приложения Windows, если он больше никому не нужен.

### 2. Что в комплекте

| Компонент | Как работает |
| --- | --- |
| Halo Battery 2.1.1 | Включается в настройках панели. Внутренний процесс Silky опрашивает устройства через HaloBattery.Core, хранит историю в `%LOCALAPPDATA%\SmoothOrbit\HaloBattery` и завершается вместе с панелью. Отдельная Halo не нужна. Если она уже работает, включи в ней запись status.json или закрой её и переключи Halo в Orbit. |
| Circularity 0.8.1 | Перетащи файл в LocalSend и выбери формат. Движок, FFmpeg и среда .NET включены. Конвертация документов Office в PDF требует установленного Word, Excel или PowerPoint. |
| CPU Temp | Устанавливается по желанию из комплекта Orbit. При входе пользователя Планировщик запускает модуль с повышенными правами. Он читает датчики через LibreHardwareMonitor и PawnIO. Поддержка зависит от процессора. Через восемь секунд без обновления Orbit проверяет HWiNFO64, MSI Afterburner, Core Temp и ACPI. |
| LocalSend v2 | Приём и отправка уже работают на стороне Orbit. Клиент LocalSend нужен на другом устройстве. |
| Поиск, просмотр и буфер обмена | Поиск использует Windows и локальные папки. Everything ускоряет поиск, если уже запущен. Ctrl+Space показывает текст, изображения, папки или сведения о файле. Установленный PowerToys Peek имеет приоритет. Из буфера в выбранную папку можно сохранить текст или PNG без перезаписи файлов. |
| Syncthing 2.2.0 | В Enhanced включи модуль и нажми его значок. При отсутствии прежней конфигурации запускается встроенный сервер с отдельным профилем. Существующую службу запускай как прежде. Папки и устройства подтверждаешь сам. Obsidian для синхронизации не требуется. |
| [Incy VPN](https://incy.cc/) | Опциональный клиент и свои профили нужны для подключения. Выбор серверов и проверка задержки встроены, Python не нужен. |

Индикатор языка открывает настройки Windows. Отключить его можно в настройках панели.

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
| **Syncthing** | **Да, безопасно** | Встроенная версия поставляется с Enhanced. Свою внешнюю копию обновляй отдельно. |
| **Obsidian** | **Да, безопасно** | Работает с обычными Markdown-файлами в твоей папке `AI-Memory`. |
| **PowerToys (Peek)** | **Да, безопасно** | Опциональный предпросмотр по пробелу/кнопке из поиска. |
| **Incy VPN** | **С осторожностью** | Интеграция опирается на `preferences.json`, `incy.db` и URI `incy://toggle`. Режим TUN и Hiddify не поддерживаются. |
| **Smooth Orbit** (не путать с оригиналом!) | **Только из `NuLevka/Smooth-Orbit`** | **Не ставь поверх оригинальный `fursonek/smooth`** — он перезапишет панель и удалит все функции Orbit (виджеты, LocalSend v2, RGB-карточку, Halo Battery, AI-график). Обновляйся только кнопкой в «О программе» или из релизов этого репозитория. |

---

## Приватность и безопасность

- **Без аккаунтов, телеметрии и скрытых запросов.** Профиль, заметки, история буфера и экранное время лежат локально в `%LOCALAPPDATA%\SmoothOrbit`.
- **Локальный приём файлов** выключен по умолчанию, принимает только адреса из локальной/приватной сети, проверяет размер и имя файла (защита от path traversal и зарезервированных имён Windows) и всегда спрашивает подтверждение.
- **Автообновление** проверяет SHA-256 по `SHA256SUMS.txt` нативно через **Windows CNG (`BCrypt`)** в памяти до записи файла на диск, ограничивает загрузки доверенными HTTPS-доменами GitHub и распаковывает архив с проверкой **Zip-Slip**.
- **Подлинность сборок:** релизы собираются в GitHub Actions (`windows-latest` / MSVC) и заверяются **GitHub Artifact Attestation** (`gh attestation verify Smooth-Orbit-Standard-Full.zip --repo NuLevka/Smooth-Orbit`). Политика подписи кода: [CODE_SIGNING.md](CODE_SIGNING.md).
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

## Управление модулями в 1.1.0

В разделе «Модули» отдельно переключаются LocalSend, видимость ПК, Circularity, предпросмотр, вставка из буфера в файл и Halo Battery. Отключение LocalSend сбрасывает согласие на приём. Уже начатые отправки и конвертации могут завершиться. «Файлы» управляет только значком. Запись истории буфера отключается в разделе конфиденциальности. Сохранённая история остаётся на диске.

В Enhanced Syncthing доступен и после установки со снятым флажком. Переключатель управляет кнопкой панели. Синхронизация запущенного сервера продолжается до его остановки в интерфейсе Syncthing. Аналогично, отключение интеграции Incy не разрывает соединение. Отключение вывода температуры не удаляет фоновое задание. Для управления им открой CPU Temp.
