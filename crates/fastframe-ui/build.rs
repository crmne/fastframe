//! Turns on right-to-left reordering (`src/bidi.rs`) for apps built against
//! the apps' egui fork.
//!
//! Reordering reads glyph fields only the fork has, and a library cannot see
//! which egui an app patches in, so the app says so: `FASTFRAME_EGUI_BIDI=1`
//! in the `[env]` of its `.cargo/config.toml` sets the `egui_bidi` cfg. Stock
//! egui builds without it and draws labels as egui lays them out.

#[allow(
    clippy::print_stdout,
    reason = "Cargo reads build script instructions from standard output"
)]
fn main() {
    println!("cargo::rustc-check-cfg=cfg(egui_bidi)");
    println!("cargo::rerun-if-env-changed=FASTFRAME_EGUI_BIDI");
    let enabled = std::env::var("FASTFRAME_EGUI_BIDI")
        .is_ok_and(|value| !matches!(value.trim(), "" | "0" | "false"));
    if enabled {
        println!("cargo::rustc-cfg=egui_bidi");
    }
}
