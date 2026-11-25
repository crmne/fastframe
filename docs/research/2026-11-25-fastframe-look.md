# The Fastframe look

fastframe-ui gets a look of its own, so an app built with it is recognisable as a fastframe app: not shadcn/ui's web look (which `Look::gpui_kit()` keeps, unchanged, as the base) and never a platform's (no macOS, GTK or Windows). This note sets out the mechanism every look uses, then the first candidate, **Fastframe**, distilled from what ZapFast, Spotifast, TonePush and Solco already share. The numbers behind each choice come from those apps' theme and widget code; see "Where it comes from" at the end.

## The mechanism: a `Look`

A `Look` (`crates/fastframe-ui/src/look.rs`) is everything that makes an app look like itself, set once:

```rust
fastframe_ui::set_look(ctx, Look::fastframe());
// later, to follow the system appearance:
fastframe_ui::apply(ctx, fastframe_ui::look(ctx).theme(dark).clone());
```

It holds a light and a dark `Theme` and, per environment key, the look's styles:

- `look.style::<K>(value)`: the style every component reading key `K` draws with when neither it nor the area around it names one.
- `look.replace::<K, B>(value)`: drawn wherever a component would draw the built-in style `B`, whether the component names `B`, the area around it sets `B`, or `B` is its default. This is how a look restyles a checkbox, an outline button or a segmented control that a story or an app names explicitly, the way SwiftUI's `.toggleStyle(.checkbox)` names a kind and the platform draws it.

Resolution is: the component's own style, else the environment's (`ui.button_style(..)`), else the look's default, else the built-in default; and when the result is a built-in style the look replaces, the replacement. An app's own style types are never replaced.

Cost: the look's values sit at the bottom of each key's environment slot, so resolving a style is still the one `ctx.data_mut` lookup the environment read already was (`environment::style`), with no allocation; a component that names its own style now makes that one lookup too, to check for a replacement. Style traits gained `Any` as a supertrait so a replacement can be keyed by the built-in's `TypeId`; style objects are therefore `'static` (`&'a (dyn ButtonStyle + 'static)`), which every style in the workspace already was.

Crates beside fastframe-ui use the same map: each declares its key (`fastframe_ui_dock::DockStyleKey`, `fastframe_ui_diff::DiffStyleKey`, `fastframe_ui_editor::CodeEditorStyleKey`) with `environment::Key` and `environment::StyleKey`, resolves it with `environment::style`, and an app adds its styles to its look: `Look::fastframe().replace::<DockStyleKey, dock_styles::Standard>(Arc::new(dock_styles::Fastframe))`. fastframe-ui never depends on them. I chose the typed map over a `set_look` hook per crate because a hook would need its own storage, its own reset when the look changes and its own lookup per widget; the map gets all three from the environment for free.

What else the theme carries for a look, beyond colours:

| Token | What it is | gpui-kit | Fastframe |
|---|---|---|---|
| `Theme::controls` (`ControlSizes`) | height, padding, text and icon size per `Size`, and field heights | 20/24/32/32, fields 20/24/32/44 | 20/24/28/32, fields the same |
| `Theme::elevation` (`Elevation`) | shadows: raised, popover, dialog | `None`: each surface keeps its own gpui-kit shadow | see below |
| `TextStyles::section` with `TextStyle::tracking` and `uppercase` | the caption over a group | 12 semibold, unused | 11 semibold capitals, +0.8 |
| `radius`, `radius_lg`, `font_size`, `text_styles`, `motion` | as before | 6, 8, 14 | 7, 10, 13 |

Hooks added to styles so a look can change what the component measures: `ButtonStyle::font`, `GroupBoxStyle::title_style`, `MenuStyle::row_height`. `Look::themed(palette)` puts a look's sizes, type, motion and depth on another theme's colours (the gallery uses it for the bundled presets).

To build a new look: write its palette as a gpui-kit theme file, dress the two themes with its tokens, write one style per component (an enum whose variants stand for the built-ins it replaces is the simplest), and register them in a constructor like `Look::fastframe()` in `crates/fastframe-ui/src/fastframe_styles/mod.rs`. Add it to `LOOKS` in `gallery/src/app.rs` to see every story in it (`?look=<name>`).

## Fastframe: principles

1. **Desktop density.** Controls are 28 points tall at the default size: the height every one of the four apps gives a menu row, Solco a nav row, and about what TonePush and Solco give a button (30). A toolbar button, a text field, a pop-up and a sidebar row line up on one 4-point grid. Small is 24, extra small 20, large 32. Text is Inter at 13 (all four apps set buttons at 13).
2. **Pills for actions, soft corners for containers.** Labelled buttons and toggle buttons are pills (ZapFast, Spotifast). Fields and pop-ups have 7-point corners, cards and menus 10 (TonePush and Solco's menus), segmented tracks 8 with the lifted segment 6, so the curves stay concentric.
3. **Depth where something floats or can be pressed, none elsewhere.** Neutral buttons, the switch's thumb, the pop-up button and the lifted segment are raised: a soft one-point shadow and, in dark, a lit top edge (ZapFast's raised recipe); in light, a hairline. Pressing sinks a control: its shadow goes and its fill darkens. Menus and popovers float on a 24-point blur. Cards, settings groups, alerts and tables sit flat.
4. **One accent, used for state.** A restrained warm-neutral palette (paper in light, graphite in dark) with one accent, fastframe's own orange from its logo. The accent fills primary actions, switches and checked boxes, marks focus, and washes what is selected (12 per cent in light, 20 in dark), as ZapFast, Spotifast and Solco wash their selections. Danger, warning, success and info appear only on what they describe.
5. **Captions with character.** Group titles are 11-point semibold capitals tracked +0.8 points in the secondary colour (Solco's and TonePush's), set from `TextStyles::section`, on group boxes and sidebar groups. Titles otherwise are semibold, never bold.
6. **Text centred on its ink.** Inherited from fastframe-ui: labels are centred on their capitals, not egui's text box.
7. **Crisp hairlines.** Card, alert and tab-rule edges are one physical pixel wide on pixel-snapped rects (Solco's `1/ppp` hairlines), so they stay sharp at 125 and 150 per cent.
8. **Focus that reads everywhere.** The keyboard focus ring is two points of the accent one point clear of the control, so it reads on an accent fill, on paper and on graphite; fields show focus with an accent edge and a three-point accent halo instead (TonePush's search field).
9. **Calm, paced motion.** 0.12 s for small things (ZapFast and Spotifast's 0.12), 0.2 s for things moving in place, 0.32 s for large travel, all easing out. The switch's thumb grows as it slides on, so on and off differ by shape as well as colour (ZapFast, for WCAG 1.4.1).

## Fastframe: tokens

Colours (the gpui-kit theme file `crates/fastframe-ui/themes/fastframe.json` holds every key):

| Role | Light | Dark |
|---|---|---|
| Page (`background`) | `#fcfbf9` | `#141518` |
| Panel (`sidebar`, title and status bars) | `#f4f3ef` | `#18191d` |
| Raised surface, popover | `#ffffff` | `#202227` |
| Card (`group_box`) | `#ffffff` | `#1b1c20` |
| Neutral fill / hover / pressed (`secondary`) | `#efeee9` / `#e7e6e0` / `#dddbd4` | `#26282d` / `#2e3036` / `#373a41` |
| Sunken track (`tab_bar_segmented`) | `#ebeae5` | `#0f1013` |
| Hairline (`border`) / field edge (`input`) | `#e4e2dc` / `#d5d3cc` | `#2b2d33` / `#3a3d44` |
| Ink / secondary text | `#1c1c1e` / `#68696e` | `#ecebe7` / `#9fa1a8` |
| Accent / hover / pressed / on accent | `#d9412b` / `#c93a24` / `#b8361f` / `#ffffff` | `#f4683a` / `#f7835c` / `#d9412b` / `#2a1006` |
| Link | `#c93a24` | `#f4683a` |
| Danger (rose crimson, kept apart from the orange accent) | `#be1550` | `#f5577d` |
| Warning | `#b5761c` | `#edc04e` |
| Success | `#1f8f5c` | `#4cc38a` |
| Info | `#2f6bd0` | `#74a6ff` |
| Switch track off / thumb | `#d9d7d0` / `#ffffff` | `#3a3d44` / `#f4f3f0` |
| Selection wash | accent at 12 % | accent at 20 % |

