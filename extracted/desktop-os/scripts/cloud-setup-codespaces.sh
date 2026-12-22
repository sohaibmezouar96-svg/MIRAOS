#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source "$ROOT/config/live-build.conf"

if [[ "$(uname -m)" != "x86_64" ]]; then
  echo "ERROR: MIRAOS ISO build currently targets amd64; this Codespace is $(uname -m)." >&2
  exit 1
fi

if [[ "$EUID" -eq 0 ]]; then
  SUDO=()
else
  command -v sudo >/dev/null 2>&1 || { echo "ERROR: sudo is required to install cloud build tools." >&2; exit 1; }
  SUDO=(sudo)
fi

export DEBIAN_FRONTEND=noninteractive
"${SUDO[@]}" apt-get update
"${SUDO[@]}" apt-get install -y --no-install-recommends \
  build-essential rustc cargo \
  "live-build=$MIRAOS_LIVE_BUILD_VERSION" debootstrap xorriso \
  grub-pc-bin grub-efi-amd64-bin syslinux-common syslinux-utils isolinux \
  mtools squashfs-tools cpio rsync dosfstools \
  python3 python3-tk python3-arabic-reshaper python3-bidi xvfb xauth \
  openbox \
  file curl git ca-certificates xz-utils gzip \
  libcap2-bin procps util-linux sudo

RUSTC_VERSION="$(rustc --version | awk '{print $2}')"
if ! dpkg --compare-versions "$RUSTC_VERSION" ge 1.85.0; then
  echo "ERROR: Rust 1.85 or newer is required; found $RUSTC_VERSION." >&2
  exit 1
fi

chmod +x scripts/*.sh
printf '\nMIRAOS cloud toolchain is ready.\n'
printf 'Rust: '; rustc --version
printf 'Cargo: '; cargo --version
printf 'live-build: '; lb --version | head -n 1
printf '\nNext: run scripts/cloud-preflight.sh, then scripts/cloud-build.sh.\n'
