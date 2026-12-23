# 트레이: 왼쪽 누르기, 오른쪽 메뉴의 네 줄, 그림에 붙는 말(내 차례), 탐색기가 다시 켜졌을 때
Area 'tray' '트레이'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
Start-Resting

# 작업 표시줄 오른쪽의 plop 그림과 그것이 든 창. 숨은 그림들 속에 있으면 펼친다
function Tray-Icon {
    $mark = [System.Windows.Automation.PropertyCondition]::new($UI::AutomationIdProperty, 'NotifyItemIcon')
    foreach ($try in 1..3) {
        foreach ($kind in 'TopLevelWindowForOverflowXamlIsland', 'Shell_TrayWnd') {
            $bar = Named $kind
            if (-not (Shown $bar)) { continue }
            $icon = $UI::FromHandle($bar).FindAll($Tree::Descendants, $mark) | Where-Object { $_.Current.Name -like 'plop*' } | Select-Object -First 1
            if ($icon) { return [pscustomobject]@{ bar = $bar; part = $icon; name = $icon.Current.Name } }
        }
        $null = Press-In (Named 'Shell_TrayWnd') @('Show Hidden Icons', '숨겨진 아이콘 표시') 5
        Start-Sleep 1
    }
    throw '작업 표시줄에 plop 그림이 없어요'
}
# 트레이의 메뉴를 연다. 메뉴 창을 준다
function Tray-Menu {
    $icon = Tray-Icon
    Click-Part $icon.bar $icon.part -Right
    Until { $menu = Named '#32768'; if (Shown $menu) { $menu } } '메뉴가 열리지 않아요' 5
}
function Lines($menu) { $UI::FromHandle($menu).FindAll($Tree::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::MenuItem } }
function Line-Of($menu, $name) { $line = Lines $menu | Where-Object { $_.Current.Name -like "$name*" } | Select-Object -First 1; Must $line "메뉴에 없어요: $name"; $line }
function Pick($name) { $menu = Tray-Menu; Click-Part $menu (Line-Of $menu $name) }
function Ticked($menu) {
    $state = $null
    (Line-Of $menu 'PC 를 켤 때').TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$state) -and $state.Current.ToggleState -eq 'On'
}

Check '왼쪽 누르기: 창이 열림' {
    $icon = Tray-Icon
    Click-Part $icon.bar $icon.part
    $null = Until { (Window) -ne [IntPtr]::Zero } '창이 열리지 않아요' 20
    Close-Window
}
Check '오른쪽 누르기: 열기, 한 줄 보내기, PC 를 켤 때 함께 켜기, 끝내기가 나오고 Esc 로 닫힘' {
    $menu = Tray-Menu
    $names = @(Lines $menu | ForEach-Object { $_.Current.Name })
    Press-Keys 0x1B
    $null = Until { -not (Shown (Named '#32768')) } 'Esc 를 눌러도 메뉴가 남아요'
    Must (($names -replace '\s*Ctrl.*$' -join '/') -eq '열기/한 줄 보내기/PC 를 켤 때 함께 켜기/끝내기') "메뉴의 줄: $($names -join '/')"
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
        Must ((Ticked $menu) -eq $was) "메뉴의 표시가 윈도우 설정($was)과 달라요"
        Click-Part $menu (Line-Of $menu 'PC 를 켤 때')
        $null = Until { [bool](Get-ItemProperty $run).plop -ne $was } "눌러도 $was 그대로예요"
    }
}
Check '내 차례가 생기면: 그림에 "내 차례 1" 이 붙고, 답하면 없어짐' {
    $t = Give '사진 정리하는 도구 하나 설치해 줘' 'me'
    $null = Until { (Tray-Icon).name -eq 'plop · 내 차례 1' } { "그림의 말: $((Tray-Icon).name)" }
    $asked = (Ask-Plop '/state').asks[0].id
    $null = Tell-Plop "/ask/$asked" @{ allow = $false }
    $null = Until { (Tray-Icon).name -eq 'plop' } { "답했는데 그림의 말: $((Tray-Icon).name)" }
    $null = Phase $t.id 'new'
}
Check '작업 표시줄이 꺼졌다 켜져도: 그림이 돌아오고 눌러짐' {
    $before = Named 'Shell_TrayWnd'
    Stop-Process -Name explorer -Force
    if ((Wait-For { $now = Named 'Shell_TrayWnd'; $now -ne 0 -and $now -ne $before } 15) -lt 0) { Start-Process explorer }
    $null = Until { $now = Named 'Shell_TrayWnd'; $now -ne 0 -and $now -ne $before } '작업 표시줄이 돌아오지 않아요' 30
    Start-Sleep 5
    $icon = Tray-Icon
    Click-Part $icon.bar $icon.part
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
function Shortcut-In($menu) { $line = Line-Of $menu '한 줄 보내기'; "$($line.Current.Name) $($line.Current.AcceleratorKey)" }
Check 'Ctrl+Shift+Space 를 다른 프로그램이 먼저 쓰고 있으면: 메뉴에 그 글쇠를 적지 않고, 메뉴로는 그대로 뜸' {
    $usual = Shortcut-In (Tray-Menu)
    Press-Keys 0x1B
    Must ($usual -match 'Ctrl\+Shift\+Space') "늘 적혀 있어야 할 글쇠가 없어요: $usual"
    Quit-Plop
    $holder = Start-Holder
    try {
        Start-Resting
        $menu = Tray-Menu
        $now = Shortcut-In $menu
        Must ($now -notmatch 'Ctrl') "듣지 않는 글쇠를 적어 두었어요: $now"
        Click-Part $menu (Line-Of $menu '한 줄 보내기')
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
