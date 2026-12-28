using HaloBattery.Core.Abstractions;
using HaloBattery.Core.Config;
using HaloBattery.Core.History;
using HaloBattery.Core.Providers;
using HaloBattery.Core.Scheduling;
using System.IO;
using System.Text.Json;

internal static class Battery
{
    static Mutex? Acquire(bool test)
    {
        // A previous Orbit worker may still be flushing history after a quick toggle.
        for (int attempt = 0; attempt < 18; attempt++)
        {
            var lease = new Mutex(false, test ? null : @"Global\HaloBattery_single_instance", out bool available);
            if (available) return lease;
            lease.Dispose();
            Thread.Sleep(200);
        }
        return null;
    }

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
        using var lease = Acquire(test);
        if (lease == null) return;
        var history = new BatteryHistory(Path.Combine(path, "history.json"));
        var day = new DayHistory(Path.Combine(path, "day-history.json"));
        history.Load();
        day.Load(Now);
        var providers = ProviderRegistry.Create(new() { DisabledProviders = ProviderPolicy.Disabled(ConfigStore.CreateDefaults()) });
        using var polls = new PollingCoordinator(providers.Select(p => new PollRegistration(p, TimeSpan.FromSeconds(10))));
        if (test)
        {
            if (providers.Count < 10) throw new Exception("Missing battery providers");
            Publish([new DeviceStatus("test", "Mouse", 73)]);
            return;
        }

        // A provider can publish between scheduled polls. Keep each device's
        // latest fresh reading until the single history writer consumes it.
        var fresh = new System.Collections.Concurrent.ConcurrentDictionary<string, (long revision, DeviceStatus device)>();
        var lastCharging = new Dictionary<string, bool>();
        polls.Updated += snapshot =>
        {
            foreach (var d in snapshot.Statuses)
                if (snapshot.FreshKeys.Contains(d.Key) && !d.PollingStale && !d.PollingPaused && !d.IsLevelPending)
                    fresh.AddOrUpdate(d.Key, (snapshot.Revision, d), (_, prior) =>
                        prior.revision > snapshot.Revision ? prior : (snapshot.Revision, d));
        };
        // EOF means Orbit shut down or crashed.
        var input = Task.Run(() => Console.ReadLine());
        long published = -1;
        long last = 0;
        try
        {
            while (true)
            {
                if (polls.HasDueReader()) await polls.PollOnceAsync();
                bool forceSave = false;
                foreach (var key in fresh.Keys)
                {
                    if (!fresh.TryRemove(key, out var item)) continue;
                    var d = item.device;
                    if (d.ChargingKnown)
                    {
                        if (lastCharging.TryGetValue(d.Key, out bool wasCharging) && wasCharging != d.Charging)
                            forceSave = true;
                        lastCharging[d.Key] = d.Charging;
                    }
                    history.Record(d.Key, d.Level, d.Charging, d.Online, Now, d.IsCoarseReading);
                    day.Observe(d, Now, d.Asleep);
                }
                history.Save(forceSave);
                day.Save(forceSave, Now);
                var current = polls.Snapshot;
                if (published != current.Revision || (long)Now - last >= 30)
                {
                    Publish(current.Statuses);
                    published = current.Revision;
                    last = (long)Now;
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
