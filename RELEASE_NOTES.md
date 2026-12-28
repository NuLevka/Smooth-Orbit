## Smooth Orbit 1.3.1 · Windows 11 x64

[**Скачать установщик (~2.5 МБ)**](https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.3.1/Smooth-Orbit-Setup.exe) · [Суммы SHA-256](https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.3.1/SHA256SUMS.txt)

Обновление **Smooth Orbit 1.3.1**: единый векторный стиль иконок всех виджетов, полностью переработанная иконка конвертера, полные Win32-метаданные во всех бинарных файлах и приведённый в порядок репозиторий GitHub.

### Что изменилось после 1.3.0

- **Новая иконка конвертера.** Две симметричные скруглённые скобки со сплошными встречными стрелками — чёткая и мгновенно узнаваемая на панели и в заголовке виджета.
- **Единый пак иконок виджетов.** Иконки **Передача файлов**, **Конвертер**, **Буфер обмена**, **Синхронизация** и **VPN** переведены на собственные векторные примитивы Direct2D (`polygon`, `rounded_polyline`) с общей толщиной линий и скруглениями.
- **Метаданные бинарников.** Добавлены `VERSIONINFO` / `AssemblyInfo` (издатель, описание, версия, авторские права GPL-3.0) во все EXE и DLL (`smooth.exe`, `Smooth-Orbit-Setup.exe`, `OrbitTools.exe`, `CPU-Temp.exe`, `Silky.dll`, `CPU Temp.exe`). Шаг SignPath Foundation расширен на `OrbitTools.exe` и `CPU-Temp.exe`.
- **Документация и репозиторий.** Актуализированы `BUILD.md`, `NOTICE.md`, `CODE_SIGNING.md`, `README.md` и `CHANGELOG.md` под модульную архитектуру `1.3.x`.

### Перед установкой

- Базовый **Smooth-Orbit-Setup.exe** весит ~2.5 МБ; 5 независимых модулей (`Orbit-Transfer`, `Orbit-Search`, `Orbit-Engine` с FFmpeg, `Orbit-CpuTemp`, `Orbit-Sync`) можно выбрать в установщике или дозагрузить/удалить в **Настройки → Модули и фичи**.
- Для офлайн-установки и обновления с `1.0.5–1.2.0` сохранены архивы `Standard-Full` и `Enhanced-Full`.
- Установщик пока без коммерческой подписи Authenticode; происхождение всех файлов подтверждается GitHub Artifact Attestations (`gh attestation verify`). Подробнее: [CODE_SIGNING.md](https://github.com/NuLevka/Smooth-Orbit/blob/v1.3.1/CODE_SIGNING.md).

[Документация и снимки интерфейса](https://github.com/NuLevka/Smooth-Orbit/tree/v1.3.1#readme) · [Лицензии компонентов](https://github.com/NuLevka/Smooth-Orbit/blob/v1.3.1/NOTICE.md)
