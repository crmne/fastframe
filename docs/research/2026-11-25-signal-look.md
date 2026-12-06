# The Signal look

A third candidate for fastframe-ui's own look, beside **fastframe** (refined, desktop-dense, pills, ink with the logo's orange on focus, fastframe's own; `docs/research/2026-11-25-fastframe-look.md`, which also explains the `Look` mechanism) and **Studio** (a dense dark pro tool). fastframe is the safe candidate; Signal is the bold one. It uses the same mechanism: `fastframe_ui::set_look(ctx, Look::signal())`, styles in `crates/fastframe-ui/src/signal_styles/`, its greys in `crates/fastframe-ui/themes/signal.json`, `?look=signal` in the gallery.

Since 2026-11-26 Signal is drawn by default in the Signal theme: its own greys with ink as the signal colour, so keys, LEDs and lit bars light in ink. The hot orange described below is the "Signal orange" theme (`Look::signal().with_theme(Theme::signal_orange())`, gallery `?look=signal&theme=signal-orange`).

## The idea

Signal draws a fastframe app as an instrument panel. Everything you press is a **key**: a face standing on a visible lip that sinks onto it when pressed, as TonePush's footswitches and the decks Solco prepares music for do; everything you type or slide in is a **well**, shaded along its top. One hot **signal** colour lights only what is on, chosen or live, as a lit bar or an LED that glows in the dark (TonePush's LEDs, Spotifast's accent bar), on warm bone in light and near-black in dark, under captions set in wide capitals like the labels printed on a panel.

The point is recognition at a glance: a lip under every button, an orange-lit current thing and silkscreen captions do not appear together in shadcn, macOS, GTK or Windows, and they survive a thumbnail. Depth is drawn with thickness rather than blur, so it stays crisp at desktop density and costs no more than two rectangles.

## Principles

1. **Keys stand on a lip.** A standard button, a pop-up button, a toggle button and a switch's thumb are keys: a face on a lip two points deep at the default size (1.5 extra small, 2.5 large), the lip a darker step of the face (a grey under white in light, the face's colour at half brightness in dark, a burnt orange under the signal). Pressing drops the face onto the lip and its label moves with it; a toggle button that is on stays down. Depth comes from the lip, never from a blurred shadow, so a key reads as pressable in a crowded toolbar.
2. **Wells are sunken.** Text fields, checkboxes, radios, switch slots, segmented trays and tab trays are wells: a fill with a one-point shade along the top, curving into the corners. Light wells are white on bone, dark wells darker than the page.
3. **One signal, for what is lit.** The signal orange (`#ff5f1a` light, `#ff6a26` dark) marks only state: the primary action, a switch or checkbox that is on, the chosen segment, the current tab, the row the keyboard is on, focus, progress. On a filled signal surface the ink is dark (`#171615`), not white, which is both bolder and more legible than white on orange. In dark themes everything lit glows with a soft halo of its colour, as an LED does.
4. **The lit bar marks the current thing.** A short rounded bar of the signal sits under the current tab, at the leading edge of the selected sidebar row and of the highlighted menu row, under the label of a latched key or a chosen toolbar button. One mark, everywhere something is "here".
5. **Machined corners.** Controls have 5-point corners, plates and menus 8, tags 3; nothing is a pill unless it asks (counts and tags that ask for full rounding). This is the clearest silhouette difference from fastframe's pills.
6. **Silkscreen captions, confident titles.** Group and sidebar captions are 10.5-point bold capitals tracked 1.3 points in the secondary colour, like a label printed on hardware (Solco's and TonePush's captions, spaced further). Titles are bold and set tight (-0.2 to -0.6 points), the voice of ZapFast's and Spotifast's bold titles. Body text is Inter at 13.
7. **Meters, not bars.** Progress is drawn in segments that light, as the level meters on a mixer: a row of small segments for linear progress, a ring of ticks for a ring, a dial of eight ticks stepping round for a spinner.
8. **Marks that say the state.** A switch shows an I while on and an O while off, as hardware switches do, so on and off differ by mark as well as colour (WCAG 1.4.1). A disclosure's pointer is a solid triangle that lights as it opens; an accordion's plus folds into a minus.
9. **Mechanical motion.** Quick 0.08 s, standard 0.15 s, slow 0.26 s, easing out, no bounce. A key goes down at once when pressed, with no animation to wait for.
10. **Focus is lit.** The focus ring is two points of the signal one point clear of the control, with a faint wider halo in dark. A field shows focus by lighting its own edge (1.5 points of the signal, with the glow) instead.

