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
    $ask = { Named 'Shell_SystemDialog' }
    if ((Wait-For { [Win]::IsWindowVisible((& $ask)) } 20) -ge 0) {
        $said = $UI::FromHandle((& $ask)).FindAll($Tree::Descendants, [System.Windows.Automation.Condition]::TrueCondition).Current.Name -join ' | '
        $null = Press-In (& $ask) @('Allow', 'Allow access', '허용', '액세스 허용')
        if ((Wait-For { -not [Win]::IsWindowVisible((& $ask)) } 10) -ge 0) { $said }
    }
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
