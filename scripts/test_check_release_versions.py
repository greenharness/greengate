#!/usr/bin/env python3
"""check-release-versions.py passes agreeing files and fails drifted ones.

Run: python3 -I scripts/test_check_release_versions.py (CI's `rust` job and
`make lint` do). Standard library only; Python 3.11 or later.
"""

import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
SCRIPT = HERE / "check-release-versions.py"


class CheckReleaseVersions(unittest.TestCase):
    def setUp(self) -> None:
        self.dir = pathlib.Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)

    def tree(self, cargo: str, manifest: str) -> None:
        (self.dir / "Cargo.toml").write_text(f'[workspace.package]\nversion = "{cargo}"\n')
        (self.dir / "greenharness.toml").write_text(f'[extension]\nversion = "{manifest}"\n')

    def run_check(self, root: pathlib.Path) -> subprocess.CompletedProcess:
        return subprocess.run(
            [sys.executable, "-I", str(SCRIPT), str(root)], capture_output=True, text=True
        )

    def test_agreeing_files_pass(self) -> None:
        self.tree("6.20.0", "6.20.0")
        result = self.run_check(self.dir)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_drifted_files_fail_naming_both(self) -> None:
        self.tree("6.3.0", "6.2.0")
        result = self.run_check(self.dir)
        self.assertEqual(result.returncode, 1)
        self.assertIn("6.3.0", result.stderr)
        self.assertIn("6.2.0", result.stderr)

    def test_missing_key_fails(self) -> None:
        self.tree("6.3.0", "6.3.0")
        (self.dir / "greenharness.toml").write_text("[extension]\n")
        self.assertEqual(self.run_check(self.dir).returncode, 1)

    def test_missing_file_fails(self) -> None:
        self.assertEqual(self.run_check(self.dir).returncode, 1)

    def test_this_repository_agrees(self) -> None:
        result = self.run_check(HERE.parent)
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
