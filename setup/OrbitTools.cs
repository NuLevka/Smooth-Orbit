using System;
using System.IO;
using System.IO.Compression;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Net;
using System.Windows;
using System.Windows.Controls;
using System.Reflection;
using System.Windows.Media;
using System.Security.Principal;
using System.ComponentModel;
using Microsoft.Win32;

[assembly: AssemblyTitle("Smooth Orbit Tools")]
[assembly: AssemblyDescription("Smooth Orbit Helper Utilities")]
[assembly: AssemblyCompany("Nulevka")]
[assembly: AssemblyProduct("Smooth Orbit")]
[assembly: AssemblyCopyright("Copyright (c) 2026 Nulevka (GPL-3.0)")]
[assembly: AssemblyVersion("1.7.5.0")]
[assembly: AssemblyFileVersion("1.7.5.0")]

class OrbitTools {
    const string Hash="DE0515C330459CE791E0E2B0AAE92F608192DDE6E4C570EDDA244C777F3CB23D";
    const string Url="https://github.com/INCY-DEV/incy-platforms/releases/download/desktop-v3.9.12/incy-windows-portable.zip";
    static readonly string Local=Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    static readonly string Root=DetectProfileRoot();
    static readonly string Pref=Path.Combine(Root,"incy-path.txt");
    static readonly string Tools=Path.Combine(Root,"Tools");
    static string DetectProfileRoot(){
        string dir=AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');
        if(dir.EndsWith(@"\Programs\Smooth",StringComparison.OrdinalIgnoreCase))return Path.Combine(Local,"Smooth");
        return Path.Combine(Local,"SmoothOrbit");
    }
    static string Client(){return File.Exists(Pref)?File.ReadAllText(Pref).Trim():Path.Combine(Local,@"Programs\INCY\incy.exe");}
    static void Choose(string exe){
        if(!Path.IsPathRooted(exe)||!File.Exists(exe)||!String.Equals(Path.GetFileName(exe),"incy.exe",StringComparison.OrdinalIgnoreCase))throw new IOException("Выбери incy.exe");
        Directory.CreateDirectory(Root);
        File.WriteAllText(Pref,exe);
    }
    static void Launch(string exe,string args){
        if(!Path.IsPathRooted(exe)||!File.Exists(exe))throw new IOException("Сначала подключи приложение.");
        Process.Start(new ProcessStartInfo(exe,args){UseShellExecute=false,WorkingDirectory=Path.GetDirectoryName(exe)});
    }
    static void Install(string offline,bool test){
        if(!test && File.Exists(Client())){Choose(Client());return;}
        string root=test?Path.GetTempPath():Tools;
        Directory.CreateDirectory(root);
        string tmp=Path.Combine(root,"Orbit-Incy-"+Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(tmp);
        try {
            string zip=offline??Path.Combine(tmp,"incy.zip");
            if(offline==null){
                using(var web=new WebClient()){
                    web.Headers[HttpRequestHeader.UserAgent]="Smooth-Orbit/1.7.0";
                    web.DownloadFile(Url,zip);
                }
            }
            using(var f=File.OpenRead(zip))
            using(var hash=SHA256.Create()){
                if(BitConverter.ToString(hash.ComputeHash(f)).Replace("-","")!=Hash)throw new IOException("Контрольная сумма Incy не совпала.");
                f.Position=0;
                using(var archive=new ZipArchive(f,ZipArchiveMode.Read))archive.ExtractToDirectory(Path.Combine(tmp,"payload"));
            }
            string folder=Path.Combine(tmp,@"payload\incy");
            if(!File.Exists(Path.Combine(folder,"incy.exe")))throw new IOException("В архиве отсутствует Incy.");
            if(test)return;
            string dest=Path.Combine(root,"Incy-3.9.12");
            if(Directory.Exists(dest))throw new IOException("Папка Incy уже существует. Выбери клиент в настройках.");
            Directory.Move(folder,dest);
            Choose(Path.Combine(dest,"incy.exe"));
        }finally{if(Directory.Exists(tmp))Directory.Delete(tmp,true);}
    }
    static bool Valid(string s){
        Uri u;
        return s.Length<=2048 && s.IndexOfAny(new[]{'"','\r','\n','\t',' ','\\'})<0 && Uri.TryCreate(s,UriKind.Absolute,out u) &&
            u.Scheme==Uri.UriSchemeHttps && u.UserInfo.Length==0 && !u.IsLoopback && u.Host.Length>0;
    }
    static void Subscription(){
        var body=new StackPanel{Margin=new Thickness(24)};
        var win=new Window{Title="Smooth Orbit   /   Incy VPN",Width=480,SizeToContent=SizeToContent.Height,ResizeMode=ResizeMode.NoResize,WindowStartupLocation=WindowStartupLocation.CenterScreen,Background=new SolidColorBrush(Color.FromRgb(32,32,42)),Foreground=Brushes.White,Content=body};
        body.Children.Add(new TextBlock{Text="Добавить подписку",FontSize=21,FontWeight=FontWeights.SemiBold});
        body.Children.Add(new TextBlock{Text="Введи ссылку HTTPS. Orbit не сохраняет её. Ссылка передаётся приложению Incy как аргумент запуска и может попасть в системный журнал процессов.",TextWrapping=TextWrapping.Wrap,Margin=new Thickness(0,12,0,14),FontSize=14});
        var input=new PasswordBox{Padding=new Thickness(9),FontSize=15,MaxLength=2049};
        body.Children.Add(input);
        var add=new Button{Content="Передать в Incy",Padding=new Thickness(12),IsDefault=true,Margin=new Thickness(0,16,0,0),FontSize=14};
        body.Children.Add(add);
        add.Click+=delegate{
            string s=input.Password.Trim();
            if(!Valid(s)){MessageBox.Show(win,"Проверь ссылку HTTPS.","Incy");return;}
            input.Clear();
            win.DialogResult=true;
            try{Launch(Client(),"\"incy://import/"+s+"\"");}catch{MessageBox.Show("Не удалось открыть Incy.");}
        };
        win.Loaded+=delegate{input.Focus();};
        win.ShowDialog();
    }
    const string EverythingSha256="F191F756996A14A11E5445FA7103D302EFD510CF2FBF920E6C0C8ED51D512E36";
    static FileStream VerifyAndHoldEverything(string exe){
        if(!File.Exists(exe))throw new IOException("Everything.exe не найден.");
        // Hold exclusive write-deny lock while hashing and launching elevated to close TOCTOU window.
        var fs=new FileStream(exe,FileMode.Open,FileAccess.Read,FileShare.Read);
        using(var sha=SHA256.Create()){
            var actual=BitConverter.ToString(sha.ComputeHash(fs)).Replace("-","");
            if(!String.Equals(actual,EverythingSha256,StringComparison.OrdinalIgnoreCase)){
                fs.Dispose();
                throw new InvalidOperationException("Контрольная сумма Everything.exe не совпадает. Повышение прав заблокировано.");
            }
        }
        return fs;
    }
    static string EnsureSearch(){
        var bundled=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,@"Search\Everything.exe");
        if(!File.Exists(bundled))throw new IOException("Модуль ускоренного поиска не установлен.");
        string dir=Path.Combine(Tools,"Everything-1.4.1.1032");
        Directory.CreateDirectory(dir);
        foreach(var file in new[]{"Everything.exe","Everything.lng","License.txt"}){
            string dst=Path.Combine(dir,file);
            string src=Path.Combine(Path.GetDirectoryName(bundled),file);
            if(!File.Exists(dst))File.Copy(src,dst);
            using(var hash=SHA256.Create()){
                if(!System.Linq.Enumerable.SequenceEqual(hash.ComputeHash(File.ReadAllBytes(src)),hash.ComputeHash(File.ReadAllBytes(dst))))
                    File.Copy(src,dst,true);
            }
        }
        string ini=Path.Combine(dir,"Everything.ini");
        if(!File.Exists(ini)){
            File.WriteAllText(ini,
                "[Everything]\r\n" +
                "check_for_updates_on_startup=0\r\n" +
                "auto_include_fixed_volumes=1\r\n" +
                "start_menu_shortcuts=0\r\n" +
                "desktop_shortcut=0\r\n" +
                "quick_launch_shortcut=0\r\n" +
                "run_in_background=1\r\n" +
                "show_tray_icon=0\r\n");
        }
        return Path.Combine(dir,"Everything.exe");
    }
    static string[] FileExecutables(){
        string baseDir=AppDomain.CurrentDomain.BaseDirectory;
        return new[]{
            Path.Combine(baseDir,@"Files\current\OrbitFiles.exe"),
            Path.Combine(baseDir,@"Files\current\rustyfiles.exe"),
            Path.Combine(baseDir,@"Files\OrbitFiles.exe"),
            Path.Combine(baseDir,@"Files\rustyfiles.exe")
        };
    }
    static string FileCommand(string exe){return "\""+exe+"\" \"%1\"";}
    static bool IsFileCommand(object value){
        foreach(var path in FileExecutables())
            if(String.Equals(value as string,FileCommand(path),StringComparison.OrdinalIgnoreCase))return true;
        return false;
    }
    [System.Runtime.InteropServices.DllImport("shell32.dll")]
    static extern void SHChangeNotify(uint eventId,uint flags,IntPtr item1,IntPtr item2);
    static void SetShellClassDefault(string shell, bool enable){
        const string verb="SmoothOrbit.Files";
        string action=shell+@"\"+verb;
        string command=action+@"\command";
        // Never overwrite another app's open command or the handler of virtual folders.
        using(var sh=Registry.CurrentUser.CreateSubKey(shell,true)){
            object current=sh.GetValue("",null,RegistryValueOptions.DoNotExpandEnvironmentNames);
            bool active=String.Equals(current as string,verb,StringComparison.OrdinalIgnoreCase);
            if(enable){
                string exe=Array.Find(FileExecutables(),File.Exists);
                if(exe==null)throw new IOException("Модуль файлового менеджера не установлен.");
                if(current!=null && sh.GetValueKind("")!=RegistryValueKind.String)
                    throw new IOException("Не удалось сохранить прежний способ открытия папок.");
                using(var cmd=Registry.CurrentUser.CreateSubKey(command,true)){
                    object old=cmd.GetValue("");
                    if((old!=null && !IsFileCommand(old)) || cmd.GetValue("DelegateExecute")!=null)
                        throw new IOException("Команда открытия занята другим приложением.");
                    cmd.SetValue("",FileCommand(exe));
                }
                using(var key=Registry.CurrentUser.OpenSubKey(action,true)){
                    if(!active){
                        if(current==null)key.DeleteValue("PreviousVerb",false);
                        else key.SetValue("PreviousVerb",current);
                    }
                    key.SetValue("","Orbit Files");
                }
                sh.SetValue("",verb);
            } else {
                using(var key=Registry.CurrentUser.OpenSubKey(action,true))
                using(var cmd=Registry.CurrentUser.OpenSubKey(command,true)){
                    if(key!=null && cmd!=null && IsFileCommand(cmd.GetValue(""))){
                        if(active){
                            var old=key.GetValue("PreviousVerb") as string;
                            if(old==null)sh.DeleteValue("",false);
                            else sh.SetValue("",old);
                        }
                        cmd.DeleteValue("",false);
                        key.DeleteValue("PreviousVerb",false);
                        if((key.GetValue("") as string)=="Orbit Files")key.DeleteValue("",false);
                    }
                }
                foreach(var path in new[]{command,action}){
                    bool empty;
                    using(var key=Registry.CurrentUser.OpenSubKey(path))
                        empty=key!=null && key.ValueCount==0 && key.SubKeyCount==0;
                    if(empty)Registry.CurrentUser.DeleteSubKey(path,false);
                }
            }
        }
    }
    static void SetFilesDefault(bool enable){
        SetShellClassDefault(@"Software\Classes\Directory\shell", enable);
        SetShellClassDefault(@"Software\Classes\Drive\shell", enable);
        // Migrate only the exact legacy commands written by this installation.
        foreach(var path in new[]{@"Software\Classes\Directory\shell\open\command",@"Software\Classes\Folder\shell\open\command"}){
            using(var key=Registry.CurrentUser.OpenSubKey(path,true))
                if(key!=null && IsFileCommand(key.GetValue("")))key.DeleteValue("",false);
        }
        SHChangeNotify(0x08000000,0,IntPtr.Zero,IntPtr.Zero);
    }
    const string TmTaskName="SmoothOrbit-TaskManager-Warmup";
    const string TmIfeoKey=@"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe";
    static string TmProtectedDir(){
        return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),@"Smooth Orbit\TaskManager");
    }
    static bool IsAdmin(){
        using(var id=WindowsIdentity.GetCurrent()){
            return new WindowsPrincipal(id).IsInRole(WindowsBuiltInRole.Administrator);
        }
    }
    static bool IsReparse(string path){
        return (File.GetAttributes(path) & FileAttributes.ReparsePoint)!=0;
    }
    static string XmlEscape(string s){
        return System.Security.SecurityElement.Escape(s) ?? "";
    }
    static int RunElevatedSelf(string arguments){
        try {
            string self=Assembly.GetExecutingAssembly().Location;
            using(var p=Process.Start(new ProcessStartInfo(self,arguments){UseShellExecute=true,Verb="runas",WorkingDirectory=Path.GetDirectoryName(self)})){
                if(p==null)return 1;
                p.WaitForExit();
                return p.ExitCode;
            }
        } catch(Win32Exception ex){
            if(ex.NativeErrorCode==1223)return 1; // User cancelled UAC cleanly.
            throw;
        }
    }
    static void RunSchtasks(string args, bool ignoreFailure){
        using(var p=Process.Start(new ProcessStartInfo("schtasks.exe",args){UseShellExecute=false,CreateNoWindow=true})){
            if(p!=null){
                p.WaitForExit();
                if(!ignoreFailure && p.ExitCode!=0)throw new IOException("Не удалось настроить задачу Планировщика ("+p.ExitCode+").");
            }
        }
    }
    static void StopProtectedTaskMgr(string dir){
        string prefix=Path.GetFullPath(dir).TrimEnd('\\')+"\\";
        foreach(var p in Process.GetProcessesByName("OrbitTaskManager")){
            try{
                if(p.MainModule!=null && Path.GetFullPath(p.MainModule.FileName).StartsWith(prefix,StringComparison.OrdinalIgnoreCase)){
                    p.Kill();p.WaitForExit(3000);
                }
            }catch{}
        }
    }
    static void InstallTaskMgrSystem(string srcDir, string userSid, string userName){
        string srcExe=Path.Combine(srcDir,"OrbitTaskManager.exe");
        string srcLauncher=Path.Combine(srcDir,"OrbitTaskMgrLauncher.exe");
        if(!File.Exists(srcExe)||!File.Exists(srcLauncher))
            throw new IOException("Файлы OrbitTaskManager.exe или OrbitTaskMgrLauncher.exe не найдены.");
        if(IsReparse(srcDir)||IsReparse(srcExe)||IsReparse(srcLauncher))
            throw new IOException("Обнаружена небезопасная символическая ссылка.");

        string dstDir=TmProtectedDir();
        string dstRoot=Path.GetDirectoryName(dstDir);
        string dstExe=Path.Combine(dstDir,"OrbitTaskManager.exe");
        string dstLauncher=Path.Combine(dstDir,"OrbitTaskMgrLauncher.exe");

        // Hold read-only share locks while copying to prevent tampering between check and copy.
        using(var lockExe=new FileStream(srcExe,FileMode.Open,FileAccess.Read,FileShare.Read))
        using(var lockLauncher=new FileStream(srcLauncher,FileMode.Open,FileAccess.Read,FileShare.Read)){
            Directory.CreateDirectory(dstDir);
            if(IsReparse(dstRoot)||IsReparse(dstDir))
                throw new IOException("Защищённый каталог перенаправлен.");
            StopProtectedTaskMgr(dstDir);
            using(var outExe=new FileStream(dstExe,FileMode.Create,FileAccess.Write,FileShare.None))
                lockExe.CopyTo(outExe);
            using(var outLauncher=new FileStream(dstLauncher,FileMode.Create,FileAccess.Write,FileShare.None))
                lockLauncher.CopyTo(outLauncher);
        }
        string srcLic=Path.Combine(srcDir,"LICENSE-AGPL-3.0.txt");
        if(File.Exists(srcLic) && !IsReparse(srcLic))
            File.Copy(srcLic,Path.Combine(dstDir,"LICENSE-AGPL-3.0.txt"),true);

        // Register elevated logon preload task via XML (works under Restricted PowerShell policy).
        string xmlPath=Path.Combine(Path.GetTempPath(),"orbit-tm-task-"+Guid.NewGuid().ToString("N")+".xml");
        try {
            string xml=
                "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n"+
                "<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n"+
                "  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>"+XmlEscape(userName)+"</UserId></LogonTrigger></Triggers>\r\n"+
                "  <Principals><Principal id=\"Author\"><UserId>"+XmlEscape(userSid)+"</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>\r\n"+
                "  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><StartWhenAvailable>true</StartWhenAvailable></Settings>\r\n"+
                "  <Actions Context=\"Author\"><Exec><Command>"+XmlEscape(dstExe)+"</Command><Arguments>--hidden</Arguments><WorkingDirectory>"+XmlEscape(dstDir)+"</WorkingDirectory></Exec></Actions>\r\n"+
                "</Task>\r\n";
            File.WriteAllText(xmlPath,xml,System.Text.Encoding.Unicode);
            RunSchtasks("/Create /TN \""+TmTaskName+"\" /XML \""+xmlPath+"\" /F",false);
        } finally {
            try{if(File.Exists(xmlPath))File.Delete(xmlPath);}catch{}
        }

        // Only take over IFEO if empty or already owned by OrbitTaskMgrLauncher.exe.
        using(var key=Registry.LocalMachine.CreateSubKey(TmIfeoKey,true)){
            string cur=key.GetValue("Debugger") as string;
            if(String.IsNullOrEmpty(cur) || cur.IndexOf("OrbitTaskMgrLauncher.exe",StringComparison.OrdinalIgnoreCase)>=0){
                key.SetValue("Debugger","\""+dstLauncher+"\"",RegistryValueKind.String);
            } else {
                throw new IOException("Перехват taskmgr.exe уже занят другой программой.");
            }
        }
        RunSchtasks("/Run /TN \""+TmTaskName+"\"",true);
    }
    static void RemoveTaskMgrSystem(){
        using(var key=Registry.LocalMachine.OpenSubKey(TmIfeoKey,true)){
            if(key!=null){
                string cur=key.GetValue("Debugger") as string;
                if(cur!=null && cur.IndexOf("OrbitTaskMgrLauncher.exe",StringComparison.OrdinalIgnoreCase)>=0){
                    key.DeleteValue("Debugger",false);
                }
            }
        }
        bool delKey=false;
        using(var key=Registry.LocalMachine.OpenSubKey(TmIfeoKey)){
            delKey=(key!=null && key.ValueCount==0 && key.SubKeyCount==0);
        }
        if(delKey)Registry.LocalMachine.DeleteSubKey(TmIfeoKey,false);
        RunSchtasks("/Delete /TN \""+TmTaskName+"\" /F",true);
        string dstDir=TmProtectedDir();
        if(Directory.Exists(dstDir)){
            StopProtectedTaskMgr(dstDir);
            Directory.Delete(dstDir,true);
            string dstRoot=Path.GetDirectoryName(dstDir);
            if(Directory.Exists(dstRoot) && Directory.GetFileSystemEntries(dstRoot).Length==0)
                Directory.Delete(dstRoot,false);
        }
    }
    static void PasteFile(string directory){
        if(!Path.IsPathRooted(directory)||!Directory.Exists(directory))throw new IOException("Выбери папку.");
        System.Windows.Media.Imaging.BitmapSource image=Clipboard.GetImage();
        string text=image==null?Clipboard.GetText():"";
        if(image==null && String.IsNullOrEmpty(text))throw new IOException("Скопируй текст или изображение.");
        string ext=image==null?".txt":".png";
        var dialog=new SaveFileDialog{
            InitialDirectory=directory,
            FileName="Orbit "+DateTime.Now.ToString("yyyy-MM-dd HH-mm-ss")+ext,
            DefaultExt=ext,
            Filter="Файл (*"+ext+")|*"+ext,
            OverwritePrompt=false
        };
        if(dialog.ShowDialog()!=true)return;
        if(!String.Equals(Path.GetExtension(dialog.FileName),ext,StringComparison.OrdinalIgnoreCase))
            throw new IOException("Выбери расширение "+ext);
        byte[] bytes;
        if(image!=null){
            var encoder=new System.Windows.Media.Imaging.PngBitmapEncoder();
            encoder.Frames.Add(System.Windows.Media.Imaging.BitmapFrame.Create(image));
            using(var stream=new MemoryStream()){
                encoder.Save(stream);
                bytes=stream.ToArray();
            }
        }else{
            bytes=System.Text.Encoding.UTF8.GetBytes(text);
        }
        using(var output=new FileStream(dialog.FileName,FileMode.CreateNew,FileAccess.Write)){
            output.Write(bytes,0,bytes.Length);
        }
    }
    static bool IsTextExt(string ext){
        string[] list=new[]{".txt",".md",".csv",".json",".log",".xml",".toml",".yml",".yaml",".rs",".py",".js",".ts",".tsx",".jsx",".cs",".html",".css",".ini",".cfg",".conf",".ps1",".bat",".cmd",".sh",".sql",".c",".cpp",".h",".hpp",".go",".java",".rb",".svg"};
        return Array.IndexOf(list,ext)>=0;
    }
    static void PeekFile(string path){
        if(!Path.IsPathRooted(path))throw new IOException("Нужен полный путь.");
        var win=new Window{
            Title="Smooth Orbit · "+Path.GetFileName(path),
            Width=780,Height=560,
            WindowStartupLocation=WindowStartupLocation.CenterScreen,
            Background=new SolidColorBrush(Color.FromRgb(25,27,34))
        };
        win.PreviewKeyDown+=delegate(object s,System.Windows.Input.KeyEventArgs e){if(e.Key==System.Windows.Input.Key.Escape)win.Close();};
        bool folder=Directory.Exists(path);
        string ext=Path.GetExtension(path).ToLowerInvariant();
        if(!folder && (ext==".png"||ext==".jpg"||ext==".jpeg"||ext==".gif"||ext==".bmp"||ext==".tiff"||ext==".ico")){
            using(var input=File.OpenRead(path)){
                var bitmap=new System.Windows.Media.Imaging.BitmapImage();
                bitmap.BeginInit();
                bitmap.StreamSource=input;
                bitmap.CacheOption=System.Windows.Media.Imaging.BitmapCacheOption.OnLoad;
                bitmap.DecodePixelWidth=1280;
                bitmap.EndInit();
                win.Content=new Image{Source=bitmap,Stretch=Stretch.Uniform};
            }
        }else{
            string body;
            if(folder){
                var names=new System.Collections.Generic.List<string>();
                int count=0;
                foreach(var entry in Directory.EnumerateFileSystemEntries(path)){
                    names.Add(Path.GetFileName(entry));
                    count++;
                    if(count>=250)break;
                }
                body=String.Join(Environment.NewLine,names.ToArray());
            }else if(IsTextExt(ext)){
                using(var input=File.OpenText(path)){
                    var buf=new char[65536];
                    int n=input.ReadBlock(buf,0,buf.Length);
                    body=new string(buf,0,n)+(input.Peek()>=0?"\n… (фрагмент)":"");
                }
            }else{
                var fi=new FileInfo(path);
                body=Path.GetFileName(path)+"\n"+fi.Length.ToString("N0")+" байт\n"+fi.LastWriteTime.ToString("g");
            }
            win.Content=new TextBox{
                Text=body,IsReadOnly=true,Background=Brushes.Transparent,Foreground=Brushes.White,
                BorderThickness=new Thickness(0),Padding=new Thickness(24),
                FontFamily=new FontFamily("Consolas"),FontSize=15,
                TextWrapping=TextWrapping.Wrap,VerticalScrollBarVisibility=ScrollBarVisibility.Auto
            };
        }
        win.ShowDialog();
    }
    [STAThread] static int Main(string[] args){
        if(args.Length<1)return 2;
        try{
            switch(args[0]){
                case "--peek":
                    if(args.Length<2)return 2;
                    PeekFile(args[1]);
                    break;
                case "--paste":
                    if(args.Length<2)return 2;
                    PasteFile(args[1]);
                    break;
                case "install":
                case "setup":
                    Install(null,false);
                    if(args[0]=="install")MessageBox.Show("Incy подключён. Открой раздел заново, чтобы добавить подписку.","Smooth Orbit");
                    break;
                case "choose":
                    var pick=new OpenFileDialog{Filter="Incy|incy.exe",Title="Выбери установленный Incy"};
                    if(pick.ShowDialog()==true) Choose(pick.FileName);
                    break;
                case "client":Launch(Client(),"");break;
                case "subscription":Subscription();break;
                case "search":
                    Launch(EnsureSearch(),"");
                    break;
                case "search-bg":
                    Launch(EnsureSearch(),"-startup");
                    break;
                case "search-service":{
                    string ev=EnsureSearch();
                    using(var held=VerifyAndHoldEverything(ev))
                    using(var p=Process.Start(new ProcessStartInfo(ev,"-install-service"){UseShellExecute=true,Verb="runas",WorkingDirectory=Path.GetDirectoryName(ev)}))
                        if(p!=null)p.WaitForExit();
                    Launch(ev,"-startup");
                    break;
                }
                case "search-unservice":{
                    string ev=Path.Combine(Tools,@"Everything-1.4.1.1032\Everything.exe");
                    if(File.Exists(ev)){
                        using(var held=VerifyAndHoldEverything(ev))
                        using(var p=Process.Start(new ProcessStartInfo(ev,"-uninstall-service"){UseShellExecute=true,Verb="runas",WorkingDirectory=Path.GetDirectoryName(ev)}))
                            if(p!=null)p.WaitForExit();
                    }
                    break;
                }
                case "files-default-on":
                    SetFilesDefault(true);
                    break;
                case "files-default-off":
                    SetFilesDefault(false);
                    break;
                case "taskmgr-system-on":{
                    string srcDir=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"TaskManager");
                    using(var id=WindowsIdentity.GetCurrent()){
                        string sid=id.User.Value;
                        string name=id.Name;
                        if(IsAdmin()){
                            InstallTaskMgrSystem(srcDir,sid,name);
                        } else {
                            return RunElevatedSelf("--taskmgr-system-on-elevated \""+srcDir+"\" \""+sid+"\" \""+name+"\"");
                        }
                    }
                    break;
                }
                case "--taskmgr-system-on-elevated":
                    if(args.Length<4)return 2;
                    if(!IsAdmin())return 1;
                    InstallTaskMgrSystem(args[1],args[2],args[3]);
                    break;
                case "taskmgr-system-off":
                    if(IsAdmin()){
                        RemoveTaskMgrSystem();
                    } else {
                        return RunElevatedSelf("--taskmgr-system-off-elevated");
                    }
                    break;
                case "--taskmgr-system-off-elevated":
                    if(!IsAdmin())return 1;
                    RemoveTaskMgrSystem();
                    break;
                case "unlink-vpn":
                    try {
                        string exeDir=AppDomain.CurrentDomain.BaseDirectory;
                        string flag=Path.Combine(exeDir,"incy.enabled");
                        if(File.Exists(flag))File.Delete(flag);
                        if(File.Exists(Pref))File.Delete(Pref);
                        string owned=Path.Combine(Tools,"Incy-3.9.12");
                        if(Directory.Exists(owned)){
                            string prefix=Path.GetFullPath(owned).TrimEnd('\\')+"\\";
                            foreach(var p in Process.GetProcessesByName("incy")){
                                try{
                                    if(p.MainModule!=null && Path.GetFullPath(p.MainModule.FileName).StartsWith(prefix,StringComparison.OrdinalIgnoreCase)){
                                        p.Kill();p.WaitForExit(3000);
                                    }
                                }catch{}
                            }
                            Directory.Delete(owned,true);
                        }
                    }catch(Exception ex){
                        MessageBox.Show("Не удалось отключить Incy. "+ex.Message,"Smooth Orbit");
                        return 1;
                    }
                    break;
                case "--test":
                    if(!Valid("https://example.org/sub")||Valid("file:///data")||Valid("https://example.org/\"")||Valid("https://localhost/a"))return 3;
                    Install(args[1],true);break;
                default:return 2;
            }
            return 0;
        }catch(Exception e){
            if(args[0]=="--test"||args[0]=="setup")Console.Error.WriteLine(e.Message);
            else MessageBox.Show("Не удалось завершить действие. "+e.Message,"Smooth Orbit");
            return 1;
        }
    }
}
