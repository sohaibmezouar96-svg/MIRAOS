#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source "$ROOT/config/live-build.conf"

SKIP_CARGO=0
CLEAN=0
PROFILE="${MIRAOS_BUILD_PROFILE:-balanced}"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --skip-cargo) SKIP_CARGO=1; shift ;;
    --clean) CLEAN=1; shift ;;
    --profile)
      [[ $# -ge 2 ]] || { echo "ERROR: --profile requires lite, balanced, or full." >&2; exit 2; }
      PROFILE="$2"
      shift 2
      ;;
    -h|--help)
      cat <<'HELP'
Usage: scripts/build-iso.sh [--clean] [--skip-cargo] [--profile lite|balanced|full]

Build MIRAOS OS as an amd64 Debian Live ISO (hybrid USB/UEFI/BIOS image).
The build downloads Debian packages and requires root for live-build's chroot.
The build profile selects optional packages for the target ISO; it does not
infer target hardware from the machine performing the build.
Use --clean to remove live-build's cached build tree before rebuilding.
HELP
      exit 0 ;;
    *) echo "Unknown argument: $1" >&2; exit 2 ;;
  esac
done

case "$PROFILE" in
  lite|balanced|full) ;;
  *) echo "ERROR: unknown profile '$PROFILE'; choose lite, balanced, or full." >&2; exit 2 ;;
esac

bash "$ROOT/scripts/check-live-build.sh"

echo "[0/6] Running the boot/session preflight checks..."
"$ROOT/scripts/check-boot.sh"

if [[ "$SKIP_CARGO" -eq 0 ]]; then
  command -v cargo >/dev/null 2>&1 || { echo "ERROR: cargo is required. Install Rust/Cargo first." >&2; exit 1; }
  echo "[1/6] Building the Rust workspace (release)..."
  cargo build --release --workspace
fi

if [[ "$EUID" -ne 0 ]]; then
  command -v sudo >/dev/null 2>&1 || { echo "ERROR: root privileges are required; run with sudo." >&2; exit 1; }
  echo "[2/6] Re-running the ISO stage with sudo..."
  args=(--skip-cargo --profile "$PROFILE")
  [[ "$CLEAN" -eq 1 ]] && args+=(--clean)
  exec sudo --preserve-env=PATH "$0" "${args[@]}"
fi

for tool in lb xorriso debootstrap; do
  command -v "$tool" >/dev/null 2>&1 || {
    echo "ERROR: missing build tool '$tool'. See docs/BUILDING_AR.md." >&2
    exit 1
  }
done

PROFILE_LIST="$ROOT/config/package-lists/miraos-profile.list.chroot"
[[ ! -e "$PROFILE_LIST" ]] || { echo "ERROR: refusing to overwrite existing $PROFILE_LIST" >&2; exit 1; }
install -m 0644 "$ROOT/config/package-profiles/$PROFILE.packages" "$PROFILE_LIST"
trap 'rm -f "$PROFILE_LIST"' EXIT

mkdir -p config/includes.chroot/usr/bin config/includes.chroot/usr/share/miraos \
  config/includes.chroot/usr/lib/miraos config/includes.chroot/etc/mirape \
  config/includes.chroot/usr/share/themes/Mirape/openbox-3
for binary in core-os ui-compositor pkg-manager mira-store mira-browser mira-ai; do
  [[ -x "target/release/$binary" ]] || {
    echo "ERROR: missing release binary target/release/$binary; run scripts/build-all.sh first." >&2
    exit 1
  }
