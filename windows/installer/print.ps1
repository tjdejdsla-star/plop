# 사진을 기록(log)에도 글자(base64 JPEG)로 남긴다. artifact 를 받을 수 없는 곳에서도 볼 수 있게.
param([Parameter(Mandatory)][string]$Dir, [int]$Quality = 70)
Add-Type -AssemblyName System.Drawing
$codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
$how = [System.Drawing.Imaging.EncoderParameters]::new(1)
$how.Param[0] = [System.Drawing.Imaging.EncoderParameter]::new([System.Drawing.Imaging.Encoder]::Quality, [long]$Quality)
foreach ($f in Get-ChildItem $Dir -Filter *.png -ErrorAction SilentlyContinue) {
    $img = [System.Drawing.Image]::FromFile($f.FullName)
    $m = [IO.MemoryStream]::new()
    $img.Save($m, $codec, $how)
    $img.Dispose()
    $text = [Convert]::ToBase64String($m.ToArray())
    "picture-begin $($f.BaseName)"
    for ($i = 0; $i -lt $text.Length; $i += 4000) { "picture $($text.Substring($i, [math]::Min(4000, $text.Length - $i)))" }
    'picture-end'
}
