import { validate } from "./validate.js";

const countryButtons = document.querySelectorAll("#country button");
const fileInput = document.querySelector("#file");
const fileName = document.querySelector("#file-name");
const report = document.querySelector("#report");

let country = "NI";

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
    report.append(render(result));
  } catch (error) {
    if (run !== validationRun) return;
    report.append(
      statusCard(
        false,
        "No se pudo leer el archivo",
        `XLSX inválido o dañado: ${error.message ?? error}`,
        [],
        [],
        [],
      ),
    );
  }
}

function render(result) {
  if (result.ok) {
    return statusCard(
      true,
      "VERIFICADO OK",
      `El archivo tiene el formato correcto para generar en ${result.country}: las 4 pestañas canónicas y sus columnas requeridas están presentes.`,
      result.warnings,
      result.infos,
      [],
    );
  }
  return statusCard(
    false,
    "REPORTE DE MAL FORMATO",
    `${result.errors.length} error(es) impiden usar este XLSX en la app.`,
    result.warnings,
    result.infos,
    result.errors,
  );
}

function statusCard(ok, title, message, warnings, infos, errors) {
  const card = document.createElement("section");
  card.className = `status ${ok ? "ok" : "bad"}`;

  const heading = document.createElement("h2");
  heading.textContent = title;
  const paragraph = document.createElement("p");
  paragraph.textContent = message;
  card.append(heading, paragraph);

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

function findingsList(label, findings, severityClass) {
  const wrapper = document.createElement("div");
  const title = document.createElement("h2");
  title.textContent = `${label} (${findings.length})`;
  title.style.fontSize = "14px";
  const list = document.createElement("ul");
  list.className = "findings";

  // Cap very long lists; the full count stays visible in the heading.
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
