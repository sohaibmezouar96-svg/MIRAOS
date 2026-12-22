#!/usr/bin/env bash
set -Eeuo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
command -v python3 >/dev/null 2>&1 || { echo 'python3 is required for Mirape checks.' >&2; exit 1; }
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
PYTHONPYCACHEPREFIX="$TMP/pycache" python3 -m py_compile mirape/mirape-shell.py
python3 - <<'PY'
import ast
import configparser
import json
import pathlib
import xml.etree.ElementTree as ET

root = pathlib.Path.cwd()
ast.parse((root / "mirape/mirape-shell.py").read_text(encoding="utf-8"))
ET.parse(root / "assets/mirape/rc.xml")
entry = configparser.ConfigParser(interpolation=None)
entry.read(root / "config/includes.chroot/usr/share/xsessions/mirape.desktop")
assert entry.get("Desktop Entry", "Name") == "Mirape"
assert entry.get("Desktop Entry", "Exec") == "/usr/bin/mirape-session"
lightdm = (root / "config/includes.chroot/etc/lightdm/lightdm.conf.d/50-miraos.conf").read_text()
assert "user-session=mirape" in lightdm
packages = [line.strip().split()[0] for line in (root / "config/package-lists/miraos.list.chroot").read_text().splitlines() if line.strip() and not line.lstrip().startswith("#")]
assert not any(name.startswith("xfce") for name in packages), "XFCE package found in live-build list"
required = [
    "config/includes.chroot/usr/bin/mirape-shell",
    "config/includes.chroot/usr/share/xsessions/mirape.desktop",
    "config/includes.chroot/usr/local/bin/mira-first-run",
    "assets/mirape/openbox-3/themerc",
]
for name in required:
    assert (root / name).is_file(), f"missing Mirape asset: {name}"
def unique_object(pairs):
  result = {}
  for key, value in pairs:
    assert key not in result, f"duplicate translation key: {key}"
    result[key] = value
  return result

catalog = json.loads(
  (root / "assets/mirape/translations.json").read_text(encoding="utf-8"),
  object_pairs_hook=unique_object,
)
for language, expected in {"en": "Settings", "fr": "Paramètres", "ar": "الإعدادات"}.items():
  assert catalog[language]["Settings"] == expected, f"missing {language} Settings translation"
build = (root / "scripts/build-iso.sh").read_text(encoding="utf-8")
assert "assets/mirape/translations.json config/includes.chroot/usr/share/miraos/mirape-translations.json" in build
for package in ["python3-arabic-reshaper", "python3-bidi"]:
  assert package in packages, f"missing Arabic text package: {package}"
for name in ["mirape-session", "mirape-session-inner", "mirape-launcher"]:
    path = root / "mirape" / name
    assert path.is_file() and path.stat().st_mode & 0o111, f"not executable: {path}"
print("Mirape validation passed: Python, Openbox XML/theme, LightDM session, package list and launcher assets.")
PY

if [[ "${MIRAPE_REQUIRE_OPENBOX:-0}" == "1" ]]; then
  command -v xvfb-run >/dev/null 2>&1 || { echo "xvfb-run is required for cloud Mirape integration tests." >&2; exit 1; }
  command -v openbox >/dev/null 2>&1 || { echo "Openbox is required for cloud Mirape integration tests." >&2; exit 1; }
fi

if command -v xvfb-run >/dev/null 2>&1; then
  xvfb-run -a python3 scripts/test-mirape-ui.py
else
  echo "SKIP: xvfb-run is unavailable; graphical smoke test not run."
fi
