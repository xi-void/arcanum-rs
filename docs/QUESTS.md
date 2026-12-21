# Quests and the Classic logbook

Click the logbook icon or press **L** to open Quests. Turn spreads with the
book arrows, **Page Up** and **Page Down**, or the mouse wheel over either page.
Use **[** and **]** to scale the logbook with the top and bottom HUD.
**Escape**, **L**, or the logbook icon closes it.

## Original state and resources

The local player character starts with every quest unknown. The module's
separate global quest state starts at Accepted, signifying that the quest
remains available. The logbook lists known quests by game time of the latest
state change. It uses the classic status label Accepted for both Accepted and
Achieved. The developer readout reports the exact state.

The ordinal states are Unknown (0), Mentioned (1), Accepted (2), Achieved (3),
Completed (4), Other Completed (5), and Botched (6). Progress can skip states.
Equal and backward writes leave the quest unchanged. Completed,
Other Completed, and Botched are terminal for normal writes. A botch retains
the player's prior state internally. Botching a quest before the player learns
about it leaves it out of the journal. Global completion or botching affects
subsequent player writes according to CE's `quest_state_set_internal`.

`dlg/*.dlg` uses `qu ID STATE` for an exact condition or a state write.
`qa` and `qb` are inclusive lower and upper bounds. SCR condition opcodes
6 and 7 read the object/PC and global state, respectively. SCR action opcodes
16 and 17 write local-PC and global quest state. Party and object selectors
that require additional runtime systems are deferred. Flags and variables
even with the same numeric ID are separate script records. Failed dialogue
continuations roll back their quest writes with their other staged writes.

The VFS resolves `mes/gamequestlog.mes`, `mes/gamequestlogdumb.mes`,
`mes/logbk_ui.mes`, `rules/gamequest.mes`, and `rules/gameinit.mes`. The
low-intelligence text applies at Intelligence 4 or below and falls back to
the normal description. The journal uses the authored starting year and
CE's twelve 30-day months. Native saves carry both quest stores and each
player record's timestamp and source. Older saves initialize absent stores
to the new-game defaults.

CE references are `game/quest.c`, `game/dialog.c`, `game/script.c`,
`game/gameinit.c`, `game/timeevent.c`, and `ui/logbook_ui.c`. Classic
loads the original logbook ART, fonts, and tab and page geometry through
the [theme system](UI_THEMES.md).

**Quest giver reaction (M168).** CE `quest_state_set_internal` raises the
speaker's reaction to at least 41 on acceptance and adds 10 on completion.
Both effects go through the ordinary reaction modifiers. They apply once
per new personal state after global overrides, in sequence with any explicit
dialogue changes. Without a reacting NPC there is no recipient. Loading an
older save keeps its existing reaction and never replays a past transition.

## M149 — Shrouded Hills teller

