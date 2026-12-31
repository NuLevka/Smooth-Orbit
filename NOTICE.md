# Smooth Orbit 1.8.0

Smooth Orbit is an independent, modified fork of [Smooth](https://github.com/fursonek/smooth) by fursonek and the Smooth contributors. It is not an official release of the upstream project.

Modifications by Nulevka, 2026-12-31. Distributed under GPL-3.0-only. See [LICENSE](LICENSE). Existing author and component notices are preserved in the source tree. The `compose`, `motion` and `shapes` crates retain their own license files where present.

Smooth Orbit operates as a lightweight modular Windows hub: the base installer (~3.2 MB) ships only the core shell, and optional feature packs (`Orbit-Transfer.zip`, `Orbit-Search.zip`, `Orbit-Battery.zip`, `Orbit-Converter.zip`, `Orbit-CpuTemp.zip`, `Orbit-Sync.zip`, `Orbit-Files.zip`, `Orbit-TaskManager.zip`) can be selected at install time, downloaded on demand with SHA-256 verification, or removed from **Settings → Modules and features**. Built-in modules run inside Orbit's own isolated profile with upstream auto-updaters disabled. Original third-party projects are not affiliated with or endorsing Smooth Orbit, and all required licenses remain preserved.

Corresponding source and build instructions are available in the [v1.8.0 source tree](https://github.com/NuLevka/Smooth-Orbit/tree/v1.8.0) and on GitHub Releases. Obsidian and Incy VPN are not bundled. No warranty is provided.

## Third-Party Components

- **Smooth** — upstream base under GPL-3.0-only ([fursonek/smooth](https://github.com/fursonek/smooth)).
- **Lucide Icons** — official 24×24 SVG icon definitions (`repeat`, `clipboard-list`, `radio`, `cloud`, `shield`, `shield-check`) rendered via Direct2D under the ISC License ([lucide-icons/lucide](https://github.com/lucide-icons/lucide)).
- **Input language & sensor ideas** — adapted from koteykinoff/Smooth-Orbit (`b5ddc53`, `5c70879`), GPL-3.0.
- **Orbit mark** — redrawn from geometric primitives, inspired by an Orbit vector on [SVG Repo](https://www.svgrepo.com/vectors/orbit/). Original SVG is not distributed.
- **Halo Battery 2.1.1** (`Orbit-Battery.zip`) — [HeyOkay/HaloBattery](https://github.com/HeyOkay/HaloBattery/tree/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb) (GPL-3.0 with additional permission; `THIRD_PARTY_LICENSES.md` and `hidapi` BSD license included in `Silky/Battery/licenses/`).
- **Circularity 0.8.1** (`Orbit-Converter.zip`) — [AtharvGogia/Circularity-for-Windows](https://github.com/AtharvGogia/Circularity-for-Windows/tree/1e5b6982033f7b490d727d5e12a4201b48db171b) (MIT, © 2026 Atharv Gogia). Build adds `OrbitConvert` to `InternalsVisibleTo` (pinned in `build-engine.ps1`). Includes **FFmpeg** (LGPL 2.1; sources and build recipe at `v0.8.1/build/ffmpeg`).
- **Microsoft.Data.Sqlite & SQLitePCLRaw** (`Orbit-Battery.zip`) — MIT / Apache-2.0, license files included.
- **LibreHardwareMonitorLib 0.9.6** (`Orbit-CpuTemp.zip`) — [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/v0.9.6) (MPL-2.0).
- **PawnIO Setup 2.2.0** (`Orbit-CpuTemp.zip`) — unmodified official installer by [namazso](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0), verified by SHA-256 and Authenticode signature at build time. All rights reserved.
- **Syncthing 2.2.0** (`Orbit-Sync.zip`) — unmodified [syncthing/syncthing](https://github.com/syncthing/syncthing/tree/v2.2.0) (MPL-2.0, license and authors included).
- **Everything 1.4.1.1032 x64** (`Orbit-Search.zip`) — © 2026 voidtools. Unmodified portable binary and language file bundled with `Search/License.txt`.
- **LocalSend v2 protocol** (`Orbit-Transfer.zip`) — standalone Go helper (`send/`); compatible with LocalSend on Windows, macOS, Android and iOS.
- **RustyFiles 1.3.5** (`Orbit-Files.zip`) — built from [gelenmedya/rustyfiles](https://github.com/gelenmedya/rustyfiles/tree/v1.3.5) (MIT License, included in `Files/current/LICENSE`) with Orbit's deep integration patch [`patches/patch_orbit_files.py`](patches/patch_orbit_files.py) (redirects all Settings entry points to Smooth Orbit, omits `Update.exe`, `rf-shellguard`, and `rf-launcher`, strips duplicate dock/Start/search/add-ons/ferry/shelf/converter/updater/promo UI and dead links, rebrands UI/Win32/localization values to Orbit Files with its own `orbit-files.ico` icon, restores on-demand Spacebar preview with 4-second deferred auto-exit after closing and no background tray icon, and adds live hot-reload for `settings.toml`).
- **Argus 0.10.1** (`Orbit-TaskManager.zip`) — built from [Ray-lea/Argus](https://github.com/Ray-lea/Argus/tree/v0.10.1) (AGPL-3.0-or-later; full license text included in `TaskManager/LICENSE-AGPL-3.0.txt`) with Orbit's deep integration patch [`patches/patch_orbit_taskmgr.py`](patches/patch_orbit_taskmgr.py) (redirects Settings/`Ctrl+,` to Smooth Orbit, hides duplicate Components/About/rules/updater/nag dialogs and dead `taskManagerFade` option, isolates config to `dev.smoothorbit.taskmanager` and privileged helper namespace to `OrbitTaskManagerPrivileged`, rebrands UI/Win32/localization values to Orbit Task Manager with its own `orbit-taskmgr.ico` icon, adds custom `accentColor` support, and adds 1-second live hot-reload for `settings.json`).
- **Incy VPN** — optional external download from `INCY-DEV` on explicit user request, verified by SHA-256; not bundled in any archive.
