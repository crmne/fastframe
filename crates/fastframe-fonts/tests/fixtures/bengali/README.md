# Bengali font fixtures

Both files are test-only subsets of Noto Sans Bengali 3.011, copyright 2025
The Noto Project Authors, under the accompanying SIL Open Font License 1.1.
They are not embedded in any application. Production uses installed system
fonts.

The subsets contain the characters of the message reported in ZapFast #1264,
`ম্যানেজার চেঞ্জ হবে কবে`, and the dotted circle (U+25CC). They were made with
FontTools 4.69.0, keeping the name and licence records.

- `BengaliTest.ttf`, renamed Fastframe Bengali Test, keeps every layout
  feature, so its conjuncts join (ya-phala, hasanta and the rest).
- `BengaliUnshapedTest.ttf`, renamed Fastframe Unshaped Test, drops the
  `GSUB`, `GPOS` and `GDEF` tables. It maps the same characters but cannot
  join them, like a face that maps many scripts without shaping them all. It
  checks that such a face, chosen for another script, never draws Bengali
  ahead of the Bengali face.

Upstream: https://github.com/notofonts/bengali

Original font SHA256 (`NotoSansBengali-Regular.ttf` from Arch Linux's
`noto-fonts` 1:2026.11.01-1):
`b55c62ee531e3214da6c0701daecea89a52ba42db7d8206b92e6b51f397a3193`.
