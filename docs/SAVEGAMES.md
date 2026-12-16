# Native savegames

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

Recruitment and waiting belong to the session's `scripts.followers` table, keyed by the original NPC identity. Formation, active orders and the last leader level are saved with the relationship. An older save without this table starts with no recruited followers. Items keep their original owner identity across maps. Actor deltas retain damage, fatigue and automatic advancement. Spell-created followers keep their identities, orders and caster relationship inside the active spell. Ending a control spell releases its orders with the binding.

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
