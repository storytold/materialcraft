# Localization parity

> **Last reviewed:** 2026-12-08 · **Last updated:** 2026-12-08 · **Change:** minor · **Target:** the professional node-based material workflow

The interface uses English source strings as translation keys. Catalogs are embedded at build time.
Missing translations display in English.

| Language | Code | Status | Notes |
|---|---|---|---|
| English | `en` | Complete | Source language |
| Arabic | `ar` | Complete | Full UI translation table (`crates/ui-egui/locales/ar/materialcraft.tsv`), system font fallbacks (Segoe UI / SF Arabic / Noto Sans Arabic), live language picker in Preferences |
| French, German, Spanish, Portuguese (Brazil), Italian | `fr`, `de`, `es`, `pt-br`, `it` | Not started | Planned with the shared craft-i18n catalogs |
| Chinese (Simplified) | `zh-Hans` | Desktop UI available | Requires CJK font coverage. See [Simplified Chinese](localization-zh-hans.md). |
| Japanese, Korean | `ja`, `ko` | Not started | Needs the craft-fonts CJK faces (`CRAFT_FONTS_DIR`), as in TextureCraft |

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-08 | minor | Embed the Simplified Chinese catalog and document the font fallback |
| 2026-11-03 | minor | Add complete Arabic (`ar`) UI localization and font fallbacks |
| 2026-11-02 | major | First version |
