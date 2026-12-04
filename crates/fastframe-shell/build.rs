//! Answers a quit Apple Event's sender (the Dock's Quit, a logout) for apps
//! built against the apps' winit fork.
//!
//! The answer goes through `winit::platform::macos::reply_to_quit_request`,
//! which only the fork has (with its `macos-quit-as-close` feature), and a
//! library cannot see which winit an app patches in, so the app says so:
//! `FASTFRAME_WINIT_QUIT_REPLY=1` in the `[env]` of its `.cargo/config.toml`
//! sets the `winit_quit_reply` cfg. Stock winit builds without it.

#[allow(
    clippy::print_stdout,
    reason = "Cargo reads build script instructions from standard output"
)]
fn main() {
    println!("cargo::rustc-check-cfg=cfg(winit_quit_reply)");
    println!("cargo::rerun-if-env-changed=FASTFRAME_WINIT_QUIT_REPLY");
    let enabled = std::env::var("FASTFRAME_WINIT_QUIT_REPLY")
        .is_ok_and(|value| !matches!(value.trim(), "" | "0" | "false"));
    if enabled {
        println!("cargo::rustc-cfg=winit_quit_reply");
    }
}
