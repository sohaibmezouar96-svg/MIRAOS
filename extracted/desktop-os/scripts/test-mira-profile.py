#!/usr/bin/env python3
from __future__ import annotations

import importlib.util
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("mira-profile.py")
SPEC = importlib.util.spec_from_file_location("mira_profile", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
mira_profile = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(mira_profile)


class HardwareProfileTests(unittest.TestCase):
    def test_ram_thresholds(self):
        self.assertEqual(mira_profile.profile_for_ram(1024), "Lite")
        self.assertEqual(mira_profile.profile_for_ram(4095), "Lite")
        self.assertEqual(mira_profile.profile_for_ram(4096), "Balanced")
        self.assertEqual(mira_profile.profile_for_ram(8192), "Balanced")
        self.assertEqual(mira_profile.profile_for_ram(8193), "Full")

    def test_detector_accepts_mock_machine_values(self):
        profile = mira_profile.detect_hardware({
            "ram_mb": 3072,
            "cpu_cores": 2,
            "disk_free_mb": 12000,
            "architecture": "amd64",
            "supports_32bit": True,
            "i386_enabled": False,
        })
        self.assertEqual(profile["profile"], "Lite")
        self.assertEqual(profile["cpu_cores"], 2)
        self.assertEqual(profile["disk_free_mb"], 12000)
        self.assertTrue(profile["is_64bit"])
        self.assertTrue(profile["supports_32bit"])
        self.assertFalse(profile["i386_enabled"])

    def test_mocked_machine_profiles_cover_all_classes(self):
        cases = [(2048, "Lite"), (6144, "Balanced"), (16384, "Full")]
        for ram_mb, expected in cases:
            with self.subTest(ram_mb=ram_mb):
                result = mira_profile.detect_hardware({
                    "ram_mb": ram_mb,
                    "cpu_cores": 4,
                    "disk_free_mb": 50000,
                    "architecture": "amd64",
                    "supports_32bit": True,
                })
                self.assertEqual(result["profile"], expected)

    def test_manual_profile_override_is_user_scoped(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "profile.conf"
            mira_profile.set_mode("full", path)
            self.assertEqual(mira_profile.read_mode(path), "full")
            self.assertEqual(mira_profile.active_profile({"profile": "Lite"}, "full"), ("Full", "manual"))
            mira_profile.set_mode("auto", path)
            self.assertEqual(mira_profile.active_profile({"profile": "Lite"}, "auto"), ("Lite", "auto"))


if __name__ == "__main__":
    unittest.main()