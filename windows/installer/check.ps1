# 설치 파일을 묻지 않고 깔고, 켜고, 재고, 지운다. 사진과 숫자를 Out 폴더에 남긴다.
# GitHub Actions(windows.yml)가 부른다. 진짜 PC 에서도 돌지만 깔려 있는 plop 을 지우므로 시험용 계정에서만 돌린다.
param(
    [Parameter(Mandatory)][string]$Setup,
    [Parameter(Mandatory)][string]$Version,
    [string]$Out = 'check'
)
$ErrorActionPreference = 'Stop'
$home_ = "$env:LOCALAPPDATA\Programs\plop"
$exe = "$home_\plop.exe"
$url = 'http://127.0.0.1:8787'
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
$rows = [System.Collections.Generic.List[object]]::new()
$failed = 0

Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class Win {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);
  [DllImport("dwmapi")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int n);
  [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr z, int x, int y, int w, int t, uint f);
  [DllImport("kernel32")] static extern IntPtr OpenThread(uint a, bool b, int id);
  [DllImport("kernel32")] static extern int GetThreadDescription(IntPtr h, out IntPtr name);
  [DllImport("kernel32")] static extern IntPtr LocalFree(IntPtr p);
  [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  public static string ThreadName(int id) {
    var h = OpenThread(0x800, false, id);
    if (h == IntPtr.Zero) return "";
    IntPtr p; GetThreadDescription(h, out p); CloseHandle(h);
    var s = Marshal.PtrToStringUni(p); LocalFree(p);
    return s;
  }
  // 알림을 눌렀을 때 윈도우가 하는 일과 같다: 이름(CLSID)으로 plop 을 찾아(없으면 켜서) 무엇을 눌렀는지 알린다
  [ComImport, Guid("53E31837-6600-4A81-9395-75CFFE746F94"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IEar { void Activate([MarshalAs(UnmanagedType.LPWStr)] string app, [MarshalAs(UnmanagedType.LPWStr)] string args, IntPtr data, uint count); }
  public static void Press(string args) {
    var ear = (IEar)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("5D0F6C3A-7E0B-4A58-9B63-2F1C8A47E911")));
    ear.Activate("plop.app", args, IntPtr.Zero, 0);
    Marshal.ReleaseComObject(ear);
  }
}
'@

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
function Window { $h = [Win]::FindWindow('plop.window', [NullString]::Value); if ($h -ne 0 -and [Win]::IsWindowVisible($h)) { $h } else { [IntPtr]::Zero } }
function Named($class, $title = [NullString]::Value) { [Win]::FindWindow($class, $title) }
function Line-Shown { $h = Named 'plop.line'; $h -ne 0 -and [Win]::IsWindowVisible($h) }
function Press-Keys([byte[]]$keys) {
    foreach ($k in $keys) { [Win]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }
    [array]::Reverse($keys)
    foreach ($k in $keys) { [Win]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
}
function Healthy { try { (Invoke-WebRequest "$url/health" -TimeoutSec 1 -UseBasicParsing).StatusCode -eq 200 } catch { $false } }
function Log { Get-Content "$env:LOCALAPPDATA\plop\data\plop.log" -Encoding utf8 -ErrorAction SilentlyContinue }
function Drawn { @(Log | Select-String '화면이 떴어요: (\d+)ms') }
# 창 하나(그림자를 뺀 진짜 테두리) 또는 화면 전체를 찍는다
function Shot($name, $h = [IntPtr]::Zero) {
    $all = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $r = [Win+R]::new()
    $r.Rt = $all.Width; $r.B = $all.Height
    if ($h -ne [IntPtr]::Zero) { $null = [Win]::DwmGetWindowAttribute($h, 9, [ref]$r, 16) }
    $b = [System.Drawing.Bitmap]::new([math]::Max(1, $r.Rt - $r.L), [math]::Max(1, $r.B - $r.T))
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($r.L, $r.T, 0, 0, $b.Size)
    $b.Save("$Out\$name.png")
    $g.Dispose(); $b.Dispose()
}

# 작업 관리자의 '메모리' 칸과 같은 값(이 프로그램만 쓰는 램)
function Measure-Plop($label, $goalMb, $goalThreads) {
    $all = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process
    $body = $all | Where-Object Name -like 'plop*' | Select-Object -First 1
    $p = Get-Process plop | Select-Object -First 1
    $web = @($all | Where-Object Name -like 'msedgewebview2*')
    $mb = [math]::Round($body.WorkingSetPrivate / 1MB, 1)
    $private = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
    $webMb = [math]::Round((($web | Measure-Object WorkingSetPrivate -Sum).Sum ?? 0) / 1MB, 1)
    Row "$label · 몸통 메모리" "$mb MB (맡아 둔 것 $private MB)" $(if ($goalMb) { "< $goalMb MB" }) (-not $goalMb -or $mb -lt $goalMb)
    Row "$label · 몸통 스레드" $p.Threads.Count $(if ($goalThreads) { "< $goalThreads" }) (-not $goalThreads -or $p.Threads.Count -lt $goalThreads)
    # 이름이 없는 것은 윈도우가 만든 것(COM, 알림)과 main
    $names = $p.Threads | ForEach-Object { [Win]::ThreadName($_.Id) } | Group-Object | Sort-Object Name | ForEach-Object { "$(if ($_.Name) { $_.Name } else { '(이름 없음)' }) $($_.Count)" }
    Write-Host "     $label · 스레드: $($names -join ', ')"
    Row "$label · 화면 프로그램" "$($web.Count) 개, $webMb MB"
    return $web.Count
}
function Measure-Cpu($label, $seconds, $goal) {
    $p = Get-Process plop | Select-Object -First 1
    $a = $p.TotalProcessorTime.TotalMilliseconds
    Start-Sleep -Seconds $seconds
    $p.Refresh()
    $pct = [math]::Round(($p.TotalProcessorTime.TotalMilliseconds - $a) / ($seconds * 10 * [Environment]::ProcessorCount), 3)
    Row "$label · 쉬는 CPU" "$pct %" "< $goal %" ($pct -lt $goal)
}
function Set-Dark($dark) {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    foreach ($n in 'AppsUseLightTheme', 'SystemUsesLightTheme') { Set-ItemProperty $key $n ([int](-not $dark)) -Type DWord }
    $r = [IntPtr]::Zero
    $null = [Win]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$r)
}

try { Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null } catch { Write-Host "화면 크기를 바꾸지 못했어요: $_" }

# ---- 깔기
$mb = [math]::Round((Get-Item $Setup).Length / 1MB, 2)
Row '설치 파일 크기' "$mb MB" '< 15 MB' ($mb -lt 15)
$t = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process $Setup '/S /BOOT' -Wait -PassThru
Row '조용히 깔기' "$([math]::Round($t.Elapsed.TotalSeconds, 1)) 초, 끝 번호 $($p.ExitCode)" '0' ($p.ExitCode -eq 0)
Row '실행 파일' "$([math]::Round((Get-Item $exe).Length / 1MB, 2)) MB, 판 $((Get-Item $exe).VersionInfo.ProductVersion)" $Version ((Get-Item $exe).VersionInfo.ProductVersion -eq $Version)
Row '시작 메뉴 바로 가기' (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\plop.lnk") 'True' (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\plop.lnk")
$un = Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\plop
Row '앱 목록' "$($un.DisplayName) $($un.DisplayVersion), $($un.EstimatedSize) KB" $Version ($un.DisplayVersion -eq $Version)
$boot = (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run).plop
Row '켤 때 함께 켜기' $boot '--tray' ($boot -like '*--tray')

# ---- 켜기(처음, 그리고 데워진 뒤)
foreach ($round in '처음', '두 번째') {
    $n = (Drawn).Count
    Start-Process $exe
    $w = Wait-For { (Window) -ne [IntPtr]::Zero } 30
    $h = Wait-For { Healthy } 30
    Row "$round 켜기 · 창이 보이기까지" "$w ms" '' ($w -ge 0)
    Row "$round 켜기 · 몸통이 답함" ($h -ge 0) 'True' ($h -ge 0)
    $d = Wait-For { (Drawn).Count -gt $n } 60
    Row "$round 켜기 · 화면이 다 뜨기까지(창부터)" "$(if ($d -ge 0) { (Drawn)[-1].Matches[0].Groups[1].Value } else { '안 뜸' }) ms" '' ($d -ge 0)
    if ($round -eq '처음') {
        Start-Sleep 5
        Shot '1-처음-전체'
        Start-Process $exe -ArgumentList '--quit' -Wait
        Row '끝내기' (@(Get-Process plop -ErrorAction SilentlyContinue).Count) '0' (@(Get-Process plop -ErrorAction SilentlyContinue).Count -eq 0)
    }
}
Start-Sleep 6
Shot '2-창' (Window)
$null = Measure-Plop '창이 열림' 0 0

