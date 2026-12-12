# Localization parity

> **Last reviewed:** 2026-12-07 · **Last updated:** 2026-12-07 · **Change:** minor · **Target:** the professional node-based material workflow

Every interface string goes through `crate::i18n::tr` (or is marked with `n_` where it is stored),
so catalogs can be added without touching callers. Today only English ships.

| Language | Code | Status | Notes |
|---|---|---|---|
| English | `en` | Complete | Source language |
| Arabic | `ar` | Complete | Full UI translation table (`crates/ui-egui/src/i18n/ar.rs`), system font fallbacks (Segoe UI / SF Arabic / Noto Sans Arabic), live language picker in Preferences |
| Georgian | `ka` | Catalog in craft-i18n | Rows in storytold/craft-i18n (`locales/ka/materialcraft.tsv`), embedded when the build sets `CRAFT_I18N_DIR`; the picker lists it only when the build embeds them and the interface fonts can draw Georgian. Noto Sans Georgian is embedded from craft-fonts (`CRAFT_FONTS_DIR`, desktop and web); without it, desktop draws Georgian only where the system has a Georgian font |
| French, German, Spanish, Portuguese (Brazil), Italian | `fr`, `de`, `es`, `pt-br`, `it` | Not started | Planned with the shared craft-i18n catalogs |
| Japanese, Chinese (Simplified), Korean | `ja`, `zh-hans`, `ko` | Not started | Needs the craft-fonts CJK faces (`CRAFT_FONTS_DIR`), as in TextureCraft |

## Georgian font

`crates/ui-egui/build.rs` embeds Noto Sans Georgian Regular (0.23 MB) from `CRAFT_FONTS_DIR/fonts/manifest.txt`
(`craft-fonts-build`, script `Geor`), and `appearance.rs` hands it to the framework's font stack (`craft_faces`), so
native and web builds draw Georgian without the system's fonts. `CRAFT_FONTS_REQUIRED=1` makes the face mandatory
(releases); without `CRAFT_FONTS_DIR` the table is empty. Arabic has no embedded face yet and relies on system fonts
(none on the web).

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-07 | minor | Add Georgian (`ka`): its catalog lives in craft-i18n; Noto Sans Georgian embedded from craft-fonts, picker lists it only with catalog and face |
| 2026-11-03 | minor | Add complete Arabic (`ar`) UI localization and font fallbacks |
| 2026-11-02 | major | First version |
