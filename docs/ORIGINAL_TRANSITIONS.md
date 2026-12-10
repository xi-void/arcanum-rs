# Original transitions and interactive doors

## Verified base resources

| Source | Original trigger | Destination |
| --- | --- | --- |
| Bates Mansion Level 1 | Six `map.jmp` records at X=109–110, Y=92–94 | Map 5000 at (61976, 65664) |
| Tarant, Bates entrance | Sector 68853695432, scenery record 0 at (61974, 65664), Use script 1267 | Map 5011 at (104, 92) |
| Bates Mansion Level 1 | Sector 67108865, staircase scenery records 179 and 209, Use script 1266 | Map 5012 at (99, 91) |
| Bates Mansion Level 2 | Staircase records 167 and 183, Use script 1267 | Map 5011 at (104, 92) |
| Tulla Interior | `map.jmp` source (307, 219) | Same map at (438, 219) |
| Zephyr crash site | Sector 86570436011, scenery record 7 at (92910, 82598), Use script 2793 | Map 5078 at (2087, 2018) |
| Crash Site Cave | Sector 2080374816, scenery record 99 at (2093, 2019), Use script 1532 | Map 5000 at (92913, 82598) |

The winning VFS resources supply the destinations. The Bates
`map.jmp` is in `modules/Arcanum.dat`. The exterior entrance record
is in `modules/Arcanum.PATCH1`. The original scripts are
`01266bates mansion to 2nd floor_tel.scr` and
`01267bates mansion to 1st floor_tel.scr`.

CE's `jumppoint_read_all` reads a count and 32-byte records.
`object.c` calls `map_process_jumppoint` when the player enters a
tile. Stored destination map 1 is public map 5000, and −1 is
the current map. The interpreter slice accepts a two-row
unconditional Use script containing `SAT_TELEPORT` for
`SFO_TRIGGERER` with literal coordinates and a terminal return.
Other script shapes are diagnosed. Original save overrides,
script variables, tile scripts, effects, and whole-party travel
are outside this slice.

Each transition validates the destination before replacing the scene.
It preserves the player's facing and the selected light hour. Pending
routes and the source map's active collision and raster cache are
discarded with the source scene. Session-local door state is kept by
map, sector, and record. Initial destination preparation is synchronous.
Large maps use a streaming rectangle around the arrival instead of
loading the entire overworld.

## Tulla admission

The overworld places gatekeeper 17142 at (28453,31168) with Dialogue 2348 and Dying 2342. SCR 2348 opens line 1. In the winning DLG from `Arcanum3.dat`, knowing quest 1051 (`qa1051 1`, Mentioned or higher) unlocks the Jorian greeting at line 33. A first inquiry sets local flag 1. An unknown quest leads to refusal at 17, then at 42 on a repeat visit. For a known quest, 33 sets global flag 2527 immediately and the final reply floats the directions at 41. On return, permission leads to 16. The dialogue checks neither alignment nor aptitude, faction, story state or quest 1027. The K’an Hua assignment alone does not qualify.

| Crossing on map 5000 | Stepping condition | Effects and callback | Arrival on map 5000 |
|---|---|---|---|
| Exterior, X 28450, Y 31168–31174 | PC, with flag 2527 or reputation 1045 | SCR 2341 plays EyeCandy 1202 on followers and PC, 1200/1201 on named scenery 1655/1666, then schedules statement 23 | (28432,31167) |
| City side, X 28437, Y 31168–31173 | PC | SCR 2346 plays the same effects with scenery names 1653/1654, then schedules statement 16 | (28454,31171) |

These are sector tile attachments in `32614908348.sec` and `32682017212.sec`. The two exterior pillar assemblies stand at Y 31167 and 31175. Their component scenery supplies visual anchors. The floor strip fires on a committed step independently of picking or rendering the pillars. Each callback uses action 44 with the PC and literal destination after one real-time second (eight game seconds). Party travel preserves the crossing facing and places accompanying followers around the player. There is no separate fade, movie, arrival effect or explicit sound instruction. Both arrivals are clear of the trigger strips. As in CE, stepping onto a second scripted tile is another invocation.

