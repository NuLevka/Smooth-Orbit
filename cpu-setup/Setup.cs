// .NET Framework launcher. Unpack only to a new, protected Program Files directory.
using System;
using System.ComponentModel;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Security.Principal;
using System.Diagnostics;
using System.Windows.Forms;

[assembly: AssemblyTitle("Smooth Orbit CPU Temp Setup")]
[assembly: AssemblyDescription("Smooth Orbit CPU Temperature Sensor Installer")]
[assembly: AssemblyCompany("Nulevka")]
[assembly: AssemblyProduct("Smooth Orbit")]
[assembly: AssemblyCopyright("Copyright (c) 2026 Nulevka (GPL-3.0)")]
[assembly: AssemblyVersion("1.5.0.0")]
[assembly: AssemblyFileVersion("1.5.0.0")]

class Setup
{
    [STAThread]
    static int Main(string[] args)
    {
        bool test = args.Length == 1 && args[0] == "--test";
        bool install = args.Length > 0 && args[0] == "--install";
        try
        {
            var user = WindowsIdentity.GetCurrent();
            if (!test && !new WindowsPrincipal(user).IsInRole(WindowsBuiltInRole.Administrator))
            {
                if (args.Length > (install ? 1 : 0)) return 1;
                if (!install && MessageBox.Show("CPU Temp использует драйвер PawnIO и запускается при входе в Windows. Для установки или удаления нужны права администратора текущей учётной записи. Продолжить?", "Smooth Orbit", MessageBoxButtons.OKCancel) != DialogResult.OK) return 0;
                Process.Start(new ProcessStartInfo(Application.ExecutablePath, (install ? "--install " : "") + user.User.Value) { UseShellExecute = true, Verb = "runas" });
                return 0;
            }
            if (!test && args.Length > (install ? 1 : 0) && args[args.Length - 1] != user.User.Value)
                throw new Exception("Запусти установку из своей учётной записи администратора.");
            string parent = test ? Path.GetTempPath() : Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
            string dir = Path.Combine(parent, "SmoothOrbitCpu-" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(dir);
            if ((File.GetAttributes(dir) & FileAttributes.ReparsePoint) != 0) throw new IOException("Invalid directory");
            using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("payload"))
            using (var zip = new ZipArchive(stream))
                zip.ExtractToDirectory(dir);
            var info = new ProcessStartInfo(Path.Combine(dir, "CPU Temp.exe"), test ? "--test" : install ? "--install" : "--setup")
                { UseShellExecute = false, WorkingDirectory = dir };
            using (var child = Process.Start(info))
            {
                child.WaitForExit();
                if (test || child.ExitCode == 2) Directory.Delete(dir, true);
                return child.ExitCode == 2 ? 0 : child.ExitCode;
            }
        }
        catch (Win32Exception ex)
        {
            if (ex.NativeErrorCode == 1223) return 0;
            if (!test) MessageBox.Show(ex.Message, "CPU Temp");
            else Console.Error.WriteLine(ex);
            return 1;
        }
        catch (Exception e)
        {
            if (!test) MessageBox.Show(e.Message, "CPU Temp");
            else Console.Error.WriteLine(e);
            return 1;
        }
    }
}
