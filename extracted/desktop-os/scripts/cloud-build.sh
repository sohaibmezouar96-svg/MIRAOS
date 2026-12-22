#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [[ "$EUID" -ne 0 ]]; then
  echo "Run inside the Codespace with: sudo scripts/cloud-build.sh" >&2
  exit 1
fi

scripts/cloud-preflight.sh
printf '\n[1/3] Running Rust, Mirape, and boot-source checks...\n'
export MIRAPE_REQUIRE_OPENBOX=1
scripts/build-all.sh
printf '\n[2/3] Building the Debian Live ISO...\n'
scripts/build-iso.sh --skip-cargo
printf '\n[3/3] Verifying the resulting BIOS/UEFI ISO boot catalog...\n'
scripts/verify-iso.sh

printf '\nMIRAOS cloud build completed.\n'
printf 'ISO: %s\n' "$ROOT/dist/MIRAOS-0.4.2-amd64.iso"
printf 'SHA256: %s\n' "$ROOT/dist/MIRAOS-0.4.2-amd64.iso.sha256"
printf 'The ISO still needs a real USB boot test on hardware.\n'
