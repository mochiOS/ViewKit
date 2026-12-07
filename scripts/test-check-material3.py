"""Verify that the Material 3 gate requires evidence from the reviewed image."""
import base64
import hashlib
import json
from pathlib import Path
import runpy
import tempfile
import unittest


VERIFY_LAB = runpy.run_path(str(Path(__file__).with_name("check-material3.py")))["verify_lab"]
RULE = {"lab_profile": "light-material", "checkpoints": ["desktop"]}
WORKSPACE = "a" * 40
IMAGE = "b" * 64


class ReviewedImageTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.evidence = Path(temporary.name)
        directory = self.evidence / RULE["lab_profile"]
        directory.mkdir()
        capture = base64.b64decode(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jJ1sAAAAASUVORK5CYII="
        )
        (directory / "desktop.png").write_bytes(capture)
        self.result = directory / "lab-result.json"
        self.report = {
            "workspaceCommit": WORKSPACE, "imageSha256": IMAGE,
            "appearance": RULE["lab_profile"], "passed": True, "failures": [],
            "checkpoints": [{"name": "desktop", "captureSha256": hashlib.sha256(capture).hexdigest()}],
        }

    def verify(self):
        self.result.write_text(json.dumps(self.report), encoding="utf-8")
        return VERIFY_LAB(RULE, self.evidence, WORKSPACE, IMAGE)

    def test_reviewed_image_matches(self):
        self.assertEqual(self.verify()[0], "passed")

    def test_trial_cannot_prove_the_original_image_passed(self):
        self.report["trialSources"] = {"baseImageSha256": IMAGE, "scope": "diagnostic"}
        self.assertEqual(self.verify(), ("failed", "The Product Lab report uses a modified trial image."))


if __name__ == "__main__":
    unittest.main()
