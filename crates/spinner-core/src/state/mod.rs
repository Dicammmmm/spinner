pub mod app_state;
pub mod cache;
pub mod display_opts;
pub mod item_info;
pub mod item_info_fmt;
pub mod prefs;
pub mod search_lookup;
pub mod themes;
pub mod views;

pub use app_state::{
    AppState, DOUBLE_CLICK_MS, PAGINATION_LOOKAHEAD, SEARCH_DEBOUNCE_MS, SINGLE_PANE_THRESHOLD,
    VERTICAL_SINGLE_PANE_HEIGHT, VERTICAL_THREE_PANE_HEIGHT,
};
pub use cache::BoundedMap;
pub use display_opts::{DetectedOrientation, LayoutOrientationMode, RecordStyle, SettingRow};
pub use item_info_fmt::ItemInfo;
pub use prefs::{DEFAULT_NARROW_THRESHOLD, PersistedSettings, RuntimeToggles, UiPreferences};
pub use themes::ThemeKind;
pub use views::{
    ActiveView, AuthStatus, Banner, InputMode, LoadPhase, ModalState, PaneCursor, PlayingContext,
    PlaylistDetail, SearchBucket, SearchDrillState, SoloistStatus,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_kind_cycles_all_30_unique_themes_and_roundtrips_config_id() {
        assert_eq!(ThemeKind::ALL.len(), 30);
        let mut seen = Vec::with_capacity(ThemeKind::ALL.len());
        let mut cur = ThemeKind::Default;
        for _ in 0..ThemeKind::ALL.len() {
            assert!(!seen.contains(&cur), "duplicate theme in cycle: {cur:?}");
            assert_eq!(ThemeKind::from_config(cur.config_id()), cur);
            seen.push(cur);
            cur = cur.next();
        }
        assert_eq!(cur, ThemeKind::Default);
        assert_eq!(seen.len(), ThemeKind::ALL.len());
    }

    #[test]
    fn bounded_map_evicts_oldest_entry_when_full() {
        let mut map = BoundedMap::new(2);
        map.insert("a", 1);
        map.insert("b", 2);
        map.insert("c", 3);
        assert_eq!(map.len(), 2);
        assert!(map.get(&"a").is_none());
        assert_eq!(map.get(&"b"), Some(&2));
        assert_eq!(map.get(&"c"), Some(&3));
    }
}
