# MaterialCraft · Graphite Dark

The default **Dark** workspace uses the `craft.artcraft` theme with standard contrast, compact density, the theme accent and 100% interface scale. This inventory covers the resolved palette and the local styling that MaterialCraft applies on top of it.

Use [the workspace palette](#workspace-palette) to match a visible element, [typography](#typography) for text, [component states](#component-states) for interactions, [the graph](#graph) for nodes and ports, [viewports](#viewports) for overlays and [the token index](#resolved-color-index) for exact role names.

Colors use sRGB `#RRGGBB` or `#RRGGBBAA`, with the last pair giving opacity before compositing. `#00000000` is fully transparent. Dimensions are logical pixels. At 2× display scale, 12 logical pixels span 24 device pixels.

## Workspace palette

| Color | Typical use |
| --- | --- |
| `#101011` | Window, main menu surround and gaps between docks |
| `#121214` | Viewport toolbar dividers |
| `#151517` | Sunken fields and input wells |
| `#19191A` | Graph, 2D surround and default 3D studio background |
| `#1B1B1D` | Panel title strip, inactive tab and Library items area |
| `#202022` | Panel body, including the Properties body |
| `#212123` | Toolbar inside a dock |
| `#28282B` | Empty 3D render progress bar |
| `#29292C` | Library fallback icon tile |
| `#2A2A2D` | Section bar and raised surface |
| `#2D2D2E` | Material graph card |
| `#303033` | Dock body divider |
| `#323235` | Control surface, field edge, tab hover and Explorer branch guides |
| `#37373B` · `#444449` | General hover and pressed surfaces |
| `#416B98` · `#4A75A2` | Selected row and selected row under the pointer |
| `#656567` | General disabled ink |
| `#868789` | Disabled Properties values, slider fill and thumb |
| `#89898C` | Grips, resting scrollbar handles and Dock Button glyphs |
| `#AAAAAD` | Secondary labels, inactive headings and status text |
| `#D1D1D3` | Dock text, tool glyphs and editable numeric values |
| `#F5F5F6` | Main menu, active panel headings, strong property labels and selected text |
| `#FFFFFF` | Text on accent buttons, hovered tool icons and hovered slider thumbs |

## Typography

| Role | Family key | Face and weight | Size | Line height |
| --- | --- | --- | --- | --- |
| `typography.caption` | `ui` | Inter Regular 400 | 11 | 14 |
| `typography.label` | `ui` | Inter Regular 400 | 12 | 16 |
| `typography.body` | `ui` | Inter Regular 400 | 12 | 16 |
| `typography.body_strong` | `ui_semibold` | Inter Bold 700 | 12 | 16 |
| `typography.title` | `ui_semibold` | Inter Bold 700 | 12 | 18 |
| `typography.heading` | `ui_semibold` | Inter Bold 700 | 13 | 20 |
| `typography.body_large` | `ui` | Inter Regular 400 | 15 | 20 |
| `typography.mono` | `mono` | DM Mono Regular 400 | 12 | 16 |
| `typography.display` | `ui_semibold` | Inter Bold 700 | 38 | 46 |

These are the compact style metrics. Property names use 12 px bold. Dropdown rows and their headings use 12 px regular. The family key `ui_semibold` maps to the 700 face in this build. Line height is a layout token. The actual glyph height varies by face, case and content.

### Text in the workspace

The examples combine the current text roles with the rendered text runs for the Normal and Blur selections. The captures cover 1760 × 1100 at 1× and 2× and 1280 × 800 at 1×. The font map, text runs and accessibility labels distinguish captions, property names and values that share the same row.

| Where | Example | Face and size | Color |
| --- | --- | --- | --- |
| Main menu | File, Edit, Tools | Inter 400 · 12 | `#F5F5F6` |
| Active dock heading | EXPLORER, LIBRARY | Inter 700 · 12 | `#F5F5F6` |
| Selected tree row | Graph items | Inter 700 · 12 | `#F5F5F6` |
| Package or group | Graphite-preview.mcraft | Inter 700 · 12 | `#D1D1D3` |
| Ordinary tree row, tool label | Favorites, Scene | Inter 400 · 12 | `#D1D1D3` |
| Library grid caption, unit | Comment, Frame, % | Inter 400 · 11 | `#AAAAAD` |
| Status, inherited value | Available CPU threads, Input x 1 | Inter 400 · 12 | `#AAAAAD` |
| Disabled toolbar text | UV | Inter 400 · 12 | `#656567` |
| Properties section | BASE PARAMETERS | Inter 700 · 12 | `#D1D1D3` |
| Property heading | Output size, Intensity | Inter 700 · 12 | `#F5F5F6` |
| Axis or unselected option | Width, OpenGL | Inter 400 · 12 | `#D1D1D3` |
| Selected option | DirectX, Use input height | Inter 400 · 12 | `#FFFFFF` |
| Resting number | 3, 1.5, 96 | DM Mono 400 · 12 | `#D1D1D3` |
| Resting linked Height | 0 | DM Mono 400 · 12 | `#868789` |

**Font files.** The build looks for `graphite/inter/Inter_400Regular.ttf`, `graphite/inter/Inter_700Bold.ttf` and `graphite/dm-mono/DMMono_400Regular.ttf` under `CRAFT_FONTS_DIR` or the workspace’s `craft-fonts` directory. It activates these faces together when all three are available. Without the set, the build uses the suite font stack. The captured proportional and bold families have Phosphor Regular as an icon fallback. The monospace stack starts with DM Mono, followed by Hack, Ubuntu-Light and egui-icons. Language-specific fallback can add faces. Toolbar artwork also uses SVG icons.

**Number fields.** Plain numerical readouts switch to DM Mono while idle when the glyphs fit. During editing, Craft retains its native text layout for caret placement and selection. A clipped value or missing glyph keeps the original face. A caption such as `Parent x 1` remains a proportional label beside the numerical exponent.

### Compact sizing for text and controls

| Element | Size |
| --- | --- |
| Window title and options bars | 34 high |
| Dock header, large tab, regular tab | 32, 32, 26 high |
| Tree row, menu or item row, text row | 30, 24, 18 high |
| Small control, regular control, button | 22, 22, 24 high |
| Checkbox well, small and regular icons, large icon | 22, 15, 16 |
| Small and regular glyph tokens | 15, 12.8 |
| Small and regular numeric widths | 60, 65 |
| Control padding, tight gap | 6, 4 |
| Thin, medium, thick, focus strokes | 1, 1.5, 2, 2 |
| Control and button radius, panel radius | 4, 6 |
| Dock gap and default column width | 2, 290 |

## Component states

### Shell, tools and trees

- The dock shell uses `#101011` for the background and divider and a transparent border. Inside a dock the toolbar becomes `#212123` and the section surface becomes `#2A2A2D`.
- Active panel headings use `#F5F5F6` for the glyph and text. Only the panel name is uppercased in a title like “Atomic_sample - GRAPH”. Inactive headings use muted ink. The keyboard focus indicator for a dock title uses a 2 px stroke.
- Search, dropdowns, single-line text fields and numbers in edit mode share a 22 px height, a 4 px corner radius, a `#151517` well and a 1 px `#416B98` focus stroke. Slider numbers use an underline at rest. Multiline editors keep their line count.
- Toolbar dropdowns use the root text palette. Their regular menu rows use `#F5F5F6`. Headings use the same type size and weight and carry the heading role for accessibility.
- Toolbar glyphs rest at `#D1D1D3`. Dock Buttons use the grip gray `#89898C` for pin, dock, undock, maximize, restore and close. Both groups turn `#FFFFFF` on hover and keep their background. A selected icon toggle keeps its `#416B98` surface on hover. The `caption.close_hover` role in the index belongs to window chrome.
- Scrollbars show a 6 px handle in `#89898C`. The track is transparent so each dock keeps its own surface. The hovered and dragged handle uses `#AAAAAD`.
- Tree disclosures use `#416B98`. Explorer branch guides use a 1 px `#323235` stroke. Both switch to `#F5F5F6` on a selected row.
- Library thumbnail borders use `#416B98` at rest, `#AAAAAD` on hover and `#D1D1D3` on selected hover. Selection increases the border from 1 to 2 px. The fallback tile uses a 7 px radius.

### Properties and sliders

| Part or state | Appearance |
| --- | --- |
| Inspector body | `surface.chrome` becomes `#202022` and `state.disabled_fill` becomes `#151517`. |
| Section | `#2A2A2D` band with `#D1D1D3` text and disclosure icon. |
| Picker | `#416B98` arrow, `#323235` divider, `#AAAAAD` disabled text. |
| Slider at rest | 2.8 px rail in `#161617`, filled portion and round thumb in `#416B98`, rim in `#151516`. |
| Hover or pointer drag | The thumb turns `#FFFFFF`. The fill stays blue. No pointer halo is added. Keyboard focus remains visible. |
| Linked or disabled in Properties | Fill, thumb and numerical readout share `#868789`. This comes from adjusting `text.disabled` to meet 4.5∶1 against the panel. |
| Idle number | 1.5 px `#0C0C0D` underline 4 px above the bottom of the field. Editing removes the underline. |
| Relative output size | Exponents −12, 0 and +12 display `Parent / 4096`, `Parent x 1` and `Parent x 4096`. Input-relative mode uses `Input` in the same positions. |

### Elevation

| Role | Color | Offset x, y | Blur | Spread |
| --- | --- | --- | --- | --- |
| Popup | `#00000096` · 58.8% | 0, 6 | 20 | 0 |
| Floating surface | `#00000096` · 58.8% | 0, 10 | 32 | 0 |
| Knob | `#0000005A` · 35.3% | 0, 1 | 0 | 0.5 |
| Graph card, far | `#00000066` · 40% | 0, 6 | 16 | 0 |
| Graph card, contact | `#00000052` · 32.2% | 0, 1.5 | 3.2 | 0 |

The graph shadow dimensions refer to a 144 px card. They scale with the card. The first three rows describe the elevation tokens available to controls.

## Graph

### Canvas and interaction

The dashed marquee uses `accent.fill` (`#416B98`) in all graph types. The general overlay token listed below does not draw the graph marquee.

The material canvas changes five palette entries inside its own drawing scope. This keeps the wire selection and card colors independent of the surrounding toolbars.

| Role | Canvas color | Use |
| --- | --- | --- |
| `line.mark` | `#416B98` | Idle wire, 1.75 px at a 144 px card width |
| `accent.indicator` | `#ECECEE` | Selected wire, 2.2 px, and selected card outline, 2 px |
| `line.border` | `#00000000` | Transparent card border |
| `surface.raised` | `#2D2D2E` | Card fill |
| `text.muted` | `#D1D1D3` | Resolution caption and adjacent port names |

| Additional paint | Use |
| --- | --- |
| `#19191A` | Graph ground, socket surround and wire underlay, 4.8 px at a 144 px card width |
| `#38383A` · `#4B4B4D` | Minor and major grid dots. Every fourth dot interval is a major interval. |
| `#FFFFFF16` | Grid line ink for graph editors that use line grids |
| `#FFFFFF` | Hover outline, hovered socket label plate and selected routing dot rim |
| `#F5F5F6` | Selected resolution caption and view badge glyph |
| `#202022` · `#D1D1D3` | View badge fill and edge |
| `#4CC6DE` · `#FFFFFF` | Inspected node marker during multiple selection, with white edge. The navigation pin focus and selection border also uses this legacy cyan. |
| 45% · 20% | Search fades nonmatching cards and their captions to 45% and links touching them to 20%. |
| 50% | Disabled preview texture opacity |

### Graph text and zoom

| Element | Face and size | Ink |
| --- | --- | --- |
| Material card title | Inter 700, 9.2 × zoom, normally clamped to 7–16 | Contrast-dependent against its header |
| Port label | Inter 700, matching the title | `#D1D1D3` on the canvas. The directly hovered port uses contrasting text on a white plate. |
| Resolution and format footer | Inter 400, 11 × zoom, normally clamped to 5.5–13 | `#D1D1D3` or selected `#F5F5F6` |
| Frame title and navigation pin | Inter 400, 18 × zoom, minimum 1 | Foreground chosen against the graph ground |
| Comment | Document text | Contrasting canvas ink. A selected note gets a 1 px accent indicator underline. |

At 104% zoom, a material title measured 9.568 px and its footer 11.44 px. At 144% they measured 13.248 px and 13 px. The minimum drops for a card narrower than the lower bound. The footer sits inside the card. A transparent framework title underneath the custom title contributes no visible ink.

### Material nodes and quick tools

The `materialcraft.graph_toolbar` group supplies these swatches. Material IDs retain their engine spelling so they can be looked up directly in [material_colors.rs](../crates/ui-egui/src/graph/material_colors.rs).

| Color | Material definition IDs |
| --- | --- |
| `#606062` | `pixel_processor`, `value_processor` |
| `#9A9A9B` | `fx_map` |
| `#F7F7F7` | `channels_shuffle`, `grayscale_conversion`, `blend` |
| `#BCE34A` | `curve` |
| `#C4E07E` | `levels` |
| `#66CF59` | `hsl` |
| `#49BD83` | `gradient_map` |
| `#41A578` | `gradient_dynamic` |
| `#2AB29E` | `warp` |
| `#45BACA` | `directional_warp` |
| `#416B98` | `transformation`, `normal` |
| `#E69BC1` | `bitmap`, `text`, `svg` |
| `#DF729B` | `uniform` |
| `#EB877F` | `emboss` |
| `#EB9D46` | `blur` |
| `#F8B87D` | `directional_blur` |
| `#F9DA5C` | `sharpen` |
| `#FDE674` | `distance` |
| `#B69DD4` | `input_color`, `input_grayscale`, `input_value`, `output` |
| `#556E70` | `dot` |
| `#F481A0` | `graph_instance` |

Unknown IDs use `#53565E`. Glyphs choose between `#FFFFFF` and `#1C1C1D` and adjust for contrast. Quick node buttons, including Pin, Comment, Frame and Dot, keep both the original swatch and the original glyph while hovered or pressed. Keyboard focus remains visible. Material titles prefer `#F5F5F6` on sufficiently dark fills. The alternate inks are `#FFFFFF` and contrast-adjusted `#141416`. In the sample, Pixel processor used `#F5F5F6` and Blend, Blur and FX-Map used `#141416`. The group also carries `link` = `#FFC12E`. The Graphite parent-size link uses the standard toolbar ink.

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

### Function and FX-Map nodes

| Color | `materialcraft.node` entry | Use |
| --- | --- | --- |
| `#A23F4A` | `header_instance` | Function instance |
| `#FFFFFF` | `header_title` | Light header text |
| `#5C626E` | `function_constant` | Constant |
| `#6D52B5` | `function_variables` | Variables |
| `#A83C34` | `function_samplers` | Samplers |
| `#3A66B0` | `function_vector` | Vector and Cast |
| `#3B7F4C` | `function_operator` | Operator |
| `#B35A2C` | `function_logical` | Logical, Comparison and Control |
| `#1E8AA0` | `function_fallback` | Other categories |
| `#FFA31A` | `function_output_color` | Function output |
| `#D2237D` | `function_missing_color` | Missing operation |
| `#556E70` | Material `dot` | Function passthrough |
| `#E69D1F` | `fx_quadrant` | Quadrant |
| `#4B996D` | `fx_switch` | Switch |
| `#4F83B9` | `fx_iterate` | Iterate |
| `#B4B4B4` | `fx_dot` | Dot |
| `#232323` | `fx_symbol_color` | Symbol |
| `#ACAFFF` | `fx_port_color` | Port |
| `#FFD700` | `fx_root_color` | Root |

### Library category stripes

These data colors come from `materialcraft.library`. They identify an entry category and can differ from its graph swatch.

| Color | Key | Category |
| --- | --- | --- |
| `#5C626E` | `neutral` | Fallback |
| `#4A5A8A` | `function` | Function nodes, Functions, MCF functions and Values |
| `#B35A2C` | `pattern` | Texture generators under Patterns |
| `#A83C34` | `noise` | Other texture generators |
| `#3B7F4C` | `filter` | Filters |
| `#3A66B0` | `material` | Material filters and PBR materials |
| `#7A4F9E` | `mesh` | Mesh-based generators |
| `#2F868A` | `spline` | Spline & Path tools |
| `#8A762F` | `view` | 3D view |

## Viewports

These colors apply to the interface over the image and scene. The `materialcraft.viewport` group supplies the named entries.

| Color | Entry or element | Use |
| --- | --- | --- |
| `#969696` | `text` | Lettering checked against the canvas at 3∶1 |
| `#000000C0` | `text_shadow` | Shadow copy offset by 1 px right and down |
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
| `#28282B` · `#416B98` | 3D render progress | Empty bar and completed portion |

The 2D size line, 3D resolution, sample count, timing, frame rate and axis lettering use Inter Regular 11. The empty 2D view hint and 3D statistics use Inter Regular 12. Rendered materials, thumbnails, custom frame colors, channel gradients, sampled pixels, imported pictures and explicitly chosen 3D backgrounds follow the scene or document data. They have no fixed UI swatch.

## Resolved color index

The tables list all 127 color roles in the default Dark theme. Read the root column for the outer application. A dash means the dock inherits the same value. Five resolved entries differ in the dock. More specific component choices are documented above. A role can be available even if the current workspace has no visible instance of it.

### Surfaces

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#101011` | `#2A2A2D` | `surface.background` |
| `#19191A` | — | `surface.canvas`, `surface.canvas_pattern`, `surface.page` |
| `#202022` | — | `surface.panel` |
| `#101011` | `#212123` | `surface.chrome` |
| `#151517` | — | `surface.lane`, `surface.sunken` |
| `#1B1B1D` | — | `surface.title` |
| `#2A2A2D` | — | `surface.raised` |
| `#323235` | — | `surface.control` |
| `#416B98` | — | `surface.primary`, `surface.knob` |
| `#305A85` | — | `surface.primary_hover` |
| `#254E79` | — | `surface.primary_pressed` |
| `#31445A` | — | `surface.primary_disabled` |
| `#00000080` | — | `surface.scrim` |
| `#EBEBEB` | — | `surface.inverse` |
| `#00000096` | — | `surface.shadow` |

### Text

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#F5F5F6` | `#D1D1D3` | `text.normal` |
| `#AAAAAD` | — | `text.muted`, `text.faint` |
| `#656567` | — | `text.disabled` |
| `#FFFFFF` | — | `text.on_accent_indicator`, `text.on_accent_fill`, `text.on_picture`, `text.on_primary` |
| `#000000` | — | `text.on_status` |
| `#F5F5F6` | — | `text.on_selected` |
| `#0D0D0D` | — | `text.on_inverse` |

### Lines and focus

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#101011` | `#303033` | `line.divider` |
| `#323235` | — | `line.border`, `line.control_edge` |
| `#161617` | — | `line.button_edge` |
| `#151516` | — | `line.knob_edge` |
| `#0D0D0D` | — | `line.frame` |
| `#909090` | — | `line.mark` |
| `#89898C` | — | `line.grip` |
| `#416B98` | — | `line.focus` |
| `#416B9880` | — | `line.focus_weak` |
| `#00000000` | — | `line.default_edge` |

### Accent

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#416B98` | — | `accent.indicator`, `accent.fill`, `accent.soft`, `accent.border` |
| `#6496DD` | — | `accent.indicator_hover` |
| `#6896D8` | — | `accent.indicator_pressed` |
| `#305A85` | — | `accent.fill_hover` |
| `#254E79` | — | `accent.fill_pressed` |
| `#93C0FF` | — | `accent.text` |
| `#FFFFFF` | — | `accent.on_soft` |

### Control states and search

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#37373B` | — | `state.hover` |
| `#444449` | — | `state.pressed` |
| `#416B98` | — | `state.selected` |
| `#4A75A2` | — | `state.selected_hover` |
| `#202022` | — | `state.disabled_fill` |
| `#416B9846` | — | `state.text_selection` |
| `#F5F5F6` | `#D1D1D3` | `state.text_selection_ink` |
| `#F0DC005A` | — | `state.match` |
| `#E8B0466E` | — | `state.match_current` |
| `#37373B40` | — | `state.stripe` |

### Status messages

| Root | Dock change | Color roles |
| --- | --- | --- |
| `#96DF80` | — | `status.good.text`, `status.good.on_neutral` |
| `#12250C` | — | `status.good.soft` |
| `#226300` | — | `status.good.border` |
| `#85DC6A` | — | `status.good.solid` |
| `#8ADF6F` | — | `status.good.solid_hover` |
| `#90DF78` | — | `status.good.solid_pressed` |
| `#E8B965` | — | `status.warn.text`, `status.warn.on_neutral` |
| `#291D06` | — | `status.warn.soft` |
| `#6C4C00` | — | `status.warn.border` |
| `#E8B046` | — | `status.warn.solid` |
| `#EAB44D` | — | `status.warn.solid_hover` |
| `#E9B75A` | — | `status.warn.solid_pressed` |
| `#FF9F9D` | — | `status.bad.text`, `status.bad.on_neutral` |
| `#321515` | — | `status.bad.soft` |
| `#8A2F33` | — | `status.bad.border` |
| `#FF8080` | — | `status.bad.solid` |
| `#FF8685` | — | `status.bad.solid_hover` |
| `#FF9391` | — | `status.bad.solid_pressed` |
| `#93C0FF` | — | `status.info.text`, `status.info.on_neutral` |
| `#142030` | — | `status.info.soft` |
| `#2D5387` | — | `status.info.border` |
| `#78ADF6` | — | `status.info.solid` |
| `#7CB0F8` | — | `status.info.solid_hover` |
| `#88B8FC` | — | `status.info.solid_pressed` |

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
| `#C42B1C` | — | `caption.close_hover` |
| `#FFFFFF` | — | `caption.close_text` |
| `#464648` | — | `bevel.light` |
| `#202022` | — | `bevel.midlight` |
| `#000000` | — | `bevel.shadow`, `bevel.dark` |

### Optional Dark accent seeds

In Preferences, **Theme default** keeps the Graphite accent above. Selecting a color supplies one of these Dark inputs to the theme resolver. Hover, press and selection colors can then change. The inputs come from [theme.rs](../crates/ui-egui/src/theme.rs).

| Choice | Seed | Choice | Seed |
| --- | --- | --- | --- |
| Cyan | `#4CC6DE` | Violet | `#A98BFF` |
| Copper | `#E58A4E` | Green | `#3FCF8E` |
| Coral | `#F06A52` | Amber | `#F5B544` |
| Blue | `#5B96FF` | Pink | `#F36AA3` |

## Source and verification

- [Palette and canvas scope](../crates/ui-egui/src/appearance/graphite.rs), [dock, inspector and font scopes](../crates/ui-egui/src/appearance.rs), [compact sizes](../crates/ui-egui/src/sizes.json) and [font discovery](../crates/ui-egui/build.rs)
- [Toolbar](../crates/ui-egui/src/toolbar.rs), [dropdowns](../crates/ui-egui/src/toolbar/dropdown.rs), [dock titles](../crates/ui-egui/src/docking/title_controls.rs), [property names](../crates/ui-egui/src/property/caption.rs), [readouts](../crates/ui-egui/src/property/section.rs) and [slider states](../crates/ui-egui/src/widgets.rs)
- [Tree rows](../crates/ui-egui/src/sidebar.rs), [Explorer branches](../crates/ui-egui/src/explorer/explorer_tree.rs), [Library categories](../crates/ui-egui/src/library.rs) and [tile faces](../crates/ui-egui/src/library/library_tile_face.rs)
- [Node data colors](../crates/ui-egui/src/graph/node_colors.rs), [node type and text](../crates/ui-egui/src/graph/node_kind.rs), [card and wire painting](../crates/ui-egui/src/graph/canvas/card_paint.rs), [graph zoom](../crates/ui-egui/src/graph/canvas.rs) and [viewport ink](../crates/ui-egui/src/data_colors.rs)

The index uses resolved root and dock token values. Local constants and paint rules supply the component exceptions. Text samples use the app’s font families, glyph layout and accessibility tree. Anti-aliasing, translucent layers, display scaling and document content can change the final pixel color.
