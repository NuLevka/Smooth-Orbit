# Сборка Smooth Orbit 1.8.0

Официальные релизы собираются автоматически в **GitHub Actions** ([`.github/workflows/release.yml`](.github/workflows/release.yml)) на `windows-latest` родным компилятором Microsoft **MSVC (`x86_64-pc-windows-msvc`)** с флагом `/DEBUG:NONE` и аттестацией происхождения **Sigstore**.

## Требования

Windows 11 x64, Rust stable для Windows (MSVC), Windows SDK с компилятором ресурсов, Go 1.27+, .NET SDK 10, .NET Framework 4.8 (`csc.exe`) и Python 3.11+.

## Команды сборки (PowerShell 7)

```powershell
$env:CARGO_ENCODED_RUSTFLAGS = "-Clink-arg=/DEBUG:NONE" + [char]31 + "--remap-path-prefix=$HOME=/user" + [char]31 + "--remap-path-prefix=$pwd=/src"
cargo test --release --locked
cargo build --release --locked -p smooth-shell
New-Item -ItemType Directory -Force out/bin/Silky
Copy-Item target/release/smooth.exe out/bin/

Push-Location send
go test ./...
go vet ./...
go build -trimpath -buildvcs=false -ldflags "-s -w" -o ../out/bin/Silky/send.exe .
Pop-Location

./build-engine.ps1
# Сборка CPU Temp (см. шаг «Build and test CPU Temp» в .github/workflows/release.yml)

# Собери модули по шагам .github/workflows/release.yml из чистых тегов.
# В out/files/Files и out/taskmgr/TaskManager нужны пропатченные сборки и лицензии.
python -X utf8 package.py out/bin out/release --files-dir out/files --taskmgr-dir out/taskmgr
python -X utf8 setup/verify.py out/release
```

## Упаковка модулей

Скрипт `package.py` проверяет SHA-256 всех внешних зависимостей (`Everything`, `Syncthing`, `PawnIO`) и формирует:

- `Smooth-Orbit-Core.zip` (~3,1 МБ) и единый установщик `Smooth-Orbit-Setup.exe` (~3,2 МБ);
- **8 независимых модульных пакетов**: `Orbit-Transfer.zip` (~3,2 МБ), `Orbit-Search.zip` (~1,8 МБ), `Orbit-Battery.zip` (~52,0 МБ), `Orbit-Converter.zip` (~99,4 МБ, включая `FFmpeg`), `Orbit-CpuTemp.zip` (~40,2 МБ, без WinForms), `Orbit-Sync.zip` (~13,9 МБ), `Orbit-Files.zip` (~41,3 МБ), `Orbit-TaskManager.zip` (~18,8 МБ);
- автономные архивы `Smooth-Orbit-Standard-Full.zip` и `Smooth-Orbit-Enhanced-Full.zip` (включают базовые модули в пределах лимита обновлятора 256 МиБ; `Orbit-Files.zip` и `Orbit-TaskManager.zip` ставятся отдельно через установщик или менеджер модулей);
- `SHA256SUMS.txt` со всеми контрольными суммами.

Для локальной проверки установки без публикации в релиз задай переменную `ORBIT_TEST_PACKS` с полным путём к `out/release` и используй `-TestFolder` (либо `Smooth-Orbit-Setup.exe --test-core / --test-battery / --test-standard / --test-enhanced`). В обычной установке эта переменная игнорируется.

## Рендеры интерфейса

```powershell
out/bin/smooth.exe --render dock dock.png
out/bin/smooth.exe --render converter converter.png
out/bin/smooth.exe --render localsend localsend.png
out/bin/smooth.exe --render settings-modules modules.png
```
