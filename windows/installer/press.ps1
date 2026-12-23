# 윈도우 알림에서 그 이름(정규식)의 단추를 누른다(시험에서 사람 노릇). 떠 있는 알림에 없으면 알림 센터를 열고 펼쳐서 찾는다.
# -Loud 만 주면 '방해 금지'를 끈다. 켜져 있으면 알림이 뜨지 않고 센터에 쌓이기만 한다. 사진은 Out 폴더에 남긴다.
param([string]$Name, [Parameter(Mandatory)][string]$Out, [int]$Seconds = 40, [switch]$Loud)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -Name User -Namespace Plop -MemberDefinition @'
[DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
[DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr after, string c, string t);
'@
$A = [System.Windows.Automation.AutomationElement]
$T = [System.Windows.Automation.TreeScope]
$every = [System.Windows.Automation.Condition]::TrueCondition

function Picture($name) {
    $r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = [System.Drawing.Bitmap]::new($r.Width, $r.Height)
    [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $r.Size)
    $b.Save("$Out\$name.png")
}
# 알림과 알림 센터는 이 종류의 창이다. 바탕 화면의 아이로는 나오지 않아 이름으로 찾는다
function Panes {
    $h = [IntPtr]::Zero
    while (($h = [Plop.User]::FindWindowEx([IntPtr]::Zero, $h, 'Windows.UI.Core.CoreWindow', [NullString]::Value)) -ne [IntPtr]::Zero) {
        try { $A::FromHandle($h) } catch { }
    }
}
# 막 뜨거나 사라지는 창은 물어보다 오류가 난다. 이번에는 건너뛰고 다음 차례에 다시 본다
function Parts { foreach ($w in Panes) { try { foreach ($e in $w.FindAll($T::Descendants, $every)) { $e } } catch { } } }
function Press($e) {
    $p = $null
    if ($e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); return }
    if ($e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$p)) { $p.Toggle(); return }
    if ($e.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$p)) { $p.Expand() }
}
function Buttons { Parts | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button } }
function Switch-Center { foreach ($k in @(0x5B, 0), @(0x4E, 0), @(0x4E, 2), @(0x5B, 2)) { [Plop.User]::keybd_event($k[0], 0, $k[1], [UIntPtr]::Zero) } } # Win+N
function Show-Parts { foreach ($e in Parts) { Write-Host "    $($e.Current.ControlType.ProgrammaticName) | $($e.Current.Name) | $($e.Current.AutomationId)" } }

if ($Loud) {
    Switch-Center
    Start-Sleep 3
    $b = Buttons | Where-Object { $_.Current.AutomationId -eq 'DoNotDisturbButton' } | Select-Object -First 1
    if ($b) { Press $b; Write-Host '방해 금지를 껐어요' } else { Write-Host '방해 금지 단추를 찾지 못했어요. 보이는 것:'; Show-Parts }
    Start-Sleep 1
    Picture '방해-금지'
    Switch-Center
    exit 0
}

$clock = [Diagnostics.Stopwatch]::StartNew()
$opened = $false
while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
    $b = Buttons | Where-Object { $_.Current.Name -match $Name } | Select-Object -First 1
    if ($b) {
        Start-Sleep -Milliseconds 700   # 밀려 들어오는 움직임이 끝나게
        Picture '알림'
        Press $b
        Write-Host "눌렀어요: $($b.Current.Name) ($(if ($opened) { '알림 센터' } else { '떠 있는 알림' }))"
        Start-Sleep 1
        Picture '알림-누른-뒤'
        exit 0
    }
    if (-not $opened -and $clock.Elapsed.TotalSeconds -gt $Seconds / 2) {
        Switch-Center
        $opened = $true
        Start-Sleep 2
        Picture '알림-센터'
        Buttons | Where-Object { $_.Current.AutomationId -eq 'ExpandButton' } | ForEach-Object { Press $_ }
    }
    Start-Sleep -Milliseconds 300
}
Write-Host "알림을 찾지 못했어요: $Name. 보이는 것:"
Show-Parts
exit 1
