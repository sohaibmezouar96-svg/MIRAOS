#!/usr/bin/env python3
"""Headless Tk/Openbox smoke test for the Mirape shell."""
from __future__ import annotations

import importlib.util
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
MODULE_PATH = ROOT / "mirape" / "mirape-shell.py"
TEMP = tempfile.TemporaryDirectory(prefix="mirape-smoke-")
temp_path = pathlib.Path(TEMP.name)

# Stage the exact theme path used inside the ISO, without changing the host.
theme_dir = temp_path / "themes" / "Mirape" / "openbox-3"
theme_dir.mkdir(parents=True)
shutil.copy2(ROOT / "assets/mirape/openbox-3/themerc", theme_dir / "themerc")
os.environ["XDG_DATA_HOME"] = str(temp_path)
os.environ["XDG_CONFIG_HOME"] = str(temp_path / "config")
applications = temp_path / "applications"
applications.mkdir(parents=True)
(applications / "org.example.mirape-smoke.desktop").write_text(
    "[Desktop Entry]\n"
    "Type=Application\n"
    "Name=Example application\n"
    "Name[fr]=Application exemple\n"
    "Name[ar]=تطبيق تجريبي\n"
    "GenericName=Smoke test\n"
    "GenericName[fr]=Test rapide\n"
    "GenericName[ar]=اختبار سريع\n"
    "Exec=/usr/bin/true\n",
    encoding="utf-8",
)

wm: subprocess.Popen[str] | None = None
wm_log = ""
if shutil.which("openbox"):
    wm = subprocess.Popen(
        ["openbox", "--config-file", str(ROOT / "assets/mirape/rc.xml"), "--sm-disable"],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    time.sleep(0.7)
    if wm.poll() is not None:
        output = wm.stdout.read() if wm.stdout else ""
        raise SystemExit(f"Openbox exited during startup:\n{output}")

spec = importlib.util.spec_from_file_location("mirape_shell", MODULE_PATH)
if spec is None or spec.loader is None:
    raise SystemExit("Could not load Mirape shell module")
module = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = module
spec.loader.exec_module(module)

shell = module.MirapeShell()
try:
    shell.root.update()
    assert shell.canvas.winfo_exists()
    assert shell.panel.winfo_exists()

    # Every pinned card has exactly five tagged canvas items. This catches a
    # regression where a broad tail slice accidentally tagged the prior card.
    for app in module.APPS:
        tagged = shell.canvas.find_withtag(f"app:{app['id']}")
        assert len(tagged) == 5, (app["id"], tagged)

    discovered = shell._discover_desktop_apps()
    assert isinstance(discovered, list)
    assert all(app.get("id") and app.get("name") and app.get("cmd") for app in discovered)
    for language, expected_name, expected_subtitle in [
        ("en", "Example application", "Smoke test"),
        ("fr", "Application exemple", "Test rapide"),
        ("ar", "تطبيق تجريبي", "اختبار سريع"),
    ]:
        shell._apply_language(language)
        entry = next(app for app in shell._discover_desktop_apps()
                     if app["id"] == "desktop:org.example.mirape-smoke.desktop")
        assert entry["name"] == expected_name
        assert entry["subtitle"] == expected_subtitle
    shell._apply_language("en")
    assert shell._text("Settings") == "Settings"
    shell._apply_language("fr")
    assert shell._text("Settings") == "Paramètres"
    shell._apply_language("ar")
    assert shell.rtl and shell._text("Settings") == "الإعدادات"
    shell._apply_language("en")
    exec_calls = []
    original_execvpe = module.os.execvpe
    module.os.execvpe = lambda executable, arguments, environment: exec_calls.append(
        (executable, arguments, environment)
    )
    shell._set_language("fr")
    module.os.execvpe = original_execvpe
    assert shell.language_path.read_text(encoding="utf-8").strip() == "fr"
    assert shell._load_language() == "fr"
    assert exec_calls[0][2]["LANG"] == "fr_FR.UTF-8"
    assert exec_calls[0][2]["LANGUAGE"] == "fr_FR:fr"

    shell.open_launcher()
    shell.root.update()
    assert shell.launcher is not None and shell.launcher.winfo_exists()

    shell.open_settings()
    shell.root.update()
    assert shell.settings is not None and shell.settings.winfo_exists()
    shell._set_accent("#78a8ff")
    assert shell.accent_path.read_text(encoding="utf-8").strip() == "#78a8ff"
    assert shell._load_accent() == "#78a8ff"

    shell.open_power_menu()
    shell.root.update()

    shell.close_popups()
    shell.root.update()
    assert shell.launcher is None and shell.settings is None

    shell.root.after(30, shell.root.quit)
    shell.run()
finally:
    try:
        shell.root.destroy()
    except Exception:
        pass
    if wm is not None:
        wm.terminate()
        try:
            wm_log = wm.communicate(timeout=2)[0] or ""
        except subprocess.TimeoutExpired:
            wm.kill()
            wm_log = wm.communicate()[0] or ""
        if "Unable to load the theme 'Mirape'" in wm_log:
            raise SystemExit(f"Openbox could not load the Mirape theme:\n{wm_log}")
    TEMP.cleanup()

print(f"Mirape UI smoke test passed; discovered {len(discovered)} desktop launchers.")
if wm is None:
    print("Openbox is not installed on the test host; window-manager integration was skipped.")
