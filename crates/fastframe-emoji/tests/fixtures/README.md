# Test fixtures

`NotoColorEmoji-subset.ttf` is Noto Color Emoji 2.051 (the copy ZapFast
bundles), cut down to the characters and sequences the tests draw:

```sh
pyftsubset NotoColorEmoji.ttf --text="😀👍🏽👨‍👩‍👧🇩🇪#️⃣❤️" \
  --layout-features='*' --output-file=NotoColorEmoji-subset.ttf
```

It keeps the CBDT strike and the GSUB ligatures, so shaping and drawing are
tested without the machine's fonts. SIL Open Font License 1.1: see
[OFL.txt](OFL.txt).

`Noto-COLRv1-subset.ttf` is the same characters cut the same way from
`fonts/Noto-COLRv1.ttf` at googlefonts/noto-emoji `v2.051`, the COLR v1
build Fedora installs. Also SIL Open Font License 1.1.

`colr-test.ttf` is built by [colr-test.py](colr-test.py) (fontTools):
squares in known colours, as COLR v0 layers and a COLR v1 sweep gradient,
so the tests can check which colour lands where. It is this repository's
own, under its MIT licence:

```sh
python3 colr-test.py colr-test.ttf
```
