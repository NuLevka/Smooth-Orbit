using Microsoft.Data.Sqlite;
using System.Diagnostics;
using System.IO;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;

internal static class Servers
{
    record Row(string Id, string Name, string Address, int Port);
    static string Local => Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    static string Prefs => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "incy", "preferences.json");

    static List<Row> Load(string path)
    {
        var builder = new SqliteConnectionStringBuilder { DataSource = path, Mode = SqliteOpenMode.ReadOnly, Pooling = false, DefaultTimeout = 2 };
        using var db = new SqliteConnection(builder.ToString());
        db.Open();
        using var cmd = db.CreateCommand();
        cmd.CommandText = "SELECT id,name,address,port FROM servers ORDER BY orderIndex";
        using var reader = cmd.ExecuteReader();
        var rows = new List<Row>();
        while (reader.Read()) rows.Add(new(reader.GetString(0), reader.GetString(1), reader.GetString(2), reader.GetInt32(3)));
        return rows;
    }

    static void Replace(byte[] expected, byte[] replacement)
    {
        var temp = Prefs + "." + Guid.NewGuid().ToString("N");
        try
        {
            File.WriteAllBytes(temp, replacement);
            if (!File.ReadAllBytes(Prefs).SequenceEqual(expected)) throw new IOException("Incy preferences changed");
            File.Replace(temp, Prefs, null);
        }
        finally { File.Delete(temp); }
    }

    static byte[] Select(byte[] original, string id)
    {
        if (!Guid.TryParseExact(id, "D", out _)) throw new InvalidDataException();
        var text = Encoding.UTF8.GetString(original);
        var matches = Regex.Matches(text, @"""selectedServerId""\s*:\s*""([a-fA-F0-9-]{36})""");
        if (matches.Count != 1) throw new InvalidDataException();
        var value = matches[0].Groups[1];
        var updated = text.Remove(value.Index, value.Length).Insert(value.Index, id);
        if (JsonSerializer.Deserialize<JsonElement>(updated.TrimStart('\uFEFF')).GetProperty("selectedServerId").GetString() != id)
            throw new InvalidDataException();
        return Encoding.UTF8.GetBytes(updated);
    }

    static async Task<string> Switch(string id)
    {
        var path = Path.Combine(Local, "SmoothOrbit", "incy-path.txt");
        var exe = File.Exists(path) ? File.ReadAllText(path).Trim() : Path.Combine(Local, "Programs", "INCY", "incy.exe");
        if (!File.Exists(exe) || !Guid.TryParseExact(id, "D", out _)) throw new InvalidDataException();
        void Launch(string command)
        {
            using var child = Process.Start(new ProcessStartInfo(exe, "incy://" + command) { UseShellExecute = false, CreateNoWindow = true });
            if (child == null) throw new IOException();
        }
        if (Process.GetProcessesByName("incy").Length > 0)
        {
            Launch("close");
            for (int i = 0; i < 16 && Process.GetProcessesByName("incy").Length > 0; i++) await Task.Delay(450);
            if (Process.GetProcessesByName("incy").Length > 0) return "Incy не закрылся. Выйди через трей и повтори";
        }
        var original = File.ReadAllBytes(Prefs);
        var updated = Select(original, id);
        Replace(original, updated);
        try { Launch("connect"); }
        catch { Replace(updated, original); throw; }
        for (int i = 0; i < 24; i++)
        {
            await Task.Delay(500);
            var prefs = JsonSerializer.Deserialize<JsonElement>(File.ReadAllText(Prefs));
            if (prefs.TryGetProperty("lastConnectedServerId", out var last) && last.GetString() == id &&
                prefs.GetProperty("selectedServerId").GetString() == id) return "Сервер выбран · проверь статус VPN";
        }
        return "Подключение не подтверждено";
    }

    public static async Task Run(string action)
    {
        var rows = Load(Path.Combine(Local, "incy", "incy.db"));
        string note = "";
        if (action is not ("list" or "ping"))
        {
            if (!rows.Any(r => r.Id == action)) throw new InvalidDataException();
            note = await Switch(action);
        }
        var selected = JsonSerializer.Deserialize<JsonElement>(File.ReadAllText(Prefs)).GetProperty("selectedServerId").GetString();
        int[] ms = new int[rows.Count];
        if (action == "ping")
        {
            await Parallel.ForEachAsync(Enumerable.Range(0, rows.Count), new ParallelOptions { MaxDegreeOfParallelism = 8 }, async (i, _) =>
            {
                try
                {
                    using var socket = new TcpClient();
                    using var timeout = new CancellationTokenSource(1600);
                    var watch = Stopwatch.StartNew();
                    await socket.ConnectAsync(rows[i].Address, rows[i].Port, timeout.Token);
                    ms[i] = Math.Max(1, (int)watch.ElapsedMilliseconds);
                }
                catch { ms[i] = -1; }
            });
        }
        var result = Enumerable.Range(0, rows.Count).OrderBy(i => rows[i].Id != selected).ThenBy(i => ms[i] < 0).ThenBy(i => ms[i])
            .Select(i => new object[] { rows[i].Id, rows[i].Name, ms[i], rows[i].Id == selected });
        Console.WriteLine(JsonSerializer.Serialize(new object[] { result, note }));
    }

    public static void Test()
    {
        string id = Guid.NewGuid().ToString();
        if (!Encoding.UTF8.GetString(Select(Encoding.UTF8.GetBytes("{\"selectedServerId\":\"" + Guid.Empty + "\"}"), id)).Contains(id))
            throw new InvalidDataException();
        string file = Path.GetTempFileName();
        try
        {
            using (var db = new SqliteConnection(new SqliteConnectionStringBuilder { DataSource = file, Pooling = false }.ToString()))
            {
                db.Open();
                using var cmd = db.CreateCommand();
                cmd.CommandText = "CREATE TABLE servers (id,name,address,port,orderIndex); INSERT INTO servers VALUES ('a','Example','localhost',443,0)";
                cmd.ExecuteNonQuery();
            }
            if (Load(file).Single().Port != 443) throw new InvalidDataException();
        }
        finally { File.Delete(file); }
    }
}
