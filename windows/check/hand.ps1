# 윈도우 겉(설치 창, 트레이, 알림, 한 줄 창 …)을 사람처럼 누르고, 됐는지 장부에 적는다. shell/ 의 점검들이 쓴다.
# 부르는 쪽(shell.ps1)이 $Out 과 $Round 를 정하고 installer/lib.ps1 을 먼저 부른다.
$acts = "$Out\acts.json"

# ---- 장부. 꼴은 ledger.mjs 가 남기는 것과 같아서 table.mjs 가 한 표로 모은다
function Area($area, $title) {
    $script:book = [ordered]@{
        area = "shell-$area"; title = $title; round = $Round
        rows = [Collections.Generic.List[object]]::new(); left = [Collections.Generic.List[object]]::new(); seen = @{}; used = @{}
    }
}
function Save-Area {
    $book | ConvertTo-Json -Depth 6 | Set-Content "$Out\$($book.area)-$Round.json" -Encoding utf8NoBOM
    $script:wrong += @($book.rows | Where-Object { -not $_.ok }).Count
    $script:tried += $book.rows.Count
}
# 하나를 해 보고 적는다. 던지면 안 된 것이다: 화면을 찍어 두고 다음으로 간다
function Check([string]$what, [scriptblock]$how) {
    $began = [Diagnostics.Stopwatch]::StartNew()
    $broke = ''
    try { $null = & $how } catch {
        $at = ($_.ScriptStackTrace -split "`n" | Where-Object { $_ -match '\\shell\\' } | Select-Object -First 1) -replace '^.*\\shell\\', '' -replace ': line ', ':'
        $broke = "$_ [$("$at".Trim())]"
    }
    if ($broke) {
        $broke += " (앞에 있는 창: $([Win]::Title([Win]::GetForegroundWindow())))"
        $broke += (Log | Select-Object -Last 6 | ForEach-Object { "`n      plop 기록: $_" }) -join ''
    }
    $row = [ordered]@{ what = $what; ok = -not $broke; ms = [int]$began.ElapsedMilliseconds }
    if ($broke) {
        $row.why = $broke
        $short = $what -replace '[^\w가-힣]+', '-'
        try { Shot ("{0}-{1:00}-{2}" -f $book.area, ($book.rows.Count + 1), $short.Substring(0, [math]::Min(24, $short.Length))) } catch { }
    }
    $book.rows.Add($row)
    Write-Host ("{0} [{1}] {2} ({3}ms){4}" -f $(if ($broke) { '안 됨' } else { '  됨 ' }), $book.title, $what, $row.ms, $(if ($broke) { "`n      $broke" }))
}
# 여기서는 해 볼 수 없는 것과 그 까닭
function Cannot($what, $reason) {
    $book.left.Add([ordered]@{ what = $what; why = $reason })
    Write-Host "못 봄 [$($book.title)] ${what}: $reason"
}

# ---- 보기
function Must($ok, $reason) { if (-not $ok) { throw $reason } }
# 될 때까지 되풀이해 묻고 그 답을 준다. 끝내 안 되면 멈춘다
function Until([scriptblock]$ask, $reason, [double]$limit = 10) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        $answer = & $ask
        if ($answer) { return $answer }
        Start-Sleep -Milliseconds 100
    } while ($watch.Elapsed.TotalSeconds -lt $limit)
    throw "$(if ($reason -is [scriptblock]) { & $reason } else { $reason })"
}
# 그동안 한 번도 그렇게 되지 않아야 한다
function Never([scriptblock]$ask, $reason, [double]$during = 4) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while ($watch.Elapsed.TotalSeconds -lt $during) {
        if (& $ask) { throw $(if ($reason -is [scriptblock]) { & $reason } else { $reason }) }
        Start-Sleep -Milliseconds 100
    }
}
function Shown($h) { $h -and $h -ne [IntPtr]::Zero -and [Win]::IsWindowVisible($h) }

