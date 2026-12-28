"""Assemble clean, auditable ZIPs. Run after building the release binaries."""
from pathlib import Path
from hashlib import sha256
from zipfile import ZipFile, ZIP_DEFLATED
import argparse
import subprocess
import tempfile
import shutil
from urllib.request import urlopen

COMPONENTS = [('halo.zip', 'https://github.com/HeyOkay/HaloBattery/releases/download/v2.1.1/HaloBattery-2.1.1.zip', '4c84326d32615a72b488d549fefa67e822f54ccfce40888bf0f6c3d483d4c064'), ('circ.zip', 'https://github.com/AtharvGogia/Circularity-for-Windows/releases/download/v0.8.1/Circularity-0.8.1-portable.zip', 'ba2bca60a54fd1f4c36980884bcbf1227f5d0316ce2a585d8c5f8c9a556ccf26')]

ROOT = Path(__file__).resolve().parent
COMMON = ['Install.cmd','Install.ps1','README.md','NOTICE.md','CHANGELOG.md','LICENSE','config.toml','BUILD.md']
RES = ['docs/logo.png','docs/settings-look.png','docs/dock.png','docs/localsend.png','docs/about.png']
EXTRA = ['Syncthing.md','LAN.txt','Server.txt']
BINS = ['smooth.exe','Silky/send.exe','Silky/Silky.exe','Silky/Silky.dll','Silky/Silky.deps.json','Silky/Silky.runtimeconfig.json']

def digest(file):
    return sha256(file.read_bytes()).hexdigest()

def package(binaries, out, edition, components):
    name = 'Smooth-Orbit-' + edition
    with tempfile.TemporaryDirectory() as work:
        dest = Path(work)/name
        manifest = {}
        for file in COMMON + RES + (EXTRA if edition=='Enhanced' else []):
            manifest[file] = ROOT/file
        manifest['modules/servers.py'] = ROOT/'crates/shell/src/servers.py'
        for f in BINS:
            manifest['bin/'+f] = binaries/f
        for source in components:
            manifest["modules/"+source.name] = source
        for file, source in manifest.items():
            target = dest/file
            target.parent.mkdir(parents=True,exist_ok=True)
            shutil.copyfile(source,target)
        lines = [digest(dest/f)+'  '+f+'\n' for f in sorted(manifest)]
        (dest/'SHA256SUMS').write_bytes(''.join(lines).encode())
        subprocess.run(['powershell.exe','-NoProfile','-ExecutionPolicy','Bypass','-File','Install.ps1','-VerifyOnly'],cwd=dest,check=True)
        path=out/(name+('-Full' if components else '')+'.zip')
        with ZipFile(path,'w',ZIP_DEFLATED,compresslevel=9) as z:
            for file in sorted([*manifest,'SHA256SUMS']):
                z.write(dest/file,name+'/'+file,compress_type=0 if file.endswith('.zip') else ZIP_DEFLATED)
        with ZipFile(path) as z:
            if z.testzip() is not None:
                raise RuntimeError('Archive damaged')
        return digest(path)+'  '+path.name+'\n'

if __name__ == '__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('bin',type=Path)
    parser.add_argument('out',type=Path)
    args=parser.parse_args()
    args.out.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        components = []
        for name, url, expected in COMPONENTS:
            dest = Path(work)/name
            with urlopen(url, timeout=120) as response, dest.open("wb") as target:
                shutil.copyfileobj(response, target)
            if digest(dest) != expected:
                raise RuntimeError("Component checksum mismatch: "+name)
            components.append(dest)
        text=''.join(package(args.bin,args.out,e,files) for e in ('Standard','Enhanced') for files in ([], components))
    (args.out/'SHA256SUMS.txt').write_bytes(text.encode())
    print(text)

