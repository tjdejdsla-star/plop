# 설치 파일을 묻지 않고 깔고, 켜고, 재고, 지운다. 사진과 숫자를 Out 폴더에 남긴다.
# GitHub Actions(windows.yml)가 부른다. 진짜 PC 에서도 돌지만 깔려 있는 plop 을 지우므로 시험용 계정에서만 돌린다.
param(
    [Parameter(Mandatory)][string]$Setup,
    [Parameter(Mandatory)][string]$Version,
    [string]$Out = 'check'
)
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\lib.ps1"
Set-Size 1920 1080
Clear-Desktop
Shot '0-바탕'

# ---- 깔기
$mb = [math]::Round((Get-Item $Setup).Length / 1MB, 2)
Row '설치 파일 크기' "$mb MB" '< 15 MB' ($mb -lt 15)
$t = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process $Setup '/S /BOOT' -Wait -PassThru
Row '조용히 깔기' "$([math]::Round($t.Elapsed.TotalSeconds, 1)) 초, 끝 번호 $($p.ExitCode)" '0' ($p.ExitCode -eq 0)
Row '실행 파일' "$([math]::Round((Get-Item $exe).Length / 1MB, 2)) MB, 판 $((Get-Item $exe).VersionInfo.ProductVersion)" $Version ((Get-Item $exe).VersionInfo.ProductVersion -eq $Version)
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\plop.lnk"
Row '시작 메뉴 바로 가기' (Test-Path $link) 'True' (Test-Path $link)
$un = Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\plop
Row '앱 목록' "$($un.DisplayName) $($un.DisplayVersion), $($un.EstimatedSize) KB" $Version ($un.DisplayVersion -eq $Version)
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$boot = (Get-ItemProperty $run).plop
Row '켤 때 함께 켜기' $boot '--tray' ($boot -like '*--tray')

# ---- 켜기(처음, 그리고 데워진 뒤). 화면을 기다리는 동안의 모습은 가장 오래 걸리는 처음에 찍는다
Start-Sleep 3   # 사람이 '마침'을 누르기까지. 그사이 설치 파일이 화면 부품의 자리를 차린다(plop --warm)
foreach ($round in '처음', '두 번째', '세 번째') {
    $o = Open-Plop -Meanwhile { if ($round -eq '처음') { Start-Sleep -Milliseconds 400; Shot '1-켜는-중' (Window) } }
    Row "$round 켜기 · 창이 보이기까지" "$($o.window) ms" '' ($o.window -ge 0)
    Row "$round 켜기 · 화면이 다 뜨기까지(창부터)" "$($o.drawn) ms" '' ($o.drawn -ge 0)
    if ($round -ne '세 번째') {
        Start-Sleep 4
        Quit-Plop
        Row "$round 끝내기" (@(Get-Process plop -ErrorAction SilentlyContinue).Count) '0' (@(Get-Process plop -ErrorAction SilentlyContinue).Count -eq 0)
    }
}
Start-Sleep 5
Shot '1-첫-안내' (Window)
$null = Measure-Plop '창이 열림' 0 0

# ---- 창 안의 단추가 듣는가: 첫 안내를 사람처럼 끝까지 눌러 넘긴다(AI 는 나중에 → 묻는 정도 → 아이폰은 나중에).
# 눌러도 화면이 그대로면 다시 누른다: 확인 도구가 화면을 처음 읽는 순간에는 브라우저가 그 누름을 흘려버릴 때가 있다
$later, $go = @('나중에', 'Later'), @('계속', 'Continue')
$over = { (Invoke-RestMethod "$url/firstrun").done_at }
$steps = @(@{ press = $later; then = { Find-In (Window) $go 1 } }, @{ press = $go; then = { Find-In (Window) $later 1 } }, @{ press = $later; then = $over })
$pressed = 0
foreach ($s in $steps) {
    foreach ($try in 1..3) {
        if ((Press-In (Window) $s.press 20) -and (Wait-For $s.then 6) -ge 0) { $pressed++; break }
        Write-Host "눌러도 그대로라 다시 누름($($s.press)): $try 번째"
    }
}
$kept = Wait-For $over 15
Row '창 안의 단추: 첫 안내 끝내기' "$pressed 번 누름, $(if ($kept -ge 0) { '몸통이 받음' } else { '몸통이 받지 않음' })" '3 번' ($pressed -eq 3 -and $kept -ge 0)
Start-Sleep 5
Shot '2-첫-안내-뒤' (Window)

