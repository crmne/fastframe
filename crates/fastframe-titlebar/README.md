# fastframe-titlebar

The title bar an egui app draws itself.

On macOS the apps run their content under a hidden title bar and keep the
native traffic lights: only AppKit's own buttons offer the zoom button's
tiling menu, Option-click and the inactive look. On Windows and Linux the user
can turn the platform's frame off, and the app then draws the buttons too.
This crate holds what such a header needs on all three.

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| `drag` | drag from the press itself; double-click as System Settings says | drag; double-click maximizes or restores; right-click asks for the window menu | same as Windows |
| `footprint` | the traffic lights' room | the three buttons' room | the desktop's buttons' room, at either end |
| `controls` | nothing (native traffic lights) | square caption buttons, red under Close | GNOME's round buttons in GNOME's or KWin's button layout, with the icon theme's glyphs |
| `set_mirrored` | nothing (AppKit places the traffic lights) | the buttons at the left, Close at the edge | the desktop's layout mirrored |
| `resize` | nothing (native edges) | edges and corners | edges and corners |
| `window_menu` | nothing | the system menu | the compositor's window menu on Wayland; nothing on X11 |

On Windows and Linux everything waits for the user's choice (`set_enabled`)
and does nothing in full screen. On macOS `drag` and `footprint` always work
outside full screen.

## Usage

```rust
// At startup, before the first window:
fastframe_titlebar::init(); // GNOME's or KWin's button layout, and the icons
fastframe_titlebar::set_enabled(settings.custom_titlebar);
let viewport = egui::ViewportBuilder::default()
    // macOS: content under a hidden title bar, traffic lights kept.
    .with_fullsize_content_view(cfg!(target_os = "macos"))
    .with_titlebar_shown(!cfg!(target_os = "macos"))
    .with_title_shown(!cfg!(target_os = "macos"))
    // Windows and Linux: no frame when the user chose the app's own.
    .with_decorations(!fastframe_titlebar::enabled());

// Once per context, after egui's SVG loaders:
fastframe_titlebar::install(&ctx);

// In logic, every frame (macOS; nothing elsewhere):
fastframe_titlebar::align_traffic_lights(frame, ctx, HEADER_HEIGHT);

// Each frame, before the header, in an app with right-to-left languages:
fastframe_titlebar::set_mirrored(&ctx, locale_is_rtl);

// In the header:
let room = fastframe_titlebar::footprint(ui.ctx(), HEADER_HEIGHT);
let header = ui.max_rect();
fastframe_titlebar::drag(ui, header); // before the header's own widgets
ui.add_space(room.left);
let reserve = room.reserve(header.width(), MIN_CONTENT);
// ... the header's widgets, leaving reserve.inline_width free at the right,
// or moved down by reserve.push_down when the header is too narrow.
fastframe_titlebar::controls(
    ui,
    &fastframe_titlebar::Style {
        icon: palette.secondary,
        button: palette.surface_hover,
        header_height: HEADER_HEIGHT,
    },
    &fastframe_titlebar::Labels {
        minimize: &gettext("Minimize"),
        maximize: &gettext("Maximize"),
        restore: &gettext("Restore"),
        close: &gettext("Close"),
    },
);
fastframe_titlebar::resize(ui); // after the window's content

// Each frame, after the header:
fastframe_titlebar::window_menu(frame, ctx);
```

`drag` registers its area before the widgets inside it, so they keep their
clicks; call it for every strip that should move the window (the top of each
panel, say). `controls` draws in egui's foreground layer, over every panel.

## The details

- **macOS drag.** AppKit starts a window drag only from the mouse-down
  that began it, so `drag` starts it on the press, not once the pointer
  moves. egui handles the press after AppKit has moved on (with a Force Touch
  trackpad, often to a pressure event), so a local event monitor keeps each
  mouse-down, and the press uses it once: for its click count, and as the
  event the drag starts from. `align_traffic_lights` names the root
  viewport's window, so a press in one window never acts on another; a child
  viewport's header reads the current event, as before.
  AppKit can zoom the window during the drag started by the first press.
  For Zoom, the crate compares the window frame at the second press with
  its frame on release. It requests a zoom only if the frame stayed the
  same. This keeps a second zoom from undoing the first. AppKit handles
  Fill during the drag. The crate defers Minimize until drawing finishes.
