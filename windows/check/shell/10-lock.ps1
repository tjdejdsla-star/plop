# 잠금 화면의 알림. 잠근 것은 여기서 풀 수 없어 맨 끝에 본다. 알림에 적힌 것은 윈도우의 알림 기록에서 읽는다
Area 'lock' '잠금 화면'
Config @{ lang = 'ko'; notify = @{ quiet = '' } }
Start-Resting
Acts @{ when = '설치'; plan = @{ title = '사진 정리 도구 설치하기' }; do = @(@{ ask = 'winget install --id ImageMagick.ImageMagick'; why = '사진 크기를 줄이는 도구를 깔려고' }, @{ end = "다 했어요.`n`n요약: 끝.`n파일: 없음" }) },
    @{ when = '제주'; plan = @{ title = '제주 여행 짜기' }; do = @(@{ end = "성산 일출봉부터 가요.`n`n요약: 사흘 일정을 짰어요.`n파일: 없음" }) }

# 이 기록은 윈도우에 든 PowerShell 만 다룰 수 있다
function In-Records($do) {
    $words = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; `$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; `$all = [Windows.UI.Notifications.ToastNotificationManager]::History; $do"
    "$(powershell.exe -NoProfile -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($words))))"
}
function Kept-Notices { In-Records '$all.GetHistory("plop.app") | ForEach-Object { $_.Content.GetXml() }' }
function Forget-Notices { $null = In-Records '$all.Clear("plop.app")' }
function Notice-Kept($pattern) { Until { $all = Kept-Notices; if ($all -match $pattern) { $all } } { "알림 기록에 없어요($pattern, 지금 $(if ([Win]::Locked()) { '잠김' } else { '풀림' })): $(Kept-Notices)" } 20 }

Check '잠그지 않았을 때: 내용 가리기를 켜 두어도 알림에 무슨 일인지 적힘' {
    Forget-Notices
    $null = Tell-Plop '/notify/settings' @{ hide = $true }
    $null = Give '제주 여행 일정 짜 줘'
    $null = Notice-Kept '제주 여행 짜기'
}
# 잠근다(Win+L). 가상 기계가 듣지 않으면 연결을 끊는다: 사용자 전환과 같아서, 쓰던 자리는 잠긴 채 뒤에서 이어진다
foreach ($how in { [Win]::LockWorkStation() }, { tsdiscon.exe }) {
    Write-Host "     잠그기: $(& $how)"
    if ((Wait-For { [Win]::Locked() } 8) -lt 0) { continue }
    Start-Sleep 5   # 비밀번호가 없는 가상 기계는 잠기자마자 풀리기도 한다
    $shut = [Win]::Locked()
    Write-Host "     5초 뒤: $(if ($shut) { '잠긴 채' } else { '저절로 풀림' })"
    if ($shut) { break }
}
if (-not $shut) { Cannot '잠긴 동안 온 알림의 내용 가리기' '점검하는 윈도우가 잠기지 않아요. 잠겼을 때 무엇이 남는지는 시험(toast.rs)이 봐요.'; return }
Check '잠긴 동안 끝난 일: 내용 가리기를 켜 두면 끝났다고만 적힘' {
    Forget-Notices
    $null = Give '제주 여행 일정 다시 짜 줘'
    $said = Notice-Kept '끝났어요'
    Must ($said -notmatch '제주|성산|사흘') "알림에 적힌 것: $said"
}
Check '잠긴 동안 물은 허용: 무엇을 묻는지도 허용 단추도 없이 내 차례라고만 적힘' {
    Forget-Notices
    $null = Give '사진 정리하는 도구 하나 설치해 줘' 'me'
    $said = Notice-Kept '내 차례예요'
    Must ($said -notmatch 'winget|사진|<action ') "알림에 적힌 것: $said"
}
Check '내용 가리기를 끄면: 잠긴 동안에도 무슨 일인지 적힘' {
    Forget-Notices
    $null = Tell-Plop '/notify/settings' @{ hide = $false }
    $null = Give '제주 여행 일정 한 번 더 짜 줘'
    $null = Notice-Kept '제주 여행 짜기'
}