## Tokens

Colours (`crates/fastframe-ui/themes/signal.json` holds every key):

| Role | Light | Dark |
|---|---|---|
| Page (`background`) | `#f2f1ee` bone | `#121211` |
| Panel (`sidebar`, title and status bars) | `#e9e8e4` | `#181817` |
| Plate (`group_box`) | `#fafaf8` | `#181817` |
| Popover, menu | `#ffffff` | `#1f1e1d` |
| Neutral key face / lip | `#ffffff` / `#c4c1ba` | `#2a2927` / face at 50 % (`#151514`) |
| Neutral fill / hover / pressed (`secondary`) | `#e6e5e1` / `#dedcd7` / `#d4d2cc` | `#2a2927` / `#32312e` / `#3a3936` |
| Well fill | `#fdfdfc` | page darkened 45 % |
| Tray (`tab_bar_segmented`) | `#e1e0dc` | `#0b0b0a` |
| Hairline (`border`) / field edge (`input`) | `#dcdad4` / `#c9c6bf` | `#2a2927` / `#3b3a37` |
| Ink / secondary text | `#171615` / `#6b6963` | `#f0eee9` / `#9c9990` |
| Signal / hover / pressed / ink on it | `#ff5f1a` / `#ff7230` / `#ec5210` / `#171615` | `#ff6a26` / `#ff7d40` / `#f05a16` / `#141210` |
| Signal as text (`link`) | `#c74405` | `#ff8a4f` |
| Danger | `#d42f4a` (a crimson, kept apart from the signal) | `#f2546d` |
| Warning | `#e9ad00`, dark ink | `#f5c542` |
| Success | `#1b9a58` | `#3ccf7c` |
| Info | `#2a6de0` | `#6ea8ff` |
| Switch slot off / thumb | `#d3d1cb` / `#ffffff` | `#3b3a37` / `#f0eee9` |
| Selection wash | signal at 14 % | signal at 18 % |

Sizes:

| Token | XSmall | Small | Medium | Large |
|---|---|---|---|---|
| Control and field height (lip included) | 20 | 24 | 28 | 32 |
| Key lip | 1.5 | 2 | 2 | 2.5 |
| Text size | 11 | 12 | 13 | 14 |
| Icon size | 12 | 14 | 15 | 16 |
| Button padding | 7 | 9 | 12 | 14 |
| Switch slot | 26×14 | 32×18 | 38×20 | 44×24 |
| Checkbox and radio | 12 | 14 | 16 | 18 |
| Meter height (segment width) | 3 (2) | 4 (2) | 6 (3) | 8 (4) |

Radii: controls and fields 5, plates, alerts and menus 8, segmented tray 6 (lit key 4), checkbox 3, tags 3.

Type scale (Inter): large title 26/32 bold -0.6, title 21/26 bold -0.45, title 2 17/22 bold -0.3, title 3 15/20 bold -0.2, headline 13/18 semibold, body 13/18, callout and subheadline 12/16, caption 11/14, section caption 10.5/14 bold capitals +1.3.

Elevation (tight; keys carry their own depth):

| | Light | Dark |
|---|---|---|
| Raised | 0,1 blur 2, black 16 % | 0,1 blur 2, black 59 % |
| Popover | 0,6 blur 18, black 16 % | 0,6 blur 18, black 59 % |
| Dialog | 0,14 blur 36, black 22 % | 0,14 blur 36, black 71 % |
| Glow (lit things) | signal at 30 %, blur 6 | signal at 55 %, blur 10 |

Motion: quick 0.08 s, standard 0.15 s, slow 0.26 s, ease-out cubic.

## What each style does

All in `crates/fastframe-ui/src/signal_styles/`, public as `fastframe_ui::signal_styles::*`.

