# 트레이: 왼쪽 누르기, 오른쪽 메뉴의 네 줄, 그림에 붙는 말(내 차례), 탐색기가 다시 켜졌을 때
Area 'again' '트레이'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
Start-Resting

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
# plop 그림을 누르고, 누른 그림이 있던 창을 준다. 숨은 그림들의 창은 저절로 닫히기도 해서, 누르기 앞서 닫혔으면 다시 펼쳐 누른다
function Press-Tray([switch]$Right) {
    foreach ($try in 1..3) {
        $icon = Tray-Icon -Bare
        try { Click-Part $icon.bar $icon.part -Right:$Right; return $icon.bar } catch { if ($try -eq 3 -or (In-Sight $icon.bar)) { throw } }
        Write-Host '     숨은 그림들의 창이 먼저 닫혀 다시 누름'
    }
}
# 트레이의 메뉴를 연다. 메뉴 창을 준다
function Tray-Menu {
    $bar = Press-Tray -Right
    if ((Wait-For { Shown (Named '#32768') } 2) -lt 0 -and -not (In-Sight $bar)) {   # 누르는 사이에 닫혔다
        Write-Host '     숨은 그림들의 창이 먼저 닫혀 다시 누름'
        $null = Press-Tray -Right
    }
    Until { $menu = Named '#32768'; if ((Shown $menu) -and [Win]::Menu($menu)) { $menu } } '메뉴가 열리지 않아요' 5
}
function Close-Menu { Press-Keys 0x1B; $null = Until { -not (Shown (Named '#32768')) } 'Esc 를 눌러도 메뉴가 남아요' }
function Line-Of($menu, $name) { $line = [Win]::Menu($menu) | Where-Object { $_.Text -like "$name*" } | Select-Object -First 1; Must $line "메뉴에 없어요: $name"; $line }
function Pick($name, $menu = (Tray-Menu)) { $at = (Line-Of $menu $name).At; Click $menu (($at.L + $at.Rt) / 2) (($at.T + $at.B) / 2) }

foreach ($n in 1..40) {
    Check "메뉴의 열기 $n" {
        Pick '열기'
        $null = Until { (Window) -ne [IntPtr]::Zero } '창이 열리지 않아요' 20
        Close-Window
    }
    Check "메뉴의 한 줄 보내기 $n" {
        Pick '한 줄 보내기'
        $null = Until { Line-Shown } '한 줄 창이 뜨지 않아요'
        Press-Keys 0x1B
        $null = Until { -not (Line-Shown) } 'Esc 로 닫히지 않아요'
    }
}
