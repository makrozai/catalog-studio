//! The decision-report contracts for the NI merge.
//!
//! Field names equal the keys of the reference report
//! (`reporte-staging.json`, built by `NI/ni_staging_merge.py:114-119` for
//! master and `:218-220` for sales), so serialization needs no renames and
//! Task 4 can compare our report against the approved one value for value.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Master-half of the decision report. The id lists are sorted exactly where
/// the reference sorts them (`sorted()` or the sorted merge loop); the maps
/// are `BTreeMap` so keys come out ordered regardless of insertion.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasterReport {
    pub solo_staging: Vec<String>,
    pub solo_generado: Vec<String>,
    pub imagenes_de_staging: Vec<String>,
    pub seo_de_staging: Vec<String>,
    pub classification_de_staging: Vec<String>,
    pub online_flag_distinto: Vec<String>,
    pub atributos_de_staging: BTreeMap<String, Vec<String>>,
    pub diferencias_atributos: BTreeMap<String, Vec<String>>,
}

/// Sales-half of the decision report (`NI/ni_staging_merge.py:218-220`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalesReport {
    pub categorias_con_textos_de_staging: Vec<String>,
    pub categorias_de_staging: Vec<String>,
    pub asignaciones_de_staging: Vec<String>,
    pub refinements_distintos: Vec<String>,
    /// pid -> category ids inherited from the baseline (`:270-281`). Values
    /// follow the baseline document order, as the reference appends them.
    pub fallback_staging: BTreeMap<String, Vec<String>>,
    /// category id -> product ids assigned by brand (`:309-312`). Sorted.
    pub marcas: BTreeMap<String, Vec<String>>,
}

/// Counters for the optional artifact merge (Task 5). Exhaustive per artifact:
/// every baseline record is either updated, added, or preserved, so the three
/// numbers explain every output difference (exit-gate line 6).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactReport {
    pub precios_actualizados: u64,
    pub precios_agregados: u64,
    pub precios_preservados: u64,
    pub stock_actualizados: u64,
    pub stock_agregados: u64,
    pub stock_preservados: u64,
}

/// The full decision report stored next to the merged bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeReport {
    pub master: MasterReport,
    pub sales: SalesReport,
    /// Absent (and not serialized) until artifact inputs are supplied, so an
    /// approve-all catalog report matches the approved fixture exactly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts: Option<ArtifactReport>,
}
