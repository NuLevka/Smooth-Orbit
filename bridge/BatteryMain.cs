using System.Text;

Console.InputEncoding = new UTF8Encoding(false);
Console.OutputEncoding = new UTF8Encoding(false);
if (args is ["--battery" or "--battery-test", var profile]) {
    await Battery.Run(profile, args[0] == "--battery-test");
    return;
}
if (args is ["--servers", var action]) {
    await Servers.Run(action);
    return;
}
if (args is ["--servers-test"]) {
    Servers.Test();
    return;
}
Environment.ExitCode = 2;
