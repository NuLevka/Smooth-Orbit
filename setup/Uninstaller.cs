using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Security.Principal;
using System.Text;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Microsoft.Win32;

[assembly: AssemblyTitle("Smooth Orbit Uninstaller")]
[assembly: AssemblyDescription("Smooth Orbit Voluntary Cleaner and Uninstaller")]
[assembly: AssemblyCompany("Nulevka")]
[assembly: AssemblyProduct("Smooth Orbit")]
[assembly: AssemblyCopyright("Copyright (c) 2026 Nulevka (GPL-3.0)")]
[assembly: AssemblyVersion("1.7.3.0")]
[assembly: AssemblyFileVersion("1.7.3.0")]

class Uninstaller {
    static readonly Assembly Asm = typeof(Uninstaller).Assembly;
    static readonly string LocalApp = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    static readonly string AppData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
    static readonly string ProgFiles = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
    const string UninstallReg = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\SmoothOrbit";
    const string RunReg = @"Software\Microsoft\Windows\CurrentVersion\Run";
    const string ApprovedReg = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const string TmIfeoKey = @"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe";

    static readonly string[] LegacyRelativeFiles = new string[] {
        @"Silky\Silky.exe",
        @"Silky\HaloBattery.exe",
        @"Silky\HaloBattery.Settings.exe",
        @"Files\rustyfiles.exe",
        @"Files\current\rustyfiles.exe",
        @"Files\current\rustyfiles-shellguard.exe",
        @"Files\current\rustyfiles-launcher.exe",
        @"Files\current\update.exe",
        @"TaskManager\Argus.exe",
        "servers.py",
        "sync_now.py"
    };

    static Window win;
    static T Get<T>(string id) where T : class { return (T)win.FindName(id); }
    static Stream Resource(string key) { return Asm.GetManifestResourceStream(key); }

    class OpStats {
        public int FilesRemoved;
        public int DirsRemoved;
        public int TasksRemoved;
        public int RegCleaned;
        public long BytesFreed;
        public List<string> Notes = new List<string>();
    }

    class ScanInfo {
        public bool Installed;
        public long ProgramBytes;
        public long ProfileBytes;
        public long ToolsBytes;
        public int LegacyCount;
        public long LegacyBytes;
        public List<string> Integrations = new List<string>();
    }

    static bool IsReparse(string path) {
        try {
            return (File.GetAttributes(path) & FileAttributes.ReparsePoint) != 0;
        } catch {
            return true;
        }
    }

    static long MeasurePath(string path) {
        try {
            if (File.Exists(path)) {
                if (IsReparse(path)) return 0;
                return new FileInfo(path).Length;
            }
            if (!Directory.Exists(path) || IsReparse(path)) return 0;
            long total = 0;
            string[] files = Directory.GetFiles(path);
            for (int i = 0; i < files.Length; i++) {
                try {
                    if (!IsReparse(files[i])) total += new FileInfo(files[i]).Length;
                } catch {}
            }
            string[] dirs = Directory.GetDirectories(path);
            for (int i = 0; i < dirs.Length; i++) {
                total += MeasurePath(dirs[i]);
            }
            return total;
        } catch {
            return 0;
        }
    }

    static void SafeDeleteFile(string path, OpStats st) {
        try {
            if (!File.Exists(path) || IsReparse(path)) return;
            long len = 0;
            try { len = new FileInfo(path).Length; } catch {}
            File.SetAttributes(path, FileAttributes.Normal);
            File.Delete(path);
            st.FilesRemoved++;
            st.BytesFreed += len;
        } catch (Exception ex) {
            st.Notes.Add("Не удалось удалить файл " + Path.GetFileName(path) + ": " + ex.Message);
        }
    }

    static void SafeDeleteDirRecursive(string dir, OpStats st) {
        try {
            if (!Directory.Exists(dir)) return;
            if (IsReparse(dir)) {
                st.Notes.Add("Пропущена ссылка: " + dir);
                return;
            }
            string[] files = Directory.GetFiles(dir);
            for (int i = 0; i < files.Length; i++) {
                SafeDeleteFile(files[i], st);
            }
            string[] subs = Directory.GetDirectories(dir);
            for (int i = 0; i < subs.Length; i++) {
                SafeDeleteDirRecursive(subs[i], st);
            }
            if (Directory.GetFileSystemEntries(dir).Length == 0) {
                Directory.Delete(dir, false);
                st.DirsRemoved++;
            }
        } catch (Exception ex) {
            st.Notes.Add("Не удалось удалить папку " + Path.GetFileName(dir) + ": " + ex.Message);
        }
    }

    static void DeleteDirIfEmpty(string dir, OpStats st) {
        try {
            if (Directory.Exists(dir) && !IsReparse(dir) && Directory.GetFileSystemEntries(dir).Length == 0) {
                Directory.Delete(dir, false);
                st.DirsRemoved++;
            }
        } catch {}
    }

    static string FormatMb(long bytes) {
        if (bytes <= 0) return "0 МБ";
        double mb = bytes / (1024.0 * 1024.0);
        if (mb < 0.1) return Math.Max(1, bytes / 1024) + " КБ";
        return mb.ToString("0.0") + " МБ";
    }

