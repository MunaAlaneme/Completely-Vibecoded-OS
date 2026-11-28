//! Goose input API (keyboard).

#![allow(dead_code)]

use crate::keyboard;

pub fn poll_key_ascii() -> Option<u8> {
    keyboard::poll_scancode().and_then(keyboard::scancode_to_ascii)
}

pub fn poll_scancode() -> Option<u8> {
    keyboard::poll_scancode()
}
