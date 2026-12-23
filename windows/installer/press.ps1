# 화면에 뜬 윈도우 알림에서 그 이름의 단추를 누른다. 앞뒤로 사진을 남긴다(시험에서 사람 노릇).
param([Parameter(Mandatory)][string]$Name, [string]$Shot, [int]$Seconds = 40)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
$A = [System.Windows.Automation.AutomationElement]
$T = [System.Windows.Automation.TreeScope]
function Is($what, $value) { [System.Windows.Automation.PropertyCondition]::new($what, $value) }
function Picture($path) {
    $r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = [System.Drawing.Bitmap]::new($r.Width, $r.Height)
    [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $r.Size)
    $b.Save($path)
}
$end = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $end) {
    foreach ($w in $A::RootElement.FindAll($T::Children, (Is $A::ClassNameProperty 'Windows.UI.Core.CoreWindow'))) {
        $b = $w.FindFirst($T::Descendants, (Is $A::NameProperty $Name))
        if (-not $b) { continue }
        Start-Sleep -Milliseconds 700   # 밀려 들어오는 움직임이 끝나게
        if ($Shot) { Picture $Shot }
        $b.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        Write-Host "눌렀어요: $Name ($($w.Current.Name))"
        exit 0
    }
    Start-Sleep -Milliseconds 300
}
Write-Host "알림을 찾지 못했어요: $Name. 떠 있는 창:"
foreach ($w in $A::RootElement.FindAll($T::Children, [System.Windows.Automation.Condition]::TrueCondition)) { Write-Host "  $($w.Current.ClassName) | $($w.Current.Name)" }
if ($Shot) { Picture $Shot }
exit 1