    static bool MatchesPrefix(string name, string[] prefixes) {
        for (int i = 0; i < prefixes.Length; i++) {
            if (name.StartsWith(prefixes[i], StringComparison.OrdinalIgnoreCase)) return true;
        }
        return false;
    }

    static bool MatchesTempFile(string name) {
        return name.StartsWith("orbit-tm-task-", StringComparison.OrdinalIgnoreCase) &&
               name.EndsWith(".xml", StringComparison.OrdinalIgnoreCase);
    }

    static string GetCurrentSid() {
        try {
            using (WindowsIdentity id = WindowsIdentity.GetCurrent()) {
                return id.User.Value;
            }
        } catch {
            return "";
        }
    }

    static List<string> QueryScheduledTasks() {
        List<string> names = new List<string>();
        try {
            ProcessStartInfo psi = new ProcessStartInfo("schtasks.exe", "/Query /FO CSV /NH");
            psi.UseShellExecute = false;
            psi.CreateNoWindow = true;
            psi.RedirectStandardOutput = true;
            psi.RedirectStandardError = true;
            using (Process p = Process.Start(psi)) {
                if (p == null) return names;
                string output = p.StandardOutput.ReadToEnd();
                p.WaitForExit(10000);
                string[] lines = output.Split(new char[] { '\r', '\n' }, StringSplitOptions.RemoveEmptyEntries);
                for (int i = 0; i < lines.Length; i++) {
                    string line = lines[i].Trim();
                    if (!line.StartsWith("\"")) continue;
                    int end = line.IndexOf('"', 1);
                    if (end <= 1) continue;
                    string taskName = line.Substring(1, end - 1).TrimStart('\\');
                    if (taskName.Length > 0 && !names.Contains(taskName)) names.Add(taskName);
                }
            }
        } catch {}
        return names;
    }

    static bool DeleteScheduledTask(string name, OpStats st) {
        try {
            ProcessStartInfo psi = new ProcessStartInfo("schtasks.exe", "/Delete /TN \"" + name + "\" /F");
            psi.UseShellExecute = false;
            psi.CreateNoWindow = true;
            psi.RedirectStandardOutput = true;
            psi.RedirectStandardError = true;
            using (Process p = Process.Start(psi)) {
                if (p == null) return false;
                p.WaitForExit(10000);
                if (p.ExitCode == 0) {
                    st.TasksRemoved++;
                    return true;
                }
            }
        } catch {}
        return false;
    }

    static bool IsOrbitFilesCommand(object value, string installDir) {
        string s = value as string;
        if (String.IsNullOrEmpty(s)) return false;
        string prefix = Path.GetFullPath(installDir).TrimEnd('\\') + "\\";
        return s.IndexOf(prefix + @"Files\", StringComparison.OrdinalIgnoreCase) >= 0 &&
               (s.IndexOf("OrbitFiles.exe", StringComparison.OrdinalIgnoreCase) >= 0 ||
                s.IndexOf("rustyfiles.exe", StringComparison.OrdinalIgnoreCase) >= 0);
    }

    static void FallbackRemoveFilesDefault(string installDir, OpStats st) {
        string[] shells = new string[] {
            @"Software\Classes\Directory\shell",
            @"Software\Classes\Drive\shell"
        };
        const string verb = "SmoothOrbit.Files";
        for (int i = 0; i < shells.Length; i++) {
            string shell = shells[i];
            string action = shell + "\\" + verb;
            string command = action + "\\command";
            try {
                using (RegistryKey sh = Registry.CurrentUser.OpenSubKey(shell, true)) {
                    if (sh == null) continue;
                    string cur = sh.GetValue("", null, RegistryValueOptions.DoNotExpandEnvironmentNames) as string;
                    bool active = String.Equals(cur, verb, StringComparison.OrdinalIgnoreCase);
                    using (RegistryKey key = Registry.CurrentUser.OpenSubKey(action, true))
                    using (RegistryKey cmd = Registry.CurrentUser.OpenSubKey(command, true)) {
                        if (key != null && cmd != null && IsOrbitFilesCommand(cmd.GetValue(""), installDir)) {
                            if (active) {
                                string oldVerb = key.GetValue("PreviousVerb") as string;
                                if (oldVerb == null) sh.DeleteValue("", false);
                                else sh.SetValue("", oldVerb);
                            }
                            cmd.DeleteValue("", false);
                            key.DeleteValue("PreviousVerb", false);
                            if ((key.GetValue("") as string) == "Orbit Files") key.DeleteValue("", false);
                            st.RegCleaned++;
                        }
                    }
                    string[] subPaths = new string[] { command, action };
                    for (int j = 0; j < subPaths.Length; j++) {
                        bool empty = false;
                        using (RegistryKey k = Registry.CurrentUser.OpenSubKey(subPaths[j])) {
                            empty = (k != null && k.ValueCount == 0 && k.SubKeyCount == 0);
                        }
                        if (empty) Registry.CurrentUser.DeleteSubKey(subPaths[j], false);
                    }
                }
            } catch {}
        }
    }

    static void CleanLegacyShellCommands(string installDir, OpStats st) {
        string[] paths = new string[] {
            @"Software\Classes\Directory\shell\open\command",
            @"Software\Classes\Folder\shell\open\command"
        };
        for (int i = 0; i < paths.Length; i++) {
            try {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(paths[i], true)) {
                    if (key != null && IsOrbitFilesCommand(key.GetValue(""), installDir)) {
                        key.DeleteValue("", false);
                        st.RegCleaned++;
                    }
                }
            } catch {}
        }
    }

