"""Check the exact public payload, including archives nested inside the setup."""
import hashlib
import io
from pathlib import Path
import sys
import tomllib
from zipfile import ZipFile

PRIVATE_FILES = {
    'preferences.json', 'incy.db', 'limits.json', 'incy-path.txt', 'config.xml',
    'status.json', 'sync_now.py', 'servers.py', 'auth.json', 'settings.json',
    'everything.ini', 'history.json', 'cookies', 'key.pem', 'cert.pem',
}
MARKERS = ('sync_now.py', 'Smooth-QuickStart-S-1-5', '1.1.0-source', str(Path.home()) + chr(92))

def audit(archive):
    seen = set()
    for entry in archive.infolist():
        name = entry.filename.replace(chr(92), '/').lower()
        if name in seen or name.split('/')[-1] in PRIVATE_FILES:
            raise ValueError(f'Unexpected file: {name}')
        seen.add(name)
        data = archive.read(entry)
        if name.endswith('.zip'):
            with ZipFile(io.BytesIO(data)) as nested:
                audit(nested)
            continue
        if any(s.encode(enc) in data for s in MARKERS for enc in ('utf8','utf-16le')):
            raise ValueError(f'Private build marker: {name}')
        if name.endswith('/config.toml'):
            cfg = tomllib.loads(data.decode('utf-8-sig'))
            if (cfg['ai'].get('sources') or cfg['ai'].get('accounts') or cfg['bar']['receive_files']
                    or cfg['bar']['show_incy'] or cfg['feeds']['clipboard'] or b'://' in data):
                raise ValueError('Public configuration contains personal data or unsafe defaults')

def check(root):
    for line in (root/'SHA256SUMS.txt').read_text('utf8').splitlines():
        sha,name = line.split()
        if hashlib.sha256((root/name).read_bytes()).hexdigest() != sha:
            raise ValueError(f'Invalid checksum: {name}')
    with ZipFile(root/'Orbit-Runtime.zip') as runtime:
        audit(runtime)
    for ed in ('Standard','Enhanced'):
        for suffix in ('','-Full'):
            with ZipFile(root/f'Smooth-Orbit-{ed}{suffix}.zip') as z:
                audit(z)
    if (root/'Smooth-Orbit-Enhanced-Full.zip').read_bytes() not in (root/'Smooth-Orbit-Setup.exe').read_bytes():
        raise ValueError('Unexpected bootstrap payload')

if __name__ == '__main__':
    check(Path(sys.argv[1]))
    print('Release archive checks passed.')
