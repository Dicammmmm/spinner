pub mod discovery;
pub mod player;
mod player_events;
mod player_ops;
mod protocol_entity;
pub mod protocol_parse;
pub mod protocol_types;
pub mod supervisor;
pub mod version;

pub use player::{SoloistNotification, SoloistPlayer};
pub use supervisor::SoloistProcess;
pub use version::SoloistMode;