    static bool HasTaskMgrSystemIntegration() {
        string launcher = Path.Combine(ProgFiles, @"Smooth Orbit\TaskManager\OrbitTaskMgrLauncher.exe");
        if (File.Exists(launcher)) return true;
        try {
            using (RegistryKey key = Registry.LocalMachine.OpenSubKey(TmIfeoKey)) {
                if (key != null) {
                    string dbg = key.GetValue("Debugger") as string;
                    if (!String.IsNullOrEmpty(dbg) && dbg.IndexOf("OrbitTaskMgrLauncher.exe", StringComparison.OrdinalIgnoreCase) >= 0) {
                        return true;
                    }
                }
            }
        } catch {}
        List<string> tasks = QueryScheduledTasks();
        for (int i = 0; i < tasks.Count; i++) {
            if (String.Equals(tasks[i], "SmoothOrbit-TaskManager-Warmup", StringComparison.OrdinalIgnoreCase)) return true;
        }
        return false;
    }

    static bool HasFilesDefaultIntegration() {
        string[] shells = new string[] {
            @"Software\Classes\Directory\shell",
            @"Software\Classes\Drive\shell"
        };
        for (int i = 0; i < shells.Length; i++) {
            try {
                using (RegistryKey sh = Registry.CurrentUser.OpenSubKey(shells[i])) {
                    if (sh != null && String.Equals(sh.GetValue("") as string, "SmoothOrbit.Files", StringComparison.OrdinalIgnoreCase)) {
                        return true;
                    }
                }
            } catch {}
        }
        return false;
    }

    static ScanInfo ScanSystem(string installDir, string programsDir, string profileDir, string tempDir, bool liveSystem) {
        ScanInfo info = new ScanInfo();
        info.Installed = Directory.Exists(installDir);
        if (info.Installed) info.ProgramBytes = MeasurePath(installDir);
        if (Directory.Exists(profileDir)) {
            info.ProfileBytes = MeasurePath(profileDir);
            string tools = Path.Combine(profileDir, "Tools");
            if (Directory.Exists(tools)) info.ToolsBytes = MeasurePath(tools);
        }

        for (int i = 0; i < LegacyRelativeFiles.Length; i++) {
            string f = Path.Combine(installDir, LegacyRelativeFiles[i]);
            if (File.Exists(f) && !IsReparse(f)) {
                info.LegacyCount++;
                info.LegacyBytes += MeasurePath(f);
            }
        }

        if (Directory.Exists(programsDir) && !IsReparse(programsDir)) {
            try {
                string[] dirs = Directory.GetDirectories(programsDir);
                for (int i = 0; i < dirs.Length; i++) {
                    string name = Path.GetFileName(dirs[i]);
                    if (MatchesPrefix(name, new string[] { "Orbit-stage-", "Orbit-backup-" }) && !IsReparse(dirs[i])) {
                        info.LegacyCount++;
                        info.LegacyBytes += MeasurePath(dirs[i]);
                    }
                }
            } catch {}
        }

        if (Directory.Exists(tempDir) && !IsReparse(tempDir)) {
            try {
                string[] dirs = Directory.GetDirectories(tempDir);
                for (int i = 0; i < dirs.Length; i++) {
                    string name = Path.GetFileName(dirs[i]);
                    if (MatchesPrefix(name, new string[] { "OrbitSetup-", "SmoothOrbit-" }) && !IsReparse(dirs[i])) {
                        info.LegacyCount++;
                        info.LegacyBytes += MeasurePath(dirs[i]);
                    }
                }
                string[] files = Directory.GetFiles(tempDir);
                for (int i = 0; i < files.Length; i++) {
                    string name = Path.GetFileName(files[i]);
                    if (MatchesTempFile(name) && !IsReparse(files[i])) {
                        info.LegacyCount++;
                        info.LegacyBytes += MeasurePath(files[i]);
                    }
                }
            } catch {}
        }

        if (liveSystem) {
            if (HasFilesDefaultIntegration()) info.Integrations.Add("Orbit Files");
            if (HasTaskMgrSystemIntegration()) info.Integrations.Add("Диспетчер задач");
            if (File.Exists(Path.Combine(profileDir, @"Tools\Everything-1.4.1.1032\Everything.exe"))) info.Integrations.Add("Everything");
            if (File.Exists(Path.Combine(installDir, "CPU-Temp.exe"))) info.Integrations.Add("CPU Temp");
            List<string> tasks = QueryScheduledTasks();
            bool hasQuick = false;
            for (int i = 0; i < tasks.Count; i++) {
                if (tasks[i].StartsWith("SmoothOrbit-QuickStart", StringComparison.OrdinalIgnoreCase)) hasQuick = true;
                if (tasks[i].StartsWith("SmoothOrbitCpu-", StringComparison.OrdinalIgnoreCase)) info.LegacyCount++;
            }
            if (hasQuick || Registry.GetValue(@"HKEY_CURRENT_USER\" + RunReg, "Smooth Orbit", null) != null) {
                info.Integrations.Add("Автозапуск");
            }
        }
        return info;
    }

    static void WriteCleanupLog(string profileDir, string actionName, OpStats st) {
        try {
            if (!Directory.Exists(profileDir)) return;
            string line = "[" + DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss") + "] " + actionName +
                ": файлов=" + st.FilesRemoved +
                ", папок=" + st.DirsRemoved +
                ", задач=" + st.TasksRemoved +
                ", реестр=" + st.RegCleaned +
                ", освобождено=" + FormatMb(st.BytesFreed);
            if (st.Notes.Count > 0) line += " | " + String.Join("; ", st.Notes.ToArray());
            File.AppendAllText(Path.Combine(profileDir, "cleanup.log"), line + Environment.NewLine, new UTF8Encoding(false));
        } catch {}
    }

