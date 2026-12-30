param(
    [switch]$Update,
    [switch]$VerifyOnly,
    [switch]$Preview,
    [switch]$Configured,
    [switch]$Basic,
    [switch]$AtLogin,
    [switch]$CleanLegacy,
    [switch]$InstallCpu,
    [switch]$ConnectVpn,
    [string]$Packs,
    [string]$Widgets,
    [string]$TestFolder
)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath $PSScriptRoot
$installDir=Join-Path $env:LOCALAPPDATA 'Programs\SmoothOrbit'
$profileDir=Join-Path $env:LOCALAPPDATA 'SmoothOrbit'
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
        if($line -notmatch '^([a-f0-9]{64})  ([a-zA-Z0-9._/-]+)$'){throw 'Invalid manifest'}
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
    foreach($need in 'Wizard.exe','bin/OrbitTools.exe','bin/Smooth-Orbit-Uninstall.exe','bin/smooth.exe','config.toml','Install.ps1','modules/packs.sha256'){
        if(!$seen[$need]){throw "Missing $need"}
    }
}
function Get-PackHashes {
    $map=@{}
    foreach($line in Get-Content -LiteralPath '.\modules\packs.sha256'){
        if($line -notmatch '^([a-f0-9]{64})  (Orbit-[A-Za-z]+\.zip)$'){throw 'Invalid packs manifest'}
        $map[$Matches[2]]=$Matches[1]
    }
    return $map
}
try{Test-OrbitPackage}catch{if($Update){Write-OrbitInstallError $_};throw}
$packHashes=Get-PackHashes
if($VerifyOnly){Write-Output 'Verified Smooth Orbit package';exit 0}
if($TestFolder){
    if(Test-Path -LiteralPath $TestFolder){throw 'Use a new empty test location'}
    $installDir=Join-Path $TestFolder 'program'
    $profileDir=Join-Path $TestFolder 'profile'
}
$live=Join-Path $installDir 'smooth.exe'
$config=Join-Path $profileDir 'config.toml'
$vpnFile=Join-Path $installDir 'incy.enabled'
$withVpn=(Test-Path $vpnFile) -or (Test-Path (Join-Path $installDir 'servers.py'))

$incyPath=Join-Path $env:LOCALAPPDATA 'Programs\INCY\incy.exe'
$vpnPath=Join-Path $profileDir 'incy-path.txt'
if(Test-Path $vpnPath){$incyPath=[IO.File]::ReadAllText($vpnPath).Trim()}
if(!$Update -and !$TestFolder -and !$Configured){
    if($Preview){& .\Wizard.exe --preview (Join-Path $env:TEMP 'orbit-setup-preview') | Out-Null}
    else{& .\Wizard.exe | Out-Null}
    exit $LASTEXITCODE
}

