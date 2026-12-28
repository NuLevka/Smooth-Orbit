# Сборка Smooth Orbit 1.2.0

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
./build-engine.ps1
# Выполни команды шага «Build and test CPU Temp» из .github/workflows/release.yml.
python package.py out/bin out/release
python setup/verify.py out/release
```

При любой ошибке останови сборку. Используй чистый каталог out, Git и PowerShell 7. Скрипт build-engine.ps1 получает закреплённые коммиты Halo Battery и Circularity. Для Silky он открывает доступ к внутренним классам движка Circularity через InternalsVisibleTo. Компоненты .NET публикуются вместе с рантаймом. Внешний FFmpeg извлекается из проверенного архива Circularity.

CPU Temp собирается из cpu-temp и cpu-setup с проверкой SHA-256 и Authenticode официального установщика PawnIO. Сборка не устанавливает драйвер. Тесты движка используют синтетические устройства и локальную временную базу SQLite. Реальные датчики и UAC проверяй на физическом ПК.

Для сборки WPF нужен .NET Framework 4.8 с csc.exe. Скрипт package.py проверяет SHA-256 Everything, собирает OrbitTools и единый Smooth-Orbit-Setup.exe с вложенным Enhanced Full. В режиме Standard установщик исключает Syncthing. Для проверенного вложенного архива мастер задаёт RemoteSigned только дочернему процессу Windows PowerShell. Настройки компьютера и пользователя не меняются. Для проверки PDF используй `out/engine/Silky.exe --pdf-test путь-к-файлу.pdf`.

package.py получает архив Syncthing 2.2.0, проверяет SHA-256 и формирует Orbit-Runtime.zip, четыре установочных архива и SHA256SUMS.txt. Full содержит Orbit-Runtime.zip. Уменьшенные пакеты загружают его с той же страницы релиза. Для локальной проверки компактного пакета через -TestFolder задай ORBIT_TEST_RUNTIME с полным путём к этой же сборке Orbit-Runtime.zip. В обычной установке переменная игнорируется.

Рендеры для проверки интерфейса

```powershell
out/bin/smooth.exe --render settings-look look.png ru scale=1 accent=#ff791a
out/bin/smooth.exe --render localsend transfer.png ru scale=1 accent=#ff791a
out/bin/smooth.exe --render converter converter.png ru scale=1 accent=#ff791a
```

Для релиза публикуй исходники тега, ссылки на исходники зависимостей из NOTICE.md и все файлы out/release. Не включай рабочий профиль, настройки, ключи и журналы.