    static OpStats CleanLegacy(string installDir, string programsDir, string profileDir, string tempDir, bool liveSystem) {
        OpStats st = new OpStats();

        for (int i = 0; i < LegacyRelativeFiles.Length; i++) {
            string f = Path.Combine(installDir, LegacyRelativeFiles[i]);
            if (File.Exists(f)) SafeDeleteFile(f, st);
        }

        if (Directory.Exists(programsDir) && !IsReparse(programsDir)) {
            string[] dirs = Directory.GetDirectories(programsDir);
            for (int i = 0; i < dirs.Length; i++) {
                string name = Path.GetFileName(dirs[i]);
                if (MatchesPrefix(name, new string[] { "Orbit-stage-", "Orbit-backup-" })) {
                    SafeDeleteDirRecursive(dirs[i], st);
                }
            }
        }

        if (Directory.Exists(tempDir) && !IsReparse(tempDir)) {
            string[] dirs = Directory.GetDirectories(tempDir);
            for (int i = 0; i < dirs.Length; i++) {
                string name = Path.GetFileName(dirs[i]);
                if (MatchesPrefix(name, new string[] { "OrbitSetup-", "SmoothOrbit-" })) {
                    SafeDeleteDirRecursive(dirs[i], st);
                }
            }
            string[] files = Directory.GetFiles(tempDir);
            for (int i = 0; i < files.Length; i++) {
                string name = Path.GetFileName(files[i]);
                if (MatchesTempFile(name)) {
                    SafeDeleteFile(files[i], st);
                }
            }
        }

        if (Directory.Exists(installDir) && !IsReparse(installDir)) {
            DeleteDirIfEmpty(Path.Combine(installDir, "Silky"), st);
            string searchDir = Path.Combine(installDir, "Search");
            if (Directory.Exists(searchDir) && !File.Exists(Path.Combine(searchDir, "Everything.exe"))) {
                DeleteDirIfEmpty(searchDir, st);
            }
            string tmDir = Path.Combine(installDir, "TaskManager");
            if (Directory.Exists(tmDir) && !File.Exists(Path.Combine(tmDir, "OrbitTaskManager.exe"))) {
                DeleteDirIfEmpty(tmDir, st);
            }
            string filesDir = Path.Combine(installDir, "Files");
            if (Directory.Exists(filesDir) &&
                !File.Exists(Path.Combine(filesDir, @"current\OrbitFiles.exe")) &&
                !File.Exists(Path.Combine(filesDir, "OrbitFiles.exe")) &&
                !Directory.Exists(Path.Combine(filesDir, "data"))) {
                DeleteDirIfEmpty(Path.Combine(filesDir, "current"), st);
                DeleteDirIfEmpty(filesDir, st);
            }
        }

        if (liveSystem) {
            List<string> tasks = QueryScheduledTasks();
            bool hasSidQuickStart = false;
            bool hasAnyQuickStart = false;
            for (int i = 0; i < tasks.Count; i++) {
                if (tasks[i].StartsWith("SmoothOrbit-QuickStart-", StringComparison.OrdinalIgnoreCase)) {
                    hasSidQuickStart = true;
                    hasAnyQuickStart = true;
                } else if (String.Equals(tasks[i], "SmoothOrbit-QuickStart", StringComparison.OrdinalIgnoreCase)) {
                    hasAnyQuickStart = true;
                }
            }
            if (hasSidQuickStart) {
                DeleteScheduledTask("SmoothOrbit-QuickStart", st);
            }
            if (hasAnyQuickStart) {
                try {
                    using (RegistryKey run = Registry.CurrentUser.OpenSubKey(RunReg, true)) {
                        if (run != null && run.GetValue("Smooth Orbit") != null) {
                            run.DeleteValue("Smooth Orbit", false);
                            st.RegCleaned++;
                        }
                    }
                } catch {}
            }
            for (int i = 0; i < tasks.Count; i++) {
                string t = tasks[i];
                if (t.StartsWith("SmoothOrbitCpu-", StringComparison.OrdinalIgnoreCase)) {
                    DeleteScheduledTask(t, st);
                } else if (String.Equals(t, "SmoothOrbit-Files-Warmup", StringComparison.OrdinalIgnoreCase)) {
                    if (!File.Exists(Path.Combine(installDir, @"Files\current\OrbitFiles.exe")) &&
                        !File.Exists(Path.Combine(installDir, @"Files\OrbitFiles.exe"))) {
                        DeleteScheduledTask(t, st);
                    }
                } else if (String.Equals(t, "SmoothOrbit-TaskManager-Warmup", StringComparison.OrdinalIgnoreCase)) {
                    if (!File.Exists(Path.Combine(installDir, @"TaskManager\OrbitTaskManager.exe")) &&
                        !File.Exists(Path.Combine(ProgFiles, @"Smooth Orbit\TaskManager\OrbitTaskManager.exe"))) {
                        DeleteScheduledTask(t, st);
                    }
                }
            }
            CleanLegacyShellCommands(installDir, st);
        }

        WriteCleanupLog(profileDir, "CleanLegacy", st);
        return st;
    }

