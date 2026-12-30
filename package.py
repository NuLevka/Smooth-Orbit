"""Assemble clean, auditable modular packages and backward-compatible Full ZIPs."""
from pathlib import Path
from hashlib import sha256
from zipfile import ZipFile, ZIP_DEFLATED
import argparse
import os
from setup.build import wizard, compile_app
import subprocess
import tempfile
import shutil
from urllib.request import urlopen

SYNC_URL = 'https://github.com/syncthing/syncthing/releases/download/v2.2.0/syncthing-windows-amd64-v2.2.0.zip'
SYNC_SHA = 'b1d231de3656f3f0160f0cac88c6652da8e568827971a7b418b2c07de3184315'
SYNC_DIR = 'syncthing-windows-amd64-v2.2.0'
RF_URL = 'https://github.com/gelenmedya/rustyfiles/releases/download/v1.3.5/rustyfiles-win-Portable.zip'
RF_SHA = '36dd7a4bacb038250134dc4ae70440381e5509d9f772e8ca731f799dfd6b97da'
ARGUS_URL = 'https://github.com/Ray-lea/Argus/releases/download/v0.10.1/Argus_0.10.1_x64.exe'
ARGUS_SHA = '812d1f60254ccd0c14a24a18b55605aa0f109dde2b6a08b99feb15e0d8238a54'

ROOT = Path(__file__).resolve().parent
COMMON = [
    'Install.cmd', 'Install.ps1', 'README.md', 'NOTICE.md', 'CHANGELOG.md',
    'LICENSE', 'config.toml', 'BUILD.md', 'RELEASE_NOTES.md', 'SECURITY.md',
    'CODE_SIGNING.md',
]
RES = [
    'docs/logo.png', 'docs/settings-look.png', 'docs/dock.png',
    'docs/localsend.png', 'docs/converter.png', 'docs/about.png',
    'docs/installer.png', 'docs/modules.png', 'docs/ai.png',
    'docs/home.png', 'docs/start.png', 'docs/clips.png',
]
EXTRA = ['Syncthing.md', 'LAN.txt', 'Server.txt']
CORE_BINS = ['smooth.exe', 'OrbitTools.exe']


def digest(file):
    return sha256(file.read_bytes()).hexdigest()


def prepare_tools(binaries):
    search = binaries / 'Search'
    search.mkdir(parents=True, exist_ok=True)
    compile_app('OrbitTools', binaries / 'OrbitTools.exe', {})
    wizard(binaries.parent / 'Wizard.exe')
    with tempfile.TemporaryDirectory() as work:
        archive = Path(work) / 'everything.zip'
        with urlopen('https://www.voidtools.com/Everything-1.4.1.1032.x64.zip', timeout=90) as r:
            archive.write_bytes(r.read())
        if digest(archive) != '698df475ec44e638f66f1b6a32d28fea613cec78d3b6310e6abe53431eeb940c':
            raise RuntimeError('Everything checksum mismatch')
        with ZipFile(archive) as z:
            for name in ['Everything.exe', 'Everything.lng']:
                (search / name).write_bytes(z.read('everything.exe' if name.endswith('.exe') else name))
    shutil.copyfile(ROOT / 'setup/Everything-License.txt', search / 'License.txt')


