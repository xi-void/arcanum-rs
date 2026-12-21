# Local and world maps

```sh
cargo run --locked --release --features windowed -- \
  play "$HOME/Work/arcanum-ce-test" --discover-all
```

- **M** or either Classic map icon opens and closes the map. Click the
  circular player view or press **Escape** to close. RS reserves CE's **W**
  for navigation. During ordinary browsing, switch directly with Character
  (**C**), Logbook (**L**) and Inventory (**I**). The same controls switch
  back. Fate (**F**) opens over the map, the clock shows date and time,
  and the hourglass (**Shift+S**) requests ordinary rest. A destination
  picker or moving journey owns input until selection, arrival or cancellation.
- The original magnifying-glass button opens the local map when the
  current sector has one. Otherwise it opens the detailed world map.
  The original whole-map button opens the continent overview. **Z**
  switches between the overview and the local/detail view. **Shift+Z**
  opens the detailed world map directly.
- Drag, hold **WASD**, or hold the arrow keys to pan the local or detailed
  world map. Keyboard pan uses the configured camera keyboard speed in screen
  pixels per second. It works with camera follow enabled. The overview stays fixed.
  Use the wheel to change atlas zoom. Scrolling in from the overview
  enters the detailed sheet. Hold the rim of the bottom pad for eight-way
  scrolling. Release its center without scrolling or press **Home** to
  recenter. Use **Tab**, **Enter** and **Space** to
  operate map buttons with the keyboard.
- Hover over a known location to read its authored description in the bottom
  HUD. In the detailed
  world map, click terrain or discovered locations to add waypoints in order.
  Click an existing waypoint and then another position to move it. Right-click
  a waypoint to remove it, or right-click elsewhere to remove the selected
  or final waypoint. On the continent overview, click an area to center the
  detailed map there.
- Click the green travel button on the lower right to start the route. Use
  the same button, right-click, **M** or **Escape** to cancel a journey.
  Closing the atlas restores on-foot controls.
- **[** and **]** adjust UI scale independently of gameplay zoom. Map
  input stays modal. The viewer samples the player's scene for the
  circular inset when opening the map and suspends gameplay deadlines
  while the atlas is open. The frozen gameplay scene remains visible
  behind the map at the current camera zoom.

The Classic frame is loaded through the same public component loader as
a third-party package. The inset uses the current world draw list at twice its authored display
dimensions. The Vulkan compositor writes it to a resident texture, and the
theme draws `PCWinCvr.ART` over it. The same lighting and shadow settings apply. Gameplay is frozen in this alpha
map view. CE may continue rendering and updating the gameplay inset.

## Local walking

Click up to six points on the town or dungeon canvas. The red dots are
the clicked points. The blue dashed line ends at the selected point.
Click a dot to select it and right-click to remove the selection or the
last point. A drag pans without plotting. A blocked or seventh click keeps
the existing route. Leaving local view or closing the map discards the
preview. Re-clicking the already active Map View preserves it.

The green lower-right button checks the whole route again and closes the
map on success. Each leg runs through ordinary player orders with the
current run preference, door approaches, party following and tile events.
The next leg requires actual arrival. A new move replaces the order.
Combat, a discovered or triggered trap, or an impassable step can stop
the route. A local route never starts an overland journey or awards
sector travel time.

* CE `townmap_coords_to_loc` removes the TMI scale and half-dimensions,
  then uses the projected tile origin from `location_xy` and the integer
  half-X calculation from `location_at`. Rounding a player marker back to
  a tile as though its pixel were a diamond center gives different results.
* `sub_5643E0`, `sub_564780` and `sub_564840` define append, newest-first
  picking and removal. `sub_44EB40` checks up to 200 directions per leg.
  RS shares the ordinary path search and checks the exact endpoint.
  Missing collision sectors are requested from the streaming worker
  with up to 12 extra reservations beyond the live scene. Requests do
  not move the camera, activate distant actors or reveal fog.
  Routes exceeding that budget, missing data or failed paths are rejected.
