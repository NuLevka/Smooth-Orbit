# Smooth Orbit 1.2.0

Smooth Orbit is an independent, modified fork of [Smooth](https://github.com/fursonek/smooth) by fursonek and the Smooth contributors. It is not an official release of the upstream project.

Modifications by Nulevka, 2026-12-29. Distributed under GPL-3.0-only. See [LICENSE](LICENSE). Existing author and component notices are preserved in the source tree. The compose, motion and shapes components retain their own license files where present.

Smooth Orbit operates as an autonomous Windows hub: its built-in modules (device battery monitor, file converter, local file transfer server, fast search index, built-in preview/clipboard saver, CPU temperature sensor helper, and folder sync in Enhanced) run inside Orbit's own isolated profile with upstream auto-updaters disabled. They are updated only as part of Smooth Orbit releases. Original third-party projects are not affiliated with or endorsing Smooth Orbit, and all required licenses and notices remain preserved below.

This distribution adds configurable widgets, a standalone converter, file transfers, custom colour controls, a unified installer, optional integrations, a separate local profile, updated graphics and public release checks. The orbital mark was redrawn with a single satellite using geometric primitives, inspired by an Orbit icon on [SVG Repo](https://www.svgrepo.com/vectors/orbit/). The original SVG is not distributed.

Corresponding source and build instructions are available in the [v1.2.0 source tree](https://github.com/NuLevka/Smooth-Orbit/tree/v1.2.0) and in the source archives on GitHub Releases. Obsidian and Incy are not bundled. No warranty is provided.

Input language support adapted from koteykinoff/Smooth-Orbit (b5ddc53), with Core Temp and update ideas from 5c70879, GPL-3.0.
The bundled CPU-Temp.exe includes [LibreHardwareMonitorLib 0.9.6](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/v0.9.6) ([MPL 2.0](https://www.mozilla.org/MPL/2.0/), unmodified source at the linked tag), .NET and their dependencies. The unmodified [PawnIO Setup 2.2.0](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0) is redistributed under its installer permission. All rights reserved.

Silky uses code built from [Halo Battery 2.1.1](https://github.com/HeyOkay/HaloBattery/releases/tag/v2.1.1) (GPL-3.0 with additional permission, [corresponding source and build scripts](https://github.com/HeyOkay/HaloBattery/tree/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb), [third-party notices](https://github.com/HeyOkay/HaloBattery/blob/v2.1.1/THIRD_PARTY_LICENSES.md)) and [Circularity 0.8.1](https://github.com/AtharvGogia/Circularity-for-Windows/releases/tag/v0.8.1) (MIT, copyright 2026 Atharv Gogia, [corresponding source](https://github.com/AtharvGogia/Circularity-for-Windows/tree/1e5b6982033f7b490d727d5e12a4201b48db171b)). Their license files are preserved. Circularity includes FFmpeg ([LGPL 2.1, sources and build recipe](https://github.com/AtharvGogia/Circularity-for-Windows/tree/v0.8.1/build/ffmpeg)) and other dependencies listed in its licenses directory. The build adds Silky to Circularity’s InternalsVisibleTo list. The original source revisions and build changes are pinned in build-engine.ps1. Compact packages fetch the runtime at install time.

Enhanced includes unmodified [Syncthing 2.2.0](https://github.com/syncthing/syncthing/tree/v2.2.0) (MPL-2.0, license and authors included). Silky uses Microsoft.Data.Sqlite and its SQLite dependencies. Upstream license files accompany the runtime.

Everything 1.4.1.1032 x64 © 2026 voidtools. The unmodified portable executable and language file are bundled with Search/License.txt. Incy is an optional download from INCY-DEV, not part of this package.
