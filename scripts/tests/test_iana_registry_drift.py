import csv
import hashlib
import json
import sys
import tempfile
import unittest
from unittest.mock import patch
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from iana_registry_drift import compare, load_registry, load_registry_snapshot, verify_snapshot_manifest, write_snapshot_manifest


HEADER = "Address Block,Name,Destination,Globally Reachable,Forwardable,Reserved-by-Protocol\n"


class RegistryDriftTests(unittest.TestCase):
    def write_csv(self, directory: str, name: str, rows: str, header: str = HEADER) -> Path:
        path = Path(directory) / name
        path.write_text(header + rows, encoding="utf-8")
        return path

    def test_reports_added_removed_and_changed_prefixes(self):
        with tempfile.TemporaryDirectory() as directory:
            baseline = self.write_csv(directory, "old.csv",
                "192.0.0.0/24,Protocol Assignments,False,False,False,False\n"
                "2001:db8::/32,Documentation,False,False,False,False\n")
            current = self.write_csv(directory, "new.csv",
                "192.0.0.0/24,Protocol Assignments,True,True,True,False\n"
                "2001:db8:1::/48,New Allocation,True,False,False,False\n")
            report = compare(load_registry(baseline), load_registry(current))
            self.assertEqual([item["prefix"] for item in report["added"]], ["2001:db8:1::/48"])
            self.assertEqual([item["prefix"] for item in report["removed"]], ["2001:db8::/32"])
            self.assertEqual([item["prefix"] for item in report["changed"]], ["192.0.0.0/24"])

    def test_rejects_duplicate_prefixes(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "duplicate.csv",
                "192.0.0.0/24,A,False,False,False,False\n"
                "192.0.0.0/24,B,False,False,False,False\n")
            with self.assertRaisesRegex(ValueError, "duplicate address block"):
                load_registry(path)

    def test_rejects_equivalent_noncanonical_duplicate_prefixes(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "duplicate-ipv6.csv",
                "2001:0DB8:0:0::/32,A,False,False,False,False\n"
                "2001:db8::/32,B,False,False,False,False\n")
            with self.assertRaisesRegex(ValueError, "duplicate address block"):
                load_registry(path)

    def test_rejects_missing_policy_columns(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "bad.csv"
            path.write_text("Address Block,Name\n192.0.0.0/24,Example\n", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "missing required columns"):
                load_registry(path)

    def test_rejects_malformed_prefix(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "malformed.csv",
                "192.0.0.999/24,Example,False,False,False,False\n")
            with self.assertRaisesRegex(ValueError, "invalid address block"):
                load_registry(path, "ipv4")

    def test_rejects_wrong_address_family(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "wrong-family.csv",
                "2001:db8::/32,Example,False,False,False,False\n")
            with self.assertRaisesRegex(ValueError, "not an IPV4 registry entry"):
                load_registry(path, "ipv4")

    def test_normalizes_whitespace_without_false_drift(self):
        with tempfile.TemporaryDirectory() as directory:
            old = self.write_csv(directory, "old.csv",
                '"192.0.0.0/24","Example",False,False,False,False\n')
            new = self.write_csv(directory, "new.csv",
                "192.0.0.0/24, Example , False , False , False , False\n")
            self.assertEqual(compare(load_registry(old), load_registry(new)),
                             {"added": [], "removed": [], "changed": []})

    def test_rejects_rows_with_extra_cells(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "extra.csv",
                "192.0.0.0/24,Example,False,False,False,False,unexpected\n")
            with self.assertRaisesRegex(ValueError, "more fields"):
                load_registry(path, "ipv4")

    def test_rejects_rows_with_missing_cells(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "short.csv",
                "192.0.0.0/24,Example,False,False\n")
            with self.assertRaisesRegex(ValueError, "missing values"):
                load_registry(path, "ipv4")

    def test_rejects_nonempty_rows_without_address_block(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "empty-prefix.csv",
                ",Example,False,False,False,False\n")
            with self.assertRaisesRegex(ValueError, "no Address Block"):
                load_registry(path, "ipv4")

    def test_ignores_fully_blank_csv_records(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "blank.csv",
                "\n192.0.0.0/24,Example,False,False,False,False\n")
            self.assertEqual(list(load_registry(path, "ipv4")), ["192.0.0.0/24"])

    def test_rejects_delimiter_only_record(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "delimiters.csv", ",,,,,\n")
            with self.assertRaisesRegex(ValueError, "no Address Block"):
                load_registry(path, "ipv4")

    def test_rejects_malformed_csv_quoting(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "bad-quote.csv",
                '192.0.0.0/24,"unterminated,False,False,False,False\n')
            with self.assertRaisesRegex(csv.Error, "unexpected end of data"):
                load_registry(path, "ipv4")

    def test_rejects_header_only_registry_snapshot(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "empty.csv", "")
            with self.assertRaisesRegex(ValueError, "contains no address blocks"):
                load_registry(path, "ipv4")

    def test_snapshot_metadata_is_content_addressed(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            raw = path.read_bytes()
            _, metadata = load_registry_snapshot(path, "ipv4")
            self.assertEqual(metadata, {
                "sha256": hashlib.sha256(raw).hexdigest(),
                "size_bytes": len(raw),
            })

    def test_snapshot_metadata_changes_when_bytes_change(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            _, first = load_registry_snapshot(path, "ipv4")
            path.write_text(HEADER + "192.0.0.0/24,Example,True,False,False,False\n", encoding="utf-8")
            _, second = load_registry_snapshot(path, "ipv4")
            self.assertNotEqual(first["sha256"], second["sha256"])


    def test_parsed_records_and_fingerprint_come_from_same_byte_snapshot(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            raw = path.read_bytes()
            with patch.object(Path, "read_bytes", autospec=True, return_value=raw) as read_bytes:
                records, metadata = load_registry_snapshot(path, "ipv4")
            read_bytes.assert_called_once_with(path)
            self.assertIn("192.0.0.0/24", records)
            self.assertEqual(metadata, {
                "sha256": hashlib.sha256(raw).hexdigest(),
                "size_bytes": len(raw),
            })


    def test_accepts_matching_snapshot_manifest(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            raw = path.read_bytes()
            _, metadata = load_registry_snapshot(path, "ipv4")
            manifest = Path(directory) / "snapshot.json"
            manifest.write_text(json.dumps({
                "schema_version": 1,
                "registry": "ipv4",
                "sha256": hashlib.sha256(raw).hexdigest(),
                "size_bytes": len(raw),
            }), encoding="utf-8")
            verify_snapshot_manifest(metadata, manifest, "ipv4")


    def test_writes_deterministic_manifest_and_verifies_it(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            _, metadata = load_registry_snapshot(path, "ipv4")
            manifest = Path(directory) / "snapshot.json"
            write_snapshot_manifest(metadata, manifest, "ipv4")
            self.assertEqual(
                manifest.read_text(encoding="utf-8"),
                json.dumps({
                    "schema_version": 1,
                    "registry": "ipv4",
                    "sha256": metadata["sha256"],
                    "size_bytes": metadata["size_bytes"],
                }, sort_keys=True, separators=(",", ":")) + "\n",
            )
            verify_snapshot_manifest(metadata, manifest, "ipv4")

    def test_manifest_writer_refuses_to_overwrite(self):
        with tempfile.TemporaryDirectory() as directory:
            manifest = Path(directory) / "existing.json"
            manifest.write_text("keep-me", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "refusing to overwrite"):
                write_snapshot_manifest({"sha256": "a" * 64, "size_bytes": 1}, manifest, "ipv4")
            self.assertEqual(manifest.read_text(encoding="utf-8"), "keep-me")


    def test_rejects_manifest_digest_mismatch(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            _, metadata = load_registry_snapshot(path, "ipv4")
            manifest = Path(directory) / "snapshot.json"
            manifest.write_text(json.dumps({
                "schema_version": 1, "registry": "ipv4",
                "sha256": "0" * 64, "size_bytes": metadata["size_bytes"],
            }), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "does not match"):
                verify_snapshot_manifest(metadata, manifest, "ipv4")

    def test_rejects_manifest_byte_length_mismatch(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            _, metadata = load_registry_snapshot(path, "ipv4")
            manifest = Path(directory) / "snapshot.json"
            manifest.write_text(json.dumps({
                "schema_version": 1, "registry": "ipv4",
                "sha256": metadata["sha256"], "size_bytes": metadata["size_bytes"] + 1,
            }), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "does not match"):
                verify_snapshot_manifest(metadata, manifest, "ipv4")

    def test_rejects_manifest_family_mismatch(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            _, metadata = load_registry_snapshot(path, "ipv4")
            manifest = Path(directory) / "snapshot.json"
            manifest.write_text(json.dumps({
                "schema_version": 1, "registry": "ipv6",
                "sha256": metadata["sha256"], "size_bytes": metadata["size_bytes"],
            }), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "family"):
                verify_snapshot_manifest(metadata, manifest, "ipv4")

    def test_rejects_duplicate_manifest_json_members(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            _, metadata = load_registry_snapshot(path, "ipv4")
            manifest = Path(directory) / "snapshot.json"
            manifest.write_text(
                '{"schema_version":1,"registry":"ipv4",'
                '"sha256":"'
                + metadata["sha256"]
                + '","sha256":"'
                + metadata["sha256"]
                + '","size_bytes":'
                + str(metadata["size_bytes"])
                + '}',
                encoding="utf-8",
            )
            with self.assertRaisesRegex(ValueError, "duplicate JSON object member"):
                verify_snapshot_manifest(metadata, manifest, "ipv4")

    def test_rejects_manifest_with_unknown_or_missing_fields(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            _, metadata = load_registry_snapshot(path, "ipv4")
            manifest = Path(directory) / "snapshot.json"
            manifest.write_text(json.dumps({"schema_version": 1}), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "exactly"):
                verify_snapshot_manifest(metadata, manifest, "ipv4")


    def test_writer_matches_shared_v1_ipv4_fixture(self):
        with tempfile.TemporaryDirectory() as directory:
            snapshot = self.write_csv(
                directory,
                "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n",
            )
            _, metadata = load_registry_snapshot(snapshot, "ipv4")
            output = Path(directory) / "manifest.json"
            write_snapshot_manifest(metadata, output, "ipv4")
            fixture = (
                Path(__file__).resolve().parents[2]
                / "tests/fixtures/registry-manifests/v1/ipv4.json"
            )
            self.assertEqual(output.read_bytes(), fixture.read_bytes())


    def test_accepts_maximum_cross_language_safe_byte_length(self):
        with tempfile.TemporaryDirectory() as directory:
            metadata = {"sha256": "a" * 64, "size_bytes": 9_007_199_254_740_991}
            manifest = Path(directory) / "maximum.json"
            write_snapshot_manifest(metadata, manifest, "ipv4")
            verify_snapshot_manifest(metadata, manifest, "ipv4")

    def test_rejects_manifest_byte_length_above_cross_language_safe_limit(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_csv(directory, "snapshot.csv",
                "192.0.0.0/24,Example,False,False,False,False\n")
            _, metadata = load_registry_snapshot(path, "ipv4")
            manifest = Path(directory) / "snapshot.json"
            manifest.write_text(json.dumps({
                "schema_version": 1,
                "registry": "ipv4",
                "sha256": metadata["sha256"],
                "size_bytes": 9_007_199_254_740_992,
            }), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "safe integer"):
                verify_snapshot_manifest(metadata, manifest, "ipv4")

    def test_manifest_writer_rejects_byte_length_above_cross_language_safe_limit(self):
        with tempfile.TemporaryDirectory() as directory:
            manifest = Path(directory) / "too-large.json"
            with self.assertRaisesRegex(ValueError, "safe integer"):
                write_snapshot_manifest({"sha256": "a" * 64, "size_bytes": 9_007_199_254_740_992}, manifest, "ipv4")
            self.assertFalse(manifest.exists())


if __name__ == "__main__":
    unittest.main()
