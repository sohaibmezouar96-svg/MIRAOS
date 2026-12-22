#!/usr/bin/env bash
set -u
printf 'MIRAOS hardware report\n======================\n'
printf 'Kernel: '; uname -srmo
printf 'CPU: '; awk -F: '/model name/{gsub(/^ +/,"",$2); print $2; exit}' /proc/cpuinfo 2>/dev/null || true
printf 'Memory: '; awk '/MemTotal/{printf "%.1f GiB\n", $2/1048576}' /proc/meminfo 2>/dev/null || true
printf '\nGraphics devices:\n'
if [[ -d /dev/dri ]]; then ls -l /dev/dri; else echo 'No DRM device nodes'; fi
printf '\nDisplay server:\n'
printf 'DISPLAY=%s WAYLAND_DISPLAY=%s\n' "${DISPLAY:-unset}" "${WAYLAND_DISPLAY:-unset}"
if command -v xrandr >/dev/null 2>&1 && [[ -n "${DISPLAY:-}" ]]; then xrandr --query 2>/dev/null | sed -n '1,16p'; fi
printf '\nInput devices:\n'
if compgen -G '/dev/input/event*' >/dev/null; then ls -l /dev/input/event*; else echo 'No /dev/input/event* devices'; fi
printf '\nNetwork:\n'
if command -v nmcli >/dev/null 2>&1; then nmcli -t -f DEVICE,TYPE,STATE device status; else echo 'NetworkManager CLI unavailable'; fi
printf '\nAudio:\n'
if command -v wpctl >/dev/null 2>&1; then wpctl status 2>/dev/null | sed -n '1,24p'; elif command -v pactl >/dev/null 2>&1; then pactl info 2>/dev/null | sed -n '1,12p'; else echo 'No PipeWire/PulseAudio CLI'; fi
printf '\nKernel graphics/input messages:\n'
dmesg 2>/dev/null | grep -Ei 'drm|i915|framebuffer|input:' | tail -n 18 || true
if command -v mira-profile >/dev/null 2>&1; then
	printf '\nSelected MIRAOS profile:\n'
	mira-profile profile
fi
printf '\nReport complete. This command does not modify disks or boot settings.\n'
