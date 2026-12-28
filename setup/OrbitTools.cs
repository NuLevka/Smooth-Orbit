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
using Microsoft.Win32;

[assembly: AssemblyTitle("Smooth Orbit Tools")]
[assembly: AssemblyDescription("Smooth Orbit Helper Utilities")]
[assembly: AssemblyCompany("Nulevka")]
[assembly: AssemblyProduct("Smooth Orbit")]
[assembly: AssemblyCopyright("Copyright (c) 2026 Nulevka (GPL-3.0)")]
[assembly: AssemblyVersion("1.3.3.0")]
[assembly: AssemblyFileVersion("1.3.3.0")]

class OrbitTools {
    const string Hash="DE0515C330459CE791E0E2B0AAE92F608192DDE6E4C570EDDA244C777F3CB23D";
    const string Url="https://github.com/INCY-DEV/incy-platforms/releases/download/desktop-v3.9.12/incy-windows-portable.zip";
    static readonly string Local=Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    static readonly string Root=Path.Combine(Local,"SmoothOrbit");
    static readonly string Pref=Path.Combine(Root,"incy-path.txt");
    static readonly string Tools=Path.Combine(Root,"Tools");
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
                    web.Headers[HttpRequestHeader.UserAgent]="Smooth-Orbit/1.3.3";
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
    static string EnsureSearch(){
        var existing=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"Everything","Everything.exe");
        if(File.Exists(existing))return existing;
        var bundled=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,@"Search\Everything.exe");
        string dir=Path.Combine(Tools,"Everything-1.4.1.1032");
        Directory.CreateDirectory(dir);
        foreach(var file in new[]{"Everything.exe","Everything.lng","License.txt"}){
            string dst=Path.Combine(dir,file);
            string src=Path.Combine(Path.GetDirectoryName(bundled),file);
            if(!File.Exists(dst))File.Copy(src,dst);
            using(var hash=SHA256.Create()){
                if(!System.Linq.Enumerable.SequenceEqual(hash.ComputeHash(File.ReadAllBytes(src)),hash.ComputeHash(File.ReadAllBytes(dst))))throw new IOException("Повреждён файл встроенного поиска.");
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
                "run_in_background=1\r\n");
        }
        return Path.Combine(dir,"Everything.exe");
    }
    [STAThread] static int Main(string[] args){
        if(args.Length<1)return 2;
        try{
            switch(args[0]){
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
