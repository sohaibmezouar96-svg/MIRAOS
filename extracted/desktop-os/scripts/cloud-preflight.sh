#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

fail() { echo "PREFLIGHT ERROR: $*" >&2; exit 1; }
warn() { echo "PREFLIGHT WARNING: $*" >&2; }

[[ "$(uname -m)" == "x86_64" ]] || fail "MIRAOS ISO target is amd64; this machine is $(uname -m)."
[[ "$EUID" -eq 0 ]] || fail "Run this preflight as root inside the Codespace: sudo scripts/cloud-preflight.sh"

for tool in cargo rustc lb debootstrap xorriso chroot mount umount df; do
  command -v "$tool" >/dev/null 2>&1 || fail "Missing required command: $tool. Run scripts/cloud-setup-codespaces.sh."
done

bash "$ROOT/scripts/check-live-build.sh" || fail "The live-build version is incompatible with the required BIOS/UEFI configuration."

RUSTC_VERSION="$(rustc --version | awk '{print $2}')"
dpkg --compare-versions "$RUSTC_VERSION" ge 1.85.0 || fail "Rust 1.85+ required; found $RUSTC_VERSION."

AVAILABLE_KB="$(df -Pk "$ROOT" | awk 'NR==2 {print $4}')"
AVAILABLE_GB=$((AVAILABLE_KB / 1024 / 1024))
if (( AVAILABLE_GB < 28 )); then
  fail "Only ${AVAILABLE_GB} GiB free. MIRAOS ISO build needs at least 28 GiB free; choose a Codespace with more storage."
fi

# live-build/debootstrap need privileged mount operations inside the build
# environment. Test a tiny temporary tmpfs before downloading/building Debian.
TMP="$(mktemp -d)"
cleanup() {
  if mountpoint -q "$TMP/mnt" 2>/dev/null; then umount "$TMP/mnt" || true; fi
  rm -rf "$TMP"
}
trap cleanup EXIT
mkdir "$TMP/mnt"
if ! mount -t tmpfs -o size=1m tmpfs "$TMP/mnt" 2>/dev/null; then
  fail "This Codespace does not allow the mount capability required by live-build. Use a full cloud Linux VM with root and mount privileges; do not try to work around the container restrictions."
fi
umount "$TMP/mnt"

printf 'Cloud build preflight passed.\n'
printf 'Architecture: %s\n' "$(uname -m)"
printf 'Free disk: %s GiB\n' "$AVAILABLE_GB"
printf 'Rust: %s\n' "$(rustc --version)"
printf 'live-build: %s\n' "$(lb --version | head -n 1)"
printf 'Mount capability: available\n'
printf 'No QEMU or VirtualBox is used by this build workflow.\n'
