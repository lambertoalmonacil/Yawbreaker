param([string]$Type)
$script:bad = 0
function Check([string]$What, [bool]$Ok) { if ($Ok) { "ok    $What" } else { "FAIL  $What"; $script:bad++ } }
$setup = (Get-Item *-setup.exe).FullName
$app = "$env:ProgramFiles\Yawbreaker"
$exe = "$app\Yawbreaker.exe"
$wanted = @{ joystick = 'vjoy', 'HidHide'; xbox = 'ViGEmBus', 'HidHide'; both = 'vjoy', 'ViGEmBus', 'HidHide'; view = @() }[$Type]
function Service($Name) { Test-Path "HKLM:\SYSTEM\CurrentControlSet\Services\$Name" }
function State($Name) { ((sc.exe query $Name | Select-String 'STATE') -split '\s+')[-1..-9] -match 'RUNNING|STOPPED' -join '' }
function Setup($Name, $Arguments) {
  $log = "$pwd\$Name.log"
  $time = Measure-Command { $script:p = Start-Process $setup "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /RESTARTEXITCODE=77 /LOG=`"$log`" $Arguments" -PassThru; $null = $p.Handle; if (-not $p.WaitForExit(400000)) { Get-Process | Sort-Object StartTime -ErrorAction SilentlyContinue | Select-Object -Last 15 Name, MainWindowTitle | Out-Host; $p.Kill() } }
  "-- $Name : exit $($p.ExitCode) in $([int]$time.TotalSeconds) s"
  Select-String 'installer exit code|Need to restart|message box|was not installed' $log | ForEach-Object { "      $($_.Line)" }
}
(Get-CimInstance Win32_OperatingSystem).Caption
foreach ($s in 'vjoy', 'HidHide', 'ViGEmBus') { Check "$s is not here yet" (-not (Service $s)) }

Setup install "/TYPE=$Type"
Check 'setup ends well' ($p.ExitCode -in 0, 77)
Check 'the program is there' (Test-Path $exe)
foreach ($s in 'vjoy', 'HidHide', 'ViGEmBus') {
  Check "$s $(if ($s -in $wanted) { 'installed' } else { 'left out' })" ((Service $s) -eq ($s -in $wanted))
  if (Service $s) { "      $s is $(State $s)" }
}
$stopped = @($wanted | Where-Object { (State $_) -ne 'RUNNING' })
"      not running: $($stopped -join ', ')"
if ($stopped.Count) { Check 'asks for a restart' ($p.ExitCode -eq 77) }

if ('vjoy' -in $wanted) { '-- vJoy as Yawbreaker sees it'; .\vjoy_info.exe 2>&1 | Select-Object -First 15 }
$cli = Get-ChildItem "$env:ProgramFiles\Nefarius Software Solutions" -Recurse -Filter HidHideCLI.exe -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
if ('HidHide' -in $wanted) {
  '-- HidHide as Yawbreaker sees it'; .\hidhide_info.exe 2>&1 | Select-Object -First 8
  # The setup leaves its own list alone: put the program on it, as the app does.
  Start-Process $cli "--app-reg `"$exe`"" -Wait -WindowStyle Hidden
  Check 'on the list of HidHide' ([bool](.\hidhide_info.exe 2>&1 | Select-String -SimpleMatch 'Yawbreaker.exe'))
}

'-- The app starts'
$run = Start-Process $exe -PassThru; Start-Sleep 8
Check 'the app stays open' (-not $run.HasExited)
Get-ChildItem "$env:APPDATA\Yawbreaker\logs\*.log" -ErrorAction SilentlyContinue | Get-Content | Select-Object -First 15
if (-not $run.HasExited) { $run.Kill(); $run.WaitForExit() }

Setup again "/TYPE=$Type"
Check 'a second time no driver is installed' (-not (Select-String 'installer exit code' again.log))
Setup update '/UPDATE=1'
Check 'an update installs no driver' (-not (Select-String 'installer exit code' update.log))
Start-Sleep 4
$open = @(Get-Process Yawbreaker -ErrorAction SilentlyContinue)
Check 'an update opens the app again' ($open.Count -ge 1)
$open | Stop-Process -Force; Start-Sleep 2

$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null }
Set-ItemProperty $run Yawbreaker "`"$exe`" --minimized"
$u = Start-Process "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -PassThru -Wait
Start-Sleep 3
"-- uninstall : exit $($u.ExitCode)"
Check 'the program is gone' (-not (Test-Path $exe))
Check 'it no longer starts with Windows' (-not (Get-ItemProperty $run).Yawbreaker)
foreach ($s in $wanted) { Check "$s stays" (Service $s) }
if ('HidHide' -in $wanted) { Check 'off the list of HidHide' (-not (.\hidhide_info.exe 2>&1 | Select-String -SimpleMatch 'Yawbreaker.exe')) }
"$script:bad failed"
exit [int]($script:bad -gt 0)
