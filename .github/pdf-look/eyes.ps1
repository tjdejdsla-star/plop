# 정한 때마다 바탕 화면을 찍어, 빨간 문서가 그려졌는지 센다.
param([long]$From, [int]$Step, [int]$Times, [string]$Modes, [string]$Out)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$null = New-Item -ItemType Directory -Force $Out
$r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$b = [System.Drawing.Bitmap]::new($r.Width, $r.Height)
$g = [System.Drawing.Graphics]::FromImage($b)
$n = 0
foreach ($mode in $Modes -split ',') {
    $line = ''; $bad = 0; $kept = 0
    for ($i = 0; $i -lt $Times; $i++) {
        $wait = $From + $n * $Step + $Step - 900 - [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
        $g.CopyFromScreen(0, 0, 0, 0, $r.Size)
        $red = 0; $all = 0
        for ($x = 4; $x -lt $r.Width; $x += 16) { for ($y = 4; $y -lt $r.Height; $y += 16) { $c = $b.GetPixel($x, $y); $all++; if ($c.R -gt 200 -and $c.G -lt 60 -and $c.B -lt 60) { $red++ } } }
        $ok = $red / $all -gt 0.01
        $line += if ($ok) { 'o' } else { 'X' }
        if (-not $ok) { $bad++ }
        if ($i -eq 0 -or (-not $ok -and $kept++ -lt 1)) { $b.Save("$Out\$mode-$i-$ok.png") }
        $n++
    }
    Write-Host "결과 $mode : $bad / $Times 안 그려짐  $line"
}
