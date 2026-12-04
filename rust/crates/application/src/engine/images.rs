//! Image groups for the master catalog, ported from
//! `legacy/HN/hn_core_master_sales.py:96-227`.
//!
//! Two modes, exactly like the reference: with verification data
//! ([`ImageExistence`], the cache of `IMAGE_CHECK_BASE_URL` probes) the groups
//! link the images that were proven to exist; without it the builder follows
//! the NI convention and emits no color group — the reference's own offline
//! path (`hn_core_master_sales.py:168-169` and `:207`, `IMAGE_CHECK_BASE_URL`
//! unset). No code here performs network I/O: existence is data.

use catalog_domain::{ProductRow, XmlNode, is_empty};
use std::collections::{HashMap, HashSet};

/// `MAX_IMAGENES_POR_COLOR` (`legacy/HN/hn_core_master_sales.py:139`): how many
/// images of one folder are probed per view type before stopping.
pub const MAX_IMAGENES_POR_COLOR: usize = 8;

/// `TAMANO_POR_VISTA_COLOR` (`legacy/HN/hn_core_master_sales.py:97`): the file size
/// each view type uses inside the per-color groups. Insertion order is the
/// order the reference iterates the views when building them (`:210`) and the
/// emission order of the groups (`:218`).
pub const TAMANO_POR_VISTA_COLOR: [(&str, &str); 3] = [
    ("large", "1000x1000"),
    ("medium", "640x480"),
    ("small", "312x400"),
];

/// The image paths a verification run proved to exist: the on-disk cache of
/// `IMAGE_CHECK_BASE_URL` probes (`legacy/HN/hn_core_master_sales.py:101-133`),
/// keeping only the `true` entries — `imagen_existe` is `bool(cache.get(path))`
/// (`:132-133`), so `false` and absent behave identically.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImageExistence {
    existing: HashSet<String>,
}

impl ImageExistence {
    /// From a cache file's `path -> exists` entries, keeping the `true` ones.
    pub fn from_cache(cache: HashMap<String, bool>) -> Self {
        Self {
            existing: cache
                .into_iter()
                .filter(|(_, exists)| *exists)
                .map(|(path, _)| path)
                .collect(),
        }
    }

    /// Whether verification proved `path` to exist (`imagen_existe`,
    /// `legacy/HN/hn_core_master_sales.py:132-133`).
    pub fn contains(&self, path: &str) -> bool {
        self.existing.contains(path)
    }
}

/// `candidatas_generales` (`legacy/HN/hn_core_master_sales.py:157-161`): the NI
/// convention for the general group — large gets `_1.._3_312x400`, every
/// other view gets `_1_210x180`.
pub fn candidatas_generales(folder: &str, view: &str) -> Vec<String> {
    if view == "large" {
        (1..=3)
            .map(|index| format!("{folder}/{folder}_{index}_312x400.jpg"))
            .collect()
    } else {
        vec![format!("{folder}/{folder}_1_210x180.jpg")]
    }
}

/// `rutas_generales` (`legacy/HN/hn_core_master_sales.py:163-180`): with
/// verification data the existing `<folder>_<k>_312x400.jpg` prefix (k=1 up
/// to the first missing one, the SAME list for small, medium and large, `:167`
///), falling back to the convention when none exists (`:178-180`).
pub fn rutas_generales(folder: &str, view: &str, existence: &ImageExistence) -> Vec<String> {
    let existentes: Vec<String> = (1..=MAX_IMAGENES_POR_COLOR)
        .map(|index| format!("{folder}/{folder}_{index}_312x400.jpg"))
        .take_while(|path| existence.contains(path))
        .collect();
    if existentes.is_empty() {
        candidatas_generales(folder, view)
    } else {
        existentes
    }
}

/// `imagenes_de_color` (`legacy/HN/hn_core_master_sales.py:135-144`): the existing
/// `<carpeta>/<carpeta>_<k>_<tamano>.jpg` of `view`, k=1 up to the first
/// missing one.
pub fn imagenes_de_color(folder: &str, view: &str, existence: &ImageExistence) -> Vec<String> {
    let Some(size) = TAMANO_POR_VISTA_COLOR
        .iter()
        .find(|(name, _)| *name == view)
        .map(|(_, size)| *size)
    else {
        return Vec::new();
    };
    (1..=MAX_IMAGENES_POR_COLOR)
        .map(|index| format!("{folder}/{folder}_{index}_{size}.jpg"))
        .take_while(|path| existence.contains(path))
        .collect()
}

