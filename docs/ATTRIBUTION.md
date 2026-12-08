# Attribution for upstream-derived assets

This build embeds assets derived from ip7z/7zip at commit `d3296e39e1f1f92c7b41c0c3848e65640428d42d` (tag 26.06), the same pin recorded in `parity/catalog.toml`.

- Toolbar bitmaps: `CPP/7zip/UI/FileManager/Add2.bmp`, `Extract2.bmp`, `Test2.bmp`, `Copy2.bmp`, `Move2.bmp`, `Delete2.bmp` and `Info2.bmp` were converted to `crates/sevenz-fm/src/assets/{add2,extract2,test2,copy2,move2,delete2,info2}.rgba` (24x24 RGBA, magenta mask mapped to alpha). Their order follows `CPP/7zip/UI/FileManager/App.cpp:185-197` (`g_ArchiveButtons` then `g_StandardButtons`). The catalog rows `BM-*` record the source paths.
- Dialog captions, menu labels, string-table text and control layouts cited in `docs/parity.md` and `docs/parity-checklist.md` were read from `CPP/7zip/UI/FileManager/resource.rc`, the included dialog `.rc` files and `resource.h`. They inform this build's own English string table; no upstream source file is vendored.
- `crates/sevenz-fm/src/assets/droid-sans-fallback-cjk-subset.ttf` is a subset of Android's `DroidSansFallbackFull.ttf`, licensed under Apache License 2.0 by The Android Open Source Project. The notice ships beside it as `crates/sevenz-fm/src/assets/DroidSansFallback-LICENSE.txt`.

7-Zip source code is licensed under the GNU LGPL version 2.1 or later, with the unRAR restriction on `CPP/7zip/Compress/Rar*` files and a few BSD-licensed files, as stated in `DOC/License.txt` at the pinned commit. No RAR code is embedded here; only the seven button bitmaps and the cited design information are derived from the upstream repository. The 7zz binary is used through its CLI under the same upstream distribution terms; it is not bundled in this repository.
