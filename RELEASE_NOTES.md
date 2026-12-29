## Smooth Orbit 1.3.6 · Windows 11 x64

[**Скачать установщик (~3.1 МБ)**](https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.3.6/Smooth-Orbit-Setup.exe) · [Суммы SHA-256](https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.3.6/SHA256SUMS.txt)

Обновление **Smooth Orbit 1.3.6**: главный тумблер раздела «Лимиты ИИ» вверху страницы и автоматический запуск остановленного драйвера `PawnIO` в модуле **CPU Temp**.

### Что изменилось после 1.3.5

- **Главный тумблер лимитов ИИ.** Переключатель переименован в **«Отображать расход лимитов ИИ»** и перенесён на самый верх раздела «Лимиты ИИ» над списком источников данных.
- **Автозапуск остановленного драйвера PawnIO.** Исправлена ситуация, когда драйвер `PawnIO` уже был зарегистрирован в Windows, но находился в остановленном состоянии — теперь `CPU Temp` автоматически переводит его на автозапуск (если был Manual/Disabled) и запускает через `sc.exe`.
- **Надёжный перезапуск задачи CPU Temp.** Установщик задаёт `MultipleInstances = StopExisting`, дожидается остановки предыдущего процесса перед запуском нового и проверяет наличие свежих данных при автоматической переустановке.
- **Самовосстановление фонового опроса.** При отсутствии показаний температуры фоновый процесс пробует запустить остановленный `PawnIO` и переоткрывает LibreHardwareMonitor.

### Перед установкой

- Базовый **Smooth-Orbit-Setup.exe** весит ~3.1 МБ; 6 независимых модулей (`Orbit-Battery`, `Orbit-Converter`, `Orbit-Transfer`, `Orbit-Search`, `Orbit-CpuTemp`, `Orbit-Sync`) можно выбрать в установщике или дозагрузить/удалить в **Настройки → Модули и фичи**.
- Для офлайн-установки и обновления с `1.0.5–1.3.5` сохранены архивы `Standard-Full` и `Enhanced-Full`.
- Установщик пока без коммерческой подписи Authenticode; происхождение всех файлов подтверждается GitHub Artifact Attestations (`gh attestation verify`). Подробнее: [CODE_SIGNING.md](https://github.com/NuLevka/Smooth-Orbit/blob/v1.3.6/CODE_SIGNING.md).

[Документация и снимки интерфейса](https://github.com/NuLevka/Smooth-Orbit/tree/v1.3.6#readme) · [Лицензии компонентов](https://github.com/NuLevka/Smooth-Orbit/blob/v1.3.6/NOTICE.md)