done
install -m 0755 target/release/core-os config/includes.chroot/usr/bin/core-os
install -m 0755 target/release/ui-compositor config/includes.chroot/usr/bin/ui-compositor
install -m 0755 target/release/pkg-manager config/includes.chroot/usr/bin/pkg-manager
install -m 0755 target/release/mira-store config/includes.chroot/usr/bin/mira-store
install -m 0755 target/release/mira-browser config/includes.chroot/usr/bin/mira-browser
install -m 0755 target/release/mira-ai config/includes.chroot/usr/bin/mira-ai
install -m 0755 scripts/check-hardware.sh config/includes.chroot/usr/bin/mira-hardware-check
install -m 0755 scripts/mira-profile.py config/includes.chroot/usr/local/bin/mira-profile
install -m 0755 scripts/mira-compat.sh config/includes.chroot/usr/local/bin/mira-compat
install -m 0755 scripts/mira-store-gui.sh config/includes.chroot/usr/local/bin/mira-store-gui
install -m 0755 scripts/mira-wine config/includes.chroot/usr/local/bin/mira-wine
install -m 0755 scripts/mira-first-run.sh config/includes.chroot/usr/share/miraos/mira-first-run.sh
install -m 0644 assets/mira-wallpaper.svg config/includes.chroot/usr/share/miraos/mira-wallpaper.svg
install -m 0644 assets/mira-browser-home.html config/includes.chroot/usr/share/miraos/browser-home.html
install -m 0755 mirape/mirape-shell.py config/includes.chroot/usr/lib/miraos/mirape-shell.py
install -m 0755 mirape/mirape-session config/includes.chroot/usr/bin/mirape-session
install -m 0755 mirape/mirape-session-inner config/includes.chroot/usr/lib/miraos/mirape-session-inner
install -m 0755 mirape/mirape-launcher config/includes.chroot/usr/bin/mirape-launcher
install -m 0644 assets/mirape/rc.xml config/includes.chroot/etc/mirape/rc.xml
install -m 0644 assets/mirape/openbox-3/themerc config/includes.chroot/usr/share/themes/Mirape/openbox-3/themerc
install -m 0644 assets/mirape/translations.json config/includes.chroot/usr/share/miraos/mirape-translations.json

if [[ "$CLEAN" -eq 1 ]]; then
  echo "Cleaning previous live-build output and cache..."
  lb clean --purge
fi

echo "Preparing ISO filesystem and Mirape session files..."

echo "[3/6] Configuring Debian 13 (trixie) live-build..."
# Recreate only live-build's generated settings so stale options from an older
# build cannot silently override this script. User-authored includes/hooks stay.
rm -f config/binary config/bootstrap config/chroot config/common config/source
lb config \
  --mode debian \
  --ignore-system-defaults \
  --distribution "$MIRAOS_DISTRIBUTION" \
  --architecture "$MIRAOS_ARCHITECTURE" \
  --binary-image iso-hybrid \
  --bootloaders "syslinux,grub-efi" \
  --debian-installer live \
  --initsystem systemd \
  --archive-areas "$MIRAOS_ARCHIVE_AREAS" \
  --mirror-bootstrap "$MIRAOS_DEBIAN_MIRROR" \
  --mirror-chroot "$MIRAOS_DEBIAN_MIRROR" \
  --mirror-chroot-security "$MIRAOS_SECURITY_MIRROR" \
  --mirror-binary "$MIRAOS_DEBIAN_MIRROR" \
  --mirror-binary-security "$MIRAOS_SECURITY_MIRROR" \
  --apt-options "--yes -o Acquire::Check-Valid-Until=false" \
  --firmware-binary true \
  --firmware-chroot true \
  --uefi-secure-boot auto \
  --image-name "MIRAOS-0.4.2" \
  --iso-application "MIRAOS OS Live" \
  --iso-publisher "MIRAOS Community Build" \
  --iso-volume "MIRAOS_04" \
  --bootappend-live "boot=live components noroot username=mira hostname=miraos locales=fr_FR.UTF-8,ar_DZ.UTF-8,en_US.UTF-8 keyboard-layouts=fr,ara,us keyboard-options=grp:alt_shift_toggle quiet loglevel=3"

echo "[4/6] Validating live-build configuration..."
lb config --validate

echo "[5/6] Building the bootable ISO (this downloads Debian packages)..."
lb build

ISO=""
for candidate in "$ROOT"/*.hybrid.iso "$ROOT"/live-image-amd64.iso; do
  if [[ -f "$candidate" ]]; then ISO="$candidate"; break; fi
done
if [[ -z "$ISO" ]]; then
  echo "ERROR: live-build completed but no ISO was found in $ROOT" >&2
  find "$ROOT" -maxdepth 2 -type f \( -name '*.iso' -o -name '*.hybrid.iso' \) -print >&2
  exit 1
fi

mkdir -p "$ROOT/dist"
DEST="$ROOT/dist/MIRAOS-0.4.2-amd64.iso"
if [[ "$ISO" != "$DEST" ]]; then cp --reflink=auto "$ISO" "$DEST"; fi

# Verify the image has an El Torito boot catalog and emit a reproducibility hash.
echo "[6/6] Verifying the ISO boot catalog..."
"$ROOT/scripts/verify-iso.sh" "$DEST"
printf '\nMIRAOS ISO created successfully:\n  %s\n' "$DEST"
printf 'Next: write this ISO to a USB drive with a disk-image writer, then boot a real PC from that USB.\n'

