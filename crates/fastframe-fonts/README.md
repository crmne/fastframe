# fastframe-fonts

The apps' interface font (the platform's own, or Inter), and installed
fonts for every other script, for egui.

- **The system's face**, by default: `Primary::System` draws with the face
  the platform draws its own interface with (San Francisco, Segoe UI, or
  fontconfig's `system-ui`), falling back to Inter when there is none.
- **Or Inter**, bundled: `Primary::Inter` draws Inter 4.001, a variable
  font with its tabular figures frozen into the character map, so a timer
  or a counter keeps its width as it changes (see
  [`fonts/README.md`](fonts/README.md) for how it was made). It is drawn at
  its display optical size, whose spacing suits an interface better than
  the looser text cut.
- **Weights**: 400 is egui's proportional family; 500, 600 and 700 are
  named families (`inter-medium`, `inter-semibold`, `inter-bold`, whichever
  face draws them), each falling back like the regular one, with the
  fallbacks' own heavier faces first.
- **System fallbacks**: one installed face per script Inter lacks (CJK,
  Arabic, Hebrew, Indic scripts, Thai, Yi, symbols and more), chosen the way
  the desktop would, on Inter's baseline, and Arabic enlarged to read as
  large as Latin text.

## Usage

```rust
use fastframe_fonts::{FontSetup, Weight};

// The default: the platform's face at 400/500/600/700, egui's monospace,
// system fallbacks.
let mut fonts = FontSetup::default().definitions();
// Follow the desktop's hinting (fastframe-text), then hand them to egui:
fastframe_text::detect().apply_to(&mut fonts);
ctx.set_fonts(fonts);

let title = Weight::SemiBold.font_id(16.0);
let body = Weight::Regular.font_id(14.0); // FontFamily::Proportional
```

Apps choose:

```rust
FontSetup::default()
    .primary(Primary::Inter)                       // or Primary::System, the default
    .weights(&[Weight::SemiBold])                  // regular is always there
    .monospace(Monospace::Inter)                   // or EguiDefault, System, or Font { name, data }
    .companion("noto_emoji", Arc::new(emoji))      // right after Inter, in every family
    .system_fallbacks(!demo)                       // off for reproducible screenshots
    .install(ctx);                                 // or .definitions() to adjust first
```

`Monospace::System` draws code in the platform's own fixed-pitch face: the
user's fixed-pitch font on macOS (Menlo, unless they chose another), Cascadia
Mono on Windows 11 or else Consolas, and on Linux fontconfig's `monospace`, the
terminal font a desktop such as Omarchy sets. It is found once per process, at
regular weight, and egui's own monospace stays when none can be read.

`definitions()` starts from `FontDefinitions::default()`, so egui's own
fonts (with its `default_fonts` feature) stay behind the interface face and
any companions, and the system fallbacks come last.

## The system's interface face

`Primary::System` looks the face up once per process:

| Platform | Face | Weights |
| --- | --- | --- |
| macOS | CoreText's system interface font (`SFNS.ttf`), memory-mapped | its `wght` axis, with `opsz` held at the text cut rather than the file's display default |
| Windows | Segoe UI Variable when installed (Windows 11), else the display settings' message font, else Segoe UI | `wght` on the variable face, else the nearest static face (ties go heavier) |
| Linux | `fc-match 'system-ui:weight=N'` for each weight, so the desktop's configuration decides (Adwaita Sans on GNOME, a user's own `sans-serif`) | fontconfig's answer, with `wght` set on a variable face |

A face must draw upright Latin outlines; otherwise, or when nothing is
found, Inter draws the interface. On Linux the `fc-match` runs get a second
between them, so a fontconfig that does not answer cannot hold up startup.
The script fallbacks move onto the chosen face's baseline. San Francisco and
Segoe UI draw proportional figures, unlike Inter's tabular ones, so a
counting timer changes width as it counts.

The bundled Inter is the default `inter` feature. An app that always draws
with the system's face can turn it off (`default-features = false`) to
leave the 880 KB out; a machine without a usable face then gets egui's own
fonts.

## System fallbacks

