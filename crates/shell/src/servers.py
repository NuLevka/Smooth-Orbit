import json, os, sys, time, sqlite3, tempfile, shutil, socket, re, subprocess as sp
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
prefs=(Path.home()/'AppData/Roaming')/'incy/preferences.json'
db=(Path.home()/'AppData/Local')/'incy/incy.db'
settings=Path(os.environ["LOCALAPPDATA"])/'SmoothOrbit/incy-path.txt'
exe=Path(settings.read_text('utf-8-sig').strip()) if settings.exists() else Path(os.environ["LOCALAPPDATA"])/'Programs/INCY/incy.exe'
def read():
    return json.loads(prefs.read_bytes())
def rows():
    def query(c):
        return c.execute('SELECT id,name,address,port FROM servers ORDER BY orderIndex').fetchall()
    try:
        c=sqlite3.connect(db.as_uri()+'?mode=ro',uri=True,timeout=.4)
        try:return query(c)
        finally:c.close()
    except sqlite3.Error:
        with tempfile.TemporaryDirectory() as t:
            files=[db,Path(str(db)+'-wal')]
            def stamps():return [f.stat().st_mtime_ns if f.exists() else None for f in files]
            before=stamps()
            for f in files:
                if f.exists():shutil.copyfile(f,Path(t)/f.name)
            if stamps()!=before:raise ValueError()
            if not before[0]:raise ValueError()
            c=sqlite3.connect(Path(t)/db.name)
            try:return query(c)
            finally:c.close()
def probe(row):
    try:
        start=time.monotonic()
        with socket.create_connection((row[2],int(row[3])),1.6):
            return max(1,round((time.monotonic()-start)*1000))
    except Exception:return -1
def running():
    data=sp.check_output([os.environ['SystemRoot']+r'\System32\tasklist.exe','/FI','IMAGENAME eq incy.exe','/FO','CSV','/NH'],timeout=4,creationflags=sp.CREATE_NO_WINDOW)
    if not data.strip():raise ValueError()
    return b'"incy.exe"' in data.lower()
def launch(cmd):
    sp.Popen([str(exe),'incy://'+cmd],creationflags=sp.CREATE_NO_WINDOW,stdout=sp.DEVNULL,stderr=sp.DEVNULL)
def replace(old,new):
    with tempfile.NamedTemporaryFile(dir=prefs.parent,delete=False) as f:
        tmp=Path(f.name)
        f.write(new)
    try:
        if prefs.read_bytes()!=old:raise ValueError()
        os.replace(tmp,prefs)
    finally:tmp.unlink(missing_ok=True)
def switch(key):
    if not exe.exists() or not re.fullmatch('[a-fA-F0-9-]{36}',key):raise ValueError()
    if running():
        launch('close')
        for _ in range(16):
            time.sleep(.45)
            if not running():break
        else:return 'Incy не закрылся · выйди через трей и повтори'
    old=prefs.read_bytes()
    new,n=re.subn(rb'("selectedServerId"\s*:\s*")[a-fA-F0-9-]{36}"',lambda m:m[1]+key.encode()+b'"',old)
    if n!=1 or json.loads(new)['selectedServerId']!=key:raise ValueError()
    replace(old,new)
    try:launch('connect')
    except Exception:
        replace(new,old)
        raise
    for _ in range(24):
        time.sleep(.5)
        p=read()
        if p.get('lastConnectedServerId')==key and p.get('selectedServerId')==key:return 'Сервер выбран · проверь статус VPN'
    return 'Подключение не подтверждено'
def main(action):
    data=rows()
    note=''
    if action not in ('list','ping'):
        if action not in [r[0] for r in data]:raise ValueError()
        note=switch(action)
    selected=read().get('selectedServerId')
    ms=[0]*len(data)
    if action=='ping':
        with ThreadPoolExecutor(8) as pool:ms=list(pool.map(probe,data))
    out=[(r[0],r[1],t,r[0]==selected) for r,t in zip(data,ms)]
    out.sort(key=lambda r:(not r[3],r[2]<0,r[2]))
    return [out,note]
if __name__=='__main__':print(json.dumps(main(sys.argv[1])))
