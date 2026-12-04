use slint::VecModel;

pub use crate::CatalogRow;

pub fn synthetic_catalog(count: usize) -> VecModel<CatalogRow> {
    let model = VecModel::default();

    for index in 0..count {
        let number = index + 1;
        let name = if index % 100 == 0 {
            format!("Galaxy Phone {number}")
        } else {
            format!("Catálogo producto {number}")
        };
        let brand = match index % 5 {
            0 => "Samsung",
            1 => "Apple",
            2 => "Motorola",
            3 => "Xiaomi",
            _ => "Honor",
        };
        let category = match index % 4 {
            0 => "Prepago",
            1 => "Pospago",
            2 => "Accesorios",
            _ => "Planes",
        };
        let status = if index % 7 == 0 { "Revisar" } else { "Activo" };

        model.push(CatalogRow {
            sku: format!("NI-{number:06}").into(),
            name: name.into(),
            brand: brand.to_string().into(),
            category: category.to_string().into(),
            status: status.to_string().into(),
        });
    }

    model
}

pub fn filter_catalog(rows: &[CatalogRow], query: &str) -> Vec<CatalogRow> {
    let normalized = query.trim().to_lowercase();
    if normalized.is_empty() {
        return rows.to_vec();
    }

    rows.iter()
        .filter(|row| {
            [
                row.sku.as_str(),
                row.name.as_str(),
                row.brand.as_str(),
                row.category.as_str(),
                row.status.as_str(),
            ]
            .iter()
            .any(|value| value.to_lowercase().contains(&normalized))
        })
        .cloned()
        .collect()
}
