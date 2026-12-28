pub mod actions;
pub mod bindings;
pub mod key_spec;

pub use actions::BindableAction;
pub use bindings::KeyBindings;
pub use key_spec::{KeyCodeSpec, KeySpec};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bindings_are_unique_and_match_spec() {
        let kb = KeyBindings::default();
        assert_eq!(
            kb.lookup(&KeySpec::new(KeyCodeSpec::Space)),
            Some(BindableAction::TogglePlayPause)
        );
        assert_eq!(
            kb.lookup(&KeySpec::char('q')),
            Some(BindableAction::AddToQueue)
        );
        assert_eq!(
            kb.lookup(&KeySpec::char('Q')),
            Some(BindableAction::Dequeue)
        );
        assert_eq!(
            kb.lookup(&KeySpec::char('o')),
            Some(BindableAction::OpenSpotify)
        );
        assert_eq!(
            kb.lookup(&KeySpec::char('O')),
            Some(BindableAction::OpenNowPlayingSpotify)
        );
        assert_eq!(
            kb.lookup(&KeySpec::char(',')),
            Some(BindableAction::SeekBack15)
        );
        assert_eq!(
            kb.lookup(&KeySpec::char('.')),
            Some(BindableAction::SeekForward15)
        );
        assert_eq!(
            kb.lookup(&KeySpec::ctrl_char('q')),
            Some(BindableAction::Quit)
        );
        assert_all_default_keys_unique(&kb);
    }

    fn assert_all_default_keys_unique(kb: &KeyBindings) {
        let mut seen = Vec::new();
        for action in BindableAction::ALL {
            let k = kb.get(action).normalized();
            assert!(!seen.contains(&k), "duplicate default key: {}", k.display());
            seen.push(k);
        }
    }

    #[test]
    fn key_spec_parse_display_roundtrip_and_uppercase_normalization() {
        for raw in [
            "Space", "q", "Q", "o", "O", "[", "]", "/", "?", "+", "-", "L", "R", "Ctrl+q", "Alt+x",
            "F5",
        ] {
            let parsed = KeySpec::parse(raw);
            assert!(parsed.is_some(), "failed to parse {raw}");
            if let Some(p) = parsed {
                let shown = p.display();
                assert_eq!(
                    KeySpec::parse(&shown),
                    Some(p),
                    "roundtrip mismatch for {raw} -> {shown}"
                );
            }
        }
        let shift_q = KeySpec {
            code: KeyCodeSpec::Char('q'),
            ctrl: false,
            alt: false,
            shift: true,
        }
        .normalized();
        assert_eq!(shift_q, KeySpec::char('Q'));
    }

    #[test]
    fn rebinding_conflicting_key_swaps_displaced_action() {
        let mut kb = KeyBindings::default();
        let displaced = kb.set(BindableAction::AddToQueue, KeySpec::char('s'));
        assert_eq!(displaced, Some(BindableAction::ToggleShuffle));
        assert_eq!(kb.get(BindableAction::AddToQueue), KeySpec::char('s'));
        assert_eq!(kb.get(BindableAction::ToggleShuffle), KeySpec::char('q'));
    }
}
