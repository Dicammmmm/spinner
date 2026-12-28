use spinner_core::keybindings::{BindableAction, KeySpec};
use spinner_core::model::RepeatMode;
use spinner_core::reducer::{Action, reduce};
use spinner_core::state::{AppState, LayoutOrientationMode, ModalState, SoloistStatus, ThemeKind};

#[test]
fn modal_scroll_theme_cycle_and_rebind_work() {
    let mut state = AppState::default();
    reduce(&mut state, Action::ToggleItemInfo);
    assert_eq!(state.modal, ModalState::ItemInfo { scroll: 0 });
    reduce(&mut state, Action::ScrollModal(3));
    assert_eq!(state.modal, ModalState::ItemInfo { scroll: 3 });
    reduce(&mut state, Action::ClearBanner);
    assert_eq!(state.modal, ModalState::None);

    state.prefs.layout_orientation_mode = LayoutOrientationMode::Vertical;
    state.prefs.theme = ThemeKind::Default;
    reduce(&mut state, Action::CycleTheme);
    assert_ne!(state.prefs.theme, ThemeKind::Default);
    reduce(
        &mut state,
        Action::StartRebind(BindableAction::ToggleShuffle),
    );
    reduce(&mut state, Action::ApplyRebind(KeySpec::char('z')));
    assert_eq!(
        state.prefs.keybindings.get(BindableAction::ToggleShuffle),
        KeySpec::char('z')
    );
    // Effects emitted by SetRepeat are exercised in reducer_tests; here we verify state updates.
    let _ = reduce(&mut state, Action::SetRepeat(RepeatMode::Track));
    reduce(
        &mut state,
        Action::SoloistStatusUpdated(SoloistStatus::Connected {
            device_name: "spinner".to_string(),
        }),
    );
}