def build_packs(binaries, base, out, files_dir=None, taskmgr_dir=None):
    packs = {}

    transfer = out / 'Orbit-Transfer.zip'
    with ZipFile(transfer, 'w', ZIP_DEFLATED, compresslevel=9) as z:
        z.write(binaries / 'Silky/send.exe', 'Silky/send.exe')
    packs['Orbit-Transfer.zip'] = transfer

    search = out / 'Orbit-Search.zip'
    with ZipFile(search, 'w', ZIP_DEFLATED, compresslevel=9) as z:
        for f in ['Everything.exe', 'Everything.lng', 'License.txt']:
            z.write(binaries / 'Search' / f, 'Search/' + f)
    packs['Orbit-Search.zip'] = search

    cputemp = out / 'Orbit-CpuTemp.zip'
    with ZipFile(cputemp, 'w', ZIP_DEFLATED, compresslevel=6) as z:
        z.write(base / 'CPU-Temp.exe', 'CPU-Temp.exe', compress_type=0)
    packs['Orbit-CpuTemp.zip'] = cputemp

    battery = out / 'Orbit-Battery.zip'
    with ZipFile(battery, 'w', ZIP_DEFLATED, compresslevel=9) as z:
        for file in sorted((base / 'battery').rglob('*')):
            if not file.is_file():
                continue
            rel = file.relative_to(base / 'battery').as_posix()
            z.write(file, 'Silky/Battery/' + rel)
    packs['Orbit-Battery.zip'] = battery

    converter = out / 'Orbit-Converter.zip'
    with ZipFile(converter, 'w', ZIP_DEFLATED, compresslevel=9) as z:
        for file in sorted((base / 'convert').rglob('*')):
            if not file.is_file():
                continue
            rel = file.relative_to(base / 'convert').as_posix()
            z.write(file, 'Silky/Convert/' + rel)
    packs['Orbit-Converter.zip'] = converter

    sync_src = base / 'syncthing.zip'
    with urlopen(SYNC_URL, timeout=120) as response, sync_src.open('wb') as target:
        shutil.copyfileobj(response, target)
    if digest(sync_src) != SYNC_SHA:
        raise RuntimeError('Syncthing checksum mismatch')

    sync_pack = out / 'Orbit-Sync.zip'
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        with ZipFile(sync_src) as z:
            z.extractall(tmp)
        with ZipFile(sync_pack, 'w', ZIP_DEFLATED, compresslevel=6) as z:
            for file in sorted((tmp / SYNC_DIR).rglob('*')):
                if file.is_file():
                    z.write(file, SYNC_DIR + '/' + file.relative_to(tmp / SYNC_DIR).as_posix())
            for doc in EXTRA:
                z.write(ROOT / doc, doc)
    packs['Orbit-Sync.zip'] = sync_pack

    rf_pack = out / 'Orbit-Files.zip'
    if files_dir is not None:
        src_files = files_dir / 'Files' if (files_dir / 'Files').is_dir() else files_dir
        if not (src_files / 'current' / 'OrbitFiles.exe').is_file() or not (src_files / '.portable').is_file():
            raise RuntimeError(f'Missing stripped OrbitFiles.exe or .portable in {src_files}')
        with ZipFile(rf_pack, 'w', ZIP_DEFLATED, compresslevel=6) as z:
            for file in sorted(src_files.rglob('*')):
                if not file.is_file():
                    continue
                rel = file.relative_to(src_files).as_posix()
                if rel.lower().split('/')[-1] in ('update.exe', 'rustyfiles-shellguard.exe', 'rustyfiles-launcher.exe'):
                    continue
                z.write(file, 'Files/' + rel)
    else:
        rf_src = base / 'rustyfiles-win-Portable.zip'
        with urlopen(RF_URL, timeout=180) as response, rf_src.open('wb') as target:
            shutil.copyfileobj(response, target)
        if digest(rf_src) != RF_SHA:
            raise RuntimeError('RustyFiles checksum mismatch')
        with tempfile.TemporaryDirectory() as work:
            tmp = Path(work)
            with ZipFile(rf_src) as z:
                z.extractall(tmp)
            with ZipFile(rf_pack, 'w', ZIP_DEFLATED, compresslevel=6) as z:
                for file in sorted(tmp.rglob('*')):
                    if not file.is_file():
                        continue
                    rel = file.relative_to(tmp).as_posix()
                    leaf = rel.lower().split('/')[-1]
                    if leaf in ('update.exe', 'rustyfiles-shellguard.exe', 'rustyfiles-launcher.exe'):
                        continue
                    if rel.lower() == 'current/rustyfiles.exe':
                        z.write(file, 'Files/current/OrbitFiles.exe')
                    else:
                        z.write(file, 'Files/' + rel)
    packs['Orbit-Files.zip'] = rf_pack

    argus_pack = out / 'Orbit-TaskManager.zip'
    if taskmgr_dir is not None:
        src_tm = taskmgr_dir / 'TaskManager' if (taskmgr_dir / 'TaskManager').is_dir() else taskmgr_dir
        exe = src_tm / 'OrbitTaskManager.exe'
        lic = src_tm / 'LICENSE-AGPL-3.0.txt'
        if not exe.is_file() or not lic.is_file():
            raise RuntimeError(f'Missing stripped OrbitTaskManager.exe or LICENSE-AGPL-3.0.txt in {src_tm}')
        with ZipFile(argus_pack, 'w', ZIP_DEFLATED, compresslevel=6) as z:
            z.write(exe, 'TaskManager/OrbitTaskManager.exe')
            z.write(lic, 'TaskManager/LICENSE-AGPL-3.0.txt')
    else:
        argus_src = base / 'Argus_0.10.1_x64.exe'
        with urlopen(ARGUS_URL, timeout=180) as response, argus_src.open('wb') as target:
            shutil.copyfileobj(response, target)
        if digest(argus_src) != ARGUS_SHA:
            raise RuntimeError('Argus checksum mismatch')
        argus_notice = (
            'Argus v0.10.1\n'
            'License: AGPL-3.0-or-later\n'
            'Upstream source: https://github.com/Ray-lea/Argus/tree/v0.10.1\n'
            'Official binary: https://github.com/Ray-lea/Argus/releases/tag/v0.10.1\n'
            'Packaged for Smooth Orbit.\n'
        ).encode('utf-8')
        with ZipFile(argus_pack, 'w', ZIP_DEFLATED, compresslevel=6) as z:
            z.write(argus_src, 'TaskManager/OrbitTaskManager.exe')
            z.writestr('TaskManager/LICENSE-AGPL-3.0.txt', argus_notice)
    packs['Orbit-TaskManager.zip'] = argus_pack

    for name, path in packs.items():
        with ZipFile(path) as z:
            if z.testzip() is not None:
                raise RuntimeError(f'Pack damaged: {name}')

    return packs


