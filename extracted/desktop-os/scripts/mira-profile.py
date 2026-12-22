#!/usr/bin/env python3
"""Detect hardware capacity and keep a per-user MIRAOS profile override."""
from __future__ import annotations

import argparse
import json
import os
import platform
import shutil
import subprocess
from pathlib import Path

MIB = 1024 * 1024
PROFILES = {"lite": "Lite", "balanced": "Balanced", "full": "Full"}


def profile_for_ram(ram_mb: int) -> str:
    if ram_mb < 4096:
        return "Lite"
    if ram_mb <= 8192:
        return "Balanced"
    return "Full"


def _read_meminfo_mb() -> int:
    try:
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) // 1024
    except (OSError, ValueError, IndexError):
        pass
    return 0


def _cgroup_memory_limit_mb() -> int | None:
    for path in (Path("/sys/fs/cgroup/memory.max"),
                 Path("/sys/fs/cgroup/memory/memory.limit_in_bytes")):
        try:
            value = path.read_text().strip()
            if value == "max":
                continue
            limit = int(value)
            if 0 < limit < (1 << 60):
                return limit // MIB
        except (OSError, ValueError):
            continue
    return None


def _cpu_set_count(value: str) -> int:
    cpus = set()
    for part in value.strip().split(","):
        if not part:
            continue
        if "-" in part:
            start, end = (int(item) for item in part.split("-", 1))
            cpus.update(range(start, end + 1))
        else:
            cpus.add(int(part))
    return len(cpus)


