#!/usr/bin/env bash
set -Eeuo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

BUILD="scripts/build-iso.sh"
LIVE_BUILD_CONFIG="config/live-build.conf"
PACKAGES="config/package-lists/miraos.list.chroot"
PACKAGE_PROFILES="config/package-profiles"
HOOK="config/hooks/normal/0100-miraos-user.hook.chroot"
WINE_HOOK="config/hooks/normal/0200-miraos-wine.hook.chroot"
LIVE_USER="config/includes.chroot/etc/live/config.conf.d/10-miraos-user-setup.conf"
LIGHTDM="config/includes.chroot/etc/lightdm/lightdm.conf.d/50-miraos.conf"
LIGHTDM_ORDER="config/includes.chroot/etc/systemd/system/lightdm.service.d/10-miraos-live-user.conf"
SESSION="config/includes.chroot/usr/share/xsessions/mirape.desktop"

# These are actual live-build option names. A typo here prevents the image build.
grep -q -- '--binary-image iso-hybrid' "$BUILD"
grep -q -- '--architecture "$MIRAOS_ARCHITECTURE"' "$BUILD"
grep -q -- '--image-name "MIRAOS-0.4.2"' "$BUILD"
grep -q -- '--bootloaders "syslinux,grub-efi"' "$BUILD"
grep -q -- '--mode debian' "$BUILD"
grep -q -- '--ignore-system-defaults' "$BUILD"
grep -q 'source "$ROOT/config/live-build.conf"' "$BUILD"
grep -q 'assets/mirape/translations.json config/includes.chroot/usr/share/miraos/mirape-translations.json' "$BUILD"
grep -q '^MIRAOS_DEBIAN_SNAPSHOT=[0-9]\{8\}T[0-9]\{6\}Z$' "$LIVE_BUILD_CONFIG"
grep -q '^MIRAOS_LIVE_BUILD_VERSION=1:20250814$' "$LIVE_BUILD_CONFIG"
grep -q '^MIRAOS_DISTRIBUTION=trixie$' "$LIVE_BUILD_CONFIG"
grep -q '^MIRAOS_ARCHITECTURE=amd64$' "$LIVE_BUILD_CONFIG"
grep -q '^MIRAOS_ARCHIVE_AREAS="main contrib non-free non-free-firmware"$' "$LIVE_BUILD_CONFIG"
grep -q -- '--mirror-bootstrap "$MIRAOS_DEBIAN_MIRROR"' "$BUILD"
grep -q -- '--mirror-chroot-security "$MIRAOS_SECURITY_MIRROR"' "$BUILD"
grep -q -- '--mirror-binary-security "$MIRAOS_SECURITY_MIRROR"' "$BUILD"
grep -q -- '--apt-options "--yes -o Acquire::Check-Valid-Until=false"' "$BUILD"
! grep -q -- '--binary-images\|--architectures\|--bootloader ' "$BUILD"
grep -q -- 'boot=live components noroot username=mira hostname=miraos' "$BUILD"
grep -q -- 'keyboard-layouts=fr,ara,us keyboard-options=grp:alt_shift_toggle' "$BUILD"
grep -q -- 'lb config --validate' "$BUILD"
grep -q 'scripts/verify-iso.sh' "$BUILD"
grep -q 'scripts/mira-profile.py config/includes.chroot/usr/local/bin/mira-profile' "$BUILD"
grep -q -- '--profile lite|balanced|full' "$BUILD"
grep -q 'miraos-profile.list.chroot' "$BUILD"
grep -q -- 'rm -f config/binary config/bootstrap config/chroot config/common config/source' "$BUILD"

# live-config creates the live user during boot, not in the immutable image.
grep -q '^user-setup$' "$PACKAGES"
grep -q '^LIVE_USER_DEFAULT_GROUPS="audio video input plugdev netdev"$' "$LIVE_USER"
! grep -q 'sudo' "$LIVE_USER"
! grep -Eq '^(wine|wine64|winetricks|fonts-wine|cabextract)$' "$PACKAGES"
grep -qx 'wine' "$PACKAGE_PROFILES/balanced.packages"
grep -q 'wine32:i386' "$WINE_HOOK"
grep -q 'dpkg --add-architecture i386' "$WINE_HOOK"
! grep -qx 'wine' "$PACKAGE_PROFILES/lite.packages"
grep -qx 'chromium' "$PACKAGE_PROFILES/full.packages"
for profile_file in lite balanced full; do
  [[ -f "$PACKAGE_PROFILES/$profile_file.packages" ]] || {
    echo "Missing package profile: $profile_file" >&2
    exit 1
  }
