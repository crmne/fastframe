# fastframe-ui

Themed egui components modelled on [gpui-kit](https://gpui-kit.com/): the
same variants, sizes and theme colours, drawn with egui. Every gpui-kit theme
file loads unchanged, and the 21 themes gpui-kit bundles come with the crate.

Each component has a page on [fastframe.dev](https://fastframe.dev/components/)
that runs it in the browser beside its code. To see them all locally, run the
gallery: `cargo run -p fastframe-gallery`.

```toml
[dependencies]
fastframe-ui = { git = "https://github.com/crmne/fastframe", tag = "v0.17.1" }
```

## Use

Components are ordinary egui widgets:

```rust
use fastframe_ui::{Button, UiExt, button_styles};

fn toolbar(ui: &mut egui::Ui) {
    if ui.add(Button::primary("Save")).clicked() {
        // save
    }
    ui.add(Button::destructive("Delete").small());
    ui.button_style(button_styles::Ghost, |ui| {
        ui.add(Button::new("Cut"));
        ui.add(Button::new("Copy"));
    });
}
```

As in SwiftUI, a component says what it is and a style decides how it
looks. A button has a role (primary, destructive, cancel), a tint and a
size; a `ButtonStyle` draws it. The built-in styles draw gpui-kit's
buttons; write your own by implementing `ButtonStyle`, and set it for one
button with `.style(&MyStyle)` or for everything inside a closure with
`ui.button_style(MyStyle, |ui| ...)`. `ui.control_size(Size::Small, ...)`
does the same for sizes.

Text works the same way. A `TextRole` (title, headline, body, caption...)
says what a piece of text is, and the theme's type scale says how large
and heavy that is: `Label::new("12 items").font(TextRole::Caption)` for one
label, `ui.text_style(TextRole::Caption, |ui| ...)` for everything inside.
Transitions name a `Speed` (quick, standard, slow) rather than seconds, and
`fastframe_ui::motion` animates with the theme's durations and curves,
holding still when the app asks for reduced motion. `ViewThatFits` draws
the first of several layouts that fits the width, measuring each once.

With no theme set they draw in gpui-kit's default light or dark theme,
following egui's appearance. To choose one, apply it once at startup or when
the user picks another:

```rust
fn use_catppuccin(ctx: &egui::Context, dark: bool) {
    let families = fastframe_ui::presets::families();
    let theme = families
        .iter()
        .find(|family| family.name == "Catppuccin")
        .and_then(|family| family.for_dark(dark))
        .cloned()
        .unwrap_or_else(|| fastframe_ui::Theme::for_dark(dark));
    fastframe_ui::apply(ctx, theme);
}
```

`apply` also gives egui's own widgets the theme's colours. Use `set_theme`
instead to theme only the components and keep your own egui visuals.

## Looks

A `Look` is everything that makes an app look like itself, set once: a
light and a dark theme (colours, radii, density, type scale, motion,
shadows) and a style for every component. Components draw with their own
style, else the one set around them, else the look's.

```rust
fn setup(ctx: &egui::Context) {
    fastframe_ui::set_look(ctx, fastframe_ui::Look::fastframe());
}
```

- `Look::shadcn()`: shadcn/ui's look as gpui-kit ports it, and the
  default.
- `Look::fastframe()`: fastframe-ui's own, from the desktop look its apps
  share: 28-point controls, pill buttons, raised surfaces, tracked
  captions, an ink primary. Its styles are in `fastframe_styles`; the
  design note is `docs/research/2026-11-25-fastframe-look.md`.
- `Look::signal()` and `Look::studio()`: two more of fastframe-ui's own,
  in `signal_styles` and `studio_styles`.
- `Look::new(name, light, dark).style::<Key>(..).replace::<Key, BuiltIn>(..)`:
  your own, giving a default style for a component or replacing one of its
  built-in styles wherever it is drawn.

### Palettes

Colour is an axis of its own. A `Palette` holds the colours that carry the
accent (primary fills, the focus ring, the caret, links, text selection,
selected rows, the chart ramp) and any look takes any palette; neutrals
and state colours stay the look's:

```rust
use fastframe_ui::{Look, Palette};

fn setup(ctx: &egui::Context) {
    fastframe_ui::set_look(ctx, Look::fastframe().with_palette(Palette::blue()));
}
```

The built-in palettes, after shadcn/ui's colour themes: `Palette::neutral()`
(ink as the primary, shadcn's default; Fastframe's adds the logo's orange to focus, the caret and selected text with `with_focus_from`), `orange()`
(fastframe's logo), `blue()`, `green()`, `violet()`, `rose()` and `cyan()`
(Studio's). `Theme::with_palette` does the same for a single theme, and
`Palette::from_themes` reads one out of any theme file.

Components without a style of their own (lists, tables, trees, sidebars,
dialogs, sheets, popovers, tooltips, notifications, calendars, settings and
the rest) take the look through its theme: colours, the type scale,
`ControlSizes`, `Elevation`, and `Theme::metrics` (`fastframe_ui::metrics`)
for their row heights, padding and corners.

## Themes

- `Theme::light()` and `Theme::dark()`: gpui-kit's defaults (shadcn/ui's
  neutral palette).
- `presets::families()`: the bundled themes, one family per file, each with
  its light and dark forms.
- `Theme::parse_file(json)`: any gpui-kit theme file. Colours a theme leaves
  out derive from the ones it sets, as gpui-kit derives them.
- `Theme::from_base_colors(name, dark, lookup)`: a theme from the sixteen
  colour names every fastframe app's palette understands (see
  [fastframe-theme](../fastframe-theme)), so an app's own palette drives the
  components.

Every colour is a public field, named as in gpui-kit, so an app can adjust a
theme after loading it.

## Licence

The crate is MIT. The bundled theme files are gpui-kit's (Apache-2.0) and the
bundled icons are Lucide's (ISC); see [NOTICE](NOTICE).
