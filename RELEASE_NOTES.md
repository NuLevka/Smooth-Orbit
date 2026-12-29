## Smooth Orbit 1.3.4 · Windows 11 x64

[**Скачать установщик (~2.5 МБ)**](https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.3.4/Smooth-Orbit-Setup.exe) · [Суммы SHA-256](https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.3.4/SHA256SUMS.txt)

Обновление **Smooth Orbit 1.3.4**: неподвижная панель при скриншотах и копировании, новая иконка синхронизации **Lucide `cloud`**, склейка проводной и беспроводной версий одного устройства в «Заряде устройств» и поиск папок по неполному пути.

### Что изменилось после 1.3.3

- **Неподвижная панель при скриншотах и копировании.** При создании скриншота или копировании подпрыгивает и обновляется только круглая кнопка буфера обмена (с миниатюрой снимка внутри) — вся остальная панель остаётся на месте и не перерисовывается (`topic::STASH`).
- **Иконка синхронизации `cloud`.** Вместо `refresh-cw` используется чистое облако Lucide `cloud` без стрелок — кнопка больше не путается с конвертером (`repeat`).
- **Склейка проводной и беспроводной зарядки.** Записи одного устройства (по `vid` для `pulsar:`/`lamzu:`/`compx:` и по базовому имени без `(wired)` / `(2.4 GHz)` / `(usb)` и т.п.) объединяются в одну карточку с приоритетом активной зарядки; убран повтор подписи «Заряжается».
- **Поиск по неполному пути.** Запросы с `/`, `\` и пробелами (например, `steamapp common`, `steamapps/common`) работают через Everything `path:` / `MATCH_PATH` и Windows Search `System.ItemPathDisplay`.
- **Лимиты ИИ.** Исправлено автоматическое определение включённого источника Antigravity в `jobs.rs` при отсутствии явного флага в конфиге.

### Перед установкой

- Базовый **Smooth-Orbit-Setup.exe** весит ~2.5 МБ; 5 независимых модулей (`Orbit-Transfer`, `Orbit-Search`, `Orbit-Engine` с FFmpeg, `Orbit-CpuTemp`, `Orbit-Sync`) можно выбрать в установщике или дозагрузить/удалить в **Настройки → Модули и фичи**.
- Для офлайн-установки и обновления с `1.0.5–1.3.3` сохранены архивы `Standard-Full` и `Enhanced-Full`.
- Установщик пока без коммерческой подписи Authenticode; происхождение всех файлов подтверждается GitHub Artifact Attestations (`gh attestation verify`). Подробнее: [CODE_SIGNING.md](https://github.com/NuLevka/Smooth-Orbit/blob/v1.3.4/CODE_SIGNING.md).

[Документация и снимки интерфейса](https://github.com/NuLevka/Smooth-Orbit/tree/v1.3.4#readme) · [Лицензии компонентов](https://github.com/NuLevka/Smooth-Orbit/blob/v1.3.4/NOTICE.md)
