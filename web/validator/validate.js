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

function cellOf(row, idx) {
  if (idx === undefined || idx < 0 || idx >= row.length) return "";
  return String(row[idx] ?? "").trim();
}

// A price that contains letters cannot be parsed by the app (it normalizes
// thousand/decimal separators only, so "1.234,56" is fine but "gratis" is not).
function hasLetters(value) {
  return /[A-Za-z]/.test(value);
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

  // Per-tab lists for the clickable totals, plus collectors for the
  // cross-row detail checks (aggregated into warnings after the loop).
  const stats = { products: [], plans: [], categories: [] };
  const categoryCodes = new Set();
  const duplicateSignals = []; // { tab, code, row }
  const priceOrphanSignals = []; // { row, code }
  const parentSignals = []; // { row, parent }
  const nonNumericSignals = []; // { tab, column, row, value }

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

      // Per-tab lists (clickable totals) and detail-check signals.
      if (tab === CANONICAL_TABS[0]) {
        const code = cellOf(row, indexOf.get("ITEM_CODE"));
        if (code) {
          stats.products.push({
            row: excelRow,
            code,
            name: cellOf(row, indexOf.get("NAME")),
            category: cellOf(row, indexOf.get("CATEGORY_CODE")),
          });
          duplicateSignals.push({ tab, code, row: excelRow });
        }
        for (const column of ["LIST_PRICE", "OFFER_PRICE"]) {
          const value = cellOf(row, indexOf.get(column));
          if (value && hasLetters(value)) {
            nonNumericSignals.push({ tab, column, row: excelRow, value });
          }
        }
      } else if (tab === CANONICAL_TABS[1]) {
        const code = cellOf(row, indexOf.get("ITEM_CODE"));
        if (code) {
          stats.plans.push({ row: excelRow, code, name: cellOf(row, indexOf.get("NAME")) });
          duplicateSignals.push({ tab, code, row: excelRow });
        }
        const value = cellOf(row, indexOf.get("LIST_PRICE"));
        if (value && hasLetters(value)) {
          nonNumericSignals.push({ tab, column: "LIST_PRICE", row: excelRow, value });
        }
      } else if (tab === CANONICAL_TABS[2]) {
        const code = cellOf(row, indexOf.get("ITEM_CODE"));
        if (code) priceOrphanSignals.push({ row: excelRow, code });
        for (const column of ["LIST_PRICE", "OFFER_PRICE"]) {
          const value = cellOf(row, indexOf.get(column));
          if (value && hasLetters(value)) {
            nonNumericSignals.push({ tab, column, row: excelRow, value });
          }
        }
      } else if (tab === CANONICAL_TABS[3]) {
        const code = cellOf(row, indexOf.get("CATEGORY_CODE"));
        if (code) {
          stats.categories.push({ row: excelRow, code, name: cellOf(row, indexOf.get("NAME")) });
          categoryCodes.add(code);
        }
        const parent = cellOf(row, indexOf.get("PARENT_CODE"));
        if (parent) parentSignals.push({ row: excelRow, parent });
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

    // Duplicate one-row-per-code codes: the app keeps the first row and
    // drops the rest, so surface them before generation silently loses data.
    const dupGroups = new Map();
    for (const signal of duplicateSignals) {
      if (signal.tab !== tab) continue;
      const rows = dupGroups.get(signal.code) || [];
      rows.push(signal.row);
      dupGroups.set(signal.code, rows);
    }
    const dupEntries = [...dupGroups.entries()].filter(([, rows]) => rows.length > 1);
    if (dupEntries.length > 0) {
      const sample = dupEntries
        .slice(0, 5)
        .map(([code, rows]) => `${code} (filas ${rows.join(", ")})`)
        .join(", ");
      warnings.push(
        finding(
          "warning",
          "DUPLICATE_CODES",
          `${dupEntries.length} código(s) duplicados en "${tab}" — la app conserva la primera fila: ${sample}${dupEntries.length > 5 ? ", …" : ""}.`,
          { tab, count: dupEntries.length },
        ),
      );
    }

    const byColumn = new Map();
    for (const signal of nonNumericSignals) {
      if (signal.tab !== tab) continue;
      const bucket = byColumn.get(signal.column) || { count: 0, rows: [] };
      bucket.count += 1;
      if (bucket.rows.length < 5) bucket.rows.push(signal.row);
      byColumn.set(signal.column, bucket);
    }
    for (const [column, bucket] of byColumn) {
      warnings.push(
        finding(
          "warning",
          "NON_NUMERIC_PRICE",
          `${bucket.count} precio(s) no numéricos en "${tab}" columna "${column}" (filas ${bucket.rows.join(", ")}${bucket.count > bucket.rows.length ? ", …" : ""}).`,
          { tab, column, count: bucket.count, rows: bucket.rows },
        ),
      );
    }
  }

  // Cross-tab detail checks (they need every tab parsed first).
  if (stats.products.length > 0) {
    const productCodes = new Set(stats.products.map((p) => p.code));
    const orphans = priceOrphanSignals.filter((signal) => !productCodes.has(signal.code));
    if (orphans.length > 0) {
      const sample = orphans
        .slice(0, 5)
        .map((o) => `fila ${o.row} → ${o.code}`)
        .join(", ");
      warnings.push(
        finding(
          "warning",
          "ORPHAN_PRICE",
          `${orphans.length} fila(s) de precios sin producto en "price_master_claroni": ${sample}${orphans.length > 5 ? ", …" : ""}.`,
          { count: orphans.length },
        ),
      );
    }
  }

  if (categoryCodes.size > 0) {
    const unknown = stats.products.filter((p) => p.category && !categoryCodes.has(p.category));
    if (unknown.length > 0) {
      const sample = unknown
        .slice(0, 5)
        .map((p) => `${p.code} → ${p.category}`)
        .join(", ");
      warnings.push(
        finding(
          "warning",
          "UNKNOWN_CATEGORY",
          `${unknown.length} producto(s) apuntan a una categoría que no existe en "CATEGORY_SALES": ${sample}${unknown.length > 5 ? ", …" : ""}.`,
          { count: unknown.length },
        ),
      );
    }
    const orphanParents = parentSignals.filter((signal) => !categoryCodes.has(signal.parent));
    if (orphanParents.length > 0) {
      const sample = orphanParents
        .slice(0, 5)
        .map((o) => `fila ${o.row} → ${o.parent}`)
        .join(", ");
      warnings.push(
        finding(
          "warning",
          "ORPHAN_PARENT",
          `${orphanParents.length} categoría(es) con un PARENT_CODE inexistente: ${sample}${orphanParents.length > 5 ? ", …" : ""}.`,
          { count: orphanParents.length },
        ),
      );
    }
  }

  const verdict =
    errors.length > 0 ? "invalid" : warnings.length > 0 ? "ok_with_warnings" : "ok";

  return {
    country,
    ok: errors.length === 0,
    verdict,
    errors,
    warnings,
    infos,
    stats,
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
