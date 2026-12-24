# 설치 파일부터 지우기까지, 창 바깥의 윈도우 겉(설치 창, 트레이, 알림, 한 줄 창, 명령어 …)을 사람처럼 하나씩 눌러 본다.
# 창 안의 화면은 run.ps1 이 본다. GitHub Actions(windows.yml)가 부른다. 깔린 plop 과 그 자료를 지우므로 시험용 계정에서만 돌린다.
param(
    [Parameter(Mandatory)][string]$Setup,
    [string]$Next = '',
    [string]$Core = '',
    [int]$Round = 1,
    [string]$Area = '',
    [string]$Out = 'shell'
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
$Setup = (Resolve-Path $Setup).Path
if ($Core) { $Core = (Resolve-Path $Core).Path }
. "$PSScriptRoot\..\installer\lib.ps1"
. "$PSScriptRoot\..\installer\notice.ps1"
. "$PSScriptRoot\hand.ps1"
$wrong, $tried = 0, 0
Set-Size 1920 1080
Clear-Desktop
Watch-Stray

# 이름 앞의 번호가 차례다: 깔고, 쓰고, 지우고, 끝으로 PC 를 잠근다
foreach ($file in Get-ChildItem "$PSScriptRoot\shell\*.ps1" | Where-Object { -not $Area -or $_.BaseName -match $Area } | Sort-Object { [int]($_.BaseName -replace '-.*') }) {
    $began = [Diagnostics.Stopwatch]::StartNew()
    . $file.FullName
    Save-Area
    Write-Host "     $($file.BaseName): $([int]$began.Elapsed.TotalSeconds)초"
}
Copy-Item "$data\plop.log" $Out -ErrorAction SilentlyContinue
Write-Host "해 본 것 $tried, 안 된 것 $wrong"
exit [int]($wrong -gt 0)
