//! Everything that is decided without asking the system. Nothing in here touches Wayland, files of others or the clock.
pub mod codes;
pub mod date;
pub mod edit;
#[cfg(test)]
mod garbage;
pub mod i18n;
pub mod menu;
pub mod quickadd;
pub mod release;
pub mod search;
pub mod stash;
pub mod store;

/// The one place the product name lives.
pub const APP: &str = "Hyprisle";
