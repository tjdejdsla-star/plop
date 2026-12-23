# 사람이 보게 될 모습을 찍는다: 내용이 든 홈과 결과, 어두움, 화면 배율, 트레이와 메뉴, 한 줄 창, 허용 알림. check.ps1 이 부른다.
# Claude 노릇은 acted.py 가 한다. 화면의 말은 한국어로 맞춘다(받을 사람이 보는 그대로).
function Config($lang) { "{`"lang`":`"$lang`"}" | Set-Content "$data\config.json" -Encoding utf8NoBOM }
function Both($name, [scriptblock]$what) {
    foreach ($dark in $false, $true) {
        Set-Dark $dark
        Start-Sleep 2
        & $what "$name-$(if ($dark) { '어두움' } else { '밝음' })"
    }
    Set-Dark $false
}
# 트레이에서 오른쪽 단추를 누른 것과 같은 말을 plop 에 보낸다
function Tray-Menu($name) {
    $shell = Named 'plop.shell'
    $null = [Win]::PostMessage($shell, 0x8002, [IntPtr](900 * 65536 + 1500), [IntPtr]0x7B)
    Start-Sleep 1
    Shot $name (Named '#32768')
    $null = [Win]::PostMessage($shell, 0x1F, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep 1
}
# 숨은 트레이 그림들을 펼쳐 찍는다. 단추의 이름은 윈도우의 언어를 따른다
function Tray-Icons($name) {
    $bar = Named 'Shell_TrayWnd'
    if (-not (Press-In $bar @('Show Hidden Icons', '숨겨진 아이콘 표시') 5)) { Write-Host '숨은 트레이 그림을 펼치지 못했어요'; Shot $name; return }
    Start-Sleep 2
    Shot $name
    $null = Press-In $bar @('Show Hidden Icons', 'Hide', '숨겨진 아이콘 표시', '숨기기') 3
}
# 그 창과 그 안에 적힌 글 모두
function Words($h) { $UI::FromHandle($h).FindAll($Tree::Subtree, [System.Windows.Automation.Condition]::TrueCondition).Current.Name -join ' | ' }
# 설치 화면을 처음부터 끝까지. 켜진 채로 다시 까는 것이기도 하다
function Setup-Again {
    $s = Start-Process $Setup '/LANG=1042' -PassThru
    $asked = Wait-For { $s.Refresh(); $s.MainWindowHandle -ne 0 } 20
    Start-Sleep 1
    Shot '10-설치-처음' $s.MainWindowHandle
    $korean = (Words $s.MainWindowHandle) -match '한 줄로 맡기면'
    Row '설치 화면이 한국어' $korean 'True' $korean
    $null = [Win]::PostMessage($s.MainWindowHandle, 0x111, [IntPtr]1, [IntPtr]::Zero)
    $t = Wait-For { (Words $s.MainWindowHandle) -match '다 깔았어요|아직 켜져' } 60
    Write-Host "     파일을 바꾸기까지 $t ms"
    Shot '11-설치-끝' $s.MainWindowHandle
    $null = [Win]::PostMessage($s.MainWindowHandle, 0x111, [IntPtr]1, [IntPtr]::Zero)
    $ended = $s.WaitForExit(20000)
    $w = Wait-For { (Window) -ne [IntPtr]::Zero } 20
    Row '설치 화면으로 다시 깔기' "창이 뜸 $($asked -ge 0), 끝남 $ended, plop 이 켜짐 $($w -ge 0)" '' ($asked -ge 0 -and $ended -and $w -ge 0)
    if (-not $ended) {
        Write-Host (Words $s.MainWindowHandle)
        Get-CimInstance Win32_Process -Filter "Name='plop.exe'" | ForEach-Object { Write-Host "$($_.ProcessId) <- $($_.ParentProcessId) $($_.CommandLine)" }
        $s.Kill()
    }
    Log | Select-Object -Last 6 | ForEach-Object { Write-Host "     $_" }
}

Quit-Plop
Config 'ko'
$env:PYTHONUTF8 = '1'
"@python `"$PSScriptRoot\acted.py`" %*" | Set-Content "$Out\claude.cmd" -Encoding ascii
$env:PLOP_CLAUDE = "$Out\claude.cmd"
$null = Open-Plop
if (-not (Invoke-RestMethod "$url/firstrun").done_at) { $null = Tell-Plop '/firstrun' @{ folders = @(); perm = 'basic'; awake = $true } }
$null = Tell-Plop '/capture' @{ text = '제주 2박 3일 가족 여행 일정 짜 줘'; from = 'windows' }
$t = Wait-For { @((Invoke-RestMethod "$url/state").done).Count -gt 0 } 60
Row '맡긴 일이 끝나기까지' "$t ms" '' ($t -ge 0)
$null = [Win]::SetWindowPos((Window), [IntPtr]::Zero, 330, 110, 1240, 820, 0x14)
Quit-Plop
$null = Open-Plop
Start-Sleep 5
Both '3-홈' { param($n) Shot $n (Window) }
Shot '3-홈-전체'
# 우리가 부르지 않은 명령 창이 떠 있으면 누가 띄웠는지 적는다
Get-CimInstance Win32_Process | Where-Object Name -in 'wsl.exe', 'bash.exe', 'conhost.exe', 'OpenConsole.exe' | ForEach-Object {
    $up = Get-CimInstance Win32_Process -Filter "ProcessId=$($_.ParentProcessId)"
    Write-Host "     $($_.Name) [$($_.CommandLine)] <- $($up.Name) [$($up.CommandLine)]"
}
$null = Open-Plop @('--open=thread:1')
Start-Sleep 5
Both '3-결과' { param($n) Shot $n (Window) }

# ---- 크게, 반쪽, 가장 작게
$null = [Win]::ShowWindow((Window), 3); Start-Sleep 2; Shot '3-크게-전체'
$null = [Win]::ShowWindow((Window), 9); Start-Sleep 1
$null = [Win]::SetWindowPos((Window), [IntPtr]::Zero, 0, 0, 1, 1, 0x16); Start-Sleep 2; Shot '3-가장-작게' (Window)
$null = [Win]::SetWindowPos((Window), [IntPtr]::Zero, 330, 110, 1240, 820, 0x14); Start-Sleep 1

# ---- 한 줄 창과 트레이
Both '4-한줄' { param($n) Start-Process $exe -ArgumentList '--line' -Wait; Start-Sleep 1; Shot $n (Named 'plop.line'); Shot "$n-전체"; Start-Process $exe -Wait }
Both '7-메뉴' { param($n) Tray-Menu $n }
Both '8-트레이' { param($n) Tray-Icons "$n-전체" }

# ---- 허용 알림: 창을 닫아 둔 채로 받는다
$null = [Win]::PostMessage((Window), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
& "$PSScriptRoot\press.ps1" -Loud -Out $Out
$null = Tell-Plop '/capture' @{ text = '사진 정리하는 도구 하나 설치해 줘'; from = 'windows' }
& "$PSScriptRoot\press.ps1" -Name '^(허용|Allow)$' -Out $Out -Seconds 60
$t = Wait-For { -not @((Invoke-RestMethod "$url/state").asks).Count } 10
Row '알림에서 허용 누르기' "$t ms 뒤에 카드가 닫힘" '' ($t -ge 0)

# ---- 화면 배율. 창을 닫았다 여는 것과 켜 둔 채 바뀌는 것 모두 본다
$null = Open-Plop
foreach ($percent in 125, 150, 175) {
    if (-not (Set-Scale $percent)) { break }
    Row "배율 $percent%" "창의 배율 $([math]::Round([Win]::GetDpiForWindow((Window)) / 0.96))%" "$percent%" ([math]::Round([Win]::GetDpiForWindow((Window)) / 0.96) -eq $percent)
    Shot "5-배율-$percent-전체"
}
$null = Set-Scale 100
