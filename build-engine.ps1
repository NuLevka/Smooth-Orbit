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
Get-Source circ https://github.com/AtharvGogia/Circularity-for-Windows.git 1e5b6982033f7b490d727d5e12a4201b48db171b
$proj='out/vendor/circ/src/Circularity/Circularity.csproj'
# Grant compile-time access to the converter API. Never launch the desktop app.
$text=[IO.File]::ReadAllText("$pwd/$proj").Replace('Include="EngineSmokeTest"', 'Include="Silky"')
[IO.File]::WriteAllText("$pwd/$proj",$text)
dotnet publish bridge/Silky.csproj -c Release -r win-x64 --self-contained -o out/engine -p:DebugType=None -p:DebugSymbols=false
if($LASTEXITCODE){throw 'Engine build failed'}
Get-ChildItem out/engine -Recurse -Filter *.pdb | Remove-Item
Remove-Item out/engine/Circularity.exe,out/engine/Circularity.runtimeconfig.json,out/engine/Circularity.deps.json -ErrorAction SilentlyContinue
if((Get-FileHash out/engine/hidapi.dll).Hash -ne '6d537bc7bfe05aa947177a036309d9c00fa6ab57c28284f9c539f27982b4d627'){throw 'Invalid HIDAPI'}
Invoke-WebRequest https://github.com/AtharvGogia/Circularity-for-Windows/releases/download/v0.8.1/Circularity-0.8.1-portable.zip -OutFile out/codecs.zip
if((Get-FileHash out/codecs.zip).Hash -ne 'ba2bca60a54fd1f4c36980884bcbf1227f5d0316ce2a585d8c5f8c9a556ccf26'){throw 'Invalid codecs'}
Expand-Archive out/codecs.zip out/codecs
Copy-Item out/codecs/ffmpeg.exe out/engine
Copy-Item out/codecs/licenses out/engine/licenses -Recurse
Copy-Item out/vendor/circ/LICENSE out/engine/licenses/Circularity.txt
Copy-Item out/vendor/halo/LICENSE out/engine/licenses/HaloBattery.txt
Copy-Item out/vendor/halo/LICENSE-EXCEPTION.txt,out/vendor/halo/THIRD_PARTY_LICENSES.md,out/vendor/halo/native/hidapi/LICENSE-bsd.txt out/engine/licenses
& out/engine/Silky.exe --battery-test "$pwd/out/test-profile"
if($LASTEXITCODE -or (Get-Content out/test-profile/status.json -Raw | ConvertFrom-Json).devices[0].level -ne 73){throw 'Battery test failed'}
Copy-Item docs/logo.png out/check.png
ConvertTo-Json -Compress -InputObject @("$pwd/out/check.png") | & out/engine/Silky.exe webp
if($LASTEXITCODE -or !(Test-Path out/check.webp)){throw 'WebP conversion failed'}
& out/engine/Silky.exe --servers-test
if($LASTEXITCODE){throw 'Server profile test failed'}
