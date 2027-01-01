# Pasang installer-nya di Windows sungguhan, buka diagram, suruh "agent" menggambar, lalu copot lagi.
# Dipakai di GitHub Actions. Jangan dijalankan di komputer yang Coretan-nya dipakai: datanya ditimpa.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Cuma buat CI.' }
New-Item -ItemType Directory -Force shots | Out-Null

function Need($ok, $what) { if (-not $ok) { throw "GAGAL: $what" }; Write-Host "ok: $what" }
function Shot($name) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen(0, 0, 0, 0, $bmp.Size)
    $bmp.Save("$PWD\shots\$name.png")
}
function Ask($tool, $arguments) {
    $m = @{ jsonrpc = '2.0'; id = 1; method = 'tools/call'; params = @{ name = $tool; arguments = $arguments } }
    $r = ($m | ConvertTo-Json -Depth 20 -Compress) | & $exe mcp | Out-String | ConvertFrom-Json
    Need (-not $r.result.isError) "$tool"
    $r.result.content[0].text
}

$p = Start-Process dist\Coretan-windows-setup.exe '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
Need ($p.ExitCode -eq 0) 'installer selesai'
$exe = "$env:LOCALAPPDATA\Programs\Coretan\coretan.exe"
Need (Test-Path $exe) 'terpasang tanpa admin'
Need ((Get-Item $exe).VersionInfo.ProductName -eq 'Coretan') 'keterangan versi di exe'
Need (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Coretan.lnk") 'ada di Start Menu'

$data = "$env:APPDATA\Coretan\data"
New-Item -ItemType Directory -Force $data | Out-Null
Set-Content "$data\app.ron" '{"prefs":"(agents:true,toured:true)"}' -Encoding ascii
$file = "$PWD\shots\contoh diagram.coretan"
Set-Content $file '{"coretan":7,"pages":[{"name":"Satu","elements":[]},{"name":"Dua","elements":[]}]}' -Encoding ascii

Start-Process $file   # sama seperti diklik dua kali
Start-Sleep 12
Need (Get-Process coretan -ErrorAction SilentlyContinue) 'aplikasinya jalan'
$seen = Ask 'read_canvas' @{}
Need ($seen -match 'contoh diagram') 'diagram yang diklik dua kali kebuka'
Shot 'kebuka'
Ask 'draw' @{ page = 2; shapes = @(@{ key = 'a'; shape = 'Rect'; text = 'Mulai' }, @{ key = 'b'; shape = 'Rect'; text = 'Selesai' }); connections = @(@{ from = 'a'; to = 'b' }) }
Start-Sleep 20   # posisi terakhir dicatat tiap 10 detik, walau didiamkan
Shot 'digambar'
Stop-Process -Name coretan -Force
Start-Sleep 2

Start-Process $exe
Start-Sleep 12
$seen = Ask 'read_canvas' @{}
Shot 'dibuka-lagi'
Write-Host $seen
Need ($seen -match '"on_screen":2' -and $seen -match 'Selesai') 'balik ke halaman terakhir, isinya utuh'
Stop-Process -Name coretan -Force
Start-Sleep 2

Start-Process "$env:LOCALAPPDATA\Programs\Coretan\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES' -Wait
Start-Sleep 5
Need (-not (Test-Path $exe)) 'copot bersih'
Need (Test-Path $data) 'data orangnya nggak ikut dihapus'
