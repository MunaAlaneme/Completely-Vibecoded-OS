// Goose-language module (aardappel/goose): pure layout math for the Goose UI.
// Compiled to C by the Goose compiler and linked into the Rust kernel.
// Build: goose -o gen/dock.c src/goose/dock.goose
//
// `engine = Goose`: this file is the Goose-language half of the engine;
// rendering/audio/input in src/goose are Rust.

export fn dock_width(count: i32) -> i32 {
    var gap = count - 1;
    if gap < 0 { gap = 0; }
    return count * 40 + gap * 8 + 20;
}

export fn dock_origin_x(screen_w: i32, dock_w: i32) -> i32 {
    return (screen_w - dock_w) / 2;
}

export fn dock_item_x(screen_w: i32, count: i32, index: i32) -> i32 {
    return dock_origin_x(screen_w, dock_width(count)) + 10 + index * (40 + 8);
}

fn main() { }
