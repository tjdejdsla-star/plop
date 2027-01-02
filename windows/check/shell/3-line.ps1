# 한 줄 창: 어디서든 Ctrl+Shift+Space 로 떠서 한 줄을 보내는 작은 창
Area 'line' '한 줄 창'
Start-Resting
if (Hidden-Open) { Click-Desktop }   # 앞의 점검이 펼친 숨은 그림들의 창이 남아 있으면 앞자리를 도로 가져가, 한 줄 창이 숨는다
Acts @{ when = '우유'; plan = @{ title = '우유 사기' }; do = @(@{ end = "다 했어요.`n`n요약: 적어 두었어요.`n파일: 없음" }) }

Check 'Ctrl+Shift+Space: 뜨자마자 바로 쓸 수 있고(한글도), 다시 누르면 숨음' {
    Show-Line
    [Win]::Write('안녕 plop 123')
    $null = Until { (Written) -eq '안녕 plop 123' } { "쓴 글이 달라요: $(Written)" } 3
    Toggle-Line
    $null = Until { -not (Line-Shown) } '다시 눌러도 숨지 않아요' 3
}
Check '한 줄을 쓰고 Enter: 스레드가 생기고, 창은 스스로 숨고 비워짐' {
    Show-Line
    $low = Tall
    [Win]::Write('우유 사기 적어 줘')
    $t = Fresh-Thread { Press-Keys 0x0D; $null = Until { (Tall) -gt $low } '보냈다는 말이 보이지 않아요' 5 }
    $null = Until { -not (Line-Shown) } '보낸 뒤에도 숨지 않아요' 5
    $null = Phase $t.id 'new'
    Toggle-Line
    $null = Until { Line-Shown } '다시 뜨지 않아요'
    Must (-not (Written)) "보낸 글이 남아 있어요: $(Written)"
    Hide-Line
}
Check '빈 글이나 빈칸만 쓰고 Enter: 아무것도 보내지 않고 창은 그대로' {
    # 이전 전송 확인과 트레이에서 벗어난 뒤 빈 입력을 따로 확인한다.
    Click-Desktop
    $null = Until { [Win]::Kind([Win]::GetForegroundWindow()) -in 'Progman', 'WorkerW' } '바탕 화면이 앞에 오지 않아요' 3
    Show-Line
    $had = @(Threads).Count
    Press-Keys 0x0D
    Must (Line-Shown) '빈 글에 Enter를 누르자 창이 숨었어요'
    [Win]::Write('   ')
    $null = Until { (Written) -eq '   ' } '빈칸 세 개를 입력하지 못했어요' 2
    Press-Keys 0x0D
    Never {
        if (@(Threads).Count -ne $had) { throw '빈 글이나 빈칸으로 스레드가 생겼어요' }
        -not (Line-Shown)
    } '빈칸에 Enter를 누른 뒤 창이 숨었어요' 2
    Hide-Line
}
Check '숨기자마자 다시 부르기를 열두 번: 뜰 때마다 사라지지 않고, 바로 쓸 수 있음' {
    foreach ($turn in 1..12) {
        Show-Line
        [Win]::Write("$turn 번째")
        Never { -not (Line-Shown) } "$turn 번째에 저 혼자 사라졌어요" 0.7
        Must ((Written) -eq "$turn 번째") "쓴 글이 달라요: $(Written)"
        Hide-Line
    }
}
Check '앞자리를 잃었다 되찾아도: 둘레에 윈도우의 옛날식 테두리가 덧그려지지 않음' {
    Show-Line
    $line = Named 'plop.line'
    foreach ($on in 0, 1) { $null = [Win]::PostMessage($line, 0x86, [IntPtr]$on, [IntPtr]::Zero) }   # WM_NCACTIVATE
    Start-Sleep -Milliseconds 400
    Add-Type -AssemblyName System.Drawing
    $r = [Win]::Rect($line)
    $b = [System.Drawing.Bitmap]::new(12, 1)
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($r.L, [int](($r.T + $r.B) / 2), 0, 0, $b.Size)
    $edge, $paper = $b.GetPixel(4, 0), $b.GetPixel(11, 0)
    $g.Dispose(); $b.Dispose()
    Must ($edge -eq $paper) "테두리 자리의 빛깔 $edge, 바탕 $paper"
    Hide-Line
}
Check 'Esc: 창이 숨고, 쓰던 창으로 돌아감' {
    Click-Desktop
    $was = Until { $front = [Win]::GetForegroundWindow(); if ([Win]::Kind($front) -in 'Progman', 'WorkerW') { $front } } '바탕 화면이 앞에 오지 않아요' 3
    Show-Line
    [Win]::Write('그만')
    Press-Keys 0x1B
    $null = Until { -not (Line-Shown) } 'Esc 를 눌러도 숨지 않아요' 3
    $null = Until { [Win]::GetForegroundWindow() -eq $was } { "쓰던 창으로 돌아가지 않아요. 앞에 있는 것: $([Win]::Kind([Win]::GetForegroundWindow()))" } 3
}
Check '다른 곳을 누르면: 숨지만, 다시 열면 쓰던 글이 그대로' {
    Show-Line
    [Win]::Write('쓰다 만 글')
    Click-Desktop
    $null = Until { -not (Line-Shown) } '다른 곳을 눌러도 숨지 않아요' 3
    Toggle-Line
    $null = Until { Line-Shown } '다시 뜨지 않아요'
    Must ((Written) -eq '쓰다 만 글') "쓰던 글이 달라졌어요: $(Written)"
    Hide-Line
}
Check '여러 줄을 붙여 넣으면: 한 줄로 이어져 하나도 빠지지 않음' {
    Show-Line
    Set-Clipboard "우유 사기`r`n달걀 사기`r`n빵 사기"
    Press-Keys 0x11, 0x56
    $null = Until { Written } '붙여지지 않아요' 3
    Must ((Written) -eq '우유 사기 달걀 사기 빵 사기') "붙은 글: $(Written)"
    Hide-Line
}
Check '한 줄 창에서 답을 기다리지 않아도 됨: 보낸 뒤 바로 또 보낼 수 있음' {
    $had = @(Threads).Count
    foreach ($n in 1, 2) {
        Show-Line
        [Win]::Write("우유 $n 개 사기")
        Press-Keys 0x0D
        $null = Until { -not (Line-Shown) } '보낸 뒤에도 숨지 않아요' 5
    }
    $null = Until { @(Threads).Count -eq $had + 2 } { "스레드가 $(@(Threads).Count - $had) 개만 생겼어요" } 20
}
Cannot '한 줄 창에서 보내지 못했을 때의 까닭' '한 줄 창과 몸통은 한 프로그램이라 몸통만 답하지 않는 때를 만들 수 없어요. 저장소가 적지 못할 때(디스크가 가득 참)에만 나와요.'
Cannot '한국어 입력기로 조합하며 쓰기' '점검하는 윈도우에 한국어 입력기가 없어요. 다 된 한글을 넣는 것까지만 봤어요.'
