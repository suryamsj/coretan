#!/bin/sh
# Daftar yang dibaca Coretan untuk tahu ada versi baru.
# packaging/update-json.sh 0.2.0 folder-paket > update.json
set -e
one() {
  sum=$( (sha256sum "$1" 2>/dev/null || shasum -a 256 "$1") | cut -d ' ' -f 1)
  printf '{"size":%d,"sha256":"%s"}' "$(wc -c < "$1")" "$sum"
}
mac=$(one "$2/Coretan-mac.dmg")
windows=$(one "$2/Coretan-windows-setup.exe")
printf '{"version":"%s","mac":%s,"windows":%s}\n' "$1" "$mac" "$windows"
