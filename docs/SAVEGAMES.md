# Native savegames

## M171 follower checkpoints

**Native acceptance pending.** Start in the isolated store. Choose the
other names in Load Game or replace the last argument. Save to fresh
slots. No save schema, configuration or original resource changes.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m171-playtest"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
  --windowed --window-size 1920 1080 --ui classic --ui-scale 175 \
  --zoom 1 --no-debug --no-rpc --load-slot 000000000000000018f3a55280ac655a000308c800000001
```

| Load order (M171 prefix) | Slot ID | Interaction |
|---|---|---|
| M170 Schemes | `000000000000000018f394d57bfa219700026ad200000001` | Ask Magnus what he can make. Check the two missing parts for Smithy 1 and try Combine. |
| Barter | `000000000000000018f3a55280ac655a000308c800000001` | Raethrys carries both Iron Ore and Steel. Magnus can make Pure Ore immediately. Alternatively give him one part, check the carrier names on hover and combine the split pair. |
| Smithy | `000000000000000018f3a55298756cde000308c800000003` | Both parts are already on Magnus. Compare Smithy pages 1 and 2, return to 1, Combine, repeat, close and retrieve one Pure Ore by barter. |
| Gauntlets | `000000000000000018f3ab9f2495c8e0000351b40000000f` | Ask Magnus for Smithy 4. Hover Sheet Metal (Virgil) and Leather Gloves (Raethrys). The fixture gives Magnus Intelligence 13 and Smithy 4 for 50 expertise, above the 40 required. Combine once. Magnus keeps his worn Dwarven Gauntlets and receives a second pair in his pack. Each donor loses one part. Check again after reload. |
| Manuals | `000000000000000018f3a552e6387be2000308c800000005` | Magnus carries Small Spring and Metal Casing. Mechanical 2 requires 20 for each. Give him the player's two Mechanical Technical Manuals one at a time. Compare 10, 17, 24. Take one back, retry, return it and make three Trap Springers. |
| Pack | `000000000000000018f3a6e1a03ba6fa00031ba600000003` | Extra Small Springs leave one free cell in Magnus's pack. Use Mechanical 2 with the casing. Count three products across his inventory and the ground at his feet. Move Magnus aside if needed. |
| Player | `000000000000000018f3a6f63e5c9eb300031ba60000000f` | Fixture grants Chemistry 1 and the player reads Fuel. Leave the cogwheel book on Found → Explosives, visit Magnus and reopen the cogwheel. Check Fuel returns. Under Learned → Chemistry make three Strong Poisons for Raethrys from Magnus's Varham's Aqua Vitae and Virgil's Monroe's Cleaner. |
| Vollinger | `000000000000000018f3a60c1a9f605000030f4900000007` | Ask Vollinger to manufacture. Chemistry 1 combines Varham's Aqua Vitae and Monroe's Cleaner into three Strong Poisons. Check his Gunsmithy pages too. |
| Party | `000000000000000018f3a5ec7ab4c75f00030f4900000003` | Magnus learned Herbology 1. Combine Ginka Root and Kadura Stem into five Healing Salves. Retrieve one, save, reload and use it when injured. Compare schemes through dialogue and the portrait menu. |
| Harm | `000000000000000018f3a598d015782400030b8a00000007` | Pass the player's turns. Watch for repeated autonomous Harm before fatigue limits casting. Repeat in fast mode. |
| Both | `000000000000000018f3a6cb5ee0572600031ba600000001` | One XP level gain and investment in Hardened Hands and Weaken leave level 24 Virgil at 80 fatigue with zero points. Watch for Weaken once, then Harm. |
| Low | `000000000000000018f3a5e016184d3a00030f4900000001` | Virgil starts at 18/78 fatigue. Expect physical attacks. |
| Healing | `000000000000000018f3a5ecacebacd600030f4900000005` | Raethrys starts at 5 HP. Expect Major Healing before offence. |

Raethrys Telvanni's Schemes copy starts one XP short of level 26 with
five points, weapon 6115, armour 8114 and boots 8073. Virgil has five
banked points and armour 8068. Magnus (D1046, level 12, zero points)
has Intelligence 8, Mechanical 2 and Smithy 2 at 20, Small Leather Armour
and Dwarven Gauntlets. The checkpoints supply components and use actual
transfers. Manuals follows three Pure Ore transactions. Raethrys
retrieved one, Magnus kept two. This control lowers Magnus's Intelligence
to 7. Party uses No Scheme to buy Harm for Virgil, restores his original
scheme 91 and awards the next
level through XP. Magnus spends his new point under No Scheme. At
levels 26 and 13 both have zero unspent points.

Vollinger uses the separate M169 Archery save
`000000000000000018f356eb610514aa0001172800000003` after training and
recruitment. The player pack was full, so both ingredients were created
on the follower. Actor `2:7194346d4402414b9927df1bd8843a3a` has level
15, Intelligence 12, zero points, Chemistry 2 (20), Gunsmithy 3 (35),
weapon 6106, armour 8145 and helmet 8205.

Combat copies start from M170 Harm. **Magnus is the opponent** in these
isolated encounters. The fixture increases his health and fatigue
investments by 100 each to extend observation. Level 23 Virgil is unarmed
in armour 8068 with White Necromancy 3, Black Necromancy 1 and one
unspent point. Low adds 60 fatigue damage and Healing injures the player.
See the [comparison](CONTENT_FORMATS.md#m171-follower-decisions).

The store also retains unmodified copies of M170 Schemes, Harm, Weaken,
the M169 input above and M156 learning schematic
(`000000000000000018f1ce568e748920000b220d00000003`). In the last save
use the purchased Fortifier and Fuel schematics to check the player's
Found pages. Fixture preparation is opt-in via `ARCANUM_M171_EXPORT=1`
on the ignored [installed tests](../src/content/world/inventory/casting/follower/tests/m171.rs)
in this isolated store only. The tests replace their named slots.

## M170 follower checkpoints

The maintainer accepted follower sheets, independent progression,
the original selector, manual investments, recruitment dialogue and
basic offensive casting (PR #178). From the repository root, start with the
isolated Kree save. Use Load Game for the remaining rows, or replace
the slot ID in this command. Save experiments to new slots.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m170-playtest"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
  --windowed --window-size 1920 1080 --ui classic --ui-scale 175 \
  --zoom 1 --no-debug --no-rpc --load-slot 000000000000000018f1cbaff239b952000b1a9800000000
```

| Load order | Slot ID | Check |
|---|---|---|
| 1 · Kree statue | `000000000000000018f1cbaff239b952000b1a9800000000` | Ask Virgil about himself. Close, repeat and compare right-click portrait → Character Sheet. Check Dread Armour, level 21 and Automatic. |
| 2 · M170 - Automatic | `000000000000000018f38b1b59b88128000221e100000003` | One XP short of level 22. Cycle Virgil and Magnus, then gain XP and inspect spending. |
| 3 · M170 - Manual | `000000000000000018f38b1b621e6fdb000221e100000005` | Virgil level 25 with five points, Magnus level 12 on Automatic. Buy Harm under Black Necromancy or Hardened Hands then Weaken under Morph. Undo in the same visit. Try navigation, reloading and the upper-right scheme button. |
| 4 · M170 - Harm | `000000000000000018f38b49d1184f5c000223f300000001` | Turn-based encounter, Virgil acts first. Watch for direct damage. |
| 5 · M170 - Weaken | `000000000000000018f38b4f52380bd1000223f300000003` | Real-time encounter. Check the opening debuff, fatigue and upkeep while the enemy lives. |
| 6 · identify scroll test | `000000000000000018edb3b5e6a881620005995f00000001` | Stand still. Check the wounded PC receives each paid heal and Virgil stops near full HP. |
| 7 · magnus | `000000000000000018f1c70fe6e8dd55000aeba700000000` | Evil Raethrys. Listen to the refusal, continue, end and talk again. |
| 8 · M155 - Magnus before recruitment | `000000000000000018f1c9543525bf24000aff7900000005` | Second original refusal control. |
| 9 · M170 - Eligible | `000000000000000018f38af962895e4800021fd300000001` | Repeat the same invitation. Magnus should join. |
| 10 · M170 - Schemes | `000000000000000018f394d57bfa219700026ad200000001` | One XP before level 26. Player Warrior (66), Virgil User Test Scheme (1) with five banked points, Magnus on his original scheme (93). |

### Scheme selection replay

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m170-playtest"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
  --windowed --window-size 1920 1080 --ui classic --ui-scale 175 \
  --zoom 1 --no-debug --no-rpc --load-slot 000000000000000018f394d57bfa219700026ad200000001
```

1. Open the player sheet. Press the upper-right button. Check the blue
   Warrior heading. Select No Scheme, User Test Scheme and Warrior again.
   The balance should hold. Switch tabs and use the bottom cogwheel to
   check learned and found schematics.
2. Right-click Virgil's portrait and choose Character Sheet. Open the same
   list. Try the arrows, wheel, trough and thumb. Select No Scheme and
   check that all five points are available. Choose Virgil **91** to
   restore his original behavior. Hover to distinguish the other Virgil
   entry, **101**. Choose User Test Scheme again. Confirm Magnus retains
   his own scheme. Save to a new slot, restart and verify the selections.
3. Gain XP from ordinary play. With the checkpoint selections, Virgil
   reaches level 26 and spends six points raising IN from 12 to 18.
   Magnus advances independently to level 13. The player runs Warrior.
   Reload the checkpoint, choose No Scheme and compare the retained points.

Slot 10 derives from the unchanged Manual checkpoint. Scheme choices
use ordinary selection operations. Only PC experience was moved to one
below the next threshold. Verify that slot separately with
`(cd "$play/arcanum-rs/saves" && sha256sum --quiet -c ../../SCHEMES.sha256)`.

### Recruitment replay and original M170 fixture preparation

For Magnus, ask what the problem is, reconcile, ask his name and excuse
yourself. Reopen, ask his name and why he protects it. Thank him for the
lesson. Ask about the establishment, his reason for loitering, the ring
and what the Schuylers are concealing. Offer to work together. This avoids
the separate etiquette exchange. D1046 response IDs for reproduction are
`7 254 258 263 20`, then `8 40 46 50 55 62 76 122 130 135 140 155 181 194`.
The refusal continues to 201. The eligible route reaches 198.

**Fixture preparation.** Rows 1 and 6–8 are unchanged copies. The first five generated
M170 slots derive from Raethrys's `magnus` save. Eligible uses background
0, alignment +500 and base CH 12. Automatic follows the actual join and
sets PC XP to 179299. Manual switches only Virgil and awards enough XP
for four level gains through progression. Both combat slots branch from
the original evil save, switch Virgil to manual and award two level gains.
They buy the named spell and its prerequisites, seed the skill RNG at 42
and start combat with unrecruited Magnus as a disposable enemy. No spell
has been selected or paid for at save time. These encounters are isolated
from the recruitment checks. Equipment was left intact. Generated slots
clear the camera offset and have no thumbnail.

To check the initial nine copies before playing, use
`(cd "$play/arcanum-rs/saves" && sha256sum --quiet -c ../../SHA256SUMS)`.
The optional installed-test export is restricted to this store and
replaces its named M170 slots. Normal tests leave the store unchanged.

**Verification before native acceptance.** After restoring the selector,
the default and windowed portable suites passed (388 and 440). Eleven
installed gameplay and eight installed windowed checks passed. A fresh
process loaded the saved selections and verified point balances before
and after a level gain. With the Harm-trained Virgil and the PC reduced
to 5 HP in memory, the first action was Major Healing (62, 20 fatigue).
Minor Healing remained the correct spell in the high-resistance M110
control. The M156 learning, found pages and crafting checks also passed.

Offscreen Vulkan on Intel HD 520 covered both Classic type profiles
at 800×600/100%, 1280×720/125% and 1920×1080/175%. The 12 selector
captures are under `target/m170/schemes/{player,virgil}-schemes-{original,readable}-{800,1280,1920}.png`.
The checks cover rendered HUD layers, hit regions, scrolling, dialogue
text and speech selection. Physical controls, live presentation and
audible playback still require the maintainer's replay.

## Campaign save index

[Tarant and Cumbria](#tarant-and-cumbria-playtest) · [M169 reunion retest](#m169-reunion-retest) · [M169 regional training](#m169-regional-training) · [M168 Black Root playtest](#m168-black-root-playtest) · [Branch matrix](QUEST_COVERAGE.md#m168-hallaway-and-garret)

Final character confirmation starts a new campaign at the original Crash Site. Press **Escape** or click the HUD menu
button to open the Classic pause menu. Choose **Save Game**, select **New**,
type a name, and click the right arrow or press **Enter**. Select an existing
slot and confirm to overwrite it under the same name. **Load Game** uses the
same slot list. Use the red delete button or **Delete** and confirm to remove
the selected save. The info toggle hides or shows the name, location and game
time over the world preview. **Quit Game** confirms and returns to the main menu. **Exit Game** there closes the application.

**F7** writes the fixed **Auto-Save** slot during play. **F8** loads the newest
save by file modification time, including named saves. These are the stock
key bindings in the CE reference. The unofficial patch moves quickload to F9.
The native engine uses F8.

On Linux, slots live in `$XDG_DATA_HOME/arcanum-rs/saves/`, with
`$HOME/.local/share/arcanum-rs/saves/` as the fallback. The directory is
created on the first write and is separate from configuration and installed
game files. Keep the same original data and gameplay mods when loading a slot.

An interrupted overland journey saves its outstanding waypoints and the
remaining initial encounter lock. F7 during travel stops at the current
route sector and saves the remaining route when that sector can be entered.
The wilderness encounter deadline, random stream and trigger counts persist
alongside the actors, their equipment and script state. Older slots can be
loaded with an empty route.

Merchant purses, trade reaction adjustments, identified items, named-item transfers, split stacks and pending restock events persist across maps and restarts. Opening a version-1 slot written before trading initializes the new fields from original data on demand.

Accounts and restocks resolve original NPCs and saved generated actors on their owning map. After reconstructing the actors, the loader checks that each restock key matches the merchant’s direct inventory source or substitute container selected by barter. A generator template cannot stand in for its child. Existing version-1 events retain the original merchant ID, deadline and random stream.

Spawn-once containers save their consumed inventory source by map and original object ID, including empty rolls. Generated loot uses the ordinary saved item IDs, prototypes, owners, quantities and slots. Each campaign starts with a fresh loot random stream and saves its position. When loading a pre-M98 save, completed merchant sources and spawn-once chests with recorded inventory transfers keep their saved contents. Untouched chests roll on first opening.

Using a key retains its original inventory identity. The engine restores its code from the winning instance and prototype on load. Open doors retain their pose and collision state. Optional `scripts.sector_toggles` records overland sector block changes by map directory and sector ID. Older saves start with the authored `map.sbf` blocks.

A portal switched off by a script persists in the map's optional `doors[map].switched_off` set of sector and record pairs. Loading validates the identities against the winning sector records. Earlier saves default to an empty set. Direct scripted opens use the saved leaf pose and clear any pending automatic close for that leaf.

Lockpicking and Cantrip persist the changed lock bits by original door or container identity. Jam and relock deadlines use absolute game seconds. Character skill entries, known colleges, college mastery, fatigue damage, recovery deadline, equipped-item mana expenditure and the skill random stream travel with the player. Current fatigue, effective skills and aptitude are recalculated using the restored character, location and installed rules. Loading a pre-ability version-1 save starts with no purchased technological skills or spells and zero fatigue damage. Pending targeting and unfinished attempts are transient.

The character record stores the chosen name, portrait, race, gender and background. The final starting-shop transaction carries purchased items, the purse and equipped items into the campaign. Session-local merchant stock and creation refunds expire on confirmation. Rumor timestamps and quelled flags persist in the script state. Technical manuals retain the stat sampled on insertion, so loading with a different current Intelligence preserves the original expertise bonus. Older slots use defaults for absent fields.

## Format version 1

Each slot is a single `.ars` file. Its name is an engine-generated identifier.
`auto.ars` is the quicksave slot. The user-facing name is stored in metadata.

| Section | Encoding |
| --- | --- |
| Signature | Eight ASCII bytes, `ARCRSAVE` |
| Header | Five little-endian unsigned 32-bit words for version, metadata byte count, preview byte count, state byte count and CRC-32 |
| Metadata | UTF-8 JSON with `name`, `location`, total game `hours` and `saved_at_ms` (Unix epoch milliseconds). Additional metadata fields may be added. |
| Preview | A 468 × 300 opaque RGB8 image, top-to-bottom row order, captured through the Vulkan world compositor. A zero-length preview is accepted by the format. |
| State | UTF-8 JSON with map directory, committed tile and facing, total game hours and elapsed milliseconds within the current hour, character data, item transactions, door changes, script state, discovered area IDs and explored town-map pixels |
| CRC-32 | IEEE CRC-32 over the three sections, stored in the header |

Object state carries changed item IDs, original-record or prototype references,
owners, grid slots, equipment slots, stack quantities, drop positions and
merged-stack links. Generated IDs retain the allocator state. Door IDs use
the original map directory, sector and record index. The engine rebuilds
sector caches and GPU resources from the installed data during restoration.

The optional `camera_offset` stores the view center relative to the saved player tile, in projected world pixels. Independent cameras restore that offset at the current zoom. Older slots center on arrival. Continuous follow and the camera controls are user preferences. Script-detached attachments and switched-off actors are saved by original object identity, including one-shot opening conversations. The runtime recreates pending NPC heartbeat timers on map activation.

The optional `scripts` field stores committed global flags and variables and
local state keyed by original object identity and attachment point. Earlier
version 1 files lack this field and initialize globals to zero and locals from
their original attachments. The script state includes the local PC’s quest
records, their timestamps and last-write provenance, and global quest
resolution. The optional `scripts.random` field stores the committed SCR
random stream. Loading resumes the next draw, and older saves without the
field initialize a fresh stream. Rejected transitions leave the committed
stream unchanged. Earlier version 1 files without the quest field retain
their script flags and initialize quests to their new-game defaults. Active
conversations and interpreter temporaries are transient.

Recruitment and waiting belong to the session's `scripts.followers` table, keyed by the original NPC identity. Formation, active orders, scripted recruitment and the last leader level are saved with the relationship. An older save without this table starts with no recruited followers. Items keep their original owner identity across maps. Actor deltas retain damage, fatigue, purchased statistics, unspent points and any advancement scheme override. Missing selections default to No Scheme for the player and the original scheme for NPCs. Earlier manual followers load with No Scheme. Purchase undo histories end on reload. Spell-created followers keep their identities, orders and caster relationship inside the active spell. Ending a control spell releases its orders with the binding.

Writes sync a complete temporary file in the save directory before publishing
it atomically. Loads validate the header, checksum and saved state, rebuild
item and character resources from the mounted VFS, and prepare the destination
before replacing the running session. The destination uses the saved committed
tile. Routes, ordinary movement and attack poses, camera settings and UI panels are
transient. Door changes restore to their settled open or closed state.

The format is native to Arcanum-RS. The save list does not display portraits,
levels or quest summaries.


The Classic package uses CE's `mainmenu_ui.c` in-play button positions,
save/load content rectangles and interface ART IDs 329, 745–748.
The pause labels use `Morph30Font.ART` (327). Slot text uses
`Flare12Font.ART` (229). The confirmation geometry comes from TIG's
`window.c`. Each asset is resolved through the existing VFS.

Version-1 saves also carry manual attribute and vital investments, health damage, all basic and technological skill ranks and training, colleges, degrees, base alignment, cumulative experience and unspent points. Earlier saves retain Haggle, the existing aptitude counters and known abilities. Missing newer fields take their original empty defaults. Loading rebuilds equipped effects from the winning item and rule resources. Consumed crafting components retain stable identities and stay unavailable after a map change or restart. The current sheet visit’s refundable purchases expire when the sheet closes or a game is loaded.

The combat record preserves both `turn_based` and `fast_turn_based`, including the preferred speed while in real time. Older records without the fast flag use ordinary turn-based presentation. The optional `objects.combat` field in version 1 saves stores combat mode, turn order and sides, the active turn and round, AP, weapon cooldowns, selected opponent, projectiles in flight, pending dying events and each original actor's remaining XP. Actors keep health, fatigue, spell effects and map positions in the shared character and magick records. NPC worn equipment and corpse loot use the ordinary item identity and placement records. Saves made before combat support start in exploration. Target-selection gestures, attack poses and diagnostic history are transient. Actor facing, waypoint, selected death sequence, in-progress fall time and corpse decay deadline persist. A settled corpse returns on its final frame. Finite spell callbacks save their remaining animation time independently of the turn clock. Disintegrated actors stay absent and retired items retain their identities.


Partial structural damage, busted state and respawn deadlines are stored per map. Sector objects retain their original record IDs and mobile containers their GUIDs. Item wear, broken appearance, generated junk piles and debris decay timers use the inventory record. Armed devices retain their location, original item and spell number, and absolute game-time deadline. Released grenades retain their destination and remaining flight alongside other combat projectiles. Older saves default to the original object state and an empty device queue.

### M151 stun recovery

Each affected actor’s magick binding stores the Stunned bit, directional ART
ID (`stun`) and remaining animation time (`stun_left`). Load rebuilds the
clip through the VFS. The first update converts an older single-target
Stun deadline using 125 ms per remaining game second. Real time spends
elapsed animation time. Turn-based combat spends three clip lengths per
skipped turn for that actor alone. A summoned impact can finish independently.
The impact callback saves its remaining clip time, including a queued
start delay. RS resumes a partially played flash silently. Once only stun
remains, refresh and load discard stale one-shot attachments, including
those in earlier M151 saves. Neither path repeats the throw or consumption.

## M156 campaign evidence

**SAVE-003 passed native acceptance.** The player recovered the original
`learning schematic` save without migration and confirmed transactions,
training, restocking and subsequent saves and reloads. [Original shop slots
and checksums](KNOWN_ISSUES.md#preserved-campaign-saves) · [Acceptance checkpoints](KNOWN_ISSUES.md#m156-native-checkpoints)

The five additional Esquire saves were written to the isolated store at
`$HOME/.local/share/arcanum-rs/regression-fixtures/m156-playtest/arcanum-rs/saves/<slot>.ars`.
The [campaign index](KNOWN_ISSUES.md#m156-campaign-findings) lists each
embedded name, exact slot, map, tile and whole-file SHA-256. The mine save
is named `nosarahtooneghost`. Use a separate working copy for future replay.

Read-only copies and `SHA256SUMS` are in
`$HOME/.local/share/arcanum-rs/regression-fixtures/post-m156-evidence/`.
Each copy matched the original byte for byte and all five version-1 payloads
passed CRC-32. Verify both sets against the preserved manifest with

```sh
fixtures="$HOME/.local/share/arcanum-rs/regression-fixtures"
(cd "$fixtures/post-m156-evidence" && sha256sum --check SHA256SUMS)
(cd "$fixtures/m156-playtest/arcanum-rs/saves" && sha256sum --check "$fixtures/post-m156-evidence/SHA256SUMS")
```

### Vermillion Station checkpoints for M157

The reported `raethrystrainticket` is stored as **`raethrysticket`**. This
is the new Raethrys save at the ticket counter. Use the embedded name in
Load Game. Both characters are on map 5000 (`arcanum1-024-fixed`), tile
**(62066, 65587)** in Tarant, one tile east of the agent.

| Embedded name | Character and calculated station aptitude | Original slot ID | Whole-file SHA-256 |
|---|---|---|---|
| `raethrysticket` | Raethrys Telvanni · +100 magickal | `000000000000000018f1d428ae6e3249000b666300000000` | `41d62cce3cd0ad4267fd665d4fa63e37d19a26424e153e5a87d3c014a78373ca` |
| `trainticketsesquire` | Esquire · −86 technological | `000000000000000018f1d386a205a148000b5fe30000000b` | `5cc27414c2bf1f683d15d571e7e00e4260395cb592396e94225506d7bc806c23` |

Raethrys’s original is in `$HOME/.local/share/arcanum-rs/saves/<slot>.ars`.
Esquire’s is in the isolated `m156-playtest` store above. The read-only
copies in `post-m156-evidence` passed CRC-32 and byte comparison with their
originals. The separate manifest covers the pair and leaves the original
five-file manifest intact.

```sh
(cd "$HOME/.local/share/arcanum-rs/regression-fixtures/post-m156-evidence" && sha256sum --check SHA256SUMS.railway)
```

**Pre-interaction verification.** The installed station records place the
agent (SCR 2232, `2:4ee615482f5cd4118f1d00a0cc6511c6`) at (62065, 65587)
and the conductor (SCR 2234, `2:4fe615482f5cd4118f1d00a0cc6511c6`) at
(62067, 65565). Neither save lists these NPCs in `scripts.met_npcs` or
stores dialogue locals or replacement attachments for them. Both
therefore start before any recorded conversation with those NPCs. A failed
attempt that committed no state cannot be ruled out. The older
[`vermillion station train fun`](KNOWN_ISSUES.md#preserved-campaign-saves)
records both meetings and dialogue flags 128 for both actors. Retain it
only as historical evidence in `post-m155-evidence`.

**Aptitude basis.** Values are calculated from the saves and installed
rules using [RS character aptitude](../src/content/character.rs). Sector
`68719477705` in `modules/Arcanum.dat` applies −20. Raethrys has 22 saved
magick points plus 3 from race and 4 from background (effects 66 and 341).
Her result of 125 is capped at +100. Esquire’s 12 technological points
give −66 before the sector adjustment. Restoring both worlds confirmed
these aptitudes and effective Persuasion and Haggle levels of zero.

### M157 native checkpoints

The isolated store is `$HOME/.local/share/arcanum-rs/regression-fixtures/m157-playtest/arcanum-rs/saves/`.
The original names identify byte copies of the pre-purchase saves above.
Additional slots are named **M157 - Esquire -** or **M157 - Raethrys Telvanni -**
followed by the stage below. The headless saves have no preview image.

| Stage | Esquire slot ID | Raethrys slot ID |
|---|---|---|
| Before purchase | `000000000000000018f1d386a205a148000b5fe30000000b` | `000000000000000018f1d428ae6e3249000b666300000000` |
| Ashbury purchased | `000000000000000018f1f9c89e54f9e5000bcad300000001` | `000000000000000018f1f9cf6a7c3aad000bcad300000005` |
| Before refund | `000000000000000018f1f9de1b5a6922000bcad300000009` | `000000000000000018f1f9e40da12cdf000bcad30000000d` |
| Refunded | `000000000000000018f1f9de345bd3b2000bcad30000000b` | `000000000000000018f1f9e424dff81c000bcad30000000f` |
| Conductor | `000000000000000018f1f9cf0c75ac9d000bcad300000003` | `000000000000000018f1f9d4abc4787a000bcad300000007` |

**Ashbury purchased** is at the counter after the farewell. **Before refund**
is back at the counter after reconstructing a distant sector and returning.
**Conductor** is a separate branch at (62066, 65566), within talk range
of the front conductor before any recorded meeting. Each paid checkpoint
has two seats for Ashbury, with `gf 2327 = 1` and `gv 1037 = 2`. The
refund clears both. No ticket object is created. The existing script and
gold records carry the transaction without changing the save format.

**17 December 2026.** The player confirmed full native acceptance of the
counter for both characters. Preserve both **Conductor** slots for the
railway milestone. From either checkpoint, follow the reservation check
to “Can we board then?” The player confirmed the [SCR 1748 failure at
statement 18](KNOWN_ISSUES.md#tarant-vermillion-station) in native play.

From the repository, start on Esquire. Use **Load Game** to switch to
`raethrysticket` or any other stage. Use new slots for manual saves.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m157-playtest" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f1d386a205a148000b5fe30000000b
```

