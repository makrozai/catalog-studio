// XLSX validation for Catalog Studio — browser + node, no build step.
//
// Contract mirrored from the Rust app:
// - tabs and required columns: rust/crates/countries/src/canonical.rs
// - finding codes/severities:  rust/crates/application/src/inspect.rs
//   (TAB_MISSING, HEADER_ROW_MISSING, SHEET_EMPTY, COLUMN_MISSING, TAB_EXTRA)
// - blank cells:               rust/crates/domain/src/normalize.rs
//   (empty / "vacio" / "nan" count as blank)
//
// Requires the SheetJS global (`xlsx.full.min.js` classic script in the
// browser; `globalThis.XLSX` in node tests).

export const CANONICAL_TABS = [
  "BASE EQUIPOS_ACC_EQUIPOS HOGAR",
  "PLANES POSTPAGO",
  "price_master_claroni",
  "CATEGORY_SALES",
];

export const REQUIRED_COLUMNS = {
  "BASE EQUIPOS_ACC_EQUIPOS HOGAR": [
    "ITEM_CODE",
    "NAME",
    "DESCRIPTION",
    "LANGUAGE",
    "LIST_PRICE",
    "OFFER_PRICE",
    "CURRENCY",
    "CATEGORY_CODE",
    "TYPE",
    "BUYABLE",
    "ENABLED",
  ],
  "PLANES POSTPAGO": [
    "ITEM_CODE",
    "NAME",
    "DESCRIPTION",
    "LANGUAGE",
    "LIST_PRICE",
    "CURRENCY",
    "CATEGORY_CODE",
    "TYPE",
  ],
  "price_master_claroni": ["ITEM_CODE", "LIST_PRICE", "OFFER_PRICE", "PLAN_CODE", "SEQUENCE"],
  CATEGORY_SALES: ["CATEGORY_CODE", "PARENT_CODE", "NAME", "DESCRIPTION"],
};

const BLANK_LITERALS = new Set(["", "vacio", "nan"]);

// Blank cells are normal in the app's own canonical source (DESCRIPTION on
// section rows, PLAN_CODE on equipment price rows, PARENT_CODE on root
// categories — see fixtures/ni/source/source.xlsx), so only a blank
// IDENTITY cell is an error; every other required-column blank is reported
// as one aggregated warning per tab+column. Evidence-driven refinement of
// the "blank = error" assumption (odd/tasks/xlsx-validator-pages.md, Log).
const IDENTITY_COLUMNS = {
  "BASE EQUIPOS_ACC_EQUIPOS HOGAR": ["ITEM_CODE"],
  "PLANES POSTPAGO": ["ITEM_CODE"],
  "price_master_claroni": ["ITEM_CODE"],
  CATEGORY_SALES: ["CATEGORY_CODE"],
};

// Country-specific value domain for the CURRENCY column, read from the real
// fixtures: NI writes "NIO" (equipment) and "C$" (plans), HN writes "HNL".
// This is what makes the NI/HN selector meaningful — the structural tabs and
// columns are shared, the currency domain is not.
const CURRENCY_BY_COUNTRY = {
  NI: new Set(["NIO", "C$"]),
  HN: new Set(["HNL"]),
};
const CURRENCY_TABS = new Set([
  "BASE EQUIPOS_ACC_EQUIPOS HOGAR",
  "PLANES POSTPAGO",
]);

export function isBlank(value) {
  if (value === undefined || value === null) return true;
  return BLANK_LITERALS.has(String(value).trim().toLowerCase());
}

function finding(severity, code, message, extra = {}) {
  return { severity, code, message, ...extra };
}

/**
 * Validate a parsed SheetJS workbook against the app's canonical contract.
 * Returns { country, ok, errors, warnings, infos } — `ok` means no errors
 * (warnings do not block), matching the app's error/warning split.
 */