done
grep -q '^autologin-user=mira$' "$LIGHTDM"
grep -q '^user-session=mirape$' "$LIGHTDM"
grep -q '^After=live-config.service$' "$LIGHTDM_ORDER"
grep -q '^Exec=/usr/bin/mirape-session$' "$SESSION"
grep -q 'lxqt-policykit-agent' mirape/mirape-session-inner
! grep -Eq 'useradd|passwd --delete|usermod .*mira' "$HOOK"

# Every hand-off in the session chain must have a corresponding ISO install.
grep -q 'mirape/mirape-session config/includes.chroot/usr/bin/mirape-session' "$BUILD"
grep -q 'mirape/mirape-session-inner config/includes.chroot/usr/lib/miraos/mirape-session-inner' "$BUILD"
grep -q 'mirape/mirape-launcher config/includes.chroot/usr/bin/mirape-launcher' "$BUILD"
grep -q 'exec /usr/bin/python3 /usr/lib/miraos/mirape-shell.py' config/includes.chroot/usr/bin/mirape-shell
grep -q '/usr/bin/mirape-shell' mirape/mirape-session-inner

# Runtime packages required by the session and its display manager.
for package in live-boot live-config live-config-systemd user-setup lightdm openbox xorg \
               dbus-daemon dbus-x11 python3 python3-tk pcmanfm xterm network-manager \
               console-setup pipewire-pulse xdg-utils python3-arabic-reshaper python3-bidi \
               pkexec lxqt-policykit shared-mime-info desktop-file-utils; do
  grep -qx "$package" "$PACKAGES" || {
    echo "Missing required boot/session package: $package" >&2
    exit 1
  }
done

for file in "$HOOK" "$WINE_HOOK" "$LIVE_USER" "$LIGHTDM" "$LIGHTDM_ORDER" "$SESSION" \
            mirape/mirape-session mirape/mirape-session-inner mirape/mirape-launcher; do
  [[ -f "$file" ]] || { echo "Missing boot/session file: $file" >&2; exit 1; }
done

sh -n "$HOOK" "$WINE_HOOK" mirape/mirape-session mirape/mirape-session-inner mirape/mirape-launcher
bash -n scripts/mira-wine
python3 - <<'PY'
import configparser
from pathlib import Path
root = Path.cwd()
lightdm = configparser.ConfigParser()
lightdm.read(root / 'config/includes.chroot/etc/lightdm/lightdm.conf.d/50-miraos.conf')
assert lightdm.get('Seat:*', 'autologin-user') == 'mira'
assert lightdm.get('Seat:*', 'user-session') == 'mirape'
order = (root / 'config/includes.chroot/etc/systemd/system/lightdm.service.d/10-miraos-live-user.conf').read_text()
assert 'After=live-config.service' in order
session = configparser.ConfigParser(interpolation=None)
session.read(root / 'config/includes.chroot/usr/share/xsessions/mirape.desktop')
assert session.get('Desktop Entry', 'Exec') == '/usr/bin/mirape-session'
wine = configparser.ConfigParser(interpolation=None)
wine.read(root / 'config/includes.chroot/usr/share/applications/mira-wine.desktop')
assert wine.get('Desktop Entry', 'Exec') == '/usr/local/bin/mira-wine %f'
mimeapps = (root / 'config/includes.chroot/etc/skel/.config/mimeapps.list').read_text()
assert 'application/x-ms-dos-executable=mira-wine.desktop' in mimeapps
assert 'application/x-msdownload=mira-wine.desktop' in mimeapps
print('LightDM and Mirape session metadata: OK')
PY

echo 'Boot configuration checks passed: hybrid BIOS/UEFI settings, live user creation and ordering, LightDM, session chain and required packages.'
