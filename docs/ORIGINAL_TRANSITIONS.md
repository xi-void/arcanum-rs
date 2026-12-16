# Original transitions and interactive doors

## Crash Site Ogre Bandit

The player-created save is embedded as **crashshiteogre**. Its original path is `$HOME/.local/share/arcanum-rs/saves/000000000000000018f13cb39a7904270007c92400000001.ars`, SHA-256 `fd4f5cd31fc764a60051d35eebe02b511552717c82a21daf9d82679649c5de8d`. Raethrys Telvanni, level 25, is at (92912,82548) on map 5000 with Virgil and 39,756 gold. She has 75 backpack grid entries, one hotkey item, five equipped items and room for the amulet. This campaign has returned to the Crash Site. The dead **Ogre Bandit** at (92913,82547) is NPC `2:06775d283bbf764da47e36bbdbb06ba2`, prototype 17262. Its winning mobile comes from `modules/Arcanum.PATCH1`.

| Interaction | Installed behavior |
|---|---|
| Open the corpse | The effective Use attachment is empty. The only visible entry is the 2×1 amulet in slot 0. Opening the grid triggers no item callback. |
| Examine the amulet | The placed armor instance `2:fd68e454bade8849b23021ffd9f3b598` comes from `modules/Arcanum.dat`. Its winning prototype is loose `data/proto/008179 - 2807 Amulet of the Molochean Hand.pro`. The instance binds SCR 1341 to Examine (slot 0) and InsertItem (slot 21). |
| Transfer to the PC | CE checks Transfer on the recipient with the previous parent as triggerer and the item as extra, checks fit, removes the item from the old parent and inserts it into the new one. The PC has no Transfer attachment and the amulet has no RemoveItem attachment. The item already has a parent, so ground Get and Drop are inapplicable. InsertItem runs with the amulet as attachee and Raethrys as triggerer. CE ignores the return value of this notification. |
| Take All | CE enumerates the inventory list, skips hidden and non-fitting items and uses the ordinary transfer for each eligible item. On this checkpoint the complete order is the amulet alone. With a full pack the amulet stays on the body. |
| Close and reopen | Opening the body again reads its current contents. After a successful transfer the corpse is empty, including after saving and loading. |

With GF 1085 clear, winning `Arcanum2.dat` SCR 1341 falls through row 0, prints DLG line 1 as feedback (type 6) at row 1 and returns skip-default at row 2. `Arcanum3.dat` supplies the line describing an eye in a hexagram. With GF 1085 set the script jumps to row 3 and returns run-default. The checkpoint's amulet is already identified. Looting it grants no quest, flag or rumor. SCR 1340 would grant rumor 2015 before returning, but the placed item has no attachment to it. Later dialogue reads possession of item name 2807, including the show-amulet responses at lines 20 and 22 in DLG 1096. [CE opening](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/ui/inven_ui.c#L592) · [CE Take All](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/ui/inven_ui.c#L4376) · [CE owned-item transfer](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/item.c#L773) · [CE InsertItem](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/item.c#L3760) · [CE printed line](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/script.c#L2939)

**Headless replay.** On merged M144 (`bb45764`), independent copies of the slot reproduced action 24 at statement 1 on both individual transfer and Take All. The corrected replays checked the original ID, owner, callback and unchanged journal through disk save/load and repeated opening. A third copy filled the remaining cells through ordinary item placement. Both transfers then rejected the amulet for lack of space and preserved the original owner and script state.

**Native acceptance.** From the repository, launch the optimized windowed build against the isolated playtest store.

```bash
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m145-playtest" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --no-rpc \
  --load-slot 000000000000000018f13cb39a7904270007c92400000001
```

Open the Ogre Bandit and right-click the amulet in the loot grid to transfer it individually. Reload **crashshiteogre** in the same window and use **Take All**. Before moving the pointer, capture the open corpse, backpack and message field. Reopen the empty body, check that the journal has no new entry, then save in a new slot and reload it. The backpack should still contain the same single amulet. [Installed regression](../src/content/world/interaction/tests/crash_site_loot.rs)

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

## The Void

The exterior (5007) has 54 authored sectors and an empty `map.jmp`. Its platforms have 68 sector tile attachments. Walking onto a scripted tile runs the SCR with the stepping critter as triggerer. The visible platform and its glow are separate from that trigger. The supplied vanilla sequence shows the PC ascending the round gold platform, reappearing on a different platform with a bright overlay, then standing there as the overlay clears.

The Ring of Brodgar has its own dialogue-driven crossing. In Nasrudin's DLG 1171, line 40 sets story state 20 and response 41 continues at SCR 1171 statement 2. That action teleports the triggerer to Void (1055,1180). The exterior platforms begin their work after this encounter.

SCRs 2549–2557 first require object type 15 (PC), then test whether the triggerer **wears** internal item name 2857, the Void Ring. Without it, each pad leads to the island in the last column. With it, every one leads to the nexus center (1049,1049), including the pads on the nexus itself. Both branches play script EyeCandy 27 on the triggerer and immediately run action 44. The scripts specify no fade, delay, time advance or additional sound. The winning `rules/scripteyecandy.mes` defines foreground ART 382, palette 1, additive blending, white light and sound 9010.

Each source below is one tile of the footprint. Coordinates are on map 5007.

| Tile SCR | Nexus pad | Other pad(s) | Arrival without ring |
|---|---|---|---|
| 2549 | 1039,1039 | — | 1077,875 (fortress island) |
| 2550 | 1037,1046 | 1080,884 | 942,843 |
| 2551 | 1038,1054 | 940,875 | 915,991 |
| 2552 | 1046,1061 | 1038,1191 (banishment island) | 947,1100 (prison island) |
| 2553 | 1054,1061 | 938,1100 and 1167,853 | 1068,1166 |
| 2554 | 1060,1055 | 937,981 | 1159,1178 |
| 2555 | 1061,1047 | 1181,1164 | 1161,1102 |
| 2556 | 1055,1039 | 1198,1100 | 1173,1060 |
| 2557 | 1046,1036 | 1176,1047 | 1167,865 |

SCR 2558 is a separate four-tile platform at X 1061–1062, Y 832–833. It plays the same effect and sends its triggerer to the nexus center unconditionally. Arrivals are outside the corresponding trigger footprints. Returning requires another authored crossing. The similarly named legacy SCRs 1213–1230 have no exterior placement in this installation.

| Location | Activation | Destination |
|---|---|---|
| Prison stairs (934,1127) | Use scenery 4047, SCR 2642 | 5071 (361,349) |
| Prison exit (366,350) | Use door 2033, SCR 2643 | 5007 (932,1126) |
| Circle behind Arronax (351,307) | Step onto the single `map.jmp` tile | 5007 (1077,875), on the fortress side |
| Kryggird’s cave (957,997) | Use scenery 4047, SCR 2724 | 5074 (435,379). Exit SCR 2723 returns to 5007 (957,996) |
| Fortress entrance (1051,871) | Use scenery 4047, SCR 2644 | With flag 2718, 5072 (696,93). Otherwise the script seeks a guard for dialogue |
| Fortress exit (703,94) | Use scenery 4047, SCR 2645 | 5007 (1052,871) |

