# 트레이: 왼쪽 누르기, 오른쪽 메뉴의 네 줄, 그림에 붙는 말(내 차례), 탐색기가 다시 켜졌을 때
Area 'tray' '트레이'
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

Check '왼쪽 누르기: 창이 열림' {
    $null = Press-Tray
    $null = Until { (Window) -ne [IntPtr]::Zero } '창이 열리지 않아요' 20
    Close-Window
}
Check '오른쪽 누르기: 열기, 한 줄 보내기, PC 를 켤 때 함께 켜기, 끝내기가 나오고 Esc 로 닫힘' {
    $names = [Win]::Menu((Tray-Menu)).Text
    Close-Menu
    Must (($names -replace '\t.*$' -join '/') -eq '열기/한 줄 보내기/PC 를 켤 때 함께 켜기/끝내기') "메뉴의 줄: $($names -join '/')"
}
Check '메뉴를 연 채 다른 곳을 누르면: 메뉴가 닫힘' {
    $null = Tray-Menu
    Click-Desktop
    $null = Until { -not (Shown (Named '#32768')) } '메뉴가 남아요'
}
Check '메뉴의 열기: 창이 열림' {
    Pick '열기'
    $null = Until { (Window) -ne [IntPtr]::Zero } '창이 열리지 않아요' 20
    Close-Window
}
Check '메뉴의 한 줄 보내기: 한 줄 창이 뜸' {
    Pick '한 줄 보내기'
    $null = Until { Line-Shown } '한 줄 창이 뜨지 않아요'
    Press-Keys 0x1B
    $null = Until { -not (Line-Shown) } 'Esc 로 닫히지 않아요'
}
Check '메뉴의 PC 를 켤 때 함께 켜기: 누를 때마다 켜지고 꺼지며, 표시와 윈도우 설정이 함께 바뀜' {
    foreach ($turn in 1, 2) {
        $was = [bool](Get-ItemProperty $run).plop
        $menu = Tray-Menu
        Must ((Line-Of $menu 'PC 를 켤 때').Ticked -eq $was) "메뉴의 표시가 윈도우 설정($was)과 달라요"
        Pick 'PC 를 켤 때' $menu
        $null = Until { [bool](Get-ItemProperty $run).plop -ne $was } "눌러도 $was 그대로예요"
    }
}
Check '내 차례가 생기면: 그림에 "내 차례 1" 이 붙고, 답하면 없어짐' {
    $t = Give '사진 정리하는 도구 하나 설치해 줘' 'me'
    $null = Until { (Tray-Says) -eq 'plop · 내 차례 1' } { "그림의 말: $(Tray-Says)" }
    $asked = (Ask-Plop '/state').asks[0].id
    $null = Tell-Plop "/ask/$asked" @{ allow = $false }
    $null = Until { (Tray-Says) -eq 'plop' } { "답했는데 그림의 말: $(Tray-Says)" }
    $null = Phase $t.id 'new'
}
Check '작업 표시줄이 꺼졌다 켜져도: 그림이 돌아오고 눌러짐' {
    $before = Named 'Shell_TrayWnd'
    Stop-Process -Name explorer -Force
    if ((Wait-For { $now = Named 'Shell_TrayWnd'; $now -ne 0 -and $now -ne $before } 15) -lt 0) { Start-Process explorer }
    $null = Until { $now = Named 'Shell_TrayWnd'; $now -ne 0 -and $now -ne $before } '작업 표시줄이 돌아오지 않아요' 30
    Start-Sleep 5
    $null = Press-Tray
    $null = Until { (Window) -ne [IntPtr]::Zero } '돌아온 그림을 눌러도 창이 열리지 않아요' 20
    Close-Window
}
# Ctrl+Shift+Space 를 먼저 쥐고 있는 다른 프로그램
function Start-Holder {
    $held = "$Out\held.txt"
    Remove-Item $held -ErrorAction SilentlyContinue
    $code = @"
Add-Type -Name K -Namespace H -MemberDefinition '[DllImport("user32")] public static extern bool RegisterHotKey(System.IntPtr h, int id, uint m, uint k);'
[H.K]::RegisterHotKey([IntPtr]::Zero, 1, 6, 0x20) | Set-Content '$held'
Start-Sleep 600
"@
    $p = Start-Process pwsh -ArgumentList '-NoProfile', '-WindowStyle', 'Hidden', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))) -PassThru
    $null = Until { (Get-Content $held -ErrorAction SilentlyContinue) -eq 'True' } '다른 프로그램이 그 글쇠를 쥐지 못했어요' 30
    $p
}
Check 'Ctrl+Shift+Space 를 다른 프로그램이 먼저 쓰고 있으면: 메뉴에 그 글쇠를 적지 않고, 메뉴로는 그대로 뜸' {
    $usual = (Line-Of (Tray-Menu) '한 줄 보내기').Text
    Close-Menu
    Must ($usual -match 'Ctrl\+Shift\+Space') "늘 적혀 있어야 할 글쇠가 없어요: $usual"
    Quit-Plop
    $holder = Start-Holder
    try {
        Start-Resting
        $menu = Tray-Menu
        $now = (Line-Of $menu '한 줄 보내기').Text
        Must ($now -notmatch 'Ctrl') "듣지 않는 글쇠를 적어 두었어요: $now"
        Pick '한 줄 보내기' $menu
        $null = Until { Line-Shown } '메뉴로도 뜨지 않아요'
    } finally {
        Press-Keys 0x1B
        $holder.Kill()
        $holder.WaitForExit()
    }
    Start-Resting
}
Check '메뉴의 끝내기: 그림이 없어지고 plop 이 모두 꺼짐' {
    Pick '끝내기'
    $null = Until { -not (Get-Process plop -ErrorAction SilentlyContinue) } '꺼지지 않아요' 20
    Must (-not (Healthy)) '몸통이 아직 답해요'
}
