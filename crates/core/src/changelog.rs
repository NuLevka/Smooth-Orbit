//! Built-in release history (patch notes) and SemVer comparison helpers.

pub struct Note {
    pub version: &'static str,
    pub build: &'static str,
    pub date: &'static str,
    pub kind: &'static str,
    pub title_en: &'static str,
    pub title_ru: &'static str,
    pub added_en: &'static [&'static str],
    pub added_ru: &'static [&'static str],
    pub improved_en: &'static [&'static str],
    pub improved_ru: &'static [&'static str],
    pub fixed_en: &'static [&'static str],
    pub fixed_ru: &'static [&'static str],
}

pub fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().map(|p| p.parse().ok()).unwrap_or(Some(0))?;
    Some((major, minor, patch))
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

pub const NOTES: &[Note] = &[
    Note {
        version: "1.8.0",
        build: "1.8.0",
        date: "2026-12-31",
        kind: "Minor",
        title_ru: "Полка, OLED и стабильные вкладки",
        title_en: "Clipboard shelf, OLED dimming and stable tabs",
        added_ru: &[
            "Полка закреплённых файлов и текста в Win+V.",
            "Затемнение панели OLED при простое и восстановление таймера после перезапуска.",
            "В карточке плеера появился ползунок громкости: он управляет приложением, которое играет музыку, а если его не удалось определить — общей громкостью.",
        ],
        added_en: &[
            "A shelf for pinned files and text in Win+V.",
            "Idle OLED dimming and timer restoration after restart.",
            "The player card has a volume slider for the app playing the track, falling back to system volume.",
        ],
        improved_ru: &["Проценты громкости и яркости, микшер всех активных аудиовыходов и оценка заряда по сессиям."],
        improved_en: &["Volume and brightness percentages, mixing across active outputs and battery estimates from observed sessions."],
        fixed_ru: &["Верхние вкладки Диспетчера задач сохраняют вид при переходах.", "Исправлены утечки буфера обмена, пропуски копирования и восстановление графики и трея."],
        fixed_en: &["Task Manager tabs keep their appearance across pages.", "Fixed clipboard leaks and missed copies and improved graphics and tray recovery."],
    },
    Note {
        version: "1.7.5",
        build: "1.7.5",
        date: "2026-12-31",
        kind: "Patch",
        title_ru: "Сжатие файлов, изменение размера и оформление окон",
        title_en: "File compression, resizing and window styling",
        added_ru: &[
            "Мост горячих клавиш через UIPI внутри повышенного Диспетчера задач Orbit: Win + E, Win, Win + V, Win + A, Win + N, Win + B, Alt + Tab и Ctrl + Shift + Esc продолжают работать, даже когда активное окно запущено от имени администратора.",
            "Нативный перехват окон Проводника Windows (CabinetWClass) в ядре Smooth Orbit через IShellWindows: папки и «Этот компьютер» открываются в Orbit Files, а «Панель управления», «Корзина» и «Сеть» не затрагиваются.",
        ],
        added_en: &[
            "UIPI hotkey bridge inside elevated Orbit Task Manager keeps Win + E, Win, Win + V, Win + A, Win + N, Win + B, Alt + Tab and Ctrl + Shift + Esc working while elevated windows are focused.",
            "Native Explorer window redirection (CabinetWClass via IShellWindows) inside Smooth Orbit core opens folders and This PC in Orbit Files while leaving Control Panel, Recycle Bin and Network untouched.",
        ],
        improved_ru: &[
            "Настройка «Перехватывать окна Проводника» теперь реально работает в обеих редакциях без отдельного резидентного помощника.",
        ],
        improved_en: &[
            "Catch Explorer windows now works natively in both editions without an extra resident helper.",
        ],
        fixed_ru: &[
            "Устранён возврат Win + E к стандартному Проводнику Windows при открытом Диспетчере задач Orbit.",
        ],
        fixed_en: &[
            "Fixed Win + E falling back to native Windows Explorer when Orbit Task Manager was open.",
        ],
    },
    Note {
        version: "1.7.2",
        build: "1.7.2",
        date: "2026-12-31",
        kind: "Patch",
        title_ru: "Добровольная очистка старых версий и отдельный деинсталлятор",
        title_en: "Voluntary legacy cleanup and standalone uninstaller",
        added_ru: &[
            "Отдельная графическая утилита Smooth-Orbit-Uninstall.exe: два режима — «Очистить старый мусор» (без удаления Orbit и настроек) и «Полностью удалить Orbit» с добровольным удалением загруженных инструментов и config.toml.",
            "Переключатель «Очистить остатки старых версий Orbit» в установщике и автоматическая уборка устаревших временных папок, мёртвых задач и старых обёрток при обновлении.",
        ],
        added_en: &[
            "Standalone graphical Smooth-Orbit-Uninstall.exe with two modes: Clean legacy leftovers (keeps Orbit and settings) and Full uninstall with optional removal of downloaded tools and config.toml.",
            "Voluntary legacy cleanup toggle in Setup and safe cleanup of obsolete staging folders, legacy tasks and removed wrappers during upgrades.",
        ],
        improved_ru: &[
            "Кнопка удаления в «Приложениях Windows» и smooth.exe --uninstall теперь запускают графический деинсталлятор с полным откатом интеграций.",
        ],
        improved_en: &[
            "Windows Apps uninstall entry and smooth.exe --uninstall now launch the graphical uninstaller with full integration rollback.",
        ],
        fixed_ru: &[],
        fixed_en: &[],
    },
    Note {
        version: "1.7.1",
        build: "1.7.1",
        date: "2026-12-31",
        kind: "Patch",
        title_ru: "Полное встраивание Orbit Files и Диспетчера задач Orbit в Windows",
        title_en: "Full reversible Windows integration for Orbit Files and Orbit Task Manager",
        added_ru: &[
            "Встроенная утилита OrbitTaskMgrLauncher.exe с самовосстанавливающимся откатом: при включении заменяет системный taskmgr.exe для Ctrl+Alt+Del, Win+X и любых способов запуска.",
            "Кнопка «Встроить в систему (Ctrl + Alt + Del, Win + X)» на странице настроек Диспетчера задач Orbit (переносит модуль в Program Files, создаёт фоновую задачу Планировщика с правами администратора и включает перехват с полным откатом).",
        ],
        added_en: &[
            "Self-healing OrbitTaskMgrLauncher.exe redirects Ctrl+Alt+Del, Win+X and direct taskmgr.exe launches to Orbit Task Manager when enabled.",
            "One-click Integrate into Windows toggle on the Orbit Task Manager settings page (protected Program Files install, elevated logon preload task and fully reversible takeover).",
        ],
        improved_ru: &[
            "Ассоциация Orbit Files теперь охватывает не только папки и Win+E, но и диски (C:, D:, USB-накопители) с сохранением предыдущего обработчика.",
            "Автоматическое подключение Orbit Files при установке и полный автоматический откат системных интеграций при удалении модулей.",
        ],
        improved_en: &[
            "Orbit Files association now covers drives (C:, D:, USB) in addition to folders and Win+E while preserving the previous handler.",
            "Automatic Orbit Files association on install and full system integration rollback on module uninstall.",
        ],
        fixed_ru: &[],
        fixed_en: &[],
    },
    Note {
        version: "1.7.0",
        build: "1.7.0",
        date: "2026-12-31",
        kind: "Release",
        title_ru: "Стабилизация, Пуск по центру, предпросмотр по пробелу, права Диспетчера задач и иконки",
        title_en: "Stabilization, centered Start, Spacebar preview, elevated Task Manager and icons",
        added_ru: &[
            "Восстановлен быстрый предпросмотр файлов по пробелу в Orbit Files (запуск по требованию с автоматическим выходом после закрытия — 0 МБ в простое).",
            "Автоматический запуск Диспетчера задач Orbit с правами администратора (через защищённую установку с задачей Планировщика и мгновенным пробуждением либо штатный UAC с мягким откатом).",
            "Переключатель «Запускать от имени администратора» на странице Диспетчера задач Orbit.",
        ],
        added_en: &[
            "Restored fast on-demand Spacebar preview in Orbit Files (exits automatically on close with zero idle RAM).",
            "Automatic administrator launch for Orbit Task Manager via protected scheduled startup with instant wake or standard UAC with graceful fallback.",
            "Run as administrator toggle on the Orbit Task Manager settings page.",
        ],
        improved_ru: &[
            "Самостоятельные различимые иконки в единой дизайн-системе для Orbit Files (янтарная папка с орбитой) и Диспетчера задач Orbit (бирюзово-изумрудный пульс).",
            "Добавлены иконки в вспомогательные сборки OrbitBattery, OrbitConvert и CPU Temp; согласована версия 1.7.0 во всех компонентах.",
            "Изолировано пространство имён привилегированной службы Диспетчера задач Orbit.",
        ],
        improved_en: &[
            "Distinct icons within one design system for Orbit Files (amber orbit folder) and Orbit Task Manager (cyan-emerald pulse).",
            "Added icons to OrbitBattery, OrbitConvert and CPU Temp binaries and aligned version 1.7.0 everywhere.",
            "Isolated the Task Manager privileged service namespace.",
        ],
        fixed_ru: &[
            "Меню «Пуск» всегда открывается строго по горизонтальному центру экрана (по клику, Win и Ctrl+Esc) без сдвига влево.",
            "Устранена гонка PID при остановке процессов модулей (проверка пути и завершение по одному открытому дескриптору).",
            "Настройки Orbit Files (settings.toml) сохраняются в резервную копию при удалении модуля.",
            "Ручной запуск Orbit Files и Диспетчера задач больше не меняет настройки замены Проводника и Ctrl+Shift+Esc.",
            "Усилена проверка Everything.exe и OrbitTaskManager.exe перед повышением прав; добавлен SID пользователя в имя задачи автозапуска и ужесточена проверка ZIP-архивов.",
            "Исправлен сброс интервала фонового опроса Диспетчера задач при выключенной истории и убраны мёртвые ссылки в разделе «Приватность» Orbit Files.",
        ],
        fixed_en: &[
            "Start menu always opens horizontally centered on screen (via click, Win and Ctrl+Esc) without shifting left.",
            "Fixed PID reuse race when stopping module processes by reusing verified open handles.",
            "Backed up Orbit Files settings.toml before removing the module folder.",
            "Manual launch buttons no longer override Explorer or Ctrl+Shift+Esc replacement toggles.",
            "Hardened Everything.exe and OrbitTaskManager.exe checks before elevation, scoped QuickStart task name by user SID and tightened ZIP archive validation.",
            "Fixed Task Manager background refresh override when history is disabled and removed dead links from Orbit Files Privacy page.",
        ],
    },
    Note {
        version: "1.6.1",
        build: "1.6.1",
        date: "2026-12-30",
        kind: "Patch",
        title_ru: "Пуск по центру, точные лимиты ИИ и глубокая зачистка модулей",
        title_en: "Centered Start menu, accurate AI limits and deep module cleanup",
        added_ru: &[
            "Прямое чтение лимитов Codex через встроенный JSON-RPC без фонового PowerShell-моста (с резервным чтением самых свежих сессий по временным меткам).",
            "Двусторонняя синхронизация общих настроек между Smooth Orbit, Orbit Files и Диспетчером задач Orbit.",
            "Кнопки быстрого перехода к полным очищенным настройкам прямо внутри Orbit Files и Диспетчера задач Orbit.",
        ],
        added_en: &[
            "Native Codex quota reading over JSON-RPC without a background PowerShell bridge (falling back to newest session timestamps).",
            "Two-way sync of shared settings between Smooth Orbit, Orbit Files and Orbit Task Manager.",
            "Direct buttons to open the cleaned full settings inside Orbit Files and Orbit Task Manager.",
        ],
        improved_ru: &[
            "В Orbit Files удалены дублирующие панель, рабочий стол, быстрый поиск, дополнения, автообновления и упоминания исходного названия.",
            "В Диспетчере задач Orbit оставлены только нужные разделы (язык и тема, стартовая страница, права и датчики, плавность, история, правила процессов, перенос конфигурации); убраны компоненты рабочего стола/трея, автообновления, хоткей, AI-доступ, магазин плагинов и упоминания исходного названия.",
            "В разделе «Лимиты ИИ» пользовательские JSON-файлы теперь подписаны с указанием папки (например, SmoothCodex / limits.json) вместо безымянных «limits».",
            "Убраны оставшиеся упоминания сторонних названий в интерфейсе Smooth Orbit и истории изменений (юридическая атрибуция сохранена в NOTICE.md).",
        ],
        improved_en: &[
            "Removed duplicate dock, desktop replacement, quick search, add-ons, updater and upstream branding from Orbit Files.",
            "Trimmed Orbit Task Manager settings down to useful sections (language/theme, start page, privileges/sensors, motion, history, process rules, config transfer); removed desktop/tray monitors, updater, hotkey, AI access, plugin store and upstream branding.",
            "Custom JSON sources in AI limits now show their parent folder (e.g. SmoothCodex / limits.json) instead of unnamed \"limits\" rows.",
            "Removed remaining third-party names from Smooth Orbit UI and patch notes (legal attribution remains in NOTICE.md).",
        ],
        fixed_ru: &[
            "Меню «Пуск» теперь открывается строго по центру экрана по горизонтали (по клику, Win и Ctrl+Esc) без сдвига влево.",
            "Устранён призрачный Codex на панели при выключенном переключателе и дублирование двух иконок Codex (63% vs 0%) при включённом.",
            "Исправлен порядок выбора самой свежей записи лимитов Codex и добавлена защита от нечисловых значений (NaN/Infinity).",
        ],
        fixed_en: &[
            "Start menu now opens horizontally centered on screen (via click, Win and Ctrl+Esc) without shifting left.",
            "Fixed ghost Codex ring when the Codex toggle is off and duplicate Codex rings (63% vs 0%) when enabled.",
            "Fixed Codex session reading to compare actual limit timestamps and reject NaN/Infinity values.",
        ],
    },
    Note {
        version: "1.6.0",
        build: "1.6.0",
        date: "2026-12-30",
        kind: "Minor",
        title_ru: "Единое окно настроек, живой хот-релоуд и полная интеграция модулей",
        title_en: "Unified single settings, live hot-reload and deep module integration",
        added_ru: &[
            "Перенаправление всех точек входа в настройки из «Файлового менеджера» и «Диспетчера задач» (шестерёнка, боковая панель, Ctrl+,) прямо в единые настройки Orbit (--settings files / --settings taskmgr).",
            "Живой хот-релоуд темы, акцентного цвета, фона и языка в уже открытых окнах модулей при изменении настроек Orbit, обоев или темы Windows.",
            "Диспетчер задач Orbit открывается по Ctrl+Shift+Esc и из виджета. Системный диспетчер доступен через Ctrl+Alt+Del.",
        ],
        added_en: &[
            "Every Settings entry point in File manager and Task Manager (gear icon, sidebar, Ctrl+,) now opens Smooth Orbit's unified Settings directly (--settings files / --settings taskmgr).",
            "Live hot-reload of theme, accent color, backdrop and language in already-open module windows when Orbit settings, wallpaper or Windows theme changes.",
            "Open Orbit Task Manager with Ctrl+Shift+Esc or the system widget. Ctrl+Alt+Del still offers Windows Task Manager.",
        ],
        improved_ru: &[
            "Упрощены страницы настроек «Файловый менеджер» и «Диспетчер задач»: на виду только основные переключатели, остальное убрано под спойлер «Расширенные настройки».",
            "Вырезаны оставшиеся дублирующие инструменты, промо-полосы, баннеры обновлений, окна «Что нового», «Портативная версия» и сторонние названия в локализациях и метаданных.",
            "Отключён лишний фоновый процесс предпросмотра в «Файловом менеджере Orbit» (~50 МБ ОЗУ), предзагрузка «Диспетчера задач» выключена по умолчанию, вызовы PowerShell при управлении модулями заменены на нативный Win32 API.",
            "Пакет «Температура CPU» избавлен от зависимости WinForms и лишних языковых файлов (54,0 → 39,0 МБ), «Конвертер» — от лишних языковых ресурсов (105,2 → 99,6 МБ).",
        ],
        improved_en: &[
            "Streamlined File manager and Task Manager settings pages: only essential controls visible up front, power-user options tucked under an Advanced foldout.",
            "Removed remaining duplicate tools, promo strips, update badges, What's New/portable/star nag dialogs and third-party names from localizations and Win32 metadata.",
            "Disabled the redundant background preview daemon in Orbit Files (~50 MB RAM), turned Task Manager preload off by default, and replaced PowerShell process helpers with native Win32 APIs.",
            "Dropped WinForms and extra satellite resources from CPU Temp (54.0 -> 39.0 MB) and extra satellite resources from Converter (105.2 -> 99.6 MB).",
        ],
        fixed_ru: &[
            "Меню «Пуск» всегда открывается над кнопкой Windows в виджете приложений без перестроения панели и скрытия островков.",
            "Добавлены пропуск ключей и токенов в истории буфера обмена, блокировка небезопасных схем search/search-ms/ms-msdt из уведомлений, фильтр фантомных диалоговых окон, скрытие панели под Lossless Scaling, проброс Ctrl/Shift/Alt+громкость и устойчивые ключи закреплённых иконок трея.",
            "Исправлена синхронизация акцентного цвета при запуске модулей и при автоматическом выборе цвета из обоев или Windows.",
            "Ассоциация папок больше не затрагивает виртуальные разделы оболочки Windows.",
        ],
        fixed_en: &[
            "Start menu now always opens anchored to the Windows button inside the Apps island without rebuilding the bar or hiding other islands.",
            "Added clipboard secret/token skipping, blocked search/search-ms/ms-msdt notification links, filtered ghost file dialog proxies, hid the bar under fullscreen Lossless Scaling, passed through Ctrl/Shift/Alt+volume, and stabilized restarted tray pin keys.",
            "Fixed accent color sync when launching modules and when using automatic wallpaper or Windows accent colors.",
            "Folder association now targets Directory only and no longer hijacks virtual Windows shell folders.",
        ],
    },
    Note {
        version: "1.5.0",
        build: "1.5.0",
        date: "2026-12-30",
        kind: "Minor",
        title_ru: "Единая экосистема Orbit: встроенные настройки, синхронизация темы и быстрый старт",
        title_en: "Unified Orbit ecosystem: native settings, live theme sync and fast preload",
        added_ru: &[
            "Собственные сборки модулей «Файловый менеджер» (OrbitFiles.exe) и «Диспетчер задач» (OrbitTaskManager.exe) без дублирующего Дока, второго «Пуска», встроенного поиска, магазина дополнений и автоапдейтеров.",
            "Единые страницы настроек «Файловый менеджер» и «Диспетчер задач» внутри Orbit с мгновенной синхронизацией темы, акцента, материала стекла и языка.",
            "Кнопка открытия файлового менеджера в нижней панели меню «Пуск» и быстрый фоновый прогрев модулей через Планировщик заданий (RunLevel Limited).",
        ],
        added_en: &[
            "Custom stripped builds of File manager (OrbitFiles.exe) and Task Manager (OrbitTaskManager.exe) without duplicate dock, Start menu, search, add-on store or auto-updaters.",
            "Unified File manager and Task Manager settings pages inside Orbit with live theme, accent, backdrop and language sync.",
            "Folder button in Start footer to open Orbit File manager directly and Task Scheduler background preload (RunLevel Limited).",
        ],
        improved_ru: &[
            "Встроенный рендер PDF всегда включён по умолчанию в файловом менеджере, чтобы предпросмотр работал без сторонних обработчиков Windows.",
            "Из интерфейса и описаний убраны сторонние названия — используются единые имена модулей Orbit (полная атрибуция сохранена в NOTICE.md).",
        ],
        improved_en: &[
            "Built-in PDF preview is now enabled by default in the File manager so previews work reliably without broken Windows preview handlers.",
            "Unified Orbit naming across the UI and docs (full third-party attributions remain in NOTICE.md).",
        ],
        fixed_ru: &[
            "Исправлена вставка без форматирования (Win + Shift + V): ожидание отпускания клавиш перед Ctrl + V и собственное уведомление при пустом буфере.",
            "Невидимые рамки окон (DWM) теперь применяются сразу к уже открытым окнам при старте Orbit.",
        ],
        fixed_en: &[
            "Fixed plain-text paste (Win + Shift + V) by waiting for modifier keys to release before sending Ctrl + V and showing its own toast when empty.",
            "Invisible DWM window borders now apply immediately to already open windows at Orbit startup.",
        ],
    },
    Note {
        version: "1.4.0",
        build: "1.4.0",
        date: "2026-12-30",
        kind: "Minor",
        title_ru: "Встроенный OCR, Поверх окон, невидимые рамки, автономный поиск и новые модули",
        title_en: "Built-in OCR, Always on Top, borderless DWM, standalone search and new modules",
        added_ru: &[
            "Извлечение текста с экрана (Windows.Media.Ocr) по Win + Shift + T — локальное распознавание (RU/EN) прямо в буфер обмена.",
            "Закрепление активного окна поверх остальных (Win + Ctrl + T) с подсветкой рамки акцентным цветом Orbit и вставка без форматирования (Win + Shift + V).",
            "Безопасная опция «Невидимые рамки окон» через DWMWA_BORDER_COLOR без DLL-инъекций.",
            "Опциональный модуль «Файловый менеджер» (MIT, Orbit-Files.zip): вкладки, две панели, архивы как папки, Space-просмотр и перехват Win + E.",
            "Опциональный модуль «Диспетчер задач» (AGPL-3.0, Orbit-TaskManager.zip): процессы, GPU, SMART, порты, блокировки файлов и перехват Ctrl + Shift + Esc.",
        ],
        added_en: &[
            "Built-in screen Text Extractor (Windows.Media.Ocr) on Win + Shift + T — local RU/EN recognition directly to clipboard.",
            "Always on Top window pin (Win + Ctrl + T) with accent border highlight and plain-text paste (Win + Shift + V).",
            "Safe DWM invisible window borders toggle (DWMWA_BORDER_COLOR) with zero DLL injection.",
            "Optional File manager module (MIT, Orbit-Files.zip): tabs, dual panes, archives as folders, Space preview and Win + E hook.",
            "Optional Task Manager module (AGPL-3.0, Orbit-TaskManager.zip): processes, GPU, SMART, ports, file locks and Ctrl + Shift + Esc hook.",
        ],
        improved_ru: &[
            "Ускоренный поиск теперь полностью автономен внутри профиля Orbit, запускается автоматически в фоне и умеет ставить встроенную службу NTFS-индекса.",
            "Установщик расширен до 8 независимых загружаемых модулей; при удалении файлового менеджера или диспетчера задач стандартные средства Windows возвращаются автоматически.",
            "Добавлена диагностика статуса PawnIO (требуется перезагрузка / служба остановлена / нет датчиков) прямо на странице «Датчики и температура».",
        ],
        improved_en: &[
            "Accelerated file search is now fully self-contained inside Orbit's profile, auto-starts silently, and can install its built-in NTFS index service.",
            "Installer expanded to 8 independent modules; removing File manager or Task Manager restores Windows Explorer and Task Manager automatically.",
            "Added clear PawnIO diagnostics (reboot required / driver stopped / no sensors) directly on the Sensors and temperature page.",
        ],
        fixed_ru: &[
            "CPU Temp теперь автоматически обновляет старую задачу Планировщика до актуального бинарника, удаляет старую папку SmoothOrbitCpu-* и пробует резервные сенсоры Core Max / Core Average и материнскую плату.",
        ],
        fixed_en: &[
            "CPU Temp now upgrades older scheduled tasks to the current binary, cleans up stale SmoothOrbitCpu-* folders, and falls back to Core Max / Core Average and Motherboard CPU sensors.",
        ],
    },
    Note {
        version: "1.3.6",
        build: "1.3.6",
        date: "2026-12-30",
        kind: "Patch",
        title_ru: "Главный тумблер лимитов ИИ и автозапуск драйвера PawnIO",
        title_en: "AI limits master toggle and PawnIO driver auto-start",
        added_ru: &[
            "Автоматическое включение автозапуска и запуск службы драйвера PawnIO при установке и опросе CPU Temp.",
        ],
        added_en: &[
            "Automatic startup-type configuration and service start for the PawnIO driver during CPU Temp setup and polling.",
        ],
        improved_ru: &[
            "Переключатель «Отображать расход лимитов ИИ» перенесён на самый верх раздела «Лимиты ИИ» как главный тумблер включения и выключения.",
            "Задача CPU Temp теперь завершает старый экземпляр перед перезапуском и ожидает его остановки перед повторным запуском.",
        ],
        improved_en: &[
            "Moved the renamed \"Show AI limit usage\" toggle to the very top of the AI limits page as the main on/off switch.",
            "CPU Temp scheduled task now replaces running instances cleanly and waits for stop before restarting.",
        ],
        fixed_ru: &[
            "Исправлено отсутствие температуры CPU, если драйвер PawnIO уже был установлен в системе, но находился в остановленном состоянии.",
            "Фоновый опрос датчика теперь автоматически пытается запустить остановленный PawnIO и переоткрыть LibreHardwareMonitor после серии пустых циклов.",
        ],
        fixed_en: &[
            "Fixed missing CPU temperature readings when the PawnIO driver was already registered in Windows but stopped.",
            "Background sensor polling now retries starting a stopped PawnIO driver and reopens LibreHardwareMonitor after consecutive empty reads.",
        ],
    },
    Note {
        version: "1.3.5",
        build: "1.3.5",
        date: "2026-12-29",
        kind: "Patch",
        title_ru: "Мгновенная анимация скриншотов и полностью раздельный установщик",
        title_en: "Instant screenshot animation and fully decoupled per-widget installer",
        added_ru: &[
            "Полностью раздельные пакеты «Заряд устройств» (Orbit-Battery.zip) и «Конвертер файлов» (Orbit-Converter.zip) — каждый модуль устанавливается и удаляется независимо.",
            "Выбор каждого встроенного виджета панели (мониторинг системы, буфер и скриншоты, лимиты ИИ, домашняя панель, предпросмотр Ctrl+Space) прямо в установщике.",
            "Лёгкий встроенный предпросмотр картинок, папок, текста и кода (Ctrl+Space) и вставка из буфера в файл прямо в ядре Orbit (~5 МБ) через OrbitTools.exe без дозагрузки конвертера.",
            "Фильтр оверлеев захвата экрана (Win+Shift+S / Snipping Tool / ShareX / Flameshot и др.) и быстрый WIC-масштабатор с фоновой записью PNG на диск.",
        ],
        added_en: &[
            "Completely decoupled Device battery (Orbit-Battery.zip) and File converter (Orbit-Converter.zip) packs — each can be installed and removed independently.",
            "Per-widget selection for built-in bar widgets (system meters, clipboard & screenshots, AI limits, home panel, Ctrl+Space preview) right inside the installer.",
            "Lightweight built-in image, folder, text and code preview (Ctrl+Space) plus clipboard-to-file paste directly in Orbit Core (~5 MB) via OrbitTools.exe.",
            "Capture-overlay filter (Win+Shift+S / Snipping Tool / ShareX / Flameshot, etc.) and fast WIC preview scaling with asynchronous PNG disk persistence.",
        ],
        improved_ru: &[
            "Возвращена исходная плавная анимация полёта скриншота в капсулу, ускорена до 240 мс и лишена паузы в воздухе (мгновенный старт для полного экрана и Win+Shift+S).",
            "Окно установщика обновлено до двух профилей («Лёгкий старт ~5 МБ» и «Установить всё ~191 МБ») с 7 независимыми модулями и 5 встроенными виджетами.",
            "Определена полная обратная совместимость при обновлении с legacy Silky.exe.",
        ],
        improved_en: &[
            "Restored the original smooth screenshot flight into the pill, sped it up to 240 ms and removed the mid-air hover stall (instant start for both full-screen and Win+Shift+S captures).",
            "Updated installer presets to Lightweight start (~5 MB) and Install all (~191 MB) with 7 independent modules and 5 built-in widgets.",
            "Preserved full backward compatibility when upgrading from legacy Silky.exe installs.",
        ],
        fixed_ru: &[
            "Выделение области через Win+Shift+S больше не помечает монитор полноэкранным приложением и не вызывает перезапуск всей панели задач.",
            "Центровка превью скриншота в капсуле теперь учитывает пользовательскую высоту панели (bar_height), а высокие узкие снимки корректно масштабируются при полёте.",
        ],
        fixed_en: &[
            "Region captures via Win+Shift+S no longer mark the monitor as fullscreen or trigger a full taskbar restart wave.",
            "Screenshot thumbnail landing now centers accurately at any custom bar_height, and tall/narrow snips clamp smoothly during flight.",
        ],
    },
    Note {
        version: "1.3.4",
        build: "1.3.4",
        date: "2026-12-29",
        kind: "Patch",
        title_ru: "Неподвижная панель при скриншотах, облачко синхронизации, склейка зарядки и поиск по пути",
        title_en: "In-place clipboard hop, cloud sync icon, unified battery dedup and partial-path search",
        added_ru: &[
            "Поиск папок и файлов по неполному пути (с `/`, `\\` и пробелами) через ускоренный поиск и Windows Search.",
            "Регрессионные тесты неподвижности панели при скриншотах/копировании, склейки проводных и беспроводных устройств и ранжирования путей.",
        ],
        added_en: &[
            "Partial-path folder and file search (with `/`, `\\`, and spaces) via accelerated search and Windows Search.",
            "Regression tests for stationary bar layout on screenshot/copy, wired/wireless device deduplication and path ranking.",
        ],
        improved_ru: &[
            "При скриншоте или копировании подпрыгивает и обновляется только круглая кнопка буфера обмена (с миниатюрой снимка внутри) — вся остальная панель остаётся неподвижной и не перерисовывается (`topic::STASH`).",
            "Иконка синхронизации заменена на минималистичное облако Lucide `cloud` без стрелок — не путается с кнопкой конвертера.",
            "Единая проверка включения источника Antigravity в `jobs.rs` при отсутствии явного флага в конфиге.",
        ],
        improved_en: &[
            "Screenshots and copies now hop and update only the round Clipboard button in-place (with the thumbnail inside it) while the rest of the bar stays stationary (`topic::STASH`).",
            "Replaced the Sync button icon with minimal Lucide `cloud` (no arrows) so it is clearly distinct from Converter.",
            "Aligned Antigravity source auto-enable logic in `jobs.rs` when no explicit toggle flag is stored.",
        ],
        fixed_ru: &[
            "Проводные и беспроводные записи одного устройства (например, мышь по кабелю и по 2.4 ГГц) снова объединяются в одну карточку с приоритетом активной зарядки.",
            "Убран повтор подписи «Заряжается» на карточке устройства при отсутствии прогноза времени до 100%.",
        ],
        fixed_en: &[
            "Wired and wireless entries for the same device (e.g., USB charging and 2.4 GHz dongle) now merge into a single card prioritizing the active charging reading.",
            "Removed the duplicate charging label on device battery cards when no ETA to 100% is available yet.",
        ],
    },
    Note {
        version: "1.3.3",
        build: "1.3.3",
        date: "2026-12-29",
        kind: "Patch",
        title_ru: "Лаконичные окна, прогноз заряда, плавные анимации и порядок в настройках",
        title_en: "Streamlined popovers, battery ETA, calmer animations and Extensions grouping",
        added_ru: &[
            "Мгновенная защита от скачка напряжения в момент подключения зарядки (на основе живого трекера состояния до первой записи истории) и связка двойных профилей беспроводных мышей.",
            "Перевод интервалов времени (с, м, ч, д) и имён окон (5ч, 7д) в панели «Лимиты ИИ» для русского интерфейса.",
        ],
        added_en: &[
            "Instant plug-in voltage-spike protection using a live charge tracker before the first history sample is written, plus sibling mouse VID linking.",
            "Localized Russian time spans (с, м, ч, д) and window labels (5ч, 7д) in the AI limits popover.",
        ],
        improved_ru: &[
            "Окна «Конвертер» и «Передача файлов» стали компактнее и чище: убран лишний список расширений и дублирующие подписи.",
            "Панель «Лимиты ИИ»: бейджи «остаток» и источника, окна строго по длительности (сессия над неделей), ровные метки темпа, разделитель над «Сегодня» и аккуратные отступы.",
            "В «Быстрых настройках» убран лишний блок «Питание / Стандарт», а регулятор «Звук» растянут на всю ширину.",
            "«Лимиты ИИ» и «Погода и ленты» перенесены в группу «Расширения» бокового меню настроек (ровная сетка 3+3+3+2).",
            "Пружины и анимации скриншотов / копирования переведены на плавный профиль без резкого отскока и тряски.",
        ],
        improved_en: &[
            "Converter and File transfer popovers are more compact and cleaner without redundant extension lists or duplicate subtitles.",
            "AI limits popover: pill badges, consistent window ordering (session above weekly), flush pace ticks, chart divider and balanced bottom padding.",
            "Removed the redundant Power/Standard tile from Quick settings and stretched Audio full-width.",
            "Moved AI limits and Weather & feeds under Extensions in the Settings sidebar (balanced 3+3+3+2 layout).",
            "Tuned springs and screenshot/clipboard animations to a calm, composed ease-out profile without jitter.",
        ],
        fixed_ru: &[
            "Возвращён прогноз времени до разрядки и зарядки устройств (исправлена проверка пустой строки approx вместо null) и ускорено сохранение при подключении/отключении кабеля (опрос каждые 10 с).",
            "В пустом окне «Заряд устройств» подсказка теперь аккуратно переносится по строкам вместо обрезки.",
        ],
        fixed_en: &[
            "Restored device discharge and charge ETA (fixed empty approx string handling) with 10s polling and immediate flush on plug/unplug.",
            "Wrapped the empty-state hint in the Device battery popover so it never truncates.",
        ],
    },
    Note {
        version: "1.3.2",
        build: "1.3.2",
        date: "2026-12-29",
        kind: "Patch",
        title_ru: "Иконки Lucide, строго круглые кнопки панели и исправления настроек",
        title_en: "Lucide dock icons, exact circular utility islands and Settings fixes",
        added_ru: &[
            "Встроенный рендерер SVG-путей Direct2D для набора Lucide Icons (ISC License) в единой сетке 24×24.",
            "Регрессионные тесты геометрии кнопок панели при любой высоте, сброса прокрутки вкладок настроек и согласованности переключателей модулей.",
        ],
        added_en: &[
            "Built-in Direct2D SVG path renderer for Lucide Icons (ISC License) on a uniform 24×24 grid.",
            "Regression tests covering circular dock geometry across all bar heights, Settings sub-tab scroll reset and module toggle invariants.",
        ],
        improved_ru: &[
            "Иконки «Конвертер», «Буфер обмена», «Передача файлов», «Синхронизация» и «VPN» заменены на официальные векторные иконки Lucide с единой толщиной линий и скруглениями.",
            "Кнопки «Конвертер», «Буфер», «Передача файлов» и «Синхронизация» теперь всегда имеют строго круглую форму при любой высоте панели (32–52 px); зелёный индикатор приёма аккуратно смещён внутрь круга.",
            "Компактнее боковое меню настроек, автоматический подбор ширины сегментов под русские подписи, проценты у ползунка оттенка и выровненные переключатели в каталоге модулей.",
        ],
        improved_en: &[
            "Replaced Converter, Clipboard, File transfer, Sync and VPN icons with official Lucide vector paths using uniform stroke weight and rounding.",
            "Converter, Clipboard, File transfer and Sync islands now stay mathematically circular at every bar height (32–52 px); the active receiving dot sits cleanly inside the pill.",
            "More compact Settings sidebar, wider Russian segmented controls, live percentage readout on the Tint slider and centered inline module switches.",
        ],
        fixed_ru: &[
            "Устранён овальный вид кнопки синхронизации и завышенный масштаб иконки передачи файлов с обрезкой зелёного индикатора.",
            "Исправлен сброс прокрутки и отображение вкладок при переходе между «Главная / Уведомления» и «Пуск / Клавиши».",
            "Текстовые поля настроек автоматически сохраняются при клике на другой элемент управления, включая ввод HEX/RGB.",
            "Убрана пустая карточка установленного пакета Engine и неактивные кнопки загрузки в локальных сборках; добавлено автообновление статуса Incy VPN после запуска OrbitTools и живой опрос датчиков температуры на странице «Датчики».",
            "Восстановление кнопок панели при повторном включении передачи файлов/конвертера и подсказка для Win + V при выключенной истории буфера.",
        ],
        fixed_en: &[
            "Fixed the oval Sync island and oversized File transfer icon whose receiving dot clipped at the edge.",
            "Fixed scroll reset and tab visibility when navigating between Home/Notifications and Start/Shortcuts.",
            "Settings text fields now commit automatically when clicking another control, including HEX/RGB accent input.",
            "Removed the empty installed Engine card and dead Install buttons in local builds; added live Incy VPN refresh after OrbitTools exits and active sensor polling on the Sensors page.",
            "Re-enabling File transfer or Converter restores its bar button; Win + V shows a clear hint when clipboard history is disabled.",
        ],
    },
    Note {
        version: "1.3.1",
        build: "1.3.1",
        date: "2026-12-29",
        kind: "Patch",
        title_ru: "Единый стиль иконок виджетов, новая иконка конвертера и метаданные бинарников",
        title_en: "Unified widget icon pack, redesigned converter icon and binary metadata",
        added_ru: &[
            "Новые векторные примитивы Direct2D (закрашенные многоугольники и скруглённые ломаные) для чёткой геометрии на любом DPI.",
            "Полные метаданные Win32 (издатель, описание, версия, авторские права GPL-3.0) во всех исполняемых файлах и библиотеках Orbit.",
        ],
        added_en: &[
            "New Direct2D vector primitives (solid polygons and rounded polylines) for crisp geometry at any DPI.",
            "Complete Win32 version metadata (publisher, description, version, GPL-3.0 copyright) across all Orbit binaries and libraries.",
        ],
        improved_ru: &[
            "Полностью переработана иконка конвертера: две симметричные скруглённые скобки со сплошными встречными стрелками.",
            "Иконки «Передача файлов», «Конвертер», «Буфер обмена», «Синхронизация» и «VPN» приведены к единому векторному стилю и толщине линий.",
            "Актуализированы BUILD.md, NOTICE.md, CODE_SIGNING.md и README.md под модульную сборку 1.3.x; шаг SignPath расширен на OrbitTools.exe и CPU-Temp.exe.",
        ],
        improved_en: &[
            "Redesigned the Converter icon into two symmetric rounded interlocking brackets with solid opposing arrowheads.",
            "Unified File transfer, Converter, Clipboard, Sync and VPN icons into a single consistent vector stroke weight.",
            "Updated BUILD.md, NOTICE.md, CODE_SIGNING.md and README.md for 1.3.x modular packaging; extended SignPath hook to OrbitTools.exe and CPU-Temp.exe.",
        ],
        fixed_ru: &[
            "Исправлены устаревшие ссылки и якоря в документации репозитория.",
        ],
        fixed_en: &[
            "Fixed outdated references and anchor links in repository documentation.",
        ],
    },
    Note {
        version: "1.3.0",
        build: "1.3.0",
        date: "2026-12-29",
        kind: "Minor",
        title_ru: "Лёгкое модульное ядро, сгруппированные настройки и новая иконка конвертера",
        title_en: "Modular lightweight core, grouped settings and redesigned converter icon",
        added_ru: &[
            "Модульная установка (~5 МБ ядро) с выбором нужных компонентов в установщике и дозагрузкой/удалением прямо в разделе «Модули и фичи» с проверкой SHA-256.",
            "Кнопка настроек (шестерёнка) в заголовке каждого раскрытого виджета для мгновенного перехода к его разделу.",
            "Подсветка последнего использованного формата в сетке конвертера.",
            "Клавиша Esc возвращает из подраздела модуля обратно в каталог «Модули и фичи».",
        ],
        added_en: &[
            "Modular setup (~5 MB core) with component selection in the installer and live on-demand install/remove inside Modules & features with SHA-256 verification.",
            "Consistent settings gear button in every expanded widget popover linking directly to its configuration page.",
            "Highlight for the most recently used target format in the Converter grid.",
            "Pressing Esc inside a module sub-page returns to Modules & features.",
        ],
        improved_ru: &[
            "Настройки перегруппированы в 4 логичных раздела боковой панели; страницы «Главная и уведомления» и «Пуск и клавиши» объединены через вкладки без дублирования переключателей.",
            "Переработана векторная иконка конвертера: чёткие многослойные карточки и плавные орбитальные дуги с антиалиасингом Direct2D.",
            "Единый модуль «Заряд, конвертер и предпросмотр» (Orbit-Engine.zip, ~117 МБ) включает FFmpeg, чтобы конвертация изображений, PDF, видео и аудио работала без межмодульных зависимостей.",
        ],
        improved_en: &[
            "Reorganized settings into 4 clear sidebar groups; merged Home/Notifications and Start/Shortcuts via tabs and removed duplicate toggles.",
            "Redesigned the Converter vector icon with layered cards and smooth Direct2D orbital arcs.",
            "Unified Battery/Converter/Preview pack (Orbit-Engine.zip, ~117 MB) bundles FFmpeg so image, PDF, audio and video conversion work with zero cross-pack dependencies.",
        ],
        fixed_ru: &[
            "Удалены неформальные упоминания из истории изменений; уточнена формулировка источников календаря (.ics).",
        ],
        fixed_en: &[
            "Cleaned up release history wording and clarified .ics calendar source descriptions.",
        ],
    },
    Note {
        version: "1.2.0",
        build: "1.2.0",
        date: "2026-12-29",
        kind: "Minor",
        title_ru: "Единый автономный хаб и отдельный конвертер",
        title_en: "Autonomous built-in hub and standalone converter",
        added_ru: &[
            "Отдельная кнопка и виджет «Конвертер» с собственной иконкой и перетаскиванием файлов прямо на неё.",
            "Настраиваемое имя ПК в сети для передачи файлов, порог низкого заряда и число значков устройств на панели.",
            "Группа «Изображения» и автооткрытие папки результата в настройках конвертера; приоритет встроенного предпросмотра и фоновый запуск индекса поиска.",
        ],
        added_en: &[
            "Standalone Converter button and popover with its own icon and direct drag-and-drop support.",
            "Custom PC network alias for file transfer, configurable low-battery threshold and max device icons on the bar.",
            "Images group toggle and auto-open output folder option in Converter; built-in preview priority and background index launch.",
        ],
        improved_ru: &[
            "Из окна передачи файлов убрана лишняя кнопка «Загрузки» (доступ к папке сохранён в настройках модуля).",
            "Собственные нативные названия встроенных модулей и живые подзаголовки состояния в разделе «Модули».",
            "Встроенный поисковый индекс создаётся с отключёнными проверками сторонних обновлений и без лишних ярлыков.",
            "Расширен список текстовых и исходных форматов в окне предпросмотра файлов.",
        ],
        improved_en: &[
            "Removed the redundant Downloads button from the File transfer popup (still available in module settings).",
            "Native built-in module names and live status summaries on the Modules settings page.",
            "Built-in search index initializes with upstream update checks and extra shortcuts disabled.",
            "Expanded text and source code extension support in the built-in file preview window.",
        ],
        fixed_ru: &[
            "Отключение модуля передачи файлов теперь также скрывает его кнопку с панели.",
            "Выбор файлов для отправки сразу открывает поиск устройств в локальной сети.",
        ],
        fixed_en: &[
            "Disabling the file transfer module now also hides its bar button.",
            "Picking files for transfer now immediately scans for nearby devices.",
        ],
    },
    Note {
        version:"1.1.0", build:"1.1.0", date:"2026-12-28", kind:"Minor",
        title_ru:"Настройки модулей и устройств", title_en:"Modules and device settings",
        added_ru:&["Единый установщик, настройки модулей и заряда устройств, ускоренный поиск и просмотр PDF."],
        added_en:&["Unified installer, module settings, device battery controls, accelerated search and PDF previews."],
        improved_ru:&["Установка CPU Temp по выбору. Отключение передачи файлов сбрасывает видимость ПК."],
        improved_en:&["Optional CPU Temp setup. Turning off file transfer revokes receive permission."],
        fixed_ru:&["Подписи Gemini и значки сервисов в панели лимитов. Обновлена SQLite."],
        fixed_en:&["Gemini labels and provider icons in the limits panel. Updated SQLite."],
    },
    Note {
        version: "1.0.5", build: "1.0.5", date: "2026-12-28", kind: "Patch",
        title_ru: "Встроенные модули: Заряд устройств, Конвертер, CPU Temp и Синхронизация",
        title_en: "Bundled Battery, Converter, CPU Temp and Sync modules",
        added_ru: &[
            "Orbit Battery, Orbit Converter, FFmpeg и среда .NET в полных архивах обеих редакций.",
            "CPU Temp и официальный установщик PawnIO 2.2.0 в комплекте; Orbit Sync в Enhanced.",
            "Встроенные предпросмотр файлов, сохранение из буфера и список серверов Incy без Python.",
        ],
        added_en: &[
            "Orbit Battery, Orbit Converter, FFmpeg and .NET runtime in both Full packages.",
            "Bundled CPU Temp with official PawnIO 2.2.0 installer; Orbit Sync in Enhanced.",
            "Built-in file preview, clipboard save and Incy server list without Python.",
        ],
        improved_ru: &[
            "Панель управляет встроенным монитором Halo в отдельном профиле и не мешает сторонней копии.",
            "Обновление с 1.0.4 использует компактный ZIP с проверкой Orbit-Runtime.zip; с 1.0.5 обновлятор берёт Full.",
        ],
        improved_en: &[
            "Orbit manages the built-in Halo monitor in an isolated profile without stopping an external copy.",
            "Upgrades from 1.0.4 use a compact ZIP with verified Orbit-Runtime.zip; from 1.0.5 the updater downloads Full.",
        ],
        fixed_ru: &[], fixed_en: &[],
    },
    Note {
        version: "1.0.4", build: "1.0.4", date: "2026-12-28", kind: "Patch",
        title_ru: "Раскладка и датчик CPU Temp", title_en: "Keyboard layout and CPU Temp",
        added_ru: &["Раскладка активного окна рядом с часами. Отдельный модуль CPU Temp доступен в релизе."],
        added_en: &["Active input language beside the clock. Optional CPU Temp download in Releases."],
        improved_ru: &["При ошибке обновления можно открыть журнал."],
        improved_en: &["Open the installer log after an update failure."],
        fixed_ru: &["Чтение глобальной общей памяти Core Temp."],
        fixed_en: &["Read global Core Temp mappings."],
    },
    Note {
        version: "1.0.3",
        build: "1.0.3",
        date: "2026-12-28",
        kind: "Patch",
        title_ru: "Надёжное обновление внутри приложения",
        title_en: "Reliable in-app updates and installer hardening",
        added_ru: &[],
        added_en: &[],
        improved_ru: &[
            "Установщик теперь записывает диагностику обновления в update.log внутри папки профиля SmoothOrbit и очищает старые временные каталоги %TEMP%\\SmoothOrbit-*.",
            "Install.ps1 нормализует пути (включая короткие имена 8.3) и повторяет перенос каталога при кратковременной блокировке антивирусом, с безопасным перезапуском прежней версии при сбое.",
        ],
        improved_en: &[
            "The updater now writes installer diagnostics to update.log in the SmoothOrbit profile folder and cleans up stale %TEMP%\\SmoothOrbit-* staging folders.",
            "Install.ps1 now canonicalizes paths (including 8.3 short paths) and retries directory swaps on brief AV/handle locks, restarting the previous build safely on failure.",
        ],
        fixed_ru: &[
            "Исправлен запуск PowerShell-установщика: удалён конфликтующий флаг DETACHED_PROCESS в сочетании с CREATE_NO_WINDOW (заменён на CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP).",
            "Апдейтер теперь отслеживает завершение и таймаут установщика вместо бесконечного зависания на надписи «Установка обновления…» и показывает реальную причину сбоя.",
            "Install.ps1 теперь дожидается завершения всех процессов из каталога установки (smooth.exe, сторожевой процесс --watch и send.exe) перед заменой файлов.",
        ],
        fixed_en: &[
            "Fixed PowerShell installer launch by removing the conflicting DETACHED_PROCESS flag paired with CREATE_NO_WINDOW (now uses CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP).",
            "The updater now monitors installer exit status and timeout instead of staying stuck on 'Installing update...' forever, surfacing the actual error in Settings.",
            "Install.ps1 now waits for all processes running inside the install directory (smooth.exe, the --watch guard, and send.exe) to exit before swapping directories.",
        ],
    },
    Note {
        version: "1.0.2",
        build: "1.0.2",
        date: "2026-12-27",
        kind: "Patch",
        title_ru: "Датчики температуры CPU и GPU",
        title_en: "CPU and GPU temperature sensors",
        added_ru: &[
            "Независимые настройки температуры CPU и GPU («Выкл», «В плашке», «Везде» — на панели и в плашке) в разделе «Системный виджет».",
            "Автоматическое чтение температуры GPU без прав администратора через NVIDIA NVML и универсальный Windows WDDM (D3DKMT — AMD, Intel, NVIDIA).",
            "Чтение температуры CPU без драйверов ядра (без WinRing0): HWiNFO64 (Shared Memory), MSI Afterburner, Core Temp и ACPI thermal zones (PDH).",
            "Бейджи температуры в заголовках карточек CPU и GPU внутри разворачиваемой плашки с цветовой подсветкой (≥ 72°C — предупреждение, ≥ 85°C — горячо) и подсказкой при отсутствии источника.",
        ],
        added_en: &[
            "Independent CPU and GPU temperature modes (Off, Panel, Everywhere) under System widget settings.",
            "Zero-admin GPU temperature via NVIDIA NVML and universal Windows WDDM (D3DKMT for AMD, Intel and NVIDIA).",
            "Driver-free CPU temperature (no WinRing0) via HWiNFO64 (Shared Memory), MSI Afterburner, Core Temp and ACPI thermal zones (PDH).",
            "Temperature badges in the expandable CPU/GPU widget headers with thermal color thresholds (>= 72°C warn, >= 85°C hot) and tooltip hints.",
        ],
        improved_ru: &[
            "Подсказки при наведении на островки CPU и GPU теперь показывают температуру вместе с загрузкой.",
        ],
        improved_en: &[
            "Hover tooltips for CPU and GPU islands now include temperature alongside load.",
        ],
        fixed_ru: &[],
        fixed_en: &[],
    },
    Note {
        version: "1.0.1",
        build: "1.0.1",
        date: "2026-12-27",
        kind: "Patch",
        title_ru: "Исправления для 2–3+ мониторов и аттестация сборки",
        title_en: "Multi-monitor fixes and build provenance attestation",
        added_ru: &[
            "Криптографическая аттестация сборок GitHub Artifact Attestation (Sigstore) и политика CODE_SIGNING.md с готовой точкой подключения SignPath Foundation.",
        ],
        added_en: &[
            "GitHub Artifact Attestation (Sigstore) build provenance in release workflow and CODE_SIGNING.md with ready-to-enable SignPath Foundation hook.",
        ],
        improved_ru: &[
            "Автоскрытие и окно перехвата input теперь отслеживаются строго на каждом мониторе отдельно.",
        ],
        improved_en: &[
            "Auto-hide reveal and input window visibility are now tracked strictly per monitor.",
        ],
        fixed_ru: &[
            "Системные датчики (CPU/RAM/GPU/Сеть/Диски) и аудио-визуализатор больше не замирают на втором/третьем мониторе, когда на первом запущена полноэкранная игра.",
            "Клик или переключение на обычное окно на втором мониторе возвращает Alt+Tab, медиа-клавиши и Win+V.",
            "Перетаскивание островка на одном мониторе больше не двигает панель на остальных мониторах.",
        ],
        fixed_en: &[
            "System meters (CPU/RAM/GPU/Network/Disk) and audio wave no longer freeze on secondary/tertiary monitors while a fullscreen game runs on another screen.",
            "Focusing a normal window on a free monitor restores Alt+Tab, media keys and Win+V.",
            "Dragging an island on one monitor no longer reorders or warps bars on other monitors.",
        ],
    },
    Note {
        version: "1.0.0",
        build: "1.0.0",
        date: "2026-12-27",
        kind: "Release",
        title_ru: "Первый публичный выпуск Smooth Orbit",
        title_en: "Smooth Orbit 1.0.0 public release",
        added_ru: &[
            "Модульная плавающая панель с перетаскиванием островков, закреплением по ПКМ и переносом окна настроек за заголовок.",
            "Единая карточка «Акцентный цвет» (авто из обоев, цвет Windows, 8 пресетов, палитра RGB и ввод HEX / RGB) и логотип Orbit на фоне #09090b.",
            "Независимые системные датчики (RAM, CPU, GPU, Сеть, Диски) с гибкой сеткой, размером и масштабом.",
            "Лимиты ИИ с двойными кольцами (5 ч + 7 д), красной индикацией при ≤ 20% и 7-дневным графиком расхода токенов.",
            "Интеграция модуля заряда устройств с прогнозом времени до 100% зарядки и фильтрацией спящих дубликатов DualSense.",
            "Двусторонний обмен файлами по локальной сети (Windows, macOS, Android, iOS) с подтверждением входящих файлов и конвертером.",
            "Опциональные модули Incy VPN и Orbit Sync (в редакции Enhanced) на выбор при установке.",
            "Встроенная проверка обновлений GitHub Releases с оповещением, SHA-256 проверкой, защитой от Zip-Slip и белым списком HTTPS-доменов.",
        ],
        added_en: &[
            "Modular floating bar with draggable islands, right-click pin/lock and a draggable settings window.",
            "Unified Accent colour card (wallpaper auto, Windows accent, 8 presets, RGB matrix and HEX/RGB input) and Orbit logo on #09090b.",
            "Independent system meters (RAM, CPU, GPU, Network, Disk) with flexible columns, sizing and scaling.",
            "AI limits with dual rings (5h + 7d), red low-quota alerts (<= 20%) and a 7-day token usage chart.",
            "Device battery integration with charge ETA to 100% and sleeping DualSense duplicate filtering.",
            "Two-way local network file transfer (Windows, macOS, Android, iOS) with incoming confirmation and converter bridge.",
            "Optional Incy VPN and Orbit Sync (Enhanced edition) modules selectable during setup.",
            "Built-in GitHub Releases updater with notifications, SHA-256 verification, Zip-Slip protection and trusted HTTPS host allowlist.",
        ],
        improved_ru: &[],
        improved_en: &[],
        fixed_ru: &[],
        fixed_en: &[],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison() {
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(is_newer("v1.1.0", "1.0.0"));
        assert!(is_newer("v2.0.0", "1.0.0"));
        assert!(is_newer("1.0.1", "1.0"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("1.0", "1.0.0"));
        assert!(!is_newer("0.9.9", "1.0.0"));
        assert!(!is_newer("invalid", "1.0.0"));
    }

    #[test]
    fn notes_are_populated() {
        assert!(!NOTES.is_empty());
        assert_eq!(NOTES[0].version, crate::VERSION);
        for n in NOTES {
            assert!(!n.title_en.is_empty() && !n.title_ru.is_empty());
            assert_eq!(n.added_en.len(), n.added_ru.len());
            assert_eq!(n.improved_en.len(), n.improved_ru.len());
            assert_eq!(n.fixed_en.len(), n.fixed_ru.len());
        }
    }
}
