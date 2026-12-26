// Pas de console Windows dans la version installée.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    rmusic::run();
}