    static int RunTool(string exe, string args, int timeoutMs) {
        try {
            ProcessStartInfo psi = new ProcessStartInfo(exe, args);
            psi.UseShellExecute = false;
            psi.CreateNoWindow = true;
            psi.WorkingDirectory = Path.GetDirectoryName(exe);
            using (Process p = Process.Start(psi)) {
                if (p == null) return 1;
                if (!p.WaitForExit(timeoutMs)) return -1;
                return p.ExitCode;
            }
        } catch (Win32Exception ex) {
            if (ex.NativeErrorCode == 1223) return 1223;
            return 1;
        } catch {
            return 1;
        }
    }

    static void StopProcessesUnder(string dir, int selfPid) {
        if (String.IsNullOrEmpty(dir) || !Directory.Exists(dir)) return;
        string prefix = Path.GetFullPath(dir).TrimEnd('\\') + "\\";
        Process[] procs = Process.GetProcesses();
        for (int i = 0; i < procs.Length; i++) {
            Process p = procs[i];
            try {
                if (p.Id == selfPid) continue;
                string fn = p.MainModule != null ? p.MainModule.FileName : null;
                if (!String.IsNullOrEmpty(fn) && Path.GetFullPath(fn).StartsWith(prefix, StringComparison.OrdinalIgnoreCase)) {
                    p.Kill();
                    p.WaitForExit(3000);
                }
            } catch {}
            finally { p.Dispose(); }
        }
    }

    static void DeleteProfileTools(string profileDir, OpStats st) {
        string tools = Path.Combine(profileDir, "Tools");
        if (!Directory.Exists(tools) || IsReparse(tools)) return;
        string[] subs = Directory.GetDirectories(tools);
        for (int i = 0; i < subs.Length; i++) {
            string name = Path.GetFileName(subs[i]);
            if (String.Equals(name, "Everything-1.4.1.1032", StringComparison.OrdinalIgnoreCase) ||
                MatchesPrefix(name, new string[] { "syncthing-windows-amd64-", "Incy-" })) {
                SafeDeleteDirRecursive(subs[i], st);
            }
        }
        DeleteDirIfEmpty(tools, st);
    }

