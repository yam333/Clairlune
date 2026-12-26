//! The app's behaviour, as `impl App` blocks by theme (the struct itself and
//! startup are in main.rs).

mod actions;
mod events;
mod export;
#[cfg(feature = "fake-users")]
pub(crate) mod fake_user;
pub(crate) mod jobs;
mod rotation;
mod system;
pub(crate) mod ui_test;
mod ui_windows;
mod updates;
