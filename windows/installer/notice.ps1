# 윈도우 알림과 알림 센터를 읽고 누르는 손. press.ps1 과 점검(check/shell)이 함께 쓴다.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
if (-not ('Plop.User' -as [type])) {
    Add-Type -Name User -Namespace Plop -MemberDefinition @'
[DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
[DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr after, string c, string t);
'@
}

# 알림과 알림 센터는 이 종류의 창이다. 바탕 화면의 아이로는 나오지 않아 이름으로 찾는다
function Panes {
    $h = [IntPtr]::Zero
    while (($h = [Plop.User]::FindWindowEx([IntPtr]::Zero, $h, 'Windows.UI.Core.CoreWindow', [NullString]::Value)) -ne [IntPtr]::Zero) {
        try { [System.Windows.Automation.AutomationElement]::FromHandle($h) } catch { }
    }
}
# 막 뜨거나 사라지는 창은 물어보다 오류가 난다. 이번에는 건너뛰고 다음 차례에 다시 본다
function Parts {
    foreach ($w in Panes) {
        try { foreach ($e in $w.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) { $e } } catch { }
    }
}
function Press($e) {
    $p = $null
    if ($e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); return }
    if ($e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$p)) { $p.Toggle(); return }
    if ($e.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$p)) { $p.Expand() }
}
function Buttons { Parts | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button } }
function Switch-Center { foreach ($k in @(0x5B, 0), @(0x4E, 0), @(0x4E, 2), @(0x5B, 2)) { [Plop.User]::keybd_event($k[0], 0, $k[1], [UIntPtr]::Zero) } } # Win+N
function Show-Parts { foreach ($e in Parts) { Write-Host "    $($e.Current.ControlType.ProgrammaticName) | $($e.Current.Name) | $($e.Current.AutomationId)" } }
