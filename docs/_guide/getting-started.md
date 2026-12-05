---
title: Getting Started
seo:
  title: "Getting started: add fastframe crates to an egui app"
description: Add fastframe crates to an egui and eframe app, and keep the egui and winit forks working.
nav_order: 2
---

## Requirements

- Rust 1.98 or later (the `rust-version` of every crate). An app pinned to an
  older toolchain in `rust-toolchain.toml` fails to resolve; bump it first.
- egui and eframe 0.38.

## Add a crate

fastframe is not on crates.io. Depend on a release tag from GitHub:

```toml
[dependencies]
fastframe-text = { git = "https://github.com/crmne/fastframe", tag = "v0.19.0" }
fastframe-fonts = { git = "https://github.com/crmne/fastframe", tag = "v0.19.0" }
```

Use the same tag for every fastframe crate, and move it deliberately: the
[release notes](https://github.com/crmne/fastframe/releases) name every change
an app has to make to upgrade.

## A first window

Fonts and text rendering are where most apps start. At startup, before the
first frame:

```rust
use fastframe_fonts::{FontSetup, Weight};

fn setup(ctx: &egui::Context) {
    // Inter at 400, 500, 600 and 700, and installed fonts for other scripts.
    let mut fonts = FontSetup::default().definitions();

    // Hint and antialias like the desktop does.
    let rendering = fastframe_text::detect();
    rendering.apply_to(&mut fonts);
    ctx.set_fonts(fonts);

    // After the app has set its own visuals, for both themes.
    ctx.all_styles_mut(|style| rendering.apply_to_visuals(&mut style.visuals));
}

fn title(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(Weight::SemiBold.font_id(16.0)));
}
```

From there, each [crate page](/fastframe-text/) shows how to wire it in. The
[migration guide](/moving-apps/) lists, app by app, what each crate replaces
in [ZapFast](https://zapfast.rocks), [Spotifast](https://spotifast.rocks),
[Solco](https://getsolco.com), [TonePush](https://docs.tonepush.rocks) and
[Chat with Work Desktop](https://github.com/crmne/chatwithwork-desktop), which makes
it a good set of worked examples.

## egui and winit forks

The apps build against forks of egui and winit that carry fixes waiting for
upstream releases. A library cannot pin those: Cargo applies `[patch]` only in
the root workspace of the app being built, so each app keeps its own
`[patch.crates-io]` section. fastframe crates depend on the published egui
versions, and they must compile against both the release and the apps' fork.

fastframe moved to egui 0.37 after 0.17.1, and builds on egui 0.38 after
0.18.0. The app patches for egui 0.38 live on the fork's `apps-0.38` branch,
which goes with crmne/winit's `apps-0.30` branch. Use the revisions below
together to get those fixes. Apps on fastframe 0.17 and earlier keep their
`apps-0.36.2` pins until they upgrade fastframe. Copy this into the app's root
`Cargo.toml`:

```toml
[patch.crates-io]
ecolor = { git = "https://github.com/crmne/egui", rev = "f10a3930533697a5eabac28981bf559acd6e1f4a" }
eframe = { git = "https://github.com/crmne/egui", rev = "f10a3930533697a5eabac28981bf559acd6e1f4a" }
egui = { git = "https://github.com/crmne/egui", rev = "f10a3930533697a5eabac28981bf559acd6e1f4a" }
egui-wgpu = { git = "https://github.com/crmne/egui", rev = "f10a3930533697a5eabac28981bf559acd6e1f4a" }
egui-winit = { git = "https://github.com/crmne/egui", rev = "f10a3930533697a5eabac28981bf559acd6e1f4a" }
egui_extras = { git = "https://github.com/crmne/egui", rev = "f10a3930533697a5eabac28981bf559acd6e1f4a" }
egui_glow = { git = "https://github.com/crmne/egui", rev = "f10a3930533697a5eabac28981bf559acd6e1f4a" }
emath = { git = "https://github.com/crmne/egui", rev = "f10a3930533697a5eabac28981bf559acd6e1f4a" }
epaint = { git = "https://github.com/crmne/egui", rev = "f10a3930533697a5eabac28981bf559acd6e1f4a" }
epaint_default_fonts = { git = "https://github.com/crmne/egui", rev = "f10a3930533697a5eabac28981bf559acd6e1f4a" }
winit = { git = "https://github.com/crmne/winit", rev = "87de1de06e4561e7a77a1f05ab337fbaac4adbb9" }
```

Patch every egui crate the app uses from the same revision, so they share one
`emath` and `epaint` (add `egui_kittest` if the app's tests use it), and move
egui and winit together: the egui revision is built against that winit, and
mixing incompatible revisions can fail to build. An app that compensated for the zoom shrink
itself (a `window_builder` that scales the restored size) drops that code when
it moves to `apps-0.38` (egui `0d4f3c10`), or the size is scaled twice. Cargo warns
about a patch for a crate the app does not use (`egui_extras`, say); leave
that line out. Since egui 0.37.0 (emilk/egui#8621), a window or
menu is left out of the accessibility tree on the frame that sizes it, so a
test that reads the tree right after opening one runs one more frame first.

fastframe-ui puts right-to-left labels in reading order only on the apps'
fork (`apps-0.38` for egui 0.38), whose glyphs carry what that needs, and a library cannot
see which egui an app patches in. An app on that fork also sets
`FASTFRAME_EGUI_BIDI = "1"` under `[env]` in its `.cargo/config.toml`; see
`fastframe_ui::bidi`. Setting it with stock egui fails to build.

fastframe-shell answers a macOS quit Apple Event's sender (a logout, a
shutdown, Activity Monitor, the Dock's Quit) with the app's real decision only
on the apps' winit fork, which keeps the sender waiting for it. Only an app
that turns on winit's `macos-quit-as-close` feature needs this: it sets
`FASTFRAME_WINIT_QUIT_REPLY = "1"` under `[env]` in its
`.cargo/config.toml` as well. An app without that feature leaves it unset;
winit then quits on its own and the sender gets success. Without it, a quit the app accepts still
answers success, but a quit it declines (to hide or keep running headless)
leaves the sender waiting until its own time limit. Setting it with stock
winit, or without `macos-quit-as-close`, fails to build.

What the forks carry, and where each patch stands upstream. Each patch goes
upstream as a pull request and stays in the fork until an egui or winit
release includes it; then the fork drops it.

| Fix | Fork | Upstream |
| --- | --- | --- |
| Right-to-left text shaped in its direction, wrapped in reading order, with the caret, arrows and selection following it | egui `8eb085aa`, `f06fffe1`, `8ef56509` | [emilk/egui#8577](https://github.com/emilk/egui/pull/8577), open |
| No busy loop while waiting for a redraw | included in 0.36.2, removed from the patch stack | [emilk/egui#8398](https://github.com/emilk/egui/pull/8398), merged |
| No freeze when a Wayland window is hidden: frames paced by the compositor's callbacks | in 0.37.0, removed from the patch stack | [emilk/egui#8631](https://github.com/emilk/egui/pull/8631), in 0.37.0 |
| The same, eframe's side of winit's `Occluded` | egui `d5806bd0` | [emilk/egui#8660](https://github.com/emilk/egui/pull/8660), closed |
| The xdg-shell `suspended` state reported as `Occluded` | winit `a51e41b2` | [rust-windowing/winit#4709](https://github.com/rust-windowing/winit/pull/4709) and [#4710](https://github.com/rust-windowing/winit/pull/4710) (0.30), open |
| Paste and file drops together on Wayland: one data device for both (crmne/spotifast#614) | winit `1a8306ad`, `fb8b24c3`; egui `3a370802` | [rust-windowing/winit#4729](https://github.com/rust-windowing/winit/pull/4729) (0.30), open; on winit's main branch, the clipboard pull request [#4658](https://github.com/rust-windowing/winit/pull/4658) uses the same data device. [emilk/egui#8657](https://github.com/emilk/egui/pull/8657), a draft that waits for winit#4729 |
| Each emoji one emoji wide (families, skin tones, keycaps, flags) | egui `5d00149f` | not proposed: egui's main branch already draws each of these one emoji wide through the system's colour emoji fonts, and the patch only changes the monochrome fonts an app opts into |
| No runaway resizing on Windows when a window moves between monitors of different scale | winit `f4fed12c` | on winit's main branch (`39c4009c`); the fork carries it for 0.30 |
| macOS Quit through close requests, behind a feature | winit `a7b78b27`, and `a9160675` adds `take_quit_request` to tell a Quit from a close click; `87de1de0` keeps a quit Apple Event's sender waiting for the app's answer (`reply_to_quit_request`) | [rust-windowing/winit#4692](https://github.com/rust-windowing/winit/pull/4692), open |
| A focus request for a widget not drawn yet no longer crashes accessibility on Windows and macOS | in 0.37.0, removed from the patch stack | [emilk/egui#8621](https://github.com/emilk/egui/pull/8621), in 0.37.0 |
| Windows starts on OpenGL drivers older than 3.3: a compatibility-profile fallback | in 0.37.0, removed from the patch stack | [emilk/egui#8655](https://github.com/emilk/egui/pull/8655), in 0.37.0 |
| A window keeps its size across restarts at any interface zoom | egui `0d4f3c10` | [emilk/egui#8656](https://github.com/emilk/egui/pull/8656), open |
| A closed window leaves the screen on Touch Bar Macs | winit `ed7caa90` | [rust-windowing/winit#4728](https://github.com/rust-windowing/winit/pull/4728), a draft until confirmed on a Touch Bar Mac |
| Transparent undecorated windows on Windows get no system shadow unless they ask for one | egui `20d11aa9` | [emilk/egui#8834](https://github.com/emilk/egui/pull/8834), open |
| Smooth frame pacing on Windows with glow: frames wait on `DwmFlush` instead of a vsync swap | egui `7472df6a` | [emilk/egui#8900](https://github.com/emilk/egui/pull/8900), open |
| No accessibility bookkeeping while no screen reader listens: no context lock per widget for an empty node | egui `e94b3564` | [emilk/egui#9014](https://github.com/emilk/egui/pull/9014), open |
| A scroll target lands on the frame it is asked, not one frame later | egui `f10a3930` | [emilk/egui#9015](https://github.com/emilk/egui/pull/9015), open |
| A Wayland connection the compositor closed is reported as an error instead of panicking | egui `fcad9947` | [emilk/egui#8969](https://github.com/emilk/egui/pull/8969), open |
| Wayland touchpads scroll as far as they do in GTK | egui `dbc0d6e1` | [emilk/egui#8985](https://github.com/emilk/egui/pull/8985), open |
| One glyph per character when a cluster shapes into more glyphs, so carets, clicks and selection stay on character edges | egui `8ced38c5` | [emilk/egui#8990](https://github.com/emilk/egui/pull/8990), open |
| Text at a new size no longer re-analyses an auto-hinted font (Inter, emoji fonts): about 40% faster first layout | egui `159cd8d6` | [emilk/egui#8911](https://github.com/emilk/egui/pull/8911), merged after 0.38.0 |
| Input methods can delete text around the caret: winit's `Ime::DeleteSurrounding` forwarded to egui | egui `f61df739` | not proposed upstream yet |

On stock egui and winit, fastframe still builds and works, without these
fixes.

A future `forks.toml`, with a generator that writes each app's patch section
and a CI check that they agree, will keep those pins in one place. It does not
exist yet; until then, this section has the current revisions, and a fastframe
release that needs newer ones says so in its notes.