The prison circle has no SCR or EyeCandy request. Arronax's dialogue 1116 directs the player to it. Within the castle, four `map.jmp` records connect (653,93) to (564,96), (565,96) to (654,93), (439,71) to (552,105), and (553,106) to (439,72). Tile SCR 3070 at (428,112) admits the PC to (96,667). SCR 3069 at (105,667) requires reputation 1068 for exit to (426,109). The encounter at (96,667) has its own dialogue tile SCR 3071.

The sector at (1068,1166) has a separate first-entry effect, SCR 3041. It plays EyeCandy 27 on the local PC and sets flag 2740 once. It does not choose a destination. CE dispatches a sector tile attachment with its entering object, resolves the effect's object operand and recursively transports the party and its contents. [Tile dispatch](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/tile_script.c#L360) · [Script EyeCandy](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L2625) · [Party transfer](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/teleport.c#L280)

### Arronax's release

On map 5071 the patched sector `335544325.sec` places the prison bubble at (351,331), record 57, scenery prototype 4046, internal name 1609. Scenery ART entry 21030 resolves to `art/scenery/void-arronaxbubbleloop.art` in `Arcanum2.dat`. The patched MOB on the same tile is Arronax, actor `2:53870ee904ecf040b79e770f156d41c2`, prototype 27330, name 6436. Field 18 on the MOB explicitly stores `0x00404030`, including `OF_INVULNERABLE`. His critter, secondary critter and spell flag words are clear. He has no Taking Damage or Enter Combat script. His ordinary armor and damage resistances still apply after release.

| Attachment or resource | Authored operation |
|---|---|
| Warven at (358,349), actor `2:1c84699b8a7d58478f49d600efcc5c8e`, prototype 27383, name 6400 | Dying 2629 sets global flag 2091 and returns default. Heartbeat 2632 checks whether the PC possesses item name 2808, then follows the PC and detaches. Dialogue 2630 also has a release route through SCR statement 7, which sets 2091, plays spell EyeCandy 58, disbands Warven and destroys him. |
| Arronax Heartbeat 1179, rows 0–10 | Returns early while 2091 is clear. Row 2 toggles the attachee’s invulnerability (action 57). Rows 3–4 search nearby scenery for name 1609. Row 5 plays script EyeCandy 29 on Arronax. Row 6 toggles the matched scenery’s `OF_OFF`. Rows 7–9 set flag 2068, complete the local PC’s quest 1057 and break the loop. Raethrys receives the quest’s level-20 award of 6,400 XP. |
| Heartbeat 1179, rows 11–22 | With 2067 clear, the script removes its own heartbeat at row 21. Dialogue 1116 can set 2067 in its hostile exchange. In that branch the second loop checks the last selected object, and the script assigns heartbeat 1197. The latter seeks the PC and initiates combat. |
| Release effect | Entry 29 in the winning `rules/scripteyecandy.mes` (`Arcanum5.dat`) specifies ART 386, palette 1, additive animated foreground and background, a light and sound 9010. ART 386 resolves to the two Void-Shield-End clips in `Arcanum1.dat`. The persistent bubble uses the separate scenery record. |
| Arronax Dialog 1116, Dying 1637 and Resurrect 3075 | The winning DLG 1116 comes from `Arcanum5.dat`. Reply 252 accepts quest 1057. The placed dialogue override SCR 1851 is empty. Dying sets 2043, installs Dialog 2393 if Arronax is a follower, conditionally completes quest 1111 for the triggerer and returns default. Resurrect clears 2043. The same placed actor survives the release. |
| Kerghan DLG 1105 | Reply 385 accepts quest 1031 and sets 2667, 2057 and 2066. At line 395, replies 399/404 acknowledge unfinished work when 2043 is set and 2048 is clear. Replies 397/402 require 2667, 2043 **and** 2048. Line 414 awards completion. |

