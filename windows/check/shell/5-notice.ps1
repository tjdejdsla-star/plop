# 알림: 허용과 거절, 눌러서 여는 자리, 걷히는 때, 뜨지 않아야 하는 때, plop 이 꺼져 있을 때 누르기
Area 'notice' '알림'
Config @{ lang = 'ko'; notify = @{ quiet = '' } }   # 밤에 돌려도 같게: 조용한 시간은 따로 켜서 본다
Start-Resting
& "$PSScriptRoot\..\..\installer\press.ps1" -Loud -Out $Out
$asks = @{ when = '설치'; plan = @{ title = '사진 정리 도구 설치하기' }; do = @(
        @{ ask = 'winget install --id ImageMagick.ImageMagick'; why = '사진 크기를 한 번에 줄이는 도구를 깔려고' },
        @{ end = "다 했어요.`n`n요약: 도구를 깔았어요.`n파일: 없음"; refused = "다 했어요.`n`n요약: 허락이 없어 깔지 않았어요.`n파일: 없음" }) }
$ends = @{ when = '제주'; plan = @{ title = '제주 여행 짜기' }; do = @(@{ wait = 3 }, @{ end = "성산 일출봉부터 가요.`n`n요약: 사흘 일정을 짰어요.`n파일: 없음" }) }
$picks = @{ when = '골라'; plan = @{ title = '표지 고르기' }; do = @(
        @{ choose = @{ q = '표지는 어느 색이 좋아요?'; options = @(@{ label = '파랑' }, @{ label = '초록' }); rec = 0 }; wait = 40 },
        @{ end = "다 했어요.`n`n요약: 표지를 골랐어요.`n파일: 없음" }) }
$fails = @{ when = '망가'; plan = @{ title = '망가지는 일' }; do = @(@{ fail = '프로그램이 갑자기 멈췄어요' }) }
$drops = @{ when = '지워'; plan = @{ title = '안 쓰는 도구 지우기' }; do = @(
        @{ ask = 'winget uninstall --id Old.Tool'; why = '안 쓰는 도구를 걷어 내려고' },
        @{ end = "다 했어요.`n`n요약: 도구를 지웠어요.`n파일: 없음"; refused = "다 했어요.`n`n요약: 허락이 없어 지우지 않았어요.`n파일: 없음" }) }
Acts $asks, $drops, $ends, $picks, $fails

# 보이는 알림에서 그 글이 든 것
function Notice-With($pattern) {
    $part = Parts | Where-Object { $_.Current.Name -match $pattern -and -not $_.Current.IsOffscreen } | Select-Object -First 1
    if ($part) { $part } else { Let-Go }
}
# 앞의 알림이 들어가지 않으면 다음 알림은 그 뒤에서 기다린다. 글쇠를 들고 있는 것은 바탕 화면을 눌러 놓아주고,
# 그래도 12초 넘게 그대로면(가상 기계에서는 마우스가 얹힌 줄 안다) 사람처럼 x 로 닫는다
function Let-Go {
    if ([Win]::Title([Win]::GetForegroundWindow()) -match '^(New notification|새 알림)') { Click-Desktop }
    $front = Parts | Where-Object { $_.Current.Name -match '^(Move this notification|Dismiss|Close|Clear this|닫기|이 알림)' -and -not $_.Current.IsOffscreen } | Select-Object -First 1
    if (-not $front) { $script:stood = $null; return }
    if (-not $stood) { $script:stood = [Diagnostics.Stopwatch]::StartNew(); return }
    if ($stood.Elapsed.TotalSeconds -lt 12) { return }
    Write-Host "     들어가지 않는 알림을 닫았어요: $((Parts | ForEach-Object { $_.Current.Name } | Where-Object { $_ } | Select-Object -Unique) -join ' | ')"
    Click-Part ([IntPtr]::Zero) $front
    $script:stood = $null
    Step-Aside
}
# 알림이 뜨면 그 부분을 누른다. 밀려 들어오는 움직임이 끝난 뒤에
function Press-Notice($pattern, $limit = 30) {
    $null = Until { Notice-With $pattern } "알림이 뜨지 않아요: $pattern" $limit
    Start-Sleep -Milliseconds 900
    $part = Notice-With $pattern
    Must $part "누르기 앞에 알림이 사라졌어요: $pattern"
    $r = $part.Current.BoundingRectangle
    Click ([IntPtr]::Zero) ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2)
    Step-Aside
}
# 마우스가 얹혀 있어도 알림은 들어가지 않는다
function Step-Aside { [Win]::Move(960, 300) }
function Center-Open { [bool](Notice-With '^(Notification Center|알림 센터)') }
function Result-Of($t) { (Ask-Plop "/jobs/$((Ask-Plop '/state').done[0].id)").job.result_text }
function Pending { @((Ask-Plop '/state').asks) }

