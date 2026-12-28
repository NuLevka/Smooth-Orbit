# Сборка Smooth Orbit 1.3.1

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

python -X utf8 package.py out/bin out/release
python -X utf8 setup/verify.py out/release
```

## Упаковка модулей

Скрипт `package.py` проверяет SHA-256 всех внешних зависимостей (`Everything`, `Syncthing`, `PawnIO`) и формирует:

- `Smooth-Orbit-Core.zip` (~2.4 МБ) и единый установщик `Smooth-Orbit-Setup.exe` (~2.5 МБ);
- **5 независимых модульных пакетов**: `Orbit-Transfer.zip`, `Orbit-Search.zip`, `Orbit-Engine.zip` (включая `FFmpeg`), `Orbit-CpuTemp.zip`, `Orbit-Sync.zip`;
- автономные архивы `Smooth-Orbit-Standard-Full.zip` и `Smooth-Orbit-Enhanced-Full.zip` для офлайн-установки и обновления с `1.0.5–1.2.0`;
- `SHA256SUMS.txt` со всеми контрольными суммами.

Для локальной проверки установки без публикации в релиз задай переменную `ORBIT_TEST_PACKS` с полным путём к `out/release` и используй `-TestFolder` (либо `Smooth-Orbit-Setup.exe --test-core / --test-standard / --test-enhanced`). В обычной установке эта переменная игнорируется.

## Рендеры интерфейса

```powershell
out/bin/smooth.exe --render dock dock.png
out/bin/smooth.exe --render converter converter.png
out/bin/smooth.exe --render localsend localsend.png
out/bin/smooth.exe --render settings-modules modules.png
```
