#!/usr/bin/env bash
# Per-application distro compatibility using Distrobox + Podman.
set -Eeuo pipefail
usage(){ cat <<'HELP'
MIRA compatibility layer
  mira-compat create <debian|ubuntu|fedora|opensuse|arch> <app-id>
  mira-compat install <debian|ubuntu|fedora|opensuse|arch> <app-id> <local-package-file>
  mira-compat enter <app-id>
  mira-compat remove <app-id>
  mira-compat list

Each app ID gets a separate Distrobox container. Supported local package formats:
.deb (Debian/Ubuntu), .rpm (Fedora/openSUSE), .pkg.tar.* (Arch). This improves compatibility,
but cannot guarantee every package works on every hardware/architecture.
HELP
}
[[ $# -ge 1 ]] || { usage; exit 2; }
cmd=$1; shift
safe(){ [[ "$1" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{1,63}$ ]]; }
image_for(){ case "$1" in debian) printf '%s' debian:stable;; ubuntu) printf '%s' ubuntu:24.04;; fedora) printf '%s' fedora:latest;; opensuse) printf '%s' opensuse/tumbleweed:latest;; arch) printf '%s' archlinux:latest;; *) echo 'Supported bases: debian, ubuntu, fedora, opensuse, arch' >&2; return 2;; esac; }
need_distrobox(){ command -v distrobox >/dev/null || { echo 'Install distrobox and podman first.' >&2; exit 1; }; }
container_name(){ printf 'mira-%s' "${1//[^A-Za-z0-9_.-]/-}"; }
create_box(){
  local distro=$1 app=$2 image app_home
  need_distrobox
  image=$(image_for "$distro")
  app_home="$HOME/.local/share/miraos/containers/$app/home"
  mkdir -p "$app_home/.cache"
  # Dedicated home and a read-only package staging mount per app. Distrobox is a compatibility layer, not a security sandbox.
  distrobox create --name "$(container_name "$app")" --image "$image" --home "$app_home" --volume "$app_home/.cache:/mira-packages:ro" --yes
}
case "$cmd" in
 create)
   [[ $# -eq 2 ]] || { usage; exit 2; }; distro=$1; app=$2; safe "$app" || { echo 'Invalid app id' >&2; exit 2; }
   create_box "$distro" "$app"; echo "Created container $(container_name "$app")" ;;
 install)
   [[ $# -eq 3 ]] || { usage; exit 2; }; distro=$1; app=$2; file=$3; safe "$app" || { echo 'Invalid app id' >&2; exit 2; }; [[ -f "$file" ]] || { echo "Package file not found: $file" >&2; exit 2; }
   case "$distro:$file" in debian:*.deb|ubuntu:*.deb) installer=deb;; fedora:*.rpm) installer=rpm;; opensuse:*.rpm) installer=opensuse;; arch:*.pkg.tar.*) installer=arch;; *) echo 'Package extension does not match selected distro.' >&2; exit 2;; esac
   name=$(container_name "$app"); need_distrobox
   if ! distrobox list | grep -Fq "$name"; then create_box "$distro" "$app"; fi
   dest_dir="$HOME/.local/share/miraos/containers/$app/home/.cache"; mkdir -p "$dest_dir"; dest="$dest_dir/$(basename "$file")"; cp -- "$file" "$dest"; container_dest="/mira-packages/$(basename "$file")"
   case "$installer" in
     deb) distrobox enter --name "$name" -- sudo apt-get update; distrobox enter --name "$name" -- sudo apt-get install -y "$container_dest" ;;
     opensuse) distrobox enter --name "$name" -- sudo zypper --non-interactive install "$container_dest" ;;
     rpm) distrobox enter --name "$name" -- sudo dnf install -y "$container_dest" ;;
     arch) distrobox enter --name "$name" -- sudo pacman -U --noconfirm "$container_dest" ;;
   esac
   echo "Installed inside isolated container $name. Start its shell with: mira-compat enter $app" ;;
 enter)
   [[ $# -eq 1 ]] || { usage; exit 2; }; app=$1; safe "$app" || exit 2; need_distrobox; exec distrobox enter --name "$(container_name "$app")" ;;
 remove)
   [[ $# -eq 1 ]] || { usage; exit 2; }; app=$1; safe "$app" || exit 2; need_distrobox; distrobox rm --name "$(container_name "$app")" --force; echo "Container removed. App data remains under ~/.local/share/miraos/containers/$app; delete it manually only if you no longer need it." ;;
 list) need_distrobox; exec distrobox list ;;
 *) usage; exit 2;;
esac
