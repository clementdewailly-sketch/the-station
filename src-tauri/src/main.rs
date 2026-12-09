// Pas de console noire derrière l'app sous Windows (en version finale).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    the_station_lib::run()
}
