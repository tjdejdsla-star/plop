# 큰 창: 제목 막대의 단추, 자리 붙이기, 닫기, 밖에서 자리를 정해 열기, 오른쪽 단추 메뉴, 확대, 파일과 그림 넣기
Area 'window' '창'
Start-Resting
$zip = @{ when = '묶음'; plan = @{ title = '사진 묶음 만들기' }; do = @(@{ write = '묶음.zip'; base64 = 'UEsFBgAAAAAAAAAAAAAAAAAAAAAAAA==' }, @{ end = "한 파일로 묶었어요.`n`n요약: 사진을 묶었어요.`n파일: {file}" }) }
Acts $zip, @{ when = '제주'; plan = @{ title = '제주 여행 짜기' }; do = @(@{ write = '여행.md'; text = "# 제주`n`n성산 일출봉부터 가요." }, @{ end = "[보고]`n성산 일출봉부터 가요.`n`n요약: 사흘 일정을 짰어요.`n파일: {file}" }) }

function Bounds { $r = [Win]::Rect((Window)); "$($r.L),$($r.T) $($r.Rt - $r.L)x$($r.B - $r.T)" }
function Fresh-Window([string[]]$how = @()) {
    if ((Window) -ne [IntPtr]::Zero) { Close-Window }
    $got = Open-Plop $how
    Must ($got.drawn -ge 0) '화면이 뜨지 않아요'
    $null = [Win]::SetWindowPos((Window), [IntPtr]::Zero, 300, 100, 1180, 780, 0x14)
    Start-Sleep -Milliseconds 500
    Front-Window
}
function Sees($pattern, $limit = 20) { $null = Until { (Words (Window)) -match $pattern } "창에 보이지 않아요: $pattern" $limit }