# ---- 누르기. 모두 진짜 마우스다: 덮여 있으면 눌리지 않는다
function Click($h, $x, $y, [switch]$Right, [int]$Times = 1) {
    $covered = [Win]::Click($h, [int]$x, [int]$y, $Right, $Times)
    if ($covered -match 'wsl|CASCADIA') {   # 가상 기계가 저 혼자 띄우는 검은 창. 점검을 돌리는 창일 수도 있어 끝내지 않고 내린다
        Drop-Stray
        [Win]::Lower([int]$x, [int]$y)
        Start-Sleep 2
        $covered = [Win]::Click($h, [int]$x, [int]$y, $Right, $Times)
    }
    if ($covered -match 'CoreWindow\] Start') {   # 첫 로그인 창이 늦게 걷히면 시작 메뉴가 펼쳐진 채로 남는다
        Press-Keys 0x1B
        Start-Sleep 2
        $covered = [Win]::Click($h, [int]$x, [int]$y, $Right, $Times)
    }
    Must (-not $covered) $covered
}
# 창 안의 것 하나의 한가운데
function Click-Piece($h, $piece) {
    $r = [Win]::Rect($piece)
    Click $h (($r.L + $r.Rt) / 2) (($r.T + $r.B) / 2)
}
# 창 안의 단추 하나(번호로). 설치 창과 물음 창은 언어마다 단추의 글이 달라 번호로 찾는다
# 창의 그 번호 단추. 흐린 단추는 사람도 못 누르니 켜질 때까지 기다린다(자료까지 지울 때는 닫기가 늦게 켜진다)
function Click-Item($h, $id) {
    $button = [Win]::GetDlgItem($h, $id)
    $null = Until { [Win]::IsWindowEnabled($button) } '단추가 흐린 채로 있어요' 40
    Start-Sleep 1   # 창이 떠오르는 중에는 눌리지 않는다
    Click-Piece $h $button
}
# 건네는 묶음 안에서는 press, ask, reason, try 를 제 변수로 쓰지 말 것: 여기의 것으로 바뀌어 읽힌다.
# 누르고 그렇게 되기를 기다린다. 가상 기계에서는 드물게 누른 것이 사라져서, 사람처럼 세 번까지 다시 눌러 보고 그 일을 기록에 남긴다
function Press-Until([scriptblock]$press, [scriptblock]$ask, $reason) {
    foreach ($try in 1..3) {
        $null = & $press
        if ((Wait-For $ask 10) -ge 0) { return }
        Write-Host "     눌러도 그대로예요($try 번째). 앞에 있는 창: $([Win]::Title([Win]::GetForegroundWindow()))"
    }
    throw $(if ($reason -is [scriptblock]) { & $reason } else { $reason })
}
function Click-Part($h, $part, [switch]$Right) {
    $r = $part.Current.BoundingRectangle
    Click $h ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2) -Right:$Right
}
# 창 안에서 그 이름의 것을 찾아 누른다
function Click-Named($h, [string[]]$names, [double]$limit = 15) {
    $part = Find-In $h $names $limit
    Must $part "누를 것이 없어요: $($names -join ', ')"
    Click-Part $h $part
}
# 바탕 화면의 빈 곳. 다른 창이 그 자리에 없어야 한다
function Click-Desktop {
    $all = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    Click ([IntPtr]::Zero) ($all.Width * 0.9) ($all.Height * 0.3)
}
# 물음 창(메시지 상자)과 설치 창은 모두 이 종류다. 그 프로그램이 띄운 것만
function Dialogs($id) { [Win]::Tops('#32770') | Where-Object { [Win]::Owner($_) -eq $id -and [Win]::IsWindowVisible($_) } }

