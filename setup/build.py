from pathlib import Path
import subprocess,os,sys,hashlib
ROOT=Path(__file__).resolve().parents[1]
FRAME=Path(os.environ['WINDIR'])/'Microsoft.NET/Framework64/v4.0.30319'
def compile_app(app,output,resources):
    args=[FRAME/'csc.exe','/nologo','/codepage:65001','/target:winexe','/platform:x64','/optimize+',f'/out:{output}',f'/win32icon:{ROOT}/crates/shell/res/smooth.ico','/r:System.IO.Compression.dll','/r:System.IO.Compression.FileSystem.dll','/r:System.Xaml.dll']
    args.extend('/r:'+str(FRAME/'WPF'/f'{name}.dll') for name in ['WindowsBase','PresentationCore','PresentationFramework'])
    args.extend(f'/resource:{path},{name}' for name,path in resources.items())
    subprocess.run([*args,ROOT/'setup'/f'{app}.cs'],check=True)
def compile_launcher(output):
    args=[FRAME/'csc.exe','/nologo','/codepage:65001','/target:winexe','/platform:x64','/optimize+',f'/out:{output}',f'/win32icon:{ROOT}/crates/shell/res/orbit-taskmgr.ico',str(ROOT/'setup'/'OrbitTaskMgrLauncher.cs')]
    subprocess.run(args,check=True)
def wizard(output,archive=None):
    files={'layout':ROOT/'setup/Wizard.xaml','logo':ROOT/'docs/logo.png'}
    if archive:
        digest=output.parent/'setup.sha256'
        digest.write_text(hashlib.sha256(archive.read_bytes()).hexdigest(),'ascii')
        files.update({'payload':archive,'digest':digest})
    compile_app('Wizard',output,files)
    if archive:digest.unlink()
def uninstaller(output):
    files={'layout':ROOT/'setup/Uninstaller.xaml','logo':ROOT/'docs/logo.png'}
    compile_app('Uninstaller',output,files)
if __name__=='__main__':
    wizard(Path(sys.argv[1]),Path(sys.argv[2]) if len(sys.argv)>2 else None)