**SH-006 resolved.** The player [accepted both robbery branches](KNOWN_ISSUES.md#m149-native-checks)
and the M149 scope of PROG-003, including Hero replacement, Outlaw recognition
and persistence after reload.

The withdrawal threat checks the equipped weapon subtype. A pistol (6) or
rifle (10) leads to surrender. Other subtypes lead to dismissal. The paired
replies below are for ordinary speech and Intelligence 4 or below.

| DLG 1279 | Outcome |
|---|---|
| 13 → 14/16 | Leave peacefully. No key, alarm, reputation change or guard order. |
| 13 → 15/17 | Call the nearby bank guards only. The teller keeps the key. |
| 10 → 11/12 | Line 10 removes Hero (1049) and grants Outlaw (1050). Continuing transfers the teller’s back-room key, sets 2116 and 2126, and starts the escape and alarm. Nearby Doc Roberts responds before the guards. |

The teller gives combination **12-03-70**. Both [original checkpoints](KNOWN_ISSUES.md#shrouded-hills-bank-checkpoints)
already know it from Jacob. The threat leaves quest 1059 Accepted. Opening
the safe and taking its gold are separate events. The [alarm script](SCR_COVERAGE.md#m149-bank-dialogue-and-alarm)
can repeat the teller’s cry on later contact without granting another key or
reputation. The winning `modules/Arcanum.PATCH1` rules apply Hero’s +15 and
Outlaw’s −500 to origin 1. The teller herself has origin 46.

The player also received Outlaw with no guard present. Line 10 grants it
before the [guard loop](SCR_COVERAGE.md#m149-bank-dialogue-and-alarm).
A vanilla comparison and a separate nighttime playthrough remain non-blocking.

## M148 — Shrouded Hills bank safe

**SH-007 resolved.** The player confirmed all eight native checks passed.
Accepting Jacob Bens’s job (quest 1059) grants a slip with the combination.
Opening the safe sets flag 2106. Taking the 500 gold starts the
[deadline](SCR_COVERAGE.md#m148-bank-safe-callback), including through Take All.

With the job accepted and 2106 set, the standard reply requires and deducts
250 gold. Timely payment completes the job once (+1,000 XP, −25 alignment).
If the deadline passes first, flag 2115 blocks payment and Jacob gives line
136. The journal still shows Accepted. A completed or botched job ignores
the pending callback. [Replay saves and evidence](KNOWN_ISSUES.md#shrouded-hills--world-interactions)

Two comparisons remain **non-blocking**. After a pickup at 11:06:56, check
in live vanilla whether payment closes at noon or 12:06:56 the next day.
With Intelligence 4 or below, compare gold and quest status before and
after DLG 1278 reply 15. It checks for 250 gold but omits reply 9’s
explicit deduction.

## M122 — Pillar of Truth

The player confirmed that the Pillar of Truth works in the corrected native
build. To revisit it, load **bmm crazy dwarf** in Classic and click the carved
column to the right of the campfire. On a copy of that save, the first page
of the inscription revealed the Isle of Despair lead. The final page added
the banishment entry to **Rumors & Notes**. Closing the inscription completed
the Bates-journal quest, and saving to a new slot and reloading retained all
three changes.

Gudmund directs the player to the column. Speaking to him alone leaves the
lead unknown. Ashbury can be marked separately by asking the Tarant ship
captain where it is. Edward Teach's greeting still blocks the subsequent
500-gold passage. See QUEST-008 and DLG-010 in [Known Issues](KNOWN_ISSUES.md).

## Reputations

The Classic logbook's Reputations tab shows the PC's awards in acquisition order. Each entry uses the game time and the module description from `mes/gamereplog.mes`. Older saves containing only IDs show the description without a date. Adding or removing an award lights the logbook button until the book opens. Repeated awards retain their original time.

DLG uses positive and negative `rp` operands to test presence or absence and to award or remove an ID. SCR condition 33 and actions 72 and 73 use the focused object. Only the PC holds reputations. Each definition in `rules/gamerep.mes` lists three recognized factions, followed by signed reaction adjustments filtered by NPC origin and faction. A zero filter matches any value. Multiple matching adjustments add together. The `progression` developer command exposes the saved IDs, acquisition minutes, resolved descriptions and rule sources.

In Shrouded Hills, killing the three robbers enables Doc Roberts's reward conversation. Line 186 of dialogue 1280 completes quest 1060 and awards reputation 1049. The bank teller's armed hold-up branch explicitly replaces 1049 with 1050. Other campaigns and quests express such replacements through their own content.

## Blessings and curses

The yin-yang tab uses `journal-blessings`. The two PC award lists retain ID and acquisition time. Each record occupies a bank of ten in `mes/gamebless.mes` or `mes/gamecurse.mes`. Classic follows CE's `logbook_ui_format_blessing_or_curse` and prints the acquisition timestamp followed by the original name (field 0). Blessings use blue ink and curses use plain red. Field 1 selects the stat effect. The bottom message panel uses field 2 for the acquisition description.

Within each list the book keeps acquisition order. CE's merge takes the next blessing when the two head timestamps differ and the next curse when they match. RS compares game seconds. Older saves provide only minutes and use numeric ID order for ties within one list.

SCR actions 25–28 add and remove blessings and curses on the PC. A new acquisition produces the module's message 1000 and the matching interface sound. Explicit removal clears that grant. Reading the book, repeating an award and restoring an existing save are silent. Character statistics resolve the same active records alongside background, equipment and other character effects. [M147 checkpoint](KNOWN_ISSUES.md#m147-arbalah-checkpoint-and-native-checks)

### Arbalah's blessing and death in the installed campaign

D2786.9 gives the priest the original artifact (name 5697) and completes 1159. The 1,700 XP and +100 raw alignment apply here. Dismissing line 260 with response 261 invokes S2786.4, action 25 on the player, granting **blessing 67**. The winning module PATCH1 `mes/gamebless.mes` entries 670–672 supply the name, effect 327 and feedback. Loose `data/rules/effect.mes` 327 adds **5 to Beauty reaction**, leaving Beauty itself alone. The Classic sheet reads the computed Reaction Modifier. The acquisition uses the message panel, dated blue journal entry and sound 3002 (`sound/bless1.wav`). Loading the grant stays silent.

Arcanum2 S2788 (Dying) sets f2643, requests removal of **blessing 670** from the local PC and requests a botch of 1159. CE `script_execute_action` passes the ID through to `bless_remove`, which matches the actual grant ID. The script appears to use the message key instead. It never grants a curse. The winning `mes/gamecurse.mes` supplies no corresponding Arbalah curse. There is no authored curse modifier, curse notice, jingle or visual effect on this death. This probable data mismatch is preserved. No conversion of 670 to 67 is appropriate in the engine.

**Vanilla reference, confirmed by the player during M160.** Killing Arbalah immediately gives no curse. Killing him after receiving the blessing retains it. The player also accepted the RS quest outcomes. The [missing information-box icon](KNOWN_ISSUES.md#classic-hud-feedback-and-tooltips) remains a separate presentation issue.

The [installed regressions](../src/content/world/interaction/tests/arbalah.rs) kill Arbalah before the first conversation, before hand-in (Accepted → Botched, no award) and after farewell (Completed stays terminal, original timed +5 retained through a map change and fresh process). Level-25 kills yielded −12 raw alignment and separate combat XP. Per-hit rounding varied the total (186 and 192 observed). Death leaves Fate and reputation unchanged.

Brehgo's curse describes **his** bound spirit. The immediate kill lets the player report via D2789.7 for 1,700 XP. Boasting at 125 separately costs 100 raw alignment. The post-blessing report through 7/113/123 also completes 1158 and leaves alignment unchanged. D2789.185 instead botches 1158 permanently. A later release through 253 still costs 50 raw alignment without paying completion XP. Both release paths set f2645 and end spell 216.

## Installed-data fixture

Use `rpc coc 5000 70111 92211` near the waterfront **Halfling Wizard** at
(70113, 92211). The object is `2:dafc7a5f7a75ae4383df6330af956658`,
prototype 17202. Both resource variants use that object and its Dialogue
attachment 1034. Left-click the NPC and choose **Sure.** Speaker line 22
writes Mentioned for quest 1009. The rendered **Ask away.** response is
line 23 in both variants and has an empty effect field.

| Winning resources | Result of clicking **Ask away.** |
| --- | --- |
| Fixed original riddles, DLG from `Arcanum5.dat` and SCR from `Arcanum2.dat` | The positive link opens speaker line 26 directly. Answer **A clock** for Accepted. |
| Optional `ArcanumXRiddlers.dat` from the test installation, winning both DLG and SCR | The negative link `-18` enters SCR statement 18 (zero-based). `SAT_RANDOM` (action opcode 37) rolls an inclusive 1–5 into script temporary 0. The following SCR branches open one of dialogue lines 26, 47, 53, 59 or 65. A correct answer advances the quest to Accepted. |

Capture `rpc pos` just before and after a real click on **Ask away.**.
The randomized variant reports the resulting SCR outcome in
`dialogue.active.continuation` and the advanced stream in `scripts.random`.
A rejected response reports `dialogue.last_result` and discards its staged
writes and draws. Save after closing the conversation and before asking the
riddle to replay the same question from that save.

M72-R's original progression test used the fixed variant. Native verification
with the installed randomized archive used the same waterfront NPC, clicked
response 23, and replayed the same riddle after quitting and loading a save from
before the draw. Correct answers advanced the journal through Mentioned,
Accepted, Achieved, and Completed. Use `rpc coc 5000 70201 91992` near the
second riddler and `rpc coc 5000 70170 91953` near the third. With the randomized
archive, the answer depends on the question. Close dialogue before saving
with **F7**. After restarting, press **F8** and open Quests again.

`rpc pos` reports `quests.entries` with the exact state, resolved text,
original rules, and last DLG line or SCR statement (zero-based) and object that
changed it. `scripts.quests` includes the complete player and global stores.
`ui.hud.journal` reports the current spread and physical page and control
bounds. `world-scan` reports static quest message coverage and VFS provenance
under `research.quest_resources`.

The remaining logbook tabs, generated quest responses, unbotch operations,
quest completion sound, and
additional authored reward actions are deferred. In the randomized variant,
the first riddler's wrong answers in `dlg/01034riddler1.dlg` combine a Botched
write with `fl 33`, an unsupported floating line. Those choices stay disabled.
The third riddler's correct answer commits Completed, then opens speaker line
16 in `dlg/01036riddler3.dlg`. Its mixed reward effect
`in -5700, gf2730 1, rp 1071` uses the shared inventory, flag and reputation operations. The prize branch awaits a separate gameplay recheck.
Completing an eligible quest awards XP through the installed quest reward class and changes base alignment by the second column of the original quest rules.
Reopening a resolved riddler's conversation may also require floating dialogue.
