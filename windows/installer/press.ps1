# 윈도우 알림에서 그 이름의 단추를 누른다(시험에서 사람 노릇). 떠 있는 알림에 없으면 알림 센터를 열어 찾는다.
# 사진을 Out 폴더에 남긴다.
param([Parameter(Mandatory)][string]$Name, [Parameter(Mandatory)][string]$Out, [int]$Seconds = 40)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -Name Keys -Namespace Plop -MemberDefinition '[DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);'
$A = [System.Windows.Automation.AutomationElement]
$T = [System.Windows.Automation.TreeScope]
$every = [System.Windows.Automation.Condition]::TrueCondition
function Is($what, $value) { [System.Windows.Automation.PropertyCondition]::new($what, $value) }
function Picture($name) {
    $r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = [System.Drawing.Bitmap]::new($r.Width, $r.Height)
    [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $r.Size)
    $b.Save("$Out\$name.png")
}
# 알림과 알림 센터는 이 종류의 창이다
function Panes { $A::RootElement.FindAll($T::Children, (Is $A::ClassNameProperty 'Windows.UI.Core.CoreWindow')) }
function Find-Button { foreach ($w in Panes) { $b = $w.FindFirst($T::Descendants, (Is $A::NameProperty $Name)); if ($b) { return $b } } }
function Open-Center { foreach ($k in @(0x5B, 0), @(0x4E, 0), @(0x4E, 2), @(0x5B, 2)) { [Plop.Keys]::keybd_event($k[0], 0, $k[1], [UIntPtr]::Zero) } }

$clock = [Diagnostics.Stopwatch]::StartNew()
$opened = $false
while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
    $b = Find-Button
    if ($b) {
        Start-Sleep -Milliseconds 700   # 밀려 들어오는 움직임이 끝나게
        Picture '알림'
        $b.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        Write-Host "눌렀어요: $Name ($(if ($opened) { '알림 센터' } else { '떠 있는 알림' }))"
        exit 0
    }
    if (-not $opened -and $clock.Elapsed.TotalSeconds -gt $Seconds / 2) {
        Picture '알림-없음'
        Open-Center
        $opened = $true
        Start-Sleep 2
        Picture '알림-센터'
    }
    Start-Sleep -Milliseconds 300
}
Write-Host "알림을 찾지 못했어요: $Name. 떠 있는 것:"
foreach ($w in Panes) {
    Write-Host "  [$($w.Current.Name)]"
    foreach ($e in $w.FindAll($T::Descendants, $every)) { Write-Host "    $($e.Current.ControlType.ProgrammaticName) | $($e.Current.Name)" }
}
exit 1
