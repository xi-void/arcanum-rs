# Gameplay HUD themes

## Follower schematics

The [manufacturing order](DIALOGUE.md#follower-manufacturing-m171) uses
the package's existing schematic panel and lens. As in CE `sub_56D0D0`,
an NPC starts on Learned, first discipline, first page. Found is inert.
Empty disciplines show the installed introduction. Closing restores the
player's Learned or Found selection, including its page. Only the player
cogwheel opens that collection. Scheme selection stays on the character sheet.

Classic uses `ingredient-glyph` and `complexity` for component discipline
and minimum expertise. Hover a component for its selected carrier in
parentheses and the crafter's actual and required expertise. Both books
use [party-wide ingredient selection](CONTENT_FORMATS.md#m171-manufacturing).
Hover the product illustration for output quantity. ART 830/831 indicate
missing/present components when expertise permits. ART 358, 359 and 360
indicate insufficient expertise, missing components and readiness in that
priority order. The NPC book reads `mes/schematic_text.mes` 0–2 for
Combine results and 3–5 for control hints. Successful Combine uses the
existing discipline sound. For compatibility the player's Combine text
still reports the first failing ingredient in order. A wider replacement
font fits the complete recipe description within the package's box.
The maintainer's 800×600 dialogue and Pure Ore references show the
enabled fourth response and red missing parts. The Gauntlets reference
shows both parts available, including Sheet Metal requiring 40. These
views confirm CE's book offsets for the title (261, 30) and body
(219, 71, 466×75). Offscreen Vulkan checks on Intel HD 520 covered
800×600 at 100%, 1280×720 at 125% and 1920×1080 at 175% in Original and
Readable Classic. They exercised Magnus's reply, missing parts, expertise,
readiness, success, a changed carrier and return to Found. The isolated
HUD omits the live world behind the circular lens. The separate player
introduction checks render the world and book together.
See [native checks](SAVEGAMES.md#m171-follower-checkpoints).

## Follower sheets

Classic maps `previous-follower` and `next-follower` to interface ART
827/828. The arrows cycle active portraits by stable actor ID when
there is more than one. The upper-right button opens the `schemes` page
for players and companions. The bottom HUD `toggle-schematics` button
opens crafting. Passive views hide purchases. The NPC
age field carries the current mode. Packages can translate the three
mode labels and the five contextual descriptions with `follower_labels`
and `follower_help` under `[sheet]`. See [Classic](../ui/classic/theme.toml)
for the order and [mode behavior](APPLICATION_CONFIG.md#optional-follower-advancement).

### Advancement scheme panel

The installed loose `art/interface/interface.mes` maps ART 568 to
`char_Schem_Skills.ART` and 567 to `Scheme_Rot.ART`. Both images resolve
to `Arcanum1.dat`. The button is at (754, 21) on the sheet. The
235×325 panel at (503, 63) matches CE screen position (503, 104).
ART 229 supplies Flare12 for the original profile. Readable Classic uses
the character body role. The current name is centered in blue. Hover
turns a white list entry blue. The button uses `charedit.mes` hint 140.

The `[sheet.scheme_row]` template expands into 15 press targets of
160×16 starting at (23, 66) within the panel. Arrow ART 317/318 moves
one entry, wheel movement scrolls three and track presses scroll five.
The thumb uses ART 238/787/240 with a 12-pixel minimum before scaling.
The list clamps at the last full page. RS also identifies the original
scheme in the hover text using `authored_label` and numeric IDs, since
localized names may repeat.

## Packages

The playable alpha loads one HUD package at startup. Classic and Field Notes
are both TOML packages. They use the same component types, actions, asset
loader and hit testing. The Escape menu is a separate modal interface and
remains available with or without the HUD.

```sh
# Classic, using installed Arcanum UI artwork.
cargo run --locked --release --features windowed -- \
  play "$HOME/Work/arcanum-ce-test" --ui classic

# Replacement package. The path can also name the manifest itself.
target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
  --ui ui/field-notes --ui-scale 175

# World controls and Escape menu, with no HUD instance.
target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --ui off
```

Omit `--ui` for Classic. The windowed build presents through Vulkan. Press **[** or
**]** to adjust UI scale by 25 percentage points during play. Use **Tab**
or **Shift+Tab** to move between available HUD actions and **Enter** or
**Space** to activate the focused action. The mouse can activate the same
actions. World zoom is controlled separately by the wheel and **0**.
Theme and scale choices can be specified at each launch. The configured pause package also supplies the main menu. Its `[creation]` section sets the identity and pre-generated character artwork, fields, selection arrows and description geometry on the shared canvas. The allocation and merchant screens use the character sheet and inventory components of the active HUD. If the gameplay package omits these panels or the HUD is switched off, the front end mounts the Classic panels during creation and restores the selected HUD on entry to gameplay.

The HUD’s `[cursors]` table accepts `default`, `combat`, `skill`, `spell` and
`technology` ART references. The top-level `spell_cursor` takes precedence
over `cursors.spell`. Older packages without a technology cursor fall back
to `skill`, then `default`. The native pointer remains in window pixels
when the world zoom or shared panel scale changes.

### M153 ability cursors

The winning loose `art/interface/interface.mes` maps these IDs to files
in `Arcanum1.dat`. Classic names the corresponding VFS resources in its
[theme](../ui/classic/theme.toml).

| ID | Interface ART | Pixels | Signed hotspot | Playback and use |
|---|---|---|---|---|
| 0 | `cursor.art` | 24 × 27 | (0, 3) | Static ordinary pointer |
| 21 | `spellcur.art` | 25 × 27 | (1, 3) | Seven frames at 10 fps for spells, scrolls and positive-complexity items |
| 352 | `skillcur.art` | 26 × 33 | (2, 3) | Static skill pointer, also RS contextual **Use** |
| 353 | `battlecur.art` | 24 × 27 | (0, 3) | Static attack pointer |
| 620 | `TechCur.ART` | 24 × 28 | (−1, 0) | Static technology pointer |

TIG's `tig_mouse_cursor_set_art_frame` subtracts the signed hotspot from
the pointer position. [Native cursor preparation](../src/viewer/hud/cursor.rs)
pads out-of-bounds hotspots with transparency. ART 620 therefore has one
transparent column on the left and a native hotspot of (0, 0). Animated
clips start at frame zero and loop at the ART rate.

**Selection.** CE's `intgame_mode_cursors` and `intgame_refresh_cursor`
select a mode independently of the object under the pointer. Spell mode
uses 21, skill mode uses 352 and item mode starts at 21. For targeted
items, `item_use_on_obj` dispatches through `mp_item_activate` to
`item_ui_activate`. CE substitutes 620 for negative
`OBJ_F_ITEM_MAGIC_TECH_COMPLEXITY` and resets the item slot to 21 on
deactivation. The [installed executable](CONTENT_FORMATS.md#ce-and-installed-executable)
has the same table at 0x5C7178. At 0x571BD9–0x571BF6 it reads field 0x60
and skips the substitution only for a strictly positive value. RS follows
this branch for neutral items, which keep zero complexity in gameplay.
Immediate self-use creates no targeting cursor.

| Winning loose prototypes | Signed complexity | Default while targeting |
|---|---|---|
| Heal Lesser Wounds 10094, Light Fatigue Restore 10155 | +50 | Magick |
| Greater Healing 10154, Greater Fatigue Restore 10156, Morgana's Tears 10158 | +80 | Magick |
| Healing Salve 10079, Fatigue Restorer 10080, Potion of Persuasion 10089, Lockpicks 15104 | −65, −40, −56, −10 | Technology |
| Water 10078 | 0 | Technology artwork, neutral item |
| Molotov Cocktail 15229, Stun Grenade 15172 | −20, −30 | Throw |

**Throws.** `OIF_USE_IS_THROW` takes precedence over complexity, including
on the Molotov without the generic grenade flag. CE's hotkey path calls
`sub_573740`. It sets the inventory ART, overlays the current arrow at
(2, 2) and sets that as the composite hotspot. Classic uses the package's
ordinary arrow over the selected instance's inventory frame. Loose
`art/item/item_inven.mes` entries 9184 and 9121 resolve to
`I_Molitov.ART` (32 × 31) and `i_stun_grenade.ART` (24 × 32) in
`Arcanum2.dat`. The player's vanilla captures show the composite for
Molotov and Explosive Grenade, blue for Light Fatigue Restore and the
mechanical pointer for Healing Salve. Vanilla temporarily lowers the
displayed throw stack. RS leaves ownership and count intact until use.

**Hover.** CE's `sub_551910` and `sub_553A70` update inspection and
hover without replacing the mode cursor. RS deliberately shows **Use**
on an accepted recipient or tool target. Leaving it restores the selected
cursor. Spells and throws keep their cursor over both rejected objects
and valid ground. [M152 picking](CONTENT_FORMATS.md#m152-ability-target-selection)
alone determines the highlight and whether a click can proceed. Range,
sight and recipient restrictions still apply. A rejected click keeps the
selection. Cancellation restores ordinary hover or the attack cursor.
Inventory drag takes priority, and ordinary modal panels suppress targeting
except for a spell picking an inventory item.

## Classic typography

Classic starts with **Original Classic**, which uses the installed ART fonts.
To try **Readable Classic**, create `~/.config/arcanum-rs/typography.toml`
(under `$XDG_CONFIG_HOME/arcanum-rs` if configured), enter the following line,
and restart the game.

```toml
preset = "readable-classic"
```

| Readable Classic role | Shipped face | Size at 100% HUD scale |
| --- | --- | ---: |
| `book.title` / `book.body` — printed headings / body and unclassified notes | IM FELL English Regular | 17 / 15 |
| `handwritten` — personal notes, correspondence and script passages in books | Pinyon Script Regular | 18 |
| `newspaper` — headlines, subheads and articles in the Tarantian and Vendigroth Times | EB Garamond Regular | 15 |
| `telegram` — message on a telegraph form | IM FELL English Regular | 15 |
| `inventory.title` / `inventory.body` / `inventory.meta` — item name / attributes / weight, charges, speed, condition and encumbrance | IM FELL English Regular | 15 / 13 / 12 |
| `inventory` — gold, ammunition, attack, defense and barter counters | IM FELL English Regular | 13 |
| `character.heading` / `character.body` / `character.stats` — creation and sheet headings / names, selectors and descriptions / statistics | IM FELL English Regular | 16 / 14 / 13 |
| `dialogue.speech` / `dialogue.responses` — speaker / choices | IM FELL English Regular | 15 / 15 |
| `journal` — entries and quest descriptions | EB Garamond | 19 px/em |
| `hud` — HUD labels, quick-slot quantities, atlas coordinates and Save/Load | Libre Baskerville | 13 |
| `worldmap` — discovered location names on the detailed atlas | IM FELL English Regular | 15 screen px/em at every HUD scale |
| `heading` — journal headings | IM FELL English Regular | 16 |
| `combat` — floating combat text | Theme ART | Native metrics |

Role tables can set the following fields. Changes take effect on restart.

| Key | Accepted values and behavior |
| --- | --- |
| `file` | Path to a TTF or OTF. An empty string selects the element's original theme font. Relative paths start at the declaring TOML's directory. Absolute paths and portable embedded paths work. The bundled filenames are `imfellenglish.ttf`, `librebaskerville.ttf`, `ebgaramond.ttf` and `pinyonscript.ttf`, all under `bundled:fonts/`. |
| `size` | Integer 6–64, in logical pixels per em at 100% scale. |
| `weight` | `"regular"` (400) or `"bold"` (700). A variable face uses its supported weight range. A static face keeps its own outlines. IM FELL English ships with one regular face, so its headings use size for emphasis. |
| `bold_file` | Optional path selected only for bold. Supply a real bold face. Changing the primary file clears a previously inherited companion. An unreadable companion falls back to the primary file. No synthetic stroke or automatic family substitution is applied. |
| `color` | An RGBA byte array, `"#RRGGBB"` or `"#RRGGBBAA"`. Defaults to the element's theme color. Selection, advancement and combat state colors retain priority. |
| `outline_color` / `outline_width` | OpenType stroke color (same formats as `color`) and radius of 0–4 pixels at 100%. The world map defaults to black and 1. Set the width to 0 for plain text. |
| `line_gap` | Integer 0–32, in extra logical pixels between lines in addition to the selected face's line pitch. Defaults to the element's existing gap. |

Within each file a child inherits its parent's settings, then supplies its own
fields. Personal settings apply after package settings, so a personal family
size overrides all package child sizes unless the personal child supplies a
size. Existing `file` and `size` configurations remain valid. The older
`[roles.responses]` applies before `[roles.dialogue.responses]`. Older personal
`hud` and `heading` settings provide defaults for character body/stats and
headings respectively, before personal character settings apply.

```toml
[roles.book]
file = "bundled:fonts/imfellenglish.ttf"

[roles.book.title]
size = 17
weight = "regular"

[roles.book.body]
size = 15
line_gap = 2

[roles.handwritten]
file = "bundled:fonts/pinyonscript.ttf"
size = 18
weight = "regular"

[roles.newspaper]
file = "bundled:fonts/ebgaramond.ttf"
size = 15

[roles.telegram]
file = "bundled:fonts/imfellenglish.ttf"
size = 15

[roles.worldmap]
file = "bundled:fonts/imfellenglish.ttf"
size = 15
weight = "regular"
color = "#FFFFFF"
outline_color = "#000000"
outline_width = 1
```

Changing `worldmap.size` changes the names independently of HUD scale and atlas
zoom. The labels follow the authored marker offsets as the map moves. Original
Classic uses the installed NewTimes16 ART and its original shadow.

Use `preset = "original-classic"` to return to the bitmap renderer.
A missing or unreadable font falls back to that component's theme font and
prints its path at startup. An unavailable character uses the selected
face's replacement character, question mark, or missing-glyph shape.

The package defaults live in [ui/classic/typography.toml](../ui/classic/typography.toml).
Checkout builds read the package from the checkout. For a standalone install,
place the Classic package under `ui/classic/` beside the executable or use
the embedded defaults. Theme authors can set `typography` on their manifest
and assign a `role` to a font profile, HUD text element, written document
style or combat caption style. A text element's explicit role takes precedence
over its font profile. The pause package selects its Save/Load role with
`slot_role`. The shipped package shares the HUD role. Inscriptions in panel
artwork, newspaper illustrations and telegram furniture use
their authored interface resources. Main-menu lettering uses its existing
Morph ART.

Outline sizes accept 6–64 logical pixels per em. The actual line pitch
comes from the face. Fixed single-line fields fit the font to their height.
Numeric counters also fit the complete shaped value to the available width.
For example, the Classic inventory reserves 58×20 logical pixels each for
gold, arrows, bullets, charges and fuel. Shorter values return to the
configured size. Creation headings fit their actual glyph ink. Long selectors
and statistics shrink to their field width. Descriptions wrap and step down
in size until the lines fit the fixed rectangle. At the one-pixel minimum,
excess ink is clipped. Save/Load uses its original row pitch. Its name field
and the character name editor scroll the visible suffix to keep the cursor in view.
Dialogue grows or scrolls, and books, notes and journal entries repaginate
within their existing areas. HUD glyph masks use the effective HUD scale.
If configured with an outline face, world-space combat captions use world zoom.

Classic books encode alignment, font numbers and hard breaks. Within centered
text the opening line of the opening entry, standalone captions and uppercase
headings use the title role. Centered verse and bylines otherwise use the body
role. The package's `[written.book].illustration_fonts` lists interface font
numbers whose glyphs are pictures. Illustrated plates retain the original ART.

#### Written documents

The original item supplies a written subtype and a starting MES entry. A Use
script can select another entry. The viewer styles the resulting request after
the game resolves it. Books use `gamebook.mes`, notes use `gamenote.mes`,
newspapers use `gamenewspaper.mes` and telegrams use `gametelegram.mes`.
The Vendigroth newspaper prototype selects its own masthead and paper.
Telegrams (subtype 3) keep their printed service boxes, disclaimer and authored
`STOP` separators. Images and plaques use their existing layouts, and found
schematics go through the learning interaction.
[CE written item, subtype and message handling](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/ui/written_ui.c#L441)

The installed book resource calls interface font 497 “Script.” The Classic
theme maps that paragraph font to `handwritten`, including in mixed journals
with printed captions and illustrated plates. Notes all use Pepper20 in CE.
Their resource has no entry-level handwriting flag. The theme lists personal
messages, jottings and clues by start number under `[written.note].entry_roles`.
The bank payment order (1170), formal invitations and unknown notes inherit
`book.body`. A translated note with the same resource number retains its role.
A conversion that reuses the number for different content can change the
theme mapping. In a written style, `font_roles` matches the authored paragraph
font first, then `entry_roles` matches the starting entry. Illustration fonts
always keep their ART. Printed books retain their title and body roles.
[Classic document styles](../ui/classic/theme.toml)

Books and handwritten notes use the existing page arrows when the text
continues. A note’s trailing MES newline creates no empty continuation sheet.
The rows reserve ink above the ascender and below the descender.
A telegram or newspaper keeps its fixed form and columns. When the main text
overflows, the viewer reduces the outline size in whole logical pixels until
the complete message or authored newspaper stories fit. The headline fits its
own rectangle independently of the columns. Newspaper filler occupies the
space that remains. An impossible fit reports the resource and entry. The next
document starts at the configured size.

#### Native comparison

Launch `target/release/arcanum-rs`. For the developer examples, open F10 on a
disposable game, enter the grant command, then read the item in the backpack.
The ordinary Use path also accepts `useitem ITEM_ID` with the returned instance ID.

| Category | Installed example and reproduction |
| --- | --- |
| Handwritten correspondence | Read Joachim’s note on the floor of the Shrouded Hills inn (1080). A direct alternative is `player additem 14086`, the note **to** M’in Gorad (1030). Her note **to Loghaire** in the supplied vanilla screenshot is entry 1180. |
| Telegram | `player additem 14091` grants Professor Eakins’s telegram (1050). Benjamin Bates’s message to P. Schuyler & Sons in the supplied screenshot is telegram 1030. |
| Printed scholarly book | `player additem 15208` grants the Chemistry technical manual (1530). Check its opening spread and the next/back arrows. |
| Newspaper | In a fresh game, use `coc 5000 79132 105619` in Dernholm, then `pickup 2:72456153a5542e4b9fb0e4cf1675f35f` and read the paper from the backpack. This placed Tarantian carries the Caladon war headline (1090). The two supplied newspaper screenshots correspond to Franklin Payne (5150) and Professor Hunley in the Vendigroth Times (1300). |
| Mixed manuscript | Read Gilbert Bates’s journal (book 1010) from the locked chest in his upstairs bedroom in Tarant. Its dated entries use Script, the Black Mountain Mines caption uses book type, and the plate uses font 744. [Journal location](https://arcanum.fandom.com/wiki/The_Journal_of_Gilbert_Bates) |

Compare paper edges, masthead and form labels at 1280×720 and 1920×1080.
Check the salutation and signature on both pages of a long note, read through
the last `STOP` on a telegram, then close with the lens or Escape. For a font
experiment, change just `[roles.telegram].size` in the personal file and
restart. Original Classic uses the installed bitmap fonts across every role.

#### Font notices

Pinyon Script Regular is the unmodified OpenType font from upstream revision
`91d502f9b3a98c210c54916c356caa534cdc4d70`. Its SIL Open Font License 1.1
permits bundling and embedding with the copyright and license notices.
[Upstream TTF](https://github.com/googlefonts/Pinyon/blob/91d502f9b3a98c210c54916c356caa534cdc4d70/fonts/ttf/PinyonScript-Regular.ttf) ·
[Bundled copyright and license](../ui/classic/fonts/pinyonscript-OFL.txt)

The three M111 font files come from Google Fonts revision
`ea38d571f5afd617cab890d5e86377c75ced3e99`. Each ships under the SIL Open
Font License 1.1. Preserve the accompanying copyright and license notices
when distributing the fonts or a binary containing them.
[IM FELL English license](../ui/classic/fonts/imfellenglish-OFL.txt) ·
[Libre Baskerville license](../ui/classic/fonts/librebaskerville-OFL.txt) ·
[EB Garamond license](../ui/classic/fonts/ebgaramond-OFL.txt) ·
[Upstream files](https://github.com/google/fonts/tree/ea38d571f5afd617cab890d5e86377c75ced3e99/ofl)

## Package format

A package directory contains `theme.toml` and any optional ART resources.
The manifest uses UTF-8 TOML. These keys form the public declarative
interface.

| Section | Keys |
| --- | --- |
| Package | `name` is required. `author` is optional. `scale` is the initial UI percentage, from 50 to 300, and defaults to 100. `--ui-scale` overrides it. |
| `[fonts.<profile>]` | Up to 32 profiles. Each names a `source` and an RGBA `color`. Omit `size` for native ART metrics, or specify 5–64 base pixels. `bold` adds a one-pixel stroke. `line_gap` adds pixels between lines. `fallback` optionally names another profile's glyph source. `blend` accepts `source-alpha` (default), `palette-tint` or `black-key`. |
| `[[hud]]` layout | `id` must be unique. `size = [width, height]` is required. `offset = [x, y]` defaults to zero. `parent` can name a preceding component. `anchor` is `top-left` (default), `top`, `top-right`, `left`, `center`, `right`, `bottom-left`, `bottom` or `bottom-right`. |
| `[[hud]]` appearance | `fill` and `hover_fill` are RGBA byte arrays. `image` is an ART reference with an optional zero-based `frame`. Use `source_rect = [x, y, width, height]` to crop within that frame before scaling. A label uses `text`, a named `font`, optional `align` of `left`, `center` or `right`, and optional `wrap = true`. |
| `[[hud]]` behavior | `action` can be `pause`, `toggle-run` or `reset-zoom`. `capture = true` reserves the component bounds for UI clicks and scrolling. An action reserves its own bounds. `disabled = true` makes an action inactive. `hidden = true` removes the component and its children from layout, drawing and input. |

Declaration order is back to front. The matching points on the component
and parent define the anchor. The viewport serves as the parent of roots.
Children are clipped to their parent's visible area. An action takes
precedence over controls behind it. Passive labels and art pass pointer
input through unless configured to capture it. The same rectangle is used
for scissoring and for pointer hits. Provide `hover_fill` if the action
should show hover, keyboard focus or active-run feedback.

Vulkan scales native-size component artwork and bitmap labels with their
original palette coverage. A change in the effective HUD scale rebuilds
outline text at its destination pixel size. The top HUD, active
panel and bottom HUD share an effective scale in physical window pixels.
The viewport fits the full layout even while the panel is closed, preserving the requested percentage.
Camera zoom is independent.

### Assets and fonts

- `vfs:art/interface/...` reads the winning asset in the installed game
  VFS, following engine archive/loose-file precedence and selected
  `--mods` overrides.
- `file:art/...` resolves within the selected theme directory, using the
  bounded loose-file VFS. Files in a theme do not implicitly replace VFS
  resources. No packages are merged, and the active package owns the HUD
  layout in its entirety.
- `bitmap` uses a distributable engine 5×7 alphabet. Its current glyph
  set is A–Z, 0–9, space and the punctuation `.:-/?`, with lowercase
  folded to uppercase.
- ART fonts index frames by Windows-1252 byte minus 31. TIG selects frame zero for a byte beyond the face. A tab uses the final frame's advance plus 20 and draws no pixels. Characters outside the code page use the face's question mark. The bitmap carries its own vertical alignment. `hot_x` advances the pen and `hot_y` locates decorations such as the logbook strike. There is no pair-kerning table in this path.
- The space frame sets line pitch. Single-line measurement ends at the final glyph's right edge. A cached label also retains earlier overhanging ink. Word wrapping uses advances and accepts spaces, hyphens and explicit newlines. Oversize words can continue on the next line. TIG centers a wrapped line by its advance.
- With `source-alpha`, palette red supplies coverage. With `palette-tint`, each non-key texel supplies opaque RGB multiplied by the font tint. `black-key` draws a source-alpha face and its shadow on black, then copies the nonblack result. A configured `text_shadow` draws the tinted palette one source pixel down and right. Palette index zero stays transparent. The shared Vulkan compositor uses nearest texel sampling for scaled UI, including clipped text. Explicit reductions of source-alpha glyphs average coverage.

Unknown fields, invalid parents, bounds and missing referenced assets
produce startup errors. If a font has an explicit fallback, a failed glyph
lookup tries that source once. No unrelated art is selected automatically.
The example uses only procedural colors and a bitmap profile. Change its
`toolbar` anchor and `fonts.controls.size` in a copy of the package, then
launch with the existing executable and `--ui path/to/copy`.

## Inventory and containers

Click the Classic bag button or press **I** to open or close the inventory.
Click an accessible original container in the world to approach and open its
loot panel. The mouse wheel and arrow buttons scroll the container grid.
Point to an item to see its footprint and name in the HUD. Drag items within
or between the grids, or right-click an item in the loot panel to transfer
it to the opposite grid's first available space. **Take All** moves items
that fit in the backpack. **Arrange** packs open grids by footprint,
alternating between rows and columns.

Drag a backpack item to the Drop box to place it at the player's feet.
Click a ground item to approach and pick it up. **Escape** cancels the
active drag or quantity entry, then closes the panel on a second press.
Drag a backpack item onto a compatible equipment slot to wear it. Drag
equipped gear back onto a free backpack cell or right-click it to remove it.
Replacement requires room in the backpack for the displaced item.

Dragging a multi-unit stack between owners or to Drop prompts for a quantity.
Type the amount and press **Enter**. Right-click in the loot panel to move
the entire stack. Hover over a stack to view its quantity.
Drop a carried consumable on the Use hand to select a recipient. Hold
**Shift** when dropping to use it on yourself. This also applies to Wine,
Poison and Cure Poison.

A package can opt in with a center-anchored root using
`inventory_panel = true`, zero offset, and `capture = true`. The root is
centered in the space between top and bottom HUD roots. Use
`inventory_views` with any combination of `"inventory"`, `"container"` and `"trade"` to select the modes
where a component is placed. Add `action = "toggle-inventory"` to a HUD button.

- In trade view, `container-grid` displays the merchant’s stock. The `merchant-name`, `merchant-gold` and `merchant-offer` text bindings display the counterparty and the current offer. `merchant-portrait` draws the original race or creature icon. Classic uses `barter.art` and `lns_bart.art` with seven visible stock rows.
- Use `binding = "backpack"` or `"container-grid"` with `cell` in theme
  pixels. The width must match the runtime's ten columns. Grid height
  determines visible rows. `hover_fill` supplies the item footprint tint.
  Set `valid_drop_fill` and `invalid_drop_fill` to customize placement feedback.
- Use `inventory-arrange` and `inventory-take-all` actions for Arrange and
  Take All. Use `binding = "inventory-drop"` for the Drop target.
- Use `binding = "inventory-lens"` below the inset border ART. This
  component receives the live scene from the shared Vulkan compositor.
- Use `binding = "inventory-hover"` with a font for item names and
  optional component `hover_message` values. This bottom HUD label also
  displays hovered atlas location descriptions while the map is open. Classic sets
  `center_map_descriptions = true` on this label to center each line and the
  full description inside the `feedback-panel` bounds. Place the message label
  alongside that panel because its children appear only during control help.
  A theme without that panel uses the label's own bounds. Other messages use
  the label's usual alignment.
- Place `inventory-scroll-up` and `inventory-scroll-down` actions next to a
  `container-thumb` binding covering the track. Bind the thumb's ART and
  top cap height with `image` and `thumb_height`. Optional `thumb_middle`
  and `thumb_bottom` add the other two ART pieces.

Classic follows CE's `src/ui/inven_ui.c`. Interface MES entries 221, 223
and 234 supply the backpack, paper-doll, and loot backgrounds. The backpack
starts at (368, 8), and the loot grid starts at (8, 136) with eight visible
rows. Both use 32-pixel cells. Entries 232 and 233 supply the lens borders.
CE’s `intgame.c` samples a 178×178 world area into the 89×89 lens. The nine equipment regions use the original cover ART. Item icons and
footprints come from the same original inventory ART IDs and authoritative
slots used by runtime inventory.

## Original interface evidence and architecture

CE resolves interface names through `art/interface/interface.mes`.
`src/ui/intgame.c` uses entries 185 and 184 for the 800×41 top and
800×159 bottom panels and anchors them in the center when there is extra
horizontal space. In the tested installation these entries resolve to
`IntTop.ART` from `Arcanum1.dat` and `IntBotom.ART` from
`ArcanumZHighResBorders.dat` with CE precedence. The Classic manifest uses
the same panel resources and proportions. The manifest places the primary
buttons at x = 4, 41, 78 and 115 with y = 2 in the top panel. In
`intgame_button_create_ex`, CE converts the authored position to
panel-local coordinates. TIG `button.c` then draws frame 0 at that
top-left with its actual 34×34 bounds. The world-sprite hotspot (17,33)
is not a displacement in this UI draw path. Secondary controls, fate
and rest backgrounds, and the hotkey strip switch use their own
native bounds and original positions.

CE `hotkey_ui.c` uses x = 198, 237, 276, 315, 354, 418, 456, 495, 534
and 573 for the slots. `intgame_hotkey_refresh` draws the 32×32
`HKSlt1.ART` background at local y = 4 for every unassigned slot.
The Classic package binds those rectangles to `{ hotkey = 0 }` through
`{ hotkey = 9 }`. The slot font draws the available quantity. Item
icons use inventory ART up to 32×32 and CE's compact interface icon for
larger items. Right-drag a learned spell or skill from its panel, or
drag a backpack item onto the bank. Right-drag between slots to swap
them, or off the bank to clear one. Left-click or press the corresponding
digit to activate. Shift requests self-use for items that accept it.
The message window uses `DialogueWindow.ART` at (196,51) in the
bottom panel. CE's bar draw reads `clrvial.art` for the empty region
and crops its upper-left 28×88 pixels. Classic shows that neutral
glass with no health or fatigue value assigned.
The installed `redvial.art`, `bluvial.art`, and `yelovial.art` supply
state-dependent fills or poison coloration. The Classic HUD draws its
numeric counters with `Cloister18Font.ART` (entry 171).

The installed `art/interface/interface.mes` and the CE call sites identify the following Classic roles. Heights refer to native frames in the installed game.

| Interface | Face and role | CE source |
| --- | --- | --- |
| Menu and options | Morph30 (327, 33 px) navigation, Morph15 (27, 19 px) option headings, Flare12 (229, 15 px) option values | `mainmenu_ui.c`, `cyclic_ui.c` |
| Dialogue and combat | Flare12 for NPC speech, responses and floating damage. Speech and damage use palette tint. Responses use a black-keyed text surface. Flare14 (230, 16 px) is used by CE for hit-chance percentages. | `tb.c`, `tc.c`, `tf.c`, `intgame.c` |
| Inventory and bottom HUD | Morph15 object names, Flare12 details and summary lines, Cloister18 (171, 18 px) centered gold/ammunition, LatinXCN30 (486, 35 px) player attack/defense, Flare12 NPC paperdoll totals | `inven_ui.c`, `intgame.c` |
| Character sheet | Morph15 attributes, skill and spell names, Flare12 derived stats, Nick16 (301) degree names, Garmond9 (483) components, Pork12 (28) spell requirements. The optional `[sheet]` colors `next_spell_color`, `next_rank_color` and `locked_color` distinguish advancement rows. | `charedit_ui.c` |
| Logbook, atlas and documents | Morph15 logbook headings and Flare12 entries. The Classic atlas uses NewTimes16 (840, 21 px). Document paragraphs select their own face from the written MES. The Orcish Question selects Casablanca16 (37, 15 px). | `logbook_ui.c`, `written_ui.c`, installed `gamebook.mes` |

TIG's `font.c` supplies the bitmap placement, measurement and wrapping rules. Its source-alpha path in `art.c` reads palette red through `tig_color_alpha`. Original Classic retains native-size label textures across HUD scale and world zoom changes. The developer console uses Courier10 at 17 pixels in fixed-width cells.

Both Classic menus use `menu_color` for ordinary lettering, `menu_hover_color` for mouse or keyboard selection and `menu_disabled_color` for inactive entries. The original Morph relief draws `menu_shadow_color` one source pixel above and left and adds `menu_highlight_color` one source pixel below and right. These RGBA values live in the pause package and apply to both menus. The glyphs start at the configured `pause_y` and center on `pause_center`. The `pause_hit_width` controls pointer input independently of text width.

The HUD, atlas and Classic menus use the same glyph measurement and
rasterizer. Vulkan draws the prepared UI after the world pass. Theme
packages own the layout and assets. Gameplay owns settings and actions.

Classic’s map, bag, logbook and character buttons open their respective panels. Health and fatigue vials consume the player's current and maximum values. The spell button exposes learned colleges and their spells, and the schematic book reads acquired degrees. Inventory inspection and advancement feedback use the bottom HUD. The document reader, poison and fate indicators, party portraits and action-slot assignments depend on additional gameplay and presentation support.

Set `journal_panel = true` on a centered gameplay-panel root to add the quest
spread. Use `toggle-journal` on the HUD button, `journal-quests` for the selected
quest tab, `journal-reputations` for the character's reputations, `journal-blessings` for acquired blessings and curses, `journal-keys` for the carried keyring's contents, and `journal-previous` and `journal-next` for the page arrows. The HUD button can specify `notice_image` for an unacknowledged Logbook change. Opening the book restores the normal artwork. The highlighted control uses the normal, pressed and hover frame indices with a fallback to frame zero. Bind
`journal-left` and `journal-right` to the page bodies and give them equal size
and the same font. Use the corresponding `-header` and `-footer` bindings for
titles and page numbers. The optional `journal-lens` displays the player inset.
The `[journal]` table defines the `active`, `completed`, and `failed` RGBA text
colors. The body font supplies the default text color. Classic uses the
original artwork, type, and book geometry. The text columns leave clearance
for the original page-turn arrows. [Quest logbook](QUESTS.md)

The atlas is an independent package. See [Map UI](MAP_UI.md) for its
data bindings, map-specific actions and the `--map-ui` option.

Image-backed actions can use zero-based `hover_frame`, `pressed_frame`
and `selected_frame` from their existing `image`. Frame artwork takes
precedence over a configured hover fill. The Classic top panel uses
the original empty spell-slot artwork and the current game time to select
its clock strip. During map browsing, primary buttons use the same
scaled bounds and matching-release checks as the gameplay HUD. The
atlas has its own `map-canvas` and optional `navigation_center` for the
directional pad. The [map guide](MAP_UI.md#external-layout) describes both.


Bind an equipment component with `equipment_slot` set to `helmet`,
`ring1`, `ring2`, `medallion`, `weapon`, `shield`, `armor`,
`gauntlet` or `boots`. The component's image supplies the empty-slot
artwork and its rectangle supplies the icon placement and hit area.
Set `msr_tint = [64, 0, 0, 255]` on the weapon slot for Classic's
additive red tint when the equipped weapon exceeds the wearer's Strength.
A child label with `binding = "inventory-weapon-msr"` uses the weapon slot
as its layout parent and draws after the icon. Classic uses `anchor = "bottom"`
and `align = "center"` to center the text along the bottom of the slot.
The same binding elsewhere displays the warning as a regular label.
Text bindings for the existing inventory counters are `inventory-gold`,
`inventory-arrows`, `inventory-bullets`, `inventory-charges` and
`inventory-fuel`. Paper-doll summary labels support `inventory-weight`,
`inventory-burden`, `inventory-speed` and `inventory-defense`.

The starting shop and ordinary merchants share the barter quantity selector.
Bind its parent to `quantity-panel` and its children to `quantity-item`
and `quantity-amount` for the ammunition icon and selected count.
Buttons use `action = { quantity = "plus" }` with `plus`, `minus`, `all`,
`confirm` or `cancel`. The `merchant-offer` label shows the available units,
unit price and selected total. Digits, Backspace, Enter and Escape also work
with the existing `inventory-hover` prompt.

## Pause packages

The default package is `ui/classic-pause/theme.toml`. To replace it, set
`ui.pause` in `config.toml` to a package directory or manifest path. The
manifest defines the authored canvas, ART resources, fonts, original string
table, control placement and clipping rectangles. ART sources use the same
`vfs:` and package-relative `file:` prefixes as HUD assets. The menu uses
the shared requested UI scale and fits inside the physical viewport, with
identical coordinates for input and Vulkan composition. Gameplay and slot
operations are independent of the package. `font` and `menu_font` take
native glyph metrics by default. Set `font_size` or `menu_font_size` to
specify a different base height. Save-list row height is at least the
font's line height, and only complete rows participate in slot selection.
The save preview wraps the full slot name, and the editor keeps the end of
the name visible in the list.

The pause package's optional `[options]` table supplies the Options
background, lens, cyclic controls, arrow and gauge ART, colors and
positions. Classic uses Morph30 (33 pixels) for navigation, Morph15
(19 pixels) for headings, and Flare12 for values. Use `heading_font`,
`value_font`, `heading_font_size`, and `value_font_size` to customize those
roles. Coordinates are in the background ART's canvas. Older
pause packages use the bundled Classic Options layout. Control actions use
the active gameplay settings and the shared pause-menu scale.

The HUD package's optional `[combat_text]` table supplies `font` (an ART font
resource) and `messages` (a VFS MES path). Classic uses Flare12 at native
size and `mes/combat.mes`. Captions follow the world camera and zoom. The
Options → Video switch persists as `display.floating_combat_text`.

NPC dialogue uses HUD bindings for the speaker bubble, response rows, and
contextual information. See [NPC dialogue](DIALOGUE.md#theme-and-diagnostics).

On NPC examination, `object-portrait` draws the portrait or creature icon.
`npc-name` displays the name. `npc-detail` and `npc-level` share a row in
Classic with left and right alignment. The detail uses the installed reaction,
alignment or prowling text. A corpse uses `npc-dead`. `npc-combat-hint`
shows attack information in the portrait area. Read `npc_name`, `npc_detail`,
`npc_level` and `npc_dead` under `ui.hud` in `rpc pos`.


The Classic Spells and Skills buttons share the lower message window. Only one can be latched at a time. Moving the pointer into the world uncovers the message window. Returning to the lower HUD's `selector-area` reveals the latched selector. The Spells face contains the circular college slots and the selected college's learned spells. The Skills face contains the four active skill controls. Their captions use the `spell-caption` and `skill-caption` bindings.

Controls with a `help_entry` read their labels from the package's `help_messages` MES file. Classic uses the original red feedback icon and text inside `feedback-panel` when the pointer rests on a control. The clock uses the original time and date labels. Button frames, feedback geometry, icon and fonts belong to the theme.

### Classic message window

The optional `[messages]` table addresses interface numbers through the winning
`art/interface/interface.mes`. Artwork is decoded at package load. Each message
reuses the existing `feedback-panel` and `feedback-icon` bindings. Packages
without this table keep the text bindings. The 544-element limit counts authored
components before the fixed Fate, combat and scheme rows expand. A message package gets another
256 Ki logical pixels for alternate labels above the usual 4 Mi pixel budget.

* M165 adds optional `ratings` (Attack, Defense) and `rating_cell`. The latter
  expands into six cells in two columns. An element's `rating` identifies the
  owner and rating for both image and numeric hit regions. Inventory drag,
  quantity and script messages still take priority. `CombatRatings` is a
  snapshot of the inspected combatant, including unarmed attacks.
  CE `inven_ui.c` uses ART 676/677 for the controls. Both profiles preserve
  ART 486 (LatinXCN30) for the inward-facing player numbers via
  `preserve_art_font`. At native size the two 23×35 fields start at panel
  coordinates (80,358) and (261,358). The actual sword icon is 675 and
  the shield is 674 despite the swapped interface filenames. The message
  heading and rows use `intgame.mes` 57–70. The three supplied vanilla views
  are local references only.
* Only `health-value` and `fatigue-value` use the Classic `counter` settings.
  CE `intgame_number_boxes` gives (15,578,29,12) and (755,578,27,12).
  Relative to the bottom HUD at y=441 the offset stays **137**. Each
  component fills its own 13 rows with opaque black on every update.
  `intgame_draw_counter` centers the measured line in the first 12 rows.
  The original Cloister18 face includes one pixel of shadow in TIG's
  measurement. The foreground starts at y=579 for the reference 165/133.
  `outline_height` preserves the previous 15-pixel Readable Classic font
  fit. The brass frame, vial fills and other text layout are independent.
* `poison-fill` replaces health ART 18 with 17 (`yelovial.art`) at the
  current HP fraction. `poison-value` uses the minimum three-digit format
  and Cloister18 over CE's (15,500,29,12) counter, with room for shadow
  and four digits. Zero removes both. The party portrait changes to ART
  616 above 20, while the examined NPC gauge uses any positive dose.
  `poison` selects ART 439. `poison_color` supplies the red Flare12 detail
  for message 13, with the installed Poison label (62) as the RS heading.
  CE accepts a caller-supplied heading. The receipt and sound 3006 follow
  newly absorbed points. Reloading a poisoned save restores the vial alone.
* `script_icons` maps PRINT_LINE categories 4–6 to ART 442–444. A newline
  separates `message-title` from `message-detail`. Single strings use
  `message-text`. If the body overflows, Classic retries in the corresponding
  `message-wide-*` fields with the icon hidden. Ordinary item examination keeps
  its own portrait and metadata. Control help retains `feedback-text`.
* `curse` and `blessing` select 440 and 441. The award table supplies its
  grant notice (1000) and description (10 × ID + 2). The journal title stays
  in the journal. Both fields share the script title and detail typography.
  CE `sub_552770` gives the grant three seconds of priority over hover details.
  A new explicit message can replace it sooner.
* `colleges` maps the sixteen colleges in order to 446–461. Learned spells use
  the name and description in `mes/spell.mes`, the study requirement and the
  cost parameters in `rules/spelllist.mes`. The requirement and cost share
  one row. CE shows preflight fatigue with dwarf doubling, integer halving
  for mastery, and a doubled upkeep interval for mastery. Temporary WP and
  aptitude do not change these fields. Actual charging still accounts for
  the target, Begin rounding and available mana. Scroll and item slots keep
  their own labels. The selector keeps its original caption and buttons.
  The maintainer accepted two RS enhancements in M164. The floating
  preview lifts `message-background` and the panel by `selector_lift` (158
  logical pixels) above the open selector, with no extra input region.
  Selecting a learned spell retains its details in the ordinary bottom
  window during targeting, where vanilla showed an empty window. Hovering
  a target takes priority. Cancellation, resolution and errors replace the
  normal typed targeting prompt.
* `target` selects ART 582 at (207,57) in the bottom HUD. CE `sub_554830`
  uses a centered 64-pixel column at x=215. With no flags, `npc-combat-hint`
  shows `intgame.mes` 20 (“To Hit:”) at y=85 and `npc-chance` at y=103.
  Both typography profiles retain white Flare12 and Flare14 respectively.
  With penalties, only `npc-penalty-chance` appears at y=66. Up to six
  icons occupy `penalty_slots` in row order. CE checks 586 strength,
  588 range, 587 perception, 583 cover, 585 light, 584 injury, 845
  blocked and 846 magick/tech. RS has no distinct partial cover signal.
  The [combat query](CONTENT_FORMATS.md#displayed-attack-effectiveness)
  supplies the number and flags afresh when the target changes.

#### Character sheet

The `name` sheet value reads the displayed character's statistics, including
follower inspection. Classic uses yellow Morph15 beside the portrait. The
passive rectangles in `sheet.help_areas` are `[message, x, y, width, height]`
in panel units. The three row arrays use `[x, y, width, height]`. They
supplement visible fields and controls without adding clickable regions.
The existing TIG idle delay applies to hover. A failed investment keeps its
message until another field is inspected.

* `charedit.mes` entries 100–139 supply the original personal, progression,
  attribute, derived, resistance, category, group and current degree hints.
  The original control dispatch is in CE `charedit_ui.c`. Level, points and
  experience help follow the actual fields. General feedback uses ART 444.
* `skill_icons` maps Combat, Thieving, Social and Technological skills to
  ART 799–802. The supplied vanilla images establish this distinction where
  CE uses generic feedback. `skill.mes` entries 0–15 and 20–35 provide the
  headings and descriptions with governing attributes. `skill-minimum`
  uses the red Flare12 label from `intgame.mes` 28–35. The next investment
  requires 6, 9, 12, 15 or 18 in the governing attribute. Training, spare
  points and already meeting the threshold do not suppress it. Five
  investments remove the line.
* `tech.mes` supplies discipline titles at 0–7, degree names at 8–15,
  discipline help at 16–23 and descriptions at `24 + 8 × discipline + degree`.
  The seven investable degrees use indices 1–7. The right-aligned
  `degree-minimum` reads the existing Intelligence requirement and
  `intgame.mes` 17.
* College buttons use `spell.mes` 500 and 8000 plus the college index
  (9000 for mastery). All five rows share the spell presentation, including
  locked and unlearned spells. The list retains the extra RS prerequisites.

#### Save and Load

The pause theme's optional `information` table positions the portrait,
level, save and character names and four successively narrower story lines.
The left date and time fields end at x = 448. The toggle is at (499, 82)
on the full canvas. CE's preview and portrait coordinates are relative to
the centre panel starting at y = 41. The selected thumbnail stays behind the
information, with black for an absent image. The original cover frames both
views. Story lines are measured with the active slot font.

The menu bottom bar reuses the Classic message assets and offsets. Save
and load operations display ART 442 for three seconds. `mainmenu.mes` 5000
and 5002 confirm load and save respectively. Entries 5001 and 5003 describe
corruption only. File access, unsupported versions and gameplay restrictions
retain their own diagnostics. The save writer reports ordinary failures
without inferring corruption.

The `weapon-counter` binding displays six digits beneath Combat Toggle. An element's `resource_icon` selects its artwork for `arrows`, `bullets`, `charges`, `fuel`, `mana` or `gold`. The equipped weapon selects the ammunition type, even at zero. A weapon without ammunition displays a positive personal mana store, then gold when the store is empty. Item-spell uses have a separate field. The HUD reads the same carried quantities, equipment and recharge state as inventory and combat.

To reproduce the HUD comparison frames, set `ARCANUM_GAME_DIR` to an installed game and `ARCANUM_TYPOGRAPHY_CAPTURES` to an existing output directory. Run `cargo test --locked --features windowed --bin arcanum-rs installed_classic_control_feedback -- --ignored --test-threads=1`. The captured states cover Original Classic at 800×600 and Readable Classic at 1280×720.

The `inventory-use` binding submits a carried item to the shared targeting system. The `fatigue-fill` and `fatigue-value` bindings display current fatigue as it changes through casting and recovery.

### Character sheet and learned schematics

Classic uses the inspected character's signed external adjustments for
the eight primary attributes. The optional `[sheet]` colors
`positive_color` and `negative_color` apply to a net gain and loss.
A zero sum restores the label's normal color. CE
`charedit_refresh_secondary_stats` uses white for derived values and
resistances. See [poison and attribute effects](CONTENT_FORMATS.md#poison-and-attribute-effects)
for the poison penalty and its interaction with equipment.

Classic declares the sheet and book through the same HUD theme as the other panels. Use `sheet_panel` for a modal root and `sheet_page` for skills, technology, magick or schematics. `sheet_value`, `sheet_image`, `skill_gauge` and `aptitude_travel` bind components to the active character. The `[sheet]` table maps college and discipline icon IDs through the installed interface table. Sheet actions buy or refund an investment in the current group, select a page or discipline, navigate a learned recipe, or combine components. The spell menu uses `spell-college` actions and zero-based `spell_slot` components. See the Classic package for complete TOML declarations. All measurements use the parent’s reference-scale coordinate system.

### Combat controls

Classic reads the combat-mode choices from `mes/optionscombatmode.mes` through the VFS. IDs 0, 1 and 2 label real-time, ordinary turn-based and fast turn-based combat.

HUD buttons can bind `action = "toggle-combat"` and `action = "end-turn"`. A component with `turn_panel = true` is visible from entry into either turn-based combat stance when the spellbook and other panels are closed. Before initiative starts, it shows the player's opening AP. During an encounter, it shows the player's remaining AP, or zero during another actor's turn. A child image can specify `ap_offsets`, a list of horizontal pixel offsets. It draws one image per available player AP, up to the number of offsets. A label with `binding = "action-points-value"` shows the full count and indicates when the player is waiting for their turn. End Turn accepts input during the player's turn. Classic supplies the original 20 lamps, AP bar and pressed end-turn frame in `ui/classic/theme.toml`. Layout, drawing and hit testing use the shared HUD scale.


For spell targeting, `spell_cursor` at the top of the HUD package names a cursor ART resource. Its frame rate, dimensions and hotspot drive the native pointer. Classic resolves `art/interface/spellcur.art` through the VFS. The optional bindings `npc-health`, `npc-poison` and `npc-fatigue` clip the corresponding full bar to the actor’s current percentage. Pair each bar with its `-empty` binding. `npc-hp-text` and `npc-ft-text` show the numeric values for allies and percentages for independent actors. Colors and layout come from the package fonts and components.

### Recovery controls and clock

The top HUD can open the rest selector with `action = "toggle-rest"`. The component with `rest_panel = true` supplies its bounds and background. Child controls use `action = { rest = N }` and text components use `rest_label = N`. Indices 0–7 select one, two, four, eight or 24 hours, morning, evening or full health. Waiting uses the first seven choices. The root `rest_messages` path selects the installed message file containing both sets of labels. The Classic package uses `mes/sleepui.mes`, `sleep_base.art` and `fatebut.art`. The shared layout controls scale, drawing and pointer input for the selector.

The dimensions of the `game-clock` component define the visible strip aperture. Its `image` and eight `clock_phases` provide the original artwork. A child component supplies the stationary pointer. The clock uses elapsed game seconds for the strip position and lunar phase.

## Party portraits and orders

Set `party_messages` to the installed follower order MES. A component with `party_slot = N` and `action = { party-slot = N }` selects the actor in that visible slot. Its children can use `party_portrait = true` or `party_gauge` for the actor's current health and fatigue. The original Classic layout has six slots. The `party-hide`, `party-show`, `party-previous` and `party-next` actions navigate the visible portraits. A `party_menu = true` component anchors the orders beside the selected portrait. Its child rows use matching `party_label` and `party-command` indices from 0 (Walk) to 7 (Character Sheet). See the Classic package for component geometry and the original ART references.