- **Windows buttons** are 36 points wide and fill the header's height. On a
  maximized window they reach the top and right edges, so a pointer pushed
  along the top edge or into the corner lands on them, as on Windows' own
  title bar; otherwise they start where the resize border ends, 5 points in.
  They have Windows' square caption feedback: a light wash over Minimize and
  Maximize, red (232, 17, 35) under Close, dimmer while pressed.
- **Linux buttons** follow GNOME's `button-layout` (`appmenu:close` by
  default on GNOME), or on KDE Plasma KWin's `ButtonsOnLeft` and
  `ButtonsOnRight`; minimize, maximize and close elsewhere. KWin's come from
  the user's `~/.config/kwinrc`, then the Plasma global theme's
  `~/.config/kdedefaults/kwinrc`, then KWin's own defaults, and an empty
  layout stays empty. Inside a Flatpak the host's `kwinrc` is out of sight,
  so the buttons take KWin's defaults there. They are 28 points round, 14
  points from the edges. The glyphs are the icon theme's
  `window-*-symbolic` icons, filled white so egui can tint them, with Lucide
  outlines when the theme has none.
- **Right to left.** With `set_mirrored(ctx, true)` the buttons change ends
  and order, so a mirrored interface keeps them opposite its navigation, as
  Windows and GNOME do in a right-to-left language: Close is at the left edge
  on Windows, and `Footprint::left` holds the room. `layout` still returns
  the desktop's own; `Layout::mirrored` gives the other.
- **Resizing** starts within 5 points of an edge, or 10 points along it from
  a corner, and not while the window is maximized.
- **Window menu.** A right-click on a `drag` area asks for the menu a native
  title bar opens there: move, resize, keep above, other desktops, close.
  `drag` notes the press, as Wayland compositors check the menu against it,
  and `window_menu` opens it through winit, so call it in the same frame,
  after the header. winit has no window menu on X11. It serves the root
  viewport only: eframe's frame holds just the root's window, so a
  right-click on a child viewport's header opens nothing.
- **Traffic lights.** `align_traffic_lights(frame, ctx, header_height)`
  centres them on the header's centre line in their usual columns. AppKit
  puts them back for its own 28-point bar during layout passes, so call it
  every frame (it changes nothing when they are in place). The height is in
  egui points and scales with zoom; their room does not. The buttons keep
  the spacing AppKit gives them (20 points apart before macOS 26, 23 from
  it), and their room is measured from the zoom button's right edge once
  they are aligned, with `TRAFFIC_LIGHTS_WIDTH` (84 AppKit points) until
  then.
  `align_traffic_lights_at(frame, ctx, header_height, left)` puts the close
  button `left` AppKit points in instead of 16, for a header whose layout
  starts further in; once the buttons are aligned, `footprint` measures
  them where they are, so it includes the extra room.
- **The double-click setting** is System Settings, Desktop & Dock,
  "Double-click a window's title bar to", read from `AppleActionOnDoubleClick`
  (Zoom is stored as `Maximize`), falling back to the older
  `AppleMiniaturizeOnDoubleClick`. A value the crate does not know does
  nothing.
- **Room for the header.** `Footprint::reserve(width, min_content)` puts a
  header beside the right-hand buttons while both fit, and under the caption
  row otherwise. Which panel moves down is the app's choice.

It came from Spotifast's custom title bar (Windows and Linux) and its macOS
header drag, which ZapFast and Solco each wrote a part of, and replaces
`fastframe-macos`, whose traffic-light alignment came from ZapFast and Solco.

## Unsafe code

The workspace forbids unsafe code. This crate lowers that to `deny` and
allows it only in `src/macos/appkit.rs`, each block with a safety note.

## Not here: application menus

ZapFast builds its macOS menu bar with muda and keeps it alive across window
recreation; Spotifast builds its own with AppKit directly (plus a Touch Bar
guard); Solco has none. They share too little to extract a menu model yet.
