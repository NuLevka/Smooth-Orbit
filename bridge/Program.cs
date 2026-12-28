using System.IO;
using Circularity.Engine;
using System.Text;
using System.Text.Json;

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
var outputs = new List<string>();
try {
    var files=JsonSerializer.Deserialize<string[]>(Console.In.ReadToEnd())!;
    if (files.Length==0 || args.Length!=1) throw new Exception("Нет файлов");
    var ff = new FfmpegConverter(Path.Combine(AppContext.BaseDirectory, "ffmpeg.exe"));
    IConverter[] engines = [new ImageConverter(ff), ff, new PdfConverter(), new OfficeConverter()];
    var target=args[0];
    if(!new[]{"png","jpg","webp","bmp","tiff","mp4","webm","gif","mp3","wav","flac","m4a","pdf"}.Contains(target)) throw new Exception("Недоступный формат");
    var op = new ConvertTo(target);
    var plan=files.Select(file=>{
        if(!Path.IsPathFullyQualified(file)||!File.Exists(file)) throw new Exception("Выбери обычный файл");
        var engine=engines.FirstOrDefault(e=>e.CanHandle(file,op));
        if(engine==null) throw new Exception("Circularity не поддерживает эту пару форматов");
        return (file,engine);
    }).ToArray();
    foreach(var (file,engine) in plan){
        string path;
        for(int i=0;;i++){
            path=Path.Combine(Path.GetDirectoryName(file)!,Path.GetFileNameWithoutExtension(file)+(i==0?"":" ("+i+")")+"."+target);
            try { using var f=new FileStream(path,FileMode.CreateNew,FileAccess.Write); break; }
            catch(IOException) when(i<999 && File.Exists(path)){}
        }
        try{
            var task=engine.RunAsync(file,op,path,new Progress<double>(),CancellationToken.None);
            string actual=await task;
            if(!Directory.Exists(actual)&&(!File.Exists(actual)||new FileInfo(actual).Length==0)) throw new Exception("Пустой результат");
            outputs.Add(actual);
        }catch{if(File.Exists(path)) File.Delete(path);throw;}
    }
    Console.WriteLine(JsonSerializer.Serialize(new{outputs}));
}catch(Exception e){
    Console.WriteLine(JsonSerializer.Serialize(new{outputs,error=e.GetBaseException().Message}));
    Environment.ExitCode=1;
}
