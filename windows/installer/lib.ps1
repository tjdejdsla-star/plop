# check.ps1 과 scene.ps1 이 함께 쓰는 것: 재기, 기다리기, 누르기, 찍기. 부르는 쪽이 $Out(사진을 둘 폴더)을 정해 둔다.
$home_ = "$env:LOCALAPPDATA\Programs\plop"
$exe = "$home_\plop.exe"
$data = "$env:LOCALAPPDATA\plop\data"
$url = 'http://127.0.0.1:8787'
$rows = [System.Collections.Generic.List[object]]::new()
$failed = 0

Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type -Path "$PSScriptRoot\Win.cs"
$UI = [System.Windows.Automation.AutomationElement]
$Tree = [System.Windows.Automation.TreeScope]

# ---- 적기와 기다리기
function Row($what, $value, $goal = '', $ok = $true) {
    $rows.Add([pscustomobject]@{ what = $what; value = "$value"; goal = $goal; ok = $ok })
    if (-not $ok) { $script:failed++ }
    Write-Host ("{0} {1}: {2} {3}" -f $(if ($ok) { 'ok  ' } else { 'FAIL' }), $what, $value, $(if ($goal) { "(goal $goal)" }))
}
function Wait-For([scriptblock]$check, [double]$seconds = 20) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    while ($t.Elapsed.TotalSeconds -lt $seconds) {
        if (& $check) { return [int]$t.ElapsedMilliseconds }
        Start-Sleep -Milliseconds 15
    }
    return -1
}

# ---- 창 찾기
function Named($class, $title = [NullString]::Value) { [Win]::FindWindow($class, $title) }
function Window { $h = Named 'plop.window'; if ($h -ne 0 -and [Win]::IsWindowVisible($h)) { $h } else { [IntPtr]::Zero } }
function Line-Shown { $h = Named 'plop.line'; $h -ne 0 -and [Win]::IsWindowVisible($h) }

# ---- plop 에게 묻기
function Healthy { try { (Invoke-WebRequest "$url/health" -TimeoutSec 1 -UseBasicParsing).StatusCode -eq 200 } catch { $false } }
function Log { Get-Content "$data\plop.log" -Encoding utf8 -ErrorAction SilentlyContinue }
function Drawn { @(Log | Select-String '화면이 떴어요: (\d+)ms') }
function Tell-Plop($path, $body) {
    Invoke-RestMethod "$url$path" -Method Post -ContentType 'application/json' -Headers @{ 'X-Plop-Settings' = 'direct' } -Body ([Text.Encoding]::UTF8.GetBytes(($body | ConvertTo-Json -Depth 5)))
}
# 창을 열고 화면이 다 뜰 때까지 기다린다. 걸린 시간(ms), 안 뜨면 -1. 창이 보인 뒤 화면이 뜨기까지의 사이에 할 일을 줄 수 있다
function Open-Plop([string[]]$how = @(), [scriptblock]$Meanwhile = {}) {
    $n = (Drawn).Count
    if ($how) { Start-Process $exe -ArgumentList $how } else { Start-Process $exe }
    $w = Wait-For { (Window) -ne [IntPtr]::Zero } 30
    & $Meanwhile
    $d = Wait-For { (Drawn).Count -gt $n } 60
    [pscustomobject]@{ window = $w; drawn = $(if ($d -ge 0) { [int](Drawn)[-1].Matches[0].Groups[1].Value } else { -1 }) }
}
function Quit-Plop { Start-Process $exe -ArgumentList '--quit' -Wait }
function Config($settings) {
    $null = New-Item -ItemType Directory -Force $data
    $settings | ConvertTo-Json -Depth 5 | Set-Content "$data\config.json" -Encoding utf8NoBOM
}
# 예전 앱(0.x) 노릇: 같은 자리에 켜져 있고, 함께 켜지려고 적어 둔 이름이 다르다. --quit 을 몰라, 부르면 켜져서 남는다
function Start-Older {
    $null = New-Item -ItemType Directory -Force $home_
    $env:OLDER = '[assembly: System.Reflection.AssemblyFileVersion("0.2.0.0")] static class Older { static void Main() { System.Threading.Thread.Sleep(600000); } }'
    powershell.exe -NoProfile -Command "Add-Type -TypeDefinition `$env:OLDER -OutputType WindowsApplication -OutputAssembly '$exe'"
    Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' 'Hub' "`"$exe`" --tray"
    Start-Process $exe -PassThru
}

# 그 창과 그 안에 적힌 글 모두. 창이 바뀌는 사이에 물으면 오류가 나서 몇 번 다시 묻는다
function Words($h) {
    foreach ($try in 1..5) {
        try { return $UI::FromHandle($h).FindAll($Tree::Subtree, [System.Windows.Automation.Condition]::TrueCondition).Current.Name -join ' | ' } catch { Start-Sleep -Milliseconds 300 }
    }
}

