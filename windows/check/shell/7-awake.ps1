# PC 깨워 두기(powercfg 가 보는 부탁)와, PC 를 켤 때 함께 켜지는 명령
Area 'awake' '깨워 두기와 함께 켜기'
Start-Resting
Acts @{ when = '오래'; plan = @{ title = '오래 걸리는 일' }; do = @(@{ wait = 25 }, @{ end = "다 했어요.`n`n요약: 끝.`n파일: 없음" }) }
# 윈도우에 잠들지 말라고 부탁한 것 가운데 plop 이 있나
function Held { (powercfg /requests | Out-String) -match 'plop\.exe' }

Check '맡긴 일이 도는 동안: PC 가 잠들지 않고, 끝나면 다시 잠들 수 있음' {
    Must (-not (Held)) '일이 없는데 붙들고 있어요'
    $t = Give '오래 걸리는 일 해 줘' 'run'
    $null = Until { Held } '일이 도는데 붙들지 않아요' 20
    $null = Phase $t.id 'new'
    $null = Until { -not (Held) } '일이 끝났는데 붙들고 있어요' 20
}
Check '깨워 두기를 끄면: 일이 돌아도 붙들지 않음' {
    $null = Tell-Plop '/awake' @{ on = $false }
    $t = Give '오래 걸리는 일 또 해 줘' 'run'
    Never { Held } '껐는데 붙들고 있어요' 14
    $null = Tell-Plop '/awake' @{ on = $true }
    $null = Phase $t.id 'new'
}
Check '늘 깨워 두기를 켜면: 일이 없어도 붙들고, 끄면 놓음' {
    $null = Tell-Plop '/awake' @{ always = $true }
    $null = Until { Held } '켰는데 붙들지 않아요' 20
    $null = Tell-Plop '/awake' @{ always = $false }
    $null = Until { -not (Held) } '껐는데 붙들고 있어요' 20
}
Check 'PC 를 켤 때 도는 명령: 창 없이 트레이에만 뜸' {
    Quit-Plop
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    Set-ItemProperty $key 'plop' "`"$exe`" --tray"   # 트레이 메뉴와 설치 창이 적는 것과 같은 글(그 점검들이 본다)
    $program, $words = [regex]::Match((Get-ItemProperty $key).plop, '^"(.+)" (.+)$').Groups[1, 2].Value
    Start-Process $program $words
    $null = Until { (Healthy) -and (Named 'plop.shell') -ne 0 } '켜지지 않아요' 40
    Never { (Window) -ne [IntPtr]::Zero } '창이 열렸어요' 4
}
Cannot '정말로 로그아웃하거나 다시 켰을 때 함께 켜지는지' '점검하는 윈도우는 다시 켜면 점검도 끝나요. 윈도우가 켤 때 부르는 명령을 그대로 불러 보는 것까지 봤어요.'
