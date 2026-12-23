# 윈도우 알림에서 그 이름(정규식)의 단추를 누른다(시험에서 사람 노릇). 떠 있는 알림에 없으면 알림 센터를 열고 펼쳐서 찾는다.
# -Loud 만 주면 '방해 금지'를 끈다. 켜져 있으면 알림이 뜨지 않고 센터에 쌓이기만 한다. 사진은 Out 폴더에 남긴다.
param([string]$Name, [Parameter(Mandatory)][string]$Out, [int]$Seconds = 40, [switch]$Loud)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
. "$PSScriptRoot\notice.ps1"

function Picture($name) {
    $r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = [System.Drawing.Bitmap]::new($r.Width, $r.Height)
    [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $r.Size)
    $b.Save("$Out\$name.png")
}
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