Variable fallback faces are drawn at the weight of the text (`wght`, clamped
to the face's range), so regular text is regular even when their default
instance is Thin. A static face draws regular text, and heavier text takes the
nearest weight of the same family and width, the regular face included: beside
Noto Sans Arabic and its Bold, semibold and bold text draw with the Bold, and
medium text stays regular. The regular face stays behind for what a heavier one
lacks, and a heavier one that draws a script the regular face does not is
passed over, so it never takes that script from the face chosen for it. On macOS
those faces come from the same file, which holds the family's weights. A family
with no heavier face stays regular: bold is never synthesized.

`fastframe_fonts::system::fallbacks()` finds the faces once per process and
reuses them for every window.

| Platform | How the face is chosen |
| --- | --- |
| macOS | CoreText names the face it draws each script with, in the language the user reads, and its cascade behind it. Faces epaint cannot draw (Apple's `hvgl` outlines in `PingFangUI.ttc`) are skipped for the next in the cascade. |
| Linux | Every font under fontconfig's configured directories (NixOS lists its store paths only there), the XDG data directories, Flatpak's `/run/host/fonts`, `~/.fonts` and `$XDG_DATA_HOME/fonts` is probed through a memory map. The best regular sans face per script wins: a face named for the script beats incidental coverage, sans beats serif, mono and display cuts, weight near 400 beats far, and for Han the locale's regional cut (and a face declaring that region's code page) wins. |
| Windows | The same probe over `%SystemRoot%\Fonts` and the per-user font directory; the display language picks the Han cut. Windows' own interface faces (Segoe UI, Nirmala UI, Leelawadee UI, Malgun Gothic) beat novelty faces (Comic Sans MS) and faces that map many scripts thinly (Arial Unicode MS, Lucida Sans Unicode). So do the faces Windows draws particular scripts with, over any other font that calls itself sans too: Microsoft YaHei UI, Microsoft JhengHei UI, Yu Gothic UI, Meiryo UI and Malgun Gothic (Chinese, Japanese and Korean), Ebrima (Ethiopic, N'Ko, Tifinagh, Vai, Adlam), Gadugi (Cherokee, Canadian syllabics, Osage), Microsoft Tai Le, Microsoft New Tai Lue, Microsoft Himalaya (Tibetan), Mongolian Baiti, MV Boli (Thaana), Estrangelo Edessa (Syriac), Javanese Text, Myanmar Text and Microsoft Yi Baiti. A sans face named for the script (Noto Sans Tai Le) still wins where one is installed. |

The scripts probed beyond CJK, Arabic, Hebrew, Thai, Lao, Khmer, Myanmar,
the major Indic scripts, Sinhala, Armenian, Georgian, Ethiopic, Cherokee and
Yi are ones people write names in and that a default Windows or Noto's main
set covers: Tibetan, Mongolian, Thaana, Syriac, Odia, Ol Chiki, Chakma,
Meetei Mayek, Limbu, Tai Le, New Tai Lue, N'Ko, Tifinagh, Vai, Adlam,
Canadian syllabics, Osage and Lisu. Some turn up as Latin look-alikes in
display names (Tai Le's `ᥱ`, Limbu's `᥉`, Lisu's capitals). Each is one
more character-map lookup per installed face on Linux and Windows, and one
more CoreText question on macOS, so scripts without everyday writers
(historic scripts, Tai Tham, Tai Viet, Balinese, Sundanese, Bamum) are left
out.

epaint draws each grapheme cluster with the first face in the family that maps
it, so on Linux and Windows a face moves behind every face chosen for another
script it also maps. Each script is then drawn, and shaped, by the face chosen
for it: Bengali by its own face, not by a face chosen for Devanagari or Hangul
that happens to map it.

Han fallback preserves a broad face first and fills regional gaps. On macOS,
CoreText's cascade supplies up to four complementary faces, each with its own
font key. Short Korean hanja faces stay behind broad
Han faces, and Japanese and simplified Chinese gaps get later faces that draw
them. Faces without rasterizable outlines are skipped. Linux and Windows add
a simplified Chinese probe only when the registered Han face cannot draw it.

egui 0.38 puts every fallback glyph on the primary face's baseline, whatever
the fallback's own vertical metrics, so a chosen face needs no shift (egui
0.37 centred the two line boxes, and fastframe 0.18 and earlier undid that
with `y_offset_factor`). An Arabic face drawn small beside Inter is scaled
up by at most 25%.

## Why a crate of its own

`fastframe-text` follows the desktop's rendering settings and works with any
font; this crate decides which fonts. Keeping them apart keeps the 880 KB
font, the font parser and the platform font code out of an app that only
wants the rendering settings, and keeps `fastframe-text` free of unsafe code
(memory-mapping fonts and asking CoreText and Win32 need it here). Colour
emoji are `fastframe-emoji`'s.

## What stays in the app

Font sizes and text styles, whether to draw with Inter or the system's
face, Spotifast's skin bitmap font and its Winamp playlist face, and any
face an app bundles besides Inter (TonePush's IBM Plex Mono goes in through
`Monospace::Font`).

## Licences

The code is MIT. Inter is under the SIL Open Font License 1.1; apps ship
[`fonts/Inter-LICENSE.txt`](fonts/Inter-LICENSE.txt) with their other
licences, as they already do.

## A local interface font

```rust,no_run
use fastframe_fonts::{FontSetup, LocalFont};
let font = LocalFont::load("interface.ttf", 0)?;
let definitions = FontSetup::default().local_font(font).definitions();
# Ok::<(), fastframe_fonts::FontError>(())
```

Read the file off the UI thread. TTF and OTF outlines and TTC/OTC collections
are supported, up to 32 MiB, with an explicit face index (zero for a single
font). A face must draw Latin letters and digits with outlines; bitmap-only
and colour-only faces are refused. Variable `wght` coordinates follow the
existing weight roles. Static fonts use one shared face without synthetic bold.
The selected System or Inter face and all script fallbacks remain behind it.
Monospace and separate emoji rendering are unchanged. The app owns its picker,
saved choice, file copying and cleanup. Once loaded, the font keeps immutable
bytes and does not reopen the file. Variable fonts may use four copies of the
file in egui; later definitions reuse them. Extracted from @mauriciobc's
[ZapFast font setting](https://github.com/crmne/zapfast/pull/335).