Warven's MOB comes from the module's `Arcanum.dat`. Arronax's MOB and the bubble sector come from `modules/Arcanum.PATCH1`. The release, death and resurrection SCRs come from `Arcanum2.dat`. CE toggles the focused object's flags, plays the script eye on its named target and checks the target’s current protection before applying combat damage. [CE object switches](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L2016) · [CE EyeCandy](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L2625) · [CE combat damage](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/combat.c#L1432)

The winning `rules/spelllist.mes` is in `Arcanum5.dat`. Raethrys's Disintegrate (34, rows 2700–2707) excludes invulnerable targets and can be resisted. Harm (55, rows 3750–3756) delivers scaled normal damage to a living critter. After release the same actor carries effective object flags `0x00004030` and retains his original defenses.

The **releasingarronax** campaign starts beside the living serpent with 1057 accepted and 2091 clear. **arronax invicible** already has the serpent dead, 2091 set, and 1031 accepted. It is Raethrys’s turn in round four. Ending the turn lets Arronax execute the pending heartbeat with his original identity, equipment and attachments. Both source slots and hashes are recorded under QUEST-024. [Campaign fixtures](KNOWN_ISSUES.md#campaign-playtest--direct-travel-to-the-void)

In the installed replay the weapon rejected the imprisoned target, and a resolved weapon hit dealt zero HP damage. After release the scene draw list omitted record 57, EyeCandy 29 expired, and Raethrys could open the original conversation or initiate a normal attack. In the later campaign Harm reduced HP and weapon strikes killed Arronax. A fresh process restored the death, inventory, followers and quest states. For the dialogue check, the test brought that restored party directly to Kerghan's room and spoke to him. Line 395 offered the unfinished response. All three named checkpoints also passed all-map validation and headless socket interaction checks. The player confirmed that the M140 native acceptance test passed.

From the checkout, launch the imprisoned checkpoint with the optimized windowed build. The other checkpoints are in the same Load Game menu.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m140-playtest" \
  ./target/release/arcanum-rs play --windowed --follow --no-debug --no-rpc \
  --window-size 1280 720 --load-slot 000000000000000018f07ac68b1325830005b0f200000004
```

| Load Game name | Slot ID | Native check |
|---|---|---|
| M140 - Arronax imprisoned | `000000000000000018f07ac68b1325830005b0f200000004` | Raethrys is beside Warven at (353,349). Inspect Arronax at (351,331) and try ordinary weapon targeting. Kill Warven, return to Arronax and let his heartbeat run. In turn-based combat, end Raethrys’s turn with Enter. Check the bubble and quest 1057. |
| M140 - Arronax released | `000000000000000018f07ac7a66cf6530005b0f200000006` | Warven and his hostile allies were defeated in combat. Raethrys stands beside Arronax with her weapon put away. Check the cleared bubble, speak to him, then close dialogue, press R and click him for a normal attack. |
| M140 - Arronax combat | `000000000000000018f07ac3647866550005b0f200000001` | This is the later campaign with quest 1031 accepted. Let Arronax finish his turn, then try Harm and weapon strikes. After lethal damage, save to a new slot and reload. Arronax should remain dead and the assassination assignment should remain open. |

### Native Void playtest

**M134 passed native acceptance.** The player used the portals through ordinary gameplay, explored the Void and reached both Arronax's prison and Kerghan's fortress approach. Additional portals beyond the procedure below also appeared to work correctly. M135 restored entry to the fortress at the end of that route.

From the checkout, launch the windowed release directly into **voidportalsnotworking**. The isolated save store also contains **thevoid**, a little farther from the same first platform.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m134-playtest" \
  ./target/release/arcanum-rs play --windowed --follow --no-debug --no-rpc \
  --load-slot 000000000000000018effd26f04568a30003131c00000003
```

| Start | Ordinary action | Expected result |
|---|---|---|
| **voidportalsnotworking** at (1042,1189) | Walk onto the gold platform at (1038,1191) with the supplied equipment. | Raethrys and Virgil arrive on the prison island at (947,1100). Look for a brief flash and listen for the conveyance sound. Walk off through (947,1101). |
| Prison island | Head to the stairs at (934,1127). Deal with the Araya on the approach, then use the stairs. | Enter the prison at (361,349). Approaching the Dark Champion opens a conversation. Asking to see Arronax and thanking the guard admits the party. Walk through the two doors to the room behind Arronax. |
| **M134 - Before the prison circle** at (351,308) | Take one step onto (351,307). | The party appears at (1077,875) on the fortress island. This circle is a map jump with no attached flash or ring check. |
| **M134 - Fortress island arrival** at (1077,875) | Walk to (1055,872). | Both Dark Champions stand beside the fortress entrance. |
| **M134 - Fortress approach** at (1055,872) | Approach and speak directly to the guard at (1052,870). | DLG 1111 opens at line 1 in this campaign. The guard tells the party to leave. On the M134 executable the closed facade reproduced WORLD-008. |

This sequence was played continuously on Intel HD 520 Vulkan using semantic movement, combat, conversation and object use. The three named M134 checkpoints come from that run. All 1,272 item records matched before and after the journey, including the PC's Vendigroth Device (prototype 15085, instance `2:68edd5cf0317ea489de072b0d07cf444`). The waiting Z'an stayed at (1561,1990) in Vendigroth. The installed regressions also cover two consecutive exterior crossings, both ring branches on all nine scripts, the unconditional return, the prison circle, the castle map jumps and its reputation-gated exit. First-entry sector effects are recorded before checking for replay after a fresh load.

Two further windowed runs exercised the exterior network with the supplied equipment. From **voidportalsnotworking**, SCR 2552 reached the prison island and SCR 2553 at (938,1100) reached (1068,1166). The second landing played both the platform cue and the one-time sector cue. From the fortress island the party stepped onto SCR 2558 at (1061,832), reached the nexus, took SCR 2549 back to (1077,875), then took SCR 2550 at (1080,884) to (942,843). The worn-ring branches and the other island destinations were checked against the installed scripts.

### Kerghan's fortress

**M135 passed native acceptance.** The player entered the fortress, traversed its interior and stepped through the portal into Kerghan’s chamber through ordinary gameplay. Kerghan appeared and greeted the party. The player accepted his appearance, the chamber and its lighting. The conversation advanced through several replies before the response “Then what? What is it you want?” encountered QUEST-025. [Native observations and M136 reference save](KNOWN_ISSUES.md#campaign-playtest--direct-travel-to-the-void)

The exterior passage is scenery 4047, record `872415248:69`. Use routes the player to a cardinal neighbor. With flag 2718 clear, SCR 2644 enumerates the attachee's vicinity, calls Dialog on any actor named 6720 and skips the default. Neither original Dark Champion beside it has that name. With 2718 set, it teleports the triggerer and party to map 5072 at (696,93). The exit at (703,94) uses unconditional SCR 2645 to return to 5007 at (1052,871). These are plain teleports with no authored sound, movie, EyeCandy, or Device operation.

The guard at (1052,870) has Dialog 1111. The guard checks for nearby Arronax, the Bane of Kree, Gorgoth or Kraka-tur first. Any match selects hostile greeting 25. Otherwise evil-path flag 2029 selects greeting 20, which grants 2718 and 2735. With neither condition, greeting 1 orders the player away. Replies 10 or 12 after line 9 provoke combat. Both MOBs carry Dying SCR 2972. The second distinct guard death grants 2718 and both attachments remove themselves on their first successful execution. Combat leaves 2735 clear, which matters to interior Will KOS SCR 2973. [CE object-name check](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L904)

In the isolated Vulkan RPC campaign Raethrys chose replies 3 and 10, fought both guards, and used the passage. Both Dying events identified Raethrys as killer. Variable 1091 advanced from zero to one to two, with 2718 clear after the first death and set after the second. All 1,272 item records, the PC's equipment and vitals, accounts, hotkeys, followers, quests, reputations, global flags and variables matched across entry. Virgil transferred to (696,93) with Raethrys. Waiting Z’an stayed at (1561,1990) in Vendigroth Underground. The PC retained Device instance `2:68edd5cf0317ea489de072b0d07cf444`. Two opponents engaged in the entry hall. After combat the exit returned the party to the Void and the entrance admitted them again.

The party used both interior jump pairs in both directions. Virgil briefly stood on the return pad at (439,71). Walking away drew him off it, and walking back activated the return. An installed-data regression casts Raethrys’s saved Disintegrate on each exterior guard and checks the committed death after the spell removes the corpse. A separate installed-data fixture sets the evil-path prerequisite and reaches greeting 20 by speaking to the original guard. Raethrys’s campaign reached the fortress by combat.

Raethrys and Virgil fought through the halls using their carried equipment, healing and fatigue restorers, and Raethrys’s learned Disintegrate. From (427,112), one ordinary step onto (428,112) brought both to (96,667). Landing SCR 3071 called the original Kerghan at (93,667), actor `2:2ebfa03658b6a746af4aff0dec930380`. His DLG 1105 opened at line 1. Reloading the approach in a fresh Vulkan process and taking the same step reproduced the greeting. Raethrys still carried the same Vendigroth Device. Quests, reputations, global flags and story state matched fortress entry. The RPC run stopped at the greeting with reputation 1068 absent. The installed SCR 3069 regression covers the exit with and without that reputation.

From the checkout, launch the isolated checkpoints with this command. Substitute a slot ID from the table to start later in the route.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m135-playtest" \
  ./target/release/arcanum-rs play --windowed --follow --no-debug --no-rpc \
  --load-slot 000000000000000018f01d33ec17e6ee00039f1600000000
```

| Save menu name | Slot ID | Manual check |
|---|---|---|
| M135 - Before fortress guards | `000000000000000018f01d33ec17e6ee00039f1600000000` | Click the closed passage. Speak directly to the north guard, provoke combat or attack, defeat both guards, then click the passage. |
| M135 - Fortress entrance accessible | `000000000000000018f01d420194255c00039f1600000001` | Use the passage. Check camera placement and party control at (696,93). |
| M135 - Inside Kerghan's fortress | `000000000000000018f01d442ccb430000039f1600000002` | After the entry fight, use the exit at (703,94), re-enter, and follow the halls to the pads at (653,93) and (553,106). |
| M135 - Before Kerghan encounter | `000000000000000018f01edd30db11a80003d5af00000000` | At (427,112), step onto (428,112). Check Kerghan’s opening dialogue, the camera and Virgil on arrival. Stop at the first line. |

### Castle deaths

**M154 · NPC-014.** On map 5072 the winning placements come from `modules/Arcanum.dat` under `maps/void-kerghans castle`. The table identifies one placement per encounter by the first part of its MOB filename and the winning loose prototype under `data/proto`.

| Creature | MOB | Basic prototype | Serialized prototype file |
|---|---|---:|---|
| Dark Champion | `g_fb4f86f6` | 28407 | `028427 - 6675 Dark Champion.pro` |
| Berserker | `g_6b62b803` | 28406 | `028426 - NPC.pro` |
| Bludgeoner | `g_b0c8e75e` | 28411 | `028431 - NPC.pro` |

All three have effective flags `0x4030`, critter flags `0x0c00a004`, critter flags 2 zero and empty inventories. SCR 2973 (`Arcanum2.dat`) is Will KOS, slot 22. Dying, slot 12, is empty. The exterior guards have Dying 2972. A separate Phantom Knight entry (basic 28325) in `rules/monster.txt` attaches Dying 3015. Its `03015phantom-death-spell.scr` invokes spell 217, which hides the subject and creates a proxy. None of the three interior placements inherits this spell.

CE's `critter_notify_killed` returns early if Dying suppresses default handling (as in [M138](#kerghans-shell-and-endings)) or destroys the subject. With no attachment the default runs, removes the actor from combat, credits the kill, starts the death goal and schedules decay unless `OCF2_NO_DECAY` is set. Undead skip the blood effect in `sub_432D90`. On ordinary ground the actor holds the last frame and becomes `OF_FLAT | OF_NO_BLOCK`. The body retains its inventory until looted or decayed. After one game day the decay event drops eligible items and destroys the body. RS [processes due bodies](../src/content/world/inventory/casting/lifecycle.rs) when their sector is active.

With the violence filter off, CE's `combat_dmg` selects fall-down (7) for forced death or damage up to 20. Higher damage selects head (17), leg (19) or torso (18). The installed `ArcanumXBetaPhantom.dat` overrides the 14-frame, 10 fps fall in `Arcanum1.dat` and is the only mounted source of the torso clip. Compare timing with the same archives enabled. The last column gives the RS time to the last frame using integer milliseconds per frame.

| Requested animation | ART under `art/monster/pha` | Frames / fps | Action and final frame (zero-based) | Elapsed |
|---|---|---|---:|---:|
| 7, also 17 and 19 via `art/missing.dat` | `phauwxah.art` | 14 / 12 | 13 | 1,079 ms |
| 18, including the lethal Fireflash replays | `phauwxas.art` | 29 / 24 | 28 | 1,148 ms |

**Method comparison.** CE uses the sum of normal, electrical and fire damage after adjustments. In `rules/spelllist.mes`, Fireflash (22, row 2105) applies scaled fire damage of 15–45. EyeCandy 222 and 223 layer ART 98 and 349 on the target. Rows 2108–2110 destroy only the empty-tile proxy. The 29-frame animation seen on strong Fireflash kills is the shared torso death. Harm (55, row 3755) deals scaled normal damage of 3–40. Either spell can cross the damage threshold. Weapon hits can also specify a body location.

The player saw Bludgeoners vanish after Fireflash, fall and remain after Harm or melee, and Dark Knights retain partial remains after Fireflash. Repeated UAP loads of the same encounter then produced different appearances. [Decoding every frame](../src/content/world/interaction/tests/spectral.rs) found colored pixels in all eight directions. For Bludgeoner palette 2, the normal fall ends with 2,096–2,603 covered pixels. The torso death ends with 2,564–4,868, but its brightest color component reaches only 47/255. Additive blending (`TAB_BLEND_ADD`) can make this frame hard to see. Neither terminal frame is fully transparent. The separate Dark Knight (basic 28447, serialized 28467, monster 29) resolves 7 and 18 to `dknuwxah.art` and `dknuwxas.art` in `Arcanum5.dat`. Both run through visible frame 13 at 11 fps. This is a resource comparison. Without a matching live UAP object trace, the observed visual differences cannot establish removal, hover state or the exact animation requested on each original run.

These are the measured RS results for the Bludgeoner at (401,110) on Easy. Damage is the change in recorded health damage, including overkill.

| Method | Channel | Damage | Death request | Resolved sequence | Creature cue |
|---|---|---:|---|---|---:|
| Fireflash | Fire | 31 | 18 | `phauwxas` 0–28 | 342 |
| Harm | Normal | 9 | 7 | `phauwxah` 0–13 | 341 |
| Staff | Normal | 4 | 7 | `phauwxah` 0–13 | 341 |
| Short Bow | Normal | 4 | 7 | `phauwxah` 0–13 | 341 |
| Disintegrate | Electrical | 40,500 | 18 | EyeCandy 342 takes over | 342 |

**M154 passed native acceptance.** The maintainer deliberately retained Harm’s fall-down animation. The replay’s 9 points of normal damage select animation 7 through the shared damage rule. The Bludgeoner completes all 14 frames before disappearing. Higher damage can still select a different death animation.

**RS choice.** The maintainer chose a consistent disappearance for new ordinary deaths. Nine entries in `rules/monster.txt` share monster ART 13 (`pha`), including actors with their own scripts. The [replaceable rule](../rules/rs_vanish.mes) pairs each opted-in serialized prototype with its required monster ART number. A VFS `rules/rs_vanish.mes` replaces the embedded table. An empty table opts out. Neither undead flags nor visual blending select this behavior.

The lethal transition records the decision once. Dying suppression cancels it. After the whole sequence, including the final frame interval (1,162 ms for 7 and 1,189 ms for 18), the next combat update uses normal body disposal to drop eligible contents, retire hidden items, vacate the tile and remove the actor from targeting. The three placements carry no loot. A mid-fall save retains progress and the pending disposition. A completed save retains the removed identity. Older corpses without the marker keep their original decay times. No kill or reward runs during disposal.

Disintegrate (34, rows 2705–2707) applies 30,000 electrical damage and requests EyeCandy 342 (ART 158, sound 15055, `Callback | Destroy`). On lethal impact the effect takes over from the ordinary fall, plays the creature cue once and retains its own hide, destruction and inventory retirement path. Its callback can resume from a save without repeating the cue. One-shot audio belongs to the mixer and can outlast the actor.

**Sound.** CE's `AGbeginAnimDying` calls `sfx_critter_sound` once at the start of the fall. The later ART marker and the scripts contribute no death cue here. For sound base 340, animation 7 selects 341 and the other death animations select 342. Both rows of `sound/snd_critter.mes` (`Arcanum5.dat`) resolve to `sound/death_knight_die.wav` (`Arcanum2.dat`, mono 16-bit PCM, 22,050 Hz, 3.145 s). The sound can continue past the final frame.

Static inspection of the installed `Arcanum.exe` (SHA-256 `57efb05733949d3b094251811a786fa3bbe9ca9c5382433163c4787adebab077`) agrees with CE on the Dying and decay gates (`0x45DA20`), death goal (`0x5A93D0`), flat and nonblocking flags (`0x42FF94`) and sound branch (`0x42D570`). The branch tests animation 7 before playback. Missing ART substitution in path resolution leaves the requested animation ID intact. RS previously tested the resolved filename. A [lethal head hit](../src/content/world/inventory/combat/resolution.rs) reproduced 341 where the original selects 342. [Fall startup](../src/content/world/inventory/combat/presentation.rs) now uses the animation ID. This changes the event ID for those fallback frames while preserving the sample for these three actors. [Replay and listening checks](KNOWN_ISSUES.md#m154-spectral-death-compatibility)

### Kerghan's conversation

**M136 passed native acceptance.** The player confirmed that “Then what? What is it you want?” plays Kerghan’s cinematic and that the opposing replies in the resumed conversation reach his hostile farewell. QUEST-025 is resolved. M137 follows the choice from the portal save through Kerghan’s transformation and first attack on refusal, or through the authored party changes and next dialogue, transition or ending on joining him. [Four native findings and reproduction steps](KNOWN_ISSUES.md#kerghan-confrontation-follow-up)

The M136 **b4khergan** slot starts on map 5072 at (424,112). Walk onto (428,112) for the original automatic greeting. On Raethrys’s route, replies 4, 47, 80, 85, 89 and 93 lead to line 97. Alternatively, ask about the Dark Elves at 94 and choose 101 to reach the same line. Reply 98 plays Kerghan’s narrated movie. The game advances three hours and resumes on his address to the player at line 117, voice 26. The original turn is modal. The save format has no field for resuming at response 98.

With Virgil active, choose 121. His encounter script checks the party and Kerghan continues at 129, granting rumor 2090. Reply 133 opens the questions at 528 and records the return branch in local counter 1. Ask about his motives (532), return to questions (555), and choose 533 to continue. Replies 130, 146, 157 and 160 reach 165, where 168 challenges him to fight. This route uses the saved party, dialogue conditions and spell state. [SCR rows, VFS winners and cinematic binding](SCR_COVERAGE.md#m136-kerghans-cinematic)

On Intel HD 520 Vulkan at 1280×720, the release presented frame 2,432 of 2,432. RPC reported an active stereo movie sink, suspended world sound during playback, then the original music and `sound/speech/01105/v26_m.mp3` on return. A second windowed run took the Dark Elves reply and started the same movie. XFCE gave the requested 1920×1080 window a 1920×1023 client area. The renderer's fit rectangles at the exact 720p and 1080p sizes are 1280×640 and 1920×960, centered. Readable Classic and world zoom 1 were active. The installed movie test exercised natural completion and the Escape handler. Physical Escape, perceived synchronization and detailed framing have no separate player verdict.

The windowed run reached Kerghan’s floating farewell (DLG 200) and round one of combat through reply 168. SCR 1105 returned at row 79. All 1,272 item records, including ownership and equipment, matched the initial save. Raethrys kept Device instance `2:68edd5cf0317ea489de072b0d07cf444`. Virgil and the existing spell-74 summon entered combat. Waiting Z’an remained at (1561,1990) in Vendigroth Underground. The authored changes included flags 2661 and 2664, rumors 2089 and 2090, Kerghan's Dialog counter 1, and Virgil’s Dialog replacement. Quests, global variables, reputations and story state 22 matched the starting campaign. Ordinary fatigue recovery and world timers ran across the three-hour advance. A fresh release process loaded the confrontation with the same four combatants, Device and script state.

Both named checkpoints are new slots in the isolated M136 store. The first is one step from the portal. The second loads round one for later investigation of combat and transformation.

| Save menu name | Slot ID |
|---|---|
| M136 - Portal to Kerghan | `000000000000000018f0265391c4f1190003f82100000000` |
| M136 - Kerghan confrontation | `000000000000000018f0267f9520d5170003f82100000001` |

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m136-playtest" \
  ./target/release/arcanum-rs play --windowed --follow --no-debug --no-rpc \
  --window-size 1280 720 --load-slot 000000000000000018f0265391c4f1190003f82100000000
```

### Kerghan's confrontation

The M137 isolated store contains byte-identical copies of **M136 - Portal to Kerghan** and **M136 - Kerghan confrontation** with the slot IDs above. Start the portal copy from the checkout:

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m137-playtest" \
  ./target/release/arcanum-rs play --windowed --follow --no-debug --no-rpc \
  --window-size 1280 720 --load-slot 000000000000000018f0265391c4f1190003f82100000000
```

- **Oppose him.** Cross the portal, play the cinematic and continue to line 165. Choose reply 168 (“Enough of this”). SCR 1105 floats farewell 200 and directs Kerghan to attack the PC. The placed robed actor uses serialized prototype 27387 and has no carried items in the checkpoint. His effective Enter Combat attachment (slot 13) runs SCR 2794. Its first statement is action 40 with **basic** prototype 27368. CE creates a distinct object at the same tile, copies rotation and proportional health and fatigue, and destroys the old object. Serialized prototype **27388** supplies the dragon's original ART, stats and natural attack. The dragon’s own Enter Combat SCR 2797 requests sound 8824 and script effects 31 and 32. Let his turn run, ending Raethrys’s turn if necessary, and stop at his first attack roll. The round-one checkpoint also exercises the transition from an older combat save. [CE combat acquisition](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/ai.c#L1845) · [CE prototype replacement](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L1804)
- **Join him.** Reload the portal copy and take the same route through the cinematic. At 165 choose 167, then 198 (“Your offer is tempting. Yes, I will join you...”). The response sets flag 2632, gives reputation 1068 and grants a fate point. SCR 1105 row 53 calls standalone SCR 2719 row 0 with Kerghan as attachee and Raethrys as triggerer. Its winning `Arcanum5.dat` version finds Virgil (6409) in the vicinity and skips him only when flag 2449 is set. In this save, row 68 forcibly removes him from his current leader, Raethrys. Action 22 has **one** object operand, the current loop NPC. Rows 69–71 choose a floating line from DLG 2719 and order Virgil to attack the PC. Waiting Z’an remains in Vendigroth. The active summon stays with Raethrys, and Virgil keeps his equipment and inventory. Rows 99 and 105 call Kerghan’s Dialog at 54 (return) and 55 (open DLG 324). Choose 327 to hear his task at 336. This handoff requests dialogue and plays no ending movie or slides. [CE forced disband](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L1672)

**Other companions.** Nearby Geoffrey (6577) disbands and attacks on joining at SCR 2719 rows 40–47. Torian Kel (6616) speaks in DLG 1879 if present on the cinematic route. Opposing Kerghan at reply 168 takes SCR 1105 directly to row 72, where Torian disbands and attacks Raethrys. Joining him leaves Torian with the player. A focused installed-script fixture covers both choices and both values of Virgil’s flag. With Arronax (6436) in the party, DLG 196 offers 197 in place of 198. SCR 1105 row 18 invokes Arronax’s SCR 1187 and DLG 1187. Insisting on joining can reach row 15, where he speaks, disbands, attacks and calls 2719. This Arronax branch was traced in the resources.

**First attack and scrolls.** The dragon starts with AI packet 9 and inventory source 0. Its prototype defines natural damage ranges of 5–20 for normal, poison, electrical and fire damage. The installed turn-based replay reached an unarmed, five-AP attack roll against a party target. The original dragon heartbeat 2798 counts heartbeats, checks for item names 4004 and 4005 and can create death and attack scrolls (basic prototypes 11139 and 11140). CE evaluates available offensive magick and items alongside ordinary combat actions. The robe-to-dragon transition precedes this heartbeat. The M137 hostile regression ends at the first natural attack. QUEST-027, COMBAT-012 and INV-010 track the later shell and finisher boundary. [CE AI spell selection](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/ai.c#L2326) · [Open findings](KNOWN_ISSUES.md#kerghan-confrontation-follow-up)

**M137 passed native acceptance.** The player saw Kerghan transform into the dragon and attack. On joining him, Virgil left the party and turned hostile, and Kerghan explained his task. Installed-data replays from both checkpoints loaded the dragon’s multi-frame attack ART and resolved a five-AP miss against Virgil. A temporary post-attack save restored the dragon in a fresh process. The join replay reached line 336 with one additional fate point and reloaded with Virgil as the sole hostile. Both reloads checked party state, item ownership and active spell records.

### Reporting the assassinations to Kerghan

The winning `scr/01105kerghan.scr` and `dlg/01105kerghan.dlg` are both in `Arcanum5.dat`. In the two M141 saves quest 1031 was accepted at DLG 384 and flag 2666 is set. Either assignment flag (2666 or 2667) routes Kerghan's Dialog attachment to SCR row 3. It enumerates up to 100 nearby PCs and NPCs with Kerghan as the attachee and the PC as triggerer. Row 4 finds Arronax by internal name 6436 and jumps to row 94. Its sole operand is focus 10, the current loop object. In both saves this is Arronax, ID `2:53870ee904ecf040b79e770f156d41c2`, dead in the chamber.

CE's `SCT_OBJ_IS_DEAD` counts focused objects for which `critter_is_dead` is true. It needs at least one match, and either every object must match or the focus must be an “any” selector. Focus 10 resolves one handle. CE treats a null handle as dead and tests current HP ≤ 0 for an actual critter. At row 94 the preceding name check has identified a real actor. A live Arronax takes the betrayal greeting at line 489. A dead Arronax continues the loop. Rows 5–7 and 95–97 also check names 6449, 6550 and 6551, routing to 495 if one is present alive. After these checks, row 14 opens DLG 395. [CE condition and branch selection](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L952) · [CE current-HP predicate](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/critter.c#L608)

Arronax's Dying SCR 1637 sets flag 2043. Gorgoth, Kraka-tur and the Bane of Kree increment global variable 1088 in Dying SCRs 2870, 2868 and 2396 respectively. Each sets flag 2048 when the count reaches three. All four winning Dying scripts are in `Arcanum2.dat`.

| Native return | Saved conditions | Original dialogue and result |
|---|---|---|
| Arronax alone killed | 2043 set, 1088 zero, 2048 clear | Reply 399 at line 395 floats line 410, “Then do so and return.” Quest 1031 stays accepted. |
| All four killed | 2043 set, 1088 three, 2048 set | Reply 396 (2666 and 2048) reaches line 414. Its `qu1031 4` completes the quest. Reply 415 calls SCR row 98 and action 132 requests the ending. The other assignment path uses reply 397, which requires 2667, 2043 and 2048. |

This handoff goes straight to the ending slides. With flag 2056 clear and 2632 set, `modules/Arcanum.PATCH1` SCR 997 rows 18–21 select only slide 1 on this campaign. The winning `rules/slide.mes` pairs `slide/DeadWorld.bmp` with `sound/speech/slide/v41_m.mp3`. Let the 25-second recording finish to return to the main menu. The Device and Falchion scripts request their Bink movies separately. [CE ending and menu dispatch](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/ui/anim_ui.c#L182)

From the checkout, run either command with the fixture store selected. Talk to Kerghan and choose the matching report above. For native acceptance, capture the available report at line 395 in each save and the Dead World slide on the completed route. Confirm the narration finishes and Classic returns to the main menu. [Exact save names and hashes](KNOWN_ISSUES.md#m141-native-playtest)

```sh
export XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m140-playtest"
# All four dead
./target/release/arcanum-rs play --windowed --follow --no-debug --no-rpc --load-slot 000000000000000018f0e101f2edd9b8000682850000000a
# Only Arronax dead
./target/release/arcanum-rs play --windowed --follow --no-debug --no-rpc --load-slot 000000000000000018f0e0afdc0ddaaa0006828500000006
```

### Kerghan's shell and endings

The campaign dragon starts at 1,300 HP. Its installed prototype supplies resistances of 72 normal, 23 poison, 48 electrical and 90 fire. Taking Damage SCR 3087 reads the attachee's current and maximum HP at row 0. RS previously rejected that read, which vetoed ordinary hits despite the correct dragon target. Above 50 current HP the script allows damage. At 50 HP or less **before** a hit, it creates shell 27389 at the dragon's location with proportional HP, plays script eye 33 and casts spell 209 on the replacement. CE abandons the incoming hit when its original target has been destroyed. A lethal blow from above 50 HP can instead reach the dragon's Dying SCR 3061. [CE damage dispatch](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/combat.c#L1422)

The shell carries `OCF2_NIGH_INVULNERABLE`. Winning `rules/spelllist.mes` entries 13450–13464 paralyze it, apply the original effects and heal 7 HP each maintenance interval of eight game seconds. Heartbeat SCR 2796 leaves the shell in place through 720 HP and transforms it back to the dragon above 720. In turn-based combat CE executes Heartbeat on the current NPC before AI. All three installed forms carry `OCF2_NO_DISINTEGRATE`. Ordinary Disintegrate is rejected during Begin, before damage and destruction callbacks. There is no authored Disintegrate cast count. [CE spell exclusion](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/magictech.c#L3387)

| Route | Installed trigger | Handoff |
|---|---|---|
| Vendigroth Device | Use SCR 2862 checks the extra object's name, 6711. On a different target it requests line 1 on the triggerer and skips default use. The installation has no DLG 2862. | On the shell, an eye request for entry 438, an eight-game-second call to row 3, movies 3 and 5, then action 132. The script falls through on the initial invocation. It leaves the Device with its owner and writes no quest flag or HP. The winning script eye table has no entry 438. |
| Kryggird's Falchion | At the altar, InsertItem SCR 1239 sets flag 2363, enumerates scenery near the placed item, toggles name 1672, and checks active followers for name 6449. It replaces its own attachment with 2910. The backpack must have room. | CE lets a weapon with item flag `OIF_UBER` damage a nigh-invulnerable critter. On lethal damage the shell's Dying SCR 2863 requests eye 74, schedules row 2, and falls through to movies 2 and 5 and action 132. |
| Lethal dragon hit | Dragon Dying SCR 3061 | Movies 2 and 5, then action 132. |

The installed movie table binds the Device death cinematic (3) to `movies/91568.bik` (363 frames), the Falchion death cinematic (2) to `movies/51169.bik` (302 frames), and their common follow-up (5) to `movies/G0021.bik` (414 frames). The M136 campaign fade plays each request. Escape dismisses the current movie. After both requests, action 132 hands control to the slide viewer. Winning SCR 997 comes from `modules/Arcanum.PATCH1`. Its special endings check flags 2050–2055, 2056 and 2632. The ordinary branch calls SCR 2928 and subsequent regional scripts. On Raethrys’s Device route these queue slides 10, 12, 20, 33, 39 and 44. The existing slide viewer reads their bitmaps and recordings from `rules/slide.mes` and returns to the main menu. The terminal request prevents the delayed script call from issuing the same movies again. A save taken at the handoff preserves both pending movie IDs. [CE slide selection and playback](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/ui/slide_ui.c#L89)

**Joining and the Void Ring.** Join at 198, then choose 327, 337 and 362. Reply 362 at line 361 enters SCR 1105 row 68 through destination `-68`. Action 66 creates basic prototype 8278 (serialized 8298) at Raethrys's location and attempts transfer to her inventory. Row 69 opens line 364. Reply 365 leads to line 382, which mentions quest 1031. In this campaign reply 385 accepts the assignment, sets flags 2667, 2057 and 2066, and ends the conversation. Kerghan directs Raethrys to wear the ring at the portals, kill Arronax, Gorgoth, Kraka-tur and the Bane of Kree, then return. Virgil remains hostile. The assignment has no immediate ending. [CE item creation and transfer](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L2110)

**Native acceptance.** In M138 the player confirmed that Kerghan’s original ending cinematics play and that Raethrys can collect and equip Kryggird’s Falchion at the altar. In M139 the player loaded the previously failing checkpoints and equipped and used the Void Ring. The older campaign’s fortress admission state was checked in installed replay. [Falchion checkpoint loading and deferred weapon discrepancy](KNOWN_ISSUES.md#save-002--prepared-falchion-checkpoints-fail-to-load-from-the-native-load-game-menu) · [Fortress admission evidence](KNOWN_ISSUES.md#world-014--kerghans-castle-entry-fails-after-loading-an-older-pre-falchion-campaign)

**M138 playtest.** From the checkout, launch directly into the Device checkpoint with the isolated store.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m138-playtest" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --follow --no-debug --no-rpc \
  --window-size 1280 720 --load-slot 000000000000000018f03a642af38fae00049c0d00000005
```

| Save menu name | Starting point |
|---|---|
| M138 - Kerghan's first dragon turn | The replacement dragon has made its first attack roll in round one. |
| M138 - Dragon before the shell | The dragon is alive at or below 50 HP. Land another hit. |
| M138 - Shell with Vendigroth Device | Spell 209 is active. Use Raethrys's original Device on the shell. |
| M138 - Device ending | The successful use has queued the original death movie and its follow-up. |
| M138 - Falchion from the altar | Post-pickup checkpoint. The player found the altar empty and the blade absent from inventory. RPC reported it equipped. INV-012 is deferred. |
| M138 - Shell with Kryggird's Falchion | The blade is equipped and the protective shell is active. |
| M138 - Falchion ending | The lethal sword strike has triggered the shell's Dying script. |
| M138 - Before the Void Ring dialogue | The post-disband dialogue continuation is pending. Choose 327, 337 and 362. |
| M138 - Kerghan's Void Ring task | Written after quest 1031 acceptance. The player confirmed the ring is present, equippable and functional after loading. |

The hostile checkpoints use real weapon impacts, Harm and game-clock recovery between casts. The replay shortens the fight by omitting intervening AI turns. The Falchion route starts at **falchiion** and shortens the trip from the altar to the original chamber portal. This older source has Virgil and waiting Z’an and predates the maintained summon. The M136 Device and joining routes retain that summon. Dialogue turns and movies are modal. The pre-ring checkpoint saves the queued conversation immediately after disband, and the ending checkpoints save the movie requests before playback.

Separate installed regressions reload the first dragon turn and the Falchion shell, then issue normal player attack orders. The dragon loses HP and its Classic examination data reports the same remaining HP and percentage. The shell's lethal Falchion hit dispatches Dying once, skips the default corpse fall and decay, and queues movies 2 and 5. The Device regression uses the backpack and hotkey targeting paths. On reload at its ending handoff, Escape dismisses each movie and the scheduled callback leaves the finished encounter alone.

The four source checkpoints in the isolated store match their original files byte for byte.

| Source save | SHA-256 |
|---|---|
| b4khergan | `48c270d0215ba40fdce992ce64bbe5e52815bf103a5ff92346951e99fe222bae` |
| M136 - Portal to Kerghan | `71273c021a76626586e6879b9f6afe283c14d30d01e298377bec808afbc73faa` |
| M136 - Kerghan confrontation | `b046f08f4ff1c702504b11065baac3dac982bc920b935758e56ed0742be344a2` |
| falchiion | `5f1badc371fe7dd474642fb51654641f5ab29413644ba42abb5725e256c30477` |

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

## Pelojian's Pool

Map 5000 places five rune sceneries around (28388,31169). Their tile SCRs in `Arcanum5.dat` check that the stepping critter is the PC and the local PC wears an item named 2848. Five switched-off NPCs running heartbeat 2231 restore the off ART when their respective reset flags are set. The four written cantos and mural give clues. The tile scripts check neither the books nor their reading history, the college circuits, game time or quest status.

| Symbol | Tile | Sector record | Tile SCR | Scenery name | ART off → on | Reset GF |
|---|---|---|---:|---:|---|---:|
| Star (Truth, Temporal) | 28393,31167 | 32614908347:277 | 2226 | 1647 | 65 → 66 | 2513 |
| Spiral (Power, Phantasm) | 28384,31169 | 32682017211:1 | 2227 | 1648 | 67 → 68 | 2514 |
| Stick figure (Spirit, Nature) | 28387,31174 | 32682017211:12 | 2228 | 1649 | 69 → 70 | 2515 |
| Cross-circle (Material, Fire) | 28387,31165 | 32614908347:275 | 2229 | 1650 | 71 → 72 | 2516 |
| Magick (Pelojian) | 28393,31173 | 32682017211:11 | 2230 | 1651 | 73 → 74 | 2517 |

GV 1071 counts correct entries. An already counted rune returns immediately. A later rune out of sequence lights itself, resets the counter to zero and requests that the other four go dark. Star also requests those resets on a fresh start. Correct final entry raises GF 2552 and leaves the counter at five. The tile scripts emit no sound. Removing the amulet preserves progress. The hidden controller can finish the encounter after the amulet is removed.

The campaign's placed item `2:4c8de83dcc171c4b8da1a798de089c06` is armor prototype 8181, medallion slot, name 2848. Both its inventory and paper-doll ART resolve to `art/item/i_dorianamulet.art`. It starts unidentified and uses original game description 30864. The winning archive table in `modules/Arcanum.PATCH6` omits this row. The earlier module patch 1 and base module table contain “Pelojian's Amulet”. The existing archive-only missing-row lookup restores that label while retaining loose and mod override precedence. It has no Wield or Unwield SCR.

**The center contains two different NPCs.** The original dead dwarf (prototype 17092, name 6721, GUID `2:997bb4f5c89ee54c95e6594ab93192da`) has 32000 damage, a flat death pose and no decay. The fountainwater scenery covers his body. Highlighting the flat body over the completed scene exposed its horizontal silhouette. Its hover tint belongs in the body's draw layer. The pool's Examine SCR 3031 supplies its own time- and distance-dependent label. The separate switched-off controller (prototype 17087, GUID `2:fea5308663912f4dbcdfe3be4300187f`) runs SCR 3022 from `Arcanum2.dat`.

| Active controller state | Authored behavior |
|---|---|
| 00:00 through 01:59 | Within four tiles, play script EyeCandy 28 and cast spell 136 on the dead actor. Within five tiles, invoke his Dialog attachment. An unsolved pool floats line 52 once per appearance. Completion permits the greeting even after a silent visit. |
| From 02:00 through 23:59 | Clean up an active midnight visit first. With GF 2552 set, cast spell 136 on the same actor, play EyeCandy 28 and schedule SCR 1921 with him as owner and the PC as triggerer. Its delay is one real second, eight game seconds. This branch has the controller's vicinity search and no separate PC distance test. |
| After the farewell | GF 2553 sends the next heartbeat to cleanup. Stop spell 136 on its target, play EyeCandy 28 and remove the controller's heartbeat. |

Spell 136, Conjure Spirit II, sets the sustained spoken-with-dead flag. The apparition uses additive ART 384 on appearance, loops ART 385 while present, and plays 384 in reverse on disappearance. Water EyeCandy 28 uses ART 383 and SFX 9010. This is a casterless scripted effect on the existing body. CE's `script_execute_action`, spell target/termination logic and `object.c` overlay ordering provide the execution and presentation references.

SCR 1921 accepts a dead owner and checks GF 2552 and its farewell local. DLG 1921 opens automatically on line 1 and completes quest 1139. The original level-28 award is 9,900 base XP with zero alignment change. Normal response 17 and low-intelligence response 22 lead to line 25, whose `mm 22` marks Vendigroth Ruins. Normal speech can return to the menu, ask about the device, the player's role, the future and Vendigroth's history, then leave after obtaining the location. Low-intelligence characters also have an early exit. Farewell line 48 sets LF 2 and response 49 sets GF 2553. The installed dialogue supplies no voice IDs, rumours, story-state change or additional journal note. Area 22 in the winning `mes/gamearea.mes` is at tile **(19704,37452)**, displayed as **307 W, 585 S**.

### M133 campaign verification

The daytime replay started from a copy of **M132 - Amulet and four cantos**, used ordinary equipment and pathfinding, and checked the counter and installed ART after each crossing. Loading checkpoints preserved the original spirit binding and its pending dialogue call. Normal responses covered the optional question branches. A separate disposable replay tested the midnight window, both follower equipment states, a follower crossing while the PC wore the amulet, removal during and after the sequence, and the low-intelligence dialogue tree. That replay left the cantos on the ground.

The final campaign save retains both followers and all 1,262 item identities from the starting save. Only the two medallions changed inventory slots. The PC stayed at level 35 and went from 515,759 to 525,659 XP. The only changes to global variables, global flags and quest statuses were GV 1071, GFs 2552/2553 and quest 1139. A comparison also found normal clock, NPC schedule and heartbeat activity. The replay selected the new destination through the atlas, routed from an eligible exterior sector, advanced one journey step, and tested the tower round trip.

On the 1280×720 Intel HD 520 Vulkan release the before-final frame shows four illuminated symbols and dark Magick. Walking the final tile via RPC turned it purple, played SFX 9010 through the effects channel, and opened line 1 over the glowing figure in the pool. The original response advanced to line 25, which marked area 22. In a fresh process the revealed save retained the quest, XP, marker, party and detached controller. Walking through the east pillar exited at (28454,31171), still in Tulla town map 12. At (28484,31171) the live map interface reported town map 0 and travel eligible.

**Native acceptance passed.** Using ordinary inventory and movement controls, the player equipped the amulet, activated all five plates in order, saw Pelojian appear and spoke with him to discover Vendigroth Ruins. The ritual and its visual presentation matched the player’s recollection of vanilla. In the same campaign the player traveled to the ruins, recovered the Device and returned to the Ring of Brodgar near Roseborough. The banishment sequence transported the player into the Void, where onward portal travel was blocked. [Void portal finding and reference saves](KNOWN_ISSUES.md#findings-in-the-void)

The acceptance store is separate from the M132 and campaign stores. From the repository directory, start at Star with the following command.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m133-playtest" \
  target/release/arcanum-rs play --windowed --no-rpc \
  --load-slot 000000000000000018eff7ae2a9f58f40002fb4300000001
```

| Save menu label | Slot |
|---|---|
| M133 - Before Pelojian ritual | `000000000000000018eff7ae2a9f58f40002fb4300000001` |
| M133 - Before final pressure plate | `000000000000000018eff7b2e6d365a20002fb4300000007` |
| M133 - Pelojian apparition | `000000000000000018eff7b4168432900002fb430000000a` |
| M133 - Vendigroth Ruins revealed | `000000000000000018eff7b5482164190002fb430000000c` |

For native comparison, hover over the water before equipping the amulet. Equip it in the medallion slot and walk the five carvings in the order above. Watch the water, listen at the final rune, and wait for Pelojian's greeting. Ask where the ruins are, finish the farewell, then check the world map and the party. The before-final save starts one tile from Magick. The apparition save resumes with its timed greeting pending.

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
