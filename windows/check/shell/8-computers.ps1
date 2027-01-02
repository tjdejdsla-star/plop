# 다른 컴퓨터의 plop 을 쓸 때 창 바깥에서 바뀌는 것: 트레이 메뉴, 제목 막대, 알림, 한 줄 창, 다시 열 때.
# 다른 컴퓨터는 이 기계에 자료를 따로 두고 창과 트레이 없이 켠 몸통(-Core)이고, 사이의 중계는 흉내다(phone.py). 창 안의 화면은 areas/computers.mjs 가 본다.
Area 'computers' '다른 컴퓨터의 plop'
& "$PSScriptRoot\..\..\installer\press.ps1" -Loud -Out $Out
if (-not $Core) { Cannot '다른 컴퓨터의 plop 쓰기' '다른 컴퓨터 노릇을 할 plop-core.exe 를 받지 못했어요(-Core)'; return }
python -m pip install --quiet --disable-pip-version-check cryptography
$far, $relay = 'http://127.0.0.1:8841', 'http://127.0.0.1:8842'
$link = @{ relay = $relay; lan = $false; bonjour = $false }
$kept = "$Out\집"

$mail = [Diagnostics.ProcessStartInfo]::new('python', "`"$PSScriptRoot\..\phone.py`" 8842")
$mail.RedirectStandardInput = $true   # 이 줄이 이어져 있는 동안만 돈다
$mail = [Diagnostics.Process]::Start($mail)

function Ask-Far($path) { Invoke-RestMethod "$far$path" -TimeoutSec 20 }
function Tell-Far($path, $body) { $url = $far; Tell-Plop $path $body }
function Far-Threads { @((Ask-Far '/threads').threads) }
# 집 컴퓨터를 켠다. 창까지 있는 plop 을 하나 더 켜면 트레이 그림과 알림이 어느 쪽 것인지 가릴 수 없다
function Start-Far {
    $env:PLOP_DATA, $env:PLOP_SERVER_PORT, $env:PLOP_WORK_DIR = "$kept\data", '8841', "$kept\work"
    try { $script:home_ = Start-Process $Core -PassThru -WindowStyle Hidden } finally { $env:PLOP_DATA, $env:PLOP_SERVER_PORT, $env:PLOP_WORK_DIR = $null, $null, $null }
    $null = Until { try { Ask-Far '/health' } catch { } } '집 컴퓨터의 plop 이 켜지지 않아요' 40
}
function Stop-Far { if ($home_ -and -not $home_.HasExited) { $home_.Kill($true); $home_.WaitForExit() } }
function Back-Button { [Win]::Inner((Window), '이 PC 로 돌아가기') }
function At-Home { [Win]::Title((Window)) -eq 'plop · 집 PC' -and (Shown (Back-Button)) }
function At-Here { [Win]::Title((Window)) -eq 'plop' -and -not (Shown (Back-Button)) }

$null = New-Item -ItemType Directory -Force "$kept\data", "$kept\work"
@{ lang = 'ko'; link = $link + @{ name = '집 PC' }; notify = @{ quiet = '' } } | ConvertTo-Json -Depth 5 | Set-Content "$kept\data\config.json" -Encoding utf8NoBOM
Config @{ lang = 'ko'; link = $link + @{ name = '학교 PC' }; notify = @{ quiet = '' } }
Start-Resting
Acts @{ when = '집에서'; plan = @{ title = '집에서 하는 일' }; do = @(@{ wait = 3 }, @{ end = "다 했어요.`n`n요약: 집 컴퓨터가 했어요.`n파일: 없음" }) }
Start-Far
$null = Tell-Far '/firstrun' @{ folders = @(); perm = 'basic'; awake = $true }
$null = Tell-Plop '/peers' @{ qr = (Tell-Far '/internal/link/pair' @{ for = 'computer' }).pairing.qr }

Check '연결해 두면 트레이 메뉴에 이 PC 와 집 PC 가 생기고, 지금 쓰는 쪽에 표시가 있음' {
    $menu = Tray-Menu
    $here, $there = (Line-Of $menu '이 PC').Ticked, (Line-Of $menu '집 PC').Ticked
    Close-Menu
    Must ($here -and -not $there) "표시가 달라요: 이 PC $here, 집 PC $there"
}
Check '트레이 메뉴에서 집 PC 를 고르면: 창이 집 컴퓨터의 plop 으로 열리고, 위에 이름과 돌아가는 단추가 있음' {
    Pick '집 PC'
    $null = Until { At-Home } '집 컴퓨터의 화면이 되지 않아요' 40
    Shot 'computers-집'
    $menu = Tray-Menu
    $there = (Line-Of $menu '집 PC').Ticked
    Close-Menu
    Must $there '메뉴의 표시가 집 PC 로 옮겨 가지 않았어요'
}
Check '집 PC 를 볼 때도 위는 한 줄: 이름과 단추가 제목 막대 안에 있고, 창 단추와 두 번 누르기가 그대로 됨' {
    Front-Window
    $all, $r, $key = [Win]::Rect((Window)), [Win+R]::new(), [Win]::Rect((Back-Button))
    $null = [Win]::DwmGetWindowAttribute((Window), 5, [ref]$r, 16)
    Must ($key.T -ge $all.T -and $key.B -le $all.T + $r.B + 2) "제목 막대 밖이에요: 단추 $($key.T - $all.T)~$($key.B - $all.T), 창 단추 $($r.T)~$($r.B)"
    Must ($key.Rt -lt $all.L + $r.L) '창 단추와 겹쳐요'
    Press-Until { Title-Twice } { [Win]::IsZoomed((Window)) } '두 번 눌러도 커지지 않아요'
    Start-Sleep 1
    Shot 'computers-집-가득'
    Must (Shown (Back-Button)) '가득 채우니 돌아가는 단추가 없어요'
    Press-Until { Caption 1 } { -not [Win]::IsZoomed((Window)) } { "되돌아오지 않아요. 단추 자리 $(Caption-Spot 1)" }
    Press-Until { Caption 0 } { [Win]::IsIconic((Window)) } '접히지 않아요'
    $null = [Win]::ShowWindow((Window), 9)
    $null = Until { At-Home } '펴니 집 컴퓨터의 화면이 아니에요'
    Start-Sleep 1
    Shot 'computers-집-다시'
}
Check '이 PC 로 돌아가기: 누르면 띠가 걷히고 이 PC 의 plop 이 보임' {
    Front-Window
    Click-Piece (Window) (Back-Button)
    $null = Until { At-Here } '이 PC 의 화면이 되지 않아요' 20
}
Check '집 PC 를 쓰다 창을 닫고 다시 열어도, plop 을 껐다 켜도: 집 PC 의 plop 이 열림' {
    Pick '집 PC'
    $null = Until { At-Home } '집 컴퓨터의 화면이 되지 않아요' 20
    Close-Window
    $null = Press-Tray
    $null = Until { At-Home } '닫았다 여니 집 컴퓨터가 아니에요' 40
    Close-Window
    Start-Resting
    $null = Press-Tray
    $null = Until { At-Home } '껐다 켜니 집 컴퓨터가 아니에요' 40
    Close-Window
}
Check '집 PC 를 쓰는 동안 집에서 일이 끝나면: 창을 닫아 두어도 이 PC 에 알림이 뜨고, 누르면 집 PC 의 그 스레드가 열림' {
    Start-Sleep 3   # 처음 본 때에 있던 것은 알리지 않는다
    $null = Tell-Far '/capture' @{ text = '집에서 할 일 하나'; from = 'windows' }
    Press-Notice '집 PC' 60
    $null = Until { At-Home } '누르니 집 컴퓨터의 화면이 아니에요' 40
    $null = Until { (Words (Window)) -match '집 컴퓨터가 했어요' } '그 스레드가 열리지 않아요' 30
    Close-Window
}
Check '집 PC 를 쓰는 동안 한 줄 창으로 보내면: 집 컴퓨터가 맡고 이 PC 에는 생기지 않음' {
    $here, $there = @(Threads).Count, (Far-Threads).Count
    Show-Line
    [Win]::Write('집에서 할 일 둘')
    $null = Until { (Written) -eq '집에서 할 일 둘' } '한 줄 창에 글이 들어오지 않았어요' 3
    Press-Keys 0x0D
    $null = Until { (Far-Threads).Count -gt $there } '집 컴퓨터에 생기지 않아요' 30
    $null = Until { -not (Line-Shown) } '보낸 뒤에도 숨지 않아요' 5
    Must (@(Far-Threads).Count -eq ($there + 1)) '집 컴퓨터에 여러 건이 생겼어요'
    Must (@(Threads).Count -eq $here) '이 PC 에도 스레드가 생겼어요'
}
Check '집 컴퓨터가 꺼져 있으면: 창에 닿지 않는다고 나오고, 단추로 이 PC 에 돌아올 수 있음' {
    Stop-Far
    $null = Press-Tray
    $null = Until { At-Home } '띠가 없어요' 40
    $null = Until { $words = Words (Window); $words -match '연결되지 않아요' -and $words -match '켜지면 자동으로 연결돼요' } '닿지 않는다는 말이 없어요' 40
    Shot 'computers-꺼짐'
    Front-Window
    Click-Piece (Window) (Back-Button)
    $null = Until { At-Here } '이 PC 의 화면이 되지 않아요' 20
    Close-Window
}
Check '연결을 끊으면: 트레이 메뉴에서 집 PC 가 사라짐' {
    $null = Tell-Plop "/peers/$([uri]::EscapeDataString('집 PC'))/forget" @{}
    $names = [Win]::Menu((Tray-Menu)).Text
    Close-Menu
    Must (($names -join '/') -notmatch '집 PC|이 PC') "메뉴의 줄: $($names -join '/')"
}
Stop-Far
$mail.StandardInput.Close()
Config @{ lang = 'ko' }
