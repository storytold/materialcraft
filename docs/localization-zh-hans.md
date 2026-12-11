# Simplified Chinese

Choose **Edit > Preferences > General > Language > 简体中文** on desktop.
On first run, the shared locale matcher selects this catalog for `zh`,
`zh-CN`, `zh-SG` and explicit `zh-Hans` variants. Traditional Chinese
locales fall back to English. An explicit script takes precedence over the region.
Choose **English** in the same picker to switch back.

The catalog in `crates/ui-egui/locales/zh-hans/materialcraft.tsv` uses English
source strings as keys. MaterialCraft embeds it at build time. Strings that
have no matching row display in English.

## Terminology and maintenance

The wording follows the plain meaning of the English source, with shared terms
aligned with the MIT OR Apache-2.0 TextureCraft and craft-i18n Chinese catalogs.
PhotoCraft's localization guide also informs placeholder, identifier and locale
handling. No proprietary translation files or fonts are included.

| English | Simplified Chinese |
| --- | --- |
| Graph / Function graph | 节点图 / 函数图 |
| Package / Library | 资源包 / 节点库 |
| Node / Input / Output | 节点 / 输入 / 输出 |
| Material / Texture / Map | 材质 / 纹理 / 贴图 |
| Base color / Normal / Roughness | 基础色 / 法线 / 粗糙度 |
| Metallic / Ambient occlusion | 金属度 / 环境光遮蔽 |
| Mask / Blend / Levels | 遮罩 / 混合 / 色阶 |
| Displacement / Tiling | 置换 / 平铺 |
| Preset / Preferences | 预设 / 首选项 |

Keep English keys, `{name}` placeholders, shortcuts, escapes and dialog ellipses
intact. Product names and formats such as MaterialCraft, TextureCraft, ArtCraft,
PBR, RGB, SVG and MaterialX keep their spelling. Built-in library tiles and their
accessible names use the same translated label; searching also accepts English
labels and stable IDs. Labels from user-authored library packages stay unchanged.

## Fonts and platform limits

The desktop uses MaterialCraft's shared font stack and the system font provider.
The language picker offers Chinese when the font stack can display Simplified
Chinese text. If font coverage is missing, the interface displays English and
keeps the saved Chinese preference. Installing a suitable font and restarting
restores Chinese. In the browser, Simplified Chinese falls back to English.

The i18n tests cover catalog embedding, system locale negotiation, the reviewed
translations and catalog validation. Platform font rendering requires a running
application with the relevant fonts.