Sizes:

| Token | XSmall | Small | Medium | Large |
|---|---|---|---|---|
| Control and field height | 20 | 24 | 28 | 32 |
| Text size | 11 | 12 | 13 | 14 |
| Icon size | 12 | 14 | 15 | 16 |
| Button padding (pill) | 8 | 10 | 14 | 16 |
| Switch track | 26×16 | 32×18 | 38×22 | 44×26 |
| Checkbox and radio | 12 | 14 | 16 | 18 |
| Progress bar | 2 | 3 | 4 | 6 |

Radii: fields and pop-ups 7, cards, alerts and menus 10, menu rows 6, segmented track 8 (segment 6), checkbox a quarter of its side, everything pressable and labelled a pill.

Type scale (Inter): large title 24/30 semibold, title 20/26, title 2 17/22, title 3 15/20, headline 13/18 semibold, body 13/18, callout 12/16, subheadline 12/16, caption 11/14, section caption 11/14 semibold capitals +0.8.

Elevation:

| | Light | Dark |
|---|---|---|
| Raised | 0,1 blur 3, black 10 % | 0,1 blur 3, black 43 % |
| Popover | 0,8 blur 24, black 14 % | 0,8 blur 24, black 55 % |
| Dialog | 0,16 blur 48, black 19 % | 0,16 blur 48, black 67 % |

Motion: quick 0.12 s, standard 0.2 s, slow 0.32 s, ease-out cubic.

## Fastframe: what each style does

All in `crates/fastframe-ui/src/fastframe_styles/`, public as `fastframe_ui::fastframe_styles::*`.