| Component | Style | What it draws |
|---|---|---|
| Button | `Button::{Standard, Outline, Ghost, Link, Plain}` | Standard: a neutral key, or a key filled with its tint (the primary one signal orange with dark ink, semibold); pressing sinks the face and label onto the lip; a selected key stays down with its lit bar. Outline: a hairline with no lip, in the tint when it has one. Ghost: nothing until hovered; selected, a neutral fill with the lit bar at its leading edge when it is row-wide (120 points or more, the gallery's sidebar) and under its label otherwise (a toolbar). Link: signal text, underlined on hover. |
| Toggle | `Toggle::{Switch, Checkbox, Button, OutlineButton}` | A slide switch: a 38×20 slot (a well) that lights with the signal, marked I while on and O while off, with a small key for a thumb; a 16-point well that lights with a heavy dark check; a key that latches down with its lit bar; an outline that takes the signal's wash and edge. |
| Picker | `Picker::{Menu, Radio, Segmented}` | A neutral key with up and down chevrons that stays down while its menu is open; a round well whose middle lights like an LED; a sunken tray whose chosen segment is a key lit with the signal, its label in dark ink. |
| Input (and every field that draws through it) | `Input::Bordered` | A well with a hairline edge that lights with the signal (1.5 points and a glow) while it has the keyboard, and turns danger when invalid. |
| Date picker | `DatePicker::{Field, Graphical}` | The field as the input well; the inline calendar on a plate. |
| Progress | `Progress::{Automatic, Linear, Circular, Ring}` | A segment meter that lights to the value (the lit run glows in dark); a dial of eight ticks stepping round; a ring of ticks lit to the value. An app that names the original `Circular` keeps its spinner. |
| Disclosure | `Disclosure::{Row, Accordion}` | A 28-point row with a solid pointer that turns down and lights as it opens; accordion items with a plus that folds into a minus. |
| Alert | `Alert::{Standard, Banner, Callout}` | A plate faintly tinted (6 % light, 9 % dark) with a hairline of its tint, the icon in the tint and the words in the ink; banners square. |
| Group box | `GroupBox::{Plate (look default), Plain, Fill, Outline}` | A flat plate a step off the page with a hairline and the large radius, under a silkscreen caption. |
| Tab bar | `TabBar::{Standard, Underline, Outline, Pill, Segmented}` | Tabs over a hairline with a lit bar sliding under the chosen one; outlined tabs, the chosen one in the signal; a neutral key behind the chosen tab; the lit segmented tray. |
| Menu | `Menu` | A popover plate, radius 8, tight popup shadow, hairline edge; 28-point rows, the highlighted one a neutral fill with the lit bar at its leading edge (danger's for a destructive row). |
| Tag | `Tag::{Filled, Outline}` | Small labels with 3-point corners in the tag's colours. |
| Badge | `Badge` | A count chip with machined corners, or a dot lit like an LED, cut out of what it sits on. |
| Drag | `Drag::{Standard, Outline}` | A floating plate as the ghost; drop targets with a dashed or solid signal edge that light and glow under a drag. |
| Editable text | `EditableText::{Field, Underline}` | A soft fill on hover and the lit well while renaming; TonePush's underline in the signal. |
| Dock (fastframe-ui-dock) | `dock_styles::Signal` | The tab bar as a sunken tray at the look's control height, the chosen tab on the page colour. |

Components without styles (lists, tables, sidebars, settings, dialogs, popovers, tooltips) take the look through its shape and theme: colours, radii, the body text size, the popover and dialog shadows, and the sidebar's captions.

## Where it comes from

| Choice | From |
|---|---|
| Keys with a lip that sink | TonePush's footswitches and knob shadows; the hardware Solco exports to |
| LEDs that glow | TonePush's footswitch LEDs (`tonepush-led`) |
| The lit bar | Spotifast's four-point accent bar beside its section titles (`spotifast-section-marker`) |
| Silkscreen captions | Solco's and TonePush's tracked capital captions (`solco-section-caption`, `tonepush-caption`) |
| Bold, tight titles | ZapFast's and Spotifast's bold page titles (`zapfast-page-head`, `zapfast-section-title`) |
| Segment meters | Solco's waveforms and readouts, the level meters on a mixer |
| Orange signal | TonePush's amber, pushed hotter so it reads as none of the four apps' own accents |
| 28-point density, Inter at 13 | all four apps, as in fastframe |

## Open questions for Carmine

- **A typeface.** Signal is clearly better with a second, open-licence face for its captions, readouts and numbers: a grotesque mono such as JetBrains Mono, IBM Plex Mono or Geist Mono (all OFL) set in the silkscreen captions, tab labels and meter readouts would make the instrument-panel voice unmistakable while Inter keeps body text calm. Not added: only Inter is bundled.
- **How loud the signal is.** The primary button and the chosen segment are filled orange with dark ink. That is the boldest single choice; a quieter variant would keep the orange for lit bars and LEDs only and make primary buttons dark-ink keys.
- **Keys everywhere?** Every standard button has a lip, including in dense toolbars. A toolbar could use ghost buttons instead, keeping keys for actions in forms and dialogs.
