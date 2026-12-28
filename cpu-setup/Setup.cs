// .NET Framework launcher. Unpack only to a new, protected Program Files directory.
using System;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Security.Principal;
using System.Diagnostics;
using System.Windows.Forms;

class Setup
{
    [STAThread]
    static int Main(string[] args)
    {
        bool test = args.Length == 1 && args[0] == "--test";
        try
        {
            var user = WindowsIdentity.GetCurrent();
            if (!test && !new WindowsPrincipal(user).IsInRole(WindowsBuiltInRole.Administrator))
            {
                if (args.Length != 0) return 1;
                if (MessageBox.Show("CPU Temp использует драйвер PawnIO и запускается при входе в Windows. Для установки или удаления нужны права администратора текущей учётной записи. Продолжить?", "Smooth Orbit", MessageBoxButtons.OKCancel) != DialogResult.OK) return 0;
                Process.Start(new ProcessStartInfo(Application.ExecutablePath, user.User.Value) { UseShellExecute = true, Verb = "runas" });
                return 0;
            }
            if (!test && args.Length > 0 && args[0] != user.User.Value)
                throw new Exception("Запусти установку из своей учётной записи администратора.");
            string parent = test ? Path.GetTempPath() : Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
            string dir = Path.Combine(parent, "SmoothOrbitCpu-" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(dir);
            if ((File.GetAttributes(dir) & FileAttributes.ReparsePoint) != 0) throw new IOException("Invalid directory");
            using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("payload"))
            using (var zip = new ZipArchive(stream))
                zip.ExtractToDirectory(dir);
            var info = new ProcessStartInfo(Path.Combine(dir, "CPU Temp.exe"), test ? "--test" : "--setup")
                { UseShellExecute = false, WorkingDirectory = dir };
            using (var child = Process.Start(info))
            {
                child.WaitForExit();
                if (test || child.ExitCode == 2) Directory.Delete(dir, true);
                return child.ExitCode == 2 ? 0 : child.ExitCode;
            }
        }
        catch (Exception e)
        {
            if (!test) MessageBox.Show(e.Message, "CPU Temp");
            else Console.Error.WriteLine(e);
            return 1;
        }
    }
}
