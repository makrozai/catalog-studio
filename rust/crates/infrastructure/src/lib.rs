pub mod image_cache;
pub mod merge_emit;
pub mod output_path;
mod path_component;
pub mod run_dir;
pub mod update;
pub mod xlsx_read;
pub mod xlsx_template;
pub mod xml_canonical;
pub mod xml_read;
pub mod xml_write;

pub use catalog_domain::ReadError;
pub use image_cache::read_image_cache;
pub use merge_emit::emit_merge_bundle;
pub use output_path::{
    OutputError, OutputPlan, OutputStrategy, ReplaceStash, exists, plan, write_run,
};
pub use run_dir::{RunDirError, RunDirectory};
pub use update::{
    LatestRelease, ReleaseAsset, UpdateError, UpdateTarget, check_for_update, cleanup_stale_update,
    fetch_latest_release, install_target, is_newer, release_page_url, run_update, select_asset,
    sha256_hex, take_update_failure,
};
pub use xlsx_read::CalamineReader;
pub use xlsx_template::XlsxTemplateWriter;
pub use xml_canonical::{CanonicalDocument, CanonicalError, canonicalize, compare};
pub use xml_read::{XmlFileReader, parse_xml};
pub use xml_write::{WriteError, to_xml_string, write_bundle};