# ---- 창 안의 단추가 듣는가. 첫 안내의 '나중에'를 누르면 화면이 몸통에 적고 큰 화면으로 넘어간다
$names = '나중에', 'Later' | ForEach-Object { [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $_) }
$either = [System.Windows.Automation.OrCondition]::new($names)
$page = [System.Windows.Automation.AutomationElement]::FromHandle((Window))
$null = Wait-For { $null -ne ($script:later = $page.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $either)) } 15
if ($later) {
    $later.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    $kept = Wait-For { (Invoke-RestMethod "$url/firstrun").done_at } 10
    Row '창 안의 단추' $(if ($kept -ge 0) { '몸통이 받음' } else { '몸통이 받지 않음' }) '' ($kept -ge 0)
    Start-Sleep 4
    Shot '2-창-첫-안내-뒤' (Window)
} else { Row '창 안의 단추' "첫 안내의 '나중에'를 찾지 못함" '' $false }

# ---- 하나만 켜지기
Start-Process $exe -Wait
Row '두 번째로 켜도 하나' (@(Get-Process plop).Count) '1' (@(Get-Process plop).Count -eq 1)
Row '창이 앞에 있음' ([Win]::GetForegroundWindow() -eq (Window)) 'True'

# ---- 어두운 모드
Set-Dark $true
Start-Sleep 3
Shot '3-어두움' (Window)
Shot '3-어두움-전체'
Start-Process $exe -ArgumentList '--line' -Wait
Start-Sleep 1
Shot '4-한줄-어두움' (Named 'plop.line')
Set-Dark $false
Start-Sleep 2
Start-Process $exe -ArgumentList '--line' -Wait
Start-Sleep 1
Shot '4-한줄-밝음' (Named 'plop.line')
Shot '4-한줄-전체'

# ---- 단축키: 한 번 누르면 뜨고 다시 누르면 숨는다
Start-Process $exe -Wait
$null = Wait-For { -not (Line-Shown) } 3
Press-Keys 0x11, 0x10, 0x20
$on = Wait-For { Line-Shown } 3
Press-Keys 0x11, 0x10, 0x20
$off = Wait-For { -not (Line-Shown) } 3
Row 'Ctrl+Shift+Space' "뜸 $on ms, 숨음 $off ms" '' ($on -ge 0 -and $off -ge 0)

# ---- 트레이: 숨은 그림들을 펼쳐 본다
$bar = [System.Windows.Automation.AutomationElement]::FromHandle((Named 'Shell_TrayWnd'))
$named = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, 'Show Hidden Icons')
$more = $bar.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $named)
if ($more) {
    $more.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep 2
    Shot '8-트레이-전체'
    $more.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}

