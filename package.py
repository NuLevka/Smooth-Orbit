"""Assemble clean, auditable ZIPs. Run after building the release binaries."""
from pathlib import Path
from hashlib import sha256
from zipfile import ZipFile, ZIP_DEFLATED
import argparse
from setup.build import wizard, compile_app
import subprocess
import tempfile
import shutil
from urllib.request import urlopen

SYNC_URL = 'https://github.com/syncthing/syncthing/releases/download/v2.2.0/syncthing-windows-amd64-v2.2.0.zip'
SYNC_SHA = 'b1d231de3656f3f0160f0cac88c6652da8e568827971a7b418b2c07de3184315'

ROOT = Path(__file__).resolve().parent
COMMON = ['Install.cmd','Install.ps1','README.md','NOTICE.md','CHANGELOG.md','LICENSE','config.toml','BUILD.md','RELEASE_NOTES.md','SECURITY.md','CODE_SIGNING.md']
RES = ['docs/logo.png','docs/settings-look.png','docs/dock.png','docs/localsend.png','docs/converter.png','docs/about.png','docs/installer.png','docs/modules.png','docs/ai.png']
EXTRA = ['Syncthing.md','LAN.txt','Server.txt']
BINS = ['smooth.exe','Silky/send.exe','OrbitTools.exe','Search/Everything.exe','Search/Everything.lng','Search/License.txt']

def prepare_tools(binaries):
    search=binaries/'Search'
    search.mkdir(parents=True,exist_ok=True)
    compile_app('OrbitTools',binaries/'OrbitTools.exe',{})
    wizard(binaries.parent/'Wizard.exe')
    with tempfile.TemporaryDirectory() as work:
        archive=Path(work)/'everything.zip'
        with urlopen('https://www.voidtools.com/Everything-1.4.1.1032.x64.zip',timeout=90) as r:
            archive.write_bytes(r.read())
        if digest(archive)!='698df475ec44e638f66f1b6a32d28fea613cec78d3b6310e6abe53431eeb940c':
            raise RuntimeError('Everything checksum mismatch')
        with ZipFile(archive) as z:
            for name in ['Everything.exe','Everything.lng']:
                (search/name).write_bytes(z.read('everything.exe' if name.endswith('.exe') else name))
    shutil.copyfile(ROOT/'setup/Everything-License.txt',search/'License.txt')


def digest(file):
    return sha256(file.read_bytes()).hexdigest()

def package(binaries, out, edition, components):
    name = 'Smooth-Orbit-' + edition
    with tempfile.TemporaryDirectory() as work:
        dest = Path(work)/name
        manifest = {'Wizard.exe':binaries.parent/'Wizard.exe'}
        for file in COMMON + RES + (EXTRA if edition=='Enhanced' else []):
            manifest[file] = ROOT/file
        manifest['modules/runtime.sha256'] = out.parent/'runtime.sha256'
        if edition == 'Enhanced':
            manifest['modules/syncthing.zip'] = out.parent/'syncthing.zip'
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
    prepare_tools(args.bin)
    base = args.out.parent
    sync = base/'syncthing.zip'
    with urlopen(SYNC_URL, timeout=120) as response, sync.open("wb") as target:
        shutil.copyfileobj(response, target)
    if digest(sync) != SYNC_SHA:
        raise RuntimeError("Syncthing checksum mismatch")
    runtime = args.out/'Orbit-Runtime.zip'
    with ZipFile(runtime, 'w', ZIP_DEFLATED, compresslevel=6) as z:
        z.write(base/'CPU-Temp.exe', 'CPU-Temp.exe', compress_type=0)
        for file in sorted((base/'engine').rglob('*')):
            if file.is_file():
                z.write(file, 'Silky/'+file.relative_to(base/'engine').as_posix())
    expected = digest(runtime)
    (base/'runtime.sha256').write_bytes(expected.encode())
    text = expected+'  '+runtime.name+'\n'
    text += ''.join(package(args.bin,args.out,e,files) for e in ('Standard','Enhanced') for files in ([], [runtime]))
    for edition in ('Standard','Enhanced'):
        if (args.out/f'Smooth-Orbit-{edition}.zip').stat().st_size >= 64 << 20:
            raise RuntimeError('Legacy update package too large')
        if (args.out/f'Smooth-Orbit-{edition}-Full.zip').stat().st_size >= 256 << 20:
            raise RuntimeError('Full package too large')
    exe=args.out/'Smooth-Orbit-Setup.exe'
    wizard(exe,args.out/'Smooth-Orbit-Enhanced-Full.zip')
    text+=digest(exe)+'  '+exe.name+'\n'
    (args.out/'SHA256SUMS.txt').write_bytes(text.encode())
    print(text)