# Determine which modular packs to install or carry forward.
$selected=@{}
$knownPacks=@('Transfer','Search','Battery','Converter','CpuTemp','Sync','Files','TaskManager')
if($PSBoundParameters.ContainsKey('Packs')){
    foreach($p in ($Packs -split ',')){
        $name=$p.Trim()
        if($name -and ($knownPacks -contains $name)){$selected[$name]=$true}
    }
} elseif($Update -and (Test-Path -LiteralPath $installDir)){
    $hasLegacy=Test-Path (Join-Path $installDir 'Silky\Silky.exe')
    if(Test-Path (Join-Path $installDir 'Silky\send.exe')){$selected['Transfer']=$true}
    if(Test-Path (Join-Path $installDir 'Search\Everything.exe')){$selected['Search']=$true}
    if($hasLegacy -or (Test-Path (Join-Path $installDir 'Silky\Battery\OrbitBattery.exe'))){$selected['Battery']=$true}
    if($hasLegacy -or (Test-Path (Join-Path $installDir 'Silky\Convert\OrbitConvert.exe'))){$selected['Converter']=$true}
    if(Test-Path (Join-Path $installDir 'CPU-Temp.exe')){$selected['CpuTemp']=$true}
    if(Test-Path (Join-Path $installDir 'Syncthing.md')){$selected['Sync']=$true}
    if((Test-Path (Join-Path $installDir 'Files\current\OrbitFiles.exe')) -or (Test-Path (Join-Path $installDir 'Files\current\rustyfiles.exe')) -or (Test-Path (Join-Path $installDir 'Files\OrbitFiles.exe')) -or (Test-Path (Join-Path $installDir 'Files\rustyfiles.exe'))){$selected['Files']=$true}
    if((Test-Path (Join-Path $installDir 'TaskManager\OrbitTaskManager.exe')) -or (Test-Path (Join-Path $installDir 'TaskManager\Argus.exe'))){$selected['TaskManager']=$true}
} else {
    foreach($name in $knownPacks){
        if($name -eq 'Sync' -and $Basic){continue}
        if(Test-Path (Join-Path $PSScriptRoot "modules\Orbit-$name.zip")){$selected[$name]=$true}
    }
}
$selectedWidgets=$null
if($PSBoundParameters.ContainsKey('Widgets')){
    $selectedWidgets=@{}
    foreach($w in ($Widgets -split ',')){
        $name=$w.Trim()
        if($name){$selectedWidgets[$name]=$true}
    }
}
if($Configured){$withVpn=[bool]$ConnectVpn}
$withSync=[bool]$selected['Sync']
$edition=if($withSync){'Enhanced'}elseif($selected.Count -gt 0){'Standard'}else{'Core'}

