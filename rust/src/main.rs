// Release builds are a GUI app: no console window on double-click.
// Debug builds keep the console so `cargo run`/tests still show output.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    catalog_studio::run().expect("Catalog Studio failed to start");
}
