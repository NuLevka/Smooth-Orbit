using LibreHardwareMonitor.Hardware;
using Microsoft.Win32;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Net.Http;

static class Program
{
    const string Key = @"Software\SmoothOrbit\CpuTemp";
    const string Title = "Smooth Orbit · CPU Temp";
    const string Url = "https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe";
    const string Hash = "1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032";
    static readonly string Folder = AppContext.BaseDirectory;
    static readonly string Target = Environment.ProcessPath!;

    [STAThread]
    static int Main(string[] args)
    {
        bool test = args is ["--test"];
        bool worker = args is ["--sample"];
        try
        {
            var user = WindowsIdentity.GetCurrent();
            if (test)
            {
                if (!Valid(65) || Valid(float.NaN) || Valid(200) || !Actual("CPU Core #1")
                    || Actual("CPU Core #1 Distance to TjMax") || Actual("Core Max")) return 1;
                return Setup(user.User!.Value, true);
            }
            if (!new WindowsPrincipal(user).IsInRole(WindowsBuiltInRole.Administrator)) return 1;
            return worker ? Sample() : Setup(user.User!.Value);
        }
        catch (Exception e)
        {
            if (test) Console.Error.WriteLine(e);
            else if (!worker) MessageBox.Show(e.Message, Title, MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }

    static int Setup(string sid, bool test = false)
    {
        dynamic scheduler = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service")!)!;
        scheduler.Connect();
        dynamic root = scheduler.GetFolder(@"\");
        string name = "SmoothOrbit-CPU-" + sid;
        dynamic old = null;
        try { old = root.GetTask(name); }
        catch (Exception e) when (e.HResult == unchecked((int)0x80070002)) { }
        dynamic task = scheduler.NewTask(0);
        task.Principal.UserId = sid;
        task.Principal.LogonType = 3; // interactive token
        task.Principal.RunLevel = 1;
        task.Settings.ExecutionTimeLimit = "PT0S";
        task.Settings.DisallowStartIfOnBatteries = false;
        task.Settings.StopIfGoingOnBatteries = false;
        task.Settings.RestartInterval = "PT1M";
        task.Settings.RestartCount = 3;
        task.Triggers.Create(9).UserId = sid; // logon
        dynamic action = task.Actions.Create(0);
        action.Path = Target;
        action.Arguments = "--sample";
        action.WorkingDirectory = Folder;
        // Validate the real COM task definition without registering or elevating in CI.
        if (test) return task.Actions[1].Path == Target && task.Triggers.Count == 1 ? 0 : 1;
        var result = MessageBox.Show("Установить CPU Temp для текущего пользователя? Модуль будет читать датчики каждые 2 секунды с повышенными правами. Если нет драйвера PawnIO, откроется его официальный установщик." +
            (old == null ? "" : "\n\nДа — обновить. Нет — удалить модуль. Драйвер останется в системе."), Title,
            old == null ? MessageBoxButtons.OKCancel : MessageBoxButtons.YesNoCancel);
        if (result == DialogResult.Cancel) return 2;
        string previous = old == null ? null : old.Definition.Actions[1].Path;
        string cleanup = previous == null ? "" : "\nПредыдущую папку модуля можно удалить: " + Path.GetDirectoryName(previous);
        if (result == DialogResult.No)
        {
            if (old.State == 4) old.Stop(0);
            root.DeleteTask(name, 0);
            Registry.CurrentUser.DeleteSubKeyTree(Key, false);
            MessageBox.Show("Автозапуск удалён. Драйвер PawnIO оставлен для других приложений. Папку модуля можно удалить: " + Path.GetDirectoryName(previous), Title);
            return 2;
        }
        EnsureDriver();
        string backup = old == null ? null : old.Xml;
        try
        {
            dynamic registered = root.RegisterTaskDefinition(name, task, 6, sid, null, 3);
            if (registered.State == 4) registered.Stop(0);
            Registry.CurrentUser.DeleteSubKeyTree(Key, false);
            registered.Run(null);
        }
        catch
        {
            if (backup != null) root.RegisterTask(name, backup, 6, sid, null, 3).Run(null);
            throw;
        }
        for (int i = 0; i < 30; i++)
        {
            Thread.Sleep(500);
            if (Registry.GetValue(@"HKEY_CURRENT_USER\" + Key, "Sample", null) is string value &&
                value.Split(':') is [var stamp, var degrees] && long.TryParse(stamp, out var time) &&
                DateTimeOffset.UtcNow.ToUnixTimeSeconds() - time is >= 0 and <= 8 &&
                int.TryParse(degrees, out var temp) && Valid(temp))
            {
                MessageBox.Show("Датчик работает. В Smooth Orbit выбери «Температура ЦП» → «Везде» или «В плашке»." + cleanup, Title);
                return 0;
            }
        }
        MessageBox.Show("Модуль установлен, но данных пока нет. Проверь PawnIO, перезагрузку и поддержку процессора. Для удаления снова запусти CPU Temp.", Title);
        return 0;
    }

    static void EnsureDriver()
    {
        using var driver = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\PawnIO");
        if (driver != null) return;
        Directory.CreateDirectory(Folder);
        string file = Path.Combine(Folder, Guid.NewGuid() + ".exe");
        using var client = new HttpClient();
        var data = client.GetByteArrayAsync(Url).GetAwaiter().GetResult();
        if (Convert.ToHexString(SHA256.HashData(data)) != Hash) throw new IOException("PawnIO SHA-256 mismatch");
        File.WriteAllBytes(file, data);
        try
        {
            using var setup = Process.Start(new ProcessStartInfo(file) { WorkingDirectory = Folder })!;
            setup.WaitForExit();
            if (setup.ExitCode != 0 || Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\PawnIO") == null)
                throw new Exception("Установка PawnIO не завершена. При необходимости перезагрузи ПК и снова запусти CPU Temp.");
        }
        finally { File.Delete(file); }
    }

    static bool Actual(string name) =>
        !name.Contains("Distance", StringComparison.OrdinalIgnoreCase) &&
        !name.Contains("TjMax", StringComparison.OrdinalIgnoreCase) &&
        name is not ("Core Max" or "Core Average");

    static bool Valid(float t) => t is >= 15 and <= 115;

    static int Sample()
    {
        var computer = new Computer { IsCpuEnabled = true };
        try
        {
            computer.Open();
            using var key = Registry.CurrentUser.CreateSubKey(Key, true, RegistryOptions.Volatile);
            while (true)
            {
                float peak = 0;
                foreach (var cpu in computer.Hardware.Where(h => h.HardwareType == HardwareType.Cpu))
                {
                    cpu.Update();
                    foreach (var sensor in cpu.Sensors)
                        if (sensor.SensorType == SensorType.Temperature && Actual(sensor.Name) && sensor.Value is float t && Valid(t))
                            peak = Math.Max(peak, t);
                }
                if (peak > 0) key.SetValue("Sample", FormattableString.Invariant($"{DateTimeOffset.UtcNow.ToUnixTimeSeconds()}:{Math.Round(peak)}"));
                Thread.Sleep(2000);
            }
        }
        finally { computer.Close(); }
    }
}
