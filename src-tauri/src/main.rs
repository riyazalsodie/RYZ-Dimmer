// Hide the console window on release builds. Debug builds keep it so
// `println!` diagnostics and panic messages stay visible.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    ryz_dimmer_lib::run()
}