Check '접기 단추: 접히고, plop 을 다시 켜면 같은 자리로 펴짐' {
    Fresh-Window
    $was = Bounds
    Press-Until { Caption 0 } { [Win]::IsIconic((Window)) } '접히지 않아요'
    Start-Process $exe
    $null = Until { -not [Win]::IsIconic((Window)) -and [Win]::GetForegroundWindow() -eq (Window) } '다시 켜도 펴지지 않아요'
    Must ((Bounds) -eq $was) "자리가 달라졌어요: $was -> $(Bounds)"
}
Check '크게 단추: 화면에 꽉 차고, 다시 누르면 되돌아옴' {
    Fresh-Window
    $was = Bounds
    Press-Until { Caption 1 } { [Win]::IsZoomed((Window)) } '커지지 않아요'
    Start-Sleep -Milliseconds 500
    Press-Until { Caption 1 } { -not [Win]::IsZoomed((Window)) } '되돌아오지 않아요'
    $null = Until { (Bounds) -eq $was } { "처음 자리로 되돌아오지 않아요: $was -> $(Bounds)" }
}
Check '제목을 두 번 누르면: 커지고, 다시 두 번 누르면 되돌아옴' {
    Fresh-Window
    Press-Until { Title-Twice } { [Win]::IsZoomed((Window)) } '커지지 않아요'
    Start-Sleep -Milliseconds 700
    Press-Until { Title-Twice } { -not [Win]::IsZoomed((Window)) } '되돌아오지 않아요'
}
Check 'Win+왼쪽 화살표: 화면의 왼쪽 반에 붙음' {
    Fresh-Window
    Press-Keys 0x5B, 0x25
    $null = Until { $r = [Win]::Rect((Window)); $r.L -le 0 -and [math]::Abs($r.Rt - 960) -le 16 } { "붙지 않아요: $(Bounds)" }
    Start-Sleep -Milliseconds 700
    Press-Keys 0x1B
}
Check '닫기 단추: 창만 닫히고 plop 은 트레이에 남음' {
    Fresh-Window
    Caption 2
    $null = Until { (Window) -eq [IntPtr]::Zero } '닫히지 않아요'
    Must (Healthy) '닫았더니 plop 까지 꺼졌어요'
}
Check 'Alt+F4: 창만 닫히고 plop 은 트레이에 남음' {
    Fresh-Window
    Press-Keys 0x12, 0x73
    $null = Until { (Window) -eq [IntPtr]::Zero } '닫히지 않아요'
    Must (Healthy) '닫았더니 plop 까지 꺼졌어요'
}
function Grab($x, $y, $side) {
    $b = [System.Drawing.Bitmap]::new($side, $side)
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($x, $y, 0, 0, $b.Size)
    $g.Dispose()
    $bits = $b.LockBits([System.Drawing.Rectangle]::new(0, 0, $side, $side), 'ReadOnly', 'Format32bppArgb')
    $dots = [byte[]]::new($side * $side * 4)
    [Runtime.InteropServices.Marshal]::Copy($bits.Scan0, $dots, 0, $dots.Length)
    $b.UnlockBits($bits)
    [pscustomobject]@{ dots = $dots; picture = $b }
}
# 창의 한 네모를 화면이 뜬 뒤(뜬 적이 n 번을 넘은 뒤) 1초까지 잇달아 찍는다. 점은 견줄 것, picture 는 볼 것
# 그래픽 카드가 없는 기계에서는 윈도우가 화면을 줄줄이 칠하는 도중이 찍힌다(가로 띠). 잇달아 찍은 둘이 같을 때만 보인 것으로 친다
function Film($x, $y, $side, $n) {
    $clock, $end = [Diagnostics.Stopwatch]::StartNew(), 60000
    while ($clock.ElapsedMilliseconds -lt $end) {
        if ($end -eq 60000 -and (Drawn).Count -gt $n) { $end = $clock.ElapsedMilliseconds + 1000 }
        $at = $clock.ElapsedMilliseconds
        $one = Grab $x $y $side
        foreach ($again in 1..4) {
            # 연달아 바로 읽으면 같은 덜 그려진 가로 띠가 두 번 찍힌다. 다음 화면과 대조한다.
            Start-Sleep -Milliseconds 16
            $next = Grab $x $y $side
            $same = [Win]::Apart($one.dots, $next.dots, 24) -lt 0.01
            $one.picture.Dispose()
            $one = $next
            if ($same) { break }
        }
        [pscustomobject]@{ at = $at; stable = $same; dots = $one.dots; picture = $one.picture }
        Start-Sleep -Milliseconds 9
    }
}
# 찍은 것에서 고르게 열둘을 뽑아 한 장으로 남긴다
function Film-Strip($film, $side, $name) {
    $sheet = [System.Drawing.Bitmap]::new($side * 6, $side * 2)
    $g = [System.Drawing.Graphics]::FromImage($sheet)
    foreach ($i in 0..11) { $g.DrawImage($film[[int]($i * ($film.Count - 1) / 11)].picture, ($i % 6) * $side, [math]::Floor($i / 6) * $side, $side, $side) }
    $sheet.Save("$Out\$name.png")
    $g.Dispose(); $sheet.Dispose()
}
Check '창을 열 때: 처음 맺힌 물방울이 홈의 물방울과 같은 자리, 같은 모양이고 끊기지 않고 이어짐' {
    Set-Dark $true
    try {
        Fresh-Window
        $null = Until { [Win]::IsWindowVisible((Window)) } '창이 없어요'
        Start-Sleep 2
        Close-Window
        $before = (Drawn).Count
        $null = Open-Plop -Meanwhile {
            $r = [Win+R]::new()
            $null = [Win]::DwmGetWindowAttribute((Window), 9, [ref]$r, 16)
            $script:film = @(Film ([int](($r.L + $r.Rt) / 2) - 226) ($r.T + 80) 200 $before)
        }
        Film-Strip $film 200 'window-열기'
        $last, $grown = $film[-1], ($film[0].at + 700)   # 맺혀서 다 자라기까지
        $settled = @($film | Where-Object at -gt $grown)
        Must ($settled.Count -ge 2) '물방울이 다 자란 뒤에 견줄 화면이 모자라요'
        Must (@($settled | Where-Object { -not $_.stable }).Count -eq 0) '물방울이 다 자란 뒤에도 화면이 계속 달라요'
        $far = @($settled | ForEach-Object { [math]::Round([Win]::Apart($_.dots, $last.dots, 24), 3) })
        Write-Host "     $($film.Count)장, 마지막과 다른 몫: $far"
        Must (($far | Measure-Object -Maximum).Maximum -lt 0.06) "물방울이 바뀌거나 비는 때가 있어요: $far"
    } finally { Set-Dark $false }
}
Check '크게 해 둔 채 닫으면: 다음에도 크게 열림' {
    Fresh-Window
    Caption 1
    $null = Until { [Win]::IsZoomed((Window)) } '커지지 않아요'
    Close-Window
    $null = Open-Plop
    Must ([Win]::IsZoomed((Window))) '크게 열리지 않아요'
    $null = [Win]::ShowWindow((Window), 9)
}
Check '밖에서 스레드, 일, 끝난 일을 열면(--open): 그 결과가 보임' {
    $t = Give '제주 여행 일정 짜 줘'
    $job = (Ask-Plop '/state').done[0].id
    foreach ($spot in "thread:$($t.id)", "job:$job", "done:$job") {
        Fresh-Window "--open=$spot"
        Sees '성산 일출봉부터 가요'
    }
}
Check '창이 이미 떠 있을 때 밖에서 다른 자리를 열면: 그 창이 그리로 옮겨 감' {
    Fresh-Window
    Start-Process $exe '--open=memo'
    # 새로 설치하면 먼저 찾아오기는 꺼져 있어 저장한 메모가 열린다.
    Sees '아직 메모가 없어요'
    Sees '메모 쓰기'
    $last = (Threads | Select-Object -First 1).id
    Start-Process $exe "--open=thread:$last"
    Sees '성산 일출봉부터 가요'
}
Check '없는 자리를 열라고 하면: 홈이 열림' {
    Fresh-Window '--open=thread:99999'
    Sees '지난 대화'
}
# 창 안에서 이름이 그 꼴인 것을 찾아 누른다
function Click-Like($pattern, $limit = 20) {
    $part = Until {
        $UI::FromHandle((Window)).FindAll($Tree::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -match $pattern -and -not $_.Current.IsOffscreen } | Select-Object -First 1
    } "누를 것이 없어요: $pattern" $limit
    Click-Part (Window) $part
}
Check '결과의 파일을 누르면 옆에서 열리고, 거기서 결과 파일 열기를 누르면: 쓰던 브라우저로 그 파일이 열림' {
    Fresh-Window "--open=job:$((Ask-Plop '/state').done[0].id)"
    Sees '성산 일출봉부터 가요'
    Click-Like '^여행$'
    Click-Like '^결과 파일 열기$'
    $opened = & "$PSScriptRoot\..\window.ps1" -Opened '/jobs/\d+/file'
    Must $opened '브라우저가 열리지 않았어요'
}
Check '미리 볼 수 없는 결과 파일의 내려받기를 누르면: 다운로드 폴더에 놓임' {
    $null = Give '사진 묶음을 한 파일로 만들어 줘'
    $into = (New-Object -ComObject Shell.Application).NameSpace('shell:Downloads').Self.Path
    $had = @(Get-ChildItem $into -ErrorAction SilentlyContinue | ForEach-Object Name)
    Fresh-Window "--open=job:$((Ask-Plop '/state').done[0].id)"
    Click-Like '^묶음 다운로드$'
    $got = Until { Get-ChildItem $into -ErrorAction SilentlyContinue | Where-Object { $_.Name -notin $had -and $_.Name -match '\.zip$' } | Select-Object -First 1 } "다운로드 폴더에 놓이지 않아요: $into" 20
    Must ($got.Length -eq 22) "받은 크기가 달라요: $($got.Length)"
}
# 화면에 보이는 첫 글 칸
function First-Box {
    $kind = [System.Windows.Automation.PropertyCondition]::new($UI::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)
    Until { $UI::FromHandle((Window)).FindAll($Tree::Descendants, $kind) | Where-Object { -not $_.Current.IsOffscreen } | Select-Object -First 1 } '글 칸을 찾지 못했어요' 15
}
Check '글 칸에서 오른쪽 누르기: 글을 다루는 것만 나오고 새로 고침이나 인쇄는 없음' {
    Fresh-Window
    Start-Sleep 2
    $had = @([Win]::Tops('Chrome_WidgetWin_1'))
    [Win]::Write('안녕')
    Click-Part (Window) (First-Box) -Right
    # 창이 먼저 뜨고 그 안의 줄은 조금 뒤에 채워진다
    $names = Until {
        $new = [Win]::Tops('Chrome_WidgetWin_1') | Where-Object { $_ -notin $had -and [Win]::IsWindowVisible($_) }
        $new | ForEach-Object { Words $_ } | Where-Object { $_ } | Select-Object -First 1
    } '메뉴가 나오지 않아요' 5
    Press-Keys 0x1B
    Write-Host "     메뉴: $names"
    Must ($names -match 'Paste|붙여넣기' -and $names -notmatch 'Reload|Print|Inspect|Save as|Back|새로 고침|인쇄|검사') "메뉴의 줄: $names"
}
# 글 칸의 높이가 처음의 몇 배인가. 창을 넓게 두어, 커져도 화면의 짜임이 바뀌지 않게 한다
function Wide-Window {
    Fresh-Window
    $null = [Win]::SetWindowPos((Window), [IntPtr]::Zero, 40, 40, 1840, 940, 0x14)
    Start-Sleep 2
    Front-Window
}
function Grown($times, $why) {
    $null = Until { [math]::Abs((First-Box).Current.BoundingRectangle.Height / $tall - $times) -lt 0.05 } { "${why}: 바라는 것 $times 배, 지금 $([math]::Round((First-Box).Current.BoundingRectangle.Height / $tall, 2)) 배" } 5
}
Check 'Ctrl 과 +, -, 0: 화면이 커지고 작아지고 처음 크기로, 키운 것은 창을 닫았다 열어도 그대로' {
    Wide-Window
    $tall = (First-Box).Current.BoundingRectangle.Height
    Press-Keys 0x11, 0xBB
    Grown 1.1 '커지지 않아요'
    Press-Keys 0x11, 0xBB
    Grown 1.25 '한 번 더 커지지 않아요'
    Press-Keys 0x11, 0xBD
    Grown 1.1 '작아지지 않아요'
    Wide-Window
    Grown 1.1 '다시 열었더니 달라졌어요'
    Press-Keys 0x11, 0x30
    Grown 1 '처음 크기로 돌아오지 않아요'
}
Check 'Ctrl 을 누르고 휠: 화면이 커지고, Ctrl 과 0 으로 돌아옴' {
    Wide-Window
    $tall = (First-Box).Current.BoundingRectangle.Height
    $r = [Win]::Rect((Window))
    [Win]::Move(($r.L + $r.Rt) / 2, ($r.T + $r.B) / 2)
    [Win]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 100
    try { [Win]::Wheel(120); Start-Sleep -Milliseconds 100 } finally { [Win]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }
    Grown 1.1 '휠로 커지지 않아요'
    Press-Keys 0x11, 0x30
    Grown 1 '처음 크기로 돌아오지 않아요'
}
Check '복사해 둔 그림을 글 칸에 붙여 넣으면: 첨부로 붙음' {
    Fresh-Window
    Start-Sleep 2
    $picture = [System.Drawing.Bitmap]::new(40, 40)
    [System.Windows.Forms.Clipboard]::SetImage($picture)
    Press-Keys 0x11, 0x56
    Sees '\.png'
}
# 파일 하나를 끌 수 있는 작은 창을 띄운다(탐색기에서 끄는 것과 같은 꼴로 건넨다)
function Start-Source($file) {
    $form = @"
Add-Type -AssemblyName System.Windows.Forms
`$f = [System.Windows.Forms.Form]@{ Text = 'plop-끌기'; StartPosition = 'Manual'; Location = '20,20'; Size = '240,120'; TopMost = `$true }
`$f.Add_MouseDown({ `$null = `$f.DoDragDrop([System.Windows.Forms.DataObject]::new('FileDrop', [string[]]@('$file')), 'Copy') })
`$null = `$f.ShowDialog()
"@
    Start-Process pwsh -WindowStyle Hidden -ArgumentList '-NoProfile', '-WindowStyle', 'Hidden', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($form))) -PassThru
}
Check '파일을 창에 끌어다 놓으면: 첨부로 붙음' {
    Fresh-Window
    Start-Sleep 2
    $file = "$Out\끌어온 글.txt"
    '끌어다 놓은 글' | Set-Content $file -Encoding utf8
    $source = Start-Source $file
    try {
        $from = Until { [Win]::FindWindow([NullString]::Value, 'plop-끌기') | Where-Object { $_ -ne 0 } } '끌 것이 뜨지 않아요' 20
        $a, $b = [Win]::Rect($from), [Win]::Rect((Window))
        $null = Until { [Win]::At($a.L + 120, $a.T + 80) -eq $from } '끌 것이 아직 화면에 나오지 않았어요' 20
        Start-Sleep -Milliseconds 500   # 창이 보인 뒤 누름을 들을 때까지
        [Win]::Move($a.L + 120, $a.T + 80)
        [Win]::Hold($true, $false)
        foreach ($i in 1..12) { [Win]::Move($a.L + 120 + ($b.L + 700 - $a.L - 120) * $i / 12, $a.T + 80 + ($b.T + 400 - $a.T - 80) * $i / 12) }
        Start-Sleep -Milliseconds 500
        [Win]::Hold($false, $false)
        Sees '끌어온 글'
    } finally { $source.Kill() }
}
Close-Window