    static OpStats FullUninstall(string installDir, string programsDir, string profileDir, string tempDir, bool removeTools, bool removeProfile, bool liveSystem) {
        OpStats st = new OpStats();
        int selfPid = Process.GetCurrentProcess().Id;

        if (liveSystem) {
            string smoothExe = Path.Combine(installDir, "smooth.exe");
            string toolsExe = Path.Combine(installDir, "OrbitTools.exe");

            if (File.Exists(smoothExe)) {
                RunTool(smoothExe, "--quit", 4000);
                System.Threading.Thread.Sleep(600);
                RunTool(smoothExe, "--restore", 4000);
            }

            if (File.Exists(toolsExe)) {
                RunTool(toolsExe, "files-default-off", 10000);
            }
            FallbackRemoveFilesDefault(installDir, st);

            if (HasTaskMgrSystemIntegration() && File.Exists(toolsExe)) {
                int rc = RunTool(toolsExe, "taskmgr-system-off", 30000);
                if (rc != 0) st.Notes.Add("Снятие интеграции Диспетчера задач пропущено (отказ UAC или код " + rc + ").");
            }

            string evExe = Path.Combine(profileDir, @"Tools\Everything-1.4.1.1032\Everything.exe");
            if (File.Exists(evExe) && File.Exists(toolsExe)) {
                int rc = RunTool(toolsExe, "search-unservice", 30000);
                if (rc != 0) st.Notes.Add("Удаление службы Everything пропущено (отказ UAC или код " + rc + ").");
            }

            string cpuExe = Path.Combine(installDir, "CPU-Temp.exe");
            if (File.Exists(cpuExe)) {
                int rc = RunTool(cpuExe, "--uninstall", 30000);
                if (rc != 0) st.Notes.Add("Удаление CPU Temp пропущено (отказ UAC или код " + rc + ").");
            }

            if ((File.Exists(Path.Combine(installDir, "incy.enabled")) ||
                 Directory.Exists(Path.Combine(profileDir, @"Tools\Incy-3.9.12"))) && File.Exists(toolsExe)) {
                RunTool(toolsExe, "unlink-vpn", 10000);
            }

            StopProcessesUnder(installDir, selfPid);
            if (removeTools || removeProfile) {
                StopProcessesUnder(Path.Combine(profileDir, "Tools"), selfPid);
            }

            string sid = GetCurrentSid();
            List<string> tasks = QueryScheduledTasks();
            for (int i = 0; i < tasks.Count; i++) {
                string t = tasks[i];
                if (String.Equals(t, "SmoothOrbit-QuickStart", StringComparison.OrdinalIgnoreCase) ||
                    (sid.Length > 0 && String.Equals(t, "SmoothOrbit-QuickStart-" + sid, StringComparison.OrdinalIgnoreCase)) ||
                    String.Equals(t, "SmoothOrbit-Files-Warmup", StringComparison.OrdinalIgnoreCase) ||
                    String.Equals(t, "SmoothOrbit-TaskManager-Warmup", StringComparison.OrdinalIgnoreCase) ||
                    (sid.Length > 0 && String.Equals(t, "SmoothOrbit-CPU-" + sid, StringComparison.OrdinalIgnoreCase)) ||
                    t.StartsWith("SmoothOrbitCpu-", StringComparison.OrdinalIgnoreCase)) {
                    DeleteScheduledTask(t, st);
                }
            }

            string lnk = Path.Combine(AppData, @"Microsoft\Windows\Start Menu\Programs\Smooth Orbit.lnk");
            if (File.Exists(lnk)) SafeDeleteFile(lnk, st);

            try {
                using (RegistryKey run = Registry.CurrentUser.OpenSubKey(RunReg, true)) {
                    if (run != null && run.GetValue("Smooth Orbit") != null) { run.DeleteValue("Smooth Orbit", false); st.RegCleaned++; }
                }
                using (RegistryKey app = Registry.CurrentUser.OpenSubKey(ApprovedReg, true)) {
                    if (app != null && app.GetValue("Smooth Orbit") != null) { app.DeleteValue("Smooth Orbit", false); st.RegCleaned++; }
                }
                Registry.CurrentUser.DeleteSubKeyTree(UninstallReg, false);
                st.RegCleaned++;
            } catch {}
        }

        OpStats leg = CleanLegacy(installDir, programsDir, profileDir, tempDir, liveSystem);
        st.FilesRemoved += leg.FilesRemoved;
        st.DirsRemoved += leg.DirsRemoved;
        st.TasksRemoved += leg.TasksRemoved;
        st.RegCleaned += leg.RegCleaned;
        st.BytesFreed += leg.BytesFreed;
        for (int i = 0; i < leg.Notes.Count; i++) st.Notes.Add(leg.Notes[i]);

        if (removeProfile) {
            SafeDeleteDirRecursive(profileDir, st);
        } else if (removeTools) {
            DeleteProfileTools(profileDir, st);
        }

        if (Directory.Exists(installDir) && !IsReparse(installDir)) {
            string selfPath = "";
            try { selfPath = Path.GetFullPath(Asm.Location); } catch {}
            string fullInstall = Path.GetFullPath(installDir).TrimEnd('\\');
            bool insideInstall = selfPath.StartsWith(fullInstall + "\\", StringComparison.OrdinalIgnoreCase);

            if (!insideInstall) {
                SafeDeleteDirRecursive(installDir, st);
            } else {
                // Remove everything except the running uninstaller executable, then schedule delayed self-delete.
                string[] entries = Directory.GetFileSystemEntries(installDir);
                for (int i = 0; i < entries.Length; i++) {
                    string entry = entries[i];
                    if (String.Equals(Path.GetFullPath(entry), selfPath, StringComparison.OrdinalIgnoreCase)) continue;
                    if (Directory.Exists(entry)) SafeDeleteDirRecursive(entry, st);
                    else SafeDeleteFile(entry, st);
                }
                bool safeTarget = fullInstall.EndsWith(@"\Programs\SmoothOrbit", StringComparison.OrdinalIgnoreCase);
                if (safeTarget && !IsReparse(fullInstall)) {
                    try {
                        ProcessStartInfo cmd = new ProcessStartInfo("cmd.exe",
                            "/C ping -n 4 127.0.0.1 >nul & rmdir /s /q \"" + fullInstall + "\"");
                        cmd.UseShellExecute = false;
                        cmd.CreateNoWindow = true;
                        cmd.WorkingDirectory = Path.GetTempPath();
                        Process.Start(cmd);
                        st.DirsRemoved++;
                    } catch (Exception ex) {
                        st.Notes.Add("Не удалось запланировать удаление папки программы: " + ex.Message);
                    }
                }
            }
        }

        if (!removeProfile) WriteCleanupLog(profileDir, "FullUninstall", st);
        return st;
    }

