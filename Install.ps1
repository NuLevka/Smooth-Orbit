param([switch]$Update,[switch]$VerifyOnly,[switch]$Preview,[switch]$Configured,[switch]$Basic,[switch]$AtLogin,[switch]$InstallCpu,[switch]$ConnectVpn,[string]$TestFolder)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath $PSScriptRoot
$enhanced=(!$Basic -and (Test-Path -LiteralPath '.\Syncthing.md'))
$installDir=Join-Path $env:LOCALAPPDATA 'Programs\SmoothOrbit'
$profileDir=Join-Path $env:LOCALAPPDATA 'SmoothOrbit'
$edition=if($enhanced){'Enhanced'}else{'Standard'}
$utf=New-Object System.Text.UTF8Encoding($false)
try{[Console]::OutputEncoding=$utf;$OutputEncoding=$utf}catch{}
function Resolve-OrbitPath($p){
    if([string]::IsNullOrWhiteSpace($p)){return ''}
    try {
        if(Test-Path -LiteralPath $p){return (Get-Item -LiteralPath $p).FullName.TrimEnd('\')}
        return [IO.Path]::GetFullPath($p).TrimEnd('\')
    } catch {return $p.TrimEnd('\')}
}
function Write-OrbitInstallError($err){
    try {
        $null=New-Item -ItemType Directory -Force -Path $profileDir
        $line='['+[DateTime]::Now.ToString('yyyy-MM-dd HH:mm:ss')+'] '+($err.ToString())
        [IO.File]::AppendAllText((Join-Path $profileDir 'install-error.log'),($line+[Environment]::NewLine),$utf)
    } catch {}
}
function Get-OrbitHash($name){
    $algo=[Security.Cryptography.SHA256]::Create()
    $stream=[IO.File]::OpenRead($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($name))
    try {return [BitConverter]::ToString($algo.ComputeHash($stream)).Replace('-','').ToLowerInvariant()}
    finally {$stream.Dispose();$algo.Dispose()}
}
function Test-OrbitPackage {
    $seen=@{}
    foreach($line in Get-Content -LiteralPath '.\SHA256SUMS'){
        if($line -notmatch '^([a-f0-9]{64})  ([a-z0-9._/-]+)$'){throw 'Invalid manifest'}
        $expected=$Matches[1];$file=$Matches[2]
        if($file.Contains('..') -or $file.StartsWith('/') -or $seen[$file]){throw 'Invalid file name'}
        $seen[$file]=$true
        if((Get-OrbitHash $file) -ne $expected){throw "Checksum mismatch ($file)"}
    }
    $root=Resolve-OrbitPath $PSScriptRoot
    foreach($f in Get-ChildItem -LiteralPath $root -File -Recurse){
        $rel=$f.FullName.Substring($root.Length+1).Replace('\','/')
        if($rel -ne 'SHA256SUMS' -and !$seen[$rel]){throw "Unknown file ($rel). Extract into a clean folder."}
    }
    foreach($need in 'Wizard.exe','bin/OrbitTools.exe','bin/Search/Everything.exe','bin/smooth.exe','bin/Silky/send.exe','config.toml','Install.ps1','modules/runtime.sha256'){
        if(!$seen[$need]){throw "Missing $need"}
    }
}
try{Test-OrbitPackage}catch{if($Update){Write-OrbitInstallError $_};throw}
if($VerifyOnly){Write-Output "Verified Smooth Orbit $edition";exit 0}
if($TestFolder){
    if(Test-Path -LiteralPath $TestFolder){throw 'Use a new empty test location'}
    $installDir=Join-Path $TestFolder 'program'
    $profileDir=Join-Path $TestFolder 'profile'
}
$live=Join-Path $installDir 'smooth.exe'
$config=Join-Path $profileDir 'config.toml'
$vpnFile=Join-Path $installDir 'incy.enabled'
$syncFile=Join-Path $installDir 'Syncthing.md'
$withVpn=(Test-Path $vpnFile) -or (Test-Path (Join-Path $installDir 'servers.py'))
$withSync=$enhanced -and ((Test-Path $syncFile) -or !(Test-Path $live))

$incyPath=Join-Path $env:LOCALAPPDATA 'Programs\INCY\incy.exe'
$vpnPath=Join-Path $profileDir 'incy-path.txt'
if(Test-Path $vpnPath){$incyPath=[IO.File]::ReadAllText($vpnPath).Trim()}
if(!$Update -and !$TestFolder -and !$Configured){
    if($Preview){& .\Wizard.exe --preview (Join-Path $env:TEMP 'orbit-setup-preview') | Out-Null}
    else{& .\Wizard.exe | Out-Null}
    exit $LASTEXITCODE
}
if($Configured){
    $withVpn=[bool]$ConnectVpn
    $withSync=$enhanced
}

function Set-Setting($text,$name,$value){
    $flag=if($value){'true'}else{'false'}
    $pattern='(?m)^'+[regex]::Escape($name)+'\s*=\s*(true|false)[ \t]*\r?$'
    if($text -match $pattern){return [regex]::Replace($text,$pattern,"$name = $flag")}
    return [regex]::Replace($text,'(?m)^\[bar\]\r?$',("[bar]"+[Environment]::NewLine+"$name = $flag"))
}
function Set-OrbitShortcut($path,$target,$minimized){
    $link=(New-Object -ComObject WScript.Shell).CreateShortcut($path)
    $link.TargetPath=$target;$link.WorkingDirectory=Split-Path $target
    if($minimized){$link.WindowStyle=7}
    $link.Save()
}
function Get-OrbitDirProcesses($dir){
    $prefix=(Resolve-OrbitPath $dir).TrimEnd('\')+'\'
    @(Get-Process -Name 'smooth','send','HaloBattery','HaloBattery.Settings','Silky','ffmpeg' -ErrorAction SilentlyContinue | Where-Object {
        $p=$null
        try{$p=$_.Path}catch{}
        $p -and (Resolve-OrbitPath $p).StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)
    })
}
function Stop-OrbitDirProcesses($dir,$liveExe){
    if(Test-Path -LiteralPath $liveExe){
        try{& $liveExe --quit |Out-Null}catch{}
    }
    for($i=0;$i -lt 32;$i++){
        if((Get-OrbitDirProcesses $dir).Count -eq 0){return}
        Start-Sleep -Milliseconds 250
    }
    foreach($proc in Get-OrbitDirProcesses $dir){
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    for($i=0;$i -lt 20;$i++){
        if((Get-OrbitDirProcesses $dir).Count -eq 0){return}
        Start-Sleep -Milliseconds 250
    }
    $stuck=(Get-OrbitDirProcesses $dir | ForEach-Object {$_.ProcessName+' (PID '+$_.Id+')'}) -join ', '
    if($stuck){throw "Не удалось закрыть процессы Smooth Orbit: $stuck"}
}
if(!$TestFolder){
    $liveCanon=Resolve-OrbitPath $live
    $other=@(Get-Process smooth -ErrorAction SilentlyContinue | Where-Object {
        $p=$null
        try{$p=$_.Path}catch{}
        $p -and ((Resolve-OrbitPath $p) -ine $liveCanon)
    })
    if($other.Count -gt 0){
        $msg='Закрой другую редакцию Smooth перед установкой Orbit.'
        if($Update){Write-OrbitInstallError $msg}
        throw $msg
    }
    if($Configured -and $withVpn -and !(Test-Path -LiteralPath $incyPath)){
        $installer=Start-Process -FilePath '.\bin\OrbitTools.exe' -ArgumentList 'setup' -Wait -PassThru -WindowStyle Hidden
        if($installer.ExitCode -ne 0 -or !(Test-Path $vpnPath)){throw 'Не удалось получить Incy. Повтори установку без VPN или подключи клиент в настройках.'}
        $incyPath=[IO.File]::ReadAllText($vpnPath).Trim()
    }
}
$null=New-Item -ItemType Directory -Force -Path $profileDir
$parent=Split-Path $installDir
$null=New-Item -ItemType Directory -Force -Path $parent
$stage=Join-Path $parent ('Orbit-stage-'+[guid]::NewGuid().ToString('N'))
$backup=Join-Path $parent ('Orbit-backup-'+[guid]::NewGuid().ToString('N'))
Copy-Item -LiteralPath '.\bin' -Destination $stage -Recurse
function Expand-OrbitComponent($name, $url, $sha, $destination) {
    $file=Join-Path $PSScriptRoot "modules\$name"
    if($TestFolder -and $env:ORBIT_TEST_RUNTIME -and !(Test-Path -LiteralPath $file)){$file=$env:ORBIT_TEST_RUNTIME}
    $download=!(Test-Path -LiteralPath $file)
    if($download){
        $file=Join-Path $stage $name
        Write-Output "Downloading $name for Smooth Orbit"
        $client=New-Object Net.WebClient
        try{$client.DownloadFile($url,$file)}finally{$client.Dispose()}
    }
    if((Get-OrbitHash $file) -ne $sha){throw "Checksum mismatch ($name)"}
    [IO.Compression.ZipFile]::ExtractToDirectory($file,(Join-Path $stage $destination))
    if($download){Remove-Item -LiteralPath $file}
}
try {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $runtimeHash=[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'modules/runtime.sha256')).Trim()
    if($runtimeHash -notmatch '^[a-f0-9]{64}$'){throw 'Invalid runtime hash'}
    Expand-OrbitComponent 'Orbit-Runtime.zip' 'https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.1.0/Orbit-Runtime.zip' $runtimeHash '.'
    if($enhanced){
        $syncZip=Join-Path $PSScriptRoot 'modules/syncthing.zip'
        if((Get-OrbitHash $syncZip) -ne 'b1d231de3656f3f0160f0cac88c6652da8e568827971a7b418b2c07de3184315'){throw 'Syncthing checksum mismatch'}
        # Keep the long-running sync process outside the directory swapped on update.
        $syncRoot=Join-Path $profileDir 'Tools'
        $null=New-Item -ItemType Directory -Force -Path $syncRoot
        $syncVersion='syncthing-windows-amd64-v2.2.0'
        $syncDir=Join-Path $syncRoot $syncVersion
        $tmpSync=Join-Path $syncRoot ([guid]::NewGuid().ToString('N'))
        try {
            [IO.Compression.ZipFile]::ExtractToDirectory($syncZip,$tmpSync)
            $source=Join-Path $tmpSync $syncVersion
            if(!(Test-Path "$source\syncthing.exe")){throw 'Missing Syncthing'}
            if(!(Test-Path $syncDir)){Move-Item -LiteralPath $source -Destination $syncDir}
            elseif((Get-OrbitHash "$source\syncthing.exe") -ne (Get-OrbitHash "$syncDir\syncthing.exe")){throw 'Unexpected Syncthing binary'}
        } finally {Remove-Item -LiteralPath $tmpSync -Recurse -Force -ErrorAction SilentlyContinue}
    }
    foreach($need in 'CPU-Temp.exe','Silky\Silky.exe','Silky\HaloBattery.Core.dll','Silky\Circularity.dll','Silky\ffmpeg.exe','Silky\hostfxr.dll'){
        if(!(Test-Path -LiteralPath (Join-Path $stage $need) -PathType Leaf)){throw "Missing component $need"}
    }
} catch {
    if($Update){Write-OrbitInstallError $_}
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    throw
}
if($enhanced){Copy-Item '.\Syncthing.md','.\LAN.txt','.\Server.txt' $stage}
if($withVpn){[IO.File]::WriteAllText((Join-Path $stage 'incy.enabled'),'1',$utf)}
Copy-Item '.\LICENSE','.\README.md','.\NOTICE.md' $stage
if((Get-OrbitHash "$stage\smooth.exe") -ne (Get-OrbitHash '.\bin\smooth.exe')){throw 'Copy failed'}
if((Test-Path -LiteralPath $installDir) -and !$TestFolder){
    try{Stop-OrbitDirProcesses $installDir $live}catch{if($Update){Write-OrbitInstallError $_};throw}
}
$hadConfig=Test-Path $config
if($hadConfig){$raw=[IO.File]::ReadAllText($config)}else{$raw=[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'config.toml'))}
$settings=$raw
if(!$Update -or !$hadConfig){
    $settings=Set-Setting $settings 'show_incy' $withVpn
    $settings=Set-Setting $settings 'show_sync' $withSync
}
if(Test-Path -LiteralPath $installDir){
    if(!(Test-Path -LiteralPath $live)){throw 'Найден посторонний каталог на месте установки.'}
    $moved=$false
    for($i=0;$i -lt 6;$i++){
        try {
            Move-Item -LiteralPath $installDir -Destination $backup -ErrorAction Stop
            $moved=$true
            break
        } catch {
            if($i -eq 5){
                if($Update){Write-OrbitInstallError $_}
                if(!$TestFolder -and (Test-Path -LiteralPath $live)){
                    try{Start-Process -FilePath $live -WorkingDirectory $installDir |Out-Null}catch{}
                }
                throw
            }
            Start-Sleep -Milliseconds 500
        }
    }
    if(!$moved){throw 'Не удалось переместить текущий каталог установки.'}
}
try {
    Move-Item -LiteralPath $stage -Destination $installDir
    if($withVpn -and !$Update){[IO.File]::WriteAllText($vpnPath,$incyPath,$utf)}
    if(!$hadConfig -or $raw -cne $settings){[IO.File]::WriteAllText($config,$settings,$utf)}
    if($TestFolder){Write-Output "Staged $edition";exit 0}
    $process=Start-Process -FilePath $live -WorkingDirectory $installDir -PassThru
    Start-Sleep -Seconds 3
    if($process.HasExited){throw 'Orbit не запустился.'}
    if(Test-Path -LiteralPath $backup){Remove-Item -LiteralPath $backup -Recurse -Force -ErrorAction SilentlyContinue}
} catch {
    if($Update){Write-OrbitInstallError $_}
    if(Test-Path -LiteralPath $installDir){Move-Item -LiteralPath $installDir -Destination ($stage+'.failed')}
    if(Test-Path -LiteralPath $backup){Move-Item -LiteralPath $backup -Destination $installDir}
    if($hadConfig){[IO.File]::WriteAllText($config,$raw,$utf)}
    if(!$TestFolder -and (Test-Path -LiteralPath $live)){Start-Process -FilePath $live -WorkingDirectory $installDir}
    throw
}
# No elevation for Orbit itself. The sensor has a separate administrative boundary.
try {
    $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    if($installCpu -and !(Get-ScheduledTask -TaskName "SmoothOrbit-CPU-$sid" -ErrorAction SilentlyContinue)){
        $setup=Join-Path $installDir 'CPU-Temp.exe'
        Start-Process -FilePath $setup -ArgumentList '--install'
    }
} catch {Write-OrbitInstallError $_}
Set-OrbitShortcut (Join-Path ([Environment]::GetFolderPath('Programs')) 'Smooth Orbit.lnk') $live $false
if(!$Update){
    $run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    if($atLogin){Set-ItemProperty $run -Name 'Smooth Orbit' -Value ('"'+$live+'"')}
    else{Remove-ItemProperty $run -Name 'Smooth Orbit' -ErrorAction SilentlyContinue}
}