Albert (object name 6671) has a separate immediate crossing when flag 2395 is set. His branch plays EyeCandy 42 and teleports him alone. The guard’s death script awards the PC reputation 1045 and orders Albert toward the strip if he was the killer. Killing a Tulla citizen invokes a different script, 2728, which sets 2635 as well as granting that reputation. The guardian heartbeat 2729 tests 2635. It does not read the gatekeeper's permission.

**Native acceptance.** Launch from the repository with the isolated copy:

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m131-playtest" \
  ./target/release/arcanum-rs play --windowed --load-slot 000000000000000018efe7ab1d867ce9000263de00000000
```

Ask the guard “What is this place?”, hear the Jorian greeting, then thank him. Walk across the gap by selecting ground. Check both pillar effects and the party’s arrival. Walk past the statues, talk to a resident, save in a new slot and reload. Walk through the city-side pillars to exit, then re-enter. The tower farther west has a separate entrance to map 5031. For a visual discrepancy, capture the pillar effects during crossing and the party immediately after arrival, with corresponding vanilla frames if available.

## Tulla pressure plates

In the installed campaign the four buildings are on the overworld, map 5000. The decorated objects use scenery prototype 4040. The **sector tile**, independently of the visible object, owns the activation SCR. CE's movement path calls `tile_script_exec` for critters. It starts at row 0 with the stepping critter as triggerer and an empty attachee. Rows 0–1 of all sixteen SCRs obtain the triggerer's type (action 34) and return immediately unless it equals 15 (PC). Row 2 assigns the triggerer to the attachee (action 15), establishing the origin for the vicinity searches. Followers are eligible for the movement event and fail the authored PC check.

| Circuit and GV | Plate | Tile (X, Y) | Sector:record | Tile SCR | Scenery name | ART off → on | Reset flag |
|---|---|---|---|---:|---:|---|---:|
| Elemental · 1070 | Earth | 28434,31194 | 32682017212:122 | 2214 | 1635 | 41 → 42 | 2501 |
| | Air | 28437,31142 | 32614908348:36 | 2215 | 1636 | 43 → 44 | 2502 |
| | Water | 28369,31138 | 32614908347:69 | 2216 | 1637 | 45 → 46 | 2503 |
| | Fire | 28389,31142 | 32614908347:124 | 2217 | 1638 | 47 → 48 | 2504 |
| Phantasm · 1067 | Conveyance | 28423,31142 | 32614908348:35 | 2218 | 1639 | 49 → 50 | 2505 |
| | Force | 28391,31134 | 32614908347:51 | 2219 | 1640 | 51 → 52 | 2506 |
| | Morph | 28437,31154 | 32614908348:75 | 2220 | 1641 | 53 → 54 | 2507 |
| | Phantasm | 28385,31154 | 32614908347:251 | 2221 | 1642 | 55 → 56 | 2508 |
| Nature · 1068 | Necromantic White | 28426,31197 | 32682017212:129 | 2222 | 1643 | 57 → 58 | 2509 |
| | Necromantic Black | 28365,31145 | 32614908347:156 | 2223 | 1644 | 59 → 60 | 2510 |
| | Summoning | 28370,31199 | 32682017211:152 | 2224 | 1645 | 61 → 62 | 2511 |
| | Nature | 28385,31186 | 32682017211:43 | 2225 | 1646 | 63 → 64 | 2512 |
| Temporal · 1069 | Divination | 28437,31186 | 32682017212:104 | 2210 | 1631 | 33 → 34 | 2497 |
| | Meta | 28394,31205 | 32682017211:202 | 2211 | 1632 | 35 → 36 | 2498 |
| | Mental | 28365,31190 | 32682017211:52 | 2212 | 1633 | 37 → 38 | 2499 |
| | Temporal | 28389,31198 | 32682017211:134 | 2213 | 1634 | 39 → 40 | 2500 |

Row numbers are zero-based. Row 3 skips the first, second or third plate when its stage has already been reached. Otherwise rows 4–7 run the scenery loop (18, focus 15), name check (20), change ART number (59) and end loop (19). This can illuminate a plate even when approached out of order. The first plate sets the other three reset flags at rows 8–10 and increments its GV at 11. Plates two and three compare their GV with 1 or 2 at row 8. A match jumps to the increment at 14. On a mismatch rows 9–12 set the other three reset flags and zero this circuit's GV. A premature fourth plate does the same. Untouched circuits keep their own progress.

On the fourth plate a GV of 3 branches from row 8 to the portal loop at 14. Row 15 filters by object name and 16 skips an already open leaf. Row 17 changes the matching portal. In three scripts row 18 plays SFX 8065 (`sound/door_wooden_heavy_open.wav`), then 19 ends the loop and 20 returns. Nature ends the loop at 18 and returns at 19. The successful scripts leave the GV at **3**. The resulting world object state represents access. Revisiting a completed final plate skips an open door, or finds no switched-off door, so it leaves the entrance accessible.

The unmodified windowed executable reported the same row-14 fault separately for all four final tiles. Fire was reproduced from the supplied slot. Phantasm, Nature and Temporal were reproduced by loading isolated saves taken after their first three successful steps and walking the PC onto the fourth.

| Final plate | Portal name | Tile | Sector:record | Row 17 | Contents |
|---|---:|---|---|---|---|
| Fire | 811 | 28386,31142 | 32614908347:123 | Open | Pelojian's Amulet (8181) and Canto 1 |
| Phantasm | 808 | 28382,31154 | 32614908347:250 | Switch off | Canto 3 |
| Nature | 809 | 28382,31186 | 32682017211:42 | Open | Canto 4 |
| Temporal | 810 | 28386,31198 | 32682017211:133 | Open | Canto 2 |

All four doors use portal prototype 2031, placed portal flags 0, key 0, no Unlock attachment, and Use SCR 1893, which skips the default interaction. Access therefore comes from opening the leaf or removing it from the passage. Lockpicking and Unlocking Cantrip act on the separate lock bits. The four books are placed written objects (14082) with descriptions 31139–31142. Items retain their original identities on pickup.

The on/off ART pairs each have a single frame. Fire changes from a 64×38 neutral carving to a 107×62 red rune, expanding around its ART hotspot. The user's vanilla captures show the closed leaf and dark symbol before crossing, then the open doorway and red symbol after stepping away. The sixteen invisible NPC controllers (prototype 17087) run SCR 2231 on their normal heartbeat. Counter 0 plus 1600 selects the scenery name. Counter 1 plus 2495 selects its reset flag. Fire's four counter bytes are 38, 9, 5 and 47. Flags request asynchronous art restoration and are cleared only after finding the named object. There is no delayed SCR call or extra HUD indicator in these circuits.

**Supplied save.** At (28391,31146), GV 1070 is 3, the other three circuit GVs are zero, and Earth/Air/Water have saved on-ART overrides. Fire has its original off artwork and the door has no changed pose. Flags 2502–2504 are outstanding from the previously failing controller path. Loading an old save lets the authored controllers consume those requests as they become active. Art can therefore go dark while the saved sequence remains valid. Walk onto Fire to finish it directly.

**Vanilla Phantasm comparison.** The player's second pair of screenshots shows a dark rune and a closed leaf before activation. After the character steps away, the rune is purple and the doorway is empty. This matches the installed fourth-step script's switch-off operation.

**Native acceptance.** Load the isolated `firedoesnotactivate` slot. Walk onto Fire, then step aside to see the red rune and open leaf. Listen for the heavy wooden door and enter to pick up Pelojian's Amulet and read Canto 1. Save in a new slot, leave the map and return, then reload and check the same doorway and inventory. The other fourth-step fixtures start beside their final rune. Phantasm removes its door and plays the door sound, Nature opens silently, and Temporal opens with the sound. Check that the plate and passage both change during play.

## Doors

Door use uses the sector object's original tile, rotation, flags,
and the same opaque pixels and drawing order as the compositor.
The player approaches a reachable tile on either side of the edge.
The door's original four visual states are frame zero and either
frames 1–3 or 4–6, as specified by CE `portal_open` and
`portal_close`. The original frame cadence and each frame's pivot
are retained. Portal edge counts are separate from wall collision,
so opening a door cannot remove a wall. Supported original locks,
jams and magical holding block opening. The bounded Unlock evaluator
supports global-flag comparisons and literal branches on the new-game
path. Unsupported executed instructions refuse opening with a diagnostic.
A matching carried key authorizes each attempt. Its code comes from the
effective key field or an authored key-ring list. CE's `item.c` rejects
zero on either side, accepts code 1 on either side for a nonzero pair,
and otherwise requires equality. `ai_attempt_open_portal` and
`ai_attempt_open_container` retain the key and the authored lock flag.
The runtime applies changes to door pose and collision together. It also
runs supported portal Use scripts after the access check. Lockpicking
and forced entry remain unimplemented.

The Tarant importer also recognizes the original INT32 portal
notification field and the original common scenery fields used by
the winning sector. Unknown categories still fail closed. The
adjacent sector 68786586569 contains a category 17 trap at record 199.
The sector reader now decodes that category and continues to the following records.

## Tarant pedestrian gate and gatehouses

The mansion entrance in the transition table is separate from the
pedestrian door in the street fence. The pedestrian door is portal
record 646 at (61998, 65660) in sector 68786586568 from
`modules/Arcanum.PATCH1`. Its serialized bytes span `78061..78221`.
It uses prototype 2031, ART `0x32c02c00`, rotation 5, palette 0,
offset (0, 0), and the closed frame of
`art/portal/rire3au0.art` from `Arcanum2.dat`. The 41 × 114 closed
frame pivots at (36, 90). The opening is wall record 645,
ART `0x1185a800`. The gate was absent because the importer only
accepted closed frames at rotations 1 and 7. CE's `portal_open`
and `portal_close` use frame 0 for closed doors in every direction,
frames 1–3 for rotations 2–5, and frames 4–6 for 0–1 and 6–7.
TIG derives the mirrored palette for rotation groups 2–3 and 6–7.

The gate's `SAP_UNLOCK` attachment is script 1151,
`scr/01151batesmansiondoor.scr` from `Arcanum2.dat`.
`ai_attempt_open_portal` runs this hook before checking portal flags.
With CE's new-game global flags clear, row 0 jumps to row 3 and
row 3 returns `SAT_RETURN_AND_RUN_DEFAULT`. Flag 1024 instead takes
the handler-removal branch. With 2117 set and 1024 clear, the
handler can toggle the door, play sounds, and schedule a later
close. The engine checks the live global flags on each use or
route check. The winning sector supplies portal flags `0x11`
(`LOCKED | ALWAYS_LOCKED`) and key ID 64 in field 66. In a prepared
save with the original key and both flags clear, clicking the gate
opened it and cleared its collision edge. With flag 1024 set, the
same key and click left it closed and reported the unsupported
attachment removal at statement 1. The timed branch also needs
portal actions, sound and scheduled script execution. The separate
mansion entrance uses script 1267 to return to the interior.

The two gatehouse roofs use `art/roof/gb0.art` (roof ordinal 6).
The north group is in sector 68786586568 at zero-based slots
218, 219, 234 and 235. The south group is in sector
68853695432 at slots 26, 27, 42 and 43. Both use the words
`a031c000`, `a0300000`, `a0300011`, `a0310000` in that
order. The loader already read these lists. Play never enabled
the separate roof pass when creating a scene, including after travel.

Play now starts with the authored roof words. CE's `roof_recalc`
tests the player's completed tile against the piece's 4 × 4
interior rule. A fill change propagates to adjacent roof cells four
tiles away, using the piece-dependent exclusions in `roof_fill`.
An empty cell ends propagation. The play cache keeps the changes
across sector eviction on the active map and resumes blocked edges
when their sectors arrive. A rebuilt scene initializes its roof
state at the arrival tile. For objects, CE tests coverage using
the indoor tile at the object and the roof piece at (x+3, y+3).
Picking uses the visible roof cell at the inverted cursor at
(screen x, screen y+120) and tests its opaque texels.

Partial fading follows CE's `wallcheck_recalc`. It uses the local
player's tile relative to (2, 2) modulo 4, adjusts at wall boundaries
according to rotation, and selects wall runs using its quadrant mask
and 34 run definitions, each sampling up to three wall tiles. The
native viewer derives the current wall and roof fade set from prepared
sector records. CE's object pass still treats faded roofs as covering.
The roof pass uses the piece-specific corner opacities from
`art/roof/roofshade.mes` (255, 200, 80). CPU and GPU use the same
integer corner interpolation with the source ART mask. The separate
CE software stipple mode is outside this slice.

The winning Tarant sectors at X=967–968, Y=1025–1026 have no roof
slots centered in the mansion frontage band Y=65638–65690 except
the two gatehouse groups. The mansion entrance at (61974, 65664)
and the adjacent architectural silhouette use original object ART.
The roof pass draws the authored sector cells and preserves their gaps.

Direct play inspection from the mansion side of the pedestrian gate:

```sh
cargo run --locked --release --features windowed -- play "$HOME/Work/arcanum-ce-test" \
  --map 5000 --center 61997 65660