| Two regular seats | Before | Paid | Refunded |
|---|---:|---:|---:|
| Esquire | 90,896 | 90,746 | 90,846 |
| Raethrys | 91,589 | 91,439 | 91,539 |

1. Check that the agent offers Ashbury and Blackroot. Cancel at the quote. Reopen and request a refund for that destination. Expect no record and unchanged gold.
2. Reserve two seats. Try the high-complexity answer with Raethrys and the first-class answers with Esquire. Confirm the 150 charge and finish the conversation.
3. Save, restart and reload. Ask to reserve the same route again. The existing reservation should prevent a second charge. Check ownership here, since the pack has no paper ticket.
4. Ask for the other destination's refund first. Then refund the booked route using the change-of-plans response. Expect 100 back once. Finish, save and reload. Confirm there is no further payout. Repeat from the original copy for the other route.

To repeat the [headless tests](../src/content/world/interaction/tests/tickets.rs),
use the same isolated store and UAP install. Setting `ARCANUM_M157_EXPORT=1`
also writes new named slots. Keep it unset for normal tests.

```sh
fixtures="$HOME/.local/share/arcanum-rs/regression-fixtures"
XDG_DATA_HOME="$fixtures/m157-playtest" ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test" \
  cargo test --locked --lib installed_m157 -- --ignored --nocapture --test-threads=2
sha256sum --check --quiet "$fixtures/m157-playtest/SHA256SUMS.originals"
(cd "$fixtures/m157-playtest/arcanum-rs/saves" && sha256sum --check ../../SHA256SUMS.checkpoints)
```

### M158 native checkpoints

