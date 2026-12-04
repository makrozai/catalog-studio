use catalog_countries::ni_rules;
use catalog_domain::{ProductRow, is_empty};

/// One emitted `<custom-attribute>` payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeValue {
    Text(String),
    Bool(bool),
    List(Vec<String>),
    BareTag,
}

/// Collects every custom attribute for a row in the reference's emission
/// order: five independent passes over the worksheet columns
/// (`ATTR`, `CEN`, `DESCRIPCION`, `PLAN`, `HOGAR`) from
/// `NI/ni_core_master_sales.py:633-761`.
///
/// The trailing `cenDataSheet` attribute is appended by the master builder,
/// not here, because it does not come from a column.
pub fn collect_attributes(row: &ProductRow) -> Vec<(String, AttributeValue)> {
    let mut attributes = Vec::new();

    for prefix in ni_rules::ATTR_PREFIXES {
        for column in &row.columns {
            if !column.starts_with(prefix) {
                continue;
            }
            let id = column.to_lowercase();
            if ni_rules::SKIP_ATTRIBUTES.contains(&id.as_str()) {
                continue;
            }
            if is_empty(row.get(column)) {
                attributes.push((id, AttributeValue::BareTag));
                continue;
            }
            let mut value = row.get(column).to_string();
            if matches!(
                id.as_str(),
                "cen_modality" | "attr_conf_modalidad" | "attr_conf_tipoproducto"
            ) {
                value = value.trim().to_string();
            }
            value = map_attr_value(&id, &value);
            attributes.push((id, AttributeValue::Text(value)));
        }
    }

    for prefix in ni_rules::CEN_PREFIXES {
        for column in &row.columns {
            if !column.starts_with(prefix) {
                continue;
            }
            let mut id = column.clone();
            if id == "c_cen_esim_support" {
                id = "cen_esim_support".to_string();
            }
            if ni_rules::SUPPRESSED_CEN.contains(&id.as_str()) {
                continue;
            }
            if is_empty(row.get(column)) {
                attributes.push((id, AttributeValue::BareTag));
                continue;
            }
            let value = row.get(column);
            if ni_rules::LIST_ATTRIBUTES.contains(&id.as_str()) {
                attributes.push((id, AttributeValue::List(split_list(value))));
            } else if ni_rules::BOOLEAN_ATTRIBUTES.contains(&id.as_str()) {
                attributes.push((id, AttributeValue::Bool(is_yes(value))));
            } else {
                attributes.push((id, AttributeValue::Text(value.to_string())));
            }
        }
    }

    for prefix in ni_rules::DESCRIPCION_PREFIXES {
        for column in &row.columns {
            if !column.starts_with(prefix) {
                continue;
            }
            let id = column.to_lowercase();
            if is_empty(row.get(column)) {
                attributes.push((id, AttributeValue::BareTag));
            } else {
                attributes.push((id, AttributeValue::Text(row.get(column).to_string())));
            }
        }
    }

    for prefix_group in [ni_rules::PLAN_PREFIXES, ni_rules::HOGAR_PREFIXES] {
        for prefix in prefix_group {
            for column in &row.columns {
                if !column.starts_with(prefix) {
                    continue;
                }
                let id = column.to_lowercase();
                if is_empty(row.get(column)) {
                    attributes.push((id, AttributeValue::BareTag));
                    continue;
                }
                let value = row.get(column);
                if ni_rules::LIST_ATTRIBUTES.contains(&id.as_str()) {
                    attributes.push((id, AttributeValue::List(split_list(value))));
                } else {
                    attributes.push((id, AttributeValue::Text(value.to_string())));
                }
            }
        }
    }

    attributes
}

/// Code maps from `NI/ni_core_master_sales.py:655-685`. Values reaching this
/// point are already trimmed for the three mapped ids.
fn map_attr_value(id: &str, value: &str) -> String {
    match id {
        "cen_modality" => match value {
            "PREPAGO" => "Prepago".to_string(),
            "POSPAGO" => "Postpago".to_string(),
            other => other.to_string(),
        },
        "attr_conf_modalidad" => match value {
            "Prepago" => "PREPAGO".to_string(),
            "Postpago" => "POSTPAGO".to_string(),
            "Prepago y Postpago" => "PREPAGOPOSTPAGO".to_string(),
            "Planes postpago con equipo" => "PLANCONEQUIPO".to_string(),
            "Planes postpago sin equipo" => "PLANSINEQUIPO".to_string(),
            "Plan con y sin equipo" => "PLANCONEQUIPOPLANSINEQUIPO".to_string(),
            "Avanzado" => "AVANZADO".to_string(),
            "Avanzado HD" => "AVANZADOHD".to_string(),
            "Avanzado HD Plus" => "AVANZADOHDPLUS".to_string(),
            other => other.to_string(),
        },
        "attr_conf_tipoproducto" => match value {
            "OTRO" => "ACCESORIOS".to_string(),
            other => other.to_string(),
        },
        _ => value.to_string(),
    }
}

/// `convert_boolean_support` at `NI/ni_core_master_sales.py:347`: only the
/// literal `yes` (any case, trimmed) becomes `true`; everything else is false.
fn is_yes(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("yes")
}

/// Splits a list attribute the way `convert_values_custom_attribute` does at
/// `NI/ni_core_master_sales.py:302`: a `-` or `•` starts a new item when it is
/// at the start of the value, right after a newline, or after any whitespace —
/// so `Wi-Fi` and `Octa-Core` stay whole while `a - b` splits.
fn split_list(value: &str) -> Vec<String> {
    let characters: Vec<char> = value.chars().collect();
    let mut segments = Vec::new();
    let mut start = 0;

    for position in 0..characters.len() {
        let is_bullet = characters[position] == '-' || characters[position] == '•';
        let follows_break = position == 0 || characters[position - 1].is_whitespace();
        if is_bullet && follows_break {
            segments.push(characters[start..position].iter().collect::<String>());
            start = position + 1;
        }
    }
    segments.push(characters[start..].iter().collect::<String>());

    segments
        .into_iter()
        .map(|segment| segment.trim().to_string())
        .filter(|segment| !segment.is_empty())
        .collect()
}