* CE queues `anim_goal_move_to_tile` then `sub_433A00`. RS keeps only
  outstanding destinations across ordinary step and door updates. The
  preview and movement queue are transient. See the [M166 native acceptance
  record and regression checkpoints](SAVEGAMES.md#m166-classic-map-navigation).

## Original data and coordinates

CE's `src/ui/wmap_ui.c`, `src/game/townmap.c`, `src/game/area.c` and
`src/game/sector.c` establish the following.

| Source | Native use |
| --- | --- |
| `art/interface/interface.mes`, entry 138 | `MapMain.ART`, 800×400. The compass is part of this frame. CE's separate compass arrow setter is a stub. |
| Interface entries 139, 198, 217 and 811–813 | Navigate, player lens cover, pad surround, magnifier, overview and travel artwork. The manifest uses frame-local positions derived from `wmap_ui_window_frame` at (0,41). |
| `mes/worldmap.mes` | Map View (501), Continent View (502), Scroll Map (510), Toggle Walking Waypoint Path (512), blocked path (610) and waypoint limit (611). |
| Interface entries 204–206 and 840 | Player cross, location and waypoint ART, and `NewTimes16Font.ART`. The theme also supplies the small continent marker colors. |
| `worldmap/worldmap.mes`, rows 20 and 50+ | Coordinate display offsets and the original atlas grid. The stock detailed sheet uses 64 indexed BMP tiles, `SmallMapChunks001.bmp` through `064.bmp`. The separate continent overview uses the authored 365×365 `Map_Zoomed.bmp` from `ZoomedName`. |
| `mes/gamearea.mes` | Area identifiers, overworld tiles, display names, descriptions, label offsets and proximity radii. |
| `rules/maplist.mes` | `START_MAP`, optional `WorldMap:` and `Area:` link fields. A linked interior uses the authored area position for its world marker. |
| `rules/townmap.mes`, base-sector prefix, and `townmap/<name>/<name>.tmi` | Sector town-map ID, waitable flag, and version-2 center, dimensions, grid and scale. Local art is archived indexed BMPs with zero-based six-digit suffixes. |

For the installed base world, continent coordinates are
`(2000 - tile_x / 64, tile_y / 64)` using integer division. CE displays the
cursor in `N W` and `N S` form using row 20 offsets. Local-map pointer
motion leaves this world readout as it was. Local player marks use
the relative isometric projection of their tile from the TMI center,
translated by half the authored unscaled dimensions and multiplied by the
TMI scale. The stock local BMPs are 64×32. Local positions and pointer
handling share the same UI-scale-aware transform as their map canvas.

CE `wmap_ui_draw_coords` uses 60×18 fields at (707,200) and (707,232).
Relative to the original frame's y=41 these become (707,159) and (707,191).
Classic uses white NewTimes16 with a black shadow and left alignment. Each
glyph layer is transparent and clipped to its field. The compositor draws
`mapmain.art` underneath on every frame, so replacing a value restores the
well without a black fill. The previous 60×21 fills covered 72 pixels of
lower trim at the fitted 120% scale. Moving outside the canvas retains the
last reading. Panning and zooming sample the same transform as picking.

CE displays all mounted bitmap tiles on waitable town maps. For nonwaitable
maps, the alpha retains each tile visited in the session and uses CE's
neighbor-corner weights to interpolate the edge tint. Missing local
fragments stay black. The alpha uses the current player tile rather than
multipart party positions and has no persistent map notes or custom pins.

### Stock data checks

| Area | ID | Overworld tile | Detailed atlas pixel |
| --- | ---: | --- | --- |
| Shrouded Hills | 1 | 90226, 84176 | 591, 1315 |
| Crash Site | 2 | 92960, 82592 | 548, 1290 |
| Qintarra | 6 | 98922, 42009 | 455, 656 |
| Tulla | 11 | 28455, 31171 | 1556, 487 |
| Tarant | 21 | 62182, 65662 | 1029, 1025 |
| Vendigroth Ruins | 22 | 19704, 37452 | 1693, 585 |

All metadata and artwork use the winning resource in the installed VFS,
including selected mod packages. The map bitmap decoder is bounded and
supports the installed uncompressed indexed Windows BMP format.

## Discovery and world travel

The new game still starts at the Crash Site at (92958, 82592). Its sector has
town-map ID 2. World travel becomes available when the player reaches an
outdoor overworld sector with no town-map association and no original
sector block. On the installed atlas, `MapKeyedTo: 1` refers to CE's
one-based map-list index. The first row, MES ID 5000, is the original
overworld and `START_MAP`. The Classic HUD switches between
`TMap_But.ART` and `WMap_But.ART` as eligibility changes. The same
rules apply when opening the atlas from the keyboard. The alpha allows
read-only world-map inspection from local views, including interiors
with a world atlas. Active combat prevents departure. Entering a random
encounter also locks the atlas for the first four seconds of play.

Verified launch points for testing are on the **overworld**. Tulla Interior
(map 5031) and the separate K’na Tha map (5067) have different coordinate
systems and are not valid overland departure maps.

```sh
# Tulla western outskirts, an eligible developer departure point
cargo run --locked --release --features windowed -- \
  play "$HOME/Work/arcanum-ce-test" --discover-all \
  --map 5000 --center 28320 31168

# K’na Tha approach, using GameArea row 58 exactly
cargo run --locked --release --features windowed -- \
  play "$HOME/Work/arcanum-ce-test" --discover-all \
  --map 5000 --center 91902 39305

# Crash Site outskirts, beyond the town-mapped sector. Travel to Shrouded Hills.
cargo run --locked --release --features windowed -- \
  play "$HOME/Work/arcanum-ce-test" --discover-all \
  --map 5000 --center 92960 82692
```

To inspect Tulla's actual exterior arrival, launch at the `GameArea` row 11
coordinates. The three positions serve different purposes. The western starting
tile is walkable and travel-eligible, the authored exterior arrival is beside
the city's walls, and map 5031 is a separate interior.

```sh
cargo run --locked --release --features windowed -- \
  play "$HOME/Work/arcanum-ce-test" --map 5000 --center 28455 31171
```

For developer exploration, add `--debug` and press **F10** to open the
[developer console](DEVELOPER_CONSOLE.md). The `tcl` command and **F6**
shortcut share the same collision toggle.

Crash Site is initially known. Overworld proximity discovery uses the
authored `GameArea` radius. Virgil's introductory dialogue
`dlg/01324virgil.dlg` contains the `mm 1` action. CE's
`DIALOG_ACTION_MM` calls `area_set_known` with area ID 1 for Shrouded Hills.
That dialogue is outside the alpha. `--map-reveal` only shows otherwise
undiscovered markers for inspection. `--discover-all` makes the original
locations known for testing while preserving every departure and routing
restriction. `--trace` reports player tiles and town-map IDs.

CE's `wmap_path_make` uses eight directions, directly approaches each
waypoint, and detours in a 16×16 sector grid around authored barriers.
The alpha follows those rules with deterministic tie-breaking. The winning
`terrain.tdf` uses a 1.2 header and length-prefixed zlib rows of 16-bit
terrain words. A `/b` on either terrain type in `terrain/terrain.mes`
blocks sectors without authored `.sec` data. `map.sbf` blocks override
both. The route supports 30 waypoints and 5,000 sector steps. Wilderness
waypoints can cross passable original terrain. A final arrival requires an authored sector or a resolved original terrain
template, followed by valid on-foot collision. Named destinations use
the exact `GameArea` tile. An unnamed waypoint uses the original sector
center. World loading follows the original terrain-template lookup for wilderness
sectors without a map-local `.sec`.

Results advance one sector per travel event (50 ms first step and 62 ms
thereafter, before presentation delays). Each traversed sector adds one
game hour, including a final step. The original source computes travel
time from the Chebyshev distance in 64-tile units. Outside the pause
menu, real elapsed time advances game time at CE's 8× rate. The original
initial hour is read from `rules/gameinit.mes`, entry 5. Arrival and
normal play use the same clock and ambient schemes, and the HUD clock
uses the original day strip and moon phase artwork. The modal map freezes
on-foot movement, keeps the gameplay scene behind the window, and updates
the party marker while travelling. An original portal and an overland
arrival share the same streaming and collision preparation.

Cancellation attempts to resume on foot at the current route sector
center. If the center is blocked or has no authored on-foot data, the
player resumes where they departed and keeps the elapsed game time.
On a wilderness crossing, the shared encounter timer checks the moving
party's sector. CE's `wmap_rnd.c` schedules checks 300–700 game minutes
apart. The installed `rules/wmap_rnd.mes` supplies frequency, regional
power and table overrides. Both terrain types must allow encounters. The
base terrain and time of day select a table, then character level, global
flags and prior trigger counts determine the eligible rows.
The loader honors the `MaxLevel:` fields in the original tables. CE’s
parser repeats `MinLevel:` at that point and flags it for investigation.

An encounter opens on foot at the interrupted sector on the overworld.
Creatures use their original prototypes, equipment, AI and script attachments.
Hostile creatures can start combat immediately. Roadside robbers can demand
money, and the Molochean Hand has a Persuasion response. Open **M** when the
encounter lock has expired and combat has ended. The remaining waypoints are
already plotted. Click the green travel button to continue.

### Native encounter acceptance

The installed-data regressions can write three pre-departure saves into an
isolated Linux save directory. From the repository root, set `ARCANUM_GAME_DIR`
to the original installation and run the following command once.

```sh
XDG_DATA_HOME="$PWD/target/m104-acceptance" ARCANUM_WRITE_ENCOUNTER_SCENARIOS=1 \
  cargo test --locked --lib installed_travel_encounter -- --ignored --test-threads=1
```

Launch the windowed release with the same save directory.

```sh
XDG_DATA_HOME="$PWD/target/m104-acceptance" target/release/arcanum-rs
```

Load **M104-R – Roadside robbers**, **M104-R – Molochean Hand** or
**M104-R – Vendigroth spiders**. Open **M** and start the plotted trip.
For the robbers, pay and check the 200-coin deduction. For the Hand,
try the Persuasion replies or provoke a fight. For the spiders, check the
wilderness formation and attempt to reopen the atlas during combat.
After a peaceful resolution or victory, open the atlas and continue to
the marked destination. Saving and reloading on foot should preserve the
actors, the outcome and the plotted route.

## External layout

`--map-ui /path/to/package` or `--map-ui /path/to/theme.toml` replaces
the atlas package independently of `--ui`. `--ui off` preserves keyboard
map access. The map uses the same format, VFS precedence, font loading,
layout and input system as the gameplay HUD. `fit_viewport = [800, 600]`
in the Classic package reserves its original proportions and can cap
effective UI scale on smaller windows. It does not scale the world.

```sh
cp -r ui/classic-map /tmp/arcanum-map-theme
# Edit an asset, label color, anchor or offset in /tmp/arcanum-map-theme/theme.toml.
target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
  --ui ui/field-notes --map-ui /tmp/arcanum-map-theme
```

`binding` connects a component to shared state. `map-canvas` is required.
`player-lens`, `map-west`, `map-south`, `map-status` and `map-title` are
optional. Classic uses the lower HUD message region for location
descriptions and rejected selections. A standalone atlas can use `map-status`
when the gameplay theme has no visible message field. The unplaced
`place-marker`, `selected-marker`, `player-marker` and
`continent-*-marker` template components define marker artwork,
dimensions and color. The `place-label` template styles authored world
location names using their original offsets. Readable Classic assigns it the
`worldmap` font role. [Personal font settings](UI_THEMES.md#classic-typography)

`map_views` restricts drawing and input to named
views (`local`, `world`, `continent`). The public map actions are
`open-map`, `map-local`, `map-world`, `map-overview`,
`map-zoom-in`, `map-recenter` and `map-travel`. The optional
`navigation_center = [x, y, width, height]` is relative to the authored
`map-recenter` control. Outside that center, CE's `wmap_ui_navigate`
scrolls 40 map pixels per axis on press and TIG repeats at 250 ms.
Use `open-map` on the lens to close. In the atlas package,
`travel_available = true` shows the travel control for the current route
type. A valid route enables activation. The optional
`waypoint-marker` binding and top-level `route_color` and
`selected_route_color` style straight dashed segments from the live party
marker through each outstanding waypoint. The terrain-aware route and its
journey timing remain independent of these visual connections. A component can use `travel_available = true`
or `false` to select the enabled or local form of the map icon. The
`game-clock` binding takes the day strip in `image` plus eight original
moon strips in `clock_phases`.

Authored shop notes remain visible when learned. The alpha currently omits
multi-member party markers, player-authored notes and map music.
The Classic window keeps the
authored canvas, compass, coordinate plates and control artwork. Its
buttons use indexed ART for pressed and selected states. Two-frame
buttons retain their idle artwork on hover when unselected. Its
unavailable gameplay information remains unbound.
