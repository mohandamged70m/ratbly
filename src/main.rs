#![windows_subsystem = "windows"]

mod db;
mod domain;
mod platform;
mod ui;

use dioxus::prelude::*;

const CSS: Asset = asset!("/assets/main.css");
const ICON: &[u8] = include_bytes!("../assets/ratbly-icon.png");

fn main() {
    // Set the window in code (not only Dioxus.toml) so plain
    // `cargo run` / double-clicking the exe gets the right title,
    // even without the dx CLI.
    let icon = dioxus::desktop::icon_from_memory::<dioxus::desktop::tao::window::Icon>(ICON)
        .expect("ratbly-icon.png should be a valid icon");
    let cfg = dioxus::desktop::Config::new()
        .with_window(
            dioxus::desktop::WindowBuilder::new()
                .with_title("Tratebly — editor test")
                .with_inner_size(dioxus::desktop::LogicalSize::new(1100.0, 760.0)),
        )
        .with_icon(icon);
    dioxus::LaunchBuilder::desktop().with_cfg(cfg).launch(App);
}

#[component]
fn App() -> Element {
    rsx! {
        document::Stylesheet { href: CSS }
        ui::app::App {}
    }
}
