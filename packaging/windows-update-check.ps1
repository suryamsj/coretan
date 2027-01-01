# Pasang Coretan 0.0.1, biarkan menemukan versi yang baru dibuat, tutup, lalu pastikan sudah terganti.
# Dipakai di GitHub Actions, setelah windows-check.ps1.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Cuma buat CI.' }
function Need($ok, $what) { if (-not $ok) { throw "GAGAL: $what" }; Write-Host "ok: $what" }
function Until($seconds, $test) {
    for ($i = 0; $i -lt $seconds * 2; $i++) { if (& $test) { return $true }; Start-Sleep -Milliseconds 500 }
    $false
}
function Hash($f) { (Get-FileHash $f -Algorithm SHA256).Hash.ToLower() }

$version = (Select-String '^version = "(.*)"' Cargo.toml | Select-Object -First 1).Matches.Groups[1].Value
$new = 'dist\Coretan-windows-setup.exe'
New-Item -ItemType Directory -Force www\latest\download, "www\download\v$version" | Out-Null
Copy-Item $new "www\download\v$version\"
@{ version = $version; windows = @{ size = (Get-Item $new).Length; sha256 = Hash $new } } |
    ConvertTo-Json | Set-Content www\latest\download\update.json -Encoding ascii
$server = Start-Process python '-m http.server 8123 --bind 127.0.0.1 --directory www' -PassThru -NoNewWindow

$exe = "$env:LOCALAPPDATA\Programs\Coretan\coretan.exe"
$data = "$env:APPDATA\Coretan\data"
Remove-Item "$data\app.ron", "$data\recovery-*" -ErrorAction SilentlyContinue
Set-Content "$data\app.ron" '{"prefs":"(toured:true)"}' -Encoding ascii
Start-Process lama\lama.exe '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait
$wanted = Hash lama\baru.exe
Need ((Hash $exe) -ne $wanted) 'yang lama terpasang'

$app = Start-Process $exe -PassThru
Need (Until 90 { Test-Path "$data\updates\$version-Coretan-windows-setup.exe" }) 'versi baru ketemu dan terunduh sendiri'
Start-Sleep 3
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
[System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen(0, 0, 0, 0, $bmp.Size)
$bmp.Save("$PWD\shots\ada-versi-baru.png")

# AI agent yang masih tersambung menahan coretan.exe; itu nggak boleh menggagalkan pembaruannya.
$start = New-Object System.Diagnostics.ProcessStartInfo $exe, 'mcp'
$start.RedirectStandardInput = $true
$start.UseShellExecute = $false
$agent = [System.Diagnostics.Process]::Start($start)

$app.Refresh()
Need ($app.CloseMainWindow()) 'jendelanya ditutup'
Need ($app.WaitForExit(20000)) 'aplikasinya selesai'
Need (Until 90 { try { (Hash $exe) -eq $wanted } catch { $false } }) 'terganti dengan versi baru'
Need (Until 60 { -not (Get-Process '*-Coretan-windows-setup*' -ErrorAction SilentlyContinue) }) 'installer-nya selesai'
Need (-not (Get-Process coretan -ErrorAction SilentlyContinue)) 'nggak dibuka lagi kalau cuma ditutup'

# Argumen yang sama dengan tombol "Restart and update". Tanpa -Wait: itu ikut menunggu Coretan yang dibukanya.
$setup = Start-Process "$data\updates\$version-Coretan-windows-setup.exe" '/SILENT /relaunch=1 /SUPPRESSMSGBOXES /NORESTART /FORCECLOSEAPPLICATIONS' -PassThru
Need ($setup.WaitForExit(90000)) 'installer-nya selesai lagi'
Need (Until 30 { Get-Process coretan -ErrorAction SilentlyContinue }) 'dibuka lagi kalau diminta'
Start-Sleep 5
Need (Get-Process coretan -ErrorAction SilentlyContinue) 'dan tetap jalan'
Stop-Process -Name coretan -Force
Stop-Process $server -Force