function Set-SectionSetting($text,$section,$name,$value){
    $flag=if($value){'true'}else{'false'}
    $secRx='(?ms)(^\['+[regex]::Escape($section)+'\]\r?\n)(.*?)(?=^\[|\z)'
    if($text -match $secRx){
        $head=$Matches[1];$body=$Matches[2]
        $pat='(?m)^'+[regex]::Escape($name)+'\s*=\s*(true|false)[ \t]*\r?$'
        if($body -match $pat){$newBody=[regex]::Replace($body,$pat,"$name = $flag")}
        else{$newBody="$name = $flag"+[Environment]::NewLine+$body}
        return [regex]::Replace($text,$secRx,($head+$newBody))
    }
    return $text
}
function Set-AiInOrder($text,$enabled){
    $secRx='(?ms)(^\[bar\]\r?\n)(.*?)(?=^\[|\z)'
    if($text -notmatch $secRx){return $text}
    $head=$Matches[1];$body=$Matches[2]
    $pat='(?m)^order\s*=\s*\[(.*?)\][ \t]*\r?$'
    if($body -notmatch $pat){return $text}
    $items=@($Matches[1] -split ',' | ForEach-Object { $_.Trim().Trim('"') } | Where-Object { $_ })
    if($enabled){
        if($items -notcontains 'ai'){
            $appsIdx=[Array]::IndexOf($items,'apps')
            $list=New-Object System.Collections.Generic.List[string]
            foreach($it in $items){
                if($appsIdx -ge 0 -and $list.Count -eq $appsIdx){$list.Add('ai')}
                $list.Add($it)
            }
            if($list -notcontains 'ai'){$list.Add('ai')}
            $items=$list.ToArray()
        }
    } else {
        $items=@($items | Where-Object { $_ -ne 'ai' })
    }
    $quoted=($items | ForEach-Object { '"'+$_+'"' }) -join ', '
    $newBody=[regex]::Replace($body,$pat,"order = [$quoted]")
    return [regex]::Replace($text,$secRx,($head+$newBody))
}
function Set-OrbitShortcut($path,$target,$minimized){
    $link=(New-Object -ComObject WScript.Shell).CreateShortcut($path)
    $link.TargetPath=$target;$link.WorkingDirectory=Split-Path $target
    if($minimized){$link.WindowStyle=7}
    $link.Save()
}
function Get-OrbitDirProcesses($dir){
    $prefix=(Resolve-OrbitPath $dir).TrimEnd('\')+'\'
    @(Get-Process -Name 'smooth','send','HaloBattery','HaloBattery.Settings','Silky','OrbitBattery','OrbitConvert','ffmpeg','Everything','OrbitFiles','OrbitTaskManager','rustyfiles','rustyfiles-shellguard','directlook','Argus' -ErrorAction SilentlyContinue | Where-Object {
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
        Stop-Process -InputObject $proc -Force -ErrorAction SilentlyContinue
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
function Expand-OrbitPack($packName,$destination) {
    $zipName="Orbit-$packName.zip"
    if(!$packHashes.ContainsKey($zipName)){throw "Missing hash for $zipName"}
    $sha=$packHashes[$zipName]
    $file=Join-Path $PSScriptRoot "modules\$zipName"
    if($TestFolder -and $env:ORBIT_TEST_PACKS -and !(Test-Path -LiteralPath $file)){
        $candidate=Join-Path $env:ORBIT_TEST_PACKS $zipName
        if(Test-Path -LiteralPath $candidate){$file=$candidate}
    }
    $download=!(Test-Path -LiteralPath $file)
    if($download){
        $file=Join-Path $stage $zipName
        $url="https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.7.3/$zipName"
        Write-Output "Downloading $zipName for Smooth Orbit"
        $client=New-Object Net.WebClient
        try{$client.DownloadFile($url,$file)}finally{$client.Dispose()}
    }
    if((Get-OrbitHash $file) -ne $sha){throw "Checksum mismatch ($zipName)"}
    $tmp=Join-Path $stage ('ext-'+$packName)
    $null=New-Item -ItemType Directory -Force -Path $tmp
    $z=[IO.Compression.ZipFile]::OpenRead($file)
    try{
        $base=[IO.Path]::GetFullPath($tmp).TrimEnd('\')+'\'
        foreach($e in $z.Entries){
            if([string]::IsNullOrEmpty($e.Name)){continue}
            $dest=[IO.Path]::GetFullPath([IO.Path]::Combine($base,$e.FullName))
            if(!$dest.StartsWith($base,[StringComparison]::OrdinalIgnoreCase)){throw "Invalid archive entry in $zipName"}
            $null=New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($dest))
            $in=$e.Open()
            try{
                $out=[IO.File]::Create($dest)
                try{$in.CopyTo($out)}finally{$out.Dispose()}
            }finally{$in.Dispose()}
        }
    }finally{$z.Dispose()}
    if($packName -eq 'Sync'){
        $syncVersion='syncthing-windows-amd64-v2.2.0'
        $syncRoot=Join-Path $profileDir 'Tools'
        $null=New-Item -ItemType Directory -Force -Path $syncRoot
        $syncDir=Join-Path $syncRoot $syncVersion
        $source=Join-Path $tmp $syncVersion
        if(!(Test-Path "$source\syncthing.exe")){throw 'Missing Syncthing'}
        if(!(Test-Path $syncDir)){Move-Item -LiteralPath $source -Destination $syncDir}
        elseif((Get-OrbitHash "$source\syncthing.exe") -ne (Get-OrbitHash "$syncDir\syncthing.exe")){throw 'Unexpected Syncthing binary'}
        foreach($doc in 'Syncthing.md','LAN.txt','Server.txt'){
            $docPath=Join-Path $tmp $doc
            if(Test-Path -LiteralPath $docPath){Copy-Item -LiteralPath $docPath -Destination $destination -Force}
        }
    } else {
        Get-ChildItem -LiteralPath $tmp -Force | ForEach-Object {
            Copy-Item -LiteralPath $_.FullName -Destination $destination -Recurse -Force
        }
    }
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    if($download){Remove-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue}
}
try {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    foreach($packName in @('Transfer','Search','Battery','Converter','CpuTemp','Sync','Files','TaskManager')){
        if($selected[$packName]){Expand-OrbitPack $packName $stage}
    }
} catch {
    if($Update){Write-OrbitInstallError $_}
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    throw
}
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
    $settings=Set-SectionSetting $settings 'bar' 'show_incy' $withVpn
    $settings=Set-SectionSetting $settings 'bar' 'show_sync' $withSync
    $settings=Set-SectionSetting $settings 'bar' 'localsend' ([bool]$selected['Transfer'])
    $settings=Set-SectionSetting $settings 'bar' 'show_files' ([bool]$selected['Transfer'])
    $settings=Set-SectionSetting $settings 'bar' 'show_halo' ([bool]$selected['Battery'])
    $settings=Set-SectionSetting $settings 'bar' 'conversion' ([bool]$selected['Converter'])
    $settings=Set-SectionSetting $settings 'bar' 'show_converter' ([bool]$selected['Converter'])
    $settings=Set-SectionSetting $settings 'bar' 'conversion_media' ([bool]$selected['Converter'])
    $settings=Set-SectionSetting $settings 'search' 'everything' ([bool]$selected['Search'])
    $settings=Set-SectionSetting $settings 'bar' 'files_default' ([bool]$selected['Files'])
    $settings=Set-SectionSetting $settings 'bar' 'replace_explorer' ([bool]$selected['Files'])
    $settings=Set-SectionSetting $settings 'bar' 'replace_taskmgr' ([bool]$selected['TaskManager'])
    if($selectedWidgets -ne $null){
        $wMeters=[bool]$selectedWidgets['Meters']
        $settings=Set-SectionSetting $settings 'meters' 'memory' $wMeters
        $settings=Set-SectionSetting $settings 'meters' 'cpu' $wMeters
        $settings=Set-SectionSetting $settings 'meters' 'gpu' $wMeters
        $settings=Set-SectionSetting $settings 'meters' 'network' $wMeters
        $settings=Set-SectionSetting $settings 'meters' 'disk' $wMeters
        $wClip=[bool]$selectedWidgets['Clipboard']
        $settings=Set-SectionSetting $settings 'home' 'stash' $wClip
        $settings=Set-SectionSetting $settings 'feeds' 'clipboard' $wClip
        $settings=Set-SectionSetting $settings 'alerts' 'shots' $wClip
        $wHome=[bool]$selectedWidgets['Home']
        $settings=Set-SectionSetting $settings 'home' 'media' $wHome
        $settings=Set-SectionSetting $settings 'home' 'timer' $wHome
        $settings=Set-SectionSetting $settings 'home' 'todo' $wHome
        $settings=Set-SectionSetting $settings 'home' 'notifications' $wHome
        $settings=Set-SectionSetting $settings 'home' 'calendar' $wHome
        $wPreview=[bool]$selectedWidgets['Preview']
        $settings=Set-SectionSetting $settings 'bar' 'file_preview' $wPreview
        $settings=Set-SectionSetting $settings 'bar' 'paste_file' $wPreview
        $settings=Set-AiInOrder $settings ([bool]$selectedWidgets['Ai'])
    } else {
        $settings=Set-SectionSetting $settings 'bar' 'file_preview' $true
        $settings=Set-SectionSetting $settings 'bar' 'paste_file' $true
    }
}
function Invoke-OrbitLegacyCleanup($targetDir,$parentDir,$profDir,$excludeStage,$excludeBackup,$isLive){
    $removed=0
    $legacyFiles=@(
        'Silky\Silky.exe','Silky\HaloBattery.exe','Silky\HaloBattery.Settings.exe',
        'Files\rustyfiles.exe','Files\current\rustyfiles.exe','Files\current\rustyfiles-shellguard.exe',
        'Files\current\rustyfiles-launcher.exe','Files\current\update.exe',
        'TaskManager\Argus.exe','servers.py','sync_now.py'
    )
    foreach($rel in $legacyFiles){
        $fp=Join-Path $targetDir $rel
        if(Test-Path -LiteralPath $fp -PathType Leaf){
            try{
                $item=Get-Item -LiteralPath $fp -Force
                if(($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0){
                    Remove-Item -LiteralPath $fp -Force -ErrorAction Stop
                    $removed++
                }
            }catch{}
        }
    }
    if(Test-Path -LiteralPath $parentDir -PathType Container){
        foreach($d in Get-ChildItem -LiteralPath $parentDir -Directory -Force -ErrorAction SilentlyContinue){
            if($d.Name -notlike 'Orbit-stage-*' -and $d.Name -notlike 'Orbit-backup-*'){continue}
            if($excludeStage -and ($d.FullName -ieq $excludeStage)){continue}
            if($excludeBackup -and ($d.FullName -ieq $excludeBackup)){continue}
            if(($d.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0){
                try{Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction Stop;$removed++}catch{}
            }
        }
    }
    foreach($sub in @('Silky','Search','TaskManager','Files\current','Files')){
        $dp=Join-Path $targetDir $sub
        if(Test-Path -LiteralPath $dp -PathType Container){
            $item=Get-Item -LiteralPath $dp -Force -ErrorAction SilentlyContinue
            if($item -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0){
                $entries=@(Get-ChildItem -LiteralPath $dp -Force -ErrorAction SilentlyContinue)
                if($entries.Count -eq 0){
                    try{Remove-Item -LiteralPath $dp -Force -ErrorAction Stop;$removed++}catch{}
                }
            }
        }
    }
    if($isLive){
        $tempRoot=[IO.Path]::GetTempPath()
        foreach($d in Get-ChildItem -LiteralPath $tempRoot -Directory -Force -ErrorAction SilentlyContinue){
            if(($d.Name -like 'OrbitSetup-*' -or $d.Name -like 'SmoothOrbit-*') -and (($d.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0)){
                try{Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction Stop;$removed++}catch{}
            }
        }
        foreach($f in Get-ChildItem -LiteralPath $tempRoot -File -Filter 'orbit-tm-task-*.xml' -Force -ErrorAction SilentlyContinue){
            try{Remove-Item -LiteralPath $f.FullName -Force -ErrorAction Stop;$removed++}catch{}
        }
        try{
            $tasks=@(Get-ScheduledTask -ErrorAction SilentlyContinue)
            $hasSidQuick=@($tasks | Where-Object {$_.TaskName -like 'SmoothOrbit-QuickStart-*'}).Count -gt 0
            foreach($t in $tasks){
                $tn=$t.TaskName
                if($tn -eq 'SmoothOrbit-QuickStart' -and $hasSidQuick){
                    Unregister-ScheduledTask -TaskName $tn -Confirm:$false -ErrorAction SilentlyContinue;$removed++
                } elseif($tn -like 'SmoothOrbitCpu-*'){
                    Unregister-ScheduledTask -TaskName $tn -Confirm:$false -ErrorAction SilentlyContinue;$removed++
                } elseif($tn -eq 'SmoothOrbit-Files-Warmup' -and !(Test-Path (Join-Path $targetDir 'Files\current\OrbitFiles.exe')) -and !(Test-Path (Join-Path $targetDir 'Files\OrbitFiles.exe'))){
                    Unregister-ScheduledTask -TaskName $tn -Confirm:$false -ErrorAction SilentlyContinue;$removed++
                } elseif($tn -eq 'SmoothOrbit-TaskManager-Warmup' -and !(Test-Path (Join-Path $targetDir 'TaskManager\OrbitTaskManager.exe')) -and !(Test-Path 'C:\Program Files\Smooth Orbit\TaskManager\OrbitTaskManager.exe')){
                    Unregister-ScheduledTask -TaskName $tn -Confirm:$false -ErrorAction SilentlyContinue;$removed++
                }
            }
        }catch{}
        foreach($regPath in @('HKCU:\Software\Classes\Directory\shell\open\command','HKCU:\Software\Classes\Folder\shell\open\command')){
            try{
                if(Test-Path $regPath){
                    $val=(Get-ItemProperty -Path $regPath -Name '(default)' -ErrorAction SilentlyContinue).'(default)'
                    if($val -and ($val -like "*$targetDir\Files\*") -and ($val -match 'OrbitFiles\.exe|rustyfiles\.exe')){
                        Remove-ItemProperty -Path $regPath -Name '(default)' -ErrorAction SilentlyContinue;$removed++
                    }
                }
            }catch{}
        }
    }
    try{
        if(Test-Path -LiteralPath $profDir -PathType Container){
            $line='['+[DateTime]::Now.ToString('yyyy-MM-dd HH:mm:ss')+'] Install cleanup: removed='+$removed
            [IO.File]::AppendAllText((Join-Path $profDir 'cleanup.log'),($line+[Environment]::NewLine),$utf)
        }
    }catch{}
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
    # Keep the portable profile across updates, including when Files is temporarily deselected.
    $oldData=Join-Path $backup 'Files\data'
    if(Test-Path -LiteralPath $oldData -PathType Container){
        $newFiles=Join-Path $installDir 'Files'
        $null=New-Item -ItemType Directory -Force -Path $newFiles
        Copy-Item -LiteralPath $oldData -Destination $newFiles -Recurse -Force
    }
    if(!$TestFolder -and $selected['Files']){
        $helper=Start-Process -FilePath (Join-Path $installDir 'OrbitTools.exe') -ArgumentList 'files-default-on' -WindowStyle Hidden -Wait -PassThru
        if($helper.ExitCode -ne 0){Write-OrbitInstallError 'Не удалось назначить Orbit Files для папок и дисков.'}
    }
    if(!$TestFolder -and !$selected['Files'] -and (Test-Path -LiteralPath (Join-Path $backup 'Files'))){
        $helper=Start-Process -FilePath (Join-Path $installDir 'OrbitTools.exe') -ArgumentList 'files-default-off' -WindowStyle Hidden -Wait -PassThru
        if($helper.ExitCode -ne 0){throw 'Не удалось восстановить открытие папок Windows.'}
    }
    if(!$TestFolder -and $selected['TaskManager'] -and (Test-Path -LiteralPath (Join-Path $installDir 'TaskManager\OrbitTaskMgrLauncher.exe')) -and !(Test-Path -LiteralPath 'C:\Program Files\Smooth Orbit\TaskManager\OrbitTaskMgrLauncher.exe')){
        Start-Process -FilePath (Join-Path $installDir 'OrbitTools.exe') -ArgumentList 'taskmgr-system-on' -WindowStyle Hidden
    }
    if(!$TestFolder -and !$selected['TaskManager'] -and (Test-Path -LiteralPath 'C:\Program Files\Smooth Orbit\TaskManager\OrbitTaskMgrLauncher.exe')){
        Start-Process -FilePath (Join-Path $installDir 'OrbitTools.exe') -ArgumentList 'taskmgr-system-off' -WindowStyle Hidden
    }
    if($withVpn -and !$Update){[IO.File]::WriteAllText($vpnPath,$incyPath,$utf)}
    if(!$hadConfig -or $raw -cne $settings){[IO.File]::WriteAllText($config,$settings,$utf)}
    if($CleanLegacy -or $Update){
        try{Invoke-OrbitLegacyCleanup $installDir $parent $profileDir $stage $backup (!$TestFolder)}catch{Write-OrbitInstallError $_}
    }
    if($TestFolder){Write-Output "Staged $edition";exit 0}
    $process=Start-Process -FilePath $live -WorkingDirectory $installDir -PassThru
    Start-Sleep -Seconds 3
    if($process.HasExited){throw 'Orbit не запустился.'}
    if(Test-Path -LiteralPath $backup){Remove-Item -LiteralPath $backup -Recurse -Force -ErrorAction SilentlyContinue}
    try{
        $uninstKey='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\SmoothOrbit'
        $null=New-Item -Path $uninstKey -Force
        $uninstExe=Join-Path $installDir 'Smooth-Orbit-Uninstall.exe'
        $sizeKb=[int][math]::Floor(((Get-ChildItem -LiteralPath $installDir -File -Recurse -ErrorAction SilentlyContinue | Measure-Object -Property Length -Sum).Sum)/1KB)
        Set-ItemProperty -Path $uninstKey -Name 'DisplayName' -Value 'Smooth Orbit'
        Set-ItemProperty -Path $uninstKey -Name 'DisplayVersion' -Value '1.7.3'
        Set-ItemProperty -Path $uninstKey -Name 'Publisher' -Value 'Nulevka'
        Set-ItemProperty -Path $uninstKey -Name 'DisplayIcon' -Value $live
        Set-ItemProperty -Path $uninstKey -Name 'InstallLocation' -Value $installDir
        Set-ItemProperty -Path $uninstKey -Name 'UninstallString' -Value ('"'+$uninstExe+'"')
        Set-ItemProperty -Path $uninstKey -Name 'NoModify' -Value 1 -Type DWord
        Set-ItemProperty -Path $uninstKey -Name 'NoRepair' -Value 1 -Type DWord
        Set-ItemProperty -Path $uninstKey -Name 'EstimatedSize' -Value $sizeKb -Type DWord
    }catch{Write-OrbitInstallError $_}
} catch {
    if($Update){Write-OrbitInstallError $_}
    function Invoke-OrbitLegacyCleanup($targetDir,$parentDir,$profDir,$excludeStage,$excludeBackup,$isLive){
    $removed=0
    $legacyFiles=@(
        'Silky\Silky.exe','Silky\HaloBattery.exe','Silky\HaloBattery.Settings.exe',
        'Files\rustyfiles.exe','Files\current\rustyfiles.exe','Files\current\rustyfiles-shellguard.exe',
        'Files\current\rustyfiles-launcher.exe','Files\current\update.exe',
        'TaskManager\Argus.exe','servers.py','sync_now.py'
    )
    foreach($rel in $legacyFiles){
        $fp=Join-Path $targetDir $rel
        if(Test-Path -LiteralPath $fp -PathType Leaf){
            try{
                $item=Get-Item -LiteralPath $fp -Force
                if(($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0){
                    Remove-Item -LiteralPath $fp -Force -ErrorAction Stop
                    $removed++
                }
            }catch{}
        }
    }
    if(Test-Path -LiteralPath $parentDir -PathType Container){
        foreach($d in Get-ChildItem -LiteralPath $parentDir -Directory -Force -ErrorAction SilentlyContinue){
            if($d.Name -notlike 'Orbit-stage-*' -and $d.Name -notlike 'Orbit-backup-*'){continue}
            if($excludeStage -and ($d.FullName -ieq $excludeStage)){continue}
            if($excludeBackup -and ($d.FullName -ieq $excludeBackup)){continue}
            if(($d.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0){
                try{Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction Stop;$removed++}catch{}
            }
        }
    }
    foreach($sub in @('Silky','Search','TaskManager','Files\current','Files')){
        $dp=Join-Path $targetDir $sub
        if(Test-Path -LiteralPath $dp -PathType Container){
            $item=Get-Item -LiteralPath $dp -Force -ErrorAction SilentlyContinue
            if($item -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0){
                $entries=@(Get-ChildItem -LiteralPath $dp -Force -ErrorAction SilentlyContinue)
                if($entries.Count -eq 0){
                    try{Remove-Item -LiteralPath $dp -Force -ErrorAction Stop;$removed++}catch{}
                }
            }
        }
    }
    if($isLive){
        $tempRoot=[IO.Path]::GetTempPath()
        foreach($d in Get-ChildItem -LiteralPath $tempRoot -Directory -Force -ErrorAction SilentlyContinue){
            if(($d.Name -like 'OrbitSetup-*' -or $d.Name -like 'SmoothOrbit-*') -and (($d.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0)){
                try{Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction Stop;$removed++}catch{}
            }
        }
        foreach($f in Get-ChildItem -LiteralPath $tempRoot -File -Filter 'orbit-tm-task-*.xml' -Force -ErrorAction SilentlyContinue){
            try{Remove-Item -LiteralPath $f.FullName -Force -ErrorAction Stop;$removed++}catch{}
        }
        try{
            $tasks=@(Get-ScheduledTask -ErrorAction SilentlyContinue)
            $hasSidQuick=@($tasks | Where-Object {$_.TaskName -like 'SmoothOrbit-QuickStart-*'}).Count -gt 0
            foreach($t in $tasks){
                $tn=$t.TaskName
                if($tn -eq 'SmoothOrbit-QuickStart' -and $hasSidQuick){
                    Unregister-ScheduledTask -TaskName $tn -Confirm:$false -ErrorAction SilentlyContinue;$removed++
                } elseif($tn -like 'SmoothOrbitCpu-*'){
                    Unregister-ScheduledTask -TaskName $tn -Confirm:$false -ErrorAction SilentlyContinue;$removed++
                } elseif($tn -eq 'SmoothOrbit-Files-Warmup' -and !(Test-Path (Join-Path $targetDir 'Files\current\OrbitFiles.exe')) -and !(Test-Path (Join-Path $targetDir 'Files\OrbitFiles.exe'))){
                    Unregister-ScheduledTask -TaskName $tn -Confirm:$false -ErrorAction SilentlyContinue;$removed++
                } elseif($tn -eq 'SmoothOrbit-TaskManager-Warmup' -and !(Test-Path (Join-Path $targetDir 'TaskManager\OrbitTaskManager.exe')) -and !(Test-Path 'C:\Program Files\Smooth Orbit\TaskManager\OrbitTaskManager.exe')){
                    Unregister-ScheduledTask -TaskName $tn -Confirm:$false -ErrorAction SilentlyContinue;$removed++
                }
            }
        }catch{}
        foreach($regPath in @('HKCU:\Software\Classes\Directory\shell\open\command','HKCU:\Software\Classes\Folder\shell\open\command')){
            try{
                if(Test-Path $regPath){
                    $val=(Get-ItemProperty -Path $regPath -Name '(default)' -ErrorAction SilentlyContinue).'(default)'
                    if($val -and ($val -like "*$targetDir\Files\*") -and ($val -match 'OrbitFiles\.exe|rustyfiles\.exe')){
                        Remove-ItemProperty -Path $regPath -Name '(default)' -ErrorAction SilentlyContinue;$removed++
                    }
                }
            }catch{}
        }
    }
    try{
        if(Test-Path -LiteralPath $profDir -PathType Container){
            $line='['+[DateTime]::Now.ToString('yyyy-MM-dd HH:mm:ss')+'] Install cleanup: removed='+$removed
            [IO.File]::AppendAllText((Join-Path $profDir 'cleanup.log'),($line+[Environment]::NewLine),$utf)
        }
    }catch{}
}
if(Test-Path -LiteralPath $installDir){Move-Item -LiteralPath $installDir -Destination ($stage+'.failed')}
    if(Test-Path -LiteralPath $backup){Move-Item -LiteralPath $backup -Destination $installDir}
    if($hadConfig){[IO.File]::WriteAllText($config,$raw,$utf)}
    if(!$TestFolder -and (Test-Path -LiteralPath $live)){Start-Process -FilePath $live -WorkingDirectory $installDir}
    throw
}
try {
    $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    if($InstallCpu -and $selected['CpuTemp'] -and !(Get-ScheduledTask -TaskName "SmoothOrbit-CPU-$sid" -ErrorAction SilentlyContinue)){
        $setup=Join-Path $installDir 'CPU-Temp.exe'
        Start-Process -FilePath $setup -ArgumentList '--install'
    }
} catch {Write-OrbitInstallError $_}
Set-OrbitShortcut (Join-Path ([Environment]::GetFolderPath('Programs')) 'Smooth Orbit.lnk') $live $false
if(!$Update){
    $run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $taskName="SmoothOrbit-QuickStart-$sid"
    # Clean up legacy non-SID task from older installers to avoid duplicate autostart entries.
    Unregister-ScheduledTask -TaskName 'SmoothOrbit-QuickStart' -Confirm:$false -ErrorAction SilentlyContinue
    if($AtLogin){
        try {
            $user=[Security.Principal.WindowsIdentity]::GetCurrent().Name
            $action=New-ScheduledTaskAction -Execute $live -WorkingDirectory $installDir
            $trigger=New-ScheduledTaskTrigger -AtLogOn -User $user
            $principal=New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
            $settings=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
            Register-ScheduledTask -TaskName $taskName -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null
            Remove-ItemProperty $run -Name 'Smooth Orbit' -ErrorAction SilentlyContinue
        } catch {
            Set-ItemProperty $run -Name 'Smooth Orbit' -Value ('"'+$live+'"')
        }
    } else {
        Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue
        Remove-ItemProperty $run -Name 'Smooth Orbit' -ErrorAction SilentlyContinue
    }
}
