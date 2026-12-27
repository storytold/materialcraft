# MaterialCraft · Graphite Dark

MaterialCraft opens in **Dark** when no appearance preference is saved. This guide covers the Graphite palette on `craft.artcraft` at standard contrast, compact density and 100% interface scale, with **Theme default** selected for the accent.

Use [the workspace palette](#workspace-palette) to match a visible element, [typography](#typography) for text, [button states](#button-and-control-states) for interactions, [the graph](#graph) for nodes and ports, [viewports](#viewports) for overlays and [the token index](#resolved-color-index) for exact role names.

Colors use sRGB `#RRGGBB` or `#RRGGBBAA`, with the last pair giving opacity before compositing. `#00000000` is fully transparent. Dimensions are logical pixels. At 2× display scale, 12 logical pixels span 24 device pixels.

## Workspace palette

Five soft blue-gray surfaces run from the window and field wells to hover highlights. Two text colors and a blue accent complete the base palette. The toolbar glyphs use the midpoint between the two text colors.

| Color | Typical use |
| --- | --- |
| `#111215` | Window, main menu surround, dock gaps, viewport toolbar dividers, field wells, idle number underline, slider track and thumb rim |
| `#1B1C20` | Graph, 2D and 3D canvas, dock title, inactive tab, Library results and held buttons |
| `#222328` | Panels, toolbars and status message backgrounds |
| `#33353C` | Raised buttons, progress track, Library tile, section, node card, divider, field edge and row hover |
| `#494B53` | Button hover, hovered Library assets, held slider thumbs, linked and disabled slider fills and thumbs |
| `#A8A8AC` | Muted text, idle dock glyphs, grips and scrollbar handles |
| `#E8E8EB` | Primary text, headings, selected labels, Library asset names and hovered slider thumbs |
| `#416B98` | Accent, enabled dropdown arrows, focus, selection including selected hover, active slider, marquee and selected Library assets |

### Three foreground levels

| Level | Color | Use or mix | Contrast on panel |
| --- | --- | --- | --- |
| Primary | `#E8E8EB` | Enabled labels and ordinary text | 12.82∶1 |
| Toolbar | `#C8C8CC` | Equal parts primary and muted | 9.40∶1 |
| Muted | `#A8A8AC` | Secondary labels, disabled text and icons, and idle dock icons | 6.62∶1 |

Mix each sRGB channel and round once. Hovered and selected toolbar and dock glyphs, including toggle icons and checkmarks, use pure white (`#FFFFFF`). This local glyph color leaves primary text at `#E8E8EB`. Primary text has 4.54∶1 contrast on the accent. Disabled text has 7.90∶1 on the field well. The accent has 3.07∶1 contrast on the canvas for graph wires and the selection marquee.

## Typography

The 14 compact roles resolve to six styles. Ordinary text uses primary ink on dark backgrounds and window ink on light ones. Secondary text and viewport lettering use muted ink. Unavailable text, values and icons share disabled ink. Status messages and axis labels retain their identifying colors. The role controls capitalization, including uppercase section captions.

| Role | Family key | Face and weight | Size | Line height |
| --- | --- | --- | --- | --- |
| `caption`, `section_caption`, `label`, `body`, `body_large`, `message_body` | `ui` | Inter Regular 400 | 12 | 16 |
| `body_strong`, `title`, `tab_title` | `ui_semibold`, `ui_condensed` | Inter Bold 700 | 12 | 16 |
| `mono` | `mono` | DM Mono Regular 400 | 12 | 16 |
| `heading`, `page_title` | `ui_semibold` | Inter Bold 700 | 14 | 20 |
| `display` | `ui_semibold` | Inter Bold 700 | 16 | 20 |
| `message_title` | `ui` | Inter Regular 400 | 14 | 20 |

Property names use 12 px bold. Buttons, toggles, grouped choices, Explorer rows and Library assets use 12 px regular in every state. Selection keeps the same line breaks and alignment. Dropdown rows and their headings use 12 px regular. The compact tab title falls back to the same bold face as other headings. Dialog and page headings use 14 px bold. The separate message title role uses 14 px regular. Line height is a layout token. The actual glyph height varies by face, case and content.

### Text in the workspace

Examples below use the compact roles at 100% interface scale. The graph has its own [zoom rules](#graph-text-and-zoom).

| Where | Example | Face and size | Color |
| --- | --- | --- | --- |
| Dialog and page headings | Export outputs, Preferences | Inter 700 · 14 | `#E8E8EB` |
| Main menu | File, Edit, Tools | Inter 400 · 12 | `#E8E8EB` |
| Active dock heading | EXPLORER, LIBRARY | Inter 700 · 12 | `#E8E8EB` |
| Selected tree row | Graph items | Inter 400 · 12 | `#E8E8EB` |
| Package or group | Graphite-preview.mcraft | Inter 400 · 12 | `#E8E8EB` |
| Ordinary tree row, tool label | Favorites, Parent size, unchecked Stack | Inter 400 · 12 | `#E8E8EB` |
| Library asset name, idle or hovered | 2 Pi, Frame | Inter 400 · 12 | `#E8E8EB` |
| Status, active multiplier, unit | Available CPU threads, Input x 1, % | Inter 400 · 12 | `#A8A8AC` |
| Disabled picker and multiplier | Stretch, Input x 1 | Inter 400 · 12 | `#A8A8AC` |
| Disabled toolbar text | UV | Inter 400 · 12 | `#A8A8AC` |
| Properties section | BASE PARAMETERS | Inter 700 · 12 | `#E8E8EB` |
| Property heading | Output size, Intensity | Inter 700 · 12 | `#E8E8EB` |
| Axis | Width, Height | Inter 400 · 12 | `#E8E8EB` |
| Labeled button | Add item, Open graph | Inter 400 · 12 | `#E8E8EB` |
| Unselected choice | Preview, OpenGL, Color | Inter 400 · 12 | `#E8E8EB` |
| Selected choice, toggle or Library asset | Preview, DirectX, Stack, Bitmap | Inter 400 · 12 | `#E8E8EB` |
| Resting number | 3, 1.5, 96 | DM Mono 400 · 12 | `#E8E8EB` |
| Resting linked Height | 0 | DM Mono 400 · 12 | `#A8A8AC` |

**Font files.** The build looks for `graphite/inter/Inter_400Regular.ttf`, `graphite/inter/Inter_700Bold.ttf` and `graphite/dm-mono/DMMono_400Regular.ttf` under `CRAFT_FONTS_DIR` or the workspace’s `craft-fonts` directory. It activates these faces together when all three are available. Without the set, the build uses the suite font stack. The proportional and bold families have Phosphor Regular as an icon fallback. The monospace stack starts with DM Mono, followed by Hack, Ubuntu-Light and egui-icons. Language-specific fallback can add faces. Toolbar artwork also uses SVG icons.

**Number fields.** Plain numerical readouts switch to DM Mono while idle when the glyphs fit. During editing, Craft retains its native text layout for caret placement and selection. A clipped value or missing glyph keeps the original face. A caption such as `Parent x 1` remains a proportional label beside the numerical exponent.

### Compact sizing for text and controls

| Element | Size |
| --- | --- |
| Window title and options bars | 34 high |
| Dialog inset, group spacing, inline gap | 12, 8, 4 |
| Dialog close target | 22 × 22 |
| Export dialog | 560 wide when space permits, with a shared height across tabs and a scrolling body |
| Dock header and large tab | 32 high |
| Tree row | 30 high |
| Labeled button and grouped choice | 28 high |
| Labeled button padding | 14 horizontal, 6 vertical |
| Regular tab | 26 high |
| Menu row, item row, Search, dropdown and single-line text field including both edges | 24 high |
| Toolbar icon, dock icon, UV toolbar toggle, checkbox, number field, small and regular control | 22 high |
| Text row | 18 high |
| Small and regular icons, large icon | 15, 16 |
| Small and regular glyph tokens | 15, 12.8 |
| Small and regular numeric fields | 65 wide |
| Control padding, tight gap | 6, 4 |
| Thin, medium, thick, focus strokes | 1, 1.5, 2, 2 |
| Control and button radius, panel radius | 4, 6 |
| Dock gap and default column width | 2, 290 |

## Component states

Selection keeps its accent through hover. Buttons, grouped choices, checkboxes and radio buttons use the canvas fill `#1B1C20` after a 120 ms hold. A quick click skips that fill. The action fires normally and release immediately shows the resulting state. Slider thumbs use `state.pressed` (`#494B53`) immediately on press or drag. The track and backing stay unchanged. Disabled controls remain inert. Keyboard focus stays visible independently of hover and selection. Search uses the hover color for a match and the accent for the current match.

The four standard status inks are green `#96DF80`, amber `#E8B965`, red `#FF9F9D` and blue `#93C0FF`. The resolver raises error text on neutral backgrounds to `#FFA29F` for contrast. Banners use the panel background. The four status palettes share hover and pressed colors. Destructive actions use the standard dark button fill and light text while held.

### Button and control states

Choose **Labeled** for a text action, including one with a leading glyph, **Toolbar icon** for an icon action and **Dock icon** for a panel control. The toolbar and dock styles share a 22 × 22 target and 15 px glyph. Only the idle foreground differs. Labeled actions use a 28 px height and a 16 px line of 12 px regular text with 6 px above and below. The horizontal padding is 14 px on each side. The plus signs on Add metadata and Add item use pixel-aligned strokes like the 2D zoom controls. The 2D view’s UV toggle keeps the compact toolbar height.

Each pair gives the **fill / foreground** from the workspace palette. Clear means the underlying surface shows through. Hover gray means `#494B53`. Canvas means `#1B1C20`. White means `#FFFFFF` for the active glyph. Primary means `#E8E8EB` for labels. A dash means the control has no separate style for that state or that state is unavailable. The dropdown example shows its trailing arrow. The slider example shows the unfilled rail and thumb.

#### Actions

| Control | Rest | Hover | Held | Selected / open | Disabled |
| --- | --- | --- | --- | --- | --- |
| Primary action · Add item and Open graph | Accent / primary | Accent / primary | Canvas / primary | — | Raised / adaptive |
| Secondary action · Cancel, Apply and Rebuild | Raised / primary | Hover gray / primary | Canvas / primary | — | Dimmed / disabled |
| Destructive action · Solid error action | Error / window | Primary / window | Canvas / primary | — | — |
| Toolbar command · Save, zoom and parameter tools | Clear / toolbar | Clear / white | Canvas / white | — | Clear / disabled |
| Menu tool · Export and View modes | Clear / toolbar | Clear / white | Canvas / white | Accent / white when selected | Clear / disabled |
| Dock Button · Pin, undock, maximize and close | Clear / muted | Clear / white | Canvas / white | Accent / white when pinned | Clear / disabled |
| Graph insertion · Frame, Comment and navigation pin | Clear / primary | Clear / primary | Clear / primary | — | — |
| Routing dot · Material, Function and FX-Map | Clear / white | Clear / white | Clear / white | — | — |

#### Selection

| Control | Rest | Hover | Held | Selected / open | Disabled |
| --- | --- | --- | --- | --- | --- |
| Icon toggle · Filter and label visibility | Clear / toolbar | Clear / white | Canvas / white | Accent / white | Clear / disabled |
| Grouped choice · Parameters, Preview, Color and Grayscale | Raised / primary | Hover gray / primary | Canvas / primary | Accent / primary | Dimmed / disabled |
| Checkbox · Stack and visibility | Well + raised edge | Well + raised edge | Canvas | Accent / white | Well / no edge |
| Radio button · Default environment | Well / muted + muted edge | Well / muted + muted edge | Canvas / white | Accent / white | — |
| Dropdown arrow · Search, Parent size and sRGB | Well / accent + raised edge | Well / accent + raised edge | Accent / white when open | Accent / white | Well / disabled |
| Dropdown row · Components and Parent size values | Clear / primary | Accent / primary | Accent / primary | Check on saved choice | Clear / disabled |
| Slider · Width, Height and numeric controls | Well / accent | Well / primary | Well / hover gray | — | Well / hover gray |

#### Navigation

| Control | Rest | Hover | Held | Selected / open | Disabled |
| --- | --- | --- | --- | --- | --- |
| Menu command · File, Edit and toolbar popups | Clear / primary | Accent / primary | Accent / primary | — | Clear / disabled |
| Tree row · Explorer and Library categories | Clear / primary | Raised / primary | Raised / primary | Accent / primary | — |
| Graph path · Graph breadcrumbs | Clear / primary | Clear / primary | Clear / primary | Clear / primary + accent underline | — |
| Tab · Graph tab strip | Canvas / muted | Raised / primary | — | Raised / primary | — |
| Library thumbnail · Large and Medium icons | Raised / primary | Hover gray / primary | — | Accent / primary | — |
| Library entry · Small, Tiny and List | Clear / primary | Hover gray / primary | — | Accent / primary | — |
| Drag handle · Toolbar and group grips | Clear / muted | Clear / muted | Clear / muted | — | — |

Inactive dock tabs brighten only the close glyph when the pointer is over it. Drag handles keep the same muted color during movement. Window minimize, maximize and close follow the platform caption style.

Disabled labels, icons, dock pins and picker arrows use `#A8A8AC`. A disabled checked box uses that ink as its fill and keeps the check visible. Disabled secondary buttons and some selected segments blend their fill with the host surface. The theme adjusts the disabled primary label for contrast against its fill.

Colored graph insertion buttons keep their category color in all pointer states. The [material node colors](#material-nodes-and-quick-tools) list the individual fills. Solid status actions pair window text with the corresponding status fill. The destructive example uses error red at rest.

### Shell, tools and trees

- Dialogs use the panel surface and a 12 px inset. Export aligns labels at the leading edge and groups All and None beside Outputs. Its footer keeps Save settings separate from Close and the primary action as the tab changes.
- The dock shell uses `#111215` for the background and divider and a transparent border. Inside a dock the toolbar becomes `#222328` and the section surface becomes `#33353C`.
- Active panel headings use `#E8E8EB` for the glyph and text. Only the panel name is uppercased in a title like “Atomic_sample - GRAPH”. Inactive headings use muted ink. The keyboard focus indicator for a dock title uses a 2 px stroke.
- Search, dropdowns and single-line text inputs have a 22 px well with 1 px edges, for a 24 px outer height. Numeric controls are 22 px overall. They share a 4 px corner radius, a `#111215` well and a 1 px `#416B98` focus stroke. Slider numbers use an underline at rest. Multiline editors keep their line count.
- Unchecked boxes use the Search well and its 1 px edge. The checked box fills the entire 22 px square with `#416B98` and draws a smaller white check. Neither state changes on hover.
- Graph Search places its arrow after Clear. Every enabled dropdown uses the same accent chevron and trailing slot. Hover leaves the field and arrow unchanged. An open dropdown retains the dark well and accent focus stroke, with a white chevron on an accent square.
- Dropdowns use one square-cornered `#416B98` highlight for the row under the pointer or keyboard focus. The field and popup retain their own corner radii. The saved choice keeps its checkmark while another row is highlighted. Menu rows and headings use `#E8E8EB` text at the same size and weight. Headings carry the heading role for accessibility.
- Toolbar glyphs rest at `#C8C8CC` and dock glyphs at `#A8A8AC`. Hover brightens an unselected glyph to `#FFFFFF` without changing the background. Selected icon toggles, pinned dock buttons and selected menu tools keep white glyphs on `#416B98` through hover. The selected menu marker also turns white. Node insertion buttons retain their idle appearance. The `caption.close_hover` role in the index belongs to window chrome.
- Scrollbars show a 6 px handle in `#A8A8AC`. The track is transparent so each dock keeps its own surface.
- Tree disclosures use `#416B98`. Explorer and Library branch guides use a 1 px `#33353C` stroke. Both switch to `#E8E8EB` on a selected row. Explorer and Library categories share a disclosure column, row spacing and padding. The blue selection fills the same square-cornered row as the gray hover. A warning triangle on a graph explains missing or disconnected outputs, missing nodes, function issues and known evaluation failures. The package summarizes them.
- Library asset labels stay `#E8E8EB` in every view. Hover fills an unselected asset with the button hover gray `#494B53`. Selecting an asset changes the background to `#416B98`. Wrapped captions stay centered below Medium and Large icons. Small, Tiny and List labels stay beside the image. Tiny and List highlights have square corners. The List view is a single column without a header. Keyboard focus remains visible. Fallback tiles have a 7 px radius.

- The Stack label stays regular and vertically centered on its checkbox. Its width stays fixed when toggled.
- A fresh layout gives the left dock 20% of the workspace. The Dark Library tree aims for 154 px and narrows to keep room for one asset. Saved divider positions take precedence.
- Keyboard navigation gives focused buttons and checkboxes a 1 px primary outline with a 2 px gap. A mouse click clears the outline. Text and search fields keep their accent stroke.

### Properties and sliders

| Part or state | Appearance |
| --- | --- |
| Inspector body | `surface.chrome` becomes `#222328` and `state.disabled_fill` becomes `#111215`. |
| Section | `#33353C` band with `#E8E8EB` text and disclosure icon. |
| Picker | `#416B98` arrow, `#33353C` divider. Disabled values and arrows use `#A8A8AC`. |
| Grouped choices | Parameters, Preview and similar buttons share a 28 px high `#33353C` plate. Both choices keep 12 px regular primary text. Hover lightens an unselected option to `#494B53`. The selected choice keeps a solid `#416B98` fill on hover. Holding it temporarily shows `#1B1C20`. Keyboard focus remains visible. |
| Integration attributes | Muted column captions align with the dropdowns. Add item has a plain plus and equal vertical margins. Add item and Open graph use a borderless `#416B98` fill and an underline for keyboard focus. |
| Slider at rest | 2.8 px rail in `#111215`, filled portion and round thumb in `#416B98`, rim in `#111215`. |
| Slider hover | The thumb turns `#E8E8EB`. Keyboard focus remains visible. |
| Slider press and drag | Only the thumb turns `#494B53`. Rail, fill and backing retain their colors. Release restores the hovered or resting thumb color. Pressing the adjacent number field leaves the slider unchanged. |
| Linked or disabled in Properties | The filled portion and thumb use `#494B53`. The numerical readout and multiplier use `#A8A8AC`. |
| Idle number | 1.5 px `#111215` underline 4 px above the bottom of the field. Editing removes the underline. |
| Relative output size | Exponents −12, 0 and +12 display `Parent / 4096`, `Parent x 1` and `Parent x 4096`. Input-relative mode uses `Input` in the same positions. |

### Color Editor

The [Color Editor](../crates/ui-egui/src/view3d/property_colors.rs#L328) opens as a resizable, modeless dialog. The left column holds a square saturation and brightness field, a hue strip, an opaque preview and the eyedropper, invert, grayscale, copy and paste tools. RGB, optional alpha, HSV, Hex, sRGB and Float sit on the right. The columns stack in a narrow window. Changes apply live. Enter commits a field and Close dismisses the dialog.

With **sRGB** checked, the [graph picker](../crates/ui-egui/src/view3d/property_colors/color_control.rs#L26) displays stored RGB levels directly, matching node thumbnails and the default 2D view. An opaque Uniform color of `#8040C0` shows that same color in all three places. With sRGB unchecked, the picker interprets stored RGB as linear light and converts between linear values and display colors for previews, picks and hex input. Toggling sRGB preserves the stored values and alpha. The 2D view has its own sRGB switch.

### Elevation

Dark uses black at 35.3% opacity for shadows. Graph cards use a single popup shadow scaled with the card. The table gives its size at a card width of 144 px. The offset and blur of floating windows and the smaller knob relief follow the framework’s sizing rules.

| Role | Color | Offset x, y | Blur | Spread |
| --- | --- | --- | --- | --- |
| Popup and graph card | `#0000005A` | 0, 6 | 20 | 0 |
| Floating surface | `#0000005A` | 0, 10 | 32 | 0 |
| Knob | `#0000005A` | 0, 1 | 0 | 0.5 |
| Viewport text | `#0000005A` | 1, 1 | 0 | 0 |

## Graph

### Canvas and interaction

The dashed marquee uses `accent.fill` (`#416B98`) in all graph types. The general overlay token listed below does not draw the graph marquee.

The material canvas inherits the raised surface for cards. Local overrides give wires, outlines and captions their own treatment.

| Role | Canvas color | Use |
| --- | --- | --- |
| `line.mark` | `#416B98` | Idle wire, 1.75 px at a 144 px card width |
| `accent.indicator` | `#E8E8EB` | Selected wire, 2.2 px, and selected card outline, 2 px |
| `state.text_selection` | `#E8E8EB46` | Graph-local text selection wash |
| `line.border` | `#00000000` | Transparent card border |
| `surface.raised` | `#33353C` | Card fill |
| `text.muted` | `#E8E8EB` | Resolution caption and adjacent port names |

| Additional paint | Use |
| --- | --- |
| `#1B1C20` | Graph ground, socket surround and wire underlay, 4.8 px at a 144 px card width |
| `#33353C` · `#494B53` | Minor and major grid dots. Every fourth dot interval is a major interval. |
| `#FFFFFF16` | Grid line ink for graph editors that use line grids |
| `#FFFFFF` | Hover outline, hovered socket label plate and selected routing dot rim |
| `#E8E8EB` | Selected resolution caption and view badge glyph |
| `#222328` · `#E8E8EB` | View badge fill and edge |
| `#416B98` · `#E8E8EB` | Inspected node marker with a primary edge. The navigation pin focus and selection border also follows the active accent. |
| 45% · 20% | Search fades nonmatching cards and their captions to 45% and links touching them to 20%. |
| 50% | Disabled preview texture opacity |

### Graph text and zoom

The Information menu offers connector names across graph types. Material graphs also offer node formats, timings and view badges. Format captions show dimensions, channels and precision for images only. Value nodes and function nodes share one centered, bold line directly on the card below the title. Failed outputs omit the format caption. Timing is a separate option.

| Element | Face and size | Ink |
| --- | --- | --- |
| Material card title | Inter 700, 10 × zoom at compact scale, normally clamped to 7–16 | Same contrast choice as the corresponding tool glyph |
| Port label | Inter 700, matching the title | `#E8E8EB` on the canvas. The directly hovered port uses contrasting text on a white plate. |
| Resolution and format footer | Inter 400, 12 × zoom, normally clamped to 5.5–13 | `#E8E8EB` |
| Frame title and navigation pin | Inter 400, 18 × zoom, minimum 1 | Foreground chosen against the graph ground |
| Comment | Document text | Contrasting canvas ink. A selected note gets a 1 px accent indicator underline. |

Node titles and connector labels use the same whole-pixel font size at the current zoom and display scale. The minimum drops for a card narrower than the lower bound. The footer sits inside the card. Title and port label sizes follow the available header space.

### Material nodes and quick tools

The [material swatches](../crates/ui-egui/src/graph/material_colors.rs) supply the original colors. **Displayed fill** is the color to match on the header, quick tool or menu badge. **Ink** is the title or glyph color. The [Dark palette](../crates/ui-egui/src/appearance/graphite.rs#L40) applies the same contrast rule to material, Function and FX-Map category colors after theme overrides.

- A swatch with relative luminance of 0.50 or higher keeps its original fill and uses window ink (`#111215`).
- A darker swatch uses white (`#FFFFFF`). If the original fill falls short of 4.5∶1 against white, Dark scales all three linear RGB channels together and rounds each displayed byte down.

Uniform color shows white on `#B25A7B` (4.52∶1). Directional Blur keeps its pale orange `#F8B87D` with window ink (10.83∶1). These changes affect the title and tool artwork only. The node’s image keeps its own colors.

| Displayed fill | Ink | Original | Material definition IDs |
| --- | --- | --- | --- |
| `#606062` | `#FFFFFF` | `#606062` | `pixel_processor`, `value_processor` |
| `#767677` | `#FFFFFF` | `#9A9A9B` | `fx_map` |
| `#F7F7F7` | `#111215` | `#F7F7F7` | `channels_shuffle`, `grayscale_conversion`, `blend` |
| `#BCE34A` | `#111215` | `#BCE34A` | `curve` |
| `#C4E07E` | `#111215` | `#C4E07E` | `levels` |
| `#3F8536` | `#FFFFFF` | `#66CF59` | `hsl` |
| `#31855B` | `#FFFFFF` | `#49BD83` | `gradient_map` |
| `#328560` | `#FFFFFF` | `#41A578` | `gradient_dynamic` |
| `#1C8475` | `#FFFFFF` | `#2AB29E` | `warp` |
| `#2D818D` | `#FFFFFF` | `#45BACA` | `directional_warp` |
| `#416B98` | `#FFFFFF` | `#416B98` | `transformation`, `normal` |
| `#9B6781` | `#FFFFFF` | `#E69BC1` | `bitmap`, `text`, `svg` |
| `#B25A7B` | `#FFFFFF` | `#DF729B` | `uniform` |
| `#AC615B` | `#FFFFFF` | `#EB877F` | `emboss` |
| `#A16A2D` | `#FFFFFF` | `#EB9D46` | `blur` |
| `#F8B87D` | `#111215` | `#F8B87D` | `directional_blur` |
| `#F9DA5C` | `#111215` | `#F9DA5C` | `sharpen` |
| `#FDE674` | `#111215` | `#FDE674` | `distance` |
| `#816F97` | `#FFFFFF` | `#B69DD4` | `input_color`, `input_grayscale`, `input_value`, `output` |
| `#B15C73` | `#FFFFFF` | `#F481A0` | `graph_instance` |
| `#53565E` | `#FFFFFF` | `#53565E` | Unknown material definition |

Node insertion tools keep their swatches and glyphs on hover and press. Keyboard focus remains visible. A glyph on a neutral card uses white against the card fill. Link creation mode and the parent-size link use toolbar ink at rest.

### Ports and routing dots

| Color | `materialcraft.node` entry | Meaning |
| --- | --- | --- |
| `#D9D9D9` | `port_gray` | Grayscale image |
| `#378EF0` | `port_color` | Color image with default accent |
| `#66FF66` | `port_value` | Numeric or untyped value |
| `#B7BDC4` | `port_any` | Unresolved output |
| `#70A0FD` | `port_integer` | Material integer or integer vector |
| `#F16982` | `port_boolean` | Boolean |
| `#FAC456` | `port_text` | String |
| `#696969` | `port_primary` | Center mark of a primary input |
| `#5E8DBC` | `function_float_port` | Function numeric operand |
| `#FFCE75` | `function_integer_port` | Function integer operand |
| `#555555` · `#7F7F7F` | `dot_body` · `dot_hover` | Routing dot at rest and on hover |

A split input combines the grayscale and color halves. A resolved image output follows the actual image kind. The color socket uses its own blue so selected wires can remain pale.

Material `dot`, Function `passthrough` and FX-Map Dot have no title band. Their [toolbar and menu glyphs](../crates/ui-egui/src/graph/node_badge.rs) use white directly on the panel. The original material and Function dot swatch is `#556E70` and the original `fx_dot` swatch is `#B4B4B4`. The canvas uses `dot_body` and `dot_hover` above.

### Function and FX-Map nodes

[Function nodes](../crates/ui-egui/src/function/node_kind.rs) inside Pixel Processor and Value Processor share the standalone Function palette. The orange output color fills the card body while the header keeps its category color. The missing-operation header and output body use their original fills. [FX-Map nodes](../crates/ui-egui/src/pattern/kind.rs) use the same fill and ink for the header and the symbol panel.

| Displayed fill | Ink | Original | `materialcraft.node` entry | Use |
| --- | --- | --- | --- | --- |
| `#A23F4A` | `#FFFFFF` | `#A23F4A` | `header_instance` | Function instance |
| `#5C626E` | `#FFFFFF` | `#5C626E` | `function_constant` | Constant |
| `#6D52B5` | `#FFFFFF` | `#6D52B5` | `function_variables` | Variables |
| `#A83C34` | `#FFFFFF` | `#A83C34` | `function_samplers` | Samplers |
| `#3A66B0` | `#FFFFFF` | `#3A66B0` | `function_vector` | Vector and Cast |
| `#3B7F4C` | `#FFFFFF` | `#3B7F4C` | `function_operator` | Operator |
| `#B35A2C` | `#FFFFFF` | `#B35A2C` | `function_logical` | Logical, Comparison and Control |
| `#1B8196` | `#FFFFFF` | `#1E8AA0` | `function_fallback` | Other categories |
| `#FFA31A` | `#111215` | `#FFA31A` | `function_output_color` | Output body |
| `#D2237D` | `#FFFFFF` | `#D2237D` | `function_missing_color` | Missing operation or unresolved instance |
| `#A06C12` | `#FFFFFF` | `#E69D1F` | `fx_quadrant` | Quadrant |
| `#3F835D` | `#FFFFFF` | `#4B996D` | `fx_switch` | Switch |
| `#4979AC` | `#FFFFFF` | `#4F83B9` | `fx_iterate` | Iterate |

The [base tokens](../crates/ui-egui/src/graph/node_colors.rs) include `header_title` (`#E8E8EB`) and `fx_symbol_color` (`#232323`). Dark resolves the ink in the table against each displayed fill. FX-Map ports keep `fx_port_color` (`#ACAFFF`) and the root star uses `fx_root_color` (`#FFD700`).

### Library results

Library assets use the same primary label color, gray hover and accent selection across categories. Tiny and List use 26 px rows with square highlights and padding around the artwork. Category highlights span the full width of the left pane. Preview images retain their own colors. The category data colors defined for other themes are unused here.

## Viewports

These colors apply to the interface over the image and scene. The `materialcraft.viewport` group supplies the named entries.

| Color | Entry or element | Use |
| --- | --- | --- |
| `#A8A8AC` | `text` | Muted lettering over the canvas |
| `#0000005A` | `text_shadow` | Shadow copy offset by 1 px right and down |
| `#E05252` · `#62C462` · `#5284EA` | `axis_x` · `axis_y` · `axis_z` | 3D axes |
| `#7FC8FF` | `bounds` | Bounding box |
| `#FF9A2E` | `selection` | Selected object outline |
| `#FFFFFF` | `light` | Light gizmo |
| `#A0A0A060` | `grid` | Ground grid. Minor lines use half strength. The fade factor reaches 20% at the outer edge. |
| `#416B98` | `accent` | Tiled image outline and source color for UV edges |
| `#416B9866` | UV mesh | 40% opacity, 1 px edges |
| `#000000` | `frame` | Untiled picture outline |
| `#9A9A9A` · `#666666` | 2D transparency checker | Local image checker pair |
| `#000000A0` · `#FFFFFF` | Sampler cross and ring | 3 px dark stroke under a 1 px white stroke |
| `#000000C8` | Image information | Backing behind the bottom-left size line |
| `#33353C` · `#416B98` | 3D render progress | Empty bar and completed portion |

The 2D size line and empty view hint, 3D resolution, sample count, timing, frame rate, statistics and axis lettering share 12 px Inter Regular. Rendered materials, thumbnails, custom frame colors, channel gradients, sampled pixels, imported pictures and explicitly chosen 3D backgrounds follow the scene or document data. They have no fixed UI swatch.

## Resolved color index

The default Dark theme maps 127 color roles to 44 distinct root values, including translucency, data colors and overlays. Read the root column for the outer application. A dash means the dock inherits the same value. Three resolved entries differ in the dock. Grouped choices also resolve `state.stripe` to `#494B5340` from the local hover fill. The buttons themselves draw no stripes. A role can be available even if the current workspace has no visible instance of it.

### Surfaces

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#111215` | `#33353C` | `surface.background` |
| `#1B1C20` | — | `surface.canvas`, `surface.canvas_pattern`, `surface.page`, `surface.title` |
| `#222328` | — | `surface.panel` |
| `#111215` | `#222328` | `surface.chrome` |
| `#111215` | — | `surface.lane`, `surface.sunken` |
| `#33353C` | — | `surface.raised`, `surface.control`, `surface.primary_disabled` |
| `#416B98` | — | `surface.primary`, `surface.knob`, `surface.primary_hover`, `surface.primary_pressed` |
| `#00000080` | — | `surface.scrim` |
| `#E8E8EB` | — | `surface.inverse` |
| `#0000005A` | — | `surface.shadow` |

### Text

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#E8E8EB` | — | `text.normal`, `text.on_accent_indicator`, `text.on_accent_fill`, `text.on_picture`, `text.on_primary`, `text.on_selected` |
| `#A8A8AC` | — | `text.muted`, `text.faint`, `text.disabled` |
| `#111215` | — | `text.on_status`, `text.on_inverse` |

### Lines and focus

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#111215` | `#33353C` | `line.divider` |
| `#33353C` | — | `line.border`, `line.control_edge` |
| `#111215` | — | `line.button_edge`, `line.knob_edge`, `line.frame` |
| `#A8A8AC` | — | `line.mark`, `line.grip` |
| `#416B98` | — | `line.focus` |
| `#416B9880` | — | `line.focus_weak` |
| `#00000000` | — | `line.default_edge` |

### Accent

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#416B98` | — | `accent.indicator`, `accent.fill`, `accent.soft`, `accent.border`, `accent.fill_hover`, `accent.fill_pressed`, `accent.indicator_pressed` |
| `#E8E8EB` | — | `accent.indicator_hover`, `accent.text`, `accent.on_soft` |

### Control states and search

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#33353C` | — | `state.hover`, `state.match` |
| `#494B53` | — | `state.pressed` |
| `#416B98` | — | `state.selected`, `state.selected_hover`, `state.match_current` |
| `#222328` | — | `state.disabled_fill` |
| `#416B9846` | — | `state.text_selection` |
| `#E8E8EB` | — | `state.text_selection_ink` |
| `#33353C40` | — | `state.stripe` |

### Status messages

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#96DF80` | — | `status.good.text`, `status.good.on_neutral`, `status.good.border`, `status.good.solid` |
| `#222328` | — | `status.good.soft`, `status.warn.soft`, `status.bad.soft`, `status.info.soft` |
| `#E8E8EB` | — | `status.good.solid_hover`, `status.warn.solid_hover`, `status.bad.solid_hover`, `status.info.solid_hover` |
| `#A8A8AC` | — | `status.good.solid_pressed`, `status.warn.solid_pressed`, `status.bad.solid_pressed`, `status.info.solid_pressed` |
| `#E8B965` | — | `status.warn.text`, `status.warn.on_neutral`, `status.warn.border`, `status.warn.solid` |
| `#FF9F9D` | — | `status.bad.text`, `status.bad.border`, `status.bad.solid` |
| `#FFA29F` | — | `status.bad.on_neutral` |
| `#93C0FF` | — | `status.info.text`, `status.info.on_neutral`, `status.info.border`, `status.info.solid` |

### Overlays

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#8FBEFF` | — | `overlay.stroke`, `overlay.cursor`, `overlay.caret` |
| `#416B98` | — | `overlay.line`, `overlay.ghost`, `overlay.handle_stroke` |
| `#00000099` | — | `overlay.halo` |
| `#FFFFFF` | — | `overlay.handle_fill`, `overlay.marquee` |
| `#4AFFFF` | — | `overlay.guide` |
| `#8C8C8C` | — | `overlay.grid` |
| `#FAFAFA` | — | `overlay.checker_light` |
| `#D6D6D6` | — | `overlay.checker_dark` |

### Charts, channels and keys

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#F47B74` | — | `data.series.0` |
| `#DF911A` | — | `data.series.1` |
| `#A2AF29` | — | `data.series.2` |
| `#2FC183` | — | `data.series.3` |
| `#00BAC9` | — | `data.series.4` |
| `#52A9FE` | — | `data.series.5` |
| `#AC8FF8` | — | `data.series.6` |
| `#E17CC2` | — | `data.series.7` |
| `#EB1E1E` | — | `data.red` |
| `#1EEB1E` | — | `data.green` |
| `#2828F0` | — | `data.blue` |
| `#EBEBEB` | — | `data.luma`, `data.key_white` |
| `#00C8EB` | — | `data.cyan` |
| `#E600A0` | — | `data.magenta` |
| `#F0DC00` | — | `data.yellow` |
| `#282828` | — | `data.scope` |
| `#1F1F1F` | — | `data.key_black` |
| `#416B98` | — | `data.playhead` |

### Window captions and bevels

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#FF9F9D` | — | `caption.close_hover` |
| `#111215` | — | `caption.close_text` |
| `#494B53` | — | `bevel.light` |
| `#222328` | — | `bevel.midlight` |
| `#000000` | — | `bevel.shadow`, `bevel.dark` |

### Dark accent choices

**Preferences → General → Accent color** shows a native swatch beside each choice and in the closed field. The 15 px square has a 1 px muted edge. It previews the resolved fill for the staged brightness. **Theme default** and **Graphite blue** both restore `#416B98` and its original interaction colors in Dark. For the other choices, the [original seeds](../crates/ui-egui/src/theme.rs) supply only the hue. The Dark palette takes the lightness and 80% of the chroma of Graphite blue in OKLCH, reducing lightness as needed for primary text contrast. The slider thumb, active track, field focus, arrows, selections and buttons share that fill.

| Choice | Seed | Choice | Seed |
| --- | --- | --- | --- |
| Cyan | `#4CC6DE` | Violet | `#A98BFF` |
| Copper | `#E58A4E` | Green | `#3FCF8E` |
| Coral | `#F06A52` | Amber | `#F5B544` |
| Blue | `#5B96FF` | Pink | `#F36AA3` |

The following swatches are the actual fills in Dark.

| Choice | Swatch | Choice | Swatch |
| --- | --- | --- | --- |
| Theme default | `#416B98` | Graphite blue | `#416B98` |
| Cyan | `#31717F` | Copper | `#885D42` |
| Coral | `#8B594F` | Blue | `#526890` |
| Violet | `#6A618C` | Green | `#427259` |
| Amber | `#7E6339` | Pink | `#885769` |

## Source and verification

- [Palette and canvas scope](../crates/ui-egui/src/appearance/graphite.rs), [dock, inspector and font scopes](../crates/ui-egui/src/appearance.rs), [compact sizes](../crates/ui-egui/src/sizes.json) and [font discovery](../crates/ui-egui/build.rs)
- [Native swatches](../crates/ui-egui/src/preference/general_page.rs), [Export dialog](../crates/ui-egui/src/export/mod.rs) and [node foregrounds](../crates/ui-egui/src/graph/node_palette.rs)
- [Buttons and toolbar](../crates/ui-egui/src/toolbar.rs), [dropdowns](../crates/ui-egui/src/toolbar/dropdown.rs), [dock titles](../crates/ui-egui/src/docking/title_controls.rs), [property names](../crates/ui-egui/src/property/caption.rs), [grouped choices](../crates/ui-egui/src/property/input.rs), [readouts](../crates/ui-egui/src/property/section.rs) and [slider states](../crates/ui-egui/src/widgets.rs)
- [Tree rows and branches](../crates/ui-egui/src/sidebar.rs), [Explorer rows](../crates/ui-egui/src/explorer/explorer_tree.rs), [Library categories](../crates/ui-egui/src/library.rs) and [tile faces](../crates/ui-egui/src/library/library_tile_face.rs)
- [Node data colors](../crates/ui-egui/src/graph/node_colors.rs), [node type and text](../crates/ui-egui/src/graph/node_kind.rs), [card and wire painting](../crates/ui-egui/src/graph/canvas/card_paint.rs), [graph zoom](../crates/ui-egui/src/graph/canvas.rs) and [viewport ink](../crates/ui-egui/src/data_colors.rs)

The index uses resolved root and dock token values. Local constants and paint rules supply the component exceptions. Text samples use the app’s font families, glyph layout and accessibility tree. Anti-aliasing, translucent layers, display scaling and document content can change the final pixel color.
