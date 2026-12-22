use spinner_core::state::DetectedOrientation;

pub fn detect_monitor_orientation(
    viewport_width: u16,
    viewport_height: u16,
) -> DetectedOrientation {
    crate::platform::detect_monitor_orientation(viewport_width, viewport_height)
}
