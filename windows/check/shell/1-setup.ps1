# 설치 창: 첫 쪽, 취소, 끝 쪽의 고르기 둘(켜고 끈 네 경우), 다시 깔 때 꺼 둔 것이 꺼진 채인지, 예전 앱이 있을 때의 물음
Area 'setup' '설치 창'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$approved = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$listed = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\plop'
$openBox, $bootBox = 'plop 켜기', 'PC 를 켤 때 함께 켜기'

function Booting { (Get-ItemProperty $run).plop }
function Running { (Named 'plop.shell') -ne 0 }
# 설치 파일을 켜고 단추가 있는 창을 준다(처음에 잠깐 뜨는 '여는 중' 창에는 단추가 없다)
function Setup-Page($how) {
    $script:installer = if ($how) { Start-Process $Setup $how -PassThru } else { Start-Process $Setup -PassThru }
    Until { Dialogs $installer.Id | Where-Object { [Win]::GetDlgItem($_, 1) -ne 0 } | Select-Object -First 1 } '설치 창이 뜨지 않아요' 30
}
# 누르면 설치가 끝나는 단추. 창이 닫힌 뒤에도 프로그램은 잠깐 더 남아 있을 수 있다
function End-Setup($h, $id, $reason) {
    Press-Until { Click-Item $h $id } { $installer.HasExited -or -not (Shown $h) } $reason
    Must ($installer.WaitForExit(30000)) $reason
}
function Box($h, $name) { $box = [Win]::Inner($h, $name); Must (Shown $box) "고르는 칸이 없어요: $name"; $box }
function Checked($h, $name) { [Win]::Ticked((Box $h $name)) }
function Choose($h, $name, $on) {
    if ((Checked $h $name) -eq $on) { return }
    Start-Sleep 1   # 쪽이 막 바뀌는 중에는 눌리지 않는다
    Press-Until { if ((Checked $h $name) -ne $on) { Click-Piece $h (Box $h $name) } } { (Checked $h $name) -eq $on } "눌러도 '$name' 이 바뀌지 않아요"
}
# 첫 화면과 마지막 화면의 단추는 ID가 같다. 여전히 처음 화면일 때만 다시 누른다.
function Finish-Install($h) {
    $null = Until { (Words $h) -match '한 줄로 맡기면' } '첫 쪽이 나오지 않아요' 20
    Press-Until {
        $button = [Win]::GetDlgItem($h, 1)
        if ((Words $h) -match '한 줄로 맡기면' -and [Win]::Text($button) -match '설치|다음') {
            Click-Item $h 1
        }
    } { (Words $h) -notmatch '한 줄로 맡기면' } '설치를 눌러도 첫 쪽 그대로예요'
    $null = Until { (Words $h) -match '다 깔았어요' } { "끝 쪽이 나오지 않아요: $(Words $h)" } 120
}
# 사람처럼 끝까지 눌러 깐다. 고르지 않은 칸은 나온 그대로 둔다. 두 칸이 처음에 어떻게 나왔는지를 준다
function Install-By-Hand($open, $boot) {
    $h = Setup-Page '/LANG=1042'
    Finish-Install $h
    $first = [pscustomobject]@{ open = Checked $h $openBox; boot = Checked $h $bootBox }
    if ($null -ne $open) { Choose $h $openBox $open }
    if ($null -ne $boot) { Choose $h $bootBox $boot }
    End-Setup $h 1 '마침을 눌러도 창이 닫히지 않아요'
    $first
}
# 윈도우는 로그인한 뒤 한가해졌을 때 "함께 켜기" 에 적힌 것을 한 번 켠다. 막 켜진 가상 기계에서는 그때가 점검 가운데일 수 있어서,
# 표시를 남기는 것을 하나 적어 두고 그것이 켜질 때까지 먼저 기다린다
$pass = "$Out\로그인-때-켜짐.txt"
function Passed { if (Test-Path $pass) { "윈도우가 함께 켠 때: $((Get-Item $pass).CreationTime.ToString('mm:ss'))" } else { '윈도우가 함께 켜는 때가 아직 안 왔어요' } }
function Wait-Login {
    Set-ItemProperty $run 'plop-check' "cmd.exe /c echo 1 > `"$pass`""
    $null = Wait-For { Test-Path $pass } 100
    Write-Host "     $(Passed), 지금 $(Get-Date -Format 'mm:ss')"
}
Wait-Login
function Must-Stay-Off {
    Never { Running } {
        $who = (Get-CimInstance Win32_Process -Filter "Name='plop.exe'" | ForEach-Object { "$($_.CreationDate.ToString('mm:ss')) $($_.CommandLine) ← $((Get-Process -Id $_.ParentProcessId -ErrorAction SilentlyContinue).ProcessName)" }) -join ' / '
        "끄고 마쳤는데 plop 이 켜졌어요. 지금 $(Get-Date -Format 'mm:ss'), 켜진 것: $who, $(Passed), 기록: $((Log | Select-Object -Last 6) -join ' / ')"
    }
}
function Must-Open { $null = Until { (Window) -ne [IntPtr]::Zero } '켜고 마쳤는데 창이 열리지 않아요' 40 }

Check '설치 창의 첫 쪽: 무엇을 하는 앱인지와 설치·취소 단추가 한국어로 보임' {
    $h = Setup-Page '/LANG=1042'
    $said = Words $h
    $buttons = (1, 2 | ForEach-Object { [Win]::Text([Win]::GetDlgItem($h, $_)) }) -join ' '
    End-Setup $h 2 '취소를 눌러도 닫히지 않아요'
    Must ($said -match '한 줄로 맡기면' -and $said -match '관리자 권한 없이') "첫 쪽의 글이 달라요: $said"
    Must ($buttons -match '설치|다음' -and $buttons -match '취소') "단추의 글이 달라요: $buttons"
}
Check '첫 쪽에서 취소: 창이 닫히고 아무것도 깔리지 않음' {
    $h = Setup-Page '/LANG=1042'
    End-Setup $h 2 '취소를 눌러도 닫히지 않아요'
    Must (-not (Test-Path $exe) -and -not (Test-Path $listed) -and -not (Booting)) '취소했는데 무언가 깔렸어요'
}
Check '윈도우의 언어가 영어면: 설치 창도 영어로 나옴' {
    $h = Setup-Page
    $said = Words $h
    End-Setup $h 2 '취소를 눌러도 닫히지 않아요'
    Must ($said -match 'Say it in one line' -and $said -notmatch '[가-힣]') "영어가 아니에요: $said"
}
Check '처음 깔기: 둘 다 켜진 채로 나오고, 마치면 plop 창이 열리고 PC 를 켤 때도 함께 켜짐' {
    $first = Install-By-Hand
    Must ($first.open -and $first.boot) "처음부터 켜져 있어야 해요: $first"
    Must-Open
    Must ((Booting) -eq "`"$exe`" --tray") "함께 켜기에 적힌 것: $(Booting)"
}
Check '다시 깔기, plop 켜기만 끄고 마침: 켜지지 않고 함께 켜기는 그대로' {
    $first = Install-By-Hand $false
    Must-Stay-Off
    Must ($first.boot -and (Booting)) '켜 두었던 함께 켜기가 꺼졌어요'
}
Check '다시 깔기, 켜 두었던 함께 켜기를 끄고 마침: 정말 꺼짐' {
    $null = Install-By-Hand $false $false
    Must (-not (Booting)) "껐는데 그대로 적혀 있어요: $(Booting)"
    Must-Stay-Off
}
Check '다시 깔기: 꺼 둔 함께 켜기는 꺼진 채로 나오고, 그대로 마치면 꺼진 채' {
    $first = Install-By-Hand $true
    Must-Open
    Must (-not $first.boot) '꺼 두었는데 켜진 채로 나와요'
    Must (-not (Booting)) '꺼 두었는데 켜졌어요'
}
Check '다시 깔기, 함께 켜기만 켜고 마침: 지금은 켜지지 않고 PC 를 켤 때 함께 켜짐' {
    $null = Install-By-Hand $false $true
    Must-Stay-Off
    Must ((Booting) -eq "`"$exe`" --tray") "함께 켜기에 적힌 것: $(Booting)"
}
Check '작업 관리자에서 꺼 둔 함께 켜기: 다시 깔아도 꺼진 채' {
    if (-not (Test-Path $approved)) { $null = New-Item $approved -Force }
    Set-ItemProperty $approved 'plop' ([byte[]](3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)) -Type Binary
    $first = Install-By-Hand $false
    $mark = (Get-ItemProperty $approved).plop
    Must (-not $first.boot) '작업 관리자에서 껐는데 켜진 채로 나와요'
    Must (-not (Booting) -or ($mark -and $mark[0] % 2)) '작업 관리자에서 껐는데 다시 켜졌어요'
}

# ---- 예전 앱(0.x)이 깔려 있을 때
function Older-Question {
    if ((Get-Item $exe).VersionInfo.FileVersion -notlike '0.2*') { Start-Process "$home_\uninstall.exe" "/S _?=$home_" -Wait }
    $script:older = Start-Older
    $script:installer = Start-Process $Setup '/LANG=1042' -PassThru
    Until { Dialogs $installer.Id | Where-Object { [Win]::GetDlgItem($_, 6) -ne 0 } | Select-Object -First 1 } '바꿀지 묻지 않아요' 30
}
Check '예전 plop 이 있으면 바꿀지 묻고, 아니요를 누르면: 그대로 둠' {
    $h = Older-Question
    Must ((Words $h) -match '예전 plop 이 있어요|has the older plop') "묻는 글이 달라요: $(Words $h)"   # 이 물음은 /LANG 보다 먼저라 윈도우의 언어를 따른다
    End-Setup $h 7 '아니요를 눌러도 끝나지 않아요'
    Must (-not $older.HasExited -and (Get-Item $exe).VersionInfo.FileVersion -like '0.2*') '아니요를 눌렀는데 바뀌었어요'
    $older.Kill()
}
Check '예를 누르면: 예전 plop 을 끝내고 새 plop 으로 바꿈' {
    $h = Older-Question
    Click-Item $h 6
    $page = Until { Dialogs $installer.Id | Where-Object { [Win]::GetDlgItem($_, 1) -ne 0 -and [Win]::GetDlgItem($_, 6) -eq 0 } | Select-Object -First 1 } '예를 눌러도 설치 창이 나오지 않아요' 20
    Finish-Install $page
    Choose $page $openBox $false
    End-Setup $page 1 '마침을 눌러도 창이 닫히지 않아요'
    Must ($older.HasExited -and (Get-Item $exe).VersionInfo.FileVersion -notlike '0.2*') '새 plop 으로 바뀌지 않았어요'
    Must (-not (Get-ItemProperty $run).Hub) '예전 앱이 함께 켜지려고 적어 둔 것이 남았어요'
}
