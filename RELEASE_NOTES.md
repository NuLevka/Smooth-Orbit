## Smooth Orbit 1.4.0 · Windows 11 x64

[**Скачать установщик (~3.2 МБ)**](https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.4.0/Smooth-Orbit-Setup.exe) · [Суммы SHA-256](https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.4.0/SHA256SUMS.txt)

Крупное обновление **Smooth Orbit 1.4.0**: встроенные замены **PowerToys** (OCR, «Поверх окон», чистая вставка) и **невидимые рамки окон** без DLL-инъекций, полностью автономный **Everything**, опциональные модули **RustyFiles** (`Win + E`) и **Argus** (`Ctrl + Shift + Esc`), а также диагностика и резервные сенсоры **CPU Temp / PawnIO**.

### Что нового

- **Извлечение текста с экрана (`Win + Shift + T`).** Встроенный `Windows.Media.Ocr` (RU/EN): выдели область на экране — текст сразу попадёт в буфер обмена.
- **Поверх других окон (`Win + Ctrl + T`).** Закрепляет активное окно поверх остальных с подсветкой рамки акцентным цветом Orbit.
- **Вставка без форматирования (`Win + Shift + V`).** Убирает HTML/RTF из буфера перед вставкой.
- **Невидимые рамки окон.** Безопасная опция в разделе «Оформление» через `DWMWA_BORDER_COLOR` — без внедрения DLL в чужие процессы.
- **Полностью автономный Everything.** Ускоренный поиск больше не зависит от внешнего `C:\Program Files\Everything`, стартует автоматически в фоне и умеет ставить собственную службу NTFS-индекса из настроек.
- **Новый модуль `Orbit-Files.zip` (RustyFiles 1.3.5, MIT).** Файловый менеджер на Rust с вкладками, двумя панелями, архивами как папками, просмотром по `Space`, перехватом `Win + E` и обратимой ассоциацией папок (`HKCU`).
- **Новый модуль `Orbit-TaskManager.zip` (Argus 0.10.1, AGPL-3.0).** Диспетчер задач на Rust с графиками, SMART, портами, поиском блокировок файлов и перехватом `Ctrl + Shift + Esc`.
- **Улучшенный CPU Temp / PawnIO.** Автообновление старой задачи Планировщика, удаление устаревших папок `SmoothOrbitCpu-*`, резервный опрос `Core Max` / `Core Average` и материнской платы, а также явные статусы `PawnIO` (*требуется перезагрузка / служба остановлена / нет датчиков*) в разделе «Датчики и температура».

### Перед установкой

- Базовый **Smooth-Orbit-Setup.exe** по-прежнему лёгкий (~3.2 МБ); все 8 модулей (`Battery`, `Converter`, `Transfer`, `Search`, `CpuTemp`, `Sync`, `Files`, `TaskManager`) можно выбрать в установщике или дозагрузить/удалить в **Настройки → Модули и фичи**.
- При удалении `RustyFiles` или `Argus` стандартные Проводник и Диспетчер задач Windows возвращаются автоматически.
- Установщик пока без коммерческой подписи Authenticode; происхождение всех файлов подтверждается GitHub Artifact Attestations (`gh attestation verify`). Подробнее: [CODE_SIGNING.md](https://github.com/NuLevka/Smooth-Orbit/blob/v1.4.0/CODE_SIGNING.md).

[Документация и снимки интерфейса](https://github.com/NuLevka/Smooth-Orbit/tree/v1.4.0#readme) · [Лицензии компонентов](https://github.com/NuLevka/Smooth-Orbit/blob/v1.4.0/NOTICE.md)