def package_bundle(binaries, out, zip_name, root_name, bundled_packs, packs_sha, include_extra_docs):
    with tempfile.TemporaryDirectory() as work:
        dest = Path(work) / root_name
        manifest = {'Wizard.exe': binaries.parent / 'Wizard.exe'}
        for file in COMMON + RES + (EXTRA if include_extra_docs else []):
            manifest[file] = ROOT / file
        manifest['modules/packs.sha256'] = packs_sha
        for f in CORE_BINS:
            manifest['bin/' + f] = binaries / f
        for pack_path in bundled_packs:
            manifest['modules/' + pack_path.name] = pack_path
        for file, source in manifest.items():
            target = dest / file
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)
        lines = [digest(dest / f) + '  ' + f + '\n' for f in sorted(manifest)]
        (dest / 'SHA256SUMS').write_bytes(''.join(lines).encode())
        subprocess.run(
            ['powershell.exe', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'Install.ps1', '-VerifyOnly'],
            cwd=dest,
            check=True,
        )
        path = out / zip_name
        with ZipFile(path, 'w', ZIP_DEFLATED, compresslevel=9) as z:
            for file in sorted([*manifest, 'SHA256SUMS']):
                z.write(dest / file, root_name + '/' + file, compress_type=0 if file.endswith('.zip') else ZIP_DEFLATED)
        with ZipFile(path) as z:
            if z.testzip() is not None:
                raise RuntimeError(f'Archive damaged: {zip_name}')
        return digest(path) + '  ' + path.name + '\n'


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('bin', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--files-dir', type=Path, default=Path(os.environ['ORBIT_FILES_DIR']) if os.environ.get('ORBIT_FILES_DIR') else None)
    parser.add_argument('--taskmgr-dir', type=Path, default=Path(os.environ['ORBIT_TASKMGR_DIR']) if os.environ.get('ORBIT_TASKMGR_DIR') else None)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    prepare_tools(args.bin)
    base = args.out.parent
    packs = build_packs(args.bin, base, args.out, files_dir=args.files_dir, taskmgr_dir=args.taskmgr_dir)

    packs_lines = ''.join(digest(packs[k]) + '  ' + k + '\n' for k in sorted(packs))
    packs_sha = base / 'packs.sha256'
    packs_sha.write_bytes(packs_lines.encode())

    text = packs_lines
    text += package_bundle(args.bin, args.out, 'Smooth-Orbit-Core.zip', 'Smooth-Orbit-Core', [], packs_sha, False)

    std_packs = [
        packs['Orbit-Transfer.zip'], packs['Orbit-Search.zip'],
        packs['Orbit-CpuTemp.zip'], packs['Orbit-Battery.zip'], packs['Orbit-Converter.zip'],
    ]
    enh_packs = [*std_packs, packs['Orbit-Sync.zip']]
    text += package_bundle(args.bin, args.out, 'Smooth-Orbit-Standard-Full.zip', 'Smooth-Orbit-Standard', std_packs, packs_sha, False)
    text += package_bundle(args.bin, args.out, 'Smooth-Orbit-Enhanced-Full.zip', 'Smooth-Orbit-Enhanced', enh_packs, packs_sha, True)

    core_zip = args.out / 'Smooth-Orbit-Core.zip'
    if core_zip.stat().st_size >= 12 << 20:
        raise RuntimeError(f'Core package too large: {core_zip.stat().st_size}')
    for ed in ('Standard', 'Enhanced'):
        full_zip = args.out / f'Smooth-Orbit-{ed}-Full.zip'
        if full_zip.stat().st_size >= 256 << 20:
            raise RuntimeError(f'Full package too large: {full_zip.stat().st_size}')

    exe = args.out / 'Smooth-Orbit-Setup.exe'
    wizard(exe, core_zip)
    if exe.stat().st_size >= 15 << 20:
        raise RuntimeError(f'Setup executable too large: {exe.stat().st_size}')
    text += digest(exe) + '  ' + exe.name + '\n'
    (args.out / 'SHA256SUMS.txt').write_bytes(text.encode())
    print(text)
