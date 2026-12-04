fn main() {
    slint_build::compile(".").expect("failed to compile the Slint UI");

    // Windows: embed the brand icon as a PE resource so the .exe shows it
    // in Explorer, shortcuts and the taskbar. Native builds only — CI
    // builds per OS and never cross-compiles.
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/brand/catalog-studio.ico")
        .compile()
        .expect("failed to embed the Windows icon resource");
}
