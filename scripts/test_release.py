"""Exercise release refusal before an archive can replace a previous build."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "viewkit fixture"
        self.script = self.root / "scripts/release.pl"
        self.script.parent.mkdir(parents=True)
        shutil.copyfile(Path(__file__).with_name("release.pl"), self.script)
        (self.root / "lib").mkdir()
        for name in ("license", "readme.md"):
            (self.root / name).write_text(name)
        self.binary = self.root / "target/release/libviewkit.so"
        self.binary.parent.mkdir(parents=True)
        self.binary.write_bytes(b"old output")

    def refuse(self, cargo_body, reason):
        cargo = self.script.parent / "cargo"
        cargo.write_text("#!/bin/sh\n" + cargo_body + "\n")
        cargo.chmod(0o700)
        result = subprocess.run(
            ["perl", self.script, "--sdk-version", "fixture", "--arch", "x86_64"],
            cwd=self.root.parent,
            env=dict(os.environ, PATH=str(cargo.parent) + os.pathsep + os.environ["PATH"]),
            capture_output=True, text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(reason, result.stderr)
        self.assertFalse(list(self.binary.parent.glob("*.tar.zst")))
        self.assertFalse((self.binary.parent / "SHA256SUMS").exists())

    def test_signalled_cargo_cannot_package_an_old_library(self):
        self.refuse("kill -TERM $$", "terminated by signal")

    def test_source_path_spanning_read_boundary_is_rejected(self):
        self.binary.write_bytes(b"x" * (1024 * 1024 - 5) + os.fsencode(self.root) + b"/src/lib.rs")
        self.refuse("test -f target/release/libviewkit.so", "build path in staged file libviewkit.so")


if __name__ == "__main__":
    unittest.main()
