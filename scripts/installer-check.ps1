# Installs ThabiPhone on Windows as a person would, on a computer that seems not
# to have "Windows Hypervisor Platform". Only for GitHub's machines: it hides a
# file of Windows and brings it back.
param([Parameter(Mandatory)][string]$Setup, [string]$Pictures = "seen")
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing

$app = "$env:LOCALAPPDATA\ThabiPhone\thabiphone.exe"
$library = "$env:SystemRoot\System32\WinHvPlatform.dll"
New-Item -ItemType Directory -Force $Pictures | Out-Null

function Save-Picture($name) {
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
    $picture.Save("$Pictures\$name.jpg", [System.Drawing.Imaging.ImageFormat]::Jpeg)
    "PIC $name 0 " + [Convert]::ToBase64String([IO.File]::ReadAllBytes("$PWD\$Pictures\$name.jpg"))
}
function Get-Answer { (Start-Process $app -ArgumentList "--virtualization" -PassThru -Wait).ExitCode }
function Get-Elements($process) {
    $of = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ProcessIdProperty), $process
    [System.Windows.Automation.AutomationElement]::RootElement.FindAll("Children", $of) |
        ForEach-Object { $_.FindAll("Descendants", [System.Windows.Automation.Condition]::TrueCondition) }
}
function Invoke-Button($element) {
    $element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}

if (Test-Path $app) {
    Start-Process "$env:LOCALAPPDATA\ThabiPhone\uninstall.exe" -ArgumentList "/S" -Wait
    for ($i = 0; (Test-Path $app) -and $i -lt 30; $i++) { Start-Sleep 1 }
}
takeown /f $library | Out-Null
icacls $library /grant "*S-1-5-32-544:F" | Out-Null
Rename-Item $library "WinHvPlatform.away"
try {
    # The installer may not be a child of this window's process, so it is found by its name.
    $installer = Start-Process $Setup -PassThru
    $asked = $false; $offered = $false; $last = ""
    $end = (Get-Date).AddMinutes(8)
    while (-not $offered -and (Get-Date) -lt $end) {
        Start-Sleep 1
        try { $elements = @(Get-Elements $installer.Id) } catch { continue }
        $names = $elements | ForEach-Object { $_.Current.Name } | Where-Object { $_ }
        $seen = $names -join " | "
        if ($seen -ne $last) { "seen: $seen"; $last = $seen }
        if ($seen -match "Switch it on now\?") {
            Save-Picture "question"; $asked = $true
            Invoke-Button ($elements | Where-Object { $_.Current.Name -eq "Yes" } | Select-Object -First 1)
            continue
        }
        if ($seen -match "still off") { Save-Picture "refused"; throw "Windows did not switch the feature on" }
        if ($seen -match "Reboot now") { Save-Picture "restart"; $offered = $true; break }
        $next = $elements | Where-Object { $_.Current.IsEnabled -and $_.Current.Name -match "^(Next >|I Agree|Install)$" } | Select-Object -First 1
        if ($next) { Invoke-Button $next }
    }
    if (-not $asked) { Save-Picture "unknown"; throw "The installer did not ask" }
    if (-not $offered) { Save-Picture "unknown"; throw "The installer did not offer the restart" }
    Stop-Process $installer
    $answer = Get-Answer
    if ($answer -notin 0, 10, 11) { throw "ThabiPhone answers $answer" }
    "without the library ThabiPhone answers $answer"
} finally {
    if (Test-Path $library) { Remove-Item "$env:SystemRoot\System32\WinHvPlatform.away" }
    else { Rename-Item "$env:SystemRoot\System32\WinHvPlatform.away" "WinHvPlatform.dll" }
}
$answer = Get-Answer
if ($answer -ne 0) { throw "ThabiPhone answers $answer on a computer that is ready" }
"a computer that is ready is not asked anything"
