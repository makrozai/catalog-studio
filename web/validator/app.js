import { validate } from "./validate.js";

const countryButtons = document.querySelectorAll("#country button");
const fileInput = document.querySelector("#file");
const fileName = document.querySelector("#file-name");
const report = document.querySelector("#report");

let country = "NI";
let lastResult = null;
let browser = null; // null | "products" | "plans" | "categories"
let browserQuery = "";

const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const LIST_META = {
  products: { title: "Productos cargados", icon: "box", color: "#b342e8" },
  plans: { title: "Planes cargados", icon: "doc", color: "#4d96ff" },
  categories: { title: "Categorías cargadas", icon: "folder", color: "#34c759" },
};

const LIST_COLUMNS = {
  products: [
    ["row", "Fila"],
    ["code", "Código"],
    ["name", "Nombre"],
    ["category", "Categoría"],
  ],
  plans: [
    ["row", "Fila"],
    ["code", "Código"],
    ["name", "Nombre"],
  ],
  categories: [
    ["row", "Fila"],
    ["code", "Código"],
    ["name", "Nombre"],
  ],
};

const ICONS = {
  box: '<svg viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 8l-9-5-9 5v8l9 5 9-5V8z"/><path d="M3 8l9 5 9-5"/><path d="M12 13v8"/></svg>',
  doc: '<svg viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M7 3h7l4 4v14H7z"/><path d="M14 3v4h4"/><path d="M10 12h5M10 16h5"/></svg>',
  folder:
    '<svg viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h6l2 2h10v12H3z"/></svg>',
};

for (const button of countryButtons) {
  button.addEventListener("click", () => {
    country = button.dataset.country;
    for (const other of countryButtons) {
      other.classList.toggle("active", other === button);
    }
    if (fileInput.files.length > 0) {
      validateFile(fileInput.files[0]);
    }
  });
}

fileInput.addEventListener("change", () => {
  const file = fileInput.files[0];
  if (!file) {
    fileName.textContent = "Ningún archivo seleccionado";
    lastResult = null;
    browser = null;
    report.replaceChildren();
    return;
  }
  fileName.textContent = file.name;
  validateFile(file);
});

let validationRun = 0;

async function validateFile(file) {
  const run = ++validationRun;
  report.replaceChildren();
  try {
    const buffer = await file.arrayBuffer();
    const workbook = window.XLSX.read(buffer, { type: "array" });
    const result = validate(workbook, country);
    if (run !== validationRun) return; // a newer selection already rendered
    lastResult = result;
    browser = null;
    browserQuery = "";
    report.append(render(result));
  } catch (error) {
    if (run !== validationRun) return;
    lastResult = null;
    browser = null;
    report.append(
      statusCard(
        { verdict: "invalid", errors: [{ message: `XLSX inválido o dañado: ${error.message ?? error}` }], warnings: [], infos: [], stats: emptyStats() },
        true,
      ),
    );
  }
}

function emptyStats() {
  return { products: [], plans: [], categories: [] };
}

function refresh() {
  if (!lastResult) return;
  report.replaceChildren(render(lastResult));
}

function render(result) {
  const fragment = document.createDocumentFragment();
  fragment.append(statusCard(result));
  if (result.stats.products.length > 0) {
    fragment.append(categoryChart(result.stats));
  }
  if (browser) {
    fragment.append(browserCard(result.stats));
  }
  return fragment;
}

// ---------------------------------------------------------------- verdict

