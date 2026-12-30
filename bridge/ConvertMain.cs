using System.Globalization;
using System.IO;
using System.Text;
using System.Text.Json;
using Circularity;
using Circularity.Engine;

if (args is ["--peek" or "--paste", var filePath]) {
    FileTools.Run(args[0], filePath);
    return;
}
if (args is ["--pdf-test", var pdfPath]) {
    var image = await FileTools.PdfCover(pdfPath);
    Console.WriteLine($"{image.PixelWidth}x{image.PixelHeight}");
    return;
}

Console.InputEncoding = new UTF8Encoding(false);
Console.OutputEncoding = new UTF8Encoding(false);
var outputs = new List<string>();

static Dictionary<string, string> ParseParams(string spec) {
    var map = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
    foreach (var part in spec.Split(':', StringSplitOptions.RemoveEmptyEntries)) {
        var idx = part.IndexOf('=');
        if (idx <= 0 || idx == part.Length - 1) continue;
        map[part[..idx].Trim()] = part[(idx + 1)..].Trim();
    }
    return map;
}

static string ReserveOutputPath(string sourceFile, string ext, string? suffix) {
    var dir = Path.GetDirectoryName(sourceFile)!;
    var stem = Path.GetFileNameWithoutExtension(sourceFile);
    var tag = string.IsNullOrEmpty(suffix) ? "" : $" ({suffix})";
    for (int i = 0; ; i++) {
        var candidate = Path.Combine(dir, $"{stem}{tag}{(i == 0 ? "" : " (" + i + ")")}.{ext}");
        try {
            using var f = new FileStream(candidate, FileMode.CreateNew, FileAccess.Write);
            return candidate;
        } catch (IOException) when (i < 999 && File.Exists(candidate)) { }
    }
}