Check '허용을 물으면 알림이 뜨고, 허용을 누르면: 창을 열지 않아도 AI 가 이어서 함' {
    $t = Give '사진 정리하는 도구 하나 설치해 줘' 'me'
    Press-Notice '^허용$'
    $null = Phase $t.id 'new'
    Must ((Result-Of $t) -match '도구를 깔았어요') "AI 가 받은 답이 허용이 아니에요: $(Result-Of $t)"
    Must ((Window) -eq [IntPtr]::Zero) '알림에서 답했는데 창이 열렸어요'
}
Check '거절을 누르면: AI 에게 안 된다고 전해져 하지 않고 끝냄' {
    $t = Give '사진 정리하는 도구 하나 설치해 줘' 'me'
    Press-Notice '^거절$'
    $null = Phase $t.id 'new'
    Must ((Result-Of $t) -match '깔지 않았어요') "AI 가 받은 답이 거절이 아니에요: $(Result-Of $t)"
}
Check '허용 알림의 글을 누르면: 창이 열리고 그 물음이 보임' {
    $t = Give '사진 정리하는 도구 하나 설치해 줘' 'me'
    Press-Notice '사진 크기를 한 번에|winget install'
    $null = Until { (Window) -ne [IntPtr]::Zero } '창이 열리지 않아요' 30
    $null = Until { (Words (Window)) -match 'winget install|사진 크기를 한 번에' } '창에 그 물음이 보이지 않아요' 30
    $null = Tell-Plop "/ask/$((Pending)[0].id)" @{ allow = $true }
    $null = Phase $t.id 'new'
    Close-Window
}
Check '다른 데서 답하면: 떠 있던 허용 알림이 걷힘' {
    $t = Give '사진 정리하는 도구 하나 설치해 줘' 'me'
    $null = Until { Notice-With '^허용$' } '알림이 뜨지 않아요' 30
    $null = Tell-Plop "/ask/$((Pending)[0].id)" @{ allow = $false }
    $null = Until { -not (Notice-With '^허용$') } '답했는데 알림이 남아 있어요' 6
    $null = Phase $t.id 'new'
}
Check '허용을 둘이 함께 기다릴 때 한 알림에서 허용을 누르면: 그 알림에 적힌 것만 허용되고 다른 것은 그대로 물음' {
    $add, $drop = (Give '사진 정리하는 도구 하나 설치해 줘' 'me'), (Give '안 쓰는 도구를 지워 줘' 'me')
    $null = Until { Notice-With '^허용$' } '알림이 뜨지 않아요' 60   # 앞의 알림을 x 로 닫은 뒤에는 윈도우가 다음 것을 30초쯤 늦게 띄우기도 한다
    Start-Sleep -Milliseconds 900
    $said, $yes = (Notice-With '사진 크기를 한 번에|안 쓰는 도구를 걷어').Current.Name, (Notice-With '^허용$')
    $mine, $other = if ($said -match '사진') { $add, $drop } else { $drop, $add }
    Click-Part ([IntPtr]::Zero) $yes
    Step-Aside
    $null = Phase $mine.id 'new'
    Must (@(Pending).Count -eq 1 -and (Threads | Where-Object id -eq $other.id).phase -eq 'me') "누르지 않은 것까지 답이 갔어요(누른 알림: $said)"
    $null = Tell-Plop "/ask/$((Pending)[0].id)" @{ allow = $false }
    $null = Phase $other.id 'new'
}
Check '맡긴 일이 끝나면 알림이 뜨고, 누르면: 그 결과가 열림' {
    $null = Give '제주 여행 일정 짜 줘'
    Press-Notice '제주 여행 짜기'
    $null = Until { (Window) -ne [IntPtr]::Zero } '창이 열리지 않아요' 30
    $null = Until { (Words (Window)) -match '성산 일출봉부터 가요' } '창에 결과가 보이지 않아요' 30
    Close-Window
}
Check '창을 닫은 뒤에도: 맡긴 일이 이어지고 끝나면 알림이 뜸' {
    $null = Open-Plop
    $t = Fresh-Thread { Tell-Plop '/capture' @{ text = '제주 여행 일정 다시 짜 줘'; from = 'windows' } }
    Close-Window
    $null = Phase $t.id 'new'
    $null = Until { Notice-With '제주 여행 짜기' } '알림이 뜨지 않아요' 20
}
Check '고를 것이 생기면: 알림이 뜨고, 고르면 일이 끝남' {
    $t = Give '표지 색을 골라 줘' 'me'
    $null = Until { Notice-With '표지는 어느 색이 좋아요' } '알림이 뜨지 않아요' 30
    $null = Tell-Plop "/ask/$((Ask-Plop '/choices').items[0].id)" @{ pick = 1 }   # 고르지 않은 물음은 일이 끝나도 사흘 동안 남아 내 차례로 보인다
    $null = Phase $t.id 'new'
}
Check '일이 잘못되면: 알림이 뜸' {
    $null = Tell-Plop '/capture' @{ text = '망가지는 일 해 줘'; from = 'windows' }
    $null = Until { Notice-With '망가지는 일' } '알림이 뜨지 않아요' 60
}
Check '창을 보고 있을 때 끝나면: 알림이 뜨지 않음' {
    Start-Sleep 7   # 앞의 알림이 들어갈 때까지
    $null = Open-Plop
    Front-Window
    $null = Give '제주 여행 일정 또 짜 줘'
    Never { Notice-With '제주 여행 짜기' } '보고 있는데 알림이 떴어요' 5
    Close-Window
}
Check '조용한 시간: 끝난 일은 뜨지 않고 쌓이기만 하고, 내 차례는 그래도 뜸' {
    $hour = [DateTime]::Now.Hour
    $span = if ($hour -lt 7) { '23:00-07:00' } elseif ($hour -ge 22) { '22:00-07:00' } else { '' }
    if (-not $span) { Config @{ lang = 'ko'; notify = @{ quiet = '00:00-23:59' } }; Start-Resting } else { $null = Tell-Plop '/notify/settings' @{ quiet = $span } }
    $null = Give '제주 여행 일정 조용히 짜 줘'
    Never { Notice-With '제주 여행 짜기' } '조용한 시간인데 알림이 떴어요' 5
    $t = Give '사진 정리하는 도구 하나 설치해 줘' 'me'
    Press-Notice '^거절$'
    $null = Phase $t.id 'new'
}
Check '조용히 둔 스레드: 끝나도 뜨지 않음' {
    Config @{ lang = 'ko'; notify = @{ quiet = '' } }
    Start-Resting
    $t = Fresh-Thread { Tell-Plop '/capture' @{ text = '제주 여행 일정 새로 짜 줘'; from = 'windows' } }
    $null = Tell-Plop '/notify/mute' @{ thread = $t.id }
    $null = Phase $t.id 'new'
    Never { Notice-With '제주 여행 짜기' } '조용히 두었는데 알림이 떴어요' 5
}
Check '설정에서 끝난 일 알림을 끄면: 끝나도 뜨지 않음' {
    $null = Tell-Plop '/notify/settings' @{ done = 'off' }
    $null = Give '제주 여행 일정 알림 없이 짜 줘'
    Never { Notice-With '제주 여행 짜기' } '껐는데 알림이 떴어요' 5
    $null = Tell-Plop '/notify/settings' @{ done = 'away' }
}
Check 'plop 이 꺼진 뒤 알림 센터에 남은 알림을 누르면: plop 이 켜지고 창이 열림' {
    $null = Give '제주 여행 일정 마지막으로 짜 줘'
    $null = Until { Notice-With '제주 여행 짜기' } '알림이 뜨지 않아요' 20
    Quit-Plop
    Start-Sleep 7   # 떠 있던 것이 알림 센터로 들어갈 때까지
    Switch-Center
    try {
        Press-Notice '제주 여행 짜기' 10
        $null = Until { (Window) -ne [IntPtr]::Zero } 'plop 이 켜지지 않아요' 40
    } finally { if (Center-Open) { Switch-Center } }
}
