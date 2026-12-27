# Starts a new, temporary Android with the engine of ThabiPhone, once for each way
# to draw it, and measures how long each start takes. The person's own phones are
# not touched. The results are in a folder on the desktop.
#
# A way is a mode of the engine, and a feature to set can follow after "|".
param(
    [string]$Engine = "$env:LOCALAPPDATA\ThabiPhone\engine",
    [string]$Image,
    [string[]]$Ways = @("host", "swiftshader_indirect"),
    [int]$Limit = 420,
    # Leaves the slow kernel console out, for fair times.
    [switch]$NoKernel,
    [string]$Out = "$([Environment]::GetFolderPath('Desktop'))\thabiphone-start-check"
)
$ErrorActionPreference = "Stop"

if (-not $Image) {
    $images = Get-ChildItem "$env:APPDATA\com.thabiphone.desktop\images" -Directory -ErrorAction SilentlyContinue |
        Where-Object { Test-Path "$($_.FullName)\source.properties" }
    if (-not $images) { Write-Host "No Android is downloaded in ThabiPhone yet."; return }
    $Image = @($images)[0].FullName
}
if (-not (Test-Path "$Engine\emulator\emulator.exe")) { Write-Host "ThabiPhone's engine is not in $Engine"; return }

# Only programs that come from ThabiPhone's own folder.
function Stop-Engine {
    Get-Process qemu-system-*, emulator, netsimd, adb -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($Engine, "OrdinalIgnoreCase") } |
        Stop-Process -Force -ErrorAction SilentlyContinue
}
function Get-Property($name) {
    (Select-String -Path "$Image\source.properties" -Pattern "^$([regex]::Escape($name))=(.*)$").Matches[0].Groups[1].Value
}

if (Get-Process thabiphone -ErrorAction SilentlyContinue) {
    Write-Host "Please close ThabiPhone first, then start this again."
    return
}
New-Item -ItemType Directory -Force $Out | Out-Null
Stop-Engine

$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
$system = Get-CimInstance Win32_OperatingSystem
$result = @(
    "processor: $($cpu.Name), $($cpu.NumberOfCores) cores, $($cpu.NumberOfLogicalProcessors) threads"
    "windows: $($system.Caption) $($system.BuildNumber)"
    "memory: $([int]($system.TotalVisibleMemorySize / 1024)) MB, free $([int]($system.FreePhysicalMemory / 1024)) MB"
)
Get-CimInstance Win32_VideoController | ForEach-Object { $result += "graphics: $($_.Name), driver $($_.DriverVersion)" }
try { Get-PhysicalDisk | ForEach-Object { $result += "disk: $($_.FriendlyName), $($_.MediaType)" } } catch { $result += "disk: unknown" }
$result += "android: $(Split-Path $Image -Leaf)"
$result | Tee-Object "$Out\result.txt" | Write-Host

$work = Join-Path $env:TEMP "thabiphone-start-check"
$number = 0
foreach ($way in $Ways) {
    $number++
    $mode, $feature = $way.Split("|")
    $features = (@("-Vulkan") + @($feature | Where-Object { $_ })) -join ","
    if (Test-Path $work) { Remove-Item -Recurse -Force $work }
    New-Item -ItemType Directory -Force "$work\thabiphone.avd", "$work\home" | Out-Null
    @(
        "avd.ini.encoding=UTF-8", "path=$work\thabiphone.avd", "target=android-$(Get-Property 'AndroidVersion.ApiLevel')"
    ) | Set-Content -Encoding ascii "$work\thabiphone.ini"
    # As ThabiPhone's own desktop, see avd.rs.
    @(
        "avd.ini.encoding=UTF-8", "AvdId=thabiphone", "image.sysdir.1=$($Image.Replace('\', '/'))/"
        "abi.type=x86_64", "tag.id=$(Get-Property 'SystemImage.TagId')", "hw.cpu.arch=x86_64", "hw.cpu.ncore=2"
        "hw.ramSize=2048", "disk.dataPartition.size=6144M", "hw.lcd.width=1600", "hw.lcd.height=900"
        "hw.lcd.density=200", "hw.lcd.vsync=30", "hw.gpu.enabled=yes", "hw.gpu.mode=$mode", "hw.keyboard=yes"
        "hw.camera.back=none", "hw.camera.front=none", "hw.audioInput=no", "hw.audioOutput=yes", "hw.sdCard=no"
    ) | Set-Content -Encoding ascii "$work\thabiphone.avd\config.ini"
    $env:ANDROID_AVD_HOME = $work
    $env:ANDROID_EMULATOR_HOME = "$work\home"
    $env:ANDROID_HOME = $Engine
    $env:ANDROID_ADB_SERVER_PORT = "15047"
    $env:ADB_LOCAL_TRANSPORT_MAX_PORT = "5553"

    $name = "$number-$($way -replace '[^a-zA-Z0-9]+', '-')"
    $log = "$Out\$name-engine.txt"
    Write-Host "`n$number of $($Ways.Count): $way (up to $([int]($Limit / 60)) minutes)"
    $options = "-avd thabiphone -accel on -gpu $mode -feature $features -no-window -no-boot-anim -no-metrics " +
        "-no-snapshot-load -no-snapshot-save -lowram -port 5596 $(if (-not $NoKernel) { '-show-kernel' }) " +
        "-logcat *:W -logcat-output `"$Out\$name-android.txt`""
    $begin = Get-Date
    $process = Start-Process "$Engine\emulator\emulator.exe" -ArgumentList $options -PassThru -NoNewWindow `
        -RedirectStandardOutput $log -RedirectStandardError "$Out\$name-errors.txt"
    $outcome = "not ready after $Limit s"
    while (((Get-Date) - $begin).TotalSeconds -lt $Limit) {
        Start-Sleep 1
        $seconds = [int]((Get-Date) - $begin).TotalSeconds
        if (Select-String -Path $log, "$Out\$name-errors.txt" -Pattern "Boot completed in" -Quiet -ErrorAction SilentlyContinue) {
            $outcome = "ready after $seconds s"
            break
        }
        if ($process.HasExited) { $outcome = "the engine ended after $seconds s, code $($process.ExitCode)"; break }
        if ($seconds % 15 -eq 0) { Write-Host "  $seconds s" }
    }
    $engineProcess = Get-Process qemu-system-* -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($engineProcess) { $outcome += ", processor time $([int]$engineProcess.CPU) s" }
    "${way}: $outcome" | Tee-Object -Append "$Out\result.txt" | Write-Host
    Stop-Engine
    Start-Sleep 3
}
Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
$zip = "$Out.zip"
Compress-Archive -Force -Path "$Out\*" -DestinationPath $zip
Write-Host "`nDone. Please send this file: $zip"
if (-not $env:CI) { explorer.exe "/select,$zip" }
