# 설치 파일을 깔고(또는 막 지은 plop.exe 를 -Built 로 주고), 그 plop 의 창에서 단추와 기능을 하나씩 눌러 본다(run.mjs). GitHub Actions(windows.yml)가 부른다. 시험용 계정에서만 돌린다.
param(
    [string]$Setup,
    [string]$Built = '',
    [int]$Scale = 0,
    [int]$Round = 1,
    [string]$Area = '',
    [string]$Part = '1/1',
    [string]$Out = 'press'
)
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\installer\lib.ps1"
Set-Size 1920 1080
Clear-Desktop
Watch-Stray
if ($Scale) { $null = Set-Scale $Scale }
if ($Built) { $exe = (Resolve-Path $Built).Path } else {
    $p = Start-Process $Setup '/S' -Wait -PassThru
    if ($p.ExitCode -or -not (Test-Path $exe)) { throw "깔지 못했어요: $($p.ExitCode)" }
}

# 창 안의 화면에 붙을 자리를 연다. 관리자로 켠 프로그램에는 환경 변수가 듣지 않아 정책 자리에 적는다
$policy = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
$null = New-Item $policy -Force
Set-ItemProperty $policy 'plop.exe' '--remote-debugging-port=9333'
npm install --prefix "$Out\tool" playwright-core@1.63.0 --no-audit --no-fund --loglevel=error
python -m pip install --quiet --disable-pip-version-check cryptography   # 폰 흉내(phone.py)가 쓴다
if ($LASTEXITCODE) { throw 'cryptography 를 받지 못했어요' }
$env:PW = "$Out\tool\node_modules\playwright-core"

$which = if ($Area) { '--area', $Area } else { @() }
node "$PSScriptRoot\run.mjs" --plop $exe --round $Round --part $Part --out $Out @which
exit $LASTEXITCODE