# ---- plop 에게 묻기와, AI 노릇(acted.py)
function Ask-Plop($path) { Invoke-RestMethod "$url$path" -TimeoutSec 20 }
function Threads { (Ask-Plop '/threads').threads }
function Acts([object[]]$list) { ConvertTo-Json @($list) -Depth 9 | Set-Content $acts -Encoding utf8NoBOM }
# 그 스레드가 그 꼴이 될 때까지: new 끝났고 아직 안 봄, run 하는 중, me 내 차례
function Phase($id, $want, $limit = 60) {
    Until { Threads | Where-Object { $_.id -eq $id -and $_.phase -eq $want } | Select-Object -First 1 } { "스레드 $id 이 $want 가 되지 않아요(지금 $((Threads | Where-Object id -eq $id).phase))" } $limit
}
# how 를 하는 동안 새로 생긴 스레드
function Fresh-Thread([scriptblock]$how, $limit = 30) {
    $had = @(Threads | ForEach-Object id)
    $null = & $how
    Until { Threads | Where-Object id -notin $had | Select-Object -First 1 } '스레드가 생기지 않아요' $limit
}
function Give($text, $want = 'new') {
    $t = Fresh-Thread { Tell-Plop '/capture' @{ text = $text; from = 'windows' } }
    Phase $t.id $want
}
# 처음 안내를 끝낸 사람의 plop 을 켠다(없으면 깔고서). AI 노릇은 대본(acts.json)대로 한다. 창은 열지 않는다
function Start-Resting {
    if (-not (Test-Path $exe)) { Start-Process $Setup '/S' -Wait }
    Quit-Plop
    $kept = if (Test-Path "$data\config.json") { Get-Content "$data\config.json" -Raw | ConvertFrom-Json -AsHashtable } else { @{} }
    $kept.lang = 'ko'
    Config $kept
    if (-not (Test-Path $acts)) { '[]' | Set-Content $acts -Encoding utf8NoBOM }
    $env:PYTHONUTF8, $env:PLOP_ACTS, $env:PLOP_CLAUDE, $env:PLOP_SIGNALS = '1', $acts, "$Out\claude.cmd", '0'
    "@python `"$PSScriptRoot\acted.py`" %*" | Set-Content $env:PLOP_CLAUDE -Encoding ascii
    $times = @(Log | Select-String '창과 트레이를 켰어요').Count
    Start-Process $exe '--tray'
    $null = Until { (Healthy) -and @(Log | Select-String '창과 트레이를 켰어요').Count -gt $times } 'plop 이 켜지지 않아요' 40   # 글쇠와 트레이는 몸통보다 조금 뒤에 듣는다
    if (-not (Ask-Plop '/firstrun').done_at) { $null = Tell-Plop '/firstrun' @{ folders = @(); perm = 'basic'; awake = $true } }
}
# 맡긴 일이 하나도 없으면 하나 만든다
function Have-Work { if (-not @(Threads).Count) { $null = Give '가족 여행 일정 짜 줘' } }
# 제목 막대의 단추: 접기 0, 크게 1, 닫기 2
function Caption-Spot($nth) {
    $all, $r = [Win]::Rect((Window)), [Win+R]::new()
    $null = [Win]::DwmGetWindowAttribute((Window), 5, [ref]$r, 16)
    [int]($all.L + $r.L + ($r.Rt - $r.L) * ($nth + 0.5) / 3), [int]($all.T + ($r.T + $r.B) / 2)
}
function Caption($nth) {
    $x, $y = Caption-Spot $nth
    Click (Window) $x $y
}
function Title-Twice { $r = [Win]::Rect((Window)); Click (Window) (($r.L + $r.Rt) / 2) ($r.T + 16) -Times 2 }
# 창을 앞에 둔다. 이 점검은 뒤에서 돌아, 윈도우가 여기서 켠 것을 앞으로 내주지 않을 때가 있다. 그때는 사람처럼 제목 막대를 누른다
function Front-Window {
    if ((Wait-For { [Win]::GetForegroundWindow() -eq (Window) } 2) -ge 0) { return }
    Write-Host "     앞에 있는 창: $([Win]::Title([Win]::GetForegroundWindow())). 제목 막대를 눌러 plop 을 앞으로 가져옴"
    $r = [Win]::Rect((Window))
    Click (Window) ($r.L + 300) ($r.T + 16)
    $null = Until { [Win]::GetForegroundWindow() -eq (Window) } '눌러도 창이 앞으로 오지 않아요' 5
}
function Close-Window {
    if ((Window) -ne [IntPtr]::Zero) { $null = [Win]::PostMessage((Window), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
    $null = Until { (Window) -eq [IntPtr]::Zero } '창이 닫히지 않아요'
}

# ---- 트레이
# 창이 눈에 보이는지. 숨은 그림들의 창은 화면에 없는데도 보이는 창이라고 답할 때가 있어, 그 자리에 정말 있는지를 본다
function In-Sight($h) {
    if (-not (Shown $h)) { return $false }
    $r = [Win]::Rect($h)
    [Win]::At([int](($r.L + $r.Rt) / 2), [int](($r.T + $r.B) / 2)) -eq $h
}
function Hidden-Open { In-Sight (Named 'TopLevelWindowForOverflowXamlIsland') }
# 숨은 그림들을 펼치는 꺾쇠를 누른다. 창이 저절로 닫힌 뒤에도 꺾쇠가 "숨기기" 로 남아 있을 때가 있어, 이름의 앞만 본다
function Open-Hidden {
    $bar = Named 'Shell_TrayWnd'
    $all = $UI::FromHandle($bar).FindAll($Tree::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $part = $all | Where-Object { $_.Current.Name -match 'Hidden Icons|숨겨진 아이콘' } | Select-Object -First 1
    if (-not $part) { Write-Host "     꺾쇠가 없어요. 작업 표시줄에 있는 것: $($all.Current.Name -join ' / ')"; return }
    try { Click-Part $bar $part } catch { Write-Host "     꺾쇠를 누르지 못함: $_" }
}
# 작업 표시줄 오른쪽의 plop 그림. 숨은 그림들 속에 있으면 펼친다. 그 창은 미끄러져 올라와서, 누를 그림(-Bare)은 제자리에 앉아 드러날 때까지 기다린다
function Tray-Icon([switch]$Bare) {
    $why = '작업 표시줄에 plop 그림이 없어요'
    $mark = [System.Windows.Automation.PropertyCondition]::new($UI::AutomationIdProperty, 'NotifyItemIcon')
    foreach ($try in 1..20) {
        foreach ($kind in 'TopLevelWindowForOverflowXamlIsland', 'Shell_TrayWnd') {
            $bar = Named $kind
            if (-not (Shown $bar)) { continue }
            $icon = $UI::FromHandle($bar).FindAll($Tree::Descendants, $mark) | Where-Object { $_.Current.Name -like 'plop*' } | Select-Object -First 1
            if (-not $icon) { continue }
            $found = [pscustomobject]@{ bar = $bar; part = $icon; name = $icon.Current.Name }
            if (-not $Bare) { return $found }
            $was = $icon.Current.BoundingRectangle
            Start-Sleep -Milliseconds 600   # 앞의 창이 닫히면 숨은 그림들의 창도 곧 따라 닫힌다. 그 사이에 누르면 메뉴까지 함께 닫힌다
            $r = $icon.Current.BoundingRectangle
            if ($r.IsEmpty) { continue }   # 그사이 그림이 새로 그려졌다
            if ($r -eq $was -and [Win]::At([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)) -eq $bar) { return $found }
            $why = 'plop 그림이 다른 것에 덮여 있어요'
        }
        if ($try % 4 -eq 1 -and -not (Hidden-Open)) { Open-Hidden }
        Start-Sleep -Milliseconds 300
    }
    throw "$why (숨은 그림들의 창이 보임: $(Hidden-Open))"
}
# 그림에 붙은 말. 허용을 묻는 알림이 25초 동안 그림을 덮기도 해서, 덮여 있어도 읽는다. 윈도우가 앞에 앱의 이름을 한 번 더 붙인다
function Tray-Says { (Tray-Icon).name -replace '^plop plop', 'plop' }
# 숨은 그림들이 같은 창을 공유한다. 마우스가 옮겨가는 동안 순서가 바뀌어도 다른 앱을 누르지 않는다.
function Test-PlopTrayHit($icon, [int]$x, [int]$y) {
    # Windows 11에서 FromPoint는 그림 대신 펼친 창 전체를 돌려줄 수 있다.
    # 마우스를 옮긴 뒤 모든 그림을 다시 읽고 이 자리를 차지하는 그림 하나를 확인한다.
    if ([Win]::At($x, $y) -ne $icon.bar) { return $false }
    $mark = [System.Windows.Automation.PropertyCondition]::new($UI::AutomationIdProperty, 'NotifyItemIcon')
    $items = $UI::FromHandle($icon.bar).FindAll($Tree::Descendants, $mark)
    $hit = $null
    foreach ($part in $items) {
        $rect = $part.Current.BoundingRectangle
        if ($rect.IsEmpty -or $rect.Width -le 0 -or $rect.Height -le 0) { continue }
        if ($x -lt $rect.Left -or $x -ge $rect.Right -or $y -lt $rect.Top -or $y -ge $rect.Bottom) { continue }
        if ($null -ne $hit -or $part.Current.Name -notlike 'plop*') { return $false }
        $hit = $part
    }
    if ($null -eq $hit) { return $false }
    $r = $hit.Current.BoundingRectangle
    return (-not $r.IsEmpty -and $hit.Current.Name -like 'plop*' -and
        [int]($r.X + $r.Width / 2) -eq $x -and [int]($r.Y + $r.Height / 2) -eq $y -and
        [Win]::At($x, $y) -eq $icon.bar -and [Win]::CursorAt($x, $y))
}
function Press-Tray([switch]$Right) {
    foreach ($try in 1..3) {
        $icon = Tray-Icon -Bare
        try {
            $r = $icon.part.Current.BoundingRectangle
            if ($r.IsEmpty) { continue }
            $x = [int]($r.X + $r.Width / 2)
            $y = [int]($r.Y + $r.Height / 2)
            [Win]::Move($x, $y)
            if (-not (Test-PlopTrayHit $icon $x $y)) {
                Write-Host '     마우스 아래 그림이 바뀌어 누르기 전에 plop을 다시 찾음'
                continue
            }
        } catch [System.Windows.Automation.ElementNotAvailableException] {
            continue
        }
        # 좌표를 확인한 뒤 다시 이동하지 않는다. 실제 클릭은 한 번만 한다.
        try {
            [Win]::Hold($true, [bool]$Right)
            Start-Sleep -Milliseconds 40
        } finally {
            [Win]::Hold($false, [bool]$Right)
        }
        Start-Sleep -Milliseconds 60
        return $icon.bar
    }
    throw '마우스 아래에 plop 트레이 그림이 없어요'
}
# 트레이의 메뉴를 연다. 메뉴 창을 준다. 다른 프로그램의 그림이 막 생기거나 없어지면 자리가 밀려 옆 그림이 눌린다. 그때는 닫고 다시 누른다
function Tray-Menu {
    foreach ($try in 1..3) {
        $bar = Press-Tray -Right
        if ((Wait-For { Shown (Named '#32768') } 2) -lt 0 -and -not (In-Sight $bar)) {   # 누르는 사이에 닫혔다
            Write-Host '     숨은 그림들의 창이 먼저 닫혀 다시 누름'
            $null = Press-Tray -Right
        }
        $menu = Until { $open = Named '#32768'; if ((Shown $open) -and [Win]::Menu($open)) { $open } } '메뉴가 열리지 않아요' 5
        $whose = (Get-Process -Id ([Win]::Owner($menu)) -ErrorAction SilentlyContinue).ProcessName
        if ($whose -eq 'plop') { return $menu }
        if ($try -eq 3) { Close-Menu; throw "plop 대신 $whose 메뉴가 열렸어요" }
        Write-Host "     옆 그림($whose)의 메뉴가 열려 다시 누름"
        $null = Close-Menu
    }
}
function Close-Menu { Press-Keys 0x1B; $null = Until { -not (Shown (Named '#32768')) } 'Esc 를 눌러도 메뉴가 남아요' }
function Line-Of($menu, $name) { $line = [Win]::Menu($menu) | Where-Object { $_.Text -like "$name*" } | Select-Object -First 1; Must $line "메뉴에 없어요: $name"; $line }
function Pick($name, $menu = (Tray-Menu)) {
    $line = Line-Of $menu $name
    foreach ($attempt in 1, 2) {
        $at = $line.At
        try {
            Click $menu (($at.L + $at.Rt) / 2) (($at.T + $at.B) / 2)
            break
        } catch {
            # Win.Click은 다른 창이 그 자리를 차지하면 누르기 전에 멈춘다.
            # 메뉴가 닫히며 바탕 화면이나 숨은 아이콘 창만 남았을 때에 한해 다시 연다.
            if ($attempt -ne 1 -or "$_" -notmatch '^다른 창에 덮여 있어요: \[(Progman|TopLevelWindowForOverflowXamlIsland)\]') { throw }
            if ((Wait-For { -not (Shown $menu) } 1) -lt 0) { throw }
            Write-Host '     누르기 전에 트레이 메뉴가 닫혀 같은 항목을 한 번 더 확인'
            $menu = Tray-Menu
            $again = Line-Of $menu $name
            Must ($again.Text -eq $line.Text -and $again.Ticked -eq $line.Ticked) '누르기 전에 메뉴 내용이 바뀌었어요'
            $line = $again
        }
    }
    $null = Until { -not (Shown $menu) } "메뉴에서 $name 을(를) 눌렀는데 메뉴가 그대로 있어요"
}

# ---- 한 줄 창
function Edit-Box { [Win]::FindWindowEx((Named 'plop.line'), [IntPtr]::Zero, 'Edit', [NullString]::Value) }
function Written { [Win]::Text((Edit-Box)) }
function Tall { $r = [Win]::Rect((Named 'plop.line')); $r.B - $r.T }
function Toggle-Line { Press-Keys 0x11, 0x10, 0x20 }
# 띄우고, 남아 있던 글을 비운다
function Show-Line {
    if (-not (Line-Shown)) { Toggle-Line }
    $null = Until { Line-Shown } 'Ctrl+Shift+Space 를 눌러도 뜨지 않아요'
    Start-Sleep -Milliseconds 200
    foreach ($try in 1..3) {   # 다른 창이 앞자리를 잠깐 가져갔다 돌려주는 사이에 친 글쇠는 그 창으로 간다
        Press-Keys 0x11, 0x41
        Press-Keys 0x2E
        if ((Wait-For { -not (Written) } 1) -ge 0) { return }
    }
    throw "지워지지 않아요: $(Written)"
}
function Hide-Line { if (Line-Shown) { Press-Keys 0x1B }; $null = Until { -not (Line-Shown) } 'Esc 를 눌러도 숨지 않아요' }

# ---- 알림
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
