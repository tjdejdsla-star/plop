# plop.mjs 가 부르는 윈도우 일: 창 크기 바꾸기, 바깥 브라우저로 열린 주소 보기. 확인 기계에서만 돌린다(열린 브라우저를 닫는다).
param([int]$Width, [int]$Height, [string]$Opened)
if ($Width) {
    Add-Type -Path "$PSScriptRoot\..\installer\Win.cs"
    $null = [Win]::SetWindowPos([Win]::FindWindow('plop.window', [NullString]::Value), [IntPtr]::Zero, 40, 40, $Width, $Height, 0x14)
}
if ($Opened) {
    $until = [DateTime]::Now.AddSeconds(15)
    do {
        $line = (Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object CommandLine -match $Opened | Select-Object -First 1).CommandLine
        if (-not $line) { Start-Sleep -Milliseconds 300 }
    } until ($line -or [DateTime]::Now -gt $until)
    if ($line) { [regex]::Match($line, '(https?|mailto):[^\s"]+').Value }
    Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
