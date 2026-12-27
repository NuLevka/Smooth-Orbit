using System.IO;
using System.Reflection;
using System.Runtime.Loader;
using System.Text;
using System.Text.Json;

Console.InputEncoding = new UTF8Encoding(false);
Console.OutputEncoding = new UTF8Encoding(false);
var outputs = new List<string>();
try {
    var files=JsonSerializer.Deserialize<string[]>(Console.In.ReadToEnd())!;
    if (files.Length==0 || args.Length!=1) throw new Exception("Нет файлов");
    var dir=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),@"AppData\Local\Programs\Circularity");
    if(!File.Exists(Path.Combine(dir,"Circularity.dll"))) throw new Exception("Circularity не найдена");
    AssemblyLoadContext.Default.Resolving+=(_,n)=>File.Exists(Path.Combine(dir,n.Name+".dll"))?Assembly.LoadFrom(Path.Combine(dir,n.Name+".dll")):null;
    var a=Assembly.LoadFrom(Path.Combine(dir,"Circularity.dll"));
    object Create(string type,params object[] parameters){
        var t=a.GetType("Circularity.Engine."+type,true)!;
        const BindingFlags flags=BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic;
        foreach(var ctor in t.GetConstructors(flags).OrderBy(c=>c.GetParameters().Length)){
            var ps=ctor.GetParameters();
            var req=ps.Count(p=>!p.IsOptional);
            if(parameters.Length<req || parameters.Length>ps.Length) continue;
            bool ok=true;
            var call=new object?[ps.Length];
            for(int i=0;i<ps.Length;i++){
                if(i<parameters.Length){
                    if(parameters[i]!=null && !ps[i].ParameterType.IsInstanceOfType(parameters[i])){ok=false;break;}
                    call[i]=parameters[i];
                }else{
                    call[i]=ps[i].HasDefaultValue?ps[i].DefaultValue:null;
                }
            }
            if(ok) return ctor.Invoke(call);
        }
        throw new MissingMethodException("Circularity.Engine."+type,".ctor");
    }
    var ff=Create("FfmpegConverter",Path.Combine(dir,"ffmpeg.exe"));
    object[] engines=[Create("ImageConverter",ff),ff,Create("PdfConverter"),Create("OfficeConverter")];
    var target=args[0];
    if(!new[]{"png","jpg","webp","bmp","tiff","mp4","webm","gif","mp3","wav","flac","m4a","pdf"}.Contains(target)) throw new Exception("Недоступный формат");
    object op=Create("ConvertTo",target);
    var plan=files.Select(file=>{
        if(!Path.IsPathFullyQualified(file)||!File.Exists(file)) throw new Exception("Выбери обычный файл");
        var engine=engines.FirstOrDefault(e=>(bool)e.GetType().GetMethod("CanHandle")!.Invoke(e,[file,op])!);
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
            var task=(Task<string>)engine.GetType().GetMethod("RunAsync")!.Invoke(engine,[file,op,path,new Progress<double>(),CancellationToken.None])!;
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
