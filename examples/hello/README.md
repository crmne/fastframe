# fastframe-hello

The smallest fastframe app: one eframe window with a few fastframe-ui
components, Inter and installed fallback fonts from fastframe-fonts, and
text rendered as the desktop renders it with fastframe-text.

```sh
cargo run -p fastframe-hello
```

To start an app of your own, copy this folder and replace the path
dependencies with a release tag:

```toml
fastframe-ui = { git = "https://github.com/crmne/fastframe", tag = "v0.20.0" }
fastframe-fonts = { git = "https://github.com/crmne/fastframe", tag = "v0.20.0" }
fastframe-text = { git = "https://github.com/crmne/fastframe", tag = "v0.20.0" }
```

## Size

`measure-size.sh` builds it with the release profile the apps ship with
(thin LTO, one codegen unit, stripped, `panic = "abort"`) and prints the
binary's size. In an app of your own, put those settings under
`[profile.release]`. On 2026-12-05 it measured:

| Platform | Stripped binary | gzip -9 |
| :--- | ---: | ---: |
| Linux x86_64 | 12,303,032 bytes (11.7 MiB) | 5,319,206 bytes |
| macOS arm64 | 6,558,528 bytes (6.3 MiB) | 3,204,544 bytes |
