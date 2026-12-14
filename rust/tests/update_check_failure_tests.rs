//! Silent-check failure signal (G2 of odd/tasks/tech-debt.md, S1 of
//! odd/tasks/app-auto-update.md): `apply_check_outcome` used to drop every
//! error when `announce=false`, so a sustained API failure (rate limit on
//! a shared NAT, TLS interception) killed the update feature with zero
//! signal. The silent arm must persist the failure with the same
//! ASCII-marker pattern the failed silent install uses, the next startup
//! must show it once on the update status line, a later answer must clear
//! it, and a manual check must keep behaving exactly as before.
//!
//! NOTE: this is its own test binary because the Slint platform can be
//! initialized only once per process and only from the initializing
//! thread — a second window-creating test in `update_state_tests` would
//! fail with "The Slint platform was initialized in another thread".

use catalog_studio::UpdateState;
use catalog_studio::infrastructure::update::{
    UpdateError, clear_check_failure, record_check_failure, take_check_failure, take_update_failure,
};
use slint::ComponentHandle;

#[test]
fn a_failed_silent_check_leaves_a_signal_the_next_startup_shows_once() {
    // Start from a clean slate whatever earlier runs left behind.
    clear_check_failure();
    let _ = take_update_failure();

    let ui = catalog_studio::ui().expect("window constructs");
    let state = ui.global::<UpdateState>();

    // (1) A silent failure: no status now (S1 must not alarm the user at
    // every launch), but the marker holds it for the next startup.
    catalog_studio::apply_check_outcome(&state, Err(UpdateError::Http(403)), false);
    assert!(
        state.get_status().is_empty(),
        "a silent check must not alarm the user now"
    );
    assert!(!state.get_status_error());
    assert_eq!(
        take_check_failure().as_deref(),
        Some("GitHub respondió con HTTP 403"),
        "the failure must be persisted for the next startup"
    );
    assert!(
        take_check_failure().is_none(),
        "the marker is consumed so the failure is never reported twice"
    );

    // (2) The next startup surfaces it once, on the status line.
    record_check_failure(&UpdateError::Http(403));
    catalog_studio::surface_recorded_update_failures(&ui);
    assert_eq!(
        state.get_status().to_string(),
        "La comprobación automática de actualizaciones falló: GitHub respondió con HTTP 403"
    );
    assert!(state.get_status_error());
    assert!(
        take_check_failure().is_none(),
        "the startup surfacing must consume the marker"
    );

    // (3) A later answer clears a recorded failure instead of replaying it.
    record_check_failure(&UpdateError::Network("rate limited".into()));
    catalog_studio::apply_check_outcome(&state, Ok(None), false);
    assert!(
        take_check_failure().is_none(),
        "a check that answered must clear the recorded failure"
    );

    // (4) A manual check keeps behaving as today: it reports inline and
    // never leaves a marker for the next startup.
    catalog_studio::apply_check_outcome(&state, Err(UpdateError::Http(500)), true);
    assert_eq!(
        state.get_status().to_string(),
        "Error: GitHub respondió con HTTP 500"
    );
    assert!(state.get_status_error());
    assert!(
        take_check_failure().is_none(),
        "a manual failure is reported now, not persisted"
    );

    // Leave the temp markers clean for the other tests.
    clear_check_failure();
    let _ = take_update_failure();
}
