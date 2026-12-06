#!/usr/bin/env python3
"""Run the repository's Material 3 Expressive conformance checks."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]
TEST_RESULT = re.compile(r"^test ([^ ]+) \.\.\. (ok|FAILED|ignored)(?:,.*)?$", re.MULTILINE)
PNG_HEADER = b"\x89PNG\r\n\x1a\n"


def git(*arguments):
    return subprocess.check_output(["git", *arguments], cwd=ROOT, text=True).strip()


def run_tests(offline):
    command = ["cargo", "test", "--lib", "--locked"]
    if offline:
        command.append("--offline")
    command.extend(["--", "--test-threads=1"])
    result = subprocess.run(
        command, cwd=ROOT, env=dict(os.environ, CARGO_TERM_COLOR="never"),
        text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=False,
    )
    sys.stderr.write(result.stdout)
    return dict(TEST_RESULT.findall(result.stdout)), result.returncode == 0


def image_digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def window_accessibility_failure(report, minimum_contrast):
    contrast = report["restingButtonContrast"]
    controls = ["picker", "title-buttons", "segmented-buttons"]
    if contrast["controls"] != controls:
        return "The required control boundaries were not measured."
    before, after = contrast["before"], contrast["after"]
    if len(before) != len(controls) or len(after) != len(controls):
        return "The control boundary measurements are incomplete."
    for control, baseline, enabled in zip(controls, before, after):
        if (type(baseline) not in (int, float) or type(enabled) not in (int, float)
                or not 1 <= baseline <= 21 or not minimum_contrast <= enabled <= 21):
            return f"The {control} boundary did not meet the required contrast."
    dimensions = report["accessibilityWindowControls"]
    standard, enlarged = (dimensions[key] for key in ("standardCaptionPixels", "enlargedCaptionPixels"))
    if type(standard) is not int or type(enlarged) is not int or not 0 < standard < enlarged:
        return "The window caption did not expand when larger controls were enabled."
    settings = report["guestAccessibilitySettings"]
    if not isinstance(settings, list) or not all(
        value in settings for value in ("prominent_window_controls=true", "show_button_boundaries=true")
    ):
        return "The image did not persist both accessibility settings."
    return None


def verify_lab(rule, evidence, revision, digest):
    if evidence is None:
        return "unverified", "No image and Product Lab evidence were supplied."
    directory = evidence / rule.get("lab_directory", rule["lab_profile"])
    try:
        report = json.loads((directory / "lab-result.json").read_text(encoding="utf-8"))
        if report["imageSha256"] != digest or report["workspaceCommit"] != revision:
            return "failed", "The Product Lab report identifies a different image or workspace revision."
        if report["appearance"] != rule["lab_profile"]:
            return "failed", "The Product Lab report identifies a different appearance."
        if "boot_appearance" in rule and report["bootAppearance"] != rule["boot_appearance"]:
            return "failed", "The guest did not boot in the required appearance."
        if rule.get("require_kvm"):
            kvm = report["kvm"]
            if kvm["present"] is not True or kvm["enabled"] is not True:
                return "failed", "The guest did not run with verified KVM acceleration."
        if report["passed"] is not True or report["failures"] != []:
            return "failed", "Product Lab reported a failing scenario."
        if rule.get("files_keyboard_launch"):
            if "trialSources" in report:
                return "failed", "The Files keyboard rule requires the reviewed full image."
            keyboard = report["keyboardLibrary"]
            if (
                keyboard.get("filteredFor") != "org.mochios.files"
                or keyboard.get("tabFocusVisible") is not True
                or keyboard.get("activatedBy") != "Space"
                or keyboard.get("filesWindowVisible") is not True
            ):
                return "failed", "The file query, keyboard focus, or Space activation was not verified."
            if (
                report["configuredSettingsLanguage"] != rule["guest_settings_language"]
                or "font_size=24" not in report["guestAccessibilitySettings"]
            ):
                return "failed", "The Files keyboard trial did not use the required language and enlarged text."
        if "min_button_boundary_contrast" in rule:
            failure = window_accessibility_failure(report, rule["min_button_boundary_contrast"])
            if failure is not None:
                return "failed", failure
        if "resize_drag_pixels" in rule:
            resize = report["settingsResize"]
            start, handle, finish = (resize[key] for key in ("previousRight", "handleX", "right"))
            requested = resize["requestedDelta"]
            expected = rule["resize_drag_pixels"]
            if (any(type(value) is not int for value in (start, handle, finish, requested))
                    or requested != expected or not 0 < finish < handle < start
                    or start - handle > 4 or abs(start - finish - expected) > 5):
                return "failed", "The captured resize does not match the requested window edge drag."
        observed = {}
        for checkpoint in report["checkpoints"]:
            name = checkpoint["name"]
            if name in observed:
                return "failed", f"Duplicate Product Lab checkpoint: {name}."
            observed[name] = checkpoint["captureSha256"]
        for point in rule["checkpoints"]:
            if point not in observed:
                return "unverified", f"Missing Product Lab checkpoint: {point}."
            with (directory / (point + ".png")).open("rb") as capture:
                if capture.read(len(PNG_HEADER)) != PNG_HEADER:
                    return "failed", f"Invalid Product Lab screenshot: {point}."
                capture.seek(0)
                if hashlib.file_digest(capture, "sha256").hexdigest() != observed[point]:
                    return "failed", f"Product Lab screenshot digest differs: {point}."
    except (OSError, KeyError, TypeError, ValueError) as error:
        return "unverified", f"Incomplete Product Lab evidence: {error}"
    return "passed", "The specified checkpoints and screenshots match the reviewed image."


def evaluate(rule, tests, lab, workspace, digest):
    if "cargo_tests" in rule:
        missing = [name for name in rule["cargo_tests"] if tests.get(name) != "ok"]
        if any(tests.get(name) == "FAILED" for name in missing):
            return "failed", ", ".join(missing)
        if missing:
            return "unverified", ", ".join(missing)
        return "passed", None
    if "lab_profile" in rule:
        return verify_lab(rule, lab, workspace, digest)
    return "unverified", rule["missing"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--image", type=Path)
    parser.add_argument("--lab", type=Path)
    parser.add_argument("--candidate", type=Path, help="the immutable workspace revision manifest")
    parser.add_argument("--report", type=Path)
    arguments = parser.parse_args()
    lab_arguments = (arguments.image, arguments.lab, arguments.candidate)
    if any(lab_arguments) and not all(lab_arguments):
        parser.error("--image, --lab and --candidate must be supplied together")

    spec = tomllib.loads((ROOT / "docs/material3-conformance.toml").read_text(encoding="utf-8"))
    revision = git("rev-parse", "HEAD")
    clean = not git("status", "--porcelain")
    tests, suite_passed = run_tests(arguments.offline)
    digest = workspace = None
    if arguments.image is not None:
        candidate = json.loads(arguments.candidate.read_text(encoding="utf-8"))
        if candidate.get("libraries/viewkit") != revision or not clean:
            parser.error("the candidate must match this clean ViewKit checkout")
        workspace = candidate["workspace"]
        digest = image_digest(arguments.image)
    checks = []
    for rule in spec["rule"]:
        status, detail = evaluate(rule, tests, arguments.lab, workspace, digest)
        checks.append({
            "id": rule["id"], "title": rule["title"], "reference": rule["reference"],
            "status": status, "detail": detail,
        })
    passed = clean and suite_passed and bool(checks) and all(item["status"] == "passed" for item in checks)
    report = {
        "version": spec["version"], "profile": spec["profile"], "viewKitCommit": revision,
        "workspaceCommit": workspace, "imageSha256": digest, "checkoutClean": clean,
        "unitTestsPassed": suite_passed, "passed": passed, "checks": checks,
    }
    encoded = json.dumps(report, indent=2) + "\n"
    if arguments.report:
        arguments.report.write_text(encoded, encoding="utf-8")
    sys.stdout.write(encoded)
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
