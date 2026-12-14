//! Update-state wiring (specs S1, S4 and S7 of
//! odd/tasks/app-auto-update.md): the shell must expose the exact version
//! the update check compares against, the dialog must start hidden so no
//! update is ever announced before a check actually found one, and a
//! dismissal may only be undone by a new finding.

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

    // "Más tarde" hides the dialog without discarding the finding: the
    // gate is `available && !dismissed`, so `available` must survive the
    // dismissal. The re-arm itself is pinned by
    // `a_dismissed_dialog_rearms_only_when_a_new_finding_arrives`.
    update.set_dismissed(true);
    assert!(update.get_dismissed(), "the dismissal must stick");
    assert!(
        update.get_available(),
        "dismissing must not discard the finding"
    );
}

#[test]
fn a_dismissed_dialog_rearms_only_when_a_new_finding_arrives() {
    // F7 (replaces the old tautological "Más tarde" block): the dialog
    // renders while `available && !dismissed` (main.slint), so a
    // dismissal is only undone by a check that finds a newer release —
    // `apply_check_outcome`'s finding arm writes `available = true` AND
    // `dismissed = false`, and no other arm may touch either property: a
    // no-update or error result must not resurface a dialog the user put
    // away, nor set one without a finding.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();

    let start = source
        .find("fn apply_check_outcome(")
        .expect("the check outcome must be written into the update state");
    let body = &source[start..];
    let body = &body[..body.find("\n}").expect("apply_check_outcome must end")];

    let finding = body
        .find("Ok(Some(tag))")
        .expect("the finding arm must exist");
    let no_update = body
        .find("Ok(None)")
        .expect("the up-to-date arm must exist");
    assert!(finding < no_update, "the arms must match the outcome order");

    let finding_arm = &body[finding..no_update];
    assert!(
        finding_arm.contains("set_available(true)"),
        "a finding must make the dialog available"
    );
    assert!(
        finding_arm.contains("set_dismissed(false)"),
        "a finding must re-arm a dismissed dialog"
    );
    assert_eq!(
        body.matches("set_dismissed(").count(),
        1,
        "only a new finding may touch `dismissed`"
    );
    assert_eq!(
        body.matches("set_available(true)").count(),
        1,
        "only a new finding may set `available`"
    );
    assert_eq!(
        body.matches("set_available(false)").count(),
        1,
        "only the up-to-date result may clear `available`"
    );

    // The dialog the dismissal hides renders from exactly those two
    // properties.
    let main =
        std::fs::read_to_string(format!("{}/ui/main.slint", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        main.contains("if UpdateState.available && !UpdateState.dismissed"),
        "the dialog must render from `available && !dismissed`"
    );
}
