# 지우기: 지우기 창의 취소, 자료를 남기고 지우기, 다시 깔아 이어 쓰기, 앱 안의 지우기, 자료와 열쇠까지 지우기
Area 'remove' '지우기'
$listed = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\plop'
Start-Resting
Have-Work

# 앱 목록에서 지우기를 누른 것과 같다. 지우는 프로그램은 임시 폴더의 제 사본(~nsu….tmp)으로 옮겨 가 창을 띄운다
function Remover { Get-Process | Where-Object Path -like '*\~nsu*' | Select-Object -First 1 }
function Remove-Page {
    Start-Process (Get-ItemProperty $listed).UninstallString.Trim('"')
    Until { $p = Remover; if ($p) { Dialogs $p.Id | Where-Object { [Win]::GetDlgItem($_, 1) -ne 0 } | Select-Object -First 1 } } '지우기 창이 뜨지 않아요' 20
}
# 자료도 지울지 묻는 창(예 6, 아니요 7)
function Data-Question { Until { $p = Remover; if ($p) { Dialogs $p.Id | Where-Object { [Win]::GetDlgItem($_, 7) -ne 0 } | Select-Object -First 1 } } '자료도 지울지 묻지 않아요' 40 }
# 지우기를 누르고 그 물음에 답한다. 물음 창은 답을 받으면 곧바로 닫힌다
function Remove-Answering($id) {
    $page = Remove-Page
    Press-Until { Click-Item $page 1 } { -not [Win]::IsWindowEnabled([Win]::GetDlgItem($page, 1)) } '지우기를 눌러도 첫 쪽 그대로예요'
    $box = Data-Question
    Press-Until { Click-Item $box $id } { -not (Shown $box) } '답을 눌러도 물음 창이 남아요'
}
function Close-Remover {
    $null = Until { -not (Test-Path $exe) } 'plop 이 남아 있어요' 40
    $p = Remover
    if ($p) {
        $null = Until { $end = Dialogs $p.Id | Select-Object -First 1; $end -and [Win]::GetDlgItem($end, 1) -ne 0 } '끝난 창이 없어요' 20
        Click-Item (Dialogs $p.Id | Select-Object -First 1) 1
        $null = Until { -not (Remover) } '닫아도 지우기 창이 남아요' 20
    }
}
function Must-Be-Gone {
    $left = @($exe, "$home_\bin\plop.exe", $listed, "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\plop.lnk") | Where-Object { Test-Path $_ }
    Must (-not $left -and -not (Healthy)) "남은 것: $left"
}
function Install-Again { Start-Process $Setup '/S' -Wait; Start-Resting }
function Keys-Kept { (cmdkey /list | Out-String) -match 'plop/' }

Check '지우기 창에서 취소: 아무것도 지워지지 않고 plop 은 켜진 그대로' {
    $page = Remove-Page
    Click-Item $page 2
    $null = Until { -not (Remover) } '취소해도 창이 남아요'
    Must ((Test-Path $exe) -and (Test-Path $listed) -and (Healthy)) '취소했는데 지워졌거나 꺼졌어요'
}
Check '지우고, 자료도 지울까요에 아니요: 앱만 없어지고 맡긴 일은 남음. 다시 깔면 이어서 쓸 수 있음' {
    $had = @(Threads).Count
    Remove-Answering 7
    Close-Remover
    Must-Be-Gone
    Must (Test-Path "$data\plop.db") '아니요를 눌렀는데 자료가 없어졌어요'
    Install-Again
    Must (@(Threads).Count -eq $had) "맡긴 일이 $had 개였는데 $(@(Threads).Count) 개예요"
}
Check '앱 안의 plop 지우기에서 내 자료 남겨 두기: 앱만 없어지고 자료는 남음' {
    $null = Open-Plop '--open=set'
    Click-Named (Window) @('도움말') 30
    Click-Named (Window) @('plop 지우기') 30
    $null = Until { (Words (Window)) -match '내 자료 남겨 두기' } '지우기 화면이 나오지 않아요' 30
    Start-Sleep 2
    Click-Named (Window) @('지우기', 'plop 지우기') 15
    $null = Until { -not (Test-Path $exe) } '눌러도 지워지지 않아요' 60
    $null = Until { -not (Remover) } '지우는 프로그램이 끝나지 않아요' 30
    Must-Be-Gone
    Must (Test-Path "$data\plop.db") '남겨 두기인데 자료가 없어졌어요'
}
Check '지우고, 자료도 지울까요에 예: 맡긴 일과 설정, 윈도우에 맡겨 둔 열쇠까지 없어짐' {
    Install-Again
    $null = Tell-Plop '/keybox' @{ action = 'put'; name = 'check-key'; value = 'sk-check-0123456789abcdef0123456789'; hosts = @('api.example.com') }
    Must (Keys-Kept) '열쇠가 윈도우 자격 증명 관리자에 들어가지 않았어요'
    Remove-Answering 6
    Close-Remover
    Must-Be-Gone
    Must (-not (Test-Path $data)) '예를 눌렀는데 자료가 남았어요'
    Must (-not (Keys-Kept)) '윈도우 자격 증명 관리자에 plop 의 열쇠가 남았어요'
}
Cannot '관리자가 아닌 계정에서 깔고 지우기' '점검하는 윈도우의 계정이 관리자예요. 설치 파일은 관리자 권한을 부탁하지 않고 내 폴더와 내 설정에만 적어요.'
