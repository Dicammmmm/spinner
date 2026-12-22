use spinner_core::state::RecordStyle;

/// Default: Top-view Vinyl Turntable with tonearm (8 frames, 5x11, strictly 1-cell BMP).
pub const RECORD_TURNTABLE_PLAYING_8F: [[&str; 5]; 8] = [
    [
        " ╭─━━━─╮ ╷ ",
        "╱ ╭───╮ ╲│ ",
        "│ │ ◉ │ │╱ ",
        "╲ ╰───╯ ╱  ",
        " ╰─────╯   ",
    ],
    [
        " ╭───━━╮ ╷ ",
        "╱ ╭──╮┃ ╲│ ",
        "│ │ ◉ │ │╱ ",
        "╲ ╰───╯ ╱  ",
        " ╰─────╯   ",
    ],
    [
        " ╭─────╮ ╷ ",
        "╱ ╭───╮ ┃│ ",
        "│ │ ◉ │ ┃╱ ",
        "╲ ╰───╯ ╱  ",
        " ╰─────╯   ",
    ],
    [
        " ╭─────╮ ╷ ",
        "╱ ╭───╮ ╲│ ",
        "│ │ ◉ │ │╱ ",
        "╲ ╰──╯┃ ╱  ",
        " ╰───━━╯   ",
    ],
    [
        " ╭─────╮ ╷ ",
        "╱ ╭───╮ ╲│ ",
        "│ │ ◉ │ │╱ ",
        "╲ ╰───╯ ╱  ",
        " ╰─━━━─╯   ",
    ],
    [
        " ╭─────╮ ╷ ",
        "╱ ╭───╮ ╲│ ",
        "│ │ ◉ │ │╱ ",
        "╲ ┃╰──╯ ╱  ",
        " ╰━━───╯   ",
    ],
    [
        " ╭─────╮ ╷ ",
        "┃ ╭───╮ ╲│ ",
        "┃ │ ◉ │ │╱ ",
        "╲ ╰───╯ ╱  ",
        " ╰─────╯   ",
    ],
    [
        " ╭━━───╮ ╷ ",
        "╱ ┃╭──╮ ╲│ ",
        "│ │ ◉ │ │╱ ",
        "╲ ╰───╯ ╱  ",
        " ╰─────╯   ",
    ],
];

/// Paused/Idle Turntable: tonearm parked vertically off the platter.
pub const RECORD_TURNTABLE_PAUSED: [&str; 5] = [
    " ╭─────╮ ╷ ",
    "╱ ╭───╮ ╲│ ",
    "│ │ ◎ │ ││ ",
    "╲ ╰───╯ ╱╵ ",
    " ╰─────╯   ",
];

/// Set A: Box-Drawing Vinyl + Rotating Grooves (4 frames, 5x11).
pub const RECORD_VINYL_4F: [[&str; 5]; 4] = [
    [
        "  ╭─────╮  ",
        " ╱ ╲   ╱ ╲ ",
        "│   (◉)   │",
        " ╲ ╱   ╲ ╱ ",
        "  ╰─────╯  ",
    ],
    [
        "  ╭─────╮  ",
        " ╱   │   ╲ ",
        "│ ─ (◉) ─ │",
        " ╲   │   ╱ ",
        "  ╰─────╯  ",
    ],
    [
        "  ╭─────╮  ",
        " ╱ ╱   ╲ ╲ ",
        "│   (◉)   │",
        " ╲ ╲   ╱ ╱ ",
        "  ╰─────╯  ",
    ],
    [
        "  ╭─────╮  ",
        " ╱ ·   · ╲ ",
        "│ ═ (◉) ═ │",
        " ╲ ·   · ╱ ",
        "  ╰─────╯  ",
    ],
];

