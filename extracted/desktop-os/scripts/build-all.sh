#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
command -v cargo >/dev/null 2>&1 || { echo "cargo is required (Rust 1.85+)." >&2; exit 1; }
cargo check --workspace
cargo test --workspace
cargo build --release --workspace
python3 scripts/test-mira-profile.py
bash -n scripts/mira-wine
bash scripts/mira-wine --help >/dev/null
python3 scripts/test-package-profiles.py
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
cargo run -q -p core-os -- --config examples/core-os.conf --check-config
cargo run -q -p ui-compositor -- --demo --out "$TMP/miraos-smoke.ppm"
[[ "$(head -c 2 "$TMP/miraos-smoke.ppm")" == "P6" ]]
cargo run -q -p pkg-manager -- --help >/dev/null
cargo run -q -p mira-store -- --help >/dev/null
cargo run -q -p mira-browser -- --help >/dev/null
cargo run -q -p mira-ai -- help >/dev/null
for script in scripts/*.sh; do bash -n "$script"; done
sh -n config/hooks/normal/0100-miraos-user.hook.chroot
sh -n config/includes.chroot/usr/local/bin/mira-first-run
scripts/check-mirape.sh
scripts/check-boot.sh
echo "MIRAOS Rust workspace, Mirape and shell-script checks passed."
