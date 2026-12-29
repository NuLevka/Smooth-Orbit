using LibreHardwareMonitor.Hardware;
using Microsoft.Win32;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Security.Principal;


static class Program
{
    const string Key = @"Software\SmoothOrbit\CpuTemp";
    const string Title = "Smooth Orbit · CPU Temp";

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
                    || Actual("CPU Core #1 Distance to TjMax") || Actual("Core Max")
                    || !IsServiceRunning("STATE              : 4  RUNNING")
                    || IsServiceRunning("STATE              : 1  STOPPED")
                    || IsServiceRunning("")
                    || !NeedsAutoStart(3) || !NeedsAutoStart(4)
                    || NeedsAutoStart(2) || NeedsAutoStart(1) || NeedsAutoStart(0) || NeedsAutoStart(null)) return 1;
                return Setup(user.User!.Value, true);
            }
            if (!new WindowsPrincipal(user).IsInRole(WindowsBuiltInRole.Administrator)) return 1;
            return worker ? Sample() : Setup(user.User!.Value, automatic: args is ["--install"]);
        }
        catch (Exception e)
        {
            if (test) Console.Error.WriteLine(e);
            else if (!worker) MessageBox.Show(e.Message, Title, MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }

    static int Setup(string sid, bool test = false, bool automatic = false)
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
        task.Settings.MultipleInstances = 3; // TASK_INSTANCES_STOP_EXISTING
        task.Triggers.Create(9).UserId = sid; // logon
        dynamic action = task.Actions.Create(0);
        action.Path = Target;
        action.Arguments = "--sample";
        action.WorkingDirectory = Folder;
        // Validate the real COM task definition without registering or elevating in CI.
        if (test) return task.Actions[1].Path == Target && task.Triggers.Count == 1 && task.Settings.MultipleInstances == 3 ? 0 : 1;
        if (automatic && old != null)
        {
            EnsureDriver();
            if (!HasFreshSample())
            {
                if (old.State == 4)
                {
                    old.Stop(0);
                    for (int i = 0; i < 20 && old.State == 4; i++) Thread.Sleep(200);
                }
                Registry.CurrentUser.DeleteSubKeyTree(Key, false);
                old.Run(null);
                for (int i = 0; i < 30; i++)
                {
                    Thread.Sleep(500);
                    if (HasFreshSample()) break;
                }
            }
            return 2; // Keep existing task folder and let Setup.cs clean up this temp unpack dir.
        }
        var result = automatic ? DialogResult.OK : MessageBox.Show("Установить CPU Temp для текущего пользователя? Модуль будет читать датчики каждые 2 секунды с повышенными правами. Если нет драйвера PawnIO, он будет установлен из комплекта Orbit." +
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
            if (registered.State == 4)
            {
                registered.Stop(0);
                for (int i = 0; i < 20 && registered.State == 4; i++) Thread.Sleep(200);
            }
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
            if (HasFreshSample())
            {
                if (!automatic) MessageBox.Show("Датчик работает. В Smooth Orbit выбери «Температура ЦП» → «Везде» или «В плашке»." + cleanup, Title);
                return 0;
            }
        }
        MessageBox.Show("Модуль установлен, но данных пока нет. Проверь PawnIO, перезагрузку и поддержку процессора. Для удаления снова запусти CPU Temp.", Title);
        return 0;
    }

    static bool HasFreshSample() =>
        Registry.GetValue(@"HKEY_CURRENT_USER\" + Key, "Sample", null) is string value &&
        value.Split(':') is [var stamp, var degrees] && long.TryParse(stamp, out var time) &&
        DateTimeOffset.UtcNow.ToUnixTimeSeconds() - time is >= 0 and <= 8 &&
        int.TryParse(degrees, out var temp) && Valid(temp);

    static bool IsServiceRunning(string scOutput) =>
        !string.IsNullOrEmpty(scOutput) && scOutput.Contains("RUNNING", StringComparison.OrdinalIgnoreCase);

    static bool NeedsAutoStart(object startValue) =>
        startValue is int v && v is 3 or 4;

    static (int ExitCode, string Output) RunSc(params string[] args)
    {
        var psi = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory, "sc.exe"))
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
        };
        foreach (var a in args) psi.ArgumentList.Add(a);
        using var proc = Process.Start(psi)!;
        string stdout = proc.StandardOutput.ReadToEnd();
        string stderr = proc.StandardError.ReadToEnd();
        if (!proc.WaitForExit(10000))
        {
            try { proc.Kill(true); } catch { }
            return (-1, "sc.exe timeout");
        }
        return (proc.ExitCode, (stdout + "\n" + stderr).Trim());
    }

    static void EnsureDriverRunning(bool throwOnFail)
    {
        using var driver = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\PawnIO");
        if (driver == null)
        {
            if (throwOnFail) throw new InvalidOperationException("Драйвер PawnIO не найден в системе.");
            return;
        }
        if (NeedsAutoStart(driver.GetValue("Start")))
        {
            var cfg = RunSc("config", "PawnIO", "start=", "auto");
            if (cfg.ExitCode != 0 && throwOnFail)
                throw new InvalidOperationException($"Не удалось включить автозапуск PawnIO ({cfg.ExitCode}): {cfg.Output}");
        }
        var query = RunSc("query", "PawnIO");
        if (query.ExitCode == 0 && IsServiceRunning(query.Output)) return;
        var start = RunSc("start", "PawnIO");
        for (int i = 0; i < 20; i++)
        {
            Thread.Sleep(250);
            query = RunSc("query", "PawnIO");
            if (query.ExitCode == 0 && IsServiceRunning(query.Output)) return;
        }
        if (throwOnFail)
        {
            string detail = string.IsNullOrWhiteSpace(query.Output) ? start.Output : query.Output;
            throw new InvalidOperationException($"Драйвер PawnIO установлен, но не запущен (start={start.ExitCode}, query={query.ExitCode}). {detail}".Trim());
        }
    }

    static void EnsureDriver()
    {
        using (var driver = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\PawnIO"))
        {
            if (driver != null)
            {
                EnsureDriverRunning(throwOnFail: true);
                return;
            }
        }
        string file = Path.Combine(Folder, "PawnIO_setup.exe");
        using var stream = File.OpenRead(file);
        if (Convert.ToHexString(SHA256.HashData(stream)) != Hash) throw new IOException("PawnIO SHA-256 mismatch");
        using var setup = Process.Start(new ProcessStartInfo(file, "-install -silent") { WorkingDirectory = Folder })!;
        setup.WaitForExit();
        if (setup.ExitCode == 3010)
        {
            MessageBox.Show("Для завершения установки PawnIO перезагрузи компьютер.", Title);
            EnsureDriverRunning(throwOnFail: false);
            return;
        }
        if (setup.ExitCode != 0 || Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\PawnIO") == null)
            throw new Exception($"Ошибка установки PawnIO ({setup.ExitCode}). После перезагрузки повтори установку из настроек Orbit.");
        EnsureDriverRunning(throwOnFail: true);
    }

    static bool Actual(string name) =>
        !name.Contains("Distance", StringComparison.OrdinalIgnoreCase) &&
        !name.Contains("TjMax", StringComparison.OrdinalIgnoreCase) &&
        name is not ("Core Max" or "Core Average");

    static bool Valid(float t) => t is >= 15 and <= 115;

    static int Sample()
    {
        try { EnsureDriverRunning(throwOnFail: false); } catch { }
        var computer = new Computer { IsCpuEnabled = true };
        try
        {
            computer.Open();
            using var key = Registry.CurrentUser.CreateSubKey(Key, true, RegistryOptions.Volatile);
            int empty = 0;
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
                if (peak > 0)
                {
                    empty = 0;
                    key.SetValue("Sample", FormattableString.Invariant($"{DateTimeOffset.UtcNow.ToUnixTimeSeconds()}:{Math.Round(peak)}"));
                }
                else if (++empty >= 15)
                {
                    empty = 0;
                    try { EnsureDriverRunning(throwOnFail: false); } catch { }
                    try { computer.Close(); computer.Open(); } catch { }
                }
                Thread.Sleep(2000);
            }
        }
        finally { computer.Close(); }
    }
}
