# Code Signing Policy / Политика подписи кода

**Smooth Orbit** — открытый проект под лицензией **GPL-3.0-only** ([fursonek/smooth](https://github.com/fursonek/smooth) fork).

## Build Provenance (действует сейчас)

Все официальные релизы начиная с **v1.0.1** собираются исключительно на стандартных GitHub-hosted раннерах (`windows-latest` / **MSVC**) через [`.github/workflows/release.yml`](.github/workflows/release.yml) и получают криптографическое подтверждение происхождения **GitHub Artifact Attestation** (Sigstore).

Проверить подлинность скачанного архива или `smooth.exe` можно командой GitHub CLI:

```powershell
gh attestation verify Smooth-Orbit-Setup.exe --repo NuLevka/Smooth-Orbit
gh attestation verify Smooth-Orbit-Standard-Full.zip --repo NuLevka/Smooth-Orbit
gh attestation verify Smooth-Orbit-Enhanced-Full.zip --repo NuLevka/Smooth-Orbit
```

## Code Signing (SignPath Foundation)

Free code signing is provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/) *(заявка подаётся владельцем репозитория; шаг подписи в `release.yml` уже подготовлен и активируется автоматически после добавления `SIGNPATH_ORGANIZATION_ID` и `SIGNPATH_API_TOKEN`)*.

### Scope / Какие файлы подписываются

- **Собираются из открытого кода этого репозитория (подлежат подписи):**
  - `smooth.exe` — основная оболочка панели (Rust / MSVC);
  - `Silky\send.exe` — модуль LocalSend v2 (Go);
  - `Silky\Silky.dll` — мост конвертации (.NET 10).
- **Включены неизменёнными с проверкой SHA-256 (не подписываются этим проектом):** `PawnIO_setup.exe` (с оригинальной подписью автора), `ffmpeg.exe`, `hidapi.dll` и `Syncthing 2.2.0` (только в `Enhanced`).
- **Не включены в комплект:** сторонние приложения (`Everything`, `LocalSend` desktop/mobile, `Obsidian`, `Incy VPN`, `PowerToys`).

### Team & Roles / Роли

- **Author & Maintainer:** [NuLevka](https://github.com/NuLevka)
- **Reviewers / Approvers:** назначаются владельцем репозитория перед активацией `release-signing` политики в SignPath Foundation (с включённой 2FA).

### Privacy Policy

Подробное описание обработки данных и сетевых обращений находится в разделе [«Приватность и безопасность»](README.md#приватность-и-безопасность) файла `README.md`. Без аккаунтов, телеметрии и скрытых запросов.
