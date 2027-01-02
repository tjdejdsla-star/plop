# 터미널에서 쓰는 plop: 명령마다 나오는 글(한글)과 끝 번호(0 됨, 1 안 됨, 2 내 답이 필요함, 124 시간이 다 됨)
Area 'command' '터미널 명령'
Start-Resting
$cli = "$home_\bin\plop.exe"
$place = "$Out\내 폴더"
$null = New-Item -ItemType Directory -Force $place
Acts @(
    @{ when = '설치'; plan = @{ title = '도구 설치하기' }; do = @(@{ ask = 'winget install --id Some.Tool'; why = '도구를 깔려고' }, @{ end = "다 했어요.`n`n요약: 깔았어요.`n파일: 없음"; refused = "다 했어요.`n`n요약: 깔지 않았어요.`n파일: 없음" }) },
    @{ when = '오래'; plan = @{ title = '오래 걸리는 일' }; do = @(@{ say = "[단계 1]`n천천히 하고 있어요." }, @{ wait = 60 }, @{ end = "다 했어요.`n`n요약: 끝.`n파일: 없음" }) },
    @{ when = '안내문'; plan = @{ title = '안내문 쓰기' }; do = @(@{ say = "[단계 1]`n초안을 쓰고 있어요." }, @{ say = "[단계 2]`n다듬고 있어요." }, @{ end = "[보고]`n모임은 토요일이에요.`n`n요약: 안내문을 썼어요.`n파일: 없음" }) })

