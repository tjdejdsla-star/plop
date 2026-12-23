# 업데이트: 가짜 배포 서버에서 판 번호만 높인 설치 파일을 정말로 받아 바꿔 깔고, 앞 판으로 되돌린다. 받다가 틀리면 지금 판이 그대로여야 한다
Area 'update' '업데이트'
$fake = 'http://127.0.0.1:8899'
$now = (Get-Item $exe).VersionInfo.ProductVersion
$higher = if ($Next) { (Split-Path -Leaf $Next) -replace '^plop-|-setup\.exe$' }

function Version { try { (Invoke-RestMethod "$url/health" -TimeoutSec 2).version } catch { '' } }
function Serve($how) { $null = Invoke-RestMethod "$fake/how/$how"; $null = Tell-Plop '/update/check' @{} }
# 막힌 것 줄이나 설정의 단추를 사람처럼 누른다
function Press-Update { Click-Named (Window) @('업데이트', '올리기', '다시 하기') 30 }
function Must-Fail($pattern) {
    $null = Until { (Ask-Plop '/update').fail -match $pattern } { "까닭이 나오지 않아요: $((Ask-Plop '/update') | ConvertTo-Json -Compress)" } 40
    Must ((Version) -eq $now -and (Get-Item $exe).VersionInfo.ProductVersion -eq $now) "실패했는데 판이 바뀌었어요: $(Version)"
}

if (-not $higher) { Cannot '새 판을 받아 바꾸기' '판 번호를 높인 설치 파일을 받지 못했어요(-Next)'; return }
$server = Start-Process node -ArgumentList "`"$PSScriptRoot\..\release.mjs`"", 8899, "`"$Next`"", $higher -PassThru -WindowStyle Hidden
$env:PLOP_UPDATE_API = $fake
Start-Resting
Have-Work
$null = Until { try { Invoke-RestMethod "$fake/how/good" } catch { $false } } '가짜 배포 서버가 켜지지 않아요' 20

Check '새 판이 나오면: 새 판이 있다고 알려 줌' {
    Serve 'good'
    $seen = Ask-Plop '/update'
    Must ($seen.can -and $seen.latest -eq $higher) "본 것: $($seen | ConvertTo-Json -Compress)"
}
Check '받은 파일이 배포한 것과 다르면: 바꾸지 않고 까닭을 말함' {
    Serve 'other'
    $null = Tell-Plop '/update/apply' @{}
    Must-Fail '받은 파일이 릴리스와 달라요'
}
Check '받다가 끊기면: 지금 판 그대로이고 까닭을 말함' {
    Serve 'cut'
    $null = Tell-Plop '/update/apply' @{}
    Must-Fail '끊겼어요|릴리스와 달라요'
}
Check '새 판 단추를 누르면: 받아서 바꿔 깔리고, 새 판이 켜져 창까지 열림' {
    Serve 'good'
    $null = Open-Plop
    Press-Update
    $null = Until { (Version) -eq $higher } { "켜진 판: $(Version), $((Ask-Plop '/update') | ConvertTo-Json -Compress)" } 120
    $null = Until { (Window) -ne [IntPtr]::Zero } '바뀐 뒤 창이 열리지 않아요' 60
    $listed = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\plop'
    Must ($listed.DisplayVersion -eq $higher) "앱 목록의 판: $($listed.DisplayVersion)"
    Close-Window
}
Check '바꾼 뒤에도: 맡긴 일과 설정이 그대로' {
    Must (@(Threads).Count -gt 0 -and (Ask-Plop '/firstrun').done_at) '맡긴 일이나 설정이 사라졌어요'
}
Check '앞 판으로 되돌리기: 앞 판이 켜지고 앱 목록의 판도 바뀜' {
    Must ((Ask-Plop '/update').undo -eq $now) '되돌릴 앞 판이 없다고 해요'
    $null = Tell-Plop '/update/undo' @{}
    $null = Until { (Version) -eq $now } { "켜진 판: $(Version)" } 90
    $listed = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\plop'
    Must ($listed.DisplayVersion -eq $now) "앱 목록의 판: $($listed.DisplayVersion)"
}
Quit-Plop
Remove-Item Env:PLOP_UPDATE_API
Stop-Process -Id $server.Id -Force
