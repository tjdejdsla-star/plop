# 잠금 화면의 알림. 잠근 것은 여기서 풀 수 없어 맨 끝에 본다. 알림에 적힌 것은 윈도우의 알림 기록에서 읽는다
Area 'lock' '잠금 화면'
if (-not (Test-Path $exe)) { Start-Process $Setup '/S' -Wait }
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
function Notice-Kept($pattern) { Until { $all = Kept-Notices; if ($all -match $pattern) { $all } } { "알림 기록에 없어요($pattern): $(Kept-Notices)" } 20 }

Check '잠그지 않았을 때: 내용 가리기를 켜 두어도 알림에 무슨 일인지 적힘' {
    Forget-Notices
    $null = Tell-Plop '/notify/settings' @{ hide = $true }
    $null = Give '제주 여행 일정 짜 줘'
    $null = Notice-Kept '제주 여행 짜기'
}
Add-Type -Name Lock -Namespace Plop -MemberDefinition '[DllImport("user32")] public static extern bool LockWorkStation();'
$null = [Plop.Lock]::LockWorkStation()
$shut = try { $null = Until { Get-Process LogonUI -ErrorAction SilentlyContinue } '' 10; $true } catch { $false }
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
