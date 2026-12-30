# Code Signing & Verification Policy

**Smooth Orbit** — открытый проект под лицензией **GPL-3.0-only** ([fursonek/smooth](https://github.com/fursonek/smooth) fork).

## Build Provenance (активно)

Все официальные релизы начиная с **v1.0.1** собираются исключительно на стандартных GitHub-hosted раннерах (`windows-latest` / **MSVC**, `/DEBUG:NONE`) через [`.github/workflows/release.yml`](.github/workflows/release.yml) и получают криптографическое подтверждение происхождения **GitHub Artifact Attestation** (Sigstore).

Проверить подлинность скачанных файлов можно командой GitHub CLI:

```powershell
gh attestation verify Smooth-Orbit-Setup.exe --repo NuLevka/Smooth-Orbit
gh attestation verify Smooth-Orbit-Core.zip --repo NuLevka/Smooth-Orbit
gh attestation verify Orbit-Transfer.zip --repo NuLevka/Smooth-Orbit
gh attestation verify Orbit-Search.zip --repo NuLevka/Smooth-Orbit
gh attestation verify Orbit-Battery.zip --repo NuLevka/Smooth-Orbit
gh attestation verify Orbit-Converter.zip --repo NuLevka/Smooth-Orbit
gh attestation verify Orbit-CpuTemp.zip --repo NuLevka/Smooth-Orbit
gh attestation verify Orbit-Sync.zip --repo NuLevka/Smooth-Orbit
gh attestation verify Orbit-Files.zip --repo NuLevka/Smooth-Orbit
gh attestation verify Orbit-TaskManager.zip --repo NuLevka/Smooth-Orbit
```

## Code Signing (SignPath Foundation)

Бесплатная подпись кода для open-source проектов доступна через [SignPath.io](https://signpath.io/) / [SignPath Foundation](https://signpath.org/) (шаг подписи уже встроен в `.github/workflows/release.yml` и включается автоматически после добавления `SIGNPATH_ORGANIZATION_ID` и `SIGNPATH_API_TOKEN`).

### Scope / Какие файлы подписываются при активации SignPath

- `smooth.exe` — оболочка панели (Rust / MSVC);
- `OrbitTools.exe` — вспомогательная утилита (.NET Framework);
- `CPU-Temp.exe` — установщик датчика CPU (.NET Framework / .NET 10 без WinForms);
- `Silky\send.exe` — модуль локальной передачи файлов (Go);
- `Silky\Battery\OrbitBattery.dll` — модуль заряда устройств и серверов (.NET 10);
- `Silky\Convert\OrbitConvert.dll` — модуль конвертера и PDF-обложек (.NET 10);
- `Files\current\OrbitFiles.exe` — файловый менеджер Orbit (Rust / MSVC);
- `TaskManager\OrbitTaskManager.exe` — диспетчер задач Orbit (Rust / MSVC).

Сторонние бинарные файлы включены неизменёнными с проверкой SHA-256: `Everything.exe` (подпись voidtools), `PawnIO_setup.exe` (подпись автора), `ffmpeg.exe`, `hidapi.dll`, `syncthing.exe`.

## Ложные срабатывания антивирусов

Все релизные файлы проходят проверку **Microsoft Defender (`MpCmdRun.exe -ScanType 3`)** в CI и локально перед публикацией. Поскольку Smooth Orbit работает с глобальными клавишами (`Win`, `Alt+Tab`), буфером обмена и скрывает панель задач Windows, неподписанные сборки иногда вызывают предупреждение SmartScreen или облачной эвристики `!ml`.

- При ложном срабатывании можно отправить файл на проверку в [Microsoft Security Intelligence](https://www.microsoft.com/en-us/wdsi/filesubmission) (раздел *Software developer*).
- Всегда сверяй SHA-256 с `SHA256SUMS.txt` и проверяй аттестацию Sigstore.

## Team & Privacy

- **Author & Maintainer:** [NuLevka](https://github.com/NuLevka)
- **Security & Verification:** [README.md](README.md#безопасность-и-проверка-сборок) · [SECURITY.md](SECURITY.md)
