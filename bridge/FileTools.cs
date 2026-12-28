using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Microsoft.Win32;

internal static class FileTools
{
    public static void Run(string mode, string path)
    {
        var thread = new Thread(() =>
        {
            try
            {
                if (!Path.IsPathFullyQualified(path)) throw new IOException("Нужен полный путь");
                if (mode == "--paste") Paste(path);
                else Preview(path);
            }
            catch (Exception e) { MessageBox.Show(e.Message, "Smooth Orbit"); }
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        thread.Join();
    }

    static void Paste(string directory)
    {
        var image = Clipboard.GetImage();
        var text = image == null ? Clipboard.GetText() : "";
        if (image == null && text.Length == 0) throw new IOException("Скопируй текст или изображение.");
        string ext = image == null ? ".txt" : ".png";
        var dialog = new SaveFileDialog { InitialDirectory = directory, FileName = "Orbit " + DateTime.Now.ToString("yyyy-MM-dd HH-mm-ss") + ext,
            DefaultExt = ext, Filter = $"Файл (*{ext})|*{ext}", OverwritePrompt = false };
        if (dialog.ShowDialog() != true) return;
        if (!Path.GetExtension(dialog.FileName).Equals(ext, StringComparison.OrdinalIgnoreCase))
            throw new IOException("Выбери расширение " + ext);
        byte[] bytes;
        if (image != null)
        {
            var encoder = new PngBitmapEncoder();
            encoder.Frames.Add(BitmapFrame.Create(image));
            using var stream = new MemoryStream();
            encoder.Save(stream);
            bytes = stream.ToArray();
        }
        else bytes = System.Text.Encoding.UTF8.GetBytes(text);
        using var output = new FileStream(dialog.FileName, FileMode.CreateNew, FileAccess.Write);
        output.Write(bytes);
    }

    internal static async Task<BitmapSource> PdfCover(string path)
    {
        var file = await Windows.Storage.StorageFile.GetFileFromPathAsync(Path.GetFullPath(path));
        var pdf = await Windows.Data.Pdf.PdfDocument.LoadFromFileAsync(file);
        using var page = pdf.GetPage(0);
        using var stream = new Windows.Storage.Streams.InMemoryRandomAccessStream();
        var size = page.Size;
        double scale = 1600 / Math.Max(size.Width, size.Height);
        await page.RenderToStreamAsync(stream, new Windows.Data.Pdf.PdfPageRenderOptions {
            DestinationWidth = (uint)Math.Clamp(size.Width * scale, 1, 1600),
            DestinationHeight = (uint)Math.Clamp(size.Height * scale, 1, 1600)
        });
        stream.Seek(0);
        using var input = stream.AsStreamForRead();
        var bitmap = BitmapFrame.Create(input, BitmapCreateOptions.None, BitmapCacheOption.OnLoad);
        bitmap.Freeze();
        return bitmap;
    }

    static void Preview(string path)
    {
        var window = new Window { Title = "Smooth Orbit · " + Path.GetFileName(path), Width = 780, Height = 560,
            WindowStartupLocation = WindowStartupLocation.CenterScreen, Background = new SolidColorBrush(Color.FromRgb(25,27,34)) };
        window.PreviewKeyDown += (_, e) => { if (e.Key == Key.Escape) window.Close(); };
        bool folder = Directory.Exists(path);
        string ext = Path.GetExtension(path).ToLowerInvariant();
        if (!folder && ext == ".pdf")
        {
            window.Title += " · 1";
            window.Loaded += async (_, _) =>
            {
                try { window.Content = new Image { Source = await PdfCover(path), Stretch = Stretch.Uniform }; }
                catch (Exception) { window.Content = new TextBlock { Text = "Не удалось открыть предпросмотр PDF", Foreground = Brushes.White, Margin = new Thickness(24) }; }
            };
        }
        else if (!folder && ext is (".png" or ".jpg" or ".jpeg" or ".gif" or ".bmp" or ".tiff" or ".webp"))
        {
            using var input = File.OpenRead(path);
            var bitmap = new BitmapImage();
            bitmap.BeginInit();
            bitmap.StreamSource = input;
            bitmap.CacheOption = BitmapCacheOption.OnLoad;
            bitmap.DecodePixelWidth = 1280;
            bitmap.EndInit();
            window.Content = new Image { Source = bitmap, Stretch = Stretch.Uniform };
        }
        else
        {
            string body;
            if (folder) body = string.Join(Environment.NewLine, Directory.EnumerateFileSystemEntries(path).Take(250).Select(f => Path.GetFileName(f)));
            else if (ext is ".txt" or ".md" or ".csv" or ".json" or ".log" or ".xml" or ".toml" or ".yml" or ".yaml"
                or ".rs" or ".py" or ".js" or ".ts" or ".tsx" or ".jsx" or ".cs" or ".html" or ".css"
                or ".ini" or ".cfg" or ".conf" or ".ps1" or ".bat" or ".cmd" or ".sh" or ".sql"
                or ".c" or ".cpp" or ".h" or ".hpp" or ".go" or ".java" or ".rb" or ".svg")
            {
                using var input = File.OpenText(path);
                var buf = new char[65536];
                int n = input.ReadBlock(buf, 0, buf.Length);
                body = new string(buf, 0, n) + (input.Peek() >= 0 ? "\n… (фрагмент)" : "");
            }
            else body = $"{Path.GetFileName(path)}\n{new FileInfo(path).Length:N0} байт\n{File.GetLastWriteTime(path):g}";
            window.Content = new TextBox { Text = body, IsReadOnly = true, Background = Brushes.Transparent, Foreground = Brushes.White,
                BorderThickness = new Thickness(0), Padding = new Thickness(24), FontFamily = new FontFamily("Consolas"),
                FontSize = 15, TextWrapping = TextWrapping.Wrap, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
        }
        window.ShowDialog();
    }
}