# ---- 하나만 켜지기
Start-Process $exe -Wait
Row '두 번째로 켜도 하나' (@(Get-Process plop).Count) '1' (@(Get-Process plop).Count -eq 1)
$front = Wait-For { [Win]::GetForegroundWindow() -eq (Window) } 3
Row '창이 앞에 있음' ($front -ge 0) 'True' ($front -ge 0)

# ---- 단축키: 한 번 누르면 뜨고 다시 누르면 숨는다
Press-Keys 0x11, 0x10, 0x20
$on = Wait-For { Line-Shown } 3
Press-Keys 0x11, 0x10, 0x20
$off = Wait-For { -not (Line-Shown) } 3
Row 'Ctrl+Shift+Space' "뜸 $on ms, 숨음 $off ms" '' ($on -ge 0 -and $off -ge 0)

# ---- 닫기: 화면은 내려가고 몸통만. 다른 앱도 WebView2 를 쓰므로 우리 것만 센다
$null = [Win]::SetWindowPos((Window), [IntPtr]::Zero, 210, 130, 1010, 710, 0x14)
Start-Sleep 1
$null = [Win]::PostMessage((Window), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
$gone = Wait-For { @(Our-Web).Count -eq 0 } 20
Row '닫으면 화면 프로그램이 모두 내려감' "$gone ms" '' ($gone -ge 0)
Start-Sleep 15
$null = Measure-Plop '몸통만' 30 0
Measure-Cpu '몸통만' 20 0.1
Start-Sleep 30
$null = Measure-Plop '오래 쉼' 30 12
Row '닫아도 몸통이 답함' (Healthy) 'True' (Healthy)

# ---- 다시 열기(닫기 앞에 옮겨 둔 자리에서)
$o = Open-Plop
Row '다시 열기 · 창이 보이기까지' "$($o.window) ms" '< 300 ms' ($o.window -ge 0)
$r = [Win+R]::new()
$null = [Win]::GetWindowRect((Window), [ref]$r)
$at = "$($r.L),$($r.T) $($r.Rt - $r.L)x$($r.B - $r.T)"
Row '자리와 크기를 기억함' $at '210,130 1010x710' ($at -eq '210,130 1010x710')
Row '다시 열기 · 화면이 다 뜨기까지(창부터)' "$($o.drawn) ms" '' ($o.drawn -ge 0)
Quit-Plop

# ---- 화면이 어디서 시간을 쓰는지
# 관리자로 켠 프로그램에는 환경 변수가 듣지 않아 정책 자리에 적는다
$policy = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
$null = New-Item $policy -Force
Set-ItemProperty $policy 'plop.exe' '--remote-debugging-port=9333'
$null = Open-Plop
Start-Sleep 4
$NativeCommandUseErrorActionPreference = $false
node "$PSScriptRoot\speed.mjs" 9333 2>&1 | Tee-Object "$Out\speed.txt" | Out-Host
Remove-Item $policy
Quit-Plop

# ---- 꺼져 있을 때 알림을 눌러도 켜진다
try { [Win]::Press('open=set'); $w = Wait-For { (Window) -ne [IntPtr]::Zero } 20 } catch { $w = -1; Write-Host $_ }
Row '꺼져 있을 때 알림을 누름' $(if ($w -ge 0) { '켜지고 창이 열림' } else { '안 열림' }) '' ($w -ge 0)

# ---- AI 가 부르는 허용 통로(plop.exe gate). 창 프로그램이지만 표준 입출력으로 답해야 한다
$how = [Diagnostics.ProcessStartInfo]::new($exe, 'gate')
$how.UseShellExecute = $false
$how.RedirectStandardInput = $how.RedirectStandardOutput = $true
$gate = [Diagnostics.Process]::Start($how)
$gate.StandardInput.WriteLine('{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"check","version":"1"}}}')
$gate.StandardInput.Flush()
$line = $gate.StandardOutput.ReadLineAsync()
$answered = $line.Wait(5000) -and $line.Result -like '*"result"*'
$gate.StandardInput.Close()
$ended = $gate.WaitForExit(5000)
if (-not $ended) { $gate.Kill() }
Row 'plop.exe gate' "답함 $answered, 입력이 닫히면 끝남 $ended" '' ($answered -and $ended)

# ---- 내용이 든 화면, 어두움, 배율, 트레이, 알림
try { . "$PSScriptRoot\scene.ps1" } catch { Row '사진 찍기' "$_ ($($_.InvocationInfo.ScriptLineNumber) 줄)" '' $false }

# ---- 설치 화면(켜진 채로 다시 깐다)
Setup-Again

# ---- 화면 부품(WebView2)이 없으면 알려 주고 브라우저로 연다
Quit-Plop
$env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER = 'C:\nowhere'
Start-Process $exe
$told = Wait-For { (Named '#32770' 'plop') -ne 0 } 20
Start-Sleep 1
Shot '9-화면-부품-없음' (Named '#32770' 'plop')
$null = [Win]::PostMessage((Named '#32770' 'plop'), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
Row '화면 부품이 없을 때' $(if ($told -ge 0) { "알려 줌, 몸통이 답함 $(Healthy)" } else { '알리지 않음' }) '' ($told -ge 0 -and (Healthy))
Remove-Item Env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER
Copy-Item "$data\plop.log" $Out -ErrorAction SilentlyContinue
Log | Select-String '화면이 떴어요|창과 트레이|못했어요|멈췄어요|끝냈어요' | ForEach-Object { Write-Host $_ }

# ---- 켜진 채로 지우기
$p = Start-Process "$home_\uninstall.exe" "/S _?=$home_" -Wait -PassThru
Row '지우기' "끝 번호 $($p.ExitCode), 남은 plop $(@(Get-Process plop -ErrorAction SilentlyContinue).Count)" '0' ($p.ExitCode -eq 0 -and -not (Test-Path $exe) -and -not (Get-Process plop -ErrorAction SilentlyContinue))
Row '자료는 남음' (Test-Path "$data\plop.db") 'True' (Test-Path "$data\plop.db")
$left = @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\plop', 'HKCU:\Software\Classes\AppUserModelId\plop.app',
    'HKCU:\Software\Classes\CLSID\{5D0F6C3A-7E0B-4A58-9B63-2F1C8A47E911}', $link, "$env:LOCALAPPDATA\plop\webview") | Where-Object { Test-Path $_ }
if ((Get-ItemProperty $run).plop) { $left = @($left) + '시작 프로그램' }
Row '지운 뒤 남은 것' "$(@($left).Count) $left" '0' (-not $left)

# ---- 예전 앱(0.x)이 같은 자리에 켜져 있어도 바꿔 깐다. 그 앱은 --quit 을 몰라, 부르면 켜져서 남는다
$null = New-Item -ItemType Directory -Force $home_
$env:OLDER = '[assembly: System.Reflection.AssemblyFileVersion("0.2.0.0")] static class Older { static void Main() { System.Threading.Thread.Sleep(600000); } }'
powershell.exe -NoProfile -Command "Add-Type -TypeDefinition `$env:OLDER -OutputType WindowsApplication -OutputAssembly '$exe'"
Set-ItemProperty $run 'Hub' "`"$exe`" --tray"
$older = Start-Process $exe -PassThru
$p = Start-Process $Setup '/S' -PassThru
$ended = $p.WaitForExit(60000)
if (-not $ended) { $p.Kill() }
$now = (Get-Item $exe).VersionInfo.ProductVersion
$boot = (Get-ItemProperty $run).Hub
Row '예전 앱을 바꿔 깔기' "끝남 $ended, 예전 앱이 꺼짐 $($older.HasExited), 판 $now, 함께 켜기에 남은 것 $(if ($boot) { $boot } else { '없음' })" $Version ($ended -and $older.HasExited -and $now -eq $Version -and -not $boot)
Start-Process "$home_\uninstall.exe" "/S _?=$home_" -Wait

$rows | ConvertTo-Json | Set-Content "$Out\numbers.json" -Encoding utf8
$table = @('| 무엇 | 값 | 목표 | |', '|---|---|---|---|') + ($rows | ForEach-Object { "| $($_.what) | $($_.value) | $($_.goal) | $(if ($_.ok) { '됨' } else { '**안 됨**' }) |" })
if ($env:GITHUB_STEP_SUMMARY) { $table | Add-Content $env:GITHUB_STEP_SUMMARY -Encoding utf8 }
Write-Host "안 된 것: $failed"
exit [int]($failed -gt 0)