| Component | Style | What it draws |
|---|---|---|
| Button | `Button::{Standard, Outline, Ghost, Link, Plain}` | Standard: a raised neutral pill, or a pill filled with its tint (primary, destructive), lit along its top, semibold; pressing sinks it. Outline: a hairline pill, in the tint when it has one. Ghost: nothing until hovered; the accent wash while selected. Link: accent text, underlined on hover. Labels in medium weight. A button that names its own corners keeps them; one inside a `ButtonGroup` draws flat. |
| Toggle | `Toggle::{Switch, Checkbox, Button, OutlineButton}` | A 38×22 switch whose raised thumb grows as it slides on; a 16-point checkbox with a heavy check; pill toggle buttons washed with the accent when on. |
| Picker | `Picker::{Menu, Radio, Segmented}` | A raised pop-up button with up and down chevrons; round radios that fill with the accent around a white dot; a sunken track with the chosen segment lifted. Tiles, cards and picture cards keep their built-in (app-derived) drawing. |
| Input (and every field that draws through it) | `Input::Bordered` | A well: white on paper, darker than the page in dark, a hairline edge that turns accent with a halo when focused and danger when invalid. Inline and plain keep their drawing. |
| Date picker | `DatePicker::{Field, Graphical}` | The field as the input well; the inline calendar on a flat card. |
| Progress | `Progress::{Automatic, Linear, Circular, Ring}` | A 4-point pill bar; the four apps' turning arc (three quarters of a turn, round ends, secondary colour); a ring with a round-ended arc. Orbit, dots and bars keep their drawing. |
| Disclosure | `Disclosure::{Row, Accordion}` | A 28-point row with a chevron turning from right to down; accordion items with the chevron at the end turning half a turn, titles in medium weight. |
| Alert | `Alert::{Standard, Banner, Callout}` | A soft wash of the tint (10 % light, 16 % dark) with a hairline of it, the icon in the tint and the words in the ink; neutral when untinted; banners square and centred. |
| Group box | `GroupBox::{Card (look default), Plain, Fill, Outline}` | A flat card with a hairline and the large radius under a section caption. `Card` is the look's default, so a group that names `Plain` still draws plain. |
| Tab bar | `TabBar::{Standard, Underline, Outline, Pill, Segmented}` | Underlined tabs over a hairline, the ink underline sliding; outline pills with the chosen one raised; pills with an accent wash; the lifted segmented track. |
| Menu | `Menu` | The popover surface, radius 10, popup shadow, hairline edge, 28-point rows with a neutral highlight, destructive rows in danger. |
| Tag | `Tag::{Filled, Outline}` | Small pills in the tag's colours. |
| Badge | `Badge` | A count pill or dot cut out of what it sits on by a ring of the page colour. |
| Drag | `Drag::{Standard, Outline}` | A floating ghost card with the popup shadow; dashed or solid accent drop targets with the accent wash under a drag. |
| Editable text | `EditableText::{Field, Underline}` | A soft fill on hover and the input well while renaming; TonePush's underline. |
| Dock (fastframe-ui-dock) | `dock_styles::Fastframe` | The tab bar on the panel colour at the look's control height, the chosen tab on the page colour. |

Components without styles (lists, tables, sidebars, settings, dialogs, popovers, tooltips) take the look through its theme: colours, radii, the body text size, the popover and dialog shadows, and the sidebar's group captions.

## Where it comes from

| Choice | ZapFast | Spotifast | TonePush | Solco |
|---|---|---|---|---|
| 28-point rows and controls | menu rows 28 | menu rows 28 | menu rows 28, buttons 30 | menu and nav rows 28, buttons 30 |
| Pill buttons | yes | yes | radius 8 | radius 6 |
| 13-point button text | semibold 13 | semibold 13 | 13 | semibold 13 |
| Switch about 38×22 | 40×22, knob grows | 40×22 | 34×20 | 38×22 |
| Checkbox 15-16, stroke 1.5 | round | round | 16, radius 4 | 15, radius 4 |
| Raised surfaces | lit top edge, 0,2/6 shadow | drop shadow (dark) | primary glow and top line | panel mesh shadow |
| Popup shadow 0,8/24 | 0,6/20 | 0,6/20 | 0,8/24 | 0,8/24 |
| Menu radius 10 | 8 | 8 | 10 | 10 |
| Caption 11 semibold caps tracked | bold 17 titles | bold 18 with accent bar | 11 semibold caps +0.07em | 11 semibold caps +0.8 |
| Accent selection wash | 0.18 | 0.20 | neutral | 0.18 |
| Segmented lift | | | yes | accent wash |
| 0.12 s motion | 0.12 | 0.12 | egui default | egui default |
| Physical-pixel hairlines | | | | yes |

The accent is fastframe's own: the two ends of its logo tile's gradient. Light mode fills with the bottom, `#d9412b`, carrying white as the logo does (4.4:1), and sets links in the deeper `#c93a24` (4.9:1 on paper); dark mode fills with the top, `#f4683a`, carrying dark text (5.9:1; white would be 3:1), and uses it for links too (5.6:1 on graphite). It is none of the apps' accents (ZapFast and Spotifast green, TonePush amber, Solco violet), so a fastframe app reads as fastframe's.