    static void Capture(string path, double scale) {
        win.UpdateLayout();
        RenderTargetBitmap bitmap = new RenderTargetBitmap(
            (int)(win.ActualWidth * scale),
            (int)(win.ActualHeight * scale),
            96 * scale,
            96 * scale,
            PixelFormats.Pbgra32);
        bitmap.Render(win);
        PngBitmapEncoder enc = new PngBitmapEncoder();
        enc.Frames.Add(BitmapFrame.Create(bitmap));
        using (FileStream file = File.Create(path)) {
            enc.Save(file);
        }
    }

    [STAThread] static int Main(string[] args) {
        try {
            if (args.Length == 2 && (args[0] == "--test-clean" || args[0] == "--test-uninstall" || args[0] == "--test-uninstall-full")) {
                string root = Path.GetFullPath(args[1]);
                string programsDir = Path.Combine(root, "Programs");
                string installDir = Path.Combine(programsDir, "SmoothOrbit");
                string profileDir = Path.Combine(root, "Profile");
                string tempDir = Path.Combine(root, "Temp");
                OpStats res;
                if (args[0] == "--test-clean") {
                    res = CleanLegacy(installDir, programsDir, profileDir, tempDir, false);
                } else if (args[0] == "--test-uninstall") {
                    res = FullUninstall(installDir, programsDir, profileDir, tempDir, true, false, false);
                } else {
                    res = FullUninstall(installDir, programsDir, profileDir, tempDir, true, true, false);
                }
                Console.WriteLine("FILES=" + res.FilesRemoved + " DIRS=" + res.DirsRemoved + " BYTES=" + res.BytesFreed + " NOTES=" + res.Notes.Count);
                return 0;
            }

            string defPrograms = Path.Combine(LocalApp, "Programs");
            string defInstall = Path.Combine(defPrograms, "SmoothOrbit");
            string defProfile = Path.Combine(LocalApp, "SmoothOrbit");
            string defTemp = Path.GetTempPath();
            bool preview = args.Length == 2 && args[0] == "--preview";

            using (Stream stream = Resource("layout")) {
                win = (Window)XamlReader.Load(stream);
            }
            BitmapImage mark = new BitmapImage();
            mark.BeginInit();
            mark.CacheOption = BitmapCacheOption.OnLoad;
            mark.StreamSource = Resource("logo");
            mark.EndInit();
            Get<Image>("Mark").Source = mark;

            RadioButton modeClean = Get<RadioButton>("ModeClean");
            RadioButton modeUninstall = Get<RadioButton>("ModeUninstall");
            CheckBox optTools = Get<CheckBox>("OptRemoveTools");
            CheckBox optProfile = Get<CheckBox>("OptRemoveProfile");
            TextBlock scanSummary = Get<TextBlock>("ScanSummary");
            TextBlock scanDetails = Get<TextBlock>("ScanDetails");
            TextBlock status = Get<TextBlock>("Status");
            Button go = Get<Button>("Go");
            Button dismiss = Get<Button>("Dismiss");
            System.Windows.Controls.Primitives.UniformGrid cards = Get<System.Windows.Controls.Primitives.UniformGrid>("Cards");

            Rect desktop = SystemParameters.WorkArea;
            win.Height = Math.Min(win.Height, desktop.Height - 24);
            win.Width = Math.Min(win.Width, desktop.Width - 24);
            win.SizeChanged += delegate {
                bool narrow = win.ActualWidth < 540;
                cards.Columns = narrow ? 1 : 2;
                modeClean.Margin = narrow ? new Thickness(0, 0, 0, 5) : new Thickness(0, 0, 5, 0);
                modeUninstall.Margin = narrow ? new Thickness(0, 5, 0, 0) : new Thickness(5, 0, 0, 0);
            };

            ScanInfo info;
            if (preview) {
                info = new ScanInfo();
                info.Installed = true;
                info.ProgramBytes = 214L * 1024 * 1024;
                info.ProfileBytes = 42L * 1024 * 1024;
                info.ToolsBytes = 38L * 1024 * 1024;
                info.LegacyCount = 6;
                info.LegacyBytes = 84L * 1024 * 1024;
                info.Integrations.Add("Orbit Files");
                info.Integrations.Add("Диспетчер задач");
                info.Integrations.Add("Автозапуск");
            } else {
                info = ScanSystem(defInstall, defPrograms, defProfile, defTemp, true);
            }

            if (info.Installed) {
                scanSummary.Text = "Найдена установка Smooth Orbit · " + FormatMb(info.ProgramBytes);
            } else {
                scanSummary.Text = "Активная установка Smooth Orbit не найдена";
            }
            string details = "Остатки старых версий: " + info.LegacyCount + " (" + FormatMb(info.LegacyBytes) + ")" +
                "  ·  Профиль: " + FormatMb(info.ProfileBytes);
            if (info.Integrations.Count > 0) {
                details += "\nАктивные интеграции: " + String.Join(", ", info.Integrations.ToArray());
            } else {
                details += "\nАктивные системные интеграции не обнаружены.";
            }
            scanDetails.Text = details;

            Action refresh = delegate {
                bool isFull = modeUninstall.IsChecked == true;
                optTools.IsEnabled = isFull;
                optProfile.IsEnabled = isFull;
                if (isFull) {
                    go.Content = "Удалить Smooth Orbit";
                    status.Text = "Панель задач Windows вернётся автоматически. Настройки сохранятся, если не включать их удаление.";
                } else {
                    optTools.IsChecked = false;
                    optProfile.IsChecked = false;
                    go.Content = info.LegacyCount > 0
                        ? "Очистить старый мусор (~" + FormatMb(info.LegacyBytes) + ")"
                        : "Проверить и очистить мусор";
                    status.Text = "Удалит только устаревшие файлы и задачи старых версий. Текущая установка останется рабочей.";
                }
            };

            modeClean.Checked += delegate { refresh(); };
            modeUninstall.Checked += delegate {
                optTools.IsChecked = true;
                refresh();
            };
            refresh();

            bool busy = false;
            win.Closing += delegate(object s, CancelEventArgs e) { e.Cancel = busy; };
            dismiss.Click += delegate { win.Close(); };
            win.KeyDown += delegate(object s, System.Windows.Input.KeyEventArgs e) {
                if (e.Key == System.Windows.Input.Key.Escape && !busy) win.Close();
            };
            Get<DockPanel>("Heading").MouseLeftButtonDown += delegate(object s, System.Windows.Input.MouseButtonEventArgs e) {
                if (e.ButtonState == System.Windows.Input.MouseButtonState.Pressed) win.DragMove();
            };

            go.Click += async delegate {
                if (busy) return;
                bool isFull = modeUninstall.IsChecked == true;
                bool remTools = optTools.IsChecked == true;
                bool remProfile = optProfile.IsChecked == true;

                if (isFull) {
                    string warn = "Полностью удалить Smooth Orbit с этого компьютера?\nПанель задач Windows и системные интеграции будут восстановлены.";
                    if (remProfile) warn += "\n\nВнимание: настройки, заметки и списки (config.toml) также будут удалены.";
                    if (MessageBox.Show(win, warn, "Smooth Orbit", MessageBoxButton.YesNo, MessageBoxImage.Question, MessageBoxResult.No) != MessageBoxResult.Yes) {
                        return;
                    }
                }

                busy = true;
                dismiss.IsEnabled = go.IsEnabled = Get<StackPanel>("Body").IsEnabled = false;
                go.Content = isFull ? "Удаление…" : "Очистка…";
                status.Text = isFull
                    ? "Останавливаем процессы, возвращаем панель задач и снимаем интеграции."
                    : "Удаляем устаревшие модули, временные папки и лишние задачи.";
                Get<ProgressBar>("Progress").Visibility = Visibility.Visible;

                try {
                    OpStats res = await Task.Run(delegate {
                        if (isFull) return FullUninstall(defInstall, defPrograms, defProfile, defTemp, remTools, remProfile, true);
                        return CleanLegacy(defInstall, defPrograms, defProfile, defTemp, true);
                    });
                    busy = false;
                    Get<ProgressBar>("Progress").Visibility = Visibility.Collapsed;
                    string msg = (isFull ? "Smooth Orbit удалён." : "Очистка завершена.") +
                        "\n\nУдалено файлов: " + res.FilesRemoved +
                        "\nУдалено папок: " + res.DirsRemoved +
                        "\nСнято задач: " + res.TasksRemoved +
                        "\nОсвобождено: " + FormatMb(res.BytesFreed);
                    if (res.Notes.Count > 0) {
                        msg += "\n\nЗамечания:\n- " + String.Join("\n- ", res.Notes.ToArray());
                    }
                    MessageBox.Show(win, msg, "Smooth Orbit", MessageBoxButton.OK, MessageBoxImage.Information);
                    win.Close();
                } catch (Exception ex) {
                    busy = false;
                    Get<ProgressBar>("Progress").Visibility = Visibility.Collapsed;
                    dismiss.IsEnabled = go.IsEnabled = Get<StackPanel>("Body").IsEnabled = true;
                    refresh();
                    MessageBox.Show(win, ex.Message, "Smooth Orbit", MessageBoxButton.OK, MessageBoxImage.Warning);
                }
            };

            if (preview) {
                win.WindowStartupLocation = WindowStartupLocation.Manual;
                win.Left = -10000;
                win.Top = -10000;
                win.ShowInTaskbar = false;
                win.Show();
                Capture(args[1] + ".png", 1.25);
                win.Close();
                return 0;
            }

            win.ShowDialog();
            return 0;
        } catch (Exception e) {
            if (args.Length == 0) MessageBox.Show(e.Message, "Smooth Orbit");
            else Console.Error.WriteLine(e.Message);
            return 1;
        }
    }
}
