/// Reports whether the platform allows UI animations.
///
/// Windows exposes this through `SPI_GETCLIENTAREAANIMATION`. When the user enables
/// "Show animations in Windows", the OS returns `TRUE` and transitions may run.
/// Any failure is treated as "animations disabled" so the UI degrades to instant
/// state changes instead of ignoring an accessibility preference.
pub fn animations_enabled() -> bool {
    animations_enabled_for(unsafe { query_client_area_animation() })
}

fn animations_enabled_for(raw: Option<i32>) -> bool {
    matches!(raw, Some(value) if value != 0)
}

#[cfg(windows)]
unsafe fn query_client_area_animation() -> Option<i32> {
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    let mut enabled: i32 = 0;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        )
    };
    if ok != 0 { Some(enabled) } else { None }
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn SystemParametersInfoW(
        action: u32,
        param: u32,
        payload: *mut core::ffi::c_void,
        win_ini: u32,
    ) -> i32;
}

#[cfg(not(windows))]
unsafe fn query_client_area_animation() -> Option<i32> {
    None
}

#[cfg(test)]
mod tests {
    use super::animations_enabled_for;

    #[test]
    fn zero_or_missing_platform_value_disables_animations() {
        assert!(!animations_enabled_for(None));
        assert!(!animations_enabled_for(Some(0)));
    }

    #[test]
    fn positive_platform_value_enables_animations() {
        assert!(animations_enabled_for(Some(1)));
    }
}
