#!/usr/bin/env bash
set -Eeuo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ISO="${1:-$ROOT/dist/MIRAOS-0.4.2-amd64.iso}"
[[ -f "$ISO" ]] || { echo "ISO not found: $ISO" >&2; exit 1; }
command -v xorriso >/dev/null 2>&1 || { echo "xorriso is required" >&2; exit 1; }

if command -v file >/dev/null 2>&1; then file "$ISO"; fi
REPORT="$(xorriso -indev "$ISO" -report_el_torito plain 2>&1)" || {
  printf '%s\n' "$REPORT" >&2
  echo "Could not read the ISO El Torito boot catalog." >&2
  exit 1
}
printf '%s\n' "$REPORT"

# A hybrid image intended for old BIOS and UEFI systems must expose both entries.
printf '%s\n' "$REPORT" | grep -Eiq 'El Torito image[[:space:]]*:[[:space:]]*[0-9]+[[:space:]]+BIOS' || {
  echo "ERROR: BIOS El Torito boot entry is missing." >&2
  exit 1
}
printf '%s\n' "$REPORT" | grep -Eiq 'El Torito image[[:space:]]*:[[:space:]]*[0-9]+[[:space:]]+UEFI' || {
  echo "ERROR: UEFI El Torito boot entry is missing." >&2
  exit 1
}

xorriso -indev "$ISO" -report_system_area plain 2>&1
sha256sum "$ISO"
echo "ISO boot catalog check passed (BIOS + UEFI). USB boot still requires a real-hardware test."
