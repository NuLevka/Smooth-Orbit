using HaloBattery.Core.Abstractions;
using HaloBattery.Core.Config;
using HaloBattery.Core.History;
using HaloBattery.Core.Providers;
using HaloBattery.Core.Scheduling;
using System.IO;
using System.Text.Json;

internal static class Battery
{
    static double Now => DateTimeOffset.UtcNow.ToUnixTimeMilliseconds() / 1000d;

    static object Reading(DeviceStatus device, BatteryHistory history)
    {
        var d = device.WithPowerState();
        return new {
            key = d.Key, name = d.Name, level = d.Level, charging = d.Charging, full = d.Full,
            online = d.Online, asleep = d.Asleep, kind = d.Kind, charging_known = d.ChargingKnown,
            polling_stale = d.PollingStale, approx = d.Approx,
            seconds_left = d.Charging || !d.Online || !d.ChargingKnown || d.IsCoarseReading
                ? null : history.SecondsLeft(d.Key, d.Level)
        };
    }

    public static async Task Run(string path, bool test)
    {
        Directory.CreateDirectory(path);
        using var lease = new Mutex(false, test ? null : @"Global\HaloBattery_single_instance", out bool available);
        if (!available) return;
        var history = new BatteryHistory(Path.Combine(path, "history.json"));
        var day = new DayHistory(Path.Combine(path, "day-history.json"));
        history.Load();
        day.Load(Now);
        var providers = ProviderRegistry.Create(new() { DisabledProviders = ProviderPolicy.Disabled(ConfigStore.CreateDefaults()) });
        using var polls = new PollingCoordinator(providers.Select(p => new PollRegistration(p, TimeSpan.FromSeconds(15))));
        if (test)
        {
            if (providers.Count < 10) throw new Exception("Missing battery providers");
            Publish([new DeviceStatus("test", "Mouse", 73)]);
            return;
        }

        // EOF means Orbit shut down or crashed. The parent owns this pipe.
        var input = Task.Run(() => Console.ReadLine());
        try
        {
            while (true)
            {
                if (polls.HasDueReader())
                {
                    var snapshot = await polls.PollOnceAsync();
                    foreach (var d in snapshot.Statuses)
                    {
                        if (!snapshot.FreshKeys.Contains(d.Key) || d.PollingStale || d.PollingPaused || d.IsLevelPending) continue;
                        history.Record(d.Key, d.Level, d.Charging, d.Online, Now, d.IsCoarseReading);
                        day.Observe(d, Now, d.Asleep);
                    }
                    history.Save();
                    day.Save(false, Now);
                    Publish(snapshot.Statuses);
                }
                if (await Task.WhenAny(input, Task.Delay(1000)) != input) continue;
                if (await input != "refresh") break;
                polls.RequestRefresh();
                input = Task.Run(() => Console.ReadLine());
            }
        }
        finally { history.Save(true); day.Save(true, Now); }

        void Publish(IEnumerable<DeviceStatus> devices)
        {
            string target = Path.Combine(path, "status.json");
            var value = new { running = true, updated_unix = (long)Now, devices = devices.Select(d => Reading(d, history)) };
            File.WriteAllBytes(target + ".tmp", JsonSerializer.SerializeToUtf8Bytes(value));
            File.Move(target + ".tmp", target, true);
        }
    }
}
