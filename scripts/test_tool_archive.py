"""Bounded synthetic correctness fixtures; no external archive or executable is run."""
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("archive_verifier", Path(__file__).with_name("verify-tool-archive.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class ArchiveContract(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="sov-archive-unit-")
        self.root = Path(self.temporary.name)
        self.addCleanup(self.temporary.cleanup)
        self.archive = self.root / "fixture.tar.gz"
        with tarfile.open(self.archive, "w:gz") as bundle:
            payload = b"synthetic executable bytes; never executed\n"
            info = tarfile.TarInfo("fixture-tool")
            info.size = len(payload)
            bundle.addfile(info, io.BytesIO(payload))
        self.policy = self.root / "policy.json"
        self.expected = hashlib.sha256(self.archive.read_bytes()).hexdigest()
        self.set_policy(self.expected)

    def set_policy(self, digest, member="fixture-tool"):
        self.policy.write_text(json.dumps({"tools": [{"id": "fixture", "sha256": digest, "binary_member": member}]}))

    def run_verifier(self):
        return module.verify_and_extract(self.policy, "fixture", self.archive, self.root / "tool")

    def test_matching_archive_extracts_only_selected_member(self):
        result = self.run_verifier()
        self.assertEqual(result["archive_sha256"], self.expected)
        self.assertEqual(result["binary_sha256"], hashlib.sha256((self.root / "tool").read_bytes()).hexdigest())

    def test_wrong_digest_cannot_write_destination(self):
        self.set_policy("0" * 64)
        with self.assertRaisesRegex(ValueError, "mismatch"):
            self.run_verifier()
        self.assertFalse((self.root / "tool").exists())

    def test_unresolved_digest_cannot_write_destination(self):
        self.set_policy(None)
        with self.assertRaisesRegex(ValueError, "unresolved"):
            self.run_verifier()
        self.assertFalse((self.root / "tool").exists())

    def test_missing_expected_member_cannot_write_destination(self):
        self.set_policy(self.expected, "absent")
        with self.assertRaisesRegex(ValueError, "unique executable"):
            self.run_verifier()
        self.assertFalse((self.root / "tool").exists())

    def test_existing_destination_is_preserved(self):
        (self.root / "tool").write_bytes(b"preserve")
        with self.assertRaises(FileExistsError):
            self.run_verifier()
        self.assertEqual((self.root / "tool").read_bytes(), b"preserve")


if __name__ == "__main__":
    unittest.main(verbosity=2)
