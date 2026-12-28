pub mod doctor;
pub mod doctor_checks;
pub mod doctor_env;
pub mod logout;
pub mod setup;
pub mod setup_input;
pub mod setup_spotify;
pub mod setup_steps;
pub mod shortcut;
pub mod soloist_archive;
pub mod soloist_install;
pub mod status;
pub mod update;
#[cfg(target_os = "windows")]
mod update_windows;