/// Set B: Concentric Vinyl + Rotating Specular Glint (8 frames, 5x11).
pub const RECORD_GLINT_8F: [[&str; 5]; 8] = [
    [
        "  ╭─━━━─╮  ",
        " ╱ ╭───╮ ╲ ",
        "│  │ ◉ │  │",
        " ╲ ╰───╯ ╱ ",
        "  ╰─━━━─╯  ",
    ],
    [
        "  ╭───━━╮  ",
        " ╱ ╭──╮┃ ╲ ",
        "│  │ ◉ │  │",
        " ╲ ┃╰──╯ ╱ ",
        "  ╰━━───╯  ",
    ],
    [
        "  ╭─────╮  ",
        " ╱ ╭───╮ ┃ ",
        "┃  │ ◉ │  ┃",
        " ┃ ╰───╯ ╱ ",
        "  ╰─────╯  ",
    ],
    [
        "  ╭━━───╮  ",
        " ╱ ┃╭──╮ ╲ ",
        "│  │ ◉ │  │",
        " ╲ ╰──╯┃ ╱ ",
        "  ╰───━━╯  ",
    ],
    [
        "  ╭─═══─╮  ",
        " ╱ ╭───╮ ╲ ",
        "│  │ ◎ │  │",
        " ╲ ╰───╯ ╱ ",
        "  ╰─═══─╯  ",
    ],
    [
        "  ╭───══╮  ",
        " ╱ ╭──╮║ ╲ ",
        "│  │ ◎ │  │",
        " ╲ ║╰──╯ ╱ ",
        "  ╰══───╯  ",
    ],
    [
        "  ╭─────╮  ",
        " ╱ ╭───╮ ║ ",
        "║  │ ◎ │  ║",
        " ║ ╰───╯ ╱ ",
        "  ╰─────╯  ",
    ],
    [
        "  ╭══───╮  ",
        " ╱ ║╭──╮ ╲ ",
        "│  │ ◎ │  │",
        " ╲ ╰──╯║ ╱ ",
        "  ╰───══╯  ",
    ],
];

/// Set C (Pure ASCII Fallback): 4 frames, 5x11 (zero Unicode dependencies).
pub const RECORD_ASCII_4F: [[&str; 5]; 4] = [
    [
        "  .-----.  ",
        " / \\   / \\ ",
        "|   (o)   |",
        " \\ /   \\ / ",
        "  '-----'  ",
    ],
    [
        "  .-----.  ",
        " /   |   \\ ",
        "| - (o) - |",
        " \\   |   / ",
        "  '-----'  ",
    ],
    [
        "  .-----.  ",
        " / /   \\ \\ ",
        "|   (o)   |",
        " \\ \\   / / ",
        "  '-----'  ",
    ],
    [
        "  .-----.  ",
        " / .   . \\ ",
        "| = (o) = |",
        " \\ .   . / ",
        "  '-----'  ",
    ],
];

pub fn frame_for(
    style: RecordStyle,
    frame_index: usize,
    is_playing: bool,
) -> &'static [&'static str; 5] {
    match style {
        RecordStyle::Turntable => {
            if is_playing {
                &RECORD_TURNTABLE_PLAYING_8F[frame_index % RECORD_TURNTABLE_PLAYING_8F.len()]
            } else {
                &RECORD_TURNTABLE_PAUSED
            }
        }
        RecordStyle::Vinyl => &RECORD_VINYL_4F[frame_index % RECORD_VINYL_4F.len()],
        RecordStyle::Glint => &RECORD_GLINT_8F[frame_index % RECORD_GLINT_8F.len()],
        RecordStyle::Ascii => &RECORD_ASCII_4F[frame_index % RECORD_ASCII_4F.len()],
        RecordStyle::Hidden => &["           "; 5],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unicode_width::UnicodeWidthStr;

    fn assert_rows_width_11(rows: &[&str], ascii: bool) {
        for row in rows {
            assert_eq!(row.width(), 11, "row width mismatch: {row:?}");
            if ascii {
                assert!(row.is_ascii(), "ascii row contains non-ASCII: {row:?}");
            }
        }
    }

    #[test]
    fn record_animation_frames_are_strictly_5x11_single_width_across_all_presets() {
        for frame in &RECORD_TURNTABLE_PLAYING_8F {
            assert_rows_width_11(frame, false);
        }
        assert_rows_width_11(&RECORD_TURNTABLE_PAUSED, false);
        for frame in &RECORD_VINYL_4F {
            assert_rows_width_11(frame, false);
        }
        for frame in &RECORD_GLINT_8F {
            assert_rows_width_11(frame, false);
        }
        for frame in &RECORD_ASCII_4F {
            assert_rows_width_11(frame, true);
        }
    }
}
