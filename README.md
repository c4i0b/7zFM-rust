# 7zFM-rust

DO NOT USE. WIP.

A Rust GUI for [7-Zip](https://7-zip.org), modeled after the Windows file manager ([7zFM](https://github.com/ip7z/7zip)). It drives the official [7zz](https://github.com/ip7z/7zip) engine, so every format and switch is the real 7-Zip.

7-Zip ships a full file manager on Windows and a bare CLI everywhere else. 7zFM-rust closes that gap with a native GUI on top of the official engine, no archive logic reimplemented. Linux x86-64 builds ship with each release; the Windows asset is second plan and ships only when its build and wine smoke pass (T28). Both drive the official 7zz engine on PATH.

## How it works

- `sevenz-fm-core` holds the pure logic: the `-slt` listing parser and the 7zz command layer
- `sevenz-fm` is the [egui](https://github.com/emilk/egui) GUI, kept thin over the core
- the official `7zz` binary does all archive work, baked into the tooling image
- feature scope is the as-is inventory in [docs/features.md](docs/features.md)

The doc index lives in [docs/README.md](docs/README.md).

## Development

The host provides only [just](https://github.com/casey/just), [Podman](https://podman.io), and [GitHub CLI](https://cli.github.com). Everything else (Rust toolchain, linters, the official 7zz binary) lives in the tooling image.

```
just image                    build the tooling image
just check                    fmt + clippy + tests, the commit gate
just run path/to/archive.7z   build in the container, start the GUI
```

`just --list` is the full command reference. Environment details, credentials and the weekly bump flow live in [docs/development.md](docs/development.md).