function statusCard(result, parseFailed = false) {
  const { verdict, errors, warnings, infos, stats } = result;
  const card = document.createElement("section");
  card.className = `status ${verdict === "ok" ? "ok" : verdict === "ok_with_warnings" ? "warn" : "bad"}`;

  const heading = document.createElement("h2");
  const message = document.createElement("p");

  if (parseFailed) {
    heading.textContent = "No se pudo leer el archivo";
    message.textContent = errors[0]?.message ?? "XLSX inválido o dañado.";
  } else if (verdict === "invalid") {
    heading.textContent = "✗ REPORTE DE MAL FORMATO";
    message.textContent = `${errors.length} error(es) impiden usar este XLSX en la app (${country}).`;
  } else if (verdict === "ok_with_warnings") {
    heading.textContent = "⚠ OK CON AVISOS";
    message.textContent = `Formato válido para ${country}, con ${warnings.length} aviso(s): revisalos antes de generar.`;
  } else {
    heading.textContent = "✓ VERIFICADO OK";
    message.textContent = `El archivo tiene el formato correcto para generar en ${country}: las 4 pestañas canónicas y sus columnas requeridas, sin avisos.`;
  }
  card.append(heading, message);

  if (!parseFailed) {
    card.append(statsChips(stats));
  }
  if (errors.length > 0) {
    card.append(findingsList("Errores", errors, "sev-error"));
  }
  if (warnings.length > 0) {
    card.append(findingsList("Avisos", warnings, "sev-warning"));
  }
  if (infos.length > 0) {
    card.append(findingsList("Informativo", infos, "sev-info"));
  }
  return card;
}

// ------------------------------------------------------------------ chips

function statsChips(stats) {
  const row = document.createElement("div");
  row.className = "chips";
  const specs = [
    ["products", "Productos"],
    ["plans", "Planes"],
    ["categories", "Categorías"],
  ];
  for (const [key, label] of specs) {
    const meta = LIST_META[key];
    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = `chip${browser === key ? " active" : ""}`;
    chip.setAttribute("aria-pressed", browser === key ? "true" : "false");
    chip.innerHTML = `<span class="tile" style="background:${meta.color}">${ICONS[meta.icon]}</span><span class="chip-text"><b class="num" data-target="${stats[key].length}">0</b><span class="chip-label">${label}</span></span>`;
    chip.addEventListener("click", () => {
      browser = browser === key ? null : key;
      browserQuery = "";
      refresh();
    });
    row.append(chip);
  }
  return row;
}