try {
    var files = JsonSerializer.Deserialize<string[]>(Console.In.ReadToEnd().TrimStart('\uFEFF'))!;
    if (files.Length == 0 || args.Length != 1) throw new Exception("Нет файлов");
    foreach (var f in files) {
        if (!Path.IsPathFullyQualified(f) || !File.Exists(f))
            throw new Exception("Выбери обычный файл");
    }

    var ff = new FfmpegConverter(Path.Combine(AppContext.BaseDirectory, "ffmpeg.exe"));
    var img = new ImageConverter(ff);
    var pdf = new PdfConverter();
    IConverter[] engines = [img, ff, pdf, new OfficeConverter()];
    var action = args[0].Trim();

    if (string.Equals(action, "combine", StringComparison.OrdinalIgnoreCase)) {
        if (files.Length < 2) throw new Exception("Для объединения выбери минимум 2 файла");
        var op = new CombineIntoPdf(files);
        if (!pdf.CanHandle(files[0], op)) throw new Exception("Можно объединять только изображения и PDF");
        var path = ReserveOutputPath(files[0], "pdf", op.NameSuffix);
        try {
            var actual = await pdf.RunAsync(files[0], op, path, new Progress<double>(), CancellationToken.None);
            if (!File.Exists(actual) || new FileInfo(actual).Length == 0) throw new Exception("Пустой результат");
            outputs.Add(actual);
        } catch {
            if (File.Exists(path)) File.Delete(path);
            throw;
        }
    } else if (action.StartsWith("compress:", StringComparison.OrdinalIgnoreCase)) {
        var kv = ParseParams(action["compress:".Length..]);
        int? quality = null;
        long? maxBytes = null;
        int? maxHeight = null;

        if (kv.TryGetValue("mb", out var mbRaw) &&
            double.TryParse(mbRaw, NumberStyles.Float, CultureInfo.InvariantCulture, out var mb)) {
            mb = Math.Clamp(mb, 0.05, 4096.0);
            maxBytes = (long)Math.Round(mb * 1024.0 * 1024.0);
        } else if (kv.TryGetValue("q", out var qRaw) && int.TryParse(qRaw, NumberStyles.Integer, CultureInfo.InvariantCulture, out var q)) {
            quality = Math.Clamp(q, 1, 100);
        } else {
            quality = 75;
        }
        if (kv.TryGetValue("h", out var hRaw) && int.TryParse(hRaw, NumberStyles.Integer, CultureInfo.InvariantCulture, out var h) && h > 0) {
            maxHeight = Math.Clamp(h, 240, 2160);
        }

        var op = new CompressTo(new CompressSpec(quality, maxBytes, maxHeight));
        var plan = files.Select(file => {
            var engine = engines.FirstOrDefault(e => e.CanHandle(file, op));
            if (engine == null) throw new Exception("Сжатие не поддерживается для этого файла");
            return (file, engine);
        }).ToArray();

        foreach (var (file, engine) in plan) {
            var ext = engine.OutputExtension(file, op);
            var path = ReserveOutputPath(file, ext, op.NameSuffix);
            try {
                var actual = await engine.RunAsync(file, op, path, new Progress<double>(), CancellationToken.None);
                if (!Directory.Exists(actual) && (!File.Exists(actual) || new FileInfo(actual).Length == 0))
                    throw new Exception("Пустой результат");
                outputs.Add(actual);
            } catch {
                if (File.Exists(path)) File.Delete(path);
                throw;
            }
        }
    } else if (action.StartsWith("resize:", StringComparison.OrdinalIgnoreCase)) {
        var kv = ParseParams(action["resize:".Length..]);
        bool usePct = kv.TryGetValue("pct", out var pctRaw) &&
            int.TryParse(pctRaw, NumberStyles.Integer, CultureInfo.InvariantCulture, out var pctVal);
        int pct = usePct && int.TryParse(kv["pct"], NumberStyles.Integer, CultureInfo.InvariantCulture, out var pv)
            ? Math.Clamp(pv, 10, 200)
            : 100;
        int targetW = kv.TryGetValue("w", out var wRaw) && int.TryParse(wRaw, NumberStyles.Integer, CultureInfo.InvariantCulture, out var wv)
            ? Math.Clamp(wv, 16, 16384)
            : 1920;
        int targetH = kv.TryGetValue("h", out var hRaw) && int.TryParse(hRaw, NumberStyles.Integer, CultureInfo.InvariantCulture, out var hv)
            ? Math.Clamp(hv, 16, 16384)
            : 1080;

        var plan = files.Select(file => {
            int w = targetW, h = targetH;
            if (usePct) {
                if (Formats.KindOf(file) != FileKind.Image)
                    throw new Exception("Масштаб в процентах доступен только для изображений");
                var (sw, sh) = ImageConverter.ReadSize(file);
                if (sw <= 0 || sh <= 0) throw new Exception("Не удалось прочитать размер изображения");
                w = Math.Max(1, (int)Math.Round(sw * pct / 100.0));
                h = Math.Max(1, (int)Math.Round(sh * pct / 100.0));
            }
            var op = new ResizeTo(new ResizeSpec(ResizeKind.Fit, w, h));
            var engine = engines.FirstOrDefault(e => e.CanHandle(file, op));
            if (engine == null) throw new Exception("Изменение размера не поддерживается для этого файла");
            return (file, op, engine);
        }).ToArray();

        foreach (var (file, op, engine) in plan) {
            var ext = engine.OutputExtension(file, op);
            var path = ReserveOutputPath(file, ext, op.NameSuffix);
            try {
                var actual = await engine.RunAsync(file, op, path, new Progress<double>(), CancellationToken.None);
                if (!Directory.Exists(actual) && (!File.Exists(actual) || new FileInfo(actual).Length == 0))
                    throw new Exception("Пустой результат");
                outputs.Add(actual);
            } catch {
                if (File.Exists(path)) File.Delete(path);
                throw;
            }
        }
    } else {
        if (!new[] { "png", "jpg", "webp", "bmp", "tiff", "mp4", "webm", "gif", "mp3", "wav", "flac", "m4a", "pdf" }.Contains(action))
            throw new Exception("Недоступный формат");
        var op = new ConvertTo(action);
        var plan = files.Select(file => {
            var engine = engines.FirstOrDefault(e => e.CanHandle(file, op));
            if (engine == null) throw new Exception("Конвертер не поддерживает эту пару форматов");
            return (file, engine);
        }).ToArray();
        foreach (var (file, engine) in plan) {
            var path = ReserveOutputPath(file, action, null);
            try {
                var actual = await engine.RunAsync(file, op, path, new Progress<double>(), CancellationToken.None);
                if (!Directory.Exists(actual) && (!File.Exists(actual) || new FileInfo(actual).Length == 0))
                    throw new Exception("Пустой результат");
                outputs.Add(actual);
            } catch {
                if (File.Exists(path)) File.Delete(path);
                throw;
            }
        }
    }

    Console.WriteLine(JsonSerializer.Serialize(new { outputs }));
} catch (Exception e) {
    Console.WriteLine(JsonSerializer.Serialize(new { outputs, error = e.GetBaseException().Message }));
    Environment.ExitCode = 1;
}