# ---- 트레이 메뉴(트레이를 오른쪽으로 누른 것과 같은 말을 보낸다)
$shell = Named 'plop.shell'
foreach ($dark in $false, $true) {
    Set-Dark $dark
    $null = [Win]::PostMessage($shell, 0x8002, [IntPtr](900 * 65536 + 1500), [IntPtr]0x7B)
    Start-Sleep 1
    Shot "7-메뉴-$(if ($dark) { '어두움' } else { '밝음' })" (Named '#32768')
    $null = [Win]::PostMessage($shell, 0x1F, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep 1
}
Set-Dark $false

# ---- 닫기: 화면은 내려가고 몸통만
$null = [Win]::SetWindowPos((Window), [IntPtr]::Zero, 210, 130, 1010, 710, 0x14)
Start-Sleep 1
$null = [Win]::PostMessage((Window), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
$gone = Wait-For { @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count -eq 0 } 20
Row '닫으면 화면 프로그램이 모두 내려감' "$gone ms" '' ($gone -ge 0)
Start-Sleep 15
$null = Measure-Plop '몸통만' 30 12
Measure-Cpu '몸통만' 20 0.1
Row '닫아도 몸통이 답함' (Healthy) 'True' (Healthy)
Shot '5-닫음-전체'

# ---- 다시 열기(닫기 앞에 옮겨 둔 자리에서)
$n = (Drawn).Count
Start-Process $exe
$w = Wait-For { (Window) -ne [IntPtr]::Zero } 10
$d = Wait-For { (Drawn).Count -gt $n } 30
Row '다시 열기 · 창이 보이기까지' "$w ms" '< 300 ms' ($w -ge 0)
$r = [Win+R]::new()
$null = [Win]::GetWindowRect((Window), [ref]$r)
$at = "$($r.L),$($r.T) $($r.Rt - $r.L)x$($r.B - $r.T)"
Row '자리와 크기를 기억함' $at '210,130 1010x710' ($at -eq '210,130 1010x710')
Row '다시 열기 · 화면이 다 뜨기까지(창부터)' "$(if ($d -ge 0) { (Drawn)[-1].Matches[0].Groups[1].Value } else { '안 뜸' }) ms" '' ($d -ge 0)

# ---- 꺼져 있을 때 알림을 눌러도 켜진다
Start-Process $exe -ArgumentList '--quit' -Wait
try { [Win]::Press('open=set'); $w = Wait-For { (Window) -ne [IntPtr]::Zero } 20 } catch { $w = -1; Write-Host $_ }
Row '꺼져 있을 때 알림을 누름' $(if ($w -ge 0) { '켜지고 창이 열림' } else { '안 열림' }) '' ($w -ge 0)
Start-Sleep 5
Shot '6-알림으로-열림' (Window)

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

# ---- 설치 화면(켜진 채로 다시 깐다)
$setup_ = Start-Process $Setup -PassThru
$asked = Wait-For { $setup_.Refresh(); $setup_.MainWindowHandle -ne 0 } 20
Start-Sleep 1
Shot '10-설치-처음' $setup_.MainWindowHandle
$null = [Win]::PostMessage($setup_.MainWindowHandle, 0x111, [IntPtr]1, [IntPtr]::Zero)
Start-Sleep 8
Shot '11-설치-끝' $setup_.MainWindowHandle
$null = [Win]::PostMessage($setup_.MainWindowHandle, 0x111, [IntPtr]1, [IntPtr]::Zero)
$ended = $setup_.WaitForExit(20000)
$w = Wait-For { (Window) -ne [IntPtr]::Zero } 20
Row '설치 화면으로 다시 깔기' "창이 뜸 $($asked -ge 0), 끝남 $ended, plop 이 켜짐 $($w -ge 0)" '' ($asked -ge 0 -and $ended -and $w -ge 0)

# ---- 화면 부품(WebView2)이 없으면 알려 주고 브라우저로 연다
Start-Process $exe -ArgumentList '--quit' -Wait
$env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER = 'C:\nowhere'
Start-Process $exe
$told = Wait-For { (Named '#32770' 'plop') -ne 0 } 20
Start-Sleep 1
Shot '9-화면-부품-없음' (Named '#32770' 'plop')
$null = [Win]::PostMessage((Named '#32770' 'plop'), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
Row '화면 부품이 없을 때' $(if ($told -ge 0) { "알려 줌, 몸통이 답함 $(Healthy)" } else { '알리지 않음' }) '' ($told -ge 0 -and (Healthy))
Remove-Item Env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER

# ---- 켜진 채로 지우기
$p = Start-Process "$home_\uninstall.exe" "/S _?=$home_" -Wait -PassThru
Row '지우기' "끝 번호 $($p.ExitCode), 남은 plop $(@(Get-Process plop -ErrorAction SilentlyContinue).Count)" '0' ($p.ExitCode -eq 0 -and -not (Test-Path $exe) -and -not (Get-Process plop -ErrorAction SilentlyContinue))
Row '자료는 남음' (Test-Path "$env:LOCALAPPDATA\plop\data\plop.db") 'True' (Test-Path "$env:LOCALAPPDATA\plop\data\plop.db")
Row '레지스트리에 남은 것' @(@('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\plop', 'HKCU:\Software\Classes\AppUserModelId\plop.app') | Where-Object { Test-Path $_ }).Count '0' `
    (-not (Test-Path HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\plop))

Copy-Item "$env:LOCALAPPDATA\plop\data\plop.log" $Out -ErrorAction SilentlyContinue
$rows | ConvertTo-Json | Set-Content "$Out\numbers.json" -Encoding utf8
$table = @('| 무엇 | 값 | 목표 | |', '|---|---|---|---|') + ($rows | ForEach-Object { "| $($_.what) | $($_.value) | $($_.goal) | $(if ($_.ok) { '됨' } else { '**안 됨**' }) |" })
if ($env:GITHUB_STEP_SUMMARY) { $table | Add-Content $env:GITHUB_STEP_SUMMARY -Encoding utf8 }
Log | Select-String '화면이 떴어요|창과 트레이|못했어요' | ForEach-Object { Write-Host $_ }
Write-Host "안 된 것: $failed"
exit [int]($failed -gt 0)