/// `carpeta_por_color` (`legacy/HN/hn_core_master_sales.py:146-155`): for each
/// non-empty `DEF_COLOR` the folder of its first variant (that `ITEM_CODE` is
/// the folder the NI export picks), in first-seen order — the dict insertion
/// order the reference iterates.
pub fn carpeta_por_color(children: &[ProductRow]) -> Vec<(String, String)> {
    let mut carpetas: Vec<(String, String)> = Vec::new();
    for child in children {
        let color = child.get("DEF_COLOR");
        if is_empty(color) {
            continue;
        }
        if carpetas.iter().any(|(seen, _)| seen == color) {
            continue;
        }
        carpetas.push((color.to_string(), child.get("ITEM_CODE").to_string()));
    }
    carpetas
}

/// `add_product_images` (`legacy/HN/hn_core_master_sales.py:196-227`): for each view
/// in `[large, medium, small]` one general group first (`:218-221`), then one
/// group per color that has verified images, each prefixed by its
/// `<variation attribute-id="cen_color">` element (`:223-227`).
///
/// `existence: None` is the reference's offline path: general groups follow
/// the NI convention and no color group is built (`:168-169`, `:207`) —
/// exactly the output NI ships today.
pub fn add_images(
    product: &mut XmlNode,
    folder: &str,
    children: &[ProductRow],
    existence: Option<&ImageExistence>,
) {
    // Colors are gathered per view in first-seen folder order; a color whose
    // list is empty for a view is skipped there (`hn_core_master_sales.py:212`).
    let mut color_groups: Vec<Vec<(String, Vec<String>)>> =
        TAMANO_POR_VISTA_COLOR.iter().map(|_| Vec::new()).collect();
    if let Some(existence) = existence {
        for (color, carpeta) in carpeta_por_color(children) {
            for (index, (view, _)) in TAMANO_POR_VISTA_COLOR.iter().enumerate() {
                let paths = imagenes_de_color(&carpeta, view, existence);
                if !paths.is_empty() {
                    color_groups[index].push((color.clone(), paths));
                }
            }
        }
    }

    let mut images = XmlNode::new("images");
    for (index, (view, _)) in TAMANO_POR_VISTA_COLOR.iter().enumerate() {
        let mut group = XmlNode::new("image-group");
        group.attr("view-type", *view);
        let general = match existence {
            Some(existence) => rutas_generales(folder, view, existence),
            None => candidatas_generales(folder, view),
        };
        for path in general {
            let mut image = XmlNode::new("image");
            image.attr("path", path);
            group.child(image);
        }
        images.child(group);

        for (color, paths) in &color_groups[index] {
            let mut color_group = XmlNode::new("image-group");
            color_group.attr("view-type", *view);
            let mut variation = XmlNode::new("variation");
            variation.attr("attribute-id", "cen_color");
            variation.attr("value", color);
            color_group.child(variation);
            for path in paths {
                let mut image = XmlNode::new("image");
                image.attr("path", path);
                color_group.child(image);
            }
            images.child(color_group);
        }
    }
    product.child(images);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn child(item_code: &str, color: &str) -> ProductRow {
        let headers = vec!["ITEM_CODE".to_string(), "DEF_COLOR".to_string()];
        let cells = vec![item_code.to_string(), color.to_string()];
        ProductRow::from_cells(&headers, &cells)
    }

    fn existence_with(paths: &[&str]) -> ImageExistence {
        ImageExistence::from_cache(
            paths
                .iter()
                .map(|path| (path.to_string(), true))
                .collect::<HashMap<String, bool>>(),
        )
    }

    fn attr<'a>(node: &'a XmlNode, key: &str) -> &'a str {
        node.attributes
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .unwrap_or("")
    }

    fn image_paths(group: &XmlNode) -> Vec<&str> {
        group
            .children
            .iter()
            .filter(|child| child.name == "image")
            .map(|child| attr(child, "path"))
            .collect()
    }

    fn prefixed(folder: &str, view_size: &str, count: usize) -> Vec<String> {
        (1..=count)
            .map(|index| format!("{folder}/{folder}_{index}_{view_size}.jpg"))
            .collect()
    }

    #[test]
    fn from_cache_keeps_only_the_true_entries() {
        let mut cache = HashMap::new();
        cache.insert("a.jpg".to_string(), true);
        cache.insert("b.jpg".to_string(), false);
        let existence = ImageExistence::from_cache(cache);
        assert!(existence.contains("a.jpg"));
        // `imagen_existe` reads false and absent the same way.
        assert!(!existence.contains("b.jpg"));
        assert!(!existence.contains("c.jpg"));
    }

    #[test]
    fn candidatas_generales_follows_the_ni_convention_per_view() {
        assert_eq!(
            candidatas_generales("F", "large"),
            prefixed("F", "312x400", 3),
            "large candidates are _1.._3_312x400"
        );
        assert_eq!(
            candidatas_generales("F", "medium"),
            vec!["F/F_1_210x180.jpg".to_string()],
            "medium candidates are _1_210x180"
        );
        assert_eq!(
            candidatas_generales("F", "small"),
            vec!["F/F_1_210x180.jpg".to_string()],
            "small candidates are _1_210x180"
        );
    }

    #[test]
    fn imagenes_de_color_stops_at_the_first_missing_image() {
        // _7 is missing while _8 exists: the list must stop at the hole.
        let mut cache = HashMap::new();
        for index in [1, 2, 3, 4, 5, 6, 8] {
            cache.insert(format!("F/F_{index}_1000x1000.jpg"), true);
        }
        let existence = ImageExistence::from_cache(cache);

        assert_eq!(
            imagenes_de_color("F", "large", &existence),
            prefixed("F", "1000x1000", 6),
            "the prefix stops at the first missing image (_7), ignoring _8"
        );
        // Each view probes its own size: no _640x480 exists here.
        assert!(imagenes_de_color("F", "medium", &existence).is_empty());
    }

    #[test]
    fn rutas_generales_returns_the_verified_prefix_for_every_view_and_falls_back() {
        let existence = existence_with(&[
            "F/F_1_312x400.jpg",
            "F/F_2_312x400.jpg",
            "F/F_3_312x400.jpg",
            "F/F_4_312x400.jpg",
            "F/F_5_312x400.jpg",
        ]);
        let expected = prefixed("F", "312x400", 5);
        for view in ["large", "medium", "small"] {
            assert_eq!(
                rutas_generales("F", view, &existence),
                expected,
                "the verified list is the same for every view (:167)"
            );
        }
        // No verified image at all -> the convention for that view (:178-180).
        let empty = existence_with(&[]);
        assert_eq!(
            rutas_generales("F", "large", &empty),
            candidatas_generales("F", "large")
        );
        assert_eq!(
            rutas_generales("F", "medium", &empty),
            candidatas_generales("F", "medium")
        );
    }

    #[test]
    fn carpeta_por_color_maps_each_color_to_its_first_variant_folder() {
        let children = vec![
            child("C1", "Negro"),
            child("C2", "Negro"),
            child("C3", "vacio"),
            child("C4", "Azul"),
        ];
        assert_eq!(
            carpeta_por_color(&children),
            vec![
                ("Negro".to_string(), "C1".to_string()),
                ("Azul".to_string(), "C4".to_string()),
            ],
            "first ITEM_CODE per non-empty DEF_COLOR, in first-seen order"
        );
        // A sheet without the column yields no color folders.
        let headerless = vec![ProductRow::from_cells(
            &["ITEM_CODE".to_string()],
            &["C1".to_string()],
        )];
        assert!(carpeta_por_color(&headerless).is_empty());
    }

    #[test]
    fn add_images_without_existence_emits_only_the_convention_groups() {
        let children = vec![child("C1", "Negro"), child("C2", "Azul")];
        let mut product = XmlNode::new("product");
        add_images(&mut product, "C1", &children, None);

        assert_eq!(product.children.len(), 1);
        let images = &product.children[0];
        assert_eq!(images.name, "images");
        assert_eq!(
            images
                .children
                .iter()
                .map(|group| attr(group, "view-type"))
                .collect::<Vec<_>>(),
            vec!["large", "medium", "small"],
            "one general group per view, no color group"
        );
        assert_eq!(
            image_paths(&images.children[0]),
            prefixed("C1", "312x400", 3)
        );
        assert_eq!(
            image_paths(&images.children[1]),
            vec!["C1/C1_1_210x180.jpg"]
        );
        assert_eq!(
            image_paths(&images.children[2]),
            vec!["C1/C1_1_210x180.jpg"]
        );
        assert!(
            images
                .children
                .iter()
                .all(|group| group.children.iter().all(|c| c.name != "variation")),
            "no variation element without verification data"
        );
    }

    #[test]
    fn add_images_orders_general_before_color_groups_with_the_variation_element() {
        let children = vec![child("C1", "Negro"), child("C2", "Azul")];
        let existence = existence_with(&[
            // General folder (first variant): verified prefix _1.._5, hole at _6.
            "C1/C1_1_312x400.jpg",
            "C1/C1_2_312x400.jpg",
            "C1/C1_3_312x400.jpg",
            "C1/C1_4_312x400.jpg",
            "C1/C1_5_312x400.jpg",
            // Negro folder (C1) in every view size.
            "C1/C1_1_1000x1000.jpg",
            "C1/C1_2_1000x1000.jpg",
            "C1/C1_3_1000x1000.jpg",
            "C1/C1_4_1000x1000.jpg",
            "C1/C1_5_1000x1000.jpg",
            "C1/C1_1_640x480.jpg",
            "C1/C1_2_640x480.jpg",
            "C1/C1_3_640x480.jpg",
            "C1/C1_4_640x480.jpg",
            "C1/C1_5_640x480.jpg",
            // Azul folder (C2): one large image only.
            "C2/C2_1_1000x1000.jpg",
        ]);

        let mut product = XmlNode::new("product");
        add_images(&mut product, "C1", &children, Some(&existence));
        let images = &product.children[0];
        assert_eq!(images.name, "images");

        let views: Vec<&str> = images
            .children
            .iter()
            .map(|group| attr(group, "view-type"))
            .collect();
        assert_eq!(
            views,
            vec![
                "large", "large", "large", "medium", "medium", "small", "small"
            ],
            "per view: general group first, then its color groups in child order"
        );

        // General groups carry the same verified _312x400 list for every view.
        for index in [0usize, 3, 5] {
            assert_eq!(
                image_paths(&images.children[index]),
                prefixed("C1", "312x400", 5),
                "general group {index}"
            );
        }

        // Color groups start with the variation element, then their images.
        let negro_large = &images.children[1];
        assert_eq!(negro_large.children[0].name, "variation");
        assert_eq!(
            negro_large.children[0].attributes,
            vec![
                ("attribute-id".to_string(), "cen_color".to_string()),
                ("value".to_string(), "Negro".to_string())
            ]
        );
        assert_eq!(
            image_paths(negro_large),
            prefixed("C1", "1000x1000", 5),
            "large color images use 1000x1000"
        );

        let azul_large = &images.children[2];
        assert_eq!(attr(&azul_large.children[0], "value"), "Azul");
        assert_eq!(image_paths(azul_large), vec!["C2/C2_1_1000x1000.jpg"]);

        assert_eq!(
            image_paths(&images.children[4]),
            prefixed("C1", "640x480", 5),
            "medium color images use 640x480"
        );
        assert_eq!(
            image_paths(&images.children[6]),
            prefixed("C1", "312x400", 5),
            "small color images use 312x400"
        );
        // Azul has no medium/small image, so only Negro's groups exist there:
        // the medium color group carries the Negro variation (:214 keeps a
        // color out of a view when its list is empty).
        assert_eq!(attr(&images.children[4].children[0], "value"), "Negro");
        assert_eq!(attr(&images.children[6].children[0], "value"), "Negro");
    }
}
