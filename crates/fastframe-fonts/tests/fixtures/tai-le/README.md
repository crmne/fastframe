# Tai Le and Limbu font fixtures

Both files are test-only subsets, under the accompanying SIL Open Font
License 1.1. They are not embedded in any application. Production uses
installed system fonts.

The name reported in ZapFast #1159, `Jᥱ́᥉᥉ιᥴᥲ`, writes Latin-looking letters
with Tai Le (U+1971 to U+1974) and Limbu digit three (U+1949). Each subset
keeps the characters of its script in that name, the probe character the
scanner asks for, and the dotted circle (U+25CC). They were made with
FontTools 4.69.0, keeping the name and licence records, and renamed.

- `TaiLeTest.ttf`, renamed Fastframe Tai Le Test, is Noto Sans Tai Le 2.002,
  copyright 2022 The Noto Project Authors, with U+1950 and U+1971 to U+1974.
  Upstream: https://github.com/notofonts/tai-le
- `LimbuTest.ttf`, renamed Fastframe Limbu Test, is Noto Sans Limbu 2.005,
  copyright 2022 The Noto Project Authors, with U+1901 and U+1949.
  Upstream: https://github.com/notofonts/limbu

Original font SHA256 (from Arch Linux's `noto-fonts` 1:2026.11.01-1):

- `NotoSansTaiLe-Regular.ttf`:
  `25d2ef9aa4438c7b651ada7f32801e196b5a4a3ca8d6e41cf36e37ecb99aff22`
- `NotoSansLimbu-Regular.ttf`:
  `5cea5d0f2a089c36ea24e8481f65a2aff5d4b0890db440326cea2c808f82d582`
