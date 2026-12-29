#!/usr/bin/env bash
# Fail when any built installer exceeds LIMIT_MB (default 25 MB).
set -euo pipefail

limit_mb="${LIMIT_MB:-25}"
limit_bytes=$((limit_mb * 1024 * 1024))
bundle_dir="target/release/bundle"

if [ ! -d "$bundle_dir" ]; then
  echo "no bundle directory at $bundle_dir" >&2
  exit 1
fi

found=0
failed=0
while IFS= read -r -d '' file; do
  case "$file" in
    *.deb|*.rpm|*.AppImage|*.dmg|*.msi|*setup.exe)
      found=$((found + 1))
      size=$(wc -c < "$file" | tr -d ' ')
      human=$(awk -v s="$size" 'BEGIN { printf "%.1f MB", s / 1048576 }')
      if [ "$size" -gt "$limit_bytes" ]; then
        echo "FAIL  $human  $file (limit $limit_mb MB)"
        failed=1
      else
        echo "ok    $human  $file"
      fi
      ;;
  esac
done < <(find "$bundle_dir" -type f -not -path "*/tools/*" -print0)

if [ "$found" -eq 0 ]; then
  echo "no installers found under $bundle_dir" >&2
  exit 1
fi
exit "$failed"