# ---- 누르기
# 사람 손처럼 잠깐 누르고 있는다. 누르자마자 떼면 창이 글쇠를 읽을 때 Ctrl 이 이미 떨어져 있을 수 있다
function Press-Keys([byte[]]$keys) {
    foreach ($k in $keys) { [Win]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }
    Start-Sleep -Milliseconds 40
    [array]::Reverse($keys)
    foreach ($k in $keys) { [Win]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
}
# 그 창에서 이름이 맞는(그리고 눌러지는) 것. 화면이 바뀌는 사이에는 잠깐 없을 수 있어 기다린다
function Find-In($h, [string[]]$names, [double]$seconds = 15) {
    $same = $names | ForEach-Object { [System.Windows.Automation.PropertyCondition]::new($UI::NameProperty, $_) }
    $any = if ($same.Count -gt 1) { [System.Windows.Automation.OrCondition]::new($same) } else { $same }
    $script:found = $null
    $ms = Wait-For { $script:found = $UI::FromHandle($h).FindFirst($Tree::Descendants, $any); $found -and $found.Current.IsEnabled } $seconds
    if ($ms -ge 0) { return $script:found }
}
function Press-In($h, [string[]]$names, [double]$seconds = 15) {
    for ($i = 0; $i -lt 3; $i++) {
        $b = Find-In $h $names $seconds
        if (-not $b) { return $false }
        try {
            $b.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            return $true
        } catch {
            # 화면이 막 바뀌는 사이였다. 단추가 사라졌으면 눌린 것이고, 남아 있으면 다시 누른다
            Write-Host "누르다 어긋남($names): $_"
            Start-Sleep 1
            if (-not (Find-In $h $names 1)) { return $true }
        }
    }
    return $false
}

# 가상 기계가 몇 분마다 저 혼자 띄워 화면을 덮는 창(리눅스 새 판)을 걷는다
function Drop-Stray { Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue }

# 여러 가지를 잇달아 눌러 보는 동안에는 뜨는 대로 걷는다. 끄는 도중에 뜨면 앞의 창이 바뀐다
function Watch-Stray { $null = Start-ThreadJob { while ($true) { Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 300 } } }

# ---- 찍기. 창 하나(그림자를 뺀 진짜 테두리) 또는 화면 전체
function Shot($name, $h = [IntPtr]::Zero) {
    Drop-Stray
    $all = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    [System.Windows.Forms.Cursor]::Position = [System.Drawing.Point]::new(2, $all.Height / 2)   # 마우스가 얹힌 것이 찍히지 않게
    Start-Sleep -Milliseconds 300
    $r = [Win+R]::new()
    $r.Rt = $all.Width; $r.B = $all.Height
    if ($h -ne [IntPtr]::Zero) { $null = [Win]::DwmGetWindowAttribute($h, 9, [ref]$r, 16) }
    $b = [System.Drawing.Bitmap]::new([math]::Max(1, $r.Rt - $r.L), [math]::Max(1, $r.B - $r.T))
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($r.L, $r.T, 0, 0, $b.Size)
    $b.Save("$Out\$name.png")
    $g.Dispose(); $b.Dispose()
}

# ---- 바탕 화면 차리기
function Set-Dark($dark) {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    foreach ($n in 'AppsUseLightTheme', 'SystemUsesLightTheme') { Set-ItemProperty $key $n ([int](-not $dark)) -Type DWord }
    $r = [IntPtr]::Zero
    $null = [Win]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$r)
}
# 새 윈도우는 첫 로그인 때 '개인 정보 설정' 같은 창으로 화면을 덮는다. 다시 나오지 않게 하고, 덮고 있는 것을 걷는다.
# 우리 기록이 찍히지 않게 열려 있던 창(실행기의 명령 창)은 접는다. 확인 기계에서만 부른다.
function Clear-Desktop {
    $settings = @(
        @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE', 'DisablePrivacyExperience', 1),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement', 'ScoobeSystemSettingEnabled', 0),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager', 'SubscribedContent-310093Enabled', 0))
    foreach ($s in $settings) {
        try {
            if (-not (Test-Path $s[0])) { $null = New-Item $s[0] -Force }
            Set-ItemProperty $s[0] $s[1] $s[2] -Type DWord
        } catch { Write-Host "$($s[0]): $_" }
    }
    # 첫 로그인 창을 띄우는 것들과, 가상 기계가 저 혼자 띄우는 창(페이징 파일, 리눅스 새 판). 이름을 아는 것만 끝낸다: 터미널 안에서는 이 확인을 돌리는 프로그램이 산다
    $known = 'WWAHost', 'UserOOBEBroker', 'CloudExperienceHostBroker', 'OOBENetworkConnectionFlow', 'SystemPropertiesPerformance', 'SystemPropertiesAdvanced', 'wsl'
    $all = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    for ($i = 0; $i -lt 12; $i++) {
        $over = [Win]::At([int]($all.Width / 2), [int]($all.Height / 2))
        $p = Get-Process -Id ([Win]::Owner($over)) -ErrorAction SilentlyContinue
        Write-Host "가운데에 있는 창: $($p.ProcessName) [$([Win]::Kind($over))] $([Win]::Title($over))"
        # 첫 로그인 창이 걷히면 시작 메뉴가 펼쳐진 채로 남는다. Esc 로 닫고, 안 닫히면 끝낸다(윈도우가 닫힌 채로 다시 띄운다)
        if ($p.ProcessName -eq 'StartMenuExperienceHost') {
            if ($i -lt 6) { Press-Keys 0x1B } else { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
            Start-Sleep 2
            continue
        }
        $cover = @(Get-Process $known -ErrorAction SilentlyContinue)
        if (-not $cover) { break }
        $cover | ForEach-Object { Write-Host "걷어 냄: $($_.ProcessName)"; Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
        Start-Sleep 3
    }
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep 1
}
function Set-Size($w, $h) { Write-Host "화면 크기: $([Win]::Size($w, $h))"; Start-Sleep 2 }
# 화면 배율을 바로 바꾼다(125, 150, 200 …). 로그아웃하지 않아도 되는 창에는 곧바로 닿는다
function Set-Scale($percent) {
    $why = [Win]::Scale($percent)
    if ($why) { Write-Host "배율을 $percent% 로 바꾸지 못했어요: $why"; return $false }
    Start-Sleep 3
    return $true
}

# ---- 재기
# 우리 화면을 그리는 프로그램만(윈도우 11 의 위젯과 검색도 같은 것을 쓴다)
function Our-Web { Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object CommandLine -like '*\plop\webview*' }
# 작업 관리자의 '메모리' 칸과 같은 값(이 프로그램만 쓰는 램)
function Measure-Plop($label, $goalMb, $goalThreads) {
    $all = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process
    $body = $all | Where-Object Name -like 'plop*' | Select-Object -First 1
    $p = Get-Process plop | Select-Object -First 1
    $ours = @(Our-Web | ForEach-Object ProcessId)
    $web = @($all | Where-Object { $_.IDProcess -in $ours })
    $mb = [math]::Round($body.WorkingSetPrivate / 1MB, 1)
    $private = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
    $webMb = [math]::Round((($web | Measure-Object WorkingSetPrivate -Sum).Sum ?? 0) / 1MB, 1)
    Row "$label · 몸통 메모리" "$mb MB (맡아 둔 것 $private MB)" $(if ($goalMb) { "< $goalMb MB" }) (-not $goalMb -or $mb -lt $goalMb)
    # 이름이 없는 것은 윈도우가 만든 것이다. 어느 부품의 것인지 시작한 자리로 안다
    $names = @($p.Threads | ForEach-Object { $n = [Win]::ThreadName($_.Id); if ($n) { $n } else { [Win]::ThreadFrom($p, $_.Id) } })
    # 단추를 누르는 이 확인(UIAutomationCore)과 ARM 에서 x64 를 돌리는 윈도우(xtajit)가 얹은 것은 쓰는 사람에게는 없다
    $mine = @($names | Where-Object { $_ -notmatch '^(UIAutomationCore|xtajit)' })
    Row "$label · 몸통 스레드" "$($mine.Count)$(if ($mine.Count -lt $names.Count) { ' (확인하느라 얹힌 ' + ($names.Count - $mine.Count) + ' 은 뺌)' })" $(if ($goalThreads) { "< $goalThreads" }) (-not $goalThreads -or $mine.Count -lt $goalThreads)
    Write-Host "     $label · 스레드: $(($names | Group-Object | Sort-Object Name | ForEach-Object { "$($_.Name) $($_.Count)" }) -join ', ')"
    Row "$label · 화면 프로그램" "$($web.Count) 개, $webMb MB"
}
function Measure-Cpu($label, $seconds, $goal) {
    $p = Get-Process plop | Select-Object -First 1
    $a = $p.TotalProcessorTime.TotalMilliseconds
    Start-Sleep -Seconds $seconds
    $p.Refresh()
    $pct = [math]::Round(($p.TotalProcessorTime.TotalMilliseconds - $a) / ($seconds * 10 * [Environment]::ProcessorCount), 3)
    Row "$label · 쉬는 CPU" "$pct %" "< $goal %" ($pct -lt $goal)
}
