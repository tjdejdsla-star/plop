# 진짜 Claude Code 와 Codex 를 깔아 plop 과 끝까지 맞물려 본다. 계정은 쓰지 않는다: 모델은 이 PC 안의 가짜(realai/model.py), 로그인은 지어낸 것이다.
# GitHub Actions(windows.yml)가 부른다. 프로그램을 깔고 콘솔 글자표와 Git 폴더를 건드리므로 시험용 PC 에서만 돌린다.
# Plop 은 몸통(plop-core), App 은 창까지 있는 진짜 plop.exe 다. 허용을 묻는 고리는 띄운 그 파일이 맡으므로 둘 다 본다.
param(
    [Parameter(Mandatory)][string]$Plop,
    [Parameter(Mandatory)][string]$App,
    [Parameter(Mandatory)][string]$Out
)
$ErrorActionPreference = 'Stop'
$env:PYTHONUTF8 = 1
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$null = New-Item -ItemType Directory -Force $Out
$here = "$PSScriptRoot\realai"
$python = (Get-Command python).Source
$npm = (Get-Command npm.cmd).Source
$node = Split-Path (Get-Command node).Source
# 새 PC 에 있는 것만. 확인 기계에 깔린 개발 도구가 plop 의 찾기를 도와주지 않게 한다
$plain = "$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\Wbem;$env:SystemRoot\System32\WindowsPowerShell\v1.0;$env:ProgramFiles\Git\cmd"
$house = "$env:SystemDrive\Users\홍 길동"
$script:bad = 0

Add-Type -TypeDefinition @'
using System; using System.Collections.Concurrent; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text; using System.Threading;
// 새로 뜬 보이는 콘솔 창을 적는다. 눈 깜빡할 사이에 닫히는 것도 잡게 쉬지 않고 본다
public static class Black {
  delegate bool Each(IntPtr h, IntPtr p);
  [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr p);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public static readonly ConcurrentDictionary<string, int> Seen = new ConcurrentDictionary<string, int>();
  static Dictionary<IntPtr, string> Now() {
    var found = new Dictionary<IntPtr, string>();
    EnumWindows((h, p) => {
      var kind = new StringBuilder(80); GetClassName(h, kind, 80);
      if (IsWindowVisible(h) && (kind.ToString() == "ConsoleWindowClass" || kind.ToString().StartsWith("CASCADIA"))) {
        var name = new StringBuilder(200); GetWindowText(h, name, 200); found[h] = name.ToString();
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static void Start() {
    var known = Now();
    new Thread(() => { while (true) { foreach (var w in Now()) if (!known.ContainsKey(w.Key)) Seen[w.Value] = 1; Thread.Sleep(10); } }) { IsBackground = true }.Start();
  }
}
'@

# 파이썬 확인 하나. 끝난 값이 틀린 것의 수다.
function Run($title, $path, [string[]]$with) {
    Write-Host "`n==== $title"
    $was = $env:PATH
    $env:PATH = $path
    & $python @with
    $code = $LASTEXITCODE
    $env:PATH = $was
    if ($code) { $script:bad += $code }
}
function Say($ok, $what) {
    Write-Host ("{0} {1}" -f $(if ($ok) { 'OK  ' } else { 'NO  ' }), $what)
    if (-not $ok) { $script:bad++ }
}

# 한국어 윈도우의 콘솔처럼 cp949 로
$null = New-Item -Force HKCU:\Console
Set-ItemProperty HKCU:\Console CodePage 949 -Type DWord
[Black]::Start()
$with = @('--plop', $Plop, '--home', $house, '--work', "$house\내 작업")

Run '빈 PC 에서 연결 단추로 깔고 로그인 창까지' $plain (@("$here\connect.py") + $with + '--out', "$Out\connect", '--ai', 'claude,codex,gemini')
Run '공식 설치가 놓은 것으로 끝까지' $plain (@("$here\drive.py") + $with + '--out', "$Out\exe")
Run '두 AI 를 함께 이은 PC 의 인터넷이 끊기면' $plain (@("$here\drive.py") + $with + '--out', "$Out\both", '--ai', 'claude', '--only', 'gone', '--others')
# 이 PC(영어)의 글자표에 있는 글자의 이름: 한국어 윈도우의 한글 이름과 같은 처지다
$known = "$env:SystemDrive\Users\Jérôme Né"
Run 'PC 의 글자표에 있는 이름의 집에 Codex 를' $plain @("$here\connect.py", '--plop', $Plop, '--home', $known, '--work', "$known\work", '--out', "$Out\known", '--ai', 'codex')

$second = "$env:SystemDrive\Users\둘째 사람"
$prefix = "$second\AppData\Roaming\npm"
$null = New-Item -ItemType Directory -Force $prefix
& $npm install -g --prefix $prefix --no-fund --no-audit --loglevel=error '@anthropic-ai/claude-code' '@openai/codex'
$npmed = '--home', $second, '--work', "$second\내 작업"
Run 'npm 이 놓은 .cmd 로 끝까지' "$plain;$node" (@("$here\drive.py", '--plop', $Plop) + $npmed + '--out', "$Out\npm")
Run '창까지 있는 진짜 plop.exe 로' $plain (@("$here\drive.py", '--plop', $App) + $npmed + '--out', "$Out\app", '--ai', 'claude', '--only', 'talk,write,allow,deny,chrome')

Rename-Item "$env:ProgramFiles\Git" 'Git.away'
try {
    $bare = $plain -replace ';[^;]*\\Git\\cmd'
    Run 'Git Bash 가 없는 PC 에서' $bare (@("$here\drive.py", '--plop', $Plop) + $npmed + '--out', "$Out\nogit", '--ai', 'claude', '--only', 'write,shell,allow,deny,forbidden,stop_job,chrome')
} finally {
    Rename-Item "$env:ProgramFiles\Git.away" 'Git'
}

# claude.ai 가 막힌 PC: 단추가 winget 으로 넘어가 깔고, 거기 놓인 것으로 말이 되는지. winget 은 진짜 집에만 깐다
$winget = Get-Command winget -ErrorAction SilentlyContinue
if ($winget) {
    $real = '--plop', $Plop, '--home', $env:USERPROFILE, '--work', "$env:USERPROFILE\work", '--ai', 'claude'
    $hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
    $was = Get-Content -Raw $hosts
    Add-Content $hosts "`r`n127.0.0.1 claude.ai"
    try {
        Run '설치 스크립트를 못 받는 PC 에서 연결 단추로' "$plain;$(Split-Path $winget.Source)" (@("$here\connect.py") + $real + '--out', "$Out\blocked")
    } finally {
        [IO.File]::WriteAllText($hosts, $was)
    }
    Run 'winget 이 놓은 것으로' $plain (@("$here\drive.py") + $real + '--out', "$Out\winget", '--only', 'talk,again')
}

Write-Host "`n==== 검은 창"
$black = [Black]::Seen.Keys
Say (-not $black.Count) "도는 동안 새로 뜬 검은 창 $($black.Count)개 $($black -join ' | ')"

Write-Host "`n==== 틀린 것 $script:bad"
exit $script:bad
