// Node test for the validator logic: the app's real NI source must validate
// clean, and derived broken variants must produce the mirrored findings.
// Run: node web/validator/validate.test.mjs
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { validate, CANONICAL_TABS } from "./validate.js";

const require = createRequire(import.meta.url);
globalThis.XLSX = require("./xlsx.full.min.js");
const XLSX = globalThis.XLSX;

const here = dirname(fileURLToPath(import.meta.url));
const fixture = join(here, "..", "..", "fixtures", "ni", "source", "source.xlsx");

function loadFixture() {
  return XLSX.read(readFileSync(fixture), { type: "buffer" });
}

// 1. The app's own canonical NI source must validate clean (its normal
//    blank cells surface as aggregated warnings, never errors).
{
  const result = validate(loadFixture(), "NI");
  assert.equal(
    result.ok,
    true,
    `real fixture must be OK, got errors: ${JSON.stringify(result.errors, null, 2)}`,
  );
  assert.equal(result.errors.length, 0);
  assert.ok(
    result.warnings.some((f) => f.code === "BLANK_CELLS"),
    "the real source carries normal blank cells, reported as warnings",
  );
}

// 2. Missing tab → TAB_MISSING.
{
  const wb = loadFixture();
  const victim = CANONICAL_TABS[0];
  delete wb.Sheets[victim];
  wb.SheetNames = wb.SheetNames.filter((name) => name !== victim);
  const result = validate(wb, "NI");
  assert.equal(result.ok, false);
  assert.ok(result.errors.some((f) => f.code === "TAB_MISSING" && f.tab === victim));
}

// 3. Missing column → COLUMN_MISSING.
{
  const wb = loadFixture();
  const tab = "price_master_claroni";
  const rows = XLSX.utils.sheet_to_json(wb.Sheets[tab], { header: 1, raw: false, defval: "" });
  const idx = rows[0].indexOf("SEQUENCE");
  assert.notEqual(idx, -1, "fixture must carry SEQUENCE");
  const trimmed = rows.map((row) => row.filter((_, i) => i !== idx));
  wb.Sheets[tab] = XLSX.utils.aoa_to_sheet(trimmed);
  const result = validate(wb, "NI");
  assert.ok(result.errors.some((f) => f.code === "COLUMN_MISSING" && f.column === "SEQUENCE"));
}

// 4. Blank identity cell (ITEM_CODE) → per-cell BLANK_REQUIRED error;
//    blank non-identity cells → one aggregated BLANK_CELLS warning.
{
  const wb = loadFixture();
  const tab = "BASE EQUIPOS_ACC_EQUIPOS HOGAR";
  const rows = XLSX.utils.sheet_to_json(wb.Sheets[tab], { header: 1, raw: false, defval: "" });
  const itemIdx = rows[0].indexOf("ITEM_CODE");
  const descIdx = rows[0].indexOf("DESCRIPTION");
  assert.ok(rows.length > 1, "fixture needs a data row");
  rows[1][itemIdx] = "";
  rows[1][descIdx] = "";
  wb.Sheets[tab] = XLSX.utils.aoa_to_sheet(rows);
  const result = validate(wb, "NI");
  const blank = result.errors.find((f) => f.code === "BLANK_REQUIRED");
  assert.ok(blank, "a blank ITEM_CODE must be an error");
  assert.equal(blank.row, 2);
  assert.equal(blank.column, "ITEM_CODE");
  assert.ok(
    result.warnings.some(
      (f) => f.code === "BLANK_CELLS" && f.column === "DESCRIPTION" && f.rows.includes(2),
    ),
    "a blank DESCRIPTION must be an aggregated warning",
  );
}

// 5. Empty sheet → SHEET_EMPTY warning (not an error).
{
  const wb = loadFixture();
  const tab = "CATEGORY_SALES";
  wb.Sheets[tab] = XLSX.utils.aoa_to_sheet([[]]);
  const result = validate(wb, "NI");
  assert.equal(result.ok, true, "empty sheet must not be an error");
  assert.ok(result.warnings.some((f) => f.code === "SHEET_EMPTY"));
}

// 6. Extra tab → TAB_EXTRA info (never blocks).
{
  const wb = loadFixture();
  wb.SheetNames.push("NOTES");
  wb.Sheets["NOTES"] = XLSX.utils.aoa_to_sheet([["hola"]]);
  const result = validate(wb, "NI");
  assert.equal(result.ok, true);
  assert.ok(result.infos.some((f) => f.code === "TAB_EXTRA"));
}

// 7. The HN fixture validates clean under its own country label.
{
  const hnPath = join(here, "..", "..", "fixtures", "hn", "source", "source.xlsx");
  const wb = XLSX.read(readFileSync(hnPath), { type: "buffer" });
  const result = validate(wb, "HN");
  assert.equal(
    result.ok,
    true,
    `HN fixture must be OK, got: ${JSON.stringify(result.errors.slice(0, 5), null, 2)}`,
  );
}

// 8. Country matters: the CURRENCY column must match the selected flow
//    (NI writes NIO/C$, HN HNL — read from the real fixtures).
{
  // The NI workbook labelled HN must fail: NIO/C$ are not HNL.
  const cross = validate(loadFixture(), "HN");
  assert.equal(cross.ok, false, "NI file under HN must not validate");
  assert.ok(cross.errors.some((f) => f.code === "CURRENCY_MISMATCH"));

  // One flipped cell is caught under NI with exact coordinates.
  const wb = loadFixture();
  const tab = "BASE EQUIPOS_ACC_EQUIPOS HOGAR";
  const rows = XLSX.utils.sheet_to_json(wb.Sheets[tab], { header: 1, raw: false, defval: "" });
  const idx = rows[0].indexOf("CURRENCY");
  rows[1][idx] = "HNL";
  wb.Sheets[tab] = XLSX.utils.aoa_to_sheet(rows);
  const flipped = validate(wb, "NI");
  const mismatch = flipped.errors.find((f) => f.code === "CURRENCY_MISMATCH");
  assert.ok(mismatch, "a wrong currency must be reported");
  assert.equal(mismatch.column, "CURRENCY");
  assert.equal(mismatch.row, 2);
}

// 9. HEADER_ROW_MISSING: a sheet whose first row lacks every required header.
{
  const wb = loadFixture();
  const tab = "PLANES POSTPAGO";
  wb.Sheets[tab] = XLSX.utils.aoa_to_sheet([
    ["col1", "col2"],
    ["x", "y"],
  ]);
  const result = validate(wb, "NI");
  const header = result.errors.find((f) => f.code === "HEADER_ROW_MISSING");
  assert.ok(header, "a header-less sheet must be reported");
  assert.equal(header.tab, tab);
}

// 10. Reported row numbers are excel coordinates and survive leading
//     spacer rows (the blank-row filter must not shift them).
{
  const wb = loadFixture();
  const tab = "BASE EQUIPOS_ACC_EQUIPOS HOGAR";
  const rows = XLSX.utils.sheet_to_json(wb.Sheets[tab], { header: 1, raw: false, defval: "" });
  const itemIdx = rows[0].indexOf("ITEM_CODE");
  rows.splice(1, 0, ["", "", "", "", "", "", "", "", "", "", ""]);
  rows[2][itemIdx] = "";
  wb.Sheets[tab] = XLSX.utils.aoa_to_sheet(rows);
  const result = validate(wb, "NI");
  const blank = result.errors.find((f) => f.code === "BLANK_REQUIRED");
  assert.ok(blank, "the blank ITEM_CODE must be reported");
  assert.equal(blank.row, 3, "the row must be the excel row, not the filtered index");
}

console.log("validate.test: all assertions passed");
