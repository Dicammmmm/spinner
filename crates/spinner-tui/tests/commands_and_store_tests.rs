use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use secrecy::{ExposeSecret, SecretString};
use spinner_core::model::{StoredTokens, TokenStoreError};
use spinner_core::ports::TokenStore;
use spinner_tui::commands::doctor::{evaluate_token_age, format_hh_mm_ss, format_keyring_failure};
use spinner_tui::commands::doctor_checks::CheckStatus;
use spinner_tui::commands::setup::{
    LEGAL_BOILERPLATE, check_terms_accepted, is_initial_setup_needed_with,
};
use spinner_tui::commands::setup_input::{
    InputBuffer, PromptAction, mask_secret_preview, validate_soloist_api_key,
};
use spinner_tui::commands::soloist_install::{
    detect_downloaded_soloist, install_soloist_from_path, platform_download_spec_for,
    sanitize_user_path,
};
use spinner_tui::store::config::validate_client_id;
use spinner_tui::store::keyring::KeyringTokenStore;

fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new_with_kind(code, modifiers, KeyEventKind::Press)
}

fn release(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new_with_kind(code, modifiers, KeyEventKind::Release)
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xedb8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

#[expect(clippy::expect_used, reason = "test fixture helper")]
fn write_test_zip(path: &Path, entry_name: &str, data: &[u8]) {
    let name_bytes = entry_name.as_bytes();
    let data_len = u32::try_from(data.len()).expect("len fits u32");
    let name_len = u16::try_from(name_bytes.len()).expect("name fits u16");
    let crc = crc32_ieee(data);
    let mut out = Vec::new();
    push_zip_local(&mut out, (name_bytes, data), (data_len, name_len, crc));
    let cd_offset = u32::try_from(out.len()).expect("offset fits u32");
    push_zip_central(&mut out, name_bytes, (data_len, name_len, crc));
    let cd_size = u32::try_from(out.len()).expect("len fits u32") - cd_offset;
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0u8; 8]);
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    std::fs::write(path, out).expect("write test zip");
}

fn push_zip_local(out: &mut Vec<u8>, payload: (&[u8], &[u8]), meta: (u32, u16, u32)) {
    let (name_bytes, data) = payload;
    let (data_len, name_len, crc) = meta;
    out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 8]);
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&name_len.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(name_bytes);
    out.extend_from_slice(data);
}

fn push_zip_central(out: &mut Vec<u8>, name_bytes: &[u8], meta: (u32, u16, u32)) {
    let (data_len, name_len, crc) = meta;
    out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 8]);
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&name_len.to_le_bytes());
    out.extend_from_slice(&[0u8; 14]);
    out.extend_from_slice(name_bytes);
}

#[test]
fn doctor_helpers_format_and_warn() {
    let (st, msg, rem) = evaluate_token_age(170);
    assert_eq!(st, CheckStatus::Warn);
    assert!(msg.contains("10 day(s)"));
    assert!(rem.is_some());
    assert_eq!(evaluate_token_age(20).0, CheckStatus::Pass);
    assert_eq!(format_hh_mm_ss(15_128), "04:12:08");

    let err = TokenStoreError::KeyringUnavailable {
        detail: "no dbus".to_string(),
        hint: "gnome-keyring-daemon".to_string(),
    };
    let keyring_check = format_keyring_failure(&err);
    assert_eq!(keyring_check.status, CheckStatus::Fail);
    assert!(
        keyring_check
            .remediation
            .as_deref()
            .is_some_and(|h| h.contains("gnome-keyring-daemon"))
    );
}

#[test]
fn setup_terms_and_initial_setup_checks() {
    assert!(!check_terms_accepted(""));
    assert!(check_terms_accepted("ACCEPT"));
    assert!(validate_client_id("0123456789abcdef0123456789abcdef").is_ok());
    let legal = LEGAL_BOILERPLATE.to_ascii_lowercase();
    assert!(legal.contains("third-party beneficiary") && legal.contains("ai or machine learning"));
    assert!(
        is_initial_setup_needed_with(false, false) && !is_initial_setup_needed_with(true, true)
    );
}

#[test]
fn input_buffer_and_secret_helpers() {
    let opts = spinner_tui::commands::setup_input::PromptOptions {
        label: "> ",
        default_value: Some("def"),
        mask: true,
        allow_open_link: false,
        allow_copy: false,
    };
    let mut buf = InputBuffer::new(true);
    buf.handle_key(press(KeyCode::Char('a'), KeyModifiers::NONE), &opts);
    buf.handle_key(release(KeyCode::Char('b'), KeyModifiers::NONE), &opts);
    buf.handle_key(press(KeyCode::Char('b'), KeyModifiers::NONE), &opts);
    assert_eq!(buf.display_value(), "**");
    buf.handle_key(press(KeyCode::Char('r'), KeyModifiers::CONTROL), &opts);
    assert!(buf.is_revealed());
    assert_eq!(buf.display_value(), "ab");
    buf.handle_key(press(KeyCode::Char('u'), KeyModifiers::CONTROL), &opts);
    assert_eq!(
        buf.handle_key(press(KeyCode::Enter, KeyModifiers::NONE), &opts),
        Some(PromptAction::Submit("def".to_string()))
    );
    assert_eq!(mask_secret_preview("short"), "••••••••");
    assert_eq!(mask_secret_preview("spak_1234567890abcd"), "spak_••••abcd");
    assert!(
        validate_soloist_api_key("spak_synthetic_1234")
            .expect("valid")
            .1
            .is_none()
    );
    assert!(validate_soloist_api_key("0123456789abcdef0123456789abcdef").is_err());
}