def _available_cpu_cores() -> int:
    count = os.cpu_count() or 1
    for path in (Path("/sys/fs/cgroup/cpuset.cpus.effective"),
                 Path("/sys/fs/cgroup/cpuset/cpuset.cpus")):
        try:
            allowed = _cpu_set_count(path.read_text())
            if allowed:
                count = min(count, allowed)
                break
        except (OSError, ValueError):
            continue
    try:
        quota, period = Path("/sys/fs/cgroup/cpu.max").read_text().split()[:2]
        if quota != "max":
            count = min(count, max(1, (int(quota) + int(period) - 1) // int(period)))
    except (OSError, ValueError, ZeroDivisionError):
        pass
    return max(1, count)


def _architecture() -> tuple[str, bool, bool]:
    architecture = platform.machine().lower()
    try:
        result = subprocess.run(["dpkg", "--print-architecture"], check=True,
                                capture_output=True, text=True, timeout=2)
        architecture = result.stdout.strip() or architecture
    except (OSError, subprocess.SubprocessError):
        pass
    i386_enabled = False
    try:
        result = subprocess.run(["dpkg", "--print-foreign-architectures"], check=True,
                                capture_output=True, text=True, timeout=2)
        i386_enabled = "i386" in result.stdout.split()
    except (OSError, subprocess.SubprocessError):
        pass
    supports_32bit = architecture in {"amd64", "x86_64", "i386", "i686", "arm64", "armhf", "armel"}
    return architecture, supports_32bit, i386_enabled


def detect_hardware(mock: dict | None = None) -> dict:
    mock = mock or {}
    physical_ram = _read_meminfo_mb()
    cgroup_ram = _cgroup_memory_limit_mb()
    if cgroup_ram is not None:
        physical_ram = min(physical_ram, cgroup_ram) if physical_ram else cgroup_ram
    try:
        disk_mb = shutil.disk_usage("/").free // MIB
    except OSError:
        disk_mb = 0
    architecture, supports_32bit, i386_enabled = _architecture()
    ram_mb = max(0, int(mock.get("ram_mb", physical_ram)))
    cpu_cores = max(1, int(mock.get("cpu_cores", _available_cpu_cores())))
    disk_free_mb = max(0, int(mock.get("disk_free_mb", disk_mb)))
    architecture = str(mock.get("architecture", architecture))
    supports_32bit = bool(mock.get("supports_32bit", supports_32bit))
    i386_enabled = bool(mock.get("i386_enabled", i386_enabled))
    return {
        "profile": profile_for_ram(ram_mb),
        "ram_mb": ram_mb,
        "cpu_cores": cpu_cores,
        "disk_free_mb": disk_free_mb,
        "architecture": architecture,
        "is_64bit": architecture in {"amd64", "x86_64", "aarch64", "arm64"},
        "supports_32bit": supports_32bit,
        "i386_enabled": i386_enabled,
    }


def config_path() -> Path:
    override = os.environ.get("MIRA_PROFILE_CONFIG")
    if override:
        return Path(override)
    root = Path(os.environ.get("XDG_CONFIG_HOME", Path.home() / ".config"))
    return root / "miraos" / "profile.conf"


def read_mode(path: Path | None = None) -> str:
    try:
        for line in (path or config_path()).read_text(encoding="utf-8").splitlines():
            key, separator, value = line.partition("=")
            if separator and key.strip() == "mode":
                mode = value.strip().lower()
                return mode if mode == "auto" or mode in PROFILES else "auto"
    except OSError:
        pass
    return "auto"


def set_mode(mode: str, path: Path | None = None) -> None:
    normalized = mode.lower()
    if normalized != "auto" and normalized not in PROFILES:
        raise ValueError("profile must be auto, lite, balanced, or full")
    target = path or config_path()
    target.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    target.write_text(f"mode={normalized}\n", encoding="utf-8")
    target.chmod(0o600)


def active_profile(hardware: dict, mode: str) -> tuple[str, str]:
    return (PROFILES[mode], "manual") if mode in PROFILES else (hardware["profile"], "auto")


def _mock_values(args: argparse.Namespace) -> dict:
    values = {}
    for name in ("ram_mb", "cpu_cores", "disk_free_mb", "architecture"):
        value = getattr(args, f"mock_{name}", None)
        if value is not None:
            values[name] = value
    if args.mock_supports_32bit is not None:
        values["supports_32bit"] = args.mock_supports_32bit == "true"
    if args.mock_i386_enabled is not None:
        values["i386_enabled"] = args.mock_i386_enabled == "true"
    return values


def _print_hardware(hardware: dict, mode: str, json_output: bool, machine: bool) -> None:
    profile, source = active_profile(hardware, mode)
    result = {**hardware, "profile": profile, "profile_mode": source}
    if json_output:
        print(json.dumps(result, sort_keys=True))
    elif machine:
        print(f"{profile}\t{source}\t{hardware['ram_mb']}\t{hardware['cpu_cores']}\t"
              f"{hardware['disk_free_mb']}\t{hardware['architecture']}\t"
              f"{'yes' if hardware['supports_32bit'] else 'no'}\t"
              f"{'yes' if hardware['i386_enabled'] else 'no'}")
    else:
        print(f"Profile: {profile} ({'automatic' if source == 'auto' else 'manual'})")
        print(f"RAM: {hardware['ram_mb']} MiB")
        print(f"CPU cores available: {hardware['cpu_cores']}")
        print(f"Free space on /: {hardware['disk_free_mb']} MiB")
        print(f"Architecture: {hardware['architecture']} ({'64-bit' if hardware['is_64bit'] else '32-bit'})")
        print(f"32-bit CPU capability: {'yes' if hardware['supports_32bit'] else 'no'}")
        print(f"Debian i386 multiarch: {'enabled' if hardware['i386_enabled'] else 'not enabled'}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    for name in ("detect", "profile"):
        sub = subparsers.add_parser(name)
        sub.add_argument("--json", action="store_true")
        sub.add_argument("--machine", action="store_true")
        sub.add_argument("--mock-ram-mb", type=int)
        sub.add_argument("--mock-cpu-cores", type=int)
        sub.add_argument("--mock-disk-free-mb", type=int)
        sub.add_argument("--mock-architecture")
        sub.add_argument("--mock-supports-32bit", choices=("true", "false"))
        sub.add_argument("--mock-i386-enabled", choices=("true", "false"))
    set_parser = subparsers.add_parser("set", help="Set the per-user profile override")
    set_parser.add_argument("mode", choices=("auto", "lite", "balanced", "full"))
    args = parser.parse_args()
    if args.command == "set":
        set_mode(args.mode)
        print(f"Profile mode set to {args.mode}.")
        return 0
    hardware = detect_hardware(_mock_values(args))
    mode = read_mode() if args.command == "profile" else "auto"
    _print_hardware(hardware, mode, args.json, args.machine)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())