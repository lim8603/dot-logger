#!/usr/bin/env python3
"""Self-test of check-remote-protocol.py (REV-095 RV-381).

Each case copies the schema and both Rust copies into a temporary tree,
changes one thing, and expects the check to fail; the unchanged copy must
pass. The cases are the drift a field-by-field comparison used to miss.
"""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
CHECK = ROOT / 'scripts/check-remote-protocol.py'
PROTO = 'proto/logger.proto'
SERVER = 'crates/dot-logger/src/adapters/remote/wire.rs'
CLIENT = 'crates/dot-logger-client/src/wire.rs'


def run(changes):
    """Check a copied tree after `changes` ({path: [(old, new)]})."""
    with tempfile.TemporaryDirectory() as directory:
        tree = Path(directory)
        for path in (PROTO, SERVER, CLIENT):
            (tree / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / path, tree / path)
        for path, edits in changes.items():
            text = (tree / path).read_text(encoding="utf-8")
            for old, new in edits:
                assert text.count(old) == 1, (path, old)
                text = text.replace(old, new)
            (tree / path).write_text(text, encoding="utf-8")
        return subprocess.run([sys.executable, str(CHECK), '--root', str(tree)],
                              capture_output=True, text=True, encoding="utf-8")


class ProtocolCheck(unittest.TestCase):
    def assert_fails(self, changes, why):
        result = run(changes)
        self.assertNotEqual(result.returncode, 0, why)
        self.assertIn('AssertionError', result.stderr, why)

    def test_unchanged_copies_pass(self):
        result = run({})
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_both_rust_copies_moving_a_code_together_fail(self):
        edit = [('pub(crate) const KIND_MARKER: u32 = 3;', 'pub(crate) const KIND_MARKER: u32 = 9;')]
        self.assert_fails({SERVER: edit, CLIENT: edit}, 'the schema says 3')

    def test_one_rust_copy_moving_a_code_fails(self):
        edit = [('pub(crate) const END_LEASE: u32 = 4;', 'pub(crate) const END_LEASE: u32 = 5;')]
        self.assert_fails({CLIENT: edit}, 'the copies differ')

    def test_the_schema_moving_a_code_fails(self):
        edit = [('// wire-code KIND_END = 5', '// wire-code KIND_END = 6')]
        self.assert_fails({PROTO: edit}, 'the Rust copies say 5')

    def test_a_code_missing_from_the_schema_fails(self):
        edit = [('  // wire-code END_LIMIT = 3\n', '')]
        self.assert_fails({PROTO: edit}, 'the Rust copies list END_LIMIT')

    def test_the_schema_naming_another_nested_type_fails(self):
        edit = [('  EpochMarker marker = 17;', '  StreamEnd marker = 17;')]
        self.assert_fails({PROTO: edit}, 'field 17 is an EpochMarker in Rust')

    def test_one_rust_copy_naming_another_nested_type_fails(self):
        edit = [('pub marker: Option<EpochMarker>,', 'pub marker: Option<StreamEnd>,')]
        self.assert_fails({CLIENT: edit}, 'field 17 is an EpochMarker in the schema')


if __name__ == '__main__':
    unittest.main()
