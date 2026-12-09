#![allow(dead_code)]
#[no_mangle]
pub extern "C" fn rust_square(x: f64) -> f64 { x * x }

fn main() { println!("{}", rust_square(3.0)); }
