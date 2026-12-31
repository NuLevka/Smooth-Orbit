$ErrorActionPreference='Stop'
function Get-Source($name,$url,$sha){
    $dir="out/vendor/$name"
    git init -q $dir
    git -C $dir fetch -q --depth 1 $url $sha
    if($LASTEXITCODE){throw "Cannot fetch $name"}
    git -C $dir checkout -q --detach FETCH_HEAD
    if($LASTEXITCODE -or (git -C $dir rev-parse HEAD) -ne $sha){throw "Unexpected revision for $name"}
}
Get-Source halo https://github.com/HeyOkay/HaloBattery.git ee15d11bf5a360d84db7ef44b9a38930b18ec0fb
# Halo counts a long stay at 100% (top-off, dock) as slow drain and stretches the ETA.
# Skip the leading full-charge plateau when fitting the discharge rate.
$hist='out/vendor/halo/src/HaloBattery.Core/History/BatteryHistory.cs'
$code=[IO.File]::ReadAllText("$pwd/$hist")
if(!$code.Contains('Full-charge plateau (100%) is not drain')) {
    $pat='(?m)^([ \t]*)if \(points\[\^1\]\.Use - points\[0\]\.Use < MinSpan \|\| points\[0\]\.Level - lastLevel < MinDrop\)'
    $m=[regex]::Match($code,$pat)
    if(!$m.Success){throw 'Unexpected Halo BatteryHistory.Rate layout'}
    $i=$m.Groups[1].Value
    $rep=(@(
        "${i}// Full-charge plateau (100%) is not drain: skip leading full samples.",
        "${i}// A battery can sit at 100% for hours on a dock, base or top-off.",
        "${i}while (points.Count > 0 && points[0].Level >= 100)",
        "${i}{",
        "${i}    points.RemoveAt(0);",
        "${i}}",
        '',
        "${i}if (points.Count < 2 || points[^1].Use - points[0].Use < MinSpan || points[0].Level - lastLevel < MinDrop)"
    ) -join "`r`n")
    $code=$code.Remove($m.Index,$m.Length).Insert($m.Index,$rep)
    [IO.File]::WriteAllText("$pwd/$hist",$code,[Text.UTF8Encoding]::new($false))
}
Get-Source circ https://github.com/AtharvGogia/Circularity-for-Windows.git 1e5b6982033f7b490d727d5e12a4201b48db171b
$proj='out/vendor/circ/src/Circularity/Circularity.csproj'
# Grant compile-time access to the converter API. Never launch the desktop app.
$text=[IO.File]::ReadAllText("$pwd/$proj").Replace('Include="EngineSmokeTest"', 'Include="OrbitConvert"')
[IO.File]::WriteAllText("$pwd/$proj",$text)

# Build standalone Battery helper (no WPF, no Circularity, no FFmpeg).
dotnet publish bridge/Battery.csproj -c Release -r win-x64 --self-contained -o out/battery -p:DebugType=None -p:DebugSymbols=false
if($LASTEXITCODE){throw 'Battery build failed'}
Get-ChildItem out/battery -Recurse -Filter *.pdb | Remove-Item
if((Get-FileHash out/battery/hidapi.dll).Hash -ne '6d537bc7bfe05aa947177a036309d9c00fa6ab57c28284f9c539f27982b4d627'){throw 'Invalid HIDAPI'}
New-Item -ItemType Directory -Force -Path out/battery/licenses | Out-Null
Copy-Item out/vendor/halo/LICENSE out/battery/licenses/HaloBattery.txt
Copy-Item out/vendor/halo/LICENSE-EXCEPTION.txt,out/vendor/halo/THIRD_PARTY_LICENSES.md,out/vendor/halo/native/hidapi/LICENSE-bsd.txt out/battery/licenses
& out/battery/OrbitBattery.exe --battery-test "$pwd/out/test-profile"
if($LASTEXITCODE -or (Get-Content out/test-profile/status.json -Raw | ConvertFrom-Json).devices[0].level -ne 73){throw 'Battery test failed'}
& out/battery/OrbitBattery.exe --servers-test
if($LASTEXITCODE){throw 'Server profile test failed'}

# Build standalone Converter + PDF/image preview helper (no HaloBattery, no hidapi, no SQLite).
dotnet publish bridge/Convert.csproj -c Release -r win-x64 --self-contained -o out/convert -p:DebugType=None -p:DebugSymbols=false
if($LASTEXITCODE){throw 'Converter build failed'}
Get-ChildItem out/convert -Recurse -Filter *.pdb | Remove-Item
Remove-Item out/convert/Circularity.exe,out/convert/Circularity.runtimeconfig.json,out/convert/Circularity.deps.json -ErrorAction SilentlyContinue
Invoke-WebRequest https://github.com/AtharvGogia/Circularity-for-Windows/releases/download/v0.8.1/Circularity-0.8.1-portable.zip -OutFile out/codecs.zip
if((Get-FileHash out/codecs.zip).Hash -ne 'ba2bca60a54fd1f4c36980884bcbf1227f5d0316ce2a585d8c5f8c9a556ccf26'){throw 'Invalid codecs'}
Expand-Archive out/codecs.zip out/codecs
Copy-Item out/codecs/ffmpeg.exe out/convert
Copy-Item out/codecs/licenses out/convert/licenses -Recurse
Copy-Item out/vendor/circ/LICENSE out/convert/licenses/Circularity.txt
Copy-Item docs/logo.png out/check.png
ConvertTo-Json -Compress -InputObject @("$pwd/out/check.png") | & out/convert/OrbitConvert.exe webp
if($LASTEXITCODE -or !(Test-Path out/check.webp)){throw 'WebP conversion failed'}
