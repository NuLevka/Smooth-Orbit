"""Check the exact public payload, including modular packs and nested archives."""
import hashlib
import io
from pathlib import Path
import sys
import tomllib
from zipfile import ZipFile

PRIVATE_FILES = {
    'preferences.json', 'incy.db', 'limits.json', 'incy-path.txt', 'config.xml',
    'status.json', 'sync_now.py', 'servers.py', 'auth.json', 'settings.json',
    'everything.ini', 'history.json', 'battery-sessions.json', 'day-history.json', 'timer.json', 'stash.json', 'cookies', 'key.pem', 'cert.pem',
}
MARKERS = (
    'sync_now.py', 'Smooth-QuickStart-S-1-5',
    '1.1.0-source', '1.2.0-source', '1.3.0-source', '1.3.1-source', '1.3.2-source', '1.3.3-source', '1.3.4-source', '1.3.5-source', '1.3.6-source', '1.4.0-source', '1.5.0-source', '1.6.0-source', '1.6.1-source', '1.7.0-source', '1.7.1-source', '1.7.2-source', '1.7.3-source', '1.7.4-source', '1.7.5-source', '1.8.0-source',
    str(Path.home()) + chr(92),
)
PACKS = (
    'Orbit-Transfer.zip', 'Orbit-Search.zip', 'Orbit-CpuTemp.zip',
    'Orbit-Battery.zip', 'Orbit-Converter.zip', 'Orbit-Sync.zip',
    'Orbit-Files.zip', 'Orbit-TaskManager.zip',
)

UPSTREAM_COMPILED_PACKS = ('Orbit-Files.zip', 'Orbit-TaskManager.zip')
FORBIDDEN_FILES_IN_PACKS = {
    'Orbit-Files.zip': ('rustyfiles-shellguard.exe', 'update.exe', 'rustyfiles-launcher.exe'),
    'Orbit-TaskManager.zip': (),
}


def audit(archive, pack_name=None, skip_home_marker=False):
    home_marker = str(Path.home()) + chr(92)
    markers = tuple(m for m in MARKERS if not (skip_home_marker and m == home_marker))
    seen = set()
    names = set()
    for entry in archive.infolist():
        raw_name = entry.filename.replace(chr(92), '/')
        parts = raw_name.split('/')
        if (raw_name.startswith('/') or (len(raw_name) >= 2 and raw_name[1] == ':')
                or ':' in raw_name or '..' in parts):
            raise ValueError(f'Unsafe archive entry: {raw_name}')
        # Normalize Win32 trailing dots/spaces per path segment to catch collisions (`file` vs `file.`)
        # and reject segments that collapse to empty (e.g. `.` or dots/spaces-only).
        norm_parts = []
        for part in parts:
            if not part:
                continue
            s = part.rstrip(' .')
            if not s:
                raise ValueError(f'Unsafe archive entry: {raw_name}')
            norm_parts.append(s)
        name = '/'.join(norm_parts).lower()
        leaf = name.split('/')[-1]
        if name in seen or leaf in PRIVATE_FILES:
            raise ValueError(f'Unexpected file: {name}')
        if pack_name in FORBIDDEN_FILES_IN_PACKS and leaf in FORBIDDEN_FILES_IN_PACKS[pack_name]:
            raise ValueError(f'Forbidden stripped binary in {pack_name}: {name}')
        seen.add(name)
        names.add(name)
        data = archive.read(entry)
        if name.endswith('.zip'):
            with ZipFile(io.BytesIO(data)) as nested:
                audit(nested, skip_home_marker=skip_home_marker)
            continue
        if any(s.encode(enc) in data for s in markers for enc in ('utf8', 'utf-16le')):
            raise ValueError(f'Private build marker: {name}')
        if name.endswith('/config.toml'):
            cfg = tomllib.loads(data.decode('utf-8-sig'))
            if (cfg['ai'].get('sources') or cfg['ai'].get('accounts') or cfg['bar']['receive_files']
                    or cfg['bar']['show_incy'] or cfg['feeds']['clipboard'] or b'://' in data):
                raise ValueError('Public configuration contains personal data or unsafe defaults')
    if pack_name == 'Orbit-Files.zip':
        for req in ('files/current/orbitfiles.exe', 'files/.portable'):
            if req not in names:
                raise ValueError(f'Missing required entry in {pack_name}: {req}')
    if pack_name == 'Orbit-TaskManager.zip':
        for req in ('taskmanager/orbittaskmanager.exe', 'taskmanager/orbittaskmgrlauncher.exe', 'taskmanager/license-agpl-3.0.txt'):
            if req not in names:
                raise ValueError(f'Missing required entry in {pack_name}: {req}')


def check(root):
    sums = {}
    for line in (root / 'SHA256SUMS.txt').read_text('utf8').splitlines():
        sha, name = line.split()
        sums[name] = sha
        if hashlib.sha256((root / name).read_bytes()).hexdigest() != sha:
            raise ValueError(f'Invalid checksum: {name}')
    for pack in PACKS:
        if pack not in sums:
            raise ValueError(f'Missing pack checksum: {pack}')
        with ZipFile(root / pack) as z:
            audit(z, pack_name=pack, skip_home_marker=(pack in UPSTREAM_COMPILED_PACKS))
    for bundle in ('Smooth-Orbit-Core.zip', 'Smooth-Orbit-Standard-Full.zip', 'Smooth-Orbit-Enhanced-Full.zip'):
        if bundle not in sums:
            raise ValueError(f'Missing bundle checksum: {bundle}')
        with ZipFile(root / bundle) as z:
            audit(z)
            if bundle == 'Smooth-Orbit-Core.zip':
                core_names = {e.filename.replace(chr(92), '/').lower() for e in z.infolist()}
                if 'smooth-orbit-core/bin/smooth-orbit-uninstall.exe' not in core_names:
                    raise ValueError('Missing Smooth-Orbit-Uninstall.exe inside Smooth-Orbit-Core.zip')
    if 'Smooth-Orbit-Uninstall.exe' not in sums:
        raise ValueError('Missing Smooth-Orbit-Uninstall.exe checksum')
    if (root / 'Smooth-Orbit-Core.zip').read_bytes() not in (root / 'Smooth-Orbit-Setup.exe').read_bytes():
        raise ValueError('Unexpected bootstrap payload')


if __name__ == '__main__':
    check(Path(sys.argv[1]))
    print('Release archive checks passed.')
