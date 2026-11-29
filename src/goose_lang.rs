//! Bindings to the **Goose-language** module (`src/goose/dock.goose`),
//! compiled to C by the Goose compiler and linked in (see `build.rs`).
//! Pure computation; no_std safe.

#![allow(dead_code)]

extern "C" {
    fn goose_init(argc: i32, argv: *const *const u8);
    fn goose_exit();
    #[link_name = "dock_width"]
    fn gs_dock_width(count: i32) -> i32;
    #[link_name = "dock_origin_x"]
    fn gs_dock_origin_x(screen_w: i32, dock_w: i32) -> i32;
    #[link_name = "dock_item_x"]
    fn gs_dock_item_x(screen_w: i32, count: i32, index: i32) -> i32;
}

static mut INIT: bool = false;

/// Initialize the Goose runtime once.
pub fn init() {
    unsafe {
        if !INIT { goose_init(0, core::ptr::null()); INIT = true; }
    }
}

pub fn shutdown() { unsafe { goose_exit(); } }

pub fn dock_width(count: i32) -> i32 { init(); unsafe { gs_dock_width(count) } }
pub fn dock_origin_x(screen_w: i32, dock_w: i32) -> i32 { init(); unsafe { gs_dock_origin_x(screen_w, dock_w) } }
pub fn dock_item_x(screen_w: i32, count: i32, index: i32) -> i32 { init(); unsafe { gs_dock_item_x(screen_w, count, index) } }
