// DeX runs without a console window: DeX is the whole UI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    dex_lib::run()
}