```

## New game and click-to-move

CE's new-game menu selects `MAP_TYPE_START_MAP` through
`rules/maplist.mes`, then takes that row's X and Y through
`map_get_starting_location`. The original row 5000 from
`modules/Arcanum.dat` is `Arcanum1-024-fixed`, (92958, 82592).
The directory's `startloc.txt` supplies a separate editor/default
loading coordinate. `--map` and `--center` still override the map
and initial position.

The cave links in the table use the same bounded `SAT_TELEPORT`
handler as the mansion stairs. The crash-site plane raster at
(92914, 82546), sector 86503327147 record 2, uses
`small_plane_crashed.art` and remains solid. Campfire records
127 and 138 in sector 86570436012 use animated `campfire.art`.
The site's darkness masks use `LF_DARK | LF_OUTDOOR` and
the original outdoor ambient tint. Flat `OSCF_UNDER_ALL` scenery
goes at the head of the tile's flat-object order. Unknown script
paths, crash-site NPCs and quest interactions remain outside the alpha.

Mouse routes can plan through an edge that becomes traversable by
opening an eligible door. Actual movement stops at that edge and uses
the door, waits for the last opening frame, then replans toward the
original destination. A new click replaces the pending route.
A locked edge remains blocked and can report the
reason the destination is unavailable.

For hover feedback, CE adds a copy of the object's sprite tinted
RGB (200, 200, 200) in the object pass. Play uses the same operator
for supported interaction targets, after ordinary objects and
before roofs, with the original transparency mask, zoom and
currently displayed pose.

## Viewer settings

Integer zoom uses the same logical transform for scene selection and mouse
picking. Vulkan expands the quads and samples exact texels. Pause, lighting,
shadow visibility, movement preference and current zoom remain session options.

Native tests opened Bates billiard-room door record 244, walked through
it, left for Tarant, and closed the still-open leaf after returning.
K’na Tha portal record 558 was refused by its original locked and
always-locked flags. Native round trips covered the Bates front door
and both levels. The separate Tulla jump used the same transition
loader.
