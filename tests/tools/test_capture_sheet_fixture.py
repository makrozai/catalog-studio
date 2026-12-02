import json
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

from tools import capture_sheet_fixture


class FakeResponse:
    def __init__(self, content=b"xlsx-bytes"):
        self.content = content

    def raise_for_status(self):
        return None


class FakeSession:
    def __init__(self):
        self.calls = []

    def get(self, url, **kwargs):
        self.calls.append((url, kwargs))
        return FakeResponse()


class CaptureSheetFixtureTests(unittest.TestCase):
    def test_export_calls_drive_export_with_xlsx_mime(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            credentials = root / "service_account.json"
            credentials.write_text("{}", encoding="utf-8")
            destination = root / "source.xlsx"
            session = FakeSession()

            capture_sheet_fixture.export_xlsx(
                sheet_id="sheet-123",
                destination=destination,
                credentials_path=credentials,
                http=session,
                token_provider=lambda: "token-abc",
            )

            self.assertEqual(destination.read_bytes(), b"xlsx-bytes")
            url, kwargs = session.calls[0]
            self.assertIn("/files/sheet-123/export", url)
            self.assertEqual(
                kwargs["params"]["mimeType"],
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            )
            self.assertEqual(kwargs["headers"]["Authorization"], "Bearer token-abc")

    def test_capture_uses_default_formatted_values(self):
        worksheet = mock.Mock()
        worksheet.get_all_values.return_value = [["ITEM_CODE"], ["I-1"]]
        workbook = mock.Mock()
        workbook.worksheets.return_value = [worksheet]
        client = mock.Mock()
        client.open_by_key.return_value = workbook
        worksheet.title = "BASE EQUIPOS"

        with mock.patch.object(
            capture_sheet_fixture.gspread, "service_account", return_value=client
        ) as service_account:
            values = capture_sheet_fixture.capture_formatted_values(
                sheet_id="sheet-123", credentials_path=Path("service_account.json")
            )

        service_account.assert_called_once_with(
            filename="service_account.json"
        )
        client.open_by_key.assert_called_once_with("sheet-123")
        worksheet.get_all_values.assert_called_once_with()
        self.assertEqual(values, {"BASE EQUIPOS": [["ITEM_CODE"], ["I-1"]]})

    def test_manifest_contains_hash_and_no_credentials(self):
        with tempfile.TemporaryDirectory() as tmp:
            destination = Path(tmp)
            xlsx = destination / "source.xlsx"
            xlsx.write_bytes(b"xlsx-bytes")
            values = {"BASE EQUIPOS": [["ITEM_CODE"]]}

            capture_sheet_fixture.write_manifest(
                destination=destination,
                country="NI",
                sheet_id="sheet-123",
                formatted_values=values,
                xlsx_path=xlsx,
            )

            manifest = json.loads(
                (destination / "manifest.json").read_text(encoding="utf-8")
            )
            self.assertEqual(manifest["schema"], "fixture-manifest/v1")
            self.assertEqual(manifest["country"], "NI")
            self.assertEqual(manifest["sheet_id"], "sheet-123")
            self.assertEqual(manifest["expected_tabs"], ["BASE EQUIPOS"])
            files = {entry["path"]: entry for entry in manifest["files"]}
            self.assertIn("source.xlsx", files)
            self.assertIn("formatted-values.json", files)
            self.assertEqual(
                files["source.xlsx"]["sha256"],
                capture_sheet_fixture.sha256_bytes(b"xlsx-bytes"),
            )
            serialized = json.dumps(manifest)
            self.assertNotIn("private_key", serialized)
            self.assertNotIn("client_email", serialized)
            self.assertNotIn("credentials_path", serialized)

    def test_verify_manifest_detects_changed_bytes(self):
        with tempfile.TemporaryDirectory() as tmp:
            destination = Path(tmp)
            xlsx = destination / "source.xlsx"
            xlsx.write_bytes(b"xlsx-bytes")
            capture_sheet_fixture.write_manifest(
                destination=destination,
                country="NI",
                sheet_id="sheet-123",
                formatted_values={"SHEET": [["A"]]},
                xlsx_path=xlsx,
            )
            xlsx.write_bytes(b"changed")

            with self.assertRaises(ValueError):
                capture_sheet_fixture.verify_manifest(destination / "manifest.json")

    def test_compare_detects_cell_mismatch(self):
        with tempfile.TemporaryDirectory() as tmp:
            xlsx = Path(tmp) / "source.xlsx"
            self._write_minimal_xlsx(xlsx, {"SHEET": [("A1", "actual")]})
            mismatches = capture_sheet_fixture.compare_xlsx_to_formatted_values(
                xlsx_path=xlsx,
                formatted_values={"SHEET": [["expected"]]},
            )

        self.assertEqual(len(mismatches), 1)
        mismatch = mismatches[0]
        self.assertEqual(mismatch.sheet, "SHEET")
        self.assertEqual(mismatch.row, 1)
        self.assertEqual(mismatch.column, 1)
        self.assertEqual(mismatch.xlsx_value, "actual")
        self.assertEqual(mismatch.formatted_value, "expected")

    def test_directory_manifest_detects_changed_bytes(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            (directory / "baseline.xml").write_bytes(b"<catalog/>")
            manifest_path = directory / "manifest.json"
            capture_sheet_fixture.write_directory_manifest(
                directory=directory,
                manifest_path=manifest_path,
                country="NI",
                source_path="user-root",
                artifact_kind="bm-export",
            )
            capture_sheet_fixture.verify_directory_manifest(manifest_path)

            (directory / "baseline.xml").write_bytes(b"<changed/>")
            with self.assertRaises(ValueError):
                capture_sheet_fixture.verify_directory_manifest(manifest_path)

    def test_directory_manifest_records_per_file_kinds(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            (directory / "clean.xml").write_bytes(b"<clean/>")
            (directory / "merged.xml").write_bytes(b"<merged/>")
            manifest_path = directory / "manifest.json"

            capture_sheet_fixture.write_directory_manifest(
                directory=directory,
                manifest_path=manifest_path,
                country="NI",
                source_path="salida_ni",
                artifact_kind="mixed",
                artifact_kinds={
                    "clean.xml": "generated-clean",
                    "merged.xml": "generated-merged",
                },
            )

            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
            kinds = {entry["path"]: entry["artifact_kind"] for entry in manifest["files"]}
            self.assertEqual(
                kinds,
                {
                    "clean.xml": "generated-clean",
                    "merged.xml": "generated-merged",
                },
            )

    def test_verify_manifest_accepts_directory_manifest(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            (directory / "baseline.xml").write_bytes(b"<catalog/>")
            manifest_path = directory / "manifest.json"
            capture_sheet_fixture.write_directory_manifest(
                directory=directory,
                manifest_path=manifest_path,
                country="HN",
                source_path="salida_hn",
                artifact_kind="generated-clean",
            )

            capture_sheet_fixture.verify_manifest(manifest_path)

    @staticmethod
    def _write_minimal_xlsx(path, sheets):
        content_types = """<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>"""
        root_rels = """<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"""
        sheet_name, cells = next(iter(sheets.items()))
        workbook = f"""<?xml version="1.0" encoding="UTF-8"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets><sheet name="{sheet_name}" sheetId="1" r:id="rId1"/></sheets>
</workbook>"""
        workbook_rels = """<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
</Relationships>"""
        cell_xml = "".join(
            f'<c r="{ref}" t="inlineStr"><is><t>{value}</t></is></c>'
            for ref, value in cells
        )
        worksheet = f"""<?xml version="1.0" encoding="UTF-8"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData><row r="1">{cell_xml}</row></sheetData>
</worksheet>"""
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr("[Content_Types].xml", content_types)
            archive.writestr("_rels/.rels", root_rels)
            archive.writestr("xl/workbook.xml", workbook)
            archive.writestr("xl/_rels/workbook.xml.rels", workbook_rels)
            archive.writestr("xl/worksheets/sheet1.xml", worksheet)


    def test_write_values_xlsx_round_trips_formatted_values(self):
        values = {
            "BASE EQUIPOS": [["ITEM_CODE", "PRECIO"], ["I-1", "20616,9"]],
            "CATEGORY_SALES": [["NAME"], ["telefonos"]],
        }
        with tempfile.TemporaryDirectory() as tmp:
            xlsx = Path(tmp) / "source.xlsx"
            capture_sheet_fixture.write_values_xlsx(xlsx, values)
            mismatches = capture_sheet_fixture.compare_xlsx_to_formatted_values(
                xlsx_path=xlsx, formatted_values=values
            )

        self.assertEqual(mismatches, [])

    def test_write_values_xlsx_escapes_markup(self):
        values = {"A&B": [["<tag> & \"quoted\""]]}

        with tempfile.TemporaryDirectory() as tmp:
            xlsx = Path(tmp) / "source.xlsx"
            capture_sheet_fixture.write_values_xlsx(xlsx, values)
            mismatches = capture_sheet_fixture.compare_xlsx_to_formatted_values(
                xlsx_path=xlsx, formatted_values=values
            )

        self.assertEqual(mismatches, [])

    def test_manifest_includes_original_and_comparison(self):
        with tempfile.TemporaryDirectory() as tmp:
            destination = Path(tmp)
            canonical = destination / "source.xlsx"
            original = destination / "source-original.xlsx"
            canonical.write_bytes(b"canonical")
            original.write_bytes(b"original")
            comparison = {"total": 1, "by_sheet": {"SHEET": 1}}
            values = {"SHEET": [["A"]]}

            capture_sheet_fixture.write_manifest(
                destination=destination,
                country="NI",
                sheet_id="sheet-123",
                formatted_values=values,
                xlsx_path=canonical,
                original_xlsx_path=original,
                original_comparison=comparison,
            )

            manifest = json.loads(
                (destination / "manifest.json").read_text(encoding="utf-8")
            )
            paths = {entry["path"] for entry in manifest["files"]}
            self.assertEqual(manifest["xlsx_relative_path"], "source.xlsx")
            self.assertEqual(manifest["original_xlsx_relative_path"], "source-original.xlsx")
            self.assertEqual(
                manifest["original_comparison_path"],
                "original-vs-formatted.json",
            )
            self.assertIn("source-original.xlsx", paths)
            self.assertIn("original-vs-formatted.json", paths)

    def test_comparison_report_groups_mismatches(self):
        mismatches = [
            capture_sheet_fixture.CellMismatch("SHEET", 1, 1, "1.0", "1"),
            capture_sheet_fixture.CellMismatch("SHEET", 2, 2, "20616.9", "20616,9"),
            capture_sheet_fixture.CellMismatch("SHEET", 3, 3, "46295.0", "30/9/2026"),
        ]

        report = capture_sheet_fixture.summarize_cell_mismatches(mismatches)

        self.assertEqual(report["total"], 3)
        self.assertEqual(report["by_sheet"], {"SHEET": 3})
        self.assertEqual(report["classes"]["trailing_zero"], 1)
        self.assertEqual(report["classes"]["decimal_separator"], 1)
        self.assertEqual(report["classes"]["value_difference"], 1)
        self.assertEqual(len(report["examples"]), 3)


if __name__ == "__main__":
    unittest.main()
