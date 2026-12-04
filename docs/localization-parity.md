# Localization parity

> **Last reviewed:** 2026-12-04 · **Last updated:** 2026-12-04 · **Change:** minor (Italian added) · **Target:** the professional node-based material workflow

Every interface string goes through `crate::i18n::tr` (or is marked with `n_` where it is stored),
so catalogs can be added without touching callers. English, Arabic and Italian ship today.

| Language | Code | Status | Notes |
|---|---|---|---|
| English | `en` | Complete | Source language |
| Arabic | `ar` | Complete | Full UI translation table (`crates/ui-egui/src/i18n/ar.rs`), system font fallbacks (Segoe UI / SF Arabic / Noto Sans Arabic), live language picker in Preferences |
| Italian | `it` | Complete | Full UI translation table (`crates/ui-egui/src/i18n/it.rs`), every Arabic key plus the strings no table had; picked from the system locale (`it-*`) and in the Preferences picker |
| French, German, Spanish, Portuguese (Brazil) | `fr`, `de`, `es`, `pt-br` | Not started | Planned with the shared craft-i18n catalogs |
| Japanese, Chinese (Simplified), Korean | `ja`, `zh-hans`, `ko` | Not started | Needs the craft-fonts CJK faces (`CRAFT_FONTS_DIR`), as in TextureCraft |

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-04 | minor | Add complete Italian (`it`) UI localization |
| 2026-11-03 | minor | Add complete Arabic (`ar`) UI localization and font fallbacks |
| 2026-11-02 | major | First version |
