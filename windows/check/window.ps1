# plop.mjs 가 부르는 윈도우 일: 창 크기 바꾸기, 바깥 브라우저로 열린 주소 보기, 창에 새빨간 것이 그려질 때까지 바탕 화면으로 보기, 방화벽의 물음에 허용 누르기, 화면을 보고 있다는 표시에서 끊기. 확인 기계에서만 돌린다(열린 브라우저를 닫는다).
param([int]$Width, [int]$Height, [string]$Opened, [switch]$Close, [int]$Red, [switch]$Allow, [switch]$Cut)
if ($Width -or $Red -or $Allow -or $Cut) { Add-Type -Path "$PSScriptRoot\..\installer\Win.cs" }
if ($Width) {
    $null = [Win]::SetWindowPos([Win]::FindWindow('plop.window', [NullString]::Value), [IntPtr]::Zero, 40, 40, $Width, $Height, 0x14)
}
if ($Red) {
    Add-Type -AssemblyName System.Drawing
    $r = [Win]::Rect([Win]::FindWindow('plop.window', [NullString]::Value))
    $b = [System.Drawing.Bitmap]::new($r.Rt - $r.L, $r.B - $r.T)
    $g = [System.Drawing.Graphics]::FromImage($b)
    $until = [DateTime]::Now.AddSeconds($Red)
    do {
        Start-Sleep -Milliseconds 300
        $g.CopyFromScreen($r.L, $r.T, 0, 0, $b.Size)
        $dots = for ($x = 4; $x -lt $b.Width; $x += 12) { for ($y = 4; $y -lt $b.Height; $y += 12) { $c = $b.GetPixel($x, $y); [int]($c.R -gt 200 -and $c.G -lt 60 -and $c.B -lt 60) } }
        $share = ($dots | Measure-Object -Average).Average
    } until ($share -gt 0.02 -or [DateTime]::Now -gt $until)
    $share.ToString([cultureinfo]::InvariantCulture)
}
if ($Allow) {
    # 윈도우가 이 창의 속을 알려 주지 않아 단추(왼쪽 아래)를 자리로 누르고, 허용이 됐는지는 방화벽에 물어 본다
    $until = [DateTime]::Now.AddSeconds(20)
    do { Start-Sleep 1; $ask = [Win]::FindWindow('Shell_SystemDialog', [NullString]::Value) } until ([Win]::IsWindowVisible($ask) -or [DateTime]::Now -gt $until)
    Start-Sleep 2   # 떠오르는 중에는 눌리지 않는다
    $r = [Win]::Rect($ask)
    $null = [Win]::Click([IntPtr]::Zero, [int]($r.L + ($r.Rt - $r.L) * 0.27), $r.B - 41, $false, 1)
    Start-Sleep 2
    $rules = (New-Object -ComObject HNetCfg.FwPolicy2).Rules | Where-Object ApplicationName -like '*\plop.exe'
    if (-not [Win]::IsWindowVisible($ask)) { ($rules | ForEach-Object { ('Block', 'Allow')[$_.Action] } | Select-Object -Unique) -join ',' }
}
if ($Cut) {
    # 표시에 적힌 글을 주고, 그 안의 단추를 마우스로 누른다
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    $mark = [Win]::FindWindow('plop.mark', [NullString]::Value)
    if (-not [Win]::IsWindowVisible($mark)) { throw '표시가 떠 있지 않아요' }
    $all = [System.Windows.Automation.AutomationElement]::FromHandle($mark)
    $all.Current.Name
    $button = $all.FindFirst([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button))
    $r = $button.Current.BoundingRectangle
    $null = [Win]::Click([IntPtr]::Zero, [int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2), $false, 1)
}
if ($Opened) {
    $until = [DateTime]::Now.AddSeconds(15)
    do {
        $line = (Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object CommandLine -match $Opened | Select-Object -First 1).CommandLine
        if (-not $line) { Start-Sleep -Milliseconds 300 }
    } until ($line -or [DateTime]::Now -gt $until)
    if ($line) { [regex]::Match($line, '(https?|mailto):[^\s"]+').Value }
}
# 이미 켜진 브라우저가 있으면 새 주소가 그리로 넘어가고, 주소를 받은 프로그램은 금방 끝나 볼 수 없다
if ($Close -or $Opened) { Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue }
