# phone 을 여럿으로 갈라 어느 것 뒤에 PDF 가 회색이 되는지 보고, 그때의 바탕 화면을 남긴다.
import pathlib, sys
areas, only = pathlib.Path('check/areas'), sys.argv[1].split('+')
p = areas / 'phone.mjs'
s = p.read_text(encoding='utf8')
for name in ('qr(t)', 'pair(t, far)', 'relay(t, far)', 'forget(t, far)', 'shares(t, far)'):
    if name.split('(')[0] not in only:
        s = s.replace(f'    await {name};\n', '')
p.write_text(s, encoding='utf8')
w = pathlib.Path('check/window.ps1')
s = w.read_text(encoding='utf8')
a = "    $share.ToString([cultureinfo]"
assert a in s
s = s.replace(a, r"""    $all = [System.Drawing.Bitmap]::new(1920, 1080)
    [System.Drawing.Graphics]::FromImage($all).CopyFromScreen(0, 0, 0, 0, $all.Size)
    $all.Save("$env:RUNNER_TEMP\press\shots\desk-$([math]::Round($share, 3)).png")
    [Console]::Error.WriteLine("앞 창: " + [Win]::Kind([Win]::GetForegroundWindow()) + " / " + [Win]::Title([Win]::GetForegroundWindow()))
    Get-Process | Where-Object MainWindowTitle | ForEach-Object { [Console]::Error.WriteLine("창: $($_.ProcessName) / $($_.MainWindowTitle)") }
""" + a)
w.write_text(s, encoding='utf8')
