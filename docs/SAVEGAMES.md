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

### Other campaign checkpoints

Retain `nosarahtooneghost` as evidence of the confirmed [QUEST-031 side quest
blocker](KNOWN_ISSUES.md#quest-031-bessie-toones-ghost). Prepare the Percival
and Sarah resolution checkpoints during the dedicated side quest correction phase.