function animateCounts(root) {
  for (const element of root.querySelectorAll(".num")) {
    const target = Number(element.dataset.target ?? "0");
    if (reduceMotion || target === 0) {
      element.textContent = String(target);
      continue;
    }
    const duration = 700;
    const start = performance.now();
    const step = (now) => {
      const t = Math.min(1, (now - start) / duration);
      const eased = 1 - Math.pow(1 - t, 3);
      element.textContent = String(Math.round(target * eased));
      if (t < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }
}

// ------------------------------------------------------------------ chart

function categoryChart(stats) {
  const counts = new Map();
  for (const product of stats.products) {
    if (!product.category) continue;
    counts.set(product.category, (counts.get(product.category) ?? 0) + 1);
  }
  const top = [...counts.entries()].sort((a, b) => b[1] - a[1]).slice(0, 10);
  if (top.length === 0) return document.createTextNode("");

  const max = top[0][1];
  const card = document.createElement("section");
  card.className = "card chart-card";
  const title = document.createElement("h2");
  title.textContent = "Distribución de productos por categoría";
  card.append(title);

  for (const [name, count] of top) {
    const rowEl = document.createElement("div");
    rowEl.className = "bar-row";
    const pct = Math.max(4, Math.round((count / max) * 100));
    rowEl.innerHTML = `<span class="bar-label"></span><span class="bar-track"><span class="bar-fill" data-pct="${pct}"></span></span><span class="bar-count">${count}</span>`;
    rowEl.querySelector(".bar-label").textContent = name;
    card.append(rowEl);
  }
  return card;
}

function animateBars(root) {
  const fills = [...root.querySelectorAll(".bar-fill")];
  if (reduceMotion) {
    for (const fill of fills) fill.style.width = `${fill.dataset.pct}%`;
    return;
  }
  requestAnimationFrame(() => {
    for (const fill of fills) fill.style.width = `${fill.dataset.pct}%`;
  });
}

// ---------------------------------------------------------------- browser

function browserCard(stats) {
  const meta = LIST_META[browser];
  const rows = stats[browser];
  const card = document.createElement("section");
  card.className = "card browser-card";

  const head = document.createElement("div");
  head.className = "browser-head";
  const title = document.createElement("h2");
  title.innerHTML = `<span class="tile small" style="background:${meta.color}">${ICONS[meta.icon]}</span> ${meta.title} <span class="count-badge">${rows.length}</span>`;
  const close = document.createElement("button");
  close.type = "button";
  close.className = "browser-close";
  close.textContent = "Cerrar";
  close.addEventListener("click", () => {
    browser = null;
    browserQuery = "";
    refresh();
  });
  head.append(title, close);
  card.append(head);

  const search = document.createElement("input");
  search.type = "search";
  search.className = "browser-search";
  search.placeholder = "Buscar por código o nombre…";
  search.value = browserQuery;
  search.addEventListener("input", () => {
    browserQuery = search.value;
    renderBrowserRows(card, rows);
  });
  card.append(search);

  const holder = document.createElement("div");
  holder.className = "browser-table";
  card.append(holder);
  renderBrowserRows(card, rows);
  return card;
}

function renderBrowserRows(card, rows) {
  const holder = card.querySelector(".browser-table");
  const query = browserQuery.trim().toLowerCase();
  const filtered = query
    ? rows.filter((row) =>
        [row.code, row.name, row.category]
          .filter(Boolean)
          .some((value) => value.toLowerCase().includes(query)),
      )
    : rows;
  const columns = LIST_COLUMNS[browser];
  const cap = 2000;
  const shown = filtered.slice(0, cap);

  const table = document.createElement("table");
  const thead = document.createElement("thead");
  const headRow = document.createElement("tr");
  for (const [, label] of columns) {
    const th = document.createElement("th");
    th.textContent = label;
    headRow.append(th);
  }
  thead.append(headRow);
  table.append(thead);

  const tbody = document.createElement("tbody");
  for (const row of shown) {
    const tr = document.createElement("tr");
    for (const [key] of columns) {
      const td = document.createElement("td");
      if (key === "row") td.className = "mono dim";
      else if (key === "code") td.className = "mono";
      td.textContent = row[key] ?? "";
      tr.append(td);
    }
    tbody.append(tr);
  }
  table.append(tbody);
  holder.replaceChildren(table);

  const note = document.createElement("p");
  note.className = "browser-note";
  note.textContent =
    filtered.length > cap
      ? `Mostrando ${cap} de ${filtered.length} filas — usá la búsqueda para acotar.`
      : `${filtered.length} fila(s).`;
  holder.append(note);
}

// --------------------------------------------------------------- findings

function findingsList(label, findings, severityClass) {
  const wrapper = document.createElement("div");
  const title = document.createElement("h2");
  title.textContent = `${label} (${findings.length})`;
  title.style.fontSize = "14px";
  const list = document.createElement("ul");
  list.className = "findings";

  for (const finding of findings.slice(0, 200)) {
    const item = document.createElement("li");
    const code = document.createElement("span");
    code.className = "code";
    code.textContent = finding.code;
    const where = document.createElement("span");
    where.className = "where";
    const parts = [];
    if (finding.tab) parts.push(`pestaña "${finding.tab}"`);
    if (finding.row) parts.push(`fila ${finding.row}`);
    if (finding.column) parts.push(`columna ${finding.column}`);
    where.textContent = parts.length > 0 ? ` — ${parts.join(" · ")}` : "";
    const text = document.createTextNode(` ${finding.message}`);
    item.className = severityClass;
    item.append(code, where, text);
    list.append(item);
  }
  if (findings.length > 200) {
    const more = document.createElement("li");
    more.className = severityClass;
    more.textContent = `… y ${findings.length - 200} hallazgo(s) más.`;
    list.append(more);
  }
  wrapper.append(title, list);
  return wrapper;
}

// Development harness: lets a static demo page drive the real renderer
// (used by the offline visual probe; harmless in production).
export function seed(result) {
  lastResult = result;
  country = result.country;
  browser = null;
  browserQuery = "";
  return render(result);
}

// ------------------------------------------------------------------ hooks

// The report is rebuilt wholesale on chip/close clicks; count-up and bar
// animations run right after each rebuild.
const observer = new MutationObserver(() => {
  animateCounts(report);
  animateBars(report);
});
observer.observe(report, { childList: true });
