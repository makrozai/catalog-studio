"""Capture reproducible Google Sheet fixtures for the catalog project.

This is a development-only tool. The future desktop application reads local
XLSX files and does not depend on Google credentials.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
import zipfile
from dataclasses import asdict, dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Callable
from xml.etree import ElementTree as ET

import gspread
import requests

DRIVE_READONLY_SCOPE = "https://www.googleapis.com/auth/drive.readonly"
XLSX_MIME_TYPE = (
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
)
DEFAULT_CREDENTIALS = Path.home() / ".config" / "gspread" / "service_account.json"
MAIN_NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
REL_NS = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
PACKAGE_REL_NS = "http://schemas.openxmlformats.org/package/2006/relationships"


@dataclass(frozen=True)
class CellMismatch:
    sheet: str
    row: int
    column: int
    xlsx_value: str
    formatted_value: str


def sha256_bytes(content: bytes) -> str:
    return hashlib.sha256(content).hexdigest()


def _sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def export_xlsx(
    sheet_id: str,
    destination: Path,
    credentials_path: Path,
    http: requests.Session,
    token_provider: Callable[[], str],
) -> None:
    if not credentials_path.exists():
        raise FileNotFoundError(credentials_path)
    token = token_provider()
    response = http.get(
        f"https://www.googleapis.com/drive/v3/files/{sheet_id}/export",
        params={"mimeType": XLSX_MIME_TYPE},
        headers={"Authorization": f"Bearer {token}"},
        timeout=120,
    )
    response.raise_for_status()
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(response.content)


def capture_formatted_values(
    sheet_id: str, credentials_path: Path
) -> dict[str, list[list[str]]]:
    client = gspread.service_account(filename=str(credentials_path))
    workbook = client.open_by_key(sheet_id)
    return {worksheet.title: worksheet.get_all_values() for worksheet in workbook.worksheets()}


def _write_json(path: Path, payload: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(payload, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )


def write_manifest(
    destination: Path,
    country: str,
    sheet_id: str,
    formatted_values: dict[str, list[list[str]]],
    xlsx_path: Path,
) -> None:
    destination.mkdir(parents=True, exist_ok=True)
    try:
        xlsx_relative = xlsx_path.resolve().relative_to(destination.resolve())
    except ValueError as error:
        raise ValueError("xlsx_path must be inside the fixture destination") from error

    formatted_path = destination / "formatted-values.json"
    _write_json(formatted_path, formatted_values)

    files = []
    for path, kind in ((xlsx_path, "source-xlsx"), (formatted_path, "formatted-values")):
        files.append(
            {
                "path": path.relative_to(destination).as_posix(),
                "kind": kind,
                "bytes": path.stat().st_size,
                "sha256": _sha256_file(path),
            }
        )

    manifest = {
        "schema": "fixture-manifest/v1",
        "country": country,
        "sheet_id": sheet_id,
        "captured_at": datetime.now(timezone.utc).isoformat(),
        "source_kind": "google-sheets-export",
        "expected_tabs": list(formatted_values),
        "files": files,
        "xlsx_relative_path": xlsx_relative.as_posix(),
    }
    _write_json(destination / "manifest.json", manifest)


def _safe_fixture_file(manifest_dir: Path, relative_path: str) -> Path:
    relative = Path(relative_path)
    if relative.is_absolute() or ".." in relative.parts:
        raise ValueError(f"unsafe fixture path: {relative_path}")
    return manifest_dir / relative


def verify_manifest(manifest_path: Path) -> None:
    if not manifest_path.exists():
        raise FileNotFoundError(manifest_path)
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if manifest.get("schema") != "fixture-manifest/v1":
        raise ValueError(f"unsupported manifest schema: {manifest.get('schema')}")
    for entry in manifest.get("files", []):
        path = _safe_fixture_file(manifest_path.parent, entry["path"])
        if not path.exists():
            raise FileNotFoundError(path)
        actual = _sha256_file(path)
        if actual != entry["sha256"]:
            raise ValueError(
                f"fixture hash mismatch for {entry['path']}: "
                f"expected {entry['sha256']}, got {actual}"
            )


def _column_number(reference: str) -> int:
    match = re.match(r"([A-Z]+)", reference.upper())
    if not match:
        raise ValueError(f"invalid cell reference: {reference}")
    value = 0
    for letter in match.group(1):
        value = value * 26 + ord(letter) - ord("A") + 1
    return value


def _read_shared_strings(archive: zipfile.ZipFile) -> list[str]:
    try:
        root = ET.fromstring(archive.read("xl/sharedStrings.xml"))
    except KeyError:
        return []
    return [
        "".join(node.text or "" for node in item.iter(f"{{{MAIN_NS}}}t"))
        for item in root.findall(f"{{{MAIN_NS}}}si")
    ]


def _xlsx_sheet_values(path: Path) -> dict[str, dict[tuple[int, int], str]]:
    with zipfile.ZipFile(path) as archive:
        workbook = ET.fromstring(archive.read("xl/workbook.xml"))
        relationships = ET.fromstring(archive.read("xl/_rels/workbook.xml.rels"))
        shared_strings = _read_shared_strings(archive)

        targets = {
            relationship.get("Id"): relationship.get("Target")
            for relationship in relationships.findall(f"{{{PACKAGE_REL_NS}}}Relationship")
        }
        result: dict[str, dict[tuple[int, int], str]] = {}
        sheets = workbook.find(f"{{{MAIN_NS}}}sheets")
        if sheets is None:
            return result
        for sheet in sheets.findall(f"{{{MAIN_NS}}}sheet"):
            sheet_name = sheet.get("name") or ""
            relationship_id = sheet.get(f"{{{REL_NS}}}id")
            target = targets.get(relationship_id)
            if not target:
                raise ValueError(f"missing worksheet relationship for {sheet_name}")
            worksheet_path = (
                target.lstrip("/")
                if target.startswith("/")
                else f"xl/{target}"
            )
            worksheet = ET.fromstring(archive.read(worksheet_path))
            cells: dict[tuple[int, int], str] = {}
            for cell in worksheet.iter(f"{{{MAIN_NS}}}c"):
                reference = cell.get("r")
                if not reference:
                    continue
                match = re.match(r"([A-Z]+)(\d+)", reference.upper())
                if not match:
                    raise ValueError(f"invalid cell reference: {reference}")
                column = _column_number(reference)
                row = int(match.group(2))
                cell_type = cell.get("t")
                if cell_type == "inlineStr":
                    value = "".join(
                        node.text or "" for node in cell.iter(f"{{{MAIN_NS}}}t")
                    )
                else:
                    value_node = cell.find(f"{{{MAIN_NS}}}v")
                    raw = value_node.text if value_node is not None and value_node.text else ""
                    if cell_type == "s" and raw:
                        index = int(raw)
                        if index >= len(shared_strings):
                            raise ValueError(f"missing shared string index {index}")
                        value = shared_strings[index]
                    else:
                        value = raw
                cells[(row, column)] = value
            result[sheet_name] = cells
        return result


def compare_xlsx_to_formatted_values(
    xlsx_path: Path, formatted_values: dict[str, list[list[str]]]
) -> list[CellMismatch]:
    xlsx_values = _xlsx_sheet_values(xlsx_path)
    mismatches: list[CellMismatch] = []
    for sheet_name in sorted(set(xlsx_values) | set(formatted_values)):
        xlsx_cells = xlsx_values.get(sheet_name, {})
        formatted_rows = formatted_values.get(sheet_name, [])
        formatted_cells = {
            (row_index, column_index): value
            for row_index, row in enumerate(formatted_rows, start=1)
            for column_index, value in enumerate(row, start=1)
        }
        for row, column in sorted(set(xlsx_cells) | set(formatted_cells)):
            xlsx_value = xlsx_cells.get((row, column), "")
            formatted_value = formatted_cells.get((row, column), "")
            if xlsx_value != formatted_value:
                mismatches.append(
                    CellMismatch(
                        sheet=sheet_name,
                        row=row,
                        column=column,
                        xlsx_value=xlsx_value,
                        formatted_value=formatted_value,
                    )
                )
    return mismatches


def write_directory_manifest(
    directory: Path,
    manifest_path: Path,
    country: str,
    source_path: str,
    artifact_kind: str,
) -> None:
    if not directory.exists():
        raise FileNotFoundError(directory)
    manifest_resolved = manifest_path.resolve()
    files = []
    for path in sorted(item for item in directory.rglob("*") if item.is_file()):
        if path.resolve() == manifest_resolved:
            continue
        files.append(
            {
                "path": path.relative_to(directory).as_posix(),
                "bytes": path.stat().st_size,
                "sha256": _sha256_file(path),
            }
        )
    payload = {
        "schema": "fixture-directory-manifest/v1",
        "country": country,
        "source_path": source_path,
        "artifact_kind": artifact_kind,
        "captured_at": datetime.now(timezone.utc).isoformat(),
        "files": files,
    }
    _write_json(manifest_path, payload)


def verify_directory_manifest(manifest_path: Path) -> None:
    if not manifest_path.exists():
        raise FileNotFoundError(manifest_path)
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if manifest.get("schema") != "fixture-directory-manifest/v1":
        raise ValueError(
            f"unsupported directory manifest schema: {manifest.get('schema')}"
        )
    for entry in manifest.get("files", []):
        path = _safe_fixture_file(manifest_path.parent, entry["path"])
        if not path.exists():
            raise FileNotFoundError(path)
        actual = _sha256_file(path)
        if actual != entry["sha256"]:
            raise ValueError(
                f"fixture hash mismatch for {entry['path']}: "
                f"expected {entry['sha256']}, got {actual}"
            )


def _drive_token_provider(credentials_path: Path) -> Callable[[], str]:
    from google.auth import load_credentials_from_file
    from google.auth.transport.requests import Request

    credentials, _ = load_credentials_from_file(
        str(credentials_path), scopes=[DRIVE_READONLY_SCOPE]
    )
    credentials.refresh(Request())
    return lambda: credentials.token


def _load_manifest_inputs(manifest_path: Path) -> tuple[Path, dict[str, list[list[str]]]]:
    verify_manifest(manifest_path)
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    xlsx_path = _safe_fixture_file(
        manifest_path.parent, manifest["xlsx_relative_path"]
    )
    formatted_path = _safe_fixture_file(
        manifest_path.parent,
        next(
            entry["path"]
            for entry in manifest["files"]
            if entry["kind"] == "formatted-values"
        ),
    )
    formatted_values = json.loads(formatted_path.read_text(encoding="utf-8"))
    return xlsx_path, formatted_values


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)

    capture = subparsers.add_parser("capture", help="Export XLSX and formatted values")
    capture.add_argument("--country", required=True)
    capture.add_argument("--sheet-id", required=True)
    capture.add_argument("--output", type=Path, required=True)
    capture.add_argument("--credentials", type=Path, default=DEFAULT_CREDENTIALS)

    verify = subparsers.add_parser("verify", help="Verify manifest hashes")
    verify.add_argument("manifest", type=Path)

    compare = subparsers.add_parser(
        "compare", help="Compare XLSX cells with formatted values"
    )
    compare.add_argument("manifest", type=Path)

    verify_directory = subparsers.add_parser(
        "verify-directory", help="Verify a directory manifest"
    )
    verify_directory.add_argument("manifest", type=Path)

    args = parser.parse_args(argv)
    try:
        if args.command == "capture":
            xlsx_path = args.output / "source.xlsx"
            export_xlsx(
                sheet_id=args.sheet_id,
                destination=xlsx_path,
                credentials_path=args.credentials,
                http=requests.Session(),
                token_provider=_drive_token_provider(args.credentials),
            )
            values = capture_formatted_values(args.sheet_id, args.credentials)
            write_manifest(
                destination=args.output,
                country=args.country,
                sheet_id=args.sheet_id,
                formatted_values=values,
                xlsx_path=xlsx_path,
            )
            print(f"captured {args.country} fixture at {args.output}")
        elif args.command == "verify":
            verify_manifest(args.manifest)
            print(f"verified {args.manifest}")
        elif args.command == "compare":
            xlsx_path, formatted_values = _load_manifest_inputs(args.manifest)
            mismatches = compare_xlsx_to_formatted_values(
                xlsx_path, formatted_values
            )
            if mismatches:
                for mismatch in mismatches:
                    print(
                        f"{mismatch.sheet}!R{mismatch.row}C{mismatch.column}: "
                        f"xlsx={mismatch.xlsx_value!r} "
                        f"formatted={mismatch.formatted_value!r}"
                    )
                raise ValueError(f"{len(mismatches)} cell mismatches")
            print(f"compared {args.manifest}: no cell mismatches")
        elif args.command == "verify-directory":
            verify_directory_manifest(args.manifest)
            print(f"verified {args.manifest}")
    except Exception as error:
        print(f"ERROR: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
