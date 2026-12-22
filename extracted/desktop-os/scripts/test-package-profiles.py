#!/usr/bin/env python3
from __future__ import annotations

from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
base = {
    line.strip() for line in (ROOT / "config/package-lists/miraos.list.chroot").read_text().splitlines()
    if line.strip() and not line.lstrip().startswith("#")
}
profiles = {
    name: {
        line.strip() for line in (ROOT / f"config/package-profiles/{name}.packages").read_text().splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    }
    for name in ("lite", "balanced", "full")
}
wine = {"wine", "wine64", "winetricks", "fonts-wine", "cabextract"}
assert not (base & wine), "Wine packages must remain optional"
assert not (profiles["lite"] & wine), "Lite must not include Wine"
assert wine <= profiles["balanced"], "Balanced must include standard Wine"
assert wine <= profiles["full"], "Full must include Wine"
assert profiles["balanced"] <= profiles["full"], "Full should include the Balanced bundle"
assert "chromium" in profiles["full"] and "gimp" in profiles["full"]
assert "zram-tools" in profiles["lite"]
build = (ROOT / "scripts/build-iso.sh").read_text()
assert "config/package-profiles/$PROFILE.packages" in build
assert "miraos-profile.list.chroot" in build
print("Package profiles passed: base is common; Lite/Balanced/Full bundles are consistent.")