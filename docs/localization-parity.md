# Localization parity

> **Last reviewed:** 2026-11-28 · **Last updated:** 2026-11-28 · **Change:** minor · **Target:** the professional node-based material workflow

Interface translations use English source strings as keys. Missing entries display in English.

| Language | Code | Status | Notes |
|---|---|---|---|
| English | `en` | Complete | Source language |
| Arabic | `ar` | Complete | Full UI translation table (`crates/ui-egui/src/i18n/ar.rs`), system font fallbacks (Segoe UI / SF Arabic / Noto Sans Arabic), live language picker in Preferences |
| Chinese (Simplified) | `zh-Hans` | Desktop UI available | Requires a supported system font. The browser and desktops without that font display English. See [Simplified Chinese](localization-zh-hans.md) for coverage and supported fonts. |
| French, German, Spanish, Portuguese (Brazil), Italian | `fr`, `de`, `es`, `pt-br`, `it` | Not started | Planned with the shared craft-i18n catalogs |
| Japanese, Korean | `ja`, `ko` | Not started | Needs the craft-fonts CJK faces (`CRAFT_FONTS_DIR`), as in TextureCraft |

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-11-28 | minor | Document Simplified Chinese desktop coverage and the English fallback |
| 2026-11-03 | minor | Add complete Arabic (`ar`) UI localization and font fallbacks |
| 2026-11-02 | major | First version |
