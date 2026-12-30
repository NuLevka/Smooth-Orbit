using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Diagnostics;
using System.Reflection;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Markup;
using Microsoft.Win32;

[assembly: AssemblyVersion("1.7.4.0")]
[assembly: AssemblyFileVersion("1.7.4.0")]
[assembly: AssemblyCompany("Nulevka")]
[assembly: AssemblyProduct("Smooth Orbit")]
[assembly: AssemblyTitle("Smooth Orbit Setup")]
[assembly: AssemblyDescription("Smooth Orbit Modular Installer")]
[assembly: AssemblyCopyright("Copyright (c) 2026 Nulevka (GPL-3.0)")]
class Wizard {
    static readonly Assembly Assembly = typeof(Wizard).Assembly;
    static readonly string Root = AppDomain.CurrentDomain.BaseDirectory;
    static readonly string Local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    static readonly bool Embedded = Assembly.GetManifestResourceInfo("payload") != null;
    static Window win;
    static T Get<T>(string id) where T:class {return (T)win.FindName(id);}
    static Stream Resource(string key){return Assembly.GetManifestResourceStream(key);}
    static string Quote(string s){return "\"" + s + "\"";}
    static string FindPackageRoot(string dir){
        if(File.Exists(Path.Combine(dir,"Install.ps1"))) return dir;
        foreach(var sub in Directory.GetDirectories(dir)){
            if(File.Exists(Path.Combine(sub,"Install.ps1"))) return sub;
        }
        throw new IOException("В установочном архиве не найден Install.ps1.");
    }
    static void Run(string root, string flags) {
        string shell = Path.Combine(Environment.SystemDirectory,@"WindowsPowerShell\v1.0\powershell.exe");
        string policy = Embedded ? " -ExecutionPolicy RemoteSigned" : "";
        var info = new ProcessStartInfo(shell, "-NoProfile -NonInteractive -STA"+policy+" -File "+Quote(Path.Combine(root,"Install.ps1"))+" -Configured "+flags) {
            WorkingDirectory=root, UseShellExecute=false, CreateNoWindow=true, RedirectStandardError=true
        };
        using (var p=Process.Start(info)){
            string error=p.StandardError.ReadToEnd();
            p.WaitForExit();
            if(p.ExitCode!=0) throw new Exception(error.Length>0?error.Substring(0,Math.Min(420,error.Length)):"Не удалось завершить установку.");
        }
    }
    static void Install(string flags){
        if(!Embedded){Run(Root,flags);return;}
        string dir=Path.Combine(Path.GetTempPath(),"OrbitSetup-"+Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(dir);
        try {
            using(var input=Resource("payload")){
                using(var hash=System.Security.Cryptography.SHA256.Create())
                using(var reader=new StreamReader(Resource("digest"))){
                    if(BitConverter.ToString(hash.ComputeHash(input)).Replace("-","").ToLowerInvariant()!=reader.ReadToEnd().Trim()) throw new IOException("Повреждён установочный файл.");
                }
                input.Position=0;
                using(var zip=new ZipArchive(input,ZipArchiveMode.Read)) zip.ExtractToDirectory(dir);
            }
            Run(FindPackageRoot(dir),flags);
        } finally {try {Directory.Delete(dir,true);}catch(IOException){}}
    }
    static void Capture(string path,double scale){
        win.UpdateLayout();
        var bitmap=new RenderTargetBitmap((int)(win.ActualWidth*scale),(int)(win.ActualHeight*scale),96*scale,96*scale,PixelFormats.Pbgra32);
        bitmap.Render(win);
        var enc=new PngBitmapEncoder();enc.Frames.Add(BitmapFrame.Create(bitmap));
        using(var file=File.Create(path))enc.Save(file);
    }
    static bool HasLocalPack(string name){
        return File.Exists(Path.Combine(Root,@"modules\Orbit-"+name+".zip"));
    }
    [STAThread] static int Main(string[] args){
        try {
            if(args.Length==2 && (args[0]=="--test-core" || args[0]=="--test-battery" || args[0]=="--test-standard" || args[0]=="--test-enhanced")){
                string folder=Path.GetFullPath(args[1]);
                if(Directory.Exists(folder))return 2;
                string packs = "";
                string widgets = "Meters,Clipboard,Ai,Home,Preview";
                if(args[0]=="--test-battery") {
                    packs = " -Basic -Packs \"Battery\"";
                    widgets = "Meters";
                } else if(args[0]=="--test-standard") {
                    packs = " -Basic -Packs \"Battery,Converter,Transfer,Search,CpuTemp\"";
                } else if(args[0]=="--test-enhanced") {
                    packs = " -Packs \"Battery,Converter,Transfer,Search,CpuTemp,Sync\"";
                } else {
                    packs = " -Basic -Packs \"\"";
                }
                Install(packs+" -CleanLegacy -Widgets "+Quote(widgets)+" -TestFolder "+Quote(folder));
                return 0;
            }
            using(var stream=Resource("layout"))win=(Window)XamlReader.Load(stream);
            var mark=new BitmapImage();
            mark.BeginInit();mark.CacheOption=BitmapCacheOption.OnLoad;mark.StreamSource=Resource("logo");mark.EndInit();
            Get<Image>("Mark").Source=mark;
            var lite=Get<RadioButton>("ProfileLite");
            var full=Get<RadioButton>("ProfileFull");
            var login=Get<CheckBox>("Login");
            var cleanLegacy=Get<CheckBox>("CleanLegacy");
            var modBattery=Get<CheckBox>("ModBattery");
            var modConverter=Get<CheckBox>("ModConverter");
            var modTransfer=Get<CheckBox>("ModTransfer");
            var modSearch=Get<CheckBox>("ModSearch");
            var modCpu=Get<CheckBox>("ModCpu");
            var modSync=Get<CheckBox>("ModSync");
            var modFiles=Get<CheckBox>("ModFiles");
            var modTaskMgr=Get<CheckBox>("ModTaskMgr");
            var vpn=Get<CheckBox>("Vpn");
            var widMeters=Get<CheckBox>("WidMeters");
            var widClipboard=Get<CheckBox>("WidClipboard");
            var widAi=Get<CheckBox>("WidAi");
            var widHome=Get<CheckBox>("WidHome");
            var widPreview=Get<CheckBox>("WidPreview");
            var go=Get<Button>("Go");
            var status=Get<TextBlock>("Status");
            var dismiss=Get<Button>("Dismiss");
            var cards=Get<System.Windows.Controls.Primitives.UniformGrid>("Cards");
            var desktop=SystemParameters.WorkArea;
            win.Height=Math.Min(win.Height,desktop.Height-24);
            win.Width=Math.Min(win.Width,desktop.Width-24);
            win.SizeChanged+=delegate {
                bool narrow=win.ActualWidth<560;
                cards.Columns=narrow?1:2;
                lite.Margin=narrow?new Thickness(0,0,0,5):new Thickness(0,0,5,0);
                full.Margin=narrow?new Thickness(0,5,0,0):new Thickness(5,0,0,0);
            };
            string installed=Path.Combine(Local,@"Programs\SmoothOrbit");
            bool preview=args.Length==2 && args[0]=="--preview";
            login.IsChecked=!preview && Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run","Smooth Orbit",null)!=null;
            bool vpnExists=!preview && File.Exists(Path.Combine(Local,@"Programs\INCY\incy.exe"));
            string pref=Path.Combine(Local,@"SmoothOrbit\incy-path.txt");
            if(!preview && File.Exists(pref)) vpnExists=File.Exists(File.ReadAllText(pref).Trim());
            if(vpnExists) Get<TextBlock>("VpnText").Text="Использовать установленный клиент и его локальный профиль.";
            vpn.IsChecked=vpnExists && File.Exists(Path.Combine(installed,"incy.enabled"));

            if(!preview && File.Exists(Path.Combine(installed,"smooth.exe"))){
                bool legacy=File.Exists(Path.Combine(installed,@"Silky\Silky.exe"));
                modBattery.IsChecked=legacy || File.Exists(Path.Combine(installed,@"Silky\Battery\OrbitBattery.exe"));
                modConverter.IsChecked=legacy || File.Exists(Path.Combine(installed,@"Silky\Convert\OrbitConvert.exe"));
                modTransfer.IsChecked=File.Exists(Path.Combine(installed,@"Silky\send.exe"));
                modSearch.IsChecked=File.Exists(Path.Combine(installed,@"Search\Everything.exe"));
                modCpu.IsChecked=File.Exists(Path.Combine(installed,"CPU-Temp.exe"));
                modSync.IsChecked=File.Exists(Path.Combine(installed,"Syncthing.md"));
                modFiles.IsChecked=File.Exists(Path.Combine(installed,@"Files\current\OrbitFiles.exe")) || File.Exists(Path.Combine(installed,@"Files\current\rustyfiles.exe")) || File.Exists(Path.Combine(installed,@"Files\OrbitFiles.exe")) || File.Exists(Path.Combine(installed,@"Files\rustyfiles.exe"));
                modTaskMgr.IsChecked=File.Exists(Path.Combine(installed,@"TaskManager\OrbitTaskManager.exe")) || File.Exists(Path.Combine(installed,@"TaskManager\Argus.exe"));
            }

            bool syncing=false;
            Action refresh=delegate{
                int mb=5;
                bool needsNet=false;
                var picked=new List<string>();
                if(modBattery.IsChecked==true){mb+=52;picked.Add("Battery");if(!HasLocalPack("Battery"))needsNet=true;}
                if(modConverter.IsChecked==true){mb+=100;picked.Add("Converter");if(!HasLocalPack("Converter"))needsNet=true;}
                if(modTransfer.IsChecked==true){mb+=3;picked.Add("Transfer");if(!HasLocalPack("Transfer"))needsNet=true;}
                if(modSearch.IsChecked==true){mb+=2;picked.Add("Search");if(!HasLocalPack("Search"))needsNet=true;}
                if(modCpu.IsChecked==true){mb+=39;picked.Add("CpuTemp");if(!HasLocalPack("CpuTemp"))needsNet=true;}
                if(modSync.IsChecked==true){mb+=14;picked.Add("Sync");if(!HasLocalPack("Sync"))needsNet=true;}
                if(modFiles.IsChecked==true){mb+=42;picked.Add("Files");if(!HasLocalPack("Files"))needsNet=true;}
                if(modTaskMgr.IsChecked==true){mb+=19;picked.Add("TaskManager");if(!HasLocalPack("TaskManager"))needsNet=true;}
                if(vpn.IsChecked==true && !vpnExists){mb+=150;needsNet=true;}
                go.Content="Установить Orbit (~"+mb+" МБ)";
                if(picked.Count==0 && vpn.IsChecked!=true)
                    status.Text="Установится только лёгкое ядро (~5 МБ). Любой модуль можно скачать позже в настройках.";
                else if(needsNet)
                    status.Text="Выбранные модули загрузятся с GitHub с проверкой SHA-256.";
                else
                    status.Text="Все выбранные компоненты уже в комплекте.";
            };
            lite.Checked+=delegate{
                if(syncing)return;
                syncing=true;
                modBattery.IsChecked=false;modConverter.IsChecked=false;modTransfer.IsChecked=false;modSearch.IsChecked=false;modCpu.IsChecked=false;modSync.IsChecked=false;modFiles.IsChecked=false;modTaskMgr.IsChecked=false;
                syncing=false;
                refresh();
            };
            full.Checked+=delegate{
                if(syncing)return;
                syncing=true;
                modBattery.IsChecked=true;modConverter.IsChecked=true;modTransfer.IsChecked=true;modSearch.IsChecked=true;modCpu.IsChecked=true;modSync.IsChecked=true;modFiles.IsChecked=true;modTaskMgr.IsChecked=true;
                widMeters.IsChecked=true;widClipboard.IsChecked=true;widAi.IsChecked=true;widHome.IsChecked=true;widPreview.IsChecked=true;
                syncing=false;
                refresh();
            };
            RoutedEventHandler onToggle=delegate{
                if(syncing)return;
                refresh();
            };
            modBattery.Click+=onToggle;modConverter.Click+=onToggle;modTransfer.Click+=onToggle;modSearch.Click+=onToggle;modCpu.Click+=onToggle;modSync.Click+=onToggle;modFiles.Click+=onToggle;modTaskMgr.Click+=onToggle;vpn.Click+=onToggle;
            refresh();

            bool busy=false;
            win.Closing+=(s,e)=>{e.Cancel=busy;};
            dismiss.Click+=delegate{win.Close();};
            win.KeyDown+=(s,e)=>{if(e.Key==System.Windows.Input.Key.Escape && !busy)win.Close();};
            Get<DockPanel>("Heading").MouseLeftButtonDown+=(s,e)=>{if(e.ButtonState==System.Windows.Input.MouseButtonState.Pressed)win.DragMove();};
            go.Click+=async delegate{
                if(busy)return;
                var packs=new List<string>();
                if(modBattery.IsChecked==true)packs.Add("Battery");
                if(modConverter.IsChecked==true)packs.Add("Converter");
                if(modTransfer.IsChecked==true)packs.Add("Transfer");
                if(modSearch.IsChecked==true)packs.Add("Search");
                if(modCpu.IsChecked==true)packs.Add("CpuTemp");
                if(modSync.IsChecked==true)packs.Add("Sync");
                if(modFiles.IsChecked==true)packs.Add("Files");
                if(modTaskMgr.IsChecked==true)packs.Add("TaskManager");
                var widgets=new List<string>();
                if(widMeters.IsChecked==true)widgets.Add("Meters");
                if(widClipboard.IsChecked==true)widgets.Add("Clipboard");
                if(widAi.IsChecked==true)widgets.Add("Ai");
                if(widHome.IsChecked==true)widgets.Add("Home");
                if(widPreview.IsChecked==true)widgets.Add("Preview");
                string flags="-Packs "+Quote(string.Join(",",packs.ToArray()))
                    +" -Widgets "+Quote(string.Join(",",widgets.ToArray()))
                    +(packs.Contains("Sync")?"":" -Basic")
                    +(login.IsChecked==true?" -AtLogin":"")
                    +(cleanLegacy.IsChecked==true?" -CleanLegacy":"")
                    +(modCpu.IsChecked==true?" -InstallCpu":"")
                    +(vpn.IsChecked==true?" -ConnectVpn":"");
                busy=true;
                dismiss.IsEnabled=go.IsEnabled=Get<StackPanel>("Body").IsEnabled=false;
                go.Content="Установка…";
                status.Text="Проверяем файлы и настраиваем выбранные модули.";
                Get<ProgressBar>("Progress").Visibility=Visibility.Visible;
                try {
                    await Task.Run(()=>Install(flags));
                    busy=false;win.Close();
                }catch(Exception ex){
                    busy=false;
                    Get<ProgressBar>("Progress").Visibility=Visibility.Collapsed;
                    dismiss.IsEnabled=go.IsEnabled=Get<StackPanel>("Body").IsEnabled=true;
                    refresh();MessageBox.Show(win,ex.Message,"Smooth Orbit",MessageBoxButton.OK,MessageBoxImage.Warning);
                }
            };
            if(args.Length==2 && args[0]=="--preview"){
                win.WindowStartupLocation=WindowStartupLocation.Manual;win.Left=-10000;win.Top=-10000;win.ShowInTaskbar=false;
                win.Show();Capture(args[1]+".png",1);
                full.IsChecked=true;
                win.Width=460;win.Height=620;Capture(args[1]+"-small.png",1.25);
                win.Width=740;win.Height=780;Capture(args[1]+"-large.png",1.5);
                win.Close();return 0;
            }
            win.ShowDialog();return 0;
        }catch(Exception e){
            if(args.Length==0)MessageBox.Show(e.Message,"Smooth Orbit");
            else Console.Error.WriteLine(e);
            return 1;
        }
    }
}
