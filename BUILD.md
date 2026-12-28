# Сборка Smooth Orbit 1.0.5

Официальные релизы собираются автоматически в **GitHub Actions** ([`.github/workflows/release.yml`](.github/workflows/release.yml)) на `windows-latest` родным компилятором Microsoft **MSVC (`x86_64-pc-windows-msvc`)** — это повышает прозрачность и снижает число ложных срабатываний антивирусов по сравнению с MinGW.

Windows 11 x64, Rust stable для Windows, Windows SDK с компилятором ресурсов, Go 1.27.5, .NET SDK 10 и Python 3.11+. Пакеты ZIP не содержат каталогов разработки или профиля сборщика. Обязательны Cargo.lock и установленный компилятор ресурсов, иначе EXE может оказаться без значка.

Из корня исходников в PowerShell

```powershell
$env:CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=Builder"+[char]31+"--remap-path-prefix=$pwd=Orbit"
cargo test --release --locked
cargo build --release --locked
New-Item -ItemType Directory -Force out/bin/Silky
Copy-Item target/release/smooth.exe out/bin/
Push-Location send
go test ./...
go vet ./...
go build -trimpath -buildvcs=false -ldflags "-s -w" -o ../out/bin/Silky/send.exe .
Pop-Location
dotnet publish bridge/Silky.csproj -c Release -r win-x64 --self-contained -o out/bridge -p:DebugType=None -p:DebugSymbols=false
Copy-Item out/bridge/Silky.* out/bin/Silky/
python package.py out/bin out/release
```

При любой ошибке останови сборку. Для GNU нужен линкер MinGW и windres. Для сборки package.py загружает два официальных архива, сверяет SHA-256 и создаёт по два ZIP каждой редакции. В Full находятся оба архива. Компактные пакеты загружают их при установке. Настольная среда .NET для Silky входит в дистрибутив Circularity. Мастер устанавливает только выбранные компоненты. Проверка без установки в распакованном каталоге выполняется командой `powershell -NoProfile -File .\Install.ps1 -VerifyOnly`.

Рендеры для проверки интерфейса

```powershell
out/bin/smooth.exe --render settings-look look.png ru scale=1 accent=#ff791a
out/bin/smooth.exe --render localsend transfer.png ru scale=1 accent=#ff791a
```

Исходники должны оставаться доступными вместе с соответствующими бинарными выпусками. При публикации прикладывай архив исходников данного тега, SHA256SUMS.txt и оба ZIP. Не включай рабочий профиль, конфигурации клиентов, временные файлы, ключи подписи и локальные пути.

## Дополнительный CPU-Temp.exe

Для сборки отдельного файла выполни команды шага «Build and test optional CPU Temp» из [.github/workflows/release.yml](.github/workflows/release.yml) в PowerShell 7 на Windows 11 x64. Нужны .NET SDK 10 и системный компилятор .NET Framework 4.x. Запускай сборку с чистыми out/cpu и out/payload.zip.

Аргумент `--test` проверяет распаковку, фильтры и создание описания задания без регистрации, загрузки драйвера и запроса UAC. На реальном ПК проверь установку из своей учётной записи администратора, показания под нагрузкой, повторный вход и отключение через повторный запуск. После остановки задания проверь возврат к резервному источнику или отсутствие показаний через 8 секунд плюс интервал панели.