**17 December 2026 · Full native acceptance passed.** The player confirmed
opening voice, overhead closing speech, adaptive dimensions, overflow
scrolling, camera input isolation, Escape behavior and the railway regression
controls. [DLG-005, DLG-006 and DLG-011 are closed](BACKLOG_TRIAGE.md#m158-dialogue-presentation-and-text-overflow).

The local `m158-playtest` store contains 18 saves, including byte copies of
`magnus`, `meeting raven evil elf female`, `falcons ache`, `mingoradnoteraven`
and the M157 store. The later Raven save records the clerk's line 96 as
already completed. The three **M158** slots below come from the earlier
`falcons ache` campaign. The [installed replay](../src/content/world/interaction/tests/falcons_ache.rs)
uses prepared map arrivals and the original hand-in, visions and dialogue
effects. The slots precede the relevant speaker interactions.

From the repository, start on Magnus and switch slots in **Load Game**.
Use fresh slots for manual saves. The axe challenge starts combat.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m158-playtest"
XDG_DATA_HOME="$play" XDG_CONFIG_HOME="$play/readable" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
  --windowed --window-size 1280 720 --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f1c70fe6e8dd55000aeba700000000
```

| Load Game | Slot ID | Route |
|---|---|---|
| magnus | `000000000000000018f1c70fe6e8dd55000aeba700000000` | Talk to Magnus outside P. Schuyler & Sons. Say you haven't even met (7), then challenge him to pull out his axe (255). |
| M158 - Raven - Silver Lady | `000000000000000018f204b08cc02ca2000c29da00000003` | Report removing the humans, tell the story, ask about M'in Gorad and where to find her mother (52 → 110 → 281 → 284 → 287 → 290). |
| M158 - Raven - Dark Elves | `000000000000000018f204ba2cfce9c7000c29da00000006` | Discuss her mother's vision of M'in Gorad. Choose the hiding children, ask about the dark name, the differences and Qintarra (52 → 111 → 298 → 319 → 400 → 403 → 406 → 410 → 419). |
| M158 - Hall of Records | `000000000000000018f204bbe65dc9ab000c29da00000008` | From the downstairs entrance (96,93), speak to the clerk at (101,83). Ask about the census, then locating Terwilliger. Wait, insist he was in Tarant, search 50–100 years ago, wait, request the obituary and wait again (2 → 14 → 21 → 54 → 69 → 75 → 80 → 84 → 89 → 76 → 92 → 94). |

**Repeatable native regression checks**

- Hear Magnus's greeting once and his next reply. Check that the closing
  threat stays over Magnus as the camera moves, the response box closes
  and the voice finishes. The information box should remain independent.
- Check Raven's endings “come and find me...” and “picked to play...” and
  the unvoiced clerk's “what a dreadful incident.” Resize and try **[** and
  **]** during playback. Short lines should stay compact. Long lines should
  widen, stay clear of both HUDs and leave the replies accessible.
- Compare `$play/original` at 800×600 with `$play/readable` at larger sizes.
  For forced overflow, replace `$play/readable` with `$play/overflow` and
  use 800×600 on Raven. This isolated profile uses a 40 px speech role.
  Wheel to both ends over the text. Check the gold thumb, final words,
  unchanged responses and continuous audio. Check that only an unconsumed
  wheel event can zoom the world. Try answering before playback finishes.
- In `trainticketsesquire` and `raethrysticket` try both destinations,
  rapid repeat presses and a click outside the replies. Expect an immediate
  switch with no stray movement or extra charge. Use the [counter checks](#m157-native-checkpoints)
  for payment and refund amounts. Use an authored exit during normal play.
  Repeat with `--debug` in place of `--no-debug` for unpaid Escape.

To recheck the store before manual play, run the following from the repository.
The `originals` manifest covers all 503 pre-existing save files, including
other isolated stores. Set `ARCANUM_M158_EXPORT=1` only when intentionally
generating new slots via `provocation_and_hand_in`.
The separate `controls` store contains copies for the single and multiple
speaker regression checks, including the Kerghan return and teller alarm.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m158-playtest"
sha256sum --quiet --check "$play/SHA256SUMS.originals"
(cd "$play/arcanum-rs/saves" && sha256sum --quiet --check ../../SHA256SUMS.checkpoints)
XDG_DATA_HOME="$play" ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test" \
  cargo test --locked --lib -- --ignored --test-threads=2 installed_m158 installed_m157 provocation_and_hand_in
XDG_DATA_HOME="$play" ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test" \
  cargo test --locked --features windowed --bin arcanum-rs -- --ignored --test-threads=2 installed_m158 installed_m157
XDG_DATA_HOME="$play/controls" ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test" \
  cargo test --locked --lib -- --ignored --test-threads=2 installed_bank_robbery_absent installed_bank_robbery_doc installed_kerghan_assignment_returns
```

## M160 Crash Site decisions

The initial store at `~/.local/share/arcanum-rs/regression-fixtures/m160-playtest/arcanum-rs/saves` began with four byte copies and 14 named decision saves without thumbnails. The examples below use the isolated [follow-up copy](#m160-follow-up). Run from the repository root with the windowed release build. This starts just before hand-in with both jobs accepted.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m160-followup"
game="$HOME/Work/arcanum-ce-test"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$game" \
  --windowed --window-size 1280 720 --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f20f41edb07cb6000c791600000009
```

Replace the final ID to start elsewhere, or use Escape → Load Game in the same process. Use **New** for any saves. The tables omit the common display prefix `M160 - ` on generated slots. The four historical names are exact. Fresh controls use Raethrys and Esquire's race, gender, portrait and background with starting attributes and unspent points. They begin after the movie. The cave and house decisions retain level-25 Raethrys. Long journeys between decisions were shortened with area arrivals. These saves do not represent manual playthroughs.

### Arbalah and Brehgo

| Decision | Complete slot | Short check |
|---|---|---|
| Before blessing - both accepted | `000000000000000018f20f41edb07cb6000c791600000009` | Give artifact 5697 for 1,700 XP, then dismiss the farewell for one blessing, Reaction Modifier −3 → +2. Reload this slot and attack instead for a botched 1159 with no curse. |
| After blessing - before attack | `000000000000000018f20f41fed448c6000c79160000000a` | Kill Arbalah. Expect Completed 1159, one unchanged dated blessing, +2 reaction and no curse. Save separately and reload. |
| Report for reward | `000000000000000018f20f442568a008000c79160000000c` | At Brehgo after the blessed kill. Report the death for 1,700 XP (259173 → 260873), release the spirit and check the blessing again. |
| Release after betrayal | `000000000000000018f20f2b257543d1000c791600000000` | At Brehgo after the unblessed kill. Admit Arbalah is dead to release him. The earlier betrayal keeps 1158 Botched. No quest XP. |
| Hear Brehgo | `000000000000000018f20f2bc53d7d88000c791600000001` | The apparition has called out. Talk, decline or accept, and try again. |
| Hear Arbalah | `000000000000000018f20f37e84d5879000c791600000007` | Inside with 1158 accepted. Hear his account or kill him immediately before talking. Expect no curse. |
| Fahrkus | `000000000000000018f20f3e4fad8f6b000c791600000008` | Beside the living owner. Try intimidation, Pick Pocket with Fate or corpse loot. |
| getblessingfromarbalah | `000000000000000018f15fc1ffda321a0008519000000001` | Original M147 hand-in with 1158 already botched. Expect 259173 XP after delivery. |
| b4enteringcrashsitecave | `000000000000000018f15f9b7ad38cd70008519000000000` | Original cave approach if checking apparition onset. |

### Wreck and valley

| Decision | Complete slot | Short check |
|---|---|---|
| Raethrys - Virgil | `000000000000000018f20f32c7c482b4000c791600000003` | Listen for Virgil's opening. Decline, speak again and recruit. Check the ring and 1010. |
| Esquire - Virgil | `000000000000000018f20f4c1c67548a000c791600000010` | Male control for the same opening, including immediate recruitment. |
| Raethrys - Preston | `000000000000000018f20f32f2accef4000c791600000004` | Open the small body beside the starting tile. Check passport and matchbook, Take All, then reopen. |
| crash site gnome corpse | `000000000000000018f13caf2d61e7cf0007c92400000000` | Older campaign at the same body. Try individual pickup. |
| Raethrys - passenger evidence | `000000000000000018f20f330ca8e9b8000c791600000005` | Ring, papers, camera and used note retained for later comparisons. |
| Esquire - aircraft | `000000000000000018f20f42fa35e89c000c79160000000b` | Approach the small plane and ogre. Allow Virgil to catch up for his comment. |
| crashshiteogre | `000000000000000018f13cb39a7904270007c92400000001` | Original M145 pilot. Take the amulet individually or in bulk. Check the eye description and empty corpse. |
| Esquire - shrine | `000000000000000018f20f46d7a1035a000c79160000000e` | Hover over the shrine for the inscription, then continue down the pass with Virgil for his separate comment. |
| Esquire - exit choice | `000000000000000018f20f471748b70b000c79160000000f` | Step down the pass, pause for the approaching agent. Let Virgil speak throughout for peaceful departure. Reload and take over for combat and the second amulet. Continue out of the valley to enable travel. |

**M160 native acceptance passed**, including Preston, the Arbalah/Brehgo outcomes and the four follow-up corrections below. The player also confirmed no curse and retention of an existing blessing in vanilla. These checkpoints remain available for regression testing.

For headless replay use the same `play` and `game` variables. The installed tests leave this store alone by default. Setting `ARCANUM_M160_EXPORT=1` creates named slots with new IDs. Use only a separate isolated XDG root for regeneration. Follow-up tests use the recorded pre-dialogue, exit and native spirit IDs.

```sh
XDG_DATA_HOME="$play" ARCANUM_GAME_DIR="$game" cargo test --locked --lib --features windowed -- \
  --ignored --test-threads=2 installed_m160 installed_crash_site_playtest installed_m145 installed_brehgo installed_arbalah
```

### M160 follow-up

The original playtest store now has the 18 slots above plus six native saves. A second store holds byte copies of all 24 and three new decision points. Use **New** if saving during acceptance. The SHA-256 manifests cover all 74 ordinary originals plus the 24 original playtest files, and the 27 follow-up slots respectively.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m160-followup"
game="$HOME/Work/arcanum-ce-test"
sha256sum --quiet --check "$play/SHA256SUMS.originals"
(cd "$play/arcanum-rs/saves" && sha256sum --quiet --check ../../SHA256SUMS.checkpoints)
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$game" \
  --windowed --window-size 1280 720 --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f20f471748b70b000c79160000000f
```

Use Escape → Load Game between checks or substitute the complete ID in the command. Pausing in the pass helps trigger the agent's greeting. The player confirmed in vanilla that a newly created elf with Dexterity 14 can walk past without dialogue. This is an accepted outcome.

| Follow-up | Slot | Short check |
|---|---|---|
| Esquire - exit choice | `000000000000000018f20f471748b70b000c79160000000f` | Step from (92964,82669) to y82670 and pause. Let the agent approach. Choose “Who are you to ask?”, ask Virgil's advice, insist “I do the talking”, then disturbance → camping → hunting → whatever happens along → insist on hunting. Expect combat without a second greeting. Save and reload. After a kill, Virgil can comment once. |
| World map hint | `000000000000000018f219490d52b511000cbfeb00000002` | Agent already departed. Continue down the pass through (92964,82694) to y82696 or slightly farther. Let Virgil cross. Choose `[begin WorldMap]` for the world page, close and recross. Reload and decline to stay in play. |
| Merik return (superseded) | `000000000000000018f21954501bf30a000cbfeb00000003` | Retained for reproducing the old 86,400 deadline and first-frame problem. Use the [new adjacent slot](#m160-merik-lifecycle) for acceptance. The pre-heartbeat Raethrys - Virgil slot remains `000000000000000018f20f32c7c482b4000c791600000003`. |
| Spirit approach | `000000000000000018f2193faec3d467000cbfeb00000000` | Inside the cave before S2768. Walk from (2087,2018) toward (2068,2001). Look for a plea above Brehgo for about six seconds, then talk. The bottom panel should stay independent. |

#### Native Raethrys Telvanni evidence

All six have Harm (spell 55, college 11 rank 1). The four original M145/M147 copies and the seven derived Arbalah/Brehgo decisions listed above also carry it, at college rank 2. The three fresh Raethrys opening decisions have rank 0. Use the learned slots for the spell tooltip comparison.

The first two native saves already record peaceful departure (f2323) and a consumed hint (f2380). The player called the spirit slot `brehgofloat`. Its saved label is `bregofloat` and it is past the initial plea. Use the earlier decisions above to test first activation.

| Saved label | Complete slot | SHA-256 |
|---|---|---|
| altarpasswordinventory | `000000000000000018f216ee54b9f5cd000ca77200000000` | `5cadd22c96029a3833c8f79c1fced6c7132c9378a0e945fb8ebc5bed22a93e7a` |
| hostile | `000000000000000018f216f82dafb43f000ca77200000001` | `f35fd5430ef44dfa4a6e8b77a3935b8de69dcbd3b1b362f7bd6c8c74bbdd32a1` |
| bregofloat | `000000000000000018f2170b701fd81c000ca77200000002` | `aeb867f67beed8607fc2548d6f665104b832f527bc3b1bd9a304456702909cb8` |
| fahrkus01 | `000000000000000018f21765c4f9d4b8000ca77200000003` | `b7611c30f8c7209a57c7a6f171a0ec3d91a2d051bcb1d0ac2cbdd98315ea6770` |
| fahrkuspaperdoll | `000000000000000018f2176b0eb1ff56000ca77200000004` | `9d9882c74c1c3f6e89a89f9ebd04787aea483cdf0870e450038bcf1a70832f49` |
| arbalah | `000000000000000018f2178127a2509a000ca77200000005` | `60cab82c71bd9f1fdb2be49b7f2e11c8a7cdbcf6053e4e2f22b66f177c349e42` |

Use the follow-up `play` path for the installed M160 suite above. It needs the new native slots. The headless Classic map control also uses the exported World map hint slot.

### M167 live world overview

**Native acceptance granted.** The maintainer manually tested Tarant by
day and night at the desktop resolution of 1920×1080 with Classic UI at
175%. The maintainer accepted the visual presentation and observed zoom
behaviour at 0.25×, 0.5×, 0.75×, 1×, 2× and 3×. The 0.25× overview
remains selectable and experimental. [Scrolling and performance improvements](BACKLOG_TRIAGE.md#m167--live-world-overview-and-fractional-camera-zoom)
are deferred.

The checkpoints, launch commands and checks below remain available for
regression testing.

The six local slots below use the existing save format. They derive from
copies of the M166 arrivals and Schuyler fixtures. Tarant uses the same
player, camera centre and game state at two clock settings. The Caladon
arrival uses the ordinary map loader. No quest edits are required.

| Checkpoint | Slot | Tile | Hour |
|---|---|---|---|
| M167 - Tarant daytime | `000000000000000018f33841d88f23ef0000187800000000` | 62182,65662 | 12 |
| M167 - Tarant nighttime | `000000000000000018f33846b6715a000000187800000001` | 62182,65662 | 23 |
| M167 - Caladon | `000000000000000018f33853a026dead0000187800000002` | 102630,116943 | 23 |
| M167 - Shrouded Hills | `000000000000000018f33859c27e13600000187800000003` | 90236,84209 | 07 |
| M167 - Schuyler basement | `000000000000000018f33861631659e10000187800000004` | 100,94 | 07 |
| M167 - Schuyler combat | `000000000000000018f33864aa1713810000187800000005` | 100,92 | 07 |

Run from the repository root. Start one window at a time. Select another
row with Escape → Load Game, or pass its slot as the third argument.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m167-playtest"
day=000000000000000018f33841d88f23ef0000187800000000
night=000000000000000018f33846b6715a000000187800000001
play_m167() {
  XDG_CONFIG_HOME="$play/$1" XDG_DATA_HOME="$play" \
    ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
    --windowed --window-size 1920 1080 --ui classic --ui-scale 175 \
    --zoom "$2" --no-debug --no-rpc --load-slot "$3"
}
play_m167 original-classic 1 "$day"
# After exiting, try the other profile and initial scales individually.
play_m167 readable-classic 0.25 "$night"
play_m167 original-classic 0.5 "$day"
play_m167 readable-classic 0.75 "$day"
play_m167 original-classic 2 "$night"
play_m167 readable-classic 3 "$night"
```

1. Wheel through all six levels without panning. Check the same street
   under the centre, fixed HUD size, **0** and the HUD reset. Test **Home**,
   **F5**, edges, arrows, WASD, Shift, resize and **[** / **]**.
2. Compare lamps, rails, shadows, roof corners and actor edges at noon and
   night. Pan slowly across sector seams and reverse direction while zooming.
   Check for shimmer, holes, duplicates and stalls. Click a street on the
   held frame and verify the destination when the view catches up.
3. Check door approach and NPC hover in Shrouded Hills. Repeat the
   [M166 map checks](#m166-classic-map-navigation) with the world at 0.25×.
   Check atlas wheel routing, player inset, editing six points and changing
   zoom mid-walk. Verify interruption at the basement trap and check the
   adjacent zombie's combat cursor before attacking. Reload between checks.
4. Repeat with both profiles and the smaller 1280×720 / 125% and
   800×600 / 100% configurations. Capture the full window at 1× and 0.25×
   from the same centre, including the cursor, HUD and profile details.
   For a movement issue include the direction, scale and observed pause.

The ignored `installed_m167_checkpoints` test checks the isolated store.
Only set `ARCANUM_M167_EXPORT=1` to create missing rows from the pre-existing
source copies there. Newly created slots receive new identifiers.

### M166 Classic map navigation

**Native acceptance granted.** The maintainer completed native playtesting
and accepted the observed Classic map interaction and navigation. No further
discrepancies were reported. The [resident sector limit](MAP_UI.md#local-walking)
still applies to very long local routes.

The report did not identify each control or scale tested. Individual
shortcuts, mouse capture across focus changes, button sounds and live
player inset presentation remain unverified separately. The steps below
are available for regression checks.

Use one release window from the repository root. The isolated store
contains a copy of the M165 Esquire checkpoint
and three independent arrivals made from that copy. The commands below
start in the basement. Use Escape → Load Game for the other rows, or set
`slot` to a different ID before launching.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m166-playtest"
profile=original-classic
slot=000000000000000018f299976febe91000002e9a00000006
XDG_CONFIG_HOME="$play/$profile" XDG_DATA_HOME="$play" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
  --windowed --window-size 800 600 --ui classic --ui-scale 100 \
  --no-debug --no-rpc --load-slot "$slot"
```

| Checkpoint | Slot | Manual check |
|---|---|---|
| Schuyler · Esquire | `000000000000000018f299976febe91000002e9a00000006` | Map 5002 (100,94). Open Map. At the initial 800×600 scale, plot about 20 pixels directly right of the red cross. Check the dot, blue dashes and unchanged fog. Travel approaches the trap at (99,94). Detection or firing should stop the walk. Reload before repeating. |
| M166 - Shrouded Hills | `000000000000000018f2e8efcfbfb2810001f1e400000000` | (90236,84209). Plot across the inn doorway toward (90228,84211), up and right. Check the approach, door opening and passage. Give a new move to replace a longer walk. |
| M166 - Tarant | `000000000000000018f2e8f9af2f4f860001f1e400000001` | (62182,65662). Plot six spaced street points and try a seventh. Select a middle dot and right-click. Remove the last dot too. Try a wall, correct the route, then watch the turns in order. |
| M166 - Overland | `000000000000000018f2e9034d994af30001f1e400000002` | (92960,82692). Check the world icon, discovered descriptions, **Z**, **Shift+Z**, plotting and editing. Start a trip, try the top buttons, then stop with Travel. Check that the town and basement cannot depart overland. |

1. Toggle Map three times. Switch both ways with Character, Inventory and
   Logbook, then repeat with **M**, **C**, **I**, **L**. Try the lens,
   **F**, the clock and **Shift+S**. Check sound, hover, pressed art and
   clock progression. Press one button and release on another or change
   focus mid-press. Expect no activation, attack, cast or world movement.
2. Hold the pad in straight and diagonal directions, release outside,
   recenter with its middle and **Home**. Compare drag, wheel, arrows and
   WASD. Drag back to the starting pixel without plotting. Check the four
   map control descriptions. Closing or changing views clears local points.
3. Exit before relaunching with `profile=readable-classic`. Check the
   same targets with window dimensions and requested percentages of
   1280×720 / 125, 1365×813 / 150 and 1920×1080 / 175. If presentation
   differs, capture the whole window with one selected point, the cursor
   over Travel and both HUD bars. Include profile, size and scale.

The ignored `installed_m166_` tests use `ARCANUM_GAME_DIR` pointing to the
installation, the same XDG variables and a single test thread. Set
`ARCANUM_M166_EXPORT=1` only to recreate missing arrival rows in this
isolated store. The Schuyler copy must already be present.

### M165 combat and status feedback

**Native checks pending.** From the repository root, use one optimized
window. The two isolated config directories select Normal difficulty,
floating combat text and the named typography preset. The personal config
and save store are untouched.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m165-playtest"
game="$HOME/Work/arcanum-ce-test"
profile=original-classic
slot=000000000000000018f29970fecaf91900002e9a00000000
XDG_CONFIG_HOME="$play/$profile" XDG_DATA_HOME="$play" \
  ./target/release/arcanum-rs play "$game" --windowed --window-size 800 600 \
  --ui classic --ui-scale 100 --no-debug --no-rpc --load-slot "$slot"
```

Use Escape → Load Game to switch rows. For Readable Classic, exit, set
`profile=readable-classic`, and repeat the launch with `1280 720` and
`--ui-scale 125` or `1920 1080` and `--ui-scale 175`. Check the hit areas
again after changing scale with `[` and `]`. Use a new slot for manual
save/restart checks. Leave the checkpoints intact.

| Checkpoint | Slot | Expected result |
|---|---|---|
| Expert melee | `000000000000000018f2abb5d511095b0000f61300000000` | Schuyler, Esquire (100,92). Turn-based combat, unarmed. Hover the adjacent Zombie at (99,92) for **125%**. Equip the Repeater Rifle for **119%** with the light icon. |
| Equipment | `000000000000000018f29970fecaf91900002e9a00000000` | Attack 7, Defense 30. DX 7 green, PE 9 red, IN 10 white. |
| Wine and gloves | `000000000000000018f299712225843c00002e9a00000002` | ST 9 and CN 6 green, DX 6 white, IN 7, PE 8 and CH 5 red. |
| Strong Poison | `000000000000000018f29971087b362500002e9a00000001` | 218, ST 6 and DX 4 red, 26 max HP. Use Cure Poison promptly for 138, ST 7, DX 5, max HP 28. |
| Schuyler · Raethrys | `000000000000000018f29979ee08718200002e9a00000003` | Map 5002, (100,94) → (99,94). PR 40%, observed 012, HP 90/92. |
| Schuyler · Esquire | `000000000000000018f299976febe91000002e9a00000006` | Same step. PR 25%, observed 024, HP 46/46. Recovery removes 5 each interval. |
| Active poison · Raethrys | `000000000000000018f2997f11fd507e00002e9a00000004` | Spent trap. 012 before the first pulse. Lose 1 HP every 15 game seconds, clear at 120 with CN 12. |
| Vendigroth · Raethrys | `000000000000000018f2998a26512ebe00002e9a00000005` | Map 5032, (2036,1927) → (2035,1927). ER 0%, observed 90 → 68 HP. |
| Vendigroth · Esquire | `000000000000000018f299a277656f2f00002e9a00000007` | Same step. ER 10%, observed 46 → 24 HP. The two saves draw different raw rolls. |
| Entangle control | `000000000000000018f17a71de1c60ba00093cfc00000000` | Original M150 `entangle?`, map 5003. Walk from (107,99) to (104,108). Spell 51 stops walking and distant Use for two 80-game-second intervals. Check movement after expiry. |

1. In Equipment, hover each illustration and each total. Look for large
   inward-aligned white numbers, red sword or blue shield highlight and
   two aligned columns. Expect 25% Base To Hit, 1–7 physical, 1–3 fatigue,
   10–35 poison and zero fire and electricity. Defense gives AC 18,
   DR 26%, magick 0, electrical 20%, fire 5% and poison 25%. Remove
   shield and armor for Defense 16. With helmet and gloves still on,
   unarmed and Short Bow give Attack 4, Revolver 5. Equip the sword
   again for 7. Check a follower's own values from the party equipment view.
2. Remove and replace gloves (DX 6 → 7) and helmet (PE 10 → 9). Hold
   Shift while dropping Wine on the Use hand. Compare with the Wine slot.
   The opposed DX changes cancel. After 2,880 game seconds or one hour
   of rest, check the original gear colors. Use the same Shift gesture for
   Cure Poison. A 218 dose causes 2 damage per pulse and 138 causes 1.
3. Each pre-trap step is **one tile up and right** from the feet, 40 px
   right and 20 px up at world zoom 1. If detection stops movement,
   step again to trigger, or try Disarm Traps and reload to compare.
   The poison hit should flash around the actor, play the poison notification
   and show the skull and absorbed amount with the cursor over empty ground.
   Look for a yellow-green vial, white shadowed counter and independently
   falling HP. Save to a new slot and restart while poisoned. Check that the
   receipt does not replay and the vial turns red when the counter disappears.
4. Expect the electrical arc, crack, HP loss and ordinary red vial. No
   poison should appear. Re-cross a spent tile after reloading or returning.
   The table records direct headless walks. Changes to movement, detection
   or combat can change the roll. A raw 30 costs 30 HP at 0% ER and 27 at 10%.
5. In Expert melee, hover the Zombie one tile up and right without attacking.
   Expect a centered white “To Hit:” above 125% in the red bullseye. With
   the rifle, 119% moves to the top and the bulb appears below. Switch
   back to clear it. The original Schuyler · Esquire slot also gives
   119% at (99,92) and 105% at (100,86) with the rifle in combat mode.
   The vanilla 127% reference uses a different attacker.
6. Check both profiles at 800×600 and 1280×720. The HP and fatigue
   digits sit on solid black inside the brass frames. Watch a pulse
   and spend fatigue, then recover. Check that the old digits disappear
   and that poison has no black panel over the vial.

**Provenance.** The [fixture test](../src/content/world/interaction/tests/combat_feedback.rs)
uses fresh Crash Site Esquire for Equipment, Wine and gloves, and Strong
Poison. Equipment grants
8071, 8200, 10113, 6117, 6053, 6058, 8070 and 8111. Wine consumes 10113.
Strong Poison grants 10095 and 10097 and consumes 10095. The trap rows
relocate copies of M163 Raethrys `000000000000000018f256897697d2d0000e739f00000000`
and Esquire `000000000000000018f2569a7c7cf4b8000e739f00000001` through the
map transition path, reset camera offset and preserve the campaign loadouts.
Active poison follows an actual walk. Those two source copies and the M150
control are byte copies. The derived slots have no screenshot thumbnails.

Expert melee derives from Schuyler · Esquire. It moves the player two
tiles to (100,92), arranges the pack, stows rifle 6065, sets Melee to
five ranks, trains through Expert and enters turn-based combat. To clear
pack space it leaves 15085, 14099, two 14083, 7061, 6102, 14100, 8069
and 6101 on the floor at the player's feet. Only this copy has those changes.

### M164 Classic feedback

**Closed · Native visual acceptance granted.** The maintainer accepted the
implemented M164 scope, including both intentional RS enhancements. The
open spell selector shows a floating preview. During targeting the lower
window retains the selected learned spell's information.

The checkpoints below are a regression guide. Acceptance applies to the
milestone as a whole and does not establish a native run of every case.
For a retest, launch one optimized window from the repository root with
the isolated store. Change the slot or use
Escape → Load Game to switch checkpoints. Choose **New** before testing
overwrite and replace only that new test slot.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m164-playtest"
game="$HOME/Work/arcanum-ce-test"
slot=000000000000000018f216ee54b9f5cd000ca77200000000
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$game" \
  --windowed --window-size 1280 720 --ui classic --no-debug --no-rpc --load-slot "$slot"
```

| Checkpoint | Slot | Visual check |
|---|---|---|
| altarpasswordinventory | `000000000000000018f216ee54b9f5cd000ca77200000000` | Hover Preston's passport, matchbook and ring. Expect red emblem and script text for passport and ring, name and weight for matchbook. Close inventory and hover the shrine for the inscription and separate speech. Hover Harm in slot 1. |
| arbalah | `000000000000000018f2178127a2509a000ca77200000005` | Return the artifact and finish the conversation (DLG replies 9, 261). Look for the blessing emblem, grant heading and description. Hover Harm and check replacement after three seconds. |
| getblessingfromarbalah | `000000000000000018f15fc1ffda321a0008519000000001` | Repeat the hand-in and farewell using the M147 control. |
| M164 - Scout and spells | `000000000000000018f276d5c312eb24000f835100000000` | Hover the adjacent Kite Scout with bow and then without it. Check the bullseye, percentage, penalties and clearing off target and out of combat. Use Options for ordinary turn-based, fast turn-based and real-time. Compare slots 1–6 with the spell selector. |
| M160 - World map hint | `000000000000000018f219490d52b511000cbfeb00000002` | Walk south to the exit near (92964,82696) and accept Virgil's map response. Move across the map, pan, zoom and change views. Check both gold rims, replacement of digits and centered location descriptions. |
| M152 walltest | `000000000000000018f1ac51575e9ac2000a14d600000000` | Check the learned quickbar and Molotov item separately. Try targeting and cancelling. |

Five slots are copies. The Scout control places a fresh Raethrys beside a
resident Scout and uses developer grants for all colleges, a bow and 20 arrows.
The six bindings are Harm, Minor Healing, Strength of Earth, Fireflash, Orcish
Champion and Unlocking Cantrip. No hit percentage is fixed. Compare the red
Harm symbol, WP 6, fatigue 5 and damage description with the maintained cost
and interval on Strength of Earth. Switch quickly between fields, open and
close dialogue, inventory, journal and map, and check drag cancellation.
Try both typography presets at 800×600, 1280×720, 1920×1080 and a custom
size, adjusting UI scale with `[` and `]`. Compare with the
[external M160 references](KNOWN_ISSUES.md#classic-hud-feedback-and-tooltips).

#### Sheet, targeting and save retest

1. In **altarpasswordinventory**, hover and select Harm with the first
   quickbar slot, then repeat with **1**. Move over terrain, a target and
   back to terrain. The lower window should regain Harm. Cancel and check
   an ordinary hover. In **M164 - Scout and spells**, switch from Harm to
   Fireflash with **4**. Check cancellation, a rejected target and completion.
   The floating preview belongs only to the open selector. Persistent
   selected-spell details are the second intentional RS enhancement.
2. Press **C**. Check the yellow name above Level, then inspect Virgil and
   return to Raethrys. Pause over the fields, category buttons, skill names,
   gauges and investment controls. A hover must neither switch pages nor
   spend points. Compare all four illustrations and the red requirement.
   The automated maximum-Bow control uses an in-memory character only.
3. Compare Healing Salve and Molotov Cocktail. Both show Novice and
   Minimum IN 5, with distinct text. Check learned Harm, unlearned Disarm,
   higher locked entries and their adjacent names. Move off each row and
   close the sheet. No previous emblem should remain.
4. In Save Game and Load Game, switch between **arbalah** (Raethrys
   Telvanni, level 2, Arbalah's House, 1/5/1885 08:00:08), **M160 - World
   map hint** (Esquire, level 1, no thumbnail) and **getblessingfromarbalah**
   (level 25, story stage 5). Check the portrait, name, clock, area, story
   and info toggle. The vanilla 23:52:46 image uses a different playthrough
   and time. The **New** row must clear the previous identity.
5. Save as **New**, overwrite that test save and reload it. Then use **F7**
   and **F8**. Check one red exclamation and the appropriate localized
   confirmation for about three seconds. Compare a load from the title
   screen too. F8 uses the newest save, which can be a named slot.

The save format is unchanged. Listing reads headers and metadata only.
Selection validates one snapshot through the normal checksum and state
reader. The menu retains its display fields and preview, without entering
the world. The player name, portrait, level, clock phase, map, tile and
script story state belong to that slot. The calendar uses game time and
the installed start year. CE's main-map area lookup uses the saved tile.
Other maps use their assigned area. The story is the matching entry from
`mes/storystate.mes`. Missing text or portraits leave the corresponding
field empty. The save timestamp has no role in the displayed date.

The local `SHA256SUMS` covers the six playtest slots relative to
`$play/arcanum-rs/saves`. `protected.sha256` records source files separately.
The installed `installed_m164_` tests use `XDG_DATA_HOME="$play"` and
`ARCANUM_GAME_DIR="$game"`. They do not export slots by default.

The installed controls verified both hand-ins, the examination scripts, the
Scout reload and melee/ranged hover in all three modes. The Classic tests
checked both typography profiles at 800×600, 1280×720, 1365×813, 1920×1080
and 1027×711. Offscreen Vulkan captures on Intel HD 520 include the 800 and
1280 HUD comparisons. At 1280×720 the coordinate test compared the composite
with and without labels and found changes only inside the two dark wells.

The follow-up controls `installed_m164_sheet_hints_and_targeting` and
`installed_m164_selected_save_information` exercise both typography profiles.
They covered the 16 skills, maximum Bow, all 56 degree and 80 spell rows,
player and follower names, disabled entries, selection changes and error
replacement. Vulkan comparisons include Harm, Disarm, Dodge, Healing Salve,
the save confirmation and the information panel. The panel test switches
between Raethrys and Esquire and verifies story stages 0 and 5, preview
toggling and the empty New row. Portable save checks use a temporary store
for creation, overwrite, quicksave, reload and damaged files.

M164 validation passed 21 installed checks and the portable suites
(359 default and 409 windowed tests). Formatting, strict all-target,
all-feature Clippy, both optimized Linux builds and the protected save
and resource integrity checks passed.

### M160 Merik lifecycle

**Native acceptance passed.** Use this separate store for SAVE-001. Load **M160 - Merik - near**. Raethrys is at (92958,82632), one tile beside Merik after two returns. Expect the body already lying down on the first frame, hover and empty loot available, no new fall or sound. Save as **New** and reload. For a short return, step into the Crash Site cave and come back before the next afternoon. No long journey or earlier quest replay is necessary.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m160-merik"
game="$HOME/Work/arcanum-ce-test"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$game" \
  --windowed --window-size 1280 720 --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f21cd5d3685b2b000cf88200000000
```

The store has four byte copies (Raethrys - Virgil, the superseded Merik return and the two player saves below) plus one new slot. `SHA256SUMS.followup` covers all 29 source files. `SHA256SUMS.checkpoints` covers these five slots. Preserve both older timers as evidence.

| Label | Slot | SHA-256 |
|---|---|---|
| merik return | `000000000000000018f21bb147ed8bf5000ce90d00000000` | `6fab0570be19d9d913e47c8df1c827fbd5727d3ef29ef34364903b5128a934e0` |
| merikreturn2 | `000000000000000018f21bd472f75ceb000ce9a700000000` | `0f4c51b0fea73ee07fee89e8c1dd7f12298af2130d2f18e87b96056129bedf61` |
| M160 - Merik - near | `000000000000000018f21cd5d3685b2b000cf88200000000` | `83b6eead139b0e51b9d6aca605ac8ab67b7dc170d315b3fcb0ac67a3ee3b56bd` |

#### Installed lifecycle trace

The [regression](../src/content/world/interaction/tests/crash_site/passenger.rs) follows `2:8e0bbc5e56b7a9459a0f482eda09f693`, prototype 17232, (92957,82632), sector 86637544876. Each arrival prepares a new WorldStream, transfers campaign state and resolves poses before the first combat tick. The two short trips use selected destinations to isolate reconstruction. The player slots separately use atlas area 2, the installed route and the journey clock, without random encounters. The table shows game seconds and the serialized last AI sector timestamp. Actor changes live under the GUID in `objects.magick.actors` independently of the sector cache.

| Boundary | Second | Sector active / last AI | Actor, pose and deadline |
|---|---:|---|---|
| Fresh Raethrys | 54000 | yes / absent | 26 HP, standing `hmmcdxaa.art`, outside viewport, no death record |
| Initial heartbeat | 54000 | yes / 54000 | S1787 once, HP −31972, animation 7 frame 0, saved fall age 0, one sound 141, due 140400 |
| Walk to body | 54244 | yes / 54244 | Final `hmmcdxah.art` frame 10 of 0–10, drawn, empty loot, no pending fall |
| Leave for 5078 and return | 54244 | no → yes / 54244 | No resident or pose while away. Same dead record, immediately pickable final frame on return |
| Leave for (92960,83232) and return on 5000 | 54304 | no → yes / 54304 | Same result even with the same map name |
| Save and fresh-process load | 54364 | yes / 54364 | Final frame before simulation, no sound, no new heartbeat |
| Last second before expiry | 140399 | yes / 140399 | Same body, deadline unchanged |
| Expiry and another fresh load | 140400 | yes / 140400 | Decayed, deadline cleared, no resident, pose, replay or pending removal |

Until decay the death record holds damage 32000, `dead=true`, animation 7 and deadline 140400. Original flags remain 0x4030 with no hidden or OFF override. S1787 starts with zero local flags and counters. No local override or detach is serialized, f2356 stays clear and there is no Dying attachment. XP stays at zero. The [CE interval](SCR_COVERAGE.md#m160-actor-location-and-vicinity) is the automated reference. Vanilla disappearance is confirmed, exact timing unknown.

The old fixture started the timer at zero. Its descendant `merik return` advances 75741 → 100941 in seven route steps. The first due check after arrival removes the overdue body (deadline 86400). `merikreturn2` advances 83086 → 119086 in ten steps and retains the corpse (deadline 140400). Neither return executes S1787 again.

```sh
sha256sum --quiet --check "$play/SHA256SUMS.followup"
(cd "$play/arcanum-rs/saves" && sha256sum --quiet --check ../../SHA256SUMS.checkpoints)
XDG_DATA_HOME="$play" ARCANUM_GAME_DIR="$game" cargo test --locked -j 2 --lib --features windowed -- \
  --ignored --test-threads=2 --nocapture installed_m160_passenger_activation installed_m160_merik_
```

## M161 Shrouded Hills

The initial store had six unmodified copies and 19 prepared decisions. Keep it as evidence, including the five subsequent native saves. The [two retest slots](#m161-final-native-retest) passed native acceptance. No console or RPC is needed.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m161-playtest"
game="$HOME/Work/arcanum-ce-test"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$game" \
  --windowed --window-size 1280 720 --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f1d25d8ea70edf000b5fe300000001
```

Replace the final argument with a full slot ID below. Prepared names have the prefix `M161 - `. Arrivals shorten travel, retaining the control's inventory, quest decisions and party. The two post-deed mine decisions begin **before** the completion heartbeat. Loading one is sufficient to check the ore without traveling from either town.

| Mine decision | Slot ID | Native check |
|---|---|---|
| nosarahtooneghost | `000000000000000018f1d25d8ea70edf000b5fe300000001` | At (120,91) look four tiles north. Hover and click the translucent Bessie at (120,87). Expect the “Sarah, my dear Sarah” overhead line again on repeat. |
| Tell Percival | `000000000000000018f221367d3db2d1000d2cfc00000000` | Report speaking to his mother and ask about Sarah. The boot is in the pack. |
| Hear Sarah | `000000000000000018f221399db081ae000d2cfc00000001` | Ask her account and agree to recover the deed. |
| Stanton | `000000000000000018f2213d42696120000d2cfc00000002` | Allow his heartbeat, then ask for the deed. This control can pay 350g. |
| Give Percival deed | `000000000000000018f221fa19a87324000d38fd00000003` | Give it to Percival and press for payment. Expect +500g, 1152 complete, 1163 botched. |
| Mine after 2636 | `000000000000000018f221fb9a8f4773000d38fd00000004` | Percival route. Bessie leaves three pure ore objects. Save and reload, check no new batch. |
| Give Sarah deed | `000000000000000018f22204ca30cf4d000d38fd00000005` | Return it to Sarah for the sword and completion of both claims. |
| Mine after 2635 | `000000000000000018f222064e7a30bc000d38fd00000006` | Sarah route. Same departure and ore. |
| ptone | `000000000000000018f1d24ac7f66d0d000b5fe300000000` | Optional original pre-offer control. Ask Percival about the problem. |

The historical mine pack has insufficient contiguous space. In the prepared report and later branches three bulky items were dropped on the mine floor before taking original boot `2:b1014c5fcefad3118f1d00e02920220c` from the can at (115,85). Nothing was removed from the historical copy. The two sibling branches share the same 350g purchase.

| Inn and bridge decision | Slot ID | Native check |
|---|---|---|
| Inn room | `000000000000000018f2211a239663ac000d2b2900000001` | Flags 2301–03 clear. Walk from (90236,84209) into the room toward (90228,84211) with Virgil following. Watch him cross the doorway. Expect voiced “Good god! What's happened here?” once, then a note hint on reentry before pickup. |
| JoachimsNoteToVirgil | `000000000000000018f1ce0b24ba7175000b220d00000001` | Use the carried note without moving. Read Joachim's letter, close it and wait about 20 unpaused seconds for one “Sorry to interrupt” conversation. |
| Virgil pending | `000000000000000018f22157d3c26386000d2f5300000001` | Already read. Let the saved delay finish, talk, then reread. No second conversation. |
| shrouded hills can't read virgils note | `000000000000000018f1cdf8e1458cbf000b220d00000000` | Alternate original reader reproduction. Both old slots have 2303 set. |
| William | `000000000000000018f22272d80866dc000d413c00000000` | Stand near the impersonator through a heartbeat. Ask about the ring and keep it or accept his offer. Walking past can miss the encounter. |
| Bridge ambush | `000000000000000018f2227557b70659000d413c00000002` | Beyond the trigger with the ring retained. Wait for the second agent, refuse him, then look for the Zephyr orders and amulet after combat. |
| payluka | `000000000000000018f1d367528f57c2000b5fe30000000a` | Original toll control. Paying 1000g gives a key and leaves the crew in place. |
| Bluff Lukan | `000000000000000018f222172eec0e20000d3b6b00000000` | Persuasion variant. Apologize, flatter him and pose as Underground authority. Expect 200g, a key, one Fate Point and his departure. |
| Last materials | `000000000000000018f2227373b32956000d413c00000001` | Break the last intact pile beside the other two. Check the completion message. |
| Report sabotage | `000000000000000018f22275f575b7c7000d413c00000003` | Report to Lukan for the key and ask about the Thieves Underground. |

| Other decisions | Slot ID | Native check |
|---|---|---|
| Control box | `000000000000000018f222297bc73f27000d3b6b00000003` | Jongle's job accepted. Destroy the controller, leave with Hervor alive and allow three unpaused minutes for word to reach Owens. |
| Dolan | `000000000000000018f2222f7f779444000d3b6b00000005` | Ask Charles for Jongle's packet. No other Dernholm job required. |
| Repair first | `000000000000000018f22239ba29bfa4000d3b6b00000006` | Before any accusation, apologize to Owens and offer the sprocket for 100g. Jongle refuses further work when revisited. |
| Protect Doc | `000000000000000018f222564be782e9000d3ee000000003` | Raethrys has exposed Jacob and joined Doc outside. Enter the bank and check all three robbers and Doc participate. |
| riztezze test 02 | `000000000000000018f1d301b9ff7f00000b5fe300000007` | Choose the boot or camera. Only the chosen object should leave the pack. |
| Sogg | `000000000000000018f2225c3f4257b8000d3ee000000004` | Effective CH9 after the CH8 refusal. Ask him to join. Virgil remains. |

**Integrity.** The paths below are relative to `$HOME/.local/share/arcanum-rs`. The two inn sources are in `saves/`. The mine pair, payluka and riztezze test 02 are in `regression-fixtures/m156-playtest/arcanum-rs/saves/`. The evidence copy of the ghost save matches. The replay store contains the automated inputs. All 136 protected files matched their pre-run SHA-256 hashes. The playtest manifest covers all 25 slots and has SHA-256 `53fabc6801c4ee7f9a402263b5728c81c1e8b84064713af8b544b2641d869a41`.

The game installation was accessed read-only. The resource manifest covers 6,238 files and was recorded and verified **after** testing. Its SHA-256 is `4c1d8403e1b127aeb49325d7a866e57c1d3b7f41143876e1da5d05d7cee908e7`. It serves as a baseline for subsequent checks.

```sh
replay="$HOME/.local/share/arcanum-rs/regression-fixtures/m161-replay"
sha256sum --quiet --check "$replay/originals.sha256"
(cd "$play/arcanum-rs/saves" && sha256sum --quiet --check ../../SHA256SUMS)
(cd "$game" && sha256sum --quiet --check "$replay/resources.sha256")
XDG_DATA_HOME="$replay" ARCANUM_GAME_DIR="$game" cargo test --locked -j 2 --lib -- \
  --ignored --test-threads=2 installed_m161_
```

## M161 final native retest

[Merged PR 168](https://github.com/xi-void/arcanum-rs/pull/168) records all native checks passed, including Bessie's hover color and Hervor's response to attacking the control box. These two unchanged slots remain available in the same isolated store. Save to **New** if checking persistence.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m161-followup"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
  --windowed --window-size 1280 720 --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f1d25d8ea70edf000b5fe300000001
```

1. **nosarahtooneghost** · `000000000000000018f1d25d8ea70edf000b5fe300000001`. Move the pointer on and off Bessie near (120,87). Her body should stay near-black and equally translucent as she moves. The cursor should still identify her. Click for the Sarah line.
2. **M161 - Control box** · `000000000000000018f222297bc73f27000d3b6b00000003`. Use Escape → Load Game, or substitute this ID above. Enter fast turn-based combat. Ctrl + left-click the box once per shot and let each impact resolve. Expect 2 AP per shot, overhead warnings and a hostile Hervor on the fifth witnessed hit in this save. The box should still be intact. A hit that destroys it provokes him immediately. No need to finish the fight or report back.

SHA-256 for the mine and control box respectively is `a75e3d0b450e2f0cbde669421a17a56c69375915b3ad03a28f473e3adbc3299e` and `6214121af546826cbf412df641ccd253916d1a3906c75d6b094dce9c31f3fb10`. The automated copies in `m161-replay` match these slots. The [original follow-up manifests](#m161-native-follow-up) still apply.

After the optimized windowed build, SHA-256 verification passed for all 6,238 installed resource entries, the 136 original save entries, two M160 controls, 30 initial playtest entries, 11 follow-up slots and the two replay copies. These are manifest counts and may overlap.

## M161 native follow-up

These are the earlier decisions for reference. Run from the repository root. Start in the mine, then use Escape → Load Game or replace the last argument with a full slot ID. Save to **New**. These are isolated copies.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m161-followup"
game="$HOME/Work/arcanum-ce-test"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$game" \
  --windowed --window-size 1280 720 --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f1d25d8ea70edf000b5fe300000001
```

| Embedded name | Slot ID | Short check |
|---|---|---|
| nosarahtooneghost | `000000000000000018f1d25d8ea70edf000b5fe300000001` | Near (120,87) look for a nearly black translucent figure. Wait through several AI ticks for walking, then hover and talk for the Sarah line. |
| bessiemolotov | `000000000000000018f22797301420e8000d61e600000002` | Bessie starts at (118,85) in this save. Throw a Molotov at nearby ground, avoiding the PC. No shove, retaliation or interruption of wandering. Talk again. |
| fastturnbasedcanrunaroundnormallz | `000000000000000018f226fde1f9c5fa000d61e600000000` | Already armed with no enemy. In fast TB click a few tiles away. Expect AP movement without running frames. End turn to refresh. Exit combat to walk freely. |
| M161 - Control box | `000000000000000018f222297bc73f27000d3b6b00000003` | Enter fast TB, then Ctrl + left-click the temple control box. Each firearm order costs 2 AP. No automatic repeat. Compare ordinary TB if desired. |
| shrouded hills herbalist | `000000000000000018f1ce36a79dafe3000b220d00000002` | First contact with Gaylin, 1160 Unknown. Use the work route below. |
| gaylinnoquestnotfound | `000000000000000018f22811f343bb32000d65b400000000` | Request already recorded. Ask for Expert Heal. Expect a skill refusal, then normal conversation. |
| M161 - Expert Heal | `000000000000000018f228f9f4aab13c000d7c9600000000` | Qualified copy. Pay 500g, finish the dialogue and reload a new save. Expert should remain. |
| M161 - Bluff Lukan | `000000000000000018f222172eec0e20000d3b6b00000000` | Talk to Lukan using the sequence below. He walks away and gives the key. Use the gate. |
| ristezzeloop | `000000000000000018f227696c7cc37b000d61e600000001` | Optional authored cycle. Ask about initials and metal, then select the goodbye. |
| ristezzeringagain | `000000000000000018f227bf7ca9a9f3000d61e600000003` | Optional retained ring after boot hand-in. Information remains, the exchange is closed. |
| M161 - Myrth | `000000000000000018f2291ba025db28000d7e9900000000` | Optional later control. Raethrys after Loghaire at story 8, two tiles from the elf in his house. No need to pursue any Stillwater quests. |

**Gaylin.** Choose “I am looking for work. Do you require assistance with anything?” → “Yes.” → “Where do you think it may be?” → goodbye (28, 116, 120, 128). Her request is recorded as **Mentioned** when she describes N’Tala. The work question disappears. For training choose “Can you train me to be an Expert healer?” In the qualified copy choose “It is. Here. Can we begin immediately?” → “Thank you.” → goodbye (26, 103, 109, 90). The copy increases Heal investment by two points and retains the original Apprentice rank.

**Lukan.** This copy of `payluka` has two Persuasion points invested, meets the effective Persuasion 4 and speech Intelligence 5 checks, and starts before either bridge assignment. No prior Underground introduction is needed. The opening repairs his low reaction. Pick these visible replies in order. Numbers are D1041 line IDs, not hotkeys.

| Step | Reply |
|---|---|
| 1 · 5 | What have I done to offend? Allow me to make amends... |
| 2 · 384 | Great Lukan! Prince of Thieves! Accept my humblest apologies! |
| 3 · 389 | Thank you SO much. May I ask you something? |
| 4 · 28 | I need to cross this bridge, Lukan. |
| 5 · 90 | Hmmm. I may be able to persuade you otherwise... |
| 6 · 152 | Uhhh...I'm a thief as well. We share a common bond. |
| 7 · 157 | This is my disguise. I'm posing as an outlander... |
| 8 · 164 | The word gets around...you know how it is... |
| 9 · 171 | Yeessss...Thieves Underground. Right. They sent me here. |
| 10 · 176 | Tarant's, of course. We're the best informed of them all. |
| 11 · 181 | Believe me, your TERRORIZING here hasn't gone unnoticed... |
| 12 · 189 | Yes. Actually, that's the reason I'm here... |
| 13 · 193 | Hmmm. I'm not so sure... |
| 14 · 200 | Okay, Lukan. I believe you. But we do have a situation here. |
| 15 · 206 | Yes, there might be a possibility. There are reparations... |
| 16 · 212 | That sounds fair. Let's call it 200 gold pieces. |
| 17 · 217 | This money will go a long way towards clearing your name... |
| 18 · 223 | Take your time...but I don't want to see you here if I return. |
| 19 · 229 | Thank you...I think. Good day, Lukan. |

Lukan pays **you** 200g. Check +800 XP, +1 Fate Point and the gate key. The leaf at (90099,84189) stays closed until used. His party changes standpoints. This does not complete an unaccepted Owens assignment.

**Provenance.** The five new native saves and the two prepared bridge and temple slots came from `m161-playtest/arcanum-rs/saves`. The name fragment `canrunaroundnormallz` matches the longer embedded name above. No second embedded `no sarahtooneghost` was found in the regular or fixture stores. The unspaced name has the same ID and bytes in the original M156 playtest, evidence and M161 copies. The pre-offer herbalist is a regular save. The Myrth copy uses `stillwater elf` (`000000000000000018ef9bbd07af707a0000e79b00000002`) with a shortened arrival, preserving story and actor state.

The local `protected.sha256` records all 30 source slots from the initial native store (manifest SHA-256 `33165239add7105413d743c7c3aef585f9a5212a6406c1b97b914ff73c3e2bae`). The 11 follow-up slots are listed in `SHA256SUMS` (manifest SHA-256 `2009f40927ee614e328d9e9f21e113b5aaba2fdc38d8911529946553c884c711`). The automated replay store remains separate.

After both release builds, the 30 native sources, 136 previously protected slots, two additional M160 controls, 11 follow-up copies and 6,238 installed files all matched their SHA-256 manifests.

```sh
replay="$HOME/.local/share/arcanum-rs/regression-fixtures/m161-replay"
sha256sum --quiet --check "$play/protected.sha256" "$replay/originals.sha256" "$replay/m160-controls.sha256"
(cd "$play/arcanum-rs/saves" && sha256sum --quiet --check ../../SHA256SUMS)
(cd "$game" && sha256sum --quiet --check "$replay/resources.sha256")
XDG_DATA_HOME="$replay" ARCANUM_GAME_DIR="$game" cargo test --locked -j 2 --lib -- \
  --ignored --test-threads=2 installed_m161r_
```

## M162 Gladys playtest

**Native acceptance passed.** The player confirmed peaceful reconciliation, negotiating a fee, pickpocketing, insulting Archibald, hostile acquisition and Gladys's rejection after being told of Archibald's death. Raethrys's **Sold Your Soul** background continued to restrict her effective alignment as expected. The raw rewards below can therefore differ from the change shown on her character sheet.

**Start with M162 - Nominal fee** for the shortest peaceful check. Raethrys is beside Archibald after hearing Bernard's full story. Choose the [second Archibald conversation](#m162-peaceful-responses) below. For ordinary reconciliation, take the free option even though this character also qualifies for payment.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m162-playtest"
game="$HOME/Work/arcanum-ce-test"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$game" \
  --windowed --window-size 1280 720 --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f2532c1f8079c3000e53dc00000000
```

Use Escape → Load Game or replace the slot ID. Save to **New**. The store is isolated from ordinary saves. All three speakers are on map 5000. The prepared dock scenes move the PC directly beside Archibald. Virgil remains a follower and may still be near Gladys. No quest state, reaction, flags or item ownership were assigned during preparation.

| Checkpoint | Slot ID | Decision |
|---|---|---|
| gladysesquire | `000000000000000018f2508710c1d6e9000e366f00000002` | Unchanged copy by Gladys. Start here for the entire quest, including the low-reaction greeting. |
| M162 - First confrontation | `000000000000000018f2537f977f59ba000e53dc00000005` | Esquire beside Archibald before the first conversation. Follow the lead, steal the ring or provoke combat. |
| M162 - Persuasion check | `000000000000000018f25346b25b360f000e53dc00000001` | Esquire after Bernard. Try the attraction line with Persuasion 0, spend his one existing character point on Persuasion, then talk again. The same words now succeed at 4. |
| M162 - Nominal fee | `000000000000000018f2532c1f8079c3000e53dc00000000` | Raethrys after Bernard. Only this prepared build has stat edits. Charisma 8 → 9 and Persuasion investment 0 → 2 give effective 8. Choose free delivery, payment or a waiver. |
| M162 - Tell the truth | `000000000000000018f2536bef5f8316000e53dc00000004` | Raethrys beside Gladys with the ring after killing Archibald. Confess, conceal his death or hold out for payment. |

### M162 peaceful responses

Use **speech Intelligence ≥5** and **effective Persuasion ≥4**. In these controls one invested rank gives 4 with Charisma ≥6. Only the paid offer requires 8 and therefore Charisma ≥9. Neither original starts qualified. There is no alignment or story requirement. Numbers below are DLG line IDs for reference, not menu positions.

| Speaker | Select in order |
|---|---|
| Gladys near (79110,105563) | **161** Is there anything I can help you with? → **11** Please, tell me. Perhaps I could help. → **22** When did you last see the ring? → **81** When did he die? → **92** Who else could I talk to about your son? → **181** How can I find this Archibald? → **191** I will talk to him. Perhaps he knows something. → **49** I will return shortly. |
| Archibald near (79102,105640) | **2** May I ask your name, good sir? → **11** Gladys sent me. She thinks you might know something of a ring? → **61** I can not believe you would be so cruel to an old lady, sir! → **89** All right, I am leaving. |
| Bernard near (79106,105661) | Esquire starts at reaction 38. Choose **4** Please, excuse my presence, sir. I mean no offense. → **54** Goodbye. **Talk to him again.** His reaction is now 41. Raethrys starts at 52 and skips this exchange. |
| Bernard's story | **2** Who are you? → **19** Bernard? Are you the son of Archibald? → **61** Gladys thinks your father might know something about a ring. → **71** What do you mean? → **81** Then why does she say it was stolen? → **91** Have you tried to talk sense into them? → **109** I see. Thank you for your time. If already introduced, start with **8** Can I ask some more questions? → **48** Are you the son of Archibald? |
| **Second Archibald conversation** | **101** No. I had a conversation with your son... → **111** I know what is going on between you and Gladys. → **121** I think Gladys is attracted to you. → **21** She confided in me that she was interested in you. → **33** I'm sure she'd want to show you her..."gratitude". → **42** It would be my pleasure. |
| Gladys | **165** I have found your ring. → **102** Archibald gave it to me, along with his regards. → **131** You should pay him your respects. → **209** Good luck. |

Expect one heirloom, then Completed, **1,600 XP and +70 raw alignment** on return. The second 800 XP comes from 131. Archibald and Gladys thank you on repeat. There is no scripted reunion scene. If Archibald growls and ends the conversation after the attraction reply, you got **122**, the identical failure text at 0–3. Raise Persuasion and retry. If he still opens with his original greeting, check that Bernard reached his answer to 91.

**Fee variation.** Instead of 42 choose “I could be persuaded to, for a nominal fee.” At 8, **51** accepts 50g, **52** declines the offered money for +50 more alignment (total +120), and **53** starts combat. At 4–7, **171** apologizes and takes the ring for free. Alternatively, leave at **179** and return for **102**. The [branch matrix](QUEST_COVERAGE.md#m162-gladys-and-the-family-ring) covers the other outcomes.

### M162 theft, combat and returns

* **Pick Pocket.** From First confrontation, press **F**, reserve critical Pick Pocket and close with Space. Use Pick Pocket on Archibald. Take his worn ring from the equipment view. The guaranteed transfer consumes the Fate Point. Return without speaking to Bernard for the ordinary reward.
* **Combat.** Reload First confrontation. Ask Archibald's name and mention Gladys as above, then **62** “You'll give me the ring, or I will thrash you!” → **81** “You'll be dead before he gets here!” The threat alone gives no ring. Defeat him and open his corpse to take it.
* **Ordinary return.** In Tell the truth or after theft, choose **165 → 101** “Uh, Archibald...gave it to me.” → **261** “Of course, here it is.” → **111**. Expect Completed, 800 XP, +70 raw alignment and no payment. Asking for 50 and relenting (**260 → 141 → 111** instead of **261 → 111**) gives the same result.
* **Botched.** Reload Tell the truth. Confess at **165 → 103** or demand payment at **165 → 101 → 260 → 142**. Both keep the ring and award no quest XP or money. Holding out also costs 50 alignment.

After returning the ring, speak to Gladys again and check for a single reward after saving and reloading. If a response is missing, please capture the full dialogue and the character sheet showing Intelligence, Charisma and Persuasion. Include the slot name and current journal entry. A matching original-game screenshot at the same choice would help isolate any difference.

### M162 source controls

Both controls are fresh for 1003 and 1001, with Virgil following, one Fate Point each, Pick Pocket 0, no heirloom, no rumor 2212 and flags 1001, 1002, 2618–2622 clear. Both have an ordinary 8074 ring. The target has the same prototype but carries name 2801. Attributes are effective ST/DX/CN/BE/IN/PE/WP/CH, alignment is raw. Equipment numbers are serialized prototypes.

| Control | Character and inventory | Journal and location |
|---|---|---|
| gladysraethrys · `000000000000000018f2503bc5c28c7d000e366f00000000` | Raethrys Telvanni, female elf, level 21, 171,264 XP, +100 magick, −65 alignment. 14/21/12/9/8/8/18/8. No unspent points. 91,589g, 48 backpack records, weapon 6115, armor 8114, boots 8073. | (79109,105564), hour 447, story 1. Accepted 1010/1011/1036/1058. Completed 1032/1034/1037/1060. |
| gladysesquire · ID above | Esquire, male human, level 9, 35,345 XP, 66 tech, −70 alignment. 8/18/5/7/11/18/8/7. One unspent point. 93,344g, 57 backpack records, weapon 6065, armor 8064, gauntlets 8198. | (79109,105565), hour 487, story 0. Accepted 1010/1058/1059/1158. Completed 1034. Mentioned 1160. |

SHA-256 of the complete original files, in table order, is `af67f678d87391c02ceb23686922350ce507cd5ea5fbd2c6745d81248b2e7385` and `cb55ad5fd3328b334d05dd3eff068067bb3fd68dc427f493b003d6f0f1a74ca4`. The test store holds byte copies. Other test-only variations use one rank on Raethrys, speech IN 4/5, two ranks capped at 3/7 with CH 5/8, or Esquire with Melee 12 and then CH 10. Esquire's Persuasion purchase spends his own point. Theft uses the existing Fate Point. Combat tests resolve ordinary weapon impacts and Dying callbacks without playing turns manually.

**M162 automated validation.** All 10 installed tests, four earlier controls, 353 default tests and 402 windowed tests passed. Formatting, strict all-target and all-feature Clippy, the optimized Linux windowed build and diff checks passed. After the build, SHA-256 matched for 77 ordinary saves, the walkthrough, four isolated inputs, all five player checkpoints, the earlier protected manifests and 6,238 installed files. The playtest manifest's SHA-256 is `45c45952fb0d6fc26b13855cc7be7589323efb5b6d8133297bdbfedbcffc5319`.

Run the installed checks from the repository root with `play` and `game` as above. The replay store contains both original controls and the earlier regression inputs. The player slots have their own checksum list.

```sh
replay="$HOME/.local/share/arcanum-rs/regression-fixtures/m162-replay"
XDG_DATA_HOME="$replay" ARCANUM_GAME_DIR="$game" cargo test --locked -j 2 --lib -- \
  --ignored --test-threads=2 installed_m162_
sha256sum --quiet -c "$replay/originals.sha256"
(cd "$replay/arcanum-rs/saves" && sha256sum --quiet -c ../../inputs.sha256)
(cd "$play/arcanum-rs/saves" && sha256sum --quiet -c ../../SHA256SUMS)
(cd "$game" && sha256sum --quiet -c "$replay/resources.sha256")
```

## Tarant and Cumbria playtest

**22 December 2026 · Raethrys Telvanni.** Read-only inspection of the
ordinary and isolated stores found nine exact report titles, each unique
in `~/.local/share/arcanum-rs/saves/`. Two reported titles have **no exact
match**. The first-floor and shield rows below are candidates with different
embedded names. Additional controls from the same ordinary store are
identified separately. All listed files passed the version 1 payload CRC
check. No slots were replayed. For future checks, verify SHA-256 on copies
in an isolated store, branch from the indicated state and save to **New**.

Each ID is the full filename without `.ars`. Positions use the saved PC
tile. Times use [the game clock](../src/content/travel.rs) with 450,000 ms
per hour. Map 5000 is `arcanum1-024-fixed`. The two interiors below use
the map directory in the state even where the display location says Tarant.

### Factory and mansion checkpoints

| Embedded title and slot | Map · tile · time | Saved state and next check |
|---|---|---|
| `batesfactory` · `000000000000000018f3845a9eefb1a60001f3ba00000003` | 5000 · (61979,65709) · 17:31:06 | Story 2. Start the authorized factory route here and observe the guards and the midnight rollover. |
| `banditsnotspawning` · `000000000000000018f38466c23653b40001f3ba00000004` | 5000 · (61943,65704) · 07:36:49 | Story 2. Compare the next morning with the earlier state before advancing either clock. |
| `guards 1stfloorbatesnothostile` · `000000000000000018f38572f92c7ae70001f96c00000000` | 5012 · (99,91) · 17:36:14 | Saved map is `bates mansion lev 2`. 1012 Accepted, f2117 set and f1024 clear. One guard already sees the player. Expect an intrusion alert on the first scan. |
| `batesmansiondoordoesntopen` · `000000000000000018f385a7a1f241780001f96c00000001` | 5000 · (61997,65660) · 18:00:17 | No busted gate record. Try the intact exit from inside, then re-entry and reload. |
| `batesmansiondoordestroyed` · `000000000000000018f386487ea2b7d50001f96c00000004` | 5000 · (61997,65660) · 18:00:48 | Gate record (68786586568,646) busted, damage 114. Pre-sale. Approach the seller on foot versus panning alone. |
| `housemerchantspawned` · `000000000000000018f385d3ce96d0b60001f96c00000003` | 5000 · (61997,65599) · 18:05:21 | Same busted record, still pre-sale. Compare seller visibility, dialogue and refusal versus purchase. |
| `ownerofthebatesmansion` · `000000000000000018f3865d0a527ee30001f96c00000005` | 5000 · (61998,65598) · 18:10:22 | Additional post-sale control. Gate still busted, f2676 set and R1069 present. Check ownership and access on reload. |

**Factory.** Both snapshots have 1011 Completed and 1012 Accepted from
D1054.50. D1060.48 accepted 1040 and botched 1041 (PC state Unknown
with the botched bit set, global Botched). Neither captures the reported
00:30:00 wait. The later file adds two dialogue attachment records.
Replacements, detached events and the three switched-off identities
match. The only pending call in the first is S1500.0 at game second
1618320. The second has no pending calls and records that call failing
with `Arcanum2.dat`, unresolved condition 31 at statement 1. S1500 is
unrelated to the raid. Both saves already have three initially hidden
saboteurs at (61944,65703), (61943,65703) and (61943,65704), distinct
from the three switched-off deltas. The first player position is 35 tiles
from the nearest. The second overlaps one of the placements. See
[QUEST-032 and the timing controls](KNOWN_ISSUES.md#bates-factory).

With both slots in an isolated save store, the installed
`installed_m172_factory_wait` test can write two additional checkpoints
when `ARCANUM_M172_EXPORT=1`. The first starts at 23:30 beside the
prototype. Wait one hour and allow the game to resume. The second starts
at 10:30 after the fight, ready to report to the captain. Set
`ARCANUM_M172_REPORT_SLOT` to that second ID to run `installed_bates_report`
independently. Use a pre-report slot if an earlier development build
recorded the reward with the gate still locked. Loading a completed
quest does not replay the captain's lock command.

**Gate.** Report by day, wait two hours and reload. Walk through the
intact gate, close it, save, reload and walk back. The
[installed tests](../src/content/world/interaction/tests/bates.rs) also
exercise the crossing from `batesmansiondoordoesntopen` in
`installed_m172_intact_gate`. The latter starts after Bates's death
and does not require the factory hand-in.

**Upstairs guards.** The [guard replay](../src/content/world/interaction/tests/bates.rs)
compares the intrusion save with an admitted visitor. The report test
places the visitor on 5012 after the real hand-in and gate checks.
With `ARCANUM_M172_EXPORT=1` it also writes `M172 - Upstairs guards after admission`
at (97,84). Click a nearby guard after reloading. Expect an overhead
greeting and no attack. The [servant greeting](SCR_COVERAGE.md#tarant-script-diagnostics)
requires the whole group to wear the estate outfit.

**Mansion sale.** From the guard snapshot onward, S1692.0 has botched
1040 and 1041 remains botched. The gate and sale saves have story 4,
1012 Completed, f1024 and f1009 set and S1037.10 pending at second
1792171. The pre-sale saves hold 91,589 gold. The original owner slot
holds 1,588. Only the [funded replays](../src/content/world/interaction/tests/bates/sale.rs)
measure the debit, from 150,000 to 50,000 via D2890.33. They check
f2676, R1069, key 4423 on the ring and whether a second sale is possible.

Run the ignored `installed_m172_sale_` tests with the factory, gate,
seller and owner saves in an isolated store. Set `ARCANUM_M172_SALE_EXPORT=1`
to write two new slots from the intact route. In `M172 - Approach Bates mansion seller`
the player is 31 tiles away at (61997,65629). Move one tile toward
(61997,65598) to activate Moreau, then approach to speak. In
`M172 - Bates estate owner at gate` the player has already bought the
estate and left the seller. Check the reputation, gate access in both
directions and a return visit after saving to a new slot.
[Sale and gate scripts](SCR_COVERAGE.md#tarant-script-diagnostics) ·
[NPC-011](KNOWN_ISSUES.md#bates-mansion-sale)

### Tarant interaction checkpoints

All four have 1012 Completed and 1040/1041 botched. The sign save
precedes ownership. The last three have f2676 and R1069.

| Embedded title and slot | Map · tile · time | Future check |
|---|---|---|
| `housesign` · `000000000000000018f385bf7afac7c90001f96c00000002` | 5000 · (61995,65604) · 18:04:42 | Hover the plaque at (61995,65605) twice. Expect 93 East End Avenue, The Zoological Society, and one town-map note. The nearby East End Avenue and Vermillion Road signs show names without adding notes. See [WORLD-015](KNOWN_ISSUES.md#world-015--tarant-residential-addresses). |
| `laggymerchant` · `000000000000000018f3866c81f403a90001f96c00000006` | 5000 · (62035,65632) · 18:18:32 | At the Magick Shoppe, right-click several potions and watch the stock and gold update. The [M173 replay](PERFORMANCE_BASELINE.md#m173-magick-shoppe-purchases) uses the original 604 coins. |
| `shadowshieldequipdoesnotwork` · `000000000000000018f3868cd2b4dbd90001f96c00000007` | 5000 · (62031,65623) · 18:29:55 | Equip the identified Shadow Shield (8216). Expect [20 more total AC](SCR_COVERAGE.md#tarant-script-diagnostics). Save to another slot and reload. The bonus should stay the same and disappear when you remove the shield. |
| `norepairmerchant` · `000000000000000018f38702cd2c3b110001f96c00000008` | 5000 · (62148,65689) · 07:36:52 | Select the docks junk dealer's repair response (D1994.21, reply 24). The original gear is undamaged. Check refusal and cancellation without payment. |

Run the ignored `installed_m173_paid_repair` test with a copy in an
isolated save store. Set `ARCANUM_M173_EXPORT=1` to write a new
`M173 - Docks repairs` slot before payment. The carried Shadow Shield
starts at 210/300 and costs 23 coins to repair to 297/297. The equipped
Enchanted War Boots start at 50/120 and cost 47 coins for one repair to
106/119. Hover again to check the updated offer before a second repair.

### Lianna and Schuyler checkpoints

Only `liana` was named in the report. The remaining rows are additional
controls for the [native campaign observations](QUEST_COVERAGE.md#tarant-and-cumbria-native-routes).

| Embedded title and slot | Map · tile · time | Saved state and next check |
|---|---|---|
| `liana` · `000000000000000018f383dfb991b1110001f3ba00000000` | 5000 · (79122,105587) · 15:29:15 | Dernholm before speaking with Lianna. f2750 clear, 1070/1072/1164 absent. Fork before the first conversation to compare encounter orders. |
| `schulyerroads` · `000000000000000018f38435ab6a160c0001f3ba00000002` | 5004 · (95,90) · 17:10:38 | `pschuylers lev 3-fixed`, 1011 Accepted, 1012 absent. Compare both family resolutions and the Bates lead. |
| `norianprequest` · `000000000000000018f38729c3080ff40001f96c00000009` | 5000 · (20709,55972) · 02:38:12 | Isle of Despair, f2750 set, 1070/1072/1164 absent. Check Norian's offer independently. |
| `maximilian` · `000000000000000018f38730ee73a1560001f96c0000000a` | 5000 · (20515,53538) · 17:41:49 | f2750 set, 1070 Accepted, 1072/1164 absent. Speak with Maximillian and inspect the new journal entry. |
| `liana2` · `000000000000000018f38775e8961cf10001f96c0000000b` | 5000 · (79123,105588) · 07:36:24 | Back in Dernholm, f2750 set, 1164 Accepted at D1349.201, 1072 absent, 1070 still Accepted. Check Lianna's hand-in and repeat conversation. |

The maintainer observed completion separately in native play. Neither
Lianna save contains the completed entry.

## M169 regional training

The maintainer verified regional training through Expert, Druella's
rescue and escort, Melee Master, Stout's death and quest items, the
cure, Dodge Master and a hostile Gyr Dolour stunning Virgil. The maintainer
also accepted the corrected [Roseborough reunion](#m169-reunion-retest).

Start at Herkemer in Black Root with
both knights alive, the four quests untouched and both skills at
Apprentice 12. From the repository root run

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m169-playtest"
XDG_DATA_HOME="$play" XDG_CONFIG_HOME="$play/config" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
  --windowed --window-size 1920 1080 --ui classic --ui-scale 175 \
  --zoom 1 --no-debug --no-rpc \
  --load-slot 000000000000000018f3583ba244c3550001293800000009
```

Use **Escape → Load Game** to change checkpoints. Use **New** to keep
the originals. Generated slots have no preview. Names in the tables have
the exact prefix `M169 - ` unless the full name is given.

1. **Expert route** starts after the war stories. Discuss training with
   Herkemer. Buy Melee and Dodge for 500 gold each. Put two more points
   in each skill for 20. Save before meeting either knight.
2. Visit Adkin Chambers in Stillwater. Ask his name, deny that anyone
   sent you, recognize the Dodge Master and dodge the blow. Promise
   revenge. Go to Sir Garrick Stout in Dernholm. Discuss his prowess
   and listen to his account of the duel. Accept the rescue.
3. Visit the newly marked lair. Clear the Gyr Dolours. Tell Druella
   Adkin lives, explain the cure and the price, then agree to kill
   Stout. Keep her with you and take her straight back to Dernholm.
4. **Return to Stout** is before delivery and training. Say she
   consents, receive the potion, ask for training and confront him.
   **Keep a free 2×2 space for the eyes before killing him.** With
   no room, load **Fight** to try again. Talk to Druella afterwards
   and agree to take Chambers the cure.
5. In Stillwater offer the eyes, ask for training, then offer the
   gift and tell him where she is. Go directly to **Roseborough** to check
   the couple. See [the branch matrix](QUEST_COVERAGE.md#m169-branch-matrix)
   for dialogue IDs, rewards, alternative orders and known gaps.

### M169 reunion retest

**Native acceptance passed.** The maintainer confirmed Druella and Adkin
Chambers together in Roseborough. The controls below preserve the original
failure and the separate installed replay cases. The [departure exception](SCR_COVERAGE.md#one-shot-departures)
is intentional. The timing risk follows from CE source and installed scripts.
There was no independent vanilla timing comparison.

The isolated store contains byte copies of all 78 slots from
`m169-playtest` at investigation time, including the four native
checkpoints below. Use **New** for any further saves. Run from the
repository root to start at the residence with Druella still missing
in the serialized state.

```sh
reunion="$HOME/.local/share/arcanum-rs/regression-fixtures/m169-reunion"
XDG_DATA_HOME="$reunion" XDG_CONFIG_HOME="$reunion/config" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" \
  --windowed --window-size 1920 1080 --ui classic --ui-scale 175 \
  --zoom 1 --no-debug --no-rpc \
  --load-slot 000000000000000018f35eefdf1d00f600016f3800000000
```

1. Let play resume. Both actors should be at the residence without a
   detour, dialogue or camera movement. Check their greetings and
   save in a new slot. Reload it.
2. **Escape → Load Game → good master in dodge and melee** starts in
   Stillwater after the cure with both departures pending. Let fatigue
   recover if needed, cast Teleportation, select Roseborough and approach
   the residence. Check for the same pair.
   Visiting Stillwater and Dernholm afterwards should reveal no copies.
3. Optional controls are **druellaindernholm** (go straight back to
   Roseborough or approach her normally) and **druellaaftergoingtodernholm**
   (already together). For a longer replay start at **M169 - Fight**.
   The older **Claim Dodge** and **Both masters** already moved Druella.

**Before simulation.** The following values come from the original
save payloads. Clocks show whole game hours and the remaining phase
in milliseconds (450000 per hour). Sector counts are recent AI history,
not a serialized render cache. The manifest `$reunion/inputs.sha256`
checks the untouched source files.

| Embedded name and slot | Clock · PC tile · last sector (recent count) | SHA-256 |
|---|---|---|
| good master in dodge and melee · `000000000000000018f35e9a33c06da100016d5d00000000` | 1280,342890 · 76161,48146 · 50465866918 (6) | `0f929151337b7bd6bb139f8c76d9c8d6c6c9737a7ab2cfb29a2f3bab7c70fe96` |
| adkinroseboroughnodruella · `000000000000000018f35eefdf1d00f600016f3800000000` | 1281,131252 · 111957,96976 · 101669930709 (9) | `70d5e17ccc50aa4332d44181b368f2a81ae389f7093728e97905d245846fef6b` |
| druellaindernholm · `000000000000000018f35f284c253283000171c800000000` | 1281,149346 · 79159,105616 · 110729626836 (6) | `587e05b95e0805357f126b47bd049a84fd9f240f8b985a834d9e6db54c4d31fc` |
| druellaaftergoingtodernholm · `000000000000000018f35f0474cd245e00016f3800000001` | 1281,207794 · 111959,96974 · 101669930709 (6) | `a114614b923dce435ff447eb91b758d80d2869ab5108b163560d72f098d46878` |

* **Druella** `2:57e7742e13b8bb4aa04db7f61503080a` originates
  at (75643,101203). Her original OFF state is toggled on. Sequence
  724 is still at (79070,105593) with S1710 replaced by S3072 until
  the last save. Only the Dernholm save includes her barracks sector
  110662517971, with the PC 89 tiles away. The final save moves that
  same placement to (111957,96972) and records Heartbeat detached.
* **Chambers** `2:19aa84c534b34a4b9e23ed26a12fd1dc` starts at
  (76151,48129) with S2037 locals 1 and 2 set and no effect 177.
  In all three reported saves he occupies (111956,96974), sequence
  733, with that heartbeat detached. v1062 fell from 24 to 23 once.
  Both actors are alive, enabled and outside the party on map 5000.
* **Raethrys Telvanni** has Virgil, both skills at Master 20,
  275904 XP, −170 raw alignment and three Fate Points. Both reputation
  awards are present. 1114 and 1115 are Completed. Neither 1105 nor
  1116 appears in either ledger on this route. f2290 is clear,
  f2291 and f2292 are set and v1074 is 7. The three reported saves
  agree on quests, global flags and variables, reputations, followers
  and scheduled calls. Their only timer is unrelated S1037.10 at
  game second 4749974 in Bates' mansion.

### Reading the slots

All use **Raethrys Telvanni**, level 25 elf with Virgil, from GG via
M168 Inn unless specified. The DE saves are earlier in the campaign.
GG keeps the same actor identities, equipment, background and story 5
for the comparisons. ST/DX/CN/BE/IN/PE/WP/CH are 14/19/7/9/8/7/21/8
before changes. Quest 1000 remains Accepted. 1083 and the four mastery
quests are unknown unless listed. The initial ledger is 257,281 XP,
−315 raw alignment, two Fate Points and two available character points.
Prepared locations use sector positioning and the original map arrival
helper. Native movement and travel are for the maintainer to verify.

U/A/E/M mean untrained, Apprentice, Expert and Master. The number
is effective skill. U8 means two purchases, A12 three, E20 or M20
five. All unspecified skills are U0 with no purchases. The quest
column gives states in order **1105 / 1114 / 1115 / 1116**. A dash
is unknown, 1 Mentioned, 2 Accepted, 3 Achieved, 4 Completed and
6 Botched. A star means botched while still unknown.

### Starting points and combined route

The route leaves original inventory objects on the ground at the inn
to make room. The earlier guard group dropped prototypes 6115 and
6131, the new start also dropped 6181. Stillwater and Roseborough were marked for convenience on
the new start and Expert route. The lair is discovered by Stout.
Four extra unspent points were prepared for the full progression.
The tests buy the investments and acquire every tier through dialogue.

Use **Fight** for the normal confrontation. **Duel** and **Eyes on
corpse** are older controls for inventory space and poison. During
their setup the death callbacks ran later than in the live viewer.
Druella still has her protection in those two slots. Use **Awake**
to check her vulnerability or branch from **Escort** for delivery.

| Name after prefix | Slot ID | Dodge and Melee | Gold | Quests | Use |
|---|---|---|---:|---|---|
| Journey | `000000000000000018f3589d18baab2b0001302500000002` | U8 | 39756 | ---- | Full route with six points. Ask a guard for both lessons, then spend one point on each. |
| Start | `000000000000000018f3583b3c69c18e0001293800000008` | U8 | 39756 | ---- | Two natural points. Buy both lessons from a guard. |
| Guard | `000000000000000018f35685394d1e810001130600000000` | U8 | 39756 | ---- | Earlier inventory control. Ask for training. |
| Broke | `000000000000000018f3576793e4899600011e9e00000004` | U8 | 0 | ---- | Gold removed. Decline or try to pay. Throwing has no investment. |
| Skill 8 | `000000000000000018f3568599b2651e0001130600000001` | A8 | 39556 | ---- | Hear the war stories. Spend one point in each skill. |
| Herkemer | `000000000000000018f35685c15dfff20001130600000002` | A12 | 39556 | ---- | Zero points left. Buy E, compare to the next slot. |
| Expert route | `000000000000000018f3583ba244c3550001293800000009` | A12 | 39556 | ---- | Recommended start with four points left. |
| Specialist | `000000000000000018f35685dab9d4420001130600000003` | E20 | 38556 | ---- | Both knights alive. No points left. Ask for master leads. |
| Visit Chambers | `000000000000000018f3589f937e74030001302500000003` | E20 | 38556 | ---- | Clean first meeting, with both towns marked. |
| Stout | `000000000000000018f3568ddac52d640001130600000005` | E20 | 38556 | 2--- | First meeting after accepting revenge. |
| Lair marked | `000000000000000018f3568e06b2ea4b0001130600000006` | E20 | 38556 | 22-- | Before travelling. Ask again empty-handed. |
| Gyr Dolours | `000000000000000018f35692e910226d0001130600000007` | E20 | 38556 | 22-- | Eleven enemies at the outdoor rescue. |
| Awake | `000000000000000018f358e4a3da05150001342100000001` | E20 | 38556 | 22-- | Level 26, 263068 XP, one point. Negotiate or refuse. |
| Escort | `000000000000000018f359038702d336000135e900000005` | E20 | 38556 | 23-- | Forced follower, BE 11, CH 10 and untrained Persuasion 5. |
| Return to Stout | `000000000000000018f35905e1fcfc9e000135e900000006` | E20 | 38556 | 23-- | Same escort bonuses. Request the cure and Melee training. |
| Duel | `000000000000000018f356f83729d70c0001172800000005` | E20 / M20 | 38556 | 241- | 271214 XP, −365. Negative control without room for the eyes. |
| Fight | `000000000000000018f359060b6e639e000135e900000007` | E20 / M20 | 38556 | 241- | 271568 XP, −365. Confrontation with space. Kill Stout and talk to Druella. |
| Eyes on corpse | `000000000000000018f357caf5529106000124fa00000006` | E20 / M20 | 38556 | 341- | Full grid left the invisible item on Stout. |
| Claim Dodge | `000000000000000018f3590822c0fe4e000135e90000000a` | E20 / M20 | 38556 | 342- | Offer either proof or cure first. 271745 XP. |
| Dropped cure | `000000000000000018f359323e25c54c0001388d00000004` | E20 / M20 | 38556 | 342- | The potion is at your feet. Look for the missing gift response and pick it back up. |
| Virgil has cure | `000000000000000018f359325201c19a0001388d00000005` | E20 / M20 | 38556 | 342- | The gift response works with the potion on an active follower. |
| Sight then Dodge | `000000000000000018f3593263c64a280001388d00000006` | M20 | 38556 | 444- | Both items delivered in reverse order. |
| Both masters | `000000000000000018f359083ba23f92000135e90000000b` | M20 | 38556 | 444- | Leave Chambers' house after both hand-ins. |
| Roseborough | `000000000000000018f35908d6717ade000135e90000000c` | M20 | 38556 | 444- | Revisit the couple. Level 27, 286645 XP, −265, three Fate Points and two spare points. |

### Alternate decisions

All have 38,556 gold and five purchases each. The persuasion controls
use three purchases and base CH 11 or 12. Killing Chambers sets f2286.

| Name after prefix | Slot ID | Dodge / Melee | Quests | Use |
|---|---|---|---|---|
| Stout first | `000000000000000018f35760675b62f800011e9e00000001` | E20 / E20 | ---- | First approach before Chambers. |
| Early kill | `000000000000000018f358b447692d65000130250000000a` | E20 / E20 | ---- | Stout killed before meeting Chambers. Two Fate Points spent. |
| No proof | `000000000000000018f358b45e644709000130250000000b` | M20 / E20 | 1--4 | Chambers accepted your word and granted Dodge Master. |
| Declined Stout | `000000000000000018f3576092d5b95800011e9e00000002` | E20 / E20 | -1-- | Reconsider his offer. |
| Commission | `000000000000000018f35760a73e9fab00011e9e00000003` | E20 / E20 | -2-- | Go to the lair before meeting Chambers. |
| Declined revenge | `000000000000000018f3592c5025b12f0001388d00000003` | E20 / E20 | 12-- | Return to Chambers and accept. |
| Lair first | `000000000000000018f35827f5f11d010001293800000000` | E20 / E20 | -2-- | Before rescuing without revenge. |
| No promise | `000000000000000018f358fdd41195da000135e900000000` | E20 / E20 | -2-- | Tell her you owe him no loyalty. |
| Wedding | `000000000000000018f359004952fe48000135e900000001` | E20 / E20 | -3-- | Escort bonuses. Obtain the potion and leave him alive. |
| Pact broken | `000000000000000018f3590058160a21000135e900000002` | E20 / M20 | -41- | Stout alive. Leave or change your mind. |
| Bring the cure | `000000000000000018f3590272deab28000135e900000003` | E20 / M20 | -41- | Give Chambers the potion first. |
| Other demand | `000000000000000018f359027fc496c8000135e900000004` | E20 / M20 | -442 | Return with Chambers' message. |
| Second demand | `000000000000000018f35907333bf11f000135e900000008` | E20 / M20 | -443 | Give Chambers the eyes under 1116. |
| Other masters | `000000000000000018f359073f3b4b2e000135e900000009` | M20 / M20 | -444 | 286645 XP, −277, three Fate Points. |
| Rescue declined | `000000000000000018f358e8d4c554710001342100000002` | E20 / E20 | 22*- | Druella refused the bargain. No escort. |
| Lost Lady | `000000000000000018f358eb5c8ba8130001342100000003` | E20 / E20 | 26*- | After Druella's death. Confront Stout with the news. |
| No potion space | `000000000000000018f3592525807c660001388d00000001` | E20 / E20 | 23-- | Escort bonuses. Added one-cell inventory fillers for the rejected gift control. |
| Coerced | `000000000000000018f35924c2df16c80001388d00000000` | E20 / E20 | 22-- | Forced escort, −615. Admit she is unwilling. |
| Stout lives | `000000000000000018f35927538c25380001388d00000002` | E20 / M20 | 24-- | No potion or sight quest, −665. |
| Persuasion 11 | `000000000000000018f35786ee237c560001218600000000` | E20 / E20 | --*- | U11. Tell him Chambers died. |
| Persuasion 12 | `000000000000000018f357870adb45be0001218600000001` | E20 / E20 | -1*- | U12. Return to the offer and propose lying. |
| Deception | `000000000000000018f357871e1f52450001218600000002` | E20 / E20 | -2*- | U12. Take the commission after Chambers' death. |
| Lie to Lady | `000000000000000018f359124743ff69000135e90000000d` | E20 / E20 | -2*- | U12. Use the three lies at D1680.39,121,143. |
| False promise | `000000000000000018f35912620a88ef000135e90000000e` | E20 / E20 | -3*- | Escort after lying about Chambers. |

### Training and price controls

These start before the linked quests. **Threshold** controls use
the +1 effects 258 and 260 as prepared actor effects, once each
per extra skill unit. They do not add items or grant training.
**Archery** sets base PE and CH to 18 and puts three points each in
Bow, Throwing, Backstab, Pick Pocket, Prowling and Spot Trap.
**Technology** sets base IN and PE to 18 and three points each in
Dodge, Melee, Spot Trap and all four technological skills.
**Social** sets base IN, PE and CH to 18 and three points each in
Throwing, Pick Pocket, Gambling, Haggle, Heal, Persuasion and Repair.
The raised stats give IN 18, PE 17 or CH 18 as applicable. Three
points give 12. Skills start untrained except where the table records
an earlier purchase. Dodge and Melee remain U8 in Archery and Social.

| Group and name after prefix | Slot ID | Gold | Earlier training and suggested check |
|---|---|---:|---|
| Threshold · Zero skill | `000000000000000018f358a28a1774ac0001302500000004` | 39756 | Both U0. Guard rejection. |
| Threshold · Skill 1 | `000000000000000018f358a298049a0e0001302500000005` | 39756 | Both U1 with no purchases. Ask the guard again. |
| Threshold · Skill 9 | `000000000000000018f358a2f8bc92ec0001302500000006` | 39556 | Both A9 with two purchases. Check Herkemer's offers. |
| Threshold · Skill 17 | `000000000000000018f358b461ed24a1000130250000000c` | 38556 | Both E17 with four purchases. Ask Stout for training. |
| Threshold · Skill 18 | `000000000000000018f358b46ad72e48000130250000000d` | 38556 | Both E18 with four purchases. Stout will offer the job. Chambers' first dodge still fails. |
| Archery · Bow guard | `000000000000000018f356b70f31029d0001141f00000001` | 39656 | Throwing A. Ask the Elite Bow Guard about training. |
| Archery · Bow captain | `000000000000000018f356b787722efb0001141f00000002` | 39456 | Add A Bow and Prowling. Buy both E lessons. |
| Archery · Lianna | `000000000000000018f356b7f82486270001141f00000003` | 38456 | Bow and Prowling E, Throwing A. Ask about Throwing. |
| Archery · Vollinger | `000000000000000018f356eb610514aa0001172800000003` | 37956 | All three E. Virgil ordered to wait. Ask about his trade before recruiting him. |
| Technology · Garret | `000000000000000018f356aca256b6b70001141f00000000` | 39756 | No training yet. Compare questions, trade and Expert requests. |
| Technology · Smith trained | `000000000000000018f356e147a30eca0001172800000000` | 38348 | E Repair and Pick Locks, A Disarm Traps. The trunk belongs to Garret. |
| Technology · Inventor | `000000000000000018f356e17842e42d0001172800000001` | 38348 | Same as Smith trained. Ask for Firearms. |
| Technology · War stories | `000000000000000018f356e21fc8ceca0001172800000002` | 37948 | Add A Firearms, Spot Trap, Melee and Dodge. Hear out Herkemer. |
| Technology · Short of gold | `000000000000000018f35729583b174700011a1800000000` | 499 | Same four A after the stories, purse reduced. Check inability to pay. |
| Technology · Four experts | `000000000000000018f357529b4701e600011e9e00000000` | 36748 | Four A upgraded to E for 300 each using prepared Haggle U12. Ask about masters. |
| Social · Tailor | `000000000000000018f35794a195cb260001218600000003` | 39756 | No training. Ask for Haggle and Persuasion. |
| Social · Herbalist | `000000000000000018f357e04f421a17000124fa00000008` | 39456 | Haggle, Persuasion and Heal A. Buy Heal E. |
| Social · Pub | `000000000000000018f357e0d4219057000124fa00000009` | 38320 | Haggle and Persuasion A, Heal and Repair E. Ask patrons for news. |
| Social · Bartender | `000000000000000018f358c14e173814000130250000000f` | 38214 | Also Gambling A. Ask the bartender for E. |
| Social · Social experts | `000000000000000018f358c160afd8f10001302500000010` | 37214 | Gambling, Haggle, Heal and Repair E, Persuasion A. |

The following copies retain their original names, 39,756 gold, U8
Melee and Dodge and no training. Only Inn starts before 1083. The other
five have 1083 Accepted. Use Garret's trade response before discussing
his personal life. Free room to buy and resell one Dread Armour.

| Embedded name | Slot ID | CH, Persuasion, Haggle |
|---|---|---|
| M168 - Inn | `000000000000000018f34b1bc5e431010000bb2f00000008` | 8, 0, 0 |
| strongbox quest, full inventory | `000000000000000018f12f6202b2b97900077bb700000001` | 8, 0, 0 |
| M168 - Charisma | `000000000000000018f34b23818a38e50000bb2f0000000b` | 18, 0, 0 |
| M168 - Persuasion | `000000000000000018f34b239e8e54bb0000bb2f0000000c` | 18, 20, 0 |
| M168 - Haggle | `000000000000000018f34b23beafeeb90000bb2f0000000d` | 18, 0, 20 |
| M168 - Social | `000000000000000018f34b23e9fcf6850000bb2f0000000e` | 18, 20, 20 |

### Replaying the installed tests

The 74 original playtest slots are indexed in `$play/SHA256SUMS`
with manifest SHA-256
`b36a1d5f0f47212b06ed93381f23bd429009ad1c5bec1d509fe0c678efa31576`.
Check them with
`(cd "$play/arcanum-rs/saves" && sha256sum --quiet -c ../../SHA256SUMS)`.
New saves made in separate slots leave these checks unchanged.

The prepared store contains the M168 inputs as well as the derived
checkpoints. Run the tests without exporting new slots. The second
invocation reads the saved results in a separate process. These tests
use the campaign resources directly and do not start a viewer.

```sh
export ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test"
export XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m169-reunion"
export XDG_CONFIG_HOME="$XDG_DATA_HOME/config"
unset ARCANUM_M169_EXPORT
cargo test --locked -j2 --lib -- --ignored --test-threads=2 installed_m169_ installed_after_m169_
cargo test --locked -j2 --lib -- --ignored --test-threads=2 installed_reload_m169_
```

## M168 Black Root playtest

**Native acceptance granted.** The maintainer completed native playtesting
and accepted the Hallaway and Garret gameplay observed on the tested
campaign route. The slots and choices below describe available checks.
The maintainer did not specify individual alternatives or social comparisons.

Start from the repository root. **Escape → Load Game** switches checkpoints
in the isolated store. Choose **New** to keep the prepared saves intact.
Generated slots have no screenshot preview. Use their names.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m168-playtest"
game="$HOME/Work/arcanum-ce-test"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$game" \
  --windowed --window-size 1920 1080 --ui classic --ui-scale 175 \
  --zoom 1 --no-debug --no-rpc \
  --load-slot 000000000000000018f34b1bc5e431010000bb2f00000008
```

**Source characters.** Both December 14 saves match the [M144 hashes](KNOWN_ISSUES.md#m144-playtest-checkpoints).
Raethrys Telvanni is a level 25 elf with Virgil, story state 5, quest 1000
Accepted at minute 76753, 257,281 XP, 39,756g and a full 120-cell backpack
with a keyring. Effective ST/DX/CN/BE/IN/PE/WP/CH are 14/19/7/9/8/7/21/8.
Melee has two investments, effective 8. Persuasion and Haggle have zero
investment and effective level 0. All three are untrained. Starting reaction
is 52 with Hallaway and 32 with Garret.

| Load Game name | Slot ID | Starting point |
|---|---|---|
| blackroot, full inventory | `000000000000000018f12f459037e61800077bb700000000` | (70218,92096), raw alignment −315, 1083 absent. Hallaway is at (70215,92084). |
| strongbox quest, full inventory | `000000000000000018f12f6202b2b97900077bb700000001` | (70220,92110), −317, 1083 Accepted at minute 76757 from D1726.104. Garret is at (70218,92110). |
| M144 Garret - full | `000000000000000018f1309220aaace3000788b900000001` | Isolated copy, no carried ring. Key lands at your feet. Step away, free a cell and pick it up. |
| M144 Garret - space | `000000000000000018f1309f0d726f6a000788b900000004` | Same with space. The key goes into the pack. |
| M168 - Inn | `000000000000000018f34b1bc5e431010000bb2f00000008` | At the counter before first contact, quest absent. |
| M168 - Paid room | `000000000000000018f34b1bfbf4b63c0000bb2f00000009` | Beside a clean bed, 39,731g. Rental through hour 1303 inclusive. |
| M168 - Gurney | `000000000000000018f34b1877f2f57d0000bb2f00000006` | Before meeting Garret, space made for the gauntlets, 1083 absent. |
| M168 - Early box | `000000000000000018f34b77ed3fdc4b0000bf3a00000000` | At the counter after stealing the key with Fate and taking the box. Before 1083, compare revealing it at 94 with accepting at 104 first. |
| M168 - 50 coins | `000000000000000018f34b8a3b5d37f30000bf3a00000001` | 1083 Accepted, 50g, CH 11, background removed for effective alignment −49. Compare intimidation with good faith. |
| M168 - Trunk | `000000000000000018f34b201595a3bc0000bb2f0000000a` | (70220,92106), original key on ring, full pack, Achieved by intimidation. |
| M168 - Return | `000000000000000018f34ba78128d0820000bf3a00000003` | At the counter, carrying the original box. Spare gear left beside the trunk. Compare all five explanations. |
| M168 - Suite | `000000000000000018f34c0a07fe07ca0000c26100000004` | (70213,92076), Completed via 145 and 156. Before using earned accommodation. Garret's personal question is still open. |
| M168 - After both | `000000000000000018f34c0d689c9e830000c26100000005` | At Garret with gauntlets after 24 hours of earned rest and sympathy. Check repeats and permanent access. |
| M168 - Charisma | `000000000000000018f34b23818a38e50000bb2f0000000b` | At Garret with CH 18 and both skills at 0. |
| M168 - Persuasion | `000000000000000018f34b239e8e54bb0000bb2f0000000c` | Same with Persuasion 20, Haggle 0. |
| M168 - Haggle | `000000000000000018f34b23beafeeb90000bb2f0000000d` | Same with Persuasion 0, Haggle 20. |
| M168 - Social | `000000000000000018f34b23e9fcf6850000bb2f0000000e` | Same with both at 20. Reusable regional comparison. |

**Social controls.** None of the 79 ordinary saves had investment in either
skill. The four matched copies of *strongbox quest, full inventory* use the
character stat and investment setters, preserving quests, equipment, gold,
companions and background. Each high skill has five investments for
20 effective points, with training still 0. WP remains 21, IN 8. Background
61 applies effect 341 (−200 alignment with a ceiling of −200), so the
smithy character has −517 effective alignment. Compare the four copies to
one another to isolate skills. Compare Charisma to the original to isolate CH.
Select barter at the smithy before changing his reaction. The price for
one Dread Armour is 4,275g in Charisma and Persuasion, 2,384g in Haggle
and Social. Free space first to buy it. All four can get the key free.

The Trunk and Return checkpoints have Achieved at minute 76769 (D1727.190).
The Suite and After both checkpoints show Completed at the same minute
(D1726.145) since the fixture kept the clock fixed during the handover.
Both have 260,381 XP, −307 raw alignment and 39,756g. Manual travel and
conversation timing can change the journal timestamp.

### M168 routes

Numbers refer to resource responses. Use the wording
to select a response. **L** shows Achieved as Accepted.

* **Inn.** Ask about Hallaway's position and services. Pay 25g via
  2/55/63/119/138 or object to the cost via 61 (also 63/120).
  Ask about the task, then about retrieving it (87/92). Think it over at
  105 and return via 9, or accept at 104. Declining leaves it Mentioned.
* **Smithy.** Ask if he is the blacksmith, ask a question, choose More,
  mention the inn and question the repairs (4/24/30/47/71/76). Intimidate
  and sustain the threat (85/178/185/191). A key goes onto the existing
  ring even with a full pack. For a peaceful route ask about a good customer,
  lost business, returning the box and good faith. At ordinary CH this costs
  80g (83/96/105/110/116/123/155). The added referrals question at higher
  CH opens 95/101. Try 105/110/115/135/155 for 50g or 105/109/147/152 free.
* **Personal dialogue.** At More ask about his half-orc ancestry, Black Root
  and his loss (49/57/63). Compare the dismissive 61 and neutral 62. Look
  for the gauntlets in the pack or on the ground, then ask again. No journal
  entry should appear for this interaction.
* **Trunk.** Open (70219,92106), make a contiguous 4×3 space and take the
  antique strongbox. In a full pack try once before clearing space. The
  same box should remain available. Return it via 11. Compare describing
  the negotiation (145/156/133), claiming an apology (149/159/133) and
  claiming a killing, then leaving without lodging (148/179/186/191).
* **Rooms.** Use the actual bed. The clean pair is at (70212–13,92075),
  the dirty bed at (70218,92075). Compare sleeping for 24 hours and then
  one more hour on a paid stay with sleeping again after the reward.
  Leave and return, save to New and reload to check the permanent benefit.
  The town clock alone offers waiting.

### M168 player checkpoint

The maintainer added **cant give strongbox** to the isolated
`m168-playtest/arcanum-rs/saves` directory after the 17 prepared slots.
Preserve the original for possible regression work and use a separate
copy for any future replay. This save is outside the original automated
verification and checksum manifest.

* Slot ID `000000000000000018f3506995b79e380000e43a00000000`
* SHA-256 `d4eb304a225abd378ab3da928939c0c09377252fad64cf3818f4b003569b23d6`

### M168 headless replay

**Verified on Linux.** Formatting, strict all-feature Clippy, 382 default
and 434 windowed portable tests, 39 distinct installed checks, both
optimized builds and the whitespace check passed. SHA-256 verification
covered the 79 original saves, 6,238 installed files, 1,167 prior fixture
files and the walkthrough. The 127 isolated replay inputs and 17 playtest
saves also matched their manifests. No GUI input was automated.

The local `m168-replay` store contains copies of the original inputs.
Use it to regenerate derived slots without touching native playtest
progress. Export is opt-in. It replaces same-name M168 outputs within
that store. Start a separate process to verify the two room permissions,
repeat dialogue, original ownership and the combined social build.
The socket check validates the isolated playtest slots and starts the
handover with `talk`, then selects the actual responses through the
normal dialogue handler.

```sh
export ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test"
fixtures="$HOME/.local/share/arcanum-rs/regression-fixtures"
play="$fixtures/m168-playtest"
replay="$fixtures/m168-replay"
XDG_DATA_HOME="$replay" ARCANUM_M168_EXPORT=1 cargo test --locked -j2 --lib \
  -- --ignored --test-threads=2 installed_m168_ installed_garret_trunk_key
XDG_DATA_HOME="$replay" cargo test --locked -j2 --lib -- --ignored installed_reload_m168
XDG_DATA_HOME="$play" cargo test --locked -j2 --features windowed --bin arcanum-rs \
  -- --ignored installed_m168_rpc_return
(cd "$play/arcanum-rs/saves" && sha256sum --quiet -c ../../SHA256SUMS)
```

## M163 Praetor playtest

**Native acceptance passed.** The player extensively tested the [taxation chain and alternative resolutions](QUEST_COVERAGE.md#m163-praetors-taxes) and reported no further discrepancies. The checkpoints and expected results below document the automated scenarios. The player did not specify individual slots.

Load by name or substitute a slot below. Save to **New** to keep the checkpoints reusable.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m163-playtest"
game="$HOME/Work/arcanum-ce-test"
XDG_DATA_HOME="$play" ./target/release/arcanum-rs play "$game" \
  --windowed --window-size 1280 720 --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f256897697d2d0000e739f00000000
```

### M163 source controls

The five isolated inputs load with Virgil alone. The table gives level, XP, raw alignment, story state, effective ST/DX/CN/BE/IN/PE/WP/CH, aptitude, gold and player inventory entry count. Only the last control starts with 1000 Accepted. All others have it Unknown. None have 1005–07, the tax case, the dagger, the required paper, statuette or poison. Flags 1000, 1003, 1004 and 2686 are clear and variables 1000, 1001, 1003 and 1004 are zero. Variable 1005 is 3 throughout. Flag 1005 is set on Raethrys and is independent of quest 1005.

| Save and slot | Level · XP · alignment · story | Attributes · aptitude · gold · entries | Equipped prototypes |
|---|---|---|---|
| praetorraethrys `000000000000000018f256897697d2d0000e739f00000000` | 21 · 171264 · −65 · 1 | 14/21/12/9/8/8/18/8 · +100 · 91589 · 46 | 6115, 8114, 8073 |
| praetoresquire `000000000000000018f2569a7c7cf4b8000e739f00000001` | 9 · 35345 · −70 · 0 | 8/18/5/7/11/18/8/7 · −66 · 93344 · 55 | 8064, 8198, 6065 |
| Raethrys Telvanni in Dernholm `000000000000000018ed6485476d9d92000335eb00000000` | 4 · 11271 · −65 · 1 | 14/19/7/9/8/8/9/8 · +70 · 91589 · 46 | 6115, 8114, 8073 |
| Praetor my man `000000000000000018edac0bde69435a00053b5f00000000` | 18 · 121865 · −212 · 2 | 14/19/7/9/8/8/21/8 · +90 · 50527 · 64 | 8181, 8194, 8258, 8291, 8295 ×2, 6183 |
| praetor quest got `000000000000000018edac12445ed12b00053b5f00000001` | 18 · 121865 · −212 · 2 | Same as Praetor my man | Same |

Both earlier-story Raethrys inputs have 1010/1011/1036/1058 Accepted and 1032/1034/1037/1060 Completed. At story 2, 1010/1011 are also Completed and 1012 Accepted. Esquire has 1010/1058/1059/1158 Accepted, 1034 Completed and 1160 Mentioned. The two late controls have limited backpack space. A gift that does not fit can land at the PC's feet.

SHA-256 for the two new controls is `d19f65e064f9e4c0581cac5f8dc96b7a3ca93bede5911baf3c6d7b0f4d612615` (Raethrys) and `a470baa64bc591b74a47384db922a1925c8c23e6099b14c578d320b9874ee25d` (Esquire). The replay manifest includes all five controls and eight historical inputs.

### M163 native routes

The two unchanged first-audience saves and the following **M163 -** slots are in the playtest store. The three historical controls remain in the replay store. Numbers below are original **response IDs**, independent of visible option order. Use the accompanying cues in Classic. Both new controls start in the castle. Approach the king if necessary. Each derived slot places the PC near the named interaction. Unless specified it uses unedited praetorraethrys after accepting at 4 → 39 → 52. Tests move between scenes directly. A follower can still be standing at the last stop. All quest item acquisitions, flags and journal transitions came from gameplay.

For a short replay, use **Mayor reward**, **Editorial**, **Stolen taxes**, **Bargain** and **With Dante**. The other slots isolate entry, alternatives and failures.

| Start | Response sequence and expected result |
|---|---|
| praetorraethrys · first ID above | Ask for work and decline (4 → 40). Reopen, ask the value and accept (302 → 44 → 52). Reopen before delivery (303 → 178). Mentioned → Accepted, Black Root marked. Direct acceptance is 4 → 38 → 43 → 48. |
| praetoresquire · second ID above | Apologize, request a task, accept (245 → 249 → 254). Same assignment through the lower reaction greeting. |
| Pick Pocket · `000000000000000018f257ca1871b7b0000e834900000005` | First mayor contact. To start the dagger route, ask on Praetor's behalf, discuss Tarant's guards, probe theft and offer help (2 → 31 → 41 → 52 → 61 → 211 → 222 → 81 → 91). For theft instead, spend the existing Fate point on Pick Pocket, target the mayor and take the tax case. Without Fate, detection can provoke him. |
| Two jobs · `000000000000000018f257be4082acf8000e834900000002` | D'ak Taan after the dagger offer. Name the mayor and ask for his dagger (3 → 9 → 25). **Buy** with 46 → 72 → 75 → 95 → 102 → 112, costing 300g at zero Haggle. **Statuette** takes 48 → 79 → 62 → 66. **Poison** takes 48 → 80 → 83 → 89. These accept one job. 47 instead starts combat. |
| Hedgewizard · `000000000000000018f257c80498de96000e834900000004` | 1006 Accepted. Break the locked chest and take the original statuette from the ground, or pick and open the trapped chest. Breaking it alerts the nearby wizard. No tools were added to this checkpoint. Return to D'ak Taan (130 → 148) for 800 XP, −200 alignment and the dagger. |
| Infestation · `000000000000000018f257be84c1a80e000e834900000003` | 1007 Accepted. Grunwalde, 2 → 7 → 12 → 35 → 38 → 44 → 50 → 55 → 64 → 75 (infestation, rats, orc-sized, pay 100g). Roaches at 39 → 113 fails, retry with 3 → 12 and continue at 35. Return poison to D'ak Taan (129 → 148), same job reward. |
| Mayor reward · `000000000000000018f258e9285ebb20000e956b00000000` | Original dagger purchased. Stress the guards' failure, request alignment with Cumbria, then give him the dagger (4 → 101 → 111 → 121 → 131). 1005 Completed, +800 XP/+50 alignment, case received, 1000 Achieved. Alternatively hand it over first (4 → 102 → 431 → 443) for 100g and no case. |
| Cash · `000000000000000018f2585165dff3df000e8be900000001` | Base CH 15, WP 18, four Haggle ranks. Paid 150g. Return dagger and ask 200g (4 → 102 → 432 → 461). 1005 Completed, taxes still Accepted, no allegiance change. Theft remains possible. |
| Editorial · `000000000000000018f257b80a5c964d000e834900000001` | Unread paper, Dante's explanation, no recruitment. Show the editorial, argue it reflects Tarant's intentions, cite the visit and request the taxes (2 → 33 → 151 → 161 → 173 → 281 → 181 → 191). 1000 Achieved, Cumbria, 1005 Unknown. Choosing 171 instead ends the pitch. |
| Virgil has the paper · `000000000000000018f2581a383749a0000e86d300000006` | Level 4 town control, CH 9 and two Persuasion ranks. Paper read before taking the job and now carried by Virgil. Mayor 2 → 33 → 151 → 161 → 172 → 181 → 191. Same outcome, Virgil keeps the paper. |
| Asked too soon · `000000000000000018f25812ca7e9cea000e86d300000003` | Asked before learning the news, reread and returned. Reopen, observe no 2 or 33, exit 14. Still Accepted. Use theft to recover. |
| Stolen taxes · `000000000000000018f25829d27ede0e000e86d300000009` | Fate spent on the case. Admit theft, propose annual theft and question the guards (12 → 141 → 231 → 241 → 251 → 261 → 271). Cumbria, −15 reaction, dagger quest untouched. Alternatively go directly to Praetor to leave allegiance unchanged. |
| No guards · `000000000000000018f259c11d951f8d000ea0b000000000` | Five scripted guard deaths, then one guard resurrected and killed again. Resurrect learned and fatigue damage cleared before casting. Tell the mayor he lacks protection and confirm all guards are dead (10 → 201 → 191). He supplies the case and allies with Cumbria. Hand it in as below. |
| Return to Praetor · `000000000000000018f258eaf358951b000e956b00000001` | Allied via dagger. Offer and give the case, ask for work and exit (304 → 432 → 112 → 411 → 421, use 431 if reaction ≤49). Case removed, 1000 Completed, +800 XP/+50 alignment/+200g. Reopen at 306 → 411 → 421 for no repeat reward. |
| Bargain · `000000000000000018f257fea35fc8e4000e86d300000001` | Direct theft, CH 9, two Persuasion ranks. 304 → 432 → 110 → 116 asks for more, +275g total. No allegiance change. For missing-case recovery drop it, use 304 → 437 → 286, pick it back up and retry. |
| Low Intelligence · `000000000000000018f258708df1a182000e8be900000004` | IN 4, accepted via 218 → 221 → 224 → 227 and stole the case. 234 → 239 takes it for XP and alignment. The promised 100g is absent. |
| Bad reaction · `000000000000000018f258ef97508c57000e956b00000002` | Direct theft. Repeated spell refusals lowered reaction below 20, spell flag cleared. 317 → 112 → 411 → 421 completes at a net loss of 300g. Case stays with PC. |
| Dante · `000000000000000018f257adfbd0b9a3000e834900000000` | Background 61 removed, raw alignment 0, CH 12 and two Persuasion ranks. Ask his home (3 → 102, or 2 → 11 at ≤40), then 21 → 35 → 161 → 141. He joins. To keep him, use 222 → 313 in Black Root, complete the solo handover, return and resume with 222 → 314 → 271. To learn about the alliance without recruiting him, take 24 → 39 after asking his home. |
| With Dante · `000000000000000018f258a907898b81000e90b400000001` | Same edits, direct theft. Defend Dante at 351, wait for the king to resume, then 304 → 432. Credit Dante at 111 → 381, or bargain at 113 → 391 → 381. Say goodbye to Dante at 331, then 402 to the king. 200g or 275g, no Fate award. Dante leaves. |

For the optional conflict check, start at **Cash**, keep the dagger and steal the case with Fate. Complete the ordinary solo handover at court. Return to the mayor and insist he reconsider before giving up the dagger (4 → 103 → 341 → 111 → 122 → 351 → 131). Cumbria gains Black Root and 1005 pays once. There is no second case. The automated version bought at full price and raised CH to 15 after visiting the king.

### M163 automated replay

**Validation on the M162 merge `ae5bc10` with M163 changes.** All 35 installed scenarios and the separate nine-checkpoint reload test passed across focused runs. Eleven earlier controls passed, covering Praetor, Gladys, bridge theft, barter, equipment, locks, traps and structural damage. The default suite passed 356 tests and the windowed suite passed 405. Formatting, strict all-target all-feature Clippy, the optimized Linux windowed build and diff checks passed. These were headless checks. No GUI or RPC session was used.

SHA-256 matched 79 ordinary saves, the walkthrough, four M162 manifests, 13 replay inputs, 6,238 installed files and 19 playtest saves. The SHA-256 of the playtest manifest is `5944c89c0206f1a890afd3bd4c50b2d4a3cea136766ea41fddd432a94d54fa49`.

From the repository root with `play` and `game` as above, use the isolated replay store. The first run can refresh the named replay checkpoints with `ARCANUM_M163_EXPORT=1`. Omit that setting to leave them untouched. The second run reads the earlier exports in a new process. It covers the editorial choices, tax theft, handover, insufficient funds, repeat payment and Dante's party state.

```sh
replay="$HOME/.local/share/arcanum-rs/regression-fixtures/m163-replay"
XDG_DATA_HOME="$replay" ARCANUM_GAME_DIR="$game" cargo test --locked -j 2 --lib -- \
  --ignored --test-threads=2 installed_m163_
XDG_DATA_HOME="$replay" ARCANUM_GAME_DIR="$game" cargo test --locked -j 2 --lib -- \
  --ignored installed_reload_m163
sha256sum --quiet -c "$replay/originals.sha256"
(cd "$replay/arcanum-rs/saves" && sha256sum --quiet -c ../../inputs.sha256)
(cd "$play/arcanum-rs/saves" && sha256sum --quiet -c ../../SHA256SUMS)
(cd "$game" && sha256sum --quiet -c "$replay/resources.sha256")
```
