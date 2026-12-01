//! **Goose Engine** — the in-kernel engine subsystem for Completely Vibecoded OS.
//!
//! `engine = "Goose"`. Pure Rust (`no_std`, i386). Provides:
//!   * `render` — framebuffer + software rendering ("liquid glass" UI)
//!   * `audio`  — unified sound API (PC speaker + AC97)
//!   * `input`  — keyboard events
//!   * `net`    — wired networking + Wi-Fi interface
//!
//! There is no external "Goose" library; this is our own engine named Goose.

pub mod render;
pub mod audio;
pub mod input;
pub mod tween;
pub mod cursor;

pub const ENGINE_NAME: &str = "Goose";
pub const ENGINE_VERSION: &str = "1.0.0";

#[allow(dead_code)] pub fn banner() -> &'static str { ENGINE_NAME }