# 셸 하나에서 사람이 치듯 부르고, 끝 번호와 나온 글을 준다
function In-Shell($program, $words, $from) {
    $how = [Diagnostics.ProcessStartInfo]::new($program, $words)
    $how.UseShellExecute, $how.WorkingDirectory = $false, $from
    $how.RedirectStandardOutput = $how.RedirectStandardError = $true
    $how.StandardOutputEncoding = $how.StandardErrorEncoding = [Text.UTF8Encoding]::new($false)
    $p = [Diagnostics.Process]::Start($how)
    $said, $wrongs = $p.StandardOutput.ReadToEndAsync(), $p.StandardError.ReadToEndAsync()
    if (-not $p.WaitForExit(100000)) { $p.Kill($true); throw "끝나지 않아요: $words" }
    [pscustomobject]@{ code = $p.ExitCode; text = ($said.Result + $wrongs.Result).Trim() }
}
function Cmd($line, $from = $Out) { In-Shell "$env:SystemRoot\System32\cmd.exe" "/d /s /c `"`"$cli`" $line`"" $from }
function Shell5($line, $from = $Out) { In-Shell 'powershell.exe' "-NoProfile -EncodedCommand $([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("& '$cli' $line; exit `$LASTEXITCODE")))" $from }
# 끝 번호와 글이 바라는 대로여야 한다. 나온 글을 준다
function Expect($got, $code, $pattern) {
    Must ($got.code -eq $code -and $got.text -match $pattern) "끝 번호 $($got.code)(바라는 것 $code), 글: $($got.text)"
    $got.text
}
function Number-In($text) { [int][regex]::Match($text, '(\d+)번').Groups[1].Value }
function New-Job($text) { Number-In (Expect (Cmd "`"$text`"") 0 '맡겼어요 · \d+번') }

Check 'plop help: 쓰는 법이 한국어로 나옴(끝 번호 0)' { $null = Expect (Cmd 'help') 0 '맡기기. 일 번호가 나와요' }
Check '터미널 창에서 보이는 한글이 깨지지 않음' {
    $p = Start-Process conhost.exe "cmd.exe /d /k `"`"$cli`" help`"" -PassThru
    try {
        $screen = Until { [Win]::Tops('ConsoleWindowClass') | Where-Object { [Win]::Title($_) -match 'cmd|conhost|plop' -and [Win]::IsWindowVisible($_) } | Select-Object -First 1 } '터미널 창이 뜨지 않아요'
        $null = Until {
            $page = $UI::FromHandle($screen).FindFirst($Tree::Subtree, [System.Windows.Automation.PropertyCondition]::new($UI::IsTextPatternAvailableProperty, $true))
            $page -and $page.GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern).DocumentRange.GetText(-1) -match '맡기기'
        } '터미널에 한글이 제대로 보이지 않아요'
    } finally { $p.Kill($true) }
}
Check 'plop status: 켜져 있다고 나옴(0)' { $null = Expect (Cmd 'status') 0 '켜짐 · http://127\.0\.0\.1:8787' }
Check 'plop "할 일": 번호가 나오고, wait 는 끝날 때까지 기다렸다 0 으로 끝남' {
    $n = New-Job '모임 안내문 써 줘'
    $null = Expect (Cmd "wait $n") 0 "${n}번 끝났어요 · 안내문 쓰기"
}
Check 'PowerShell 에서도: 맡기고 기다림' {
    $n = Number-In (Expect (Shell5 '"모임 안내문 써 줘"') 0 '맡겼어요 · \d+번')
    $null = Expect (Shell5 "wait $n") 0 "${n}번 끝났어요"
}
Check '--project 이름: 그 프로젝트로 들어감' {
    $said = Expect (Cmd '"모임 안내문 하나 더 써 줘" --project 모임') 0 "프로젝트 '모임' 에 넣었어요"
    $n = Number-In $said
    $row = Threads | Where-Object id -eq (Ask-Plop "/cli/where?job=$n").thread
    Must ($row.project -eq '모임') "들어간 곳: $($row.project)"
}
Check '"이 폴더 …": 지금 있는 폴더에서 일함' {
    $n = Number-In (Expect (Cmd '"이 폴더 안내문 써 줘"' $place) 0 '맡겼어요 · \d+번')
    $null = Expect (Cmd "wait $n") 0 '끝났어요'
    $told = Get-ChildItem "$acts.told\*.json" | Sort-Object Name | Select-Object -Last 1 | Get-Content -Encoding utf8
    Must ((Ask-Plop "/cli/where?path=$([uri]::EscapeDataString($place))").found) "그 폴더에서 한 일로 남지 않았어요: $($told.Substring(0, 200))"
}
Check 'plop open 폴더: 그 폴더에서 한 일이 창에 열림' {
    $null = Expect (Cmd "open `"$place`"") 0 '열었어요'
    $null = Until { (Window) -ne [IntPtr]::Zero } '창이 열리지 않아요' 20
    $null = Until { (Words (Window)) -match '모임은 토요일이에요' } '그 일이 보이지 않아요' 30
    Close-Window
}
Check 'plop open 번호: 그 일이 창에 열림' {
    $n = (Ask-Plop '/state').done[0].id
    $null = Expect (Cmd "open $n") 0 '열었어요'
    $null = Until { (Window) -ne [IntPtr]::Zero } '창이 열리지 않아요' 20
    $null = Until { (Words (Window)) -match '모임은 토요일이에요' } '그 일이 보이지 않아요' 30
    Close-Window
}
Check 'plop show 번호: 결과가 나옴(0), 없는 번호는 1' {
    $n = (Ask-Plop '/state').done[0].id
    $null = Expect (Cmd "show $n") 0 '(?s)안내문 쓰기 · 끝남.*모임은 토요일이에요'
    $null = Expect (Cmd 'show 9999') 1 '찾지 못했어요|없'
}
Check 'plop logs 번호: 일이 낸 글이 나오고, --filter 는 그 글이 든 줄만' {
    $n = (Ask-Plop '/state').done[0].id
    $null = Expect (Cmd "logs $n") 0 '(?s)초안을 쓰고 있어요.*다듬고 있어요'
    $few = Expect (Cmd "logs $n --filter 다듬고") 0 '다듬고 있어요'
    Must ($few -notmatch '초안을 쓰고') "걸러지지 않았어요: $few"
}
Check 'plop followup 번호 "말": 그 일에 이어서 맡겨짐' {
    $n = (Ask-Plop '/state').done[0].id
    $was = @(Threads).Count
    $null = Expect (Cmd "followup $n `"안내문을 더 짧게`"") 0 '이어서 맡겼어요'
    Must (@(Threads).Count -eq $was) '이어지지 않고 새 스레드가 생겼어요'
}
Check 'plop wait --timeout: 시간이 다 되면 124, plop ls 에는 하는 일로 나옴, plop stop 은 멈춤' {
    $n = New-Job '오래 걸리는 일 해 줘'
    $null = Expect (Cmd "wait $n --timeout 2") 124 '아직 안 끝났어요'
    $null = Until { (Cmd 'ls').text -match "$n\s+하는 중\s+오래 걸리는 일" } { "ls 에 나온 것: $((Cmd 'ls').text)" }
    $null = Expect (Cmd "stop $n") 0 "멈췄어요 · #$n"
    $null = Expect (Cmd "wait $n") 1 '취소됐어요'
}
Check 'plop logs -f: 끝날 때까지 이어서 나옴' {
    $n = New-Job '모임 안내문 천천히 써 줘'
    $null = Expect (Cmd "logs $n -f") 0 '(?s)초안을 쓰고 있어요.*다듬고 있어요'
    Must ((Ask-Plop "/jobs/$n").job.status -eq 'done') '일이 끝나기 전에 그만 보여 줬어요'
}
Check 'plop wait: 내 답이 필요하면 2 로 끝나고 무엇을 묻는지 나옴' {
    $n = New-Job '도구 설치해 줘'
    $null = Expect (Cmd "wait $n") 2 '내 답을 기다려요'
    $null = Expect (Cmd "show $n") 0 '내 답이 필요해요'
    $ask = (Ask-Plop '/state').asks | Where-Object { $_.job.id -eq $n } | Select-Object -First 1
    Must $ask "그 일의 물음이 없어요: $((Ask-Plop '/state').asks | ConvertTo-Json -Compress -Depth 3)"
    $null = Tell-Plop "/ask/$($ask.id)" @{ allow = $false }
    $null = Expect (Cmd "wait $n") 0 '끝났어요'
}
Check 'plop stop --all: 하던 일이 모두 멈춤, 멈출 것이 없으면 없다고 나옴' {
    $one, $two = (New-Job '오래 걸리는 일 하나'), (New-Job '오래 걸리는 일 둘')
    $null = Expect (Cmd 'stop --all') 0 "멈췄어요 · .*#$one|멈췄어요 · .*#$two"
    foreach ($n in $one, $two) { $null = Expect (Cmd "wait $n") 1 '취소됐어요' }
    $null = Expect (Cmd 'stop --all') 0 '멈출 일이 없어요'
}
Check 'plop ls 와 ls --all: 하는 일이 없으면 없다고, --all 이면 끝난 일까지 나옴' {
    $null = Expect (Cmd 'ls') 0 '하는 일이 없어요|취소됨|실패'
    $null = Expect (Cmd 'ls --all') 0 '끝남\s+안내문 쓰기'
}
Check 'plop rm 번호: 그 스레드가 목록에서 없어짐, 도는 일은 --force 가 있어야 지워짐' {
    $n = New-Job '모임 안내문 지울 것 써 줘'
    $null = Expect (Cmd "wait $n") 0 '끝났어요'
    $id = (Ask-Plop "/cli/where?job=$n").thread
    $null = Expect (Cmd "rm $n") 0 '삭제했어요 · 최근 삭제된 항목에서 30일 동안 복원할 수 있어요'
    Must ($id -notin @(Threads | ForEach-Object id)) '지웠는데 목록에 있어요'
    $busy = New-Job '오래 걸리는 일 지우기'
    $null = Until { (Ask-Plop "/cli/where?job=$busy").found } '스레드가 생기지 않아요' 30
    $null = Expect (Cmd "rm $busy") 1 '--force'
    $null = Expect (Cmd "rm $busy --force") 0 '삭제했어요 · 최근 삭제된 항목에서 30일 동안 복원할 수 있어요'
}
Check 'plop pair: 아이폰을 잇는 쪽이 브라우저로 열림' {
    $null = Expect (Cmd 'pair') 0 '열었어요 · http://127\.0\.0\.1:8787/internal/link/page'
    $opened = & "$PSScriptRoot\..\window.ps1" -Opened '/internal/link/page'
    Must $opened '브라우저가 열리지 않았어요'
}
Check '--json: 명령마다 읽을 수 있는 JSON 으로 답함' {
    $n = (Ask-Plop '/state').done[0].id
    foreach ($line in 'status', 'ls --all', "show $n", "wait $n", 'stop --all') {
        $got = Cmd "$line --json"
        try { $null = $got.text | ConvertFrom-Json } catch { throw "JSON 이 아니에요($line): $($got.text)" }
    }
    Must (((Cmd 'show 9999 --json').text | ConvertFrom-Json).error) '안 된 것을 JSON 으로 말하지 않아요'
}
Check '빠뜨리고 부르면: 무엇을 주어야 하는지 말하고 1 로 끝남' {
    $null = Expect (Cmd 'wait') 1 '일 번호를 주세요'
    $null = Expect (Cmd 'followup 1') 1 '이어 말할 글을 주세요'
    $null = Expect (Cmd 'open') 1 '열 폴더나 일 번호를 주세요'
    $null = Expect (Cmd '"안내문 써 줘" --project') 1 '--project 다음에 값을 주세요'
}
Check '모르는 옵션을 붙이면: 할 일로 맡기지 않고 모르는 옵션이라고 말함' {
    $was = @(Threads).Count
    foreach ($line in '--version', '-v', '"안내문 써 줘" --projct 모임') { $null = Expect (Cmd $line) 1 '모르는 옵션이에요: -' }
    Start-Sleep 2
    Must (@(Threads).Count -eq $was) '모르는 옵션이 할 일로 맡겨졌어요'
}
Check '이름만 쳐서 부르기를 켜면: 새 터미널에서 plop 이 되고, 끄면 안 됨' {
    $here = "$env:LOCALAPPDATA\Microsoft\WindowsApps", [Environment]::GetEnvironmentVariable('Path', 'User') -join ';'
    $try = { $env:Path = "$([Environment]::GetEnvironmentVariable('Path', 'User'));$([Environment]::GetEnvironmentVariable('Path', 'Machine'))"; (Get-Command plop -CommandType Application -ErrorAction SilentlyContinue).Source }
    $old = $env:Path
    try {
        Must (Tell-Plop '/cli' @{ on = $true }).installed "켜지지 않았어요($here)"
        $source = & $try
        Must $source '켰는데 새 터미널에서 찾지 못해요'
        $null = Expect (In-Shell "$env:SystemRoot\System32\cmd.exe" '/d /c plop status' $Out) 0 '켜짐'
        $null = Tell-Plop '/cli' @{ on = $false }
        Must (-not (& $try)) '껐는데 아직 불려요'
        $null = Tell-Plop '/cli' @{ on = $true }
        $null = Expect (Cmd '--unlink') 0 ''   # 지울 때 설치 파일이 부르는 것
        Must (-not (& $try)) '--unlink 를 불렀는데 아직 불려요'
    } finally { $env:Path = $old }
}
Check 'plop 이 꺼져 있으면: 꺼져 있다고 말하고 1 로 끝남' {
    Quit-Plop
    $null = Expect (Cmd 'status') 1 'plop 이 꺼져 있어요'
    $null = Expect (Cmd '"안내문 써 줘"') 1 '시작 메뉴에서 plop 을 켜 주세요'
}
