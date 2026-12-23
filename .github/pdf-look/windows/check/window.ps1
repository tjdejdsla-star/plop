# plop.mjs 가 부르는 윈도우 일: 창 크기 바꾸기, 바깥 브라우저로 열린 주소 보기, 창에 새빨간 것이 그려질 때까지 바탕 화면으로 보기, 방화벽의 물음에 허용 누르기. 확인 기계에서만 돌린다(열린 브라우저를 닫는다).
param([int]$Width, [int]$Height, [string]$Opened, [switch]$Close, [int]$Red, [switch]$Allow)
if ($Width -or $Red) { Add-Type -Path "$PSScriptRoot\..\installer\Win.cs" }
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
    . "$PSScriptRoot\..\installer\lib.ps1"
    function Note($x) { [Console]::Error.WriteLine("진단: $x") }
    $ask = { Named 'Shell_SystemDialog' }
    Note "기다림 $(Wait-For { [Win]::IsWindowVisible((& $ask)) } 20)"
    Start-Sleep 3
    $h = & $ask
    $r = [Win]::Rect($h)
    Note "창 $h $($r.L),$($r.T),$($r.Rt),$($r.B) 앞 $([Win]::Kind([Win]::GetForegroundWindow())) pid $([Win]::Owner($h))"
    foreach ($e in $UI::FromHandle($h).FindAll($Tree::Subtree, [System.Windows.Automation.Condition]::TrueCondition)) { Note "안: $($e.Current.ControlType.ProgrammaticName) '$($e.Current.Name)' $($e.Current.BoundingRectangle) $($e.Current.AutomationId)" }
    foreach ($e in $UI::RootElement.FindAll($Tree::Children, [System.Windows.Automation.Condition]::TrueCondition)) { Note "위: $($e.Current.ClassName) '$($e.Current.Name)' $($e.Current.ProcessId) $($e.Current.BoundingRectangle)" }
    try { $at = $UI::FromPoint([System.Windows.Point]::new(855, 683)); Note "점: $($at.Current.ControlType.ProgrammaticName) '$($at.Current.Name)' $($at.Current.ClassName) $($at.Current.ProcessId)" } catch { Note "점 $_" }
    Note "마우스: $([Win]::Click([IntPtr]::Zero, 855, 683, $false, 1))"
    Start-Sleep 2
    Note "누른 뒤 보임 $([Win]::IsWindowVisible((& $ask)))"
    if (-not [Win]::IsWindowVisible((& $ask))) { 'plop 마우스' }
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
