# fastframe-spellcheck

Spell checking through the operating system's own checker, reported as UTF-8
byte ranges.

No dictionary is bundled and no spelling algorithm lives here: the operating
system owns both, so the words it knows match the rest of the desktop.

| Platform | Backend |
| --- | --- |
| Linux and other Unix | Hunspell |
| macOS | NSSpellChecker |
| Windows | ISpellChecker |

## Usage

```rust
fn main() -> Result<(), fastframe_spellcheck::Error> {
    let checker = fastframe_spellcheck::Checker::new("en_US")?;
    for range in checker.check("helo world") {
        println!("misspelled bytes {range:?}");
    }
    let suggestions = checker.suggest("helo");
    println!("{suggestions:?}");
    Ok(())
}
```

`check` returns half-open UTF-8 byte ranges, never character or grapheme
indices. `Checker::new` opens the platform dictionary synchronously, so build
it off the interface thread, and a `Checker` is not `Send` or `Sync`, so keep
it on the thread that built it.

`Checker::available_locales` lists the locales the operating system can check,
as it names them. The list can be empty when no dictionaries are installed.

## Linux

Building needs Hunspell's headers: `libhunspell-dev` on Debian and Ubuntu,
`hunspell-devel` on Fedora, `hunspell` on Arch.

At runtime the locale's dictionary must be installed too: `hunspell-en-us` on
Debian and Ubuntu, or the distribution's equivalent packages. A Flatpak reads
dictionaries from `/app/share/hunspell`.

When no dictionary is found, `Checker::new` returns
`Error::DictionaryNotFound { locale, searched }` with the places it looked.
Show it as an ordinary error and keep the rest of the app working: there is no
fallback to a bundled word list.

## License

MIT
