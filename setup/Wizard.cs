using System;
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

[assembly: AssemblyVersion("1.1.0.0")]
[assembly: AssemblyProduct("Smooth Orbit")]
[assembly: AssemblyTitle("Установка Smooth Orbit")]
class Wizard {
    static readonly Assembly Assembly = typeof(Wizard).Assembly;
    static readonly string Root = AppDomain.CurrentDomain.BaseDirectory;
    static readonly string Local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    static readonly bool Embedded = Assembly.GetManifestResourceInfo("payload") != null;
    static readonly bool Enhanced = Embedded || File.Exists(Path.Combine(Root,"Syncthing.md"));
    static Window win;
    static T Get<T>(string id) where T:class {return (T)win.FindName(id);}
    static Stream Resource(string key){return Assembly.GetManifestResourceStream(key);}
    static string Quote(string s){return "\"" + s + "\"";}
    static void Run(string root, string flags) {
        string shell = Path.Combine(Environment.SystemDirectory,@"WindowsPowerShell\v1.0\powershell.exe");
        // Only the embedded archive has been verified against the compiled digest.
        // Set policy on this child process only. Group Policy still takes precedence.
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
            Run(Path.Combine(dir,"Smooth-Orbit-Enhanced"),flags);
        } finally {try {Directory.Delete(dir,true);}catch(IOException){}}
    }
    static void Capture(string path,double scale){
        win.UpdateLayout();
        var bitmap=new RenderTargetBitmap((int)(win.ActualWidth*scale),(int)(win.ActualHeight*scale),96*scale,96*scale,PixelFormats.Pbgra32);
        bitmap.Render(win);
        var enc=new PngBitmapEncoder();enc.Frames.Add(BitmapFrame.Create(bitmap));
        using(var file=File.Create(path))enc.Save(file);
    }
    [STAThread] static int Main(string[] args){
        try {
            if(args.Length==2 && (args[0]=="--test-standard" || args[0]=="--test-enhanced")){
                string folder=Path.GetFullPath(args[1]);
                if(Directory.Exists(folder))return 2;
                Install((args[0]=="--test-standard"?"-Basic ":"")+"-TestFolder "+Quote(folder));
                return 0;
            }
            using(var stream=Resource("layout"))win=(Window)XamlReader.Load(stream);
            var mark=new BitmapImage();
            mark.BeginInit();mark.CacheOption=BitmapCacheOption.OnLoad;mark.StreamSource=Resource("logo");mark.EndInit();
            Get<Image>("Mark").Source=mark;
            var plus=Get<RadioButton>("Plus");
            var basic=Get<RadioButton>("Basic");
            var login=Get<CheckBox>("Login");
            var cpu=Get<CheckBox>("Cpu");
            var vpn=Get<CheckBox>("Vpn");
            var go=Get<Button>("Go");
            var status=Get<TextBlock>("Status");
            var dismiss=Get<Button>("Dismiss");
            var cards=Get<System.Windows.Controls.Primitives.UniformGrid>("Cards");
            var desktop=SystemParameters.WorkArea;
            win.Height=Math.Min(win.Height,desktop.Height-24);
            win.Width=Math.Min(win.Width,desktop.Width-24);
            win.SizeChanged+=delegate {
                bool narrow=win.ActualWidth<550;
                cards.Columns=narrow||!Enhanced?1:2;
                basic.Margin=narrow?new Thickness(0,0,0,5):new Thickness(0,0,5,0);
                plus.Margin=narrow?new Thickness(0,5,0,0):new Thickness(5,0,0,0);
            };
            string installed=Path.Combine(Local,@"Programs\SmoothOrbit");
            if(!Enhanced)plus.Visibility=Visibility.Collapsed;
            bool preview=args.Length==2 && args[0]=="--preview";
            if(!preview && Enhanced && File.Exists(Path.Combine(installed,"Syncthing.md")))plus.IsChecked=true;
            login.IsChecked=!preview && Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run","Smooth Orbit",null)!=null;
            bool exists=!preview && File.Exists(Path.Combine(Local,@"Programs\INCY\incy.exe"));
            string pref=Path.Combine(Local,@"SmoothOrbit\incy-path.txt");
            if(!preview && File.Exists(pref)) exists=File.Exists(File.ReadAllText(pref).Trim());
            if(exists) Get<TextBlock>("VpnText").Text="Использовать установленный клиент и его локальный профиль.";
            vpn.IsChecked=exists && File.Exists(Path.Combine(installed,"incy.enabled"));
            Action refresh=delegate{
                go.Content="Установить "+(plus.IsChecked==true?"Enhanced":"Standard");
                status.Text=(!Embedded&&!File.Exists(Path.Combine(Root,@"modules\Orbit-Runtime.zip")))?"Во время установки загрузятся компоненты Orbit.":(vpn.IsChecked==true&&!exists?"Для Incy понадобится интернет.":"Все выбранные компоненты уже в комплекте.");
            };
            refresh();basic.Checked+=delegate{refresh();};plus.Checked+=delegate{refresh();};vpn.Click+=delegate{refresh();};
            bool busy=false;
            win.Closing+=(s,e)=>{e.Cancel=busy;};
            dismiss.Click+=delegate{win.Close();};
            win.KeyDown+=(s,e)=>{if(e.Key==System.Windows.Input.Key.Escape && !busy)win.Close();};
            Get<DockPanel>("Heading").MouseLeftButtonDown+=(s,e)=>{if(e.ButtonState==System.Windows.Input.MouseButtonState.Pressed)win.DragMove();};
            go.Click+=async delegate{
                if(busy)return;
                string flags=(plus.IsChecked==true?"":" -Basic")+(login.IsChecked==true?" -AtLogin":"")+(cpu.IsChecked==true?" -InstallCpu":"")+(vpn.IsChecked==true?" -ConnectVpn":"");
                busy=true;
                dismiss.IsEnabled=go.IsEnabled=Get<StackPanel>("Body").IsEnabled=false;
                go.Content="Установка…";
                status.Text="Проверяем файлы и настраиваем модули.";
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
                if(Enhanced)plus.IsChecked=true;
                win.Width=460;win.Height=570;Capture(args[1]+"-small.png",1.25);
                win.Width=720;win.Height=690;Capture(args[1]+"-large.png",1.5);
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
