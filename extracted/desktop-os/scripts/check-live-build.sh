#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$ROOT/config/live-build.conf"

command -v lb >/dev/null 2>&1 || {
  echo "ERROR: live-build is required. Use the Debian 13 build environment." >&2
  exit 1
}

installed_version="$(dpkg-query -W -f='${Version}' live-build 2>/dev/null || true)"
if [[ "$installed_version" != "$MIRAOS_LIVE_BUILD_VERSION" ]]; then
  echo "ERROR: live-build $MIRAOS_LIVE_BUILD_VERSION is required; found ${installed_version:-not installed}." >&2
  echo "Use the Debian 13 (trixie) build environment from .devcontainer." >&2
  exit 1
fi

help="$(lb config --help 2>&1 || true)"
required_options=(
  --mode --ignore-system-defaults --binary-image --bootloaders
  --uefi-secure-boot --image-name --mirror-bootstrap
  --mirror-chroot-security --mirror-binary-security --validate
)
for option in "${required_options[@]}"; do
  if ! grep -Fq -- "$option" <<<"$help"; then
    echo "ERROR: installed live-build does not support $option." >&2
    echo "Use the Debian 13 (trixie) build environment from .devcontainer." >&2
    exit 1
  fi
done

printf 'live-build interface supports the pinned Debian 13 BIOS/UEFI configuration.\n'