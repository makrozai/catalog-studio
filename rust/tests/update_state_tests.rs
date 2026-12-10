//! Update-state wiring (specs S1, S4 and S7 of
//! odd/tasks/app-auto-update.md): the shell must expose the exact version
//! the update check compares against, and the dialog must start hidden so
//! no update is ever announced before a check actually found one.

use catalog_studio::UpdateState;
use slint::ComponentHandle;

#[test]
fn the_shell_reports_its_package_version_and_hides_the_dialog_by_default() {
    let ui = catalog_studio::ui().expect("window constructs");
    let update = ui.global::<UpdateState>();

    assert_eq!(
        update.get_current_version().to_string(),
        env!("CARGO_PKG_VERSION"),
        "the shown version must be the package version the check compares against"
    );
    assert!(
        !update.get_available(),
        "the update dialog must stay hidden until a check finds a newer release"
    );
    assert!(
        !update.get_busy(),
        "no check or update may run before the user or the startup timer asks"
    );
    assert!(
        update.get_status().is_empty(),
        "no status may be shown before any check"
    );

    // What a successful check writes: only then does the dialog condition
    // (`available && !dismissed`) become true.
    update.set_latest_version("v9.9.9".into());
    update.set_available(true);
    assert_eq!(update.get_latest_version().to_string(), "v9.9.9");
    assert!(update.get_available());

    // "Más tarde" hides it again until the next finding re-arms it.
    update.set_dismissed(true);
    update.set_dismissed(false);
    assert!(update.get_available());
}
