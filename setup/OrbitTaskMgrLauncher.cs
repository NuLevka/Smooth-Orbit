using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using Microsoft.Win32;

[assembly: AssemblyTitle("Orbit Task Manager Launcher")]
[assembly: AssemblyProduct("Smooth Orbit")]
[assembly: AssemblyCompany("Nulevka")]
[assembly: AssemblyDescription("Smooth Orbit Task Manager IFEO Launcher")]
[assembly: AssemblyCopyright("Copyright (c) 2026 Nulevka (GPL-3.0)")]
[assembly: AssemblyVersion("1.7.4.0")]
[assembly: AssemblyFileVersion("1.7.4.0")]

static class Program
{
    const string IfeoKey = @"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe";

    [STAThread]
    static int Main(string[] args)
    {
        try
        {
            string dir = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location) ?? "";
            string target = Path.Combine(dir, "OrbitTaskManager.exe");
            if (File.Exists(target))
            {
                // Ignore trailing IFEO arguments (e.g. "C:\Windows\system32\taskmgr.exe").
                Process.Start(new ProcessStartInfo(target)
                {
                    UseShellExecute = false,
                    WorkingDirectory = dir
                });
                return 0;
            }

            // Self-healing fallback: clear the IFEO Debugger value before starting Windows Task Manager to avoid loops.
            bool removed = false;
            try
            {
                using (var key = Registry.LocalMachine.OpenSubKey(IfeoKey, true))
                {
                    if (key != null)
                    {
                        var cur = key.GetValue("Debugger") as string;
                        if (cur != null && cur.IndexOf("OrbitTaskMgrLauncher.exe", StringComparison.OrdinalIgnoreCase) >= 0)
                        {
                            key.DeleteValue("Debugger", false);
                            removed = true;
                        }
                    }
                }
            }
            catch { }

            if (removed)
            {
                string sysTm = Path.Combine(Environment.SystemDirectory, "taskmgr.exe");
                if (File.Exists(sysTm))
                {
                    Process.Start(new ProcessStartInfo(sysTm) { UseShellExecute = true });
                    return 0;
                }
            }
            return 1;
        }
        catch
        {
            return 1;
        }
    }
}