export function validate(workbook, country) {
  const errors = [];
  const warnings = [];
  const infos = [];
  const sheetNames = workbook.SheetNames || [];

  for (const tab of CANONICAL_TABS) {
    if (!sheetNames.includes(tab)) {
      errors.push(
        finding("error", "TAB_MISSING", `Falta la pestaña requerida "${tab}".`, { tab }),
      );
    }
  }
  for (const tab of sheetNames) {
    if (!CANONICAL_TABS.includes(tab)) {
      infos.push(
        finding("info", "TAB_EXTRA", `La pestaña "${tab}" no es parte del formato canónico.`, {
          tab,
        }),
      );
    }
  }

  for (const tab of CANONICAL_TABS) {
    if (!sheetNames.includes(tab)) continue;
    const entries = sheetRows(workbook, tab);
    const required = REQUIRED_COLUMNS[tab];

    if (entries.length === 0) {
      warnings.push(
        finding("warning", "SHEET_EMPTY", `La pestaña "${tab}" está vacía.`, { tab }),
      );
      continue;
    }

    const header = entries[0].cells.map((cell) => String(cell ?? "").trim());
    const present = required.filter((column) => header.includes(column));
    if (present.length === 0) {
      errors.push(
        finding(
          "error",
          "HEADER_ROW_MISSING",
          `La primera fila de "${tab}" no contiene los encabezados requeridos (${required.join(", ")}).`,
          { tab },
        ),
      );
      continue;
    }
    for (const column of required) {
      if (!header.includes(column)) {
        errors.push(
          finding("error", "COLUMN_MISSING", `Falta la columna "${column}" en "${tab}".`, {
            tab,
            column,
          }),
        );
      }
    }

    const indexOf = new Map(required.map((column) => [column, header.indexOf(column)]));
    const identity = new Set(IDENTITY_COLUMNS[tab] || []);
    const allowedCurrencies = CURRENCY_TABS.has(tab)
      ? CURRENCY_BY_COUNTRY[country]
      : undefined;
    const currencyIdx = header.indexOf("CURRENCY");
    const blanksByColumn = new Map(); // column -> { count, rows: [] }
    for (let i = 1; i < entries.length; i += 1) {
      const { cells: row, excelRow } = entries[i];
      for (const column of required) {
        const idx = indexOf.get(column);
        if (idx === -1 || idx >= row.length) continue; // already reported as COLUMN_MISSING
        if (!isBlank(row[idx])) continue;
        if (identity.has(column)) {
          errors.push(
            finding(
              "error",
              "BLANK_REQUIRED",
              `Celda vacía en la columna de identidad "${column}".`,
              { tab, row: excelRow, column },
            ),
          );
        } else {
          const bucket = blanksByColumn.get(column) || { count: 0, rows: [] };
          bucket.count += 1;
          if (bucket.rows.length < 5) bucket.rows.push(excelRow);
          blanksByColumn.set(column, bucket);
        }
      }
      // Country matters here: the CURRENCY column must match the flow that
      // was selected (NI: NIO/C$, HN: HNL).
      if (allowedCurrencies && currencyIdx !== -1 && currencyIdx < row.length) {
        const value = String(row[currencyIdx] ?? "").trim();
        if (value !== "" && !allowedCurrencies.has(value)) {
          errors.push(
            finding(
              "error",
              "CURRENCY_MISMATCH",
              `Moneda "${value}" no corresponde a ${country} (esperado ${[...allowedCurrencies].join(" / ")}).`,
              { tab, row: excelRow, column: "CURRENCY" },
            ),
          );
        }
      }
    }
    for (const [column, bucket] of blanksByColumn) {
      warnings.push(
        finding(
          "warning",
          "BLANK_CELLS",
          `${bucket.count} celda(s) en blanco en "${column}" (filas ${bucket.rows.join(", ")}${bucket.count > bucket.rows.length ? ", …" : ""}).`,
          { tab, column, count: bucket.count, rows: bucket.rows },
        ),
      );
    }
  }

  return {
    country,
    ok: errors.length === 0,
    errors,
    warnings,
    infos,
  };
}

function sheetRows(workbook, tab) {
  const sheet = workbook.Sheets[tab];
  if (!sheet) return [];
  const lib = globalThis.XLSX;
  if (!lib) {
    throw new Error("SheetJS global missing — load xlsx.full.min.js first");
  }
  const rows = lib.utils.sheet_to_json(sheet, { header: 1, raw: false, defval: "" });
  // Keep the excel row number of every entry: the blank-row filter must not
  // shift the coordinates we report (spacer rows are common in these sheets).
  return rows
    .map((cells, index) => ({ cells, excelRow: index + 1 }))
    .filter(({ cells }) => !cells.every(isBlank));
}
