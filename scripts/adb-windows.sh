#!/bin/bash
# Collects MSYS2's adb with everything it needs, for ThabiPhone on Windows.
# Runs in MSYS2's UCRT64 shell: scripts/adb-windows.sh <output folder>
set -euo pipefail

output=$1
mkdir -p "$output/licences"
cp /ucrt64/bin/adb.exe /ucrt64/bin/AdbWinApi.dll /ucrt64/bin/AdbWinUsbApi.dll "$output"
# The libraries, and the libraries of those.
ldd /ucrt64/bin/adb.exe | awk 'tolower($3) ~ /^\/ucrt64\// { print $3 }' | sort -u |
  while read -r library; do cp "$library" "$output"; done

for library in "$output"/*.{exe,dll}; do
  pacman -Qqo "/ucrt64/bin/$(basename "$library")"
done | sort -u > "$output/packages"
while read -r package; do
  name=${package#mingw-w64-ucrt-x86_64-}
  [ -d "/ucrt64/share/licenses/$name" ] && cp -r "/ucrt64/share/licenses/$name" "$output/licences/"
  pacman -Q "$package"
done < "$output/packages" > "$output/sources.txt"
rm "$output/packages"
echo "Built from source by https://github.com/msys2/MINGW-packages" >> "$output/sources.txt"