#[test]
fn soloist_install_specs_and_deterministic_detection() {
    let win = platform_download_spec_for("windows", "x86_64", PathBuf::from(r"C:\Users\demo"));
    assert_eq!(win.binary_name, "soloist.exe");
    let home = PathBuf::from("/home/tester");
    assert_eq!(
        sanitize_user_path("  \"~/Downloads/soloist.zip\"  ", Some(&home)),
        home.join("Downloads/soloist.zip")
    );

    let dir = tempfile::tempdir().expect("tempdir");
    let older = dir.path().join("soloist_old.zip");
    let newer = dir.path().join("soloist_release_windows_x86_64.zip");
    let unrelated = dir.path().join("notes.zip");
    std::fs::write(&older, b"old").expect("write older");
    std::fs::write(&newer, b"new").expect("write newer");
    std::fs::write(&unrelated, b"other").expect("write unrelated");

    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    std::fs::File::options()
        .write(true)
        .open(&older)
        .expect("open older")
        .set_modified(base)
        .expect("set older mtime");
    std::fs::File::options()
        .write(true)
        .open(&newer)
        .expect("open newer")
        .set_modified(base + Duration::from_secs(60))
        .expect("set newer mtime");
    std::fs::File::options()
        .write(true)
        .open(&unrelated)
        .expect("open unrelated")
        .set_modified(base + Duration::from_secs(120))
        .expect("set unrelated mtime");

    assert_eq!(detect_downloaded_soloist(dir.path()), Some(newer));
}

#[test]
fn soloist_install_extracts_flat_and_nested_zip() {
    let temp_dir = tempfile::tempdir().expect("tempdir");
    let dest = temp_dir.path().join("home");
    let exe = if cfg!(windows) {
        "soloist.exe"
    } else {
        "soloist"
    };
    let flat_zip = temp_dir.path().join("soloist_flat.zip");
    write_test_zip(&flat_zip, exe, b"flat-stub");
    let installed = install_soloist_from_path(&flat_zip, &dest, exe).expect("flat install");
    assert_eq!(
        std::fs::read(&installed.binary_path).expect("read"),
        b"flat-stub"
    );

    let nested_zip = temp_dir.path().join("soloist_nested.zip");
    write_test_zip(
        &nested_zip,
        &format!("soloist-2.1/bin/{exe}"),
        b"nested-stub",
    );
    let installed2 = install_soloist_from_path(&nested_zip, &dest, exe).expect("nested install");
    assert_eq!(
        std::fs::read(&installed2.binary_path).expect("read"),
        b"nested-stub"
    );
}

#[test]
fn keyring_roundtrip_and_error_mapping() {
    let mock = keyring_core::mock::Store::new().expect("mock store");
    let store = KeyringTokenStore::new_with_store(mock, "spinner-test", "oauth");
    assert!(store.load_tokens().expect("empty").is_none());
    store
        .save_tokens(&StoredTokens {
            access_token: SecretString::from("synthetic-access"),
            refresh_token: SecretString::from("synthetic-refresh"),
            expires_at_unix: 1_800_003_600,
            authorized_at_unix: 1_800_000_000,
            scopes: vec!["user-library-read".to_string()],
        })
        .expect("save");
    let loaded = store.load_tokens().expect("load").expect("present");
    assert_eq!(loaded.access_token.expose_secret(), "synthetic-access");
    store.clear_tokens().expect("clear");
    store.clear_tokens().expect("idempotent clear");
    store
        .save_soloist_key(&SecretString::from("spak_synthetic"))
        .expect("save key");
    assert_eq!(
        store
            .load_soloist_key()
            .expect("load key")
            .expect("key")
            .expose_secret(),
        "spak_synthetic"
    );
    store.clear_soloist_key().expect("clear key");
    store.probe_sentinel().expect("sentinel");

    assert_eq!(
        KeyringTokenStore::map_err(keyring_core::Error::NoEntry),
        TokenStoreError::NotFound
    );
    assert_eq!(
        KeyringTokenStore::map_err(keyring_core::Error::NoDefaultStore),
        TokenStoreError::UnconfiguredStore
    );
}
