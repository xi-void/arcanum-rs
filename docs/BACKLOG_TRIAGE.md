# Campaign coverage and backlog triage

## Proposed work after M169

M170 merged in PR #178 and M171 in PR #179. M172 merged in PRs #181
(factory raid and gate), #182 (interior guards) and #183 (mansion sale).
M173 closed with PRs #184–187 and the Kree staff replay in #188.
M174 closed with Princess Aria (#189), Prince Auguste (#190) and the
return of Aria's amulet (#191). M175 starts with the Black Root Riddlers.
M176 onward remain proposals.
The [22 December native routes](QUEST_COVERAGE.md#tarant-and-cumbria-native-routes)
and [save index](SAVEGAMES.md#tarant-and-cumbria-playtest) define the
starting evidence. Priority describes impact within a route. The maintainer confirmed
the [interior guard greeting](KNOWN_ISSUES.md#bates-mansion-guards) after
admission. The intact gate has a separate native check.

| Proposal | Scope and regression controls |
|---|---|
| **M170 · Follower character sheets and recruitment dialogue** | [Native checkpoints](SAVEGAMES.md#m170-follower-checkpoints) cover PARTY-005, player and follower advancement scheme selection, optional per-follower manual spending, Harm, Weaken, PARTY-006 and DLG-013. |
| **M171 · Follower crafting and sustained spellcasting** | [Native checkpoints](SAVEGAMES.md#m171-follower-checkpoints) cover authored manufacturing orders, shared party ingredients, individual expertise, advancement, repeated offensive choices, healing and maintenance. |
| **M172 · Bates factory, mansion, guards, door and ownership** | Resolve [QUEST-032](KNOWN_ISSUES.md#bates-factory) through the midnight raid, reporting to the captain, quest completion and an audience with Bates alive. Keep guards neutral on authorized entry (QUEST-007) and retain Appleby's route. Compare DLG-008 at the entrance, [DLG-014 and NPC-015](KNOWN_ISSUES.md#bates-mansion-guards) inside, [LOCK-001](KNOWN_ISSUES.md#lock-001--remaining-access-dependencies) on exit and [NPC-011](KNOWN_ISSUES.md#bates-mansion-sale) seller activation and ownership after reload. |
| **M173 · Tarant services and equipment · Closed** | Native acceptance passed for [paid repair](KNOWN_ISSUES.md#trade-001--merchant-service-and-equipment-dependencies), [Magick Shoppe purchases](KNOWN_ISSUES.md#perf-002--magick-shoppe-purchase-latency), [address signs](KNOWN_ISSUES.md#world-015--tarant-residential-addresses) and [Shadow Shield](SCR_COVERAGE.md#tarant-script-diagnostics). The player also confirmed the [Kree staff](KNOWN_ISSUES.md#m155-campaign-saves) and its hexed animation. |
| **M174 · Dernholm royal quests · Native acceptance passed** | [Princess Aria](QUEST_COVERAGE.md#m174-princess-aria) (1001), [Prince Auguste](QUEST_COVERAGE.md#m174-prince-auguste) (1002) and [returning Aria's amulet](QUEST_COVERAGE.md#m174-amulet-return) (U19) passed native acceptance. Installed replays cover the hand-in before and after reporting to Praetor, including during revenge. The player confirmed [Lianna's quest and Norian's delivery](QUEST_COVERAGE.md#tarant-and-cumbria-native-routes). The other encounter order and ending slides are separate checks. |
| **M175 · Black Root · In progress** | [The Riddlers](QUEST_COVERAGE.md#m175-the-riddlers) (1009) passed native acceptance. Installed replays cover randomized questions, wrong answers, combat and the [Mysterious Gem](KNOWN_ISSUES.md#m175-mysterious-gem). Next are Liam's Workshop (1119) and the summoning portal (1120). Compare journal order, Lydia's report, destruction and creature cleanup. Retain the M163 and M168 controls. |
| **M176 · Bow mastery** | Follow Kietzel's relocation (U06) and 1004 through the Ruins of Szabo. Compare returning and keeping Ecclesiastes, training and reputation. |
| **M177 · Throwing mastery** | Compare Clarissa's practice branch (1153) and mastery quest (1097), the K'na Tha switches and returning or retaining Azram's Star. Verify rank independently of journal completion. |

Keep the [regional inventory](QUEST_COVERAGE.md#regional-testing-order),
technical debt and deferred mechanics below. The M142 classification and
M143–M158 sequence retain their historical scope.

## M169 regional trainers and the two knights

**Closed · Native acceptance passed.** The maintainer verified the cure,
Melee and Dodge mastery and the corrected [Roseborough reunion](SAVEGAMES.md#m169-reunion-retest)
of Druella and Adkin Chambers. The [bounded departure](SCR_COVERAGE.md#one-shot-departures)
deliberately covers a missed pulse possible under CE scheduling. Vanilla
timing remains unverified.

See the [regional trainer inventory](TRAINER_COVERAGE.md), the
[linked quests](QUEST_COVERAGE.md#skill-training--04) and
[native checkpoints](SAVEGAMES.md#m169-regional-training).
Carry ordinary services and associated skill masteries into each regional
pass. Track mechanical verification separately from acquiring a rank.
Magickal college trials and the Ancient Gods sequence remain separate.

## M168 Black Root inn and smithy

**Closed · [Native acceptance granted for the tested route](SAVEGAMES.md#m168-black-root-playtest).**
The maintainer accepted the Hallaway and Garret gameplay observed during
the campaign playtest. The [automated branch matrix](QUEST_COVERAGE.md#m168-hallaway-and-garret)
records individual outcomes separately, including U05 and the quest giver reaction fix.

The [regional roadmap](QUEST_COVERAGE.md#regional-testing-order) retains
trainer coverage, Master quests and outstanding social skill comparisons.

## M167 — Live world overview and fractional camera zoom

**Closed · [Native acceptance granted](SAVEGAMES.md#m167-live-world-overview).**
The maintainer accepted Tarant's day and night presentation and observed
camera behaviour at all six zoom levels at 1920×1080 with Classic UI at
175%. The 0.25× overview remains experimental and selectable. Classic HUD
scale and the M166 atlas controls remain independent.

**Deferred improvements**

* Increase default keyboard and edge scrolling speeds for modern resolutions
  while preserving explicitly configured speeds.
* Investigate reduced performance during camera scrolling.
* Investigate quarter-scale rendering cost and occasional sector-streaming holds.
* Repeat the [HD 520 measurements](PERFORMANCE_BASELINE.md#m167-live-world-overview)
  under lighter desktop contention when convenient.

## M166 Classic map navigation

**Closed · [Native acceptance granted](SAVEGAMES.md#m166-classic-map-navigation).**
The maintainer accepted the observed Classic map interaction and navigation
with no further discrepancies. This closes UI-004, the local map toggle
report and the local waypoint navigation issues. Very long local routes
remain subject to the resident sector budget.

The [map guide](MAP_UI.md) covers direct panel switching, pad navigation,
local walking orders and the separate overland and spell controls.
The Black Root strongbox work postponed during M166 resumed in M168.

## M165 Classic inventory, attributes, poison and traps

**Merged at `0abe3b3`.** [Checkpoints](SAVEGAMES.md#m165-combat-and-status-feedback)
cover the two inventory ratings, external attribute changes, poison, the
Schuyler and Vendigroth traps and the M150 Entangle control. The Expert
melee copy adds both combat bullseye layouts and the vial counter check.
See the [evidence and limits](KNOWN_ISSUES.md#m165-inventory-attributes-poison-and-traps).
The installed inventory check distinguishes Grunwalde's sword from Stout's
Strong Poison and Chambers's equipment. M169 follows up the knights and
offensive consumables. General tactical AI and interface requests remain separate.

## M164 Classic HUD feedback

**Closed · [Native visual acceptance granted](SAVEGAMES.md#m164-classic-feedback).** The maintainer accepted the implemented Classic HUD, character sheet, save and load information, and world map coordinate corrections. Both intentional RS enhancements are accepted. The open spell selector shows a floating preview and the lower window retains a selected learned spell during targeting.

The [M160 HUD follow-up](KNOWN_ISSUES.md#classic-hud-feedback-and-tooltips) and M79 missing name are resolved. M170 restores the scheme selector and keeps crafting on the bottom cogwheel. [Combat calculation limitations](KNOWN_ISSUES.md#combat-001--remaining-combat-compatibility) remain separate.

## M163 Praetor's taxes and Black Root

**Quest 1000 · [Native acceptance passed](SAVEGAMES.md#m163-praetor-playtest).** The player extensively tested Praetor's taxation chain and its alternative resolutions without further discrepancies.

**Automated coverage.** The [installed checks](QUEST_COVERAGE.md#m163-praetors-taxes) cover handover with and without allegiance, nonstandard payments, newspaper timing and the six-guard-deaths condition. Separate records cover 1005 (dagger acquisition and taxes or cash), 1006 (trapped chest and forced access), 1007 (purchase, theft and conflicting exchanges) and C09 (Dante's taxation encounter).

Shared fixes cover Praetor's missing quest replies, spaced signs in dialogue actions, party inventory lookup and witnesses to lockpicking or unlocking spells. Keep [original campaign inconsistencies](KNOWN_ISSUES.md#m163-praetors-taxes) visible. Other Black Root and later royal quests remain separate.

## M162 Gladys's family ring

**Quest 1003 · [Native acceptance passed](SAVEGAMES.md#m162-gladys-playtest).** The installed interaction succeeds on M161. Both controls start at Persuasion 0. Esquire must first get past Bernard's reaction 38 and can spend his remaining character point to reach effective Persuasion 4. Archibald's success and failure replies look identical. See the [branch evidence](QUEST_COVERAGE.md#m162-gladys-and-the-family-ring).

Keep the [authored dead ends](KNOWN_ISSUES.md#m162-gladyss-family-ring) separate from engine defects. No campaign override or wider regional change.

## M161 Shrouded Hills

**Native acceptance passed.** [Merged PR 168](https://github.com/xi-void/arcanum-rs/pull/168) closes the [mine and temple retests](SAVEGAMES.md#m161-final-native-retest). The [regional results](QUEST_COVERAGE.md#m161-native-findings) separate accepted branches, installed controls and authored restrictions.

* **[PR 168 equipment follow-up](KNOWN_ISSUES.md#equipment-destroyed-during-insertion).** Scripted destruction now applies independently to incoming and displaced equipment, including follower replacements. Synthetic regressions cover the defect. The installed UAP deed uses ordinary transfer.
* **Accepted.** Bessie's interaction, both deed outcomes and ore, Virgil's room reaction and note, William's tested encounters, physical bridge crossing, construction materials, engine sabotage, delivery and repair, Doc's defense and reward, Lloyd's reward and Sogg recruitment. Keep M149 teller acceptance.
* **Follow-up accepted.** Bessie's ordinary tint, wandering and Molotov behavior, manual fast TB movement, control-box AP, Gaylin's first offer and Expert Heal checks, and Lukan's qualified bluff. Preserve the authored Ristezze replies and Myrth's story gate. The player confirmed early absence in vanilla.
* **Final corrections accepted.** Hover retains the constant-alpha palette. Witnessed hits on the control box warn and eventually provoke Hervor. M160 rejected the blit entirely and already lacked the structural guard notification.
* **Boundaries.** No new region. Keep restocking, general follower gear, HUD, corpse paperdoll, combat input, sleep fade and necromancy separate.

## M160 Crash Site and nearby quests

**M160 complete. Native acceptance passed.** The [regional matrix](QUEST_COVERAGE.md#m160-crash-site-branch-matrix) tracks U01, C01, U02, 1158 and 1159. All five retain partial classification for the remaining branches. The opening ring lead stays open for later regions.

* **Corrected in RS.** NPC-006 lost a valid single-rotation NPC frame. NPC-009 first stopped at the AI distance limit, then at S1717's missing location action and S1728's actor loop. D2792 also exposed a missing floating reply cancelling combat. The shared fixes preserve original actor and item identities.
* **Accepted.** The player confirmed NPC-006 and the linked Arbalah/Brehgo outcomes. WORLD-002 inscription, INV-006 pilot inventory, NPC-010 apparition and both release outcomes have installed evidence. [The priest grants 67 and requests removal of 670](QUESTS.md#arbalahs-blessing-and-death-in-the-installed-campaign). Native vanilla confirms no curse on immediate death and retention after the blessing. Preserve the numeric mismatch.
* **[Follow-up accepted](SAVEGAMES.md#m160-follow-up).** The player accepted the hostile agent handoff, Virgil's world map choice, Merik's lifecycle and Brehgo's overhead plea. A newly created elf with Dexterity 14 walked past the agent without dialogue in vanilla. Preserve timed proximity and free passage.
* **[M164 Classic HUD accepted](#m164-classic-hud-feedback).** The [Space cycle](KNOWN_ISSUES.md#combat-mode-keyboard-cycle), [corpse paperdoll](KNOWN_ISSUES.md#corpse-equipment-in-the-loot-window), [pause margins](KNOWN_ISSUES.md#ui--pause-menu-background) and [sleep fade](KNOWN_ISSUES.md#recovery-and-rest-presentation) remain separate P2 items.
* **Boundaries.** No new evidence closes NPC-005, DLG-003, QUEST-031 or the later uses of the ring and matchbook. No change to the dedicated altar or training queues.

## Future necromancy and NPC lifecycle audit

**Pending dedicated mechanics and compatibility milestone.** Keep separate from regional quest coverage unless a reproduced defect directly blocks an active quest. No implementation or new defect claim in M160. See the [audit matrix and vanilla reference](KNOWN_ISSUES.md#conjure-spirit-and-resurrect-lifecycle-audit).

1. Inventory UAP spirit-specific dialogue, SCR dispatch, generic fallback and quest testimony. Compare Conjure Spirit duration, repeated casts, active saves and cleanup. Vanilla Arbalah has no additional unique spirit dialogue.
2. Verify Resurrect eligibility and restrictions for gameplay deaths and originally dead actors, including Preston, the pilot and Arbalah as candidates. Compare actor identity, inventory, merchant, faction, party and script state through repeated cycles, area changes and fresh loads.
3. Trace [action 119 in S2408 and S3090](QUEST_COVERAGE.md#priorities-for-the-active-queue) for 1042 and 1113 against CE and winning resources. Check which botches can reverse, postmortem quest completion, retained campaign decisions, death callbacks, unique rewards and persistent blessings or curses. Seek targeted vanilla comparisons where the data leaves behavior uncertain.

## M159 systematic campaign coverage

The [quest inventory](QUEST_COVERAGE.md) is the research baseline for review. The [regional playtesting order](QUEST_COVERAGE.md#regional-testing-order) is the active queue. Start with the Crash Site and nearby encounters, then Shrouded Hills, Cumbria and Tarant. Carry companion checks, ordinary training and relevant skill mastery quests along each route. Keep college trials and the Ancient Gods sequence for dedicated passes. Ordinary local jobs with blessings or altar repairs stay in the regional pass.

The [coverage totals](QUEST_COVERAGE.md#coverage-totals) identify 153 formal journal candidates across the campaign. The regional and companion queue contains 185 records including unlogged encounters and rumor assignments. The scopes overlap.

* **First regional pass** covers [Crash Site loot, companions, the exit agent, Brehgo and Arbalah](QUEST_COVERAGE.md#m160-crash-site-branch-matrix). Use Raethrys and Esquire and preserve the early evidence needed for later jobs.
* **M161 Shrouded Hills** passed native acceptance, including both Virgil events and Doc's defense.
* [Blockers and evidence](QUEST_COVERAGE.md#blockers-and-first-milestone) distinguish current player reports, repeatable test failures and missing engine paths. Use the [checkpoint key](QUEST_COVERAGE.md#checkpoint-key) before arranging a new playthrough. M159 adds no gameplay fixes or new acceptance.

## M142 snapshot and intervening milestones

**[M158 dialogue presentation and text overflow](#m158-dialogue-presentation-and-text-overflow) passed full native acceptance.** DLG-005, DLG-006 and DLG-011 are closed. M157 [Vermillion Station tickets](#m157-vermillion-station-tickets) and M156 merchant save integrity remain native-accepted. The M142 counts and M143 scope below are historical.

## A. Backlog after M141

The prepared branch, local `master` and the live remote master tip all pointed to `8c8f6653`, the M141 merge. M142 reviewed milestone regressions, local save metadata, the installed VFS and CE source. “Native” refers to recorded player observations or acceptance. Gameplay and test suites were not rerun for this audit. [Historical tracker](KNOWN_ISSUES.md)

The counts and index below preserve the M142 snapshot. **M154 resolved NPC-014 with native acceptance.** After repeated UAP loads produced inconsistent corpse appearances, the maintainer chose consistent disappearance in RS for three creatures. [Accepted behavior and checkpoints](KNOWN_ISSUES.md#m154-spectral-death-compatibility)

| Classification | Numbered IDs | How to use it |
|---|---:|---|
| C · Open, confirmed | 26 | Player reproduction with a concrete interaction, repeat observations, or a gap demonstrable in the current data and code. Confirmation applies to the symptom or named mechanism. |
| U · Open, unverified | 49 | Match the prerequisites and replay the exact operation. Includes older faults whose execution paths have since changed. |
| I · Implemented, pending native acceptance | 18 | The affected behavior has automated evidence. The player-facing check, or a specific part of it, is outstanding. |
| R · Resolved | 61 | The reported behavior has appropriate production-path evidence. The tracker distinguishes native, RPC, installed-data and rendering evidence. |
| D · Deferred | 12 | A remaining compatibility dependency, legacy-state decision or explicitly deferred feature. |
| S · Duplicate or superseded | 3 | Later evidence accounts for the original numbered report. Keep its ID for provenance. |

**Priority of the 75 open numbered IDs.** P0 **0**, P1 **14**, P2 **57**, P3 **4**. P1 covers COMBAT-001/008/010, DLG-008, EQUIP-001, INV-006/007, MAG-001, MOVE-004, NPC-007, QUEST-006/007 and SH-006/007. A U/P1 is a priority to reproduce. P3 covers INV-008, NPC-013 and WORLD-011/012. The other open IDs are P2. These are planning priorities after M141. No current crash, save corruption or item duplication was established. SAVE-001 rises to P0 if a fresh save duplicates loot or replays committed death effects with corrupt state. INV-007 establishes an inaccessible gift path. Permanent destruction of an instance remains unproven.

<details>
<summary>Classification index for all 169 numbered IDs</summary>

Read each suffix with its row prefix. Ranges are inclusive. Count each existing ID once, including a mixed ID under its most actionable remaining report. Earlier accepted behavior and lower-priority subreports remain in the tracker. Gaps in the original numbering are intentional here.

| Prefix | C | U | I | R | D | S |
|---|---|---|---|---|---|---|
| AUD | 001, 005 | 002, 004, 006 | 003 | | | |
| CAM | | 002 | | 001 | | |
| CHAR | | | | | 001 | |
| COMBAT | 001, 006, 013 | 008–010 | 012 | 002–005, 007, 011 | | |
| DEV | | 001 | | | | |
| DLG | 005, 006, 011 | 003, 004, 008, 009 | | 007, 010 | 001, 002 | |
| EQUIP | 001 | 002 | | | | |
| FAMILIAR | | 001 | | | | |
| GAME-OVER | | | 001 | | | |
| INPUT | | 001 | | 002 | | |
| INV | 007 | 006, 008 | 005 | 002–004, 009–011 | 001, 012 | |
| LOCK | | | | | 001 | |
| MAG | 001, 004, 006 | 005 | 003 | 002 | | |
| MAP | | 003 | 004 | | | 001 |
| MOVE | 003, 004 | 001 | | 002 | | |
| NPC | 014 | 001, 002, 004–007, 009–011, 013 | 003 | 012 | | 008 |
| PARTY | 002–004 | 005 | | 006 | 001 | |
| PERF | | | 001 | | | |
| PROG | | | 002, 003 | | 001 | |
| QUEST | 001 | 005–007 | | 002–004, 008–010, 012–029 | 011 | |
| SAVE | | 001 | | 002 | | |
| SH | | 002, 004, 006, 007 | | 003, 005 | 001 | |
| TRADE | | 001, 002 | 003 | | | |
| TRAP | | | 001 | | | |
| UI | 006, 008, 012, 023, 024 | 004, 005, 016 | 013, 014, 017 | 001, 007, 009–011, 018–022 | 015 | 002 |
| WORLD | 011 | 002, 004, 009, 010, 012 | 001, 005, 006 | 003, 007, 008, 013 | 014 | |

</details>

**What changed in the reading of the tracker**

- **M141.** QUEST-029 is resolved by player acceptance of Kerghan’s alternative ending. The two installed return replays distinguish an incomplete assignment from the once-only completion and ending. The Arronax/Kerghan companion-loop observation was withdrawn by the player. Separate saves document fatigue collapse (COMBAT-013) and visible corpses (NPC-014). COMBAT-012 still has outstanding dragon/shell checks. WORLD-014 preserves missed guard deaths in old saves. New campaign entry is covered by WORLD-008. [M141 saves and player findings](KNOWN_ISSUES.md#m141-native-playtest) · [Return regression](../src/content/world/interaction/tests/void/assignment.rs)
- **Three superseded IDs.** MAP-001’s Tarant grid error is covered by M92 under MAP-003. The Void TMI is still unverified. UI-002’s empty time field is covered by the M82-R clock strip and pointer captures. NPC-008’s suggested missing prison creatures were accounted for by M134’s placed actors and island routing. NPC-014 concerns what happens *after* death. [Historical reports](KNOWN_ISSUES.md#historical-issues-requiring-revalidation) · [Void placements](KNOWN_ISSUES.md#campaign-playtest--direct-travel-to-the-void)
- **Mixed records.** M109 accepted normal head/hand equipment, leaving exceptional wield scripts under EQUIP-001. AUD-004’s book sounds passed, while the silent crafting report still needs a recipe. QUEST-001’s notification passed for Doc and regressed or differs for Owens. UI-008’s shovel works, while item cursors and drag feedback remain. UI-022’s ordinary disposition display passed, with prowling awareness and hostility memory deferred. PERF-001’s off-sector corpse scans were fixed in simulation. Native pacing remains pending, and M87-R subsequently corrected per-step scene activation. [Equipment and combat reports](KNOWN_ISSUES.md#combat-001--remaining-combat-compatibility) · [M87-R measurements](PERFORMANCE_BASELINE.md#m87-r-npc-movement)
- **Similar symptoms with different evidence.** The M129 known-name fallback fixed Hadrian. Geoffrey, Arronax and the ticket vendor still need their own unknown/known name lookups. M123 fixed a delayed redraw for Virgil’s inventory and Teach’s voyage. Merchant barter (TRADE-002) needs a stationary first-click check. The M105 opcode census predates context-specific implementations of 24, 53, 66, 74 and others. A working handler in another event supplies a comparison for replaying the reported caller. [Stationary dialogue regressions](../src/viewer/interaction_tests.rs) · [SCR coverage by milestone](SCR_COVERAGE.md)

**Unnumbered records** mix encounters, nested observations and repeated summaries. A count would depend on how each paragraph was split. These also matter for planning.

- **Confirmed or reported.** The Stillwater SCR 1500 timer fault and rejected fortress scenery records have diagnostics. Their gameplay and visible consequences are unverified. Window-climbing pose and mechanical companion deployment are known gaps. Reproduce the rail transactions, paperboy purchase, distant NPC activation, missing sheet name, Ladies Boots eligibility, pause/save interaction, load/inventory audio and one-session ALSA error before scheduling fixes. [M166](#m166-classic-map-navigation) subsequently resolved both the unnumbered local map toggle and UI-004 in the historical index.
- **Implemented or superseded.** M113 shop responsiveness/listening, merchant signs, M93 actor shadows, weapon MSR and Pick Pocket still have player checks. The M64-R inventory to-do overlaps later transfer, loot and stack regressions. The M123 Tarant captain has a headless campaign replay. Falcon’s Ache, the M124 pit fights and M114 shop handover have native acceptance.
- **Deferred or historical.** Optional field repair, rest presentation, Tulla guardian awakening and warm sector preparation remain deferred. The old Bates lighting, dining-room shadow and Kna Tha rabbit failures belong to their recorded baselines. [Regression watchlist](KNOWN_ISSUES.md#regression-watchlist--previously-corrected)

## B. Work worth scheduling

Each row names the evidence that makes a replay practical and the comparison still needed. Save names refer to local, player-owned slots. Use copies for future playtests. A candidate save establishes a starting point only. Priority measures gameplay cost. Sequence also weighs reach, confidence, prerequisite work and regression risk.

| Issue and triage | Gameplay impact, evidence and likely boundary | Native evidence still needed |
|---|---|---|
| [SAVE-003 · Gaylin restock identity](KNOWN_ISSUES.md#save-003-merchant-restock-identity) · R/P1 | M156 resolves map-owned generated merchants for accounts and restocks and checks the stock owner. | Native acceptance passed for original save recovery, transactions, training, restocking and subsequent saves and reloads. [Checkpoint sequence](#merchant-save-integrity) |
| [QUEST-031 · Bessie Toone’s ghost](KNOWN_ISSUES.md#quest-031-bessie-toones-ghost) · R/P1 | M161 restored the placed actor. Both deed returns, ore, wandering and Molotov accepted. | Hover accepted. |
| [TRADE-004 · Camera-dependent restocking](KNOWN_ISSUES.md#trade-004-merchant-restocking-and-camera-visibility) · C/P2 | In `testrestock`, Gaylin replenishes only off screen. RS requires restocking by elapsed game time and each merchant’s authored interval regardless of visibility. Preserve inventory generation rules. | In a future merchant lifecycle milestone compare visible and off-screen deadlines, including active barter and reload. Protect the transaction and avoid duplicate rolls. SAVE-003 remains accepted. |
| [TRADE-003 · Stack quantity selector](KNOWN_ISSUES.md#trade-003--ammunition-quantity-selection) · C/P2 | In `testarrows` the selector opens, but moving to a screen edge aborts the transaction. Check modal input capture and edge scrolling in a future UI milestone. | Buy and sell stacks. Camera movement and unrelated world input must stay blocked until confirmation or cancellation. Check both balances and inventories. |
| [INV-013 · Renewable trash](KNOWN_ISSUES.md#inv-013-renewable-trash-containers) · C/P2 | `trashrestock` covers the blacksmith’s and Ristezze’s shops in Shrouded Hills. Inspect placements, prototypes, inventory sources and scheduling. Renewable trash should refresh once per game day. | Check both locations across a day boundary and reload. Preserve ordinary persistent containers, quest containers and player storage. |
| [QUEST-030 · Joachim’s note](KNOWN_ISSUES.md#quest-030-joachims-note-to-virgil) · R/P2 | M161 fixed the missing reader context and repeat callback ordering. Both old slots and the historical regression pass. | Native Use and delayed conversation accepted. |
| [DLG-012 · Virgil at the bodies](KNOWN_ISSUES.md#dlg-012-virgils-room-entry-reaction) · R/P2 | M161's fresh Esquire arrival produces line 24 and speech 7 when Virgil crosses. Both older note saves already consumed 2303. | Room reaction accepted. |
| [UI-027 · Schematic learning](KNOWN_ISSUES.md#ui-027-learning-a-schematic-closes-inventory) · C/P2 | “learning a schematic” is the same `learning schematic` slot. Headless quick use closes inventory after successful learning. Fortifier and Fuel persist under Found without altering the restock. Chemistry 10 and 25 respectively apply to manufacturing only. | Future UI correction. Keep inventory open on quick use and drag to Use, consume a new paper once and retain duplicates. |
| COMBAT-013 / MOVE-003 · Fatigue collapse, sliding and recovery · C/P2 | Affects ordinary movement and spell expenditure. M141 has pre-cast and symptom saves. Caladon and QUEST-010 add a standing-pose observation. The common fatigue threshold is established. Whether the collapse and recovery faults have one cause is open. | Compare the transition into collapse and the first walk after recovery in the same area. See M143. |
| INV-007 · Full-pack dialogue gifts · I/P1 in M144 | Norian’s natural full backpack reproduced the blocked moonshine handoff on M143. M144 completed quest acceptance, marked Maximillian’s location and preserved the original jug through pickup and reload. The same negative DLG `in` delivered Garret’s key (including keyring collection) and Loghaire’s readable letter. [M144 evidence](KNOWN_ISSUES.md#m144-playtest-checkpoints) | Native pickup of Norian’s jug, Garret’s trunk use and letter reading on the isolated checkpoints. |
| MOVE-004 · Friendly companions obstruct passage · C/P1 | Two followers repeatedly require Spread out. M134 protected the PC’s exit tile on landing. Route traversal, standing on an occupied destination and formation placement have different rules. Use a two-follower Panarii slot plus a narrow doorway. | Compare crossing versus stopping on a friend’s tile in exploration and combat in vanilla and RS. |
| INV-006 · Ogre corpse Take All / Molochean amulet · U/P1 | Reproducible starting location. The old HUD fault was action 24 at row 1. Installed SCR 1340, a candidate by filename, returns at row 1. Identify the actual item, attachment and inventory event first. INV-002/004 cover other owners. | Fresh Crash Site, same corpse and pack space. Try a single transfer and Take All on separate copies. |
| QUEST-006 · Lloyd’s Fine Dagger · I/P1 in M144 | The natural post-delay save reached SCR 1140 row 5, action 66, basic prototype 6051. M144 verified M138’s created-item delivery with room and on a full grid, and the repeat greeting after collection. [Reward checkpoints](KNOWN_ISSUES.md#m144-playtest-checkpoints) | Native collection pending. |
| SH-007 · Bank safe gold transfer · R/P1 in M148 | Both pickup paths credited 500 once and left the safe empty. A fresh process restored one pending SCR 1308 call. [Evidence and preserved fixtures](KNOWN_ISSUES.md#shrouded-hills--world-interactions) | Player confirmed all eight native checks passed. Live vanilla deadline timing and low-intelligence reply 15 remain non-blocking comparisons. |
| Teller threat and alarm · SH-006 · R/P1 in M149. Outlaw recognition · PROG-003 · M149 scope native-accepted | [Both original saves](KNOWN_ISSUES.md#shrouded-hills-bank-checkpoints) reproduced the fault at SCR 1279 statement 27. Both now reach 29 and the guard attacks. Only surrender grants the key and Outlaw, raises the alarm and sends the teller running. | [Native checks passed](KNOWN_ISSUES.md#m149-native-checks). Comparing the no-guard award with vanilla and checking the nighttime route remain separate, non-blocking items. |
| EQUIP-001 / COMBAT-008 · Blocked attacks and Machined Plate · M155 cases R/P1 | Both Kree attacks reached gear preparation. The staff's flag branches and the armor's reordered removal list failed pair validation. Machined Plate uses a compact loop. | [Native acceptance passed](KNOWN_ISSUES.md#m155-equipment-and-combat-entry). Baneful Gauntlets still need timer and damage support under EQUIP-001. |
| EQUIP-001 · Hexed equipment presentation · C/P2 | The player confirmed the Cursed Berserker Staff's hexed animation in Kree. Recheck staff audio and the Hexed Barbarian Armor's animation and audio in the [Wise Woman save](KNOWN_ISSUES.md#m155-campaign-saves). Gloves of Dark Magicks, Serpentine Amulet and Baneful Gauntlets are candidates only. | Check each WieldOn condition, effect dispatch and sound mapping. Prevent completed cues replaying on reload. RS explicitly keeps hexed items removable and preserves curses and modifiers while worn. The historical vanilla/UAP distinction is unverified. |
| TRADE-001 · Identification service audio · C/P2 | The [Wise Woman's service](KNOWN_ISSUES.md#trade-001--merchant-service-and-equipment-dependencies) identifies the item without the expected Divine Magick sound. | Trace the original service script and compare sound dispatch on successful identification with Divine Magick. |
| AUD-001 · [Environmental ambient audio](KNOWN_ISSUES.md#aud-001--environmental-ambient-audio) · C/P2 | Ambience is missing in Kree and Glimmering Forest. The specific resources are unknown. | Check map and sector definitions, scheduling and playback lifecycle. Distinguish ambience from music and positional object sounds. |
| MAG-004 · Entangle permits interaction approach · R/P2 in M150 | Use bypassed the ordinary route check. Walking, interaction and combat approaches now consult the same spell flag. [Schuyler saves and trap placements](KNOWN_ISSUES.md#m150-entangled-approaches) | Native acceptance passed. |
| COMBAT-001 · Stun Grenade · I/P1 in M151 | Animation preparation treated spatial candidates as actors and aborted before status application. [Original targeting and recovery](CONTENT_FORMATS.md#m151-area-targets-and-stun) | [Native checkpoints](KNOWN_ISSUES.md#m151-stun-grenade) cover a ground impact, skipped turns, real time, shield and single-target spell. Weapon criticals remain separate. |
| NPC-010 · Brehgo’s spirit and Arbalah’s artifact | Player accepted quest outcomes and overhead plea. [Campaign regressions](../src/content/world/interaction/tests/arbalah.rs) | The blessing icon and notice are part of the accepted M164 HUD scope. |
| NPC-009 · Crash Site assassin · Resolved | Hostile handoff accepted. Walking past without dialogue is confirmed original behavior. | Preserve timed proximity. SH-002 and DLG-003/004 remain independent. |
| SAVE-001 / NPC-006 · Returning passengers and Preston’s body | Both accepted. Merik's S1787 runs once. The old fixture used a zero clock, and the renderer briefly picked standing ART after load. Vanilla confirms eventual decay. | Keep the [adjacent checkpoint](SAVEGAMES.md#m160-merik-lifecycle) for regression testing. Leave normal decay enabled. |
| NPC-007 · Torian Kel starts hostile · U/P1 | Recruitment can fail at first contact. The placed skeleton overrides prototype KOS/mute. M129 restored Will KOS for Alexander, but Torian lacks that attachment. Test faction protection separately from direct aggression on map 5065. | Compare a quiet room and a nearby engaged undead actor. Identify who starts combat and whether DLG 1653 opens. |
| DLG-008 · Bates Mansion entrance guard · U/P1 | The first campaign lost access to an audience. The technologist later spoke to a guard and reached Bates. M105’s Bates regression starts at Bates himself. The new S1160 interior report is DLG-014. | Identify the original guard and conditions. Compare the captain S1060 separately. |
| [QUEST-032 · Missing raid](KNOWN_ISSUES.md#bates-factory) · M172 | Quest 1040 stayed Accepted with no midnight saboteurs. The raid now triggers within 30 tiles. | Keep the [two saves](SAVEGAMES.md#factory-and-mansion-checkpoints) for natural rollover, Wait, arrival and reload, then completion and one payout. |
| QUEST-007 / COMBAT-010 · Bates factory guards / Repeater Rifle · Historical U/P1 each | Entry hostility did not recur on 22 December. Copies of `bates?` and `killing bates` preserve the earlier campaign. Establish their timing first. | Retain neutral authorized entry as a control. If combat recurs, identify the first aggressor and record one shot, ammo, hit result, resistance and HP delta separately. |
| [Station reservations](KNOWN_ISSUES.md#tarant-vermillion-station) · I/P1 | The destination script needed the current group member's invisibility bit. Purchases and refunds pass on both campaigns. | [Native checklist](SAVEGAMES.md#m157-native-checkpoints). Conductor restrictions, rail Use and travel remain open. |
| DLG-005 / DLG-006 · Opening voice and closing speech · R/P2 in M158 | M158 retains the override's recording identity and the final line's world speaker after panel closure. | The player confirmed opening voice and overhead closing speech. [Magnus checkpoint](SAVEGAMES.md#m158-native-checkpoints) |
| [DLG-011 · Long NPC speech cut off](KNOWN_ISSUES.md#dlg-011--long-npc-speech-ends-mid-sentence) · R/P2 in M158 | M158 adapts the speech rectangle to measured text and the world viewport, with scrolling on overflow. | Native acceptance covered full dialogue visibility, overflow scrolling and camera input isolation. |
| [GAME-OVER-001 · Player death to menu](KNOWN_ISSUES.md#game-over-001--original-player-death-lifecycle) · R | The player confirmed that dying displays the death screen and returns to the main menu. | Minor regression checks only. Verify explicit slide dismissal and loading an earlier save after returning to the menu. |
| NPC-003 · Concealed Schuyler undead · I/P1 | Installed regression covers all 24 original actors, emergence, attack and reload. The missing encounters no longer need a speculative spawn implementation. | Approach one concealed actor in a fresh game and in the affected campaign if available. |
| MAG-001 · Spell interactions with combat and party · C/P1 umbrella | The 80 original programs decode. Remaining gaps include NPC equipment restoration after a form change and tactical device selection. A bounded next case is to trace one equipped NPC through transform, dismiss and reload against CE’s item and spell bindings. | Compare the same NPC’s worn gear and combat stats before transformation and after dismissal. |
| UI-023/024 · Named NPCs display as “NPC” · C/P2 | Geoffrey’s capture and Arronax’s M134 replay establish the label. Hadrian’s met-state/VFS regression supplies a control. Check winning name records before generalizing the fix to the station vendor. | Compare before first talk, after greeting and after reload for the same actor. |

### Follower equipment and character sheets

**M170 passed native acceptance.** Keep the wider PARTY-001, PARTY-003, PARTY-004, EQUIP-002 second Arcane Ring and COMBAT-001 automatic weapon switching investigations queued separately. M155 remains fully native-accepted.

- **[PARTY-005 · Dialogue access](KNOWN_ISSUES.md#party-005--virgils-dialogue-does-not-open-his-character-sheet).** Compare the restored dialogue route and portrait menu. Check Virgil and Magnus, including switching mode on only one companion.
- **[PARTY-004 · Dread Armour](KNOWN_ISSUES.md#party-004--virgils-world-sprite-does-not-reflect-equipped-dread-armour).** Both the Wise Woman and Kree statue saves confirm Virgil wears prototype 8068. Use installed-data tests to verify its effects independently of the sprite. Trace torso ART and body substitution across race, gender, body type, animation and weapon variants. Compare the paperdoll, sheet and world sprite after equip, removal, barter, automatic changes, reload and sector re-entry.
- **[PARTY-001 · Automatic weapon selection](KNOWN_ISSUES.md#party-001--follower-compatibility).** Trace CE's selection mechanism first. Rank suitable weapons by skills and proficiency, Strength requirements, expected damage per action point, ammunition, aptitude and technology compatibility, condition and harmful effects. Reevaluate after inventory changes, breakage and ammunition depletion. Respect deliberate choices and avoid needless switching.

### Character sheet follow-up outside M148 and M149

| Issue and triage | Evidence from 2026-12-15 | Focused check |
|---|---|---|
| UI-025 · HP and Fatigue crosses · C/P3 | The player confirmed that Classic shows current values where vanilla displays maxima. The sheet text bindings read current stats. | Compare the red and blue crosses while wounded, tired and fully recovered. Each reading should change only when its maximum changes. |
| [PROG-004 · Point purchases below maximum](KNOWN_ISSUES.md#prog-004--buying-hp-or-fatigue-below-maximum) · U/P2 | Possible incorrect increase or wasted point. No failed purchase observed. The investment counters are independent of damage. | Buy each stat separately at full and reduced values without modifiers. Check one point spent, +4 maximum, unchanged deficit, refund and reload. |

## C. Proposed milestones

This is the historical M143–M158 plan. See [proposed work after M169](#proposed-work-after-m169) for the current ordering.

The order favors isolated engine changes that can be tested through ordinary actions. Each row gives the original reference, regression boundary and player check. “Replay first” means stop with evidence if the exact scenario already works. Independent milestones can move earlier when the corresponding save or player comparison becomes available.

| Milestone and IDs | Objective, reference and regression boundary | Native acceptance and dependencies |
|---|---|---|
| **M143 · Fatigue collapse and recovery** · COMBAT-013, MOVE-003 | Connect crossing the fatigue threshold to movement interruption, fall and rise through the existing actor path. Use CE’s fatigue setter/recovery event. Criteria below. | Pre-cast and recovery checks. Independent. |
| **M144 · Full-pack named dialogue gifts** · INV-007, QUEST-006 (control) | Follow CE `DIALOG_ACTION_IN` through transfer, parent check and placement at PC feet. Preserve item identity, callbacks, substitute stock, quest writes and rollback. Test Garret’s key, Loghaire’s letter, available space, full pack, repeat and reload. Keep SCR 66’s creation fallback covered with Lloyd’s reward. | Pick up the placed gift after making space. Open Garret’s trunk with his key. Independent. |
| **M145 · Crash Site corpse looting** · INV-006 | Replay first. Resolve the actual InsertItem or transfer callback from single-item and bulk loot. Compare CE’s item-event context and print dispatch. Test the amulet, another item, failure atomicity and reopened corpse. INV-002/004 are controls. | Loot by both methods on separate fresh copies. Independent of NPC-009. |
| **M146 · Companion passage in confined spaces** · MOVE-004 | M145 rejected the saved Telegraph Office route with Virgil on Wait. M146 crosses his tile in both directions and approaches an occupied endpoint. | Native acceptance pending with **virgil block door**, then **cantopentomb** for two moving followers. [Checkpoints and comparison](KNOWN_ISSUES.md#move-004--friendly-companions-obstruct-ordinary-movement) |
| **M147 · Arbalah’s blessing** · NPC-010 | The existing blessing reward and Brehgo apparition are regression controls. The Classic yin-yang tab and the original blessing and curse feedback use the PC's shared award state. | Player checks the artifact hand-in, XP and Reaction Modifier, logbook text, award jingle and reload. |
| **M148 · Bank safe access and gold transfer** · SH-007 · Complete | SCR 1309 now uses [signed division](SCR_COVERAGE.md#sat_divide-discrepancy) and resolves the recipient as the delayed owner. Installed tests covered denial, slip access, rollback, both transfers, payment, expiry and stale callbacks. | Native acceptance passed 8/8. [Jacob’s quest and non-blocking checks](QUESTS.md#m148--shrouded-hills-bank-safe) |
| **M149 · Robbery dialogue and alarm** · SH-006, PROG-003 · Complete | [SCR 36](SCR_COVERAGE.md#m149-bank-dialogue-and-alarm) resolves the PC triggerer in vicinity loops. Installed tests cover 15/17, 11/12, 14/16, Doc present and absent, dead and absent guards, escape and Hero replacement. | [Native acceptance passed](KNOWN_ISSUES.md#m149-native-checks). The player confirmed both branches, alarm, hostility, key delivery, escape, Hero replacement, Outlaw recognition and reload behavior. |
| **M150 · Entangled approaches** · MAG-004 · Complete | [Installed regressions](../src/content/world/interaction/tests/entangle.rs) cover the placed trap, reflected spell, interruption, combat, stationary actions, post-combat expiry and reload. | [Native acceptance passed](KNOWN_ISSUES.md#m150-entangled-approaches). |
| **M151 · Stun Grenade effects** · COMBAT-001 · Implemented | [Installed regressions](../src/content/world/interaction/tests/stun.rs) cover consumption, an empty landing tile, two recipients, Dweomer Shield, interruption, skipped turns, real-time recovery, reload and Stun spell parity. | [Native acceptance pending](KNOWN_ISSUES.md#m151-stun-grenade). Both victims recovered after two turns in native play. Recheck the one-shot flash across rounds and reload. |
| **M152 · Ability targeting and wall selection** · COMBAT-006 · Complete | [Cave regressions](../src/content/world/interaction/tests/targeting.rs) cover shared hover and click eligibility, overlap, ground projection, cancellation and rejected costs. [Target rules](CONTENT_FORMATS.md#m152-ability-target-selection) keep impact enumeration separate. | [Native acceptance passed](KNOWN_ISSUES.md#m152-ability-targeting). The player confirmed ordinary structural walls no longer highlight or become selectable object targets. |
| **M153 · Ability cursors and targeting presentation** · UI-026 · Complete | [Classic cursor mapping](UI_THEMES.md#m153-ability-cursors) uses spell mode, signed item complexity and the thrown item's inventory ART. M152 still controls object highlights and ground projection. Eligible recipients show **Use**. | [Native acceptance passed](KNOWN_ISSUES.md#ui-026--ability-cursors-and-targeting-presentation). |
| **M154 · Spectral death presentation** · NPC-014 · Complete | Dark Champions, Berserkers and Bludgeoners disappear after the full ordinary death animation. Disintegrate keeps its own destruction callback. The [death sound](ORIGINAL_TRANSITIONS.md#castle-deaths) follows the requested animation ID even when another ART file supplies its frames. | [Native acceptance passed](KNOWN_ISSUES.md#m154-spectral-death-compatibility), including the deliberate retention of Harm’s fall-down animation. |
| **M155 · Equipment blocking combat entry** · EQUIP-001, COMBAT-008 · Complete | [Native acceptance passed in full](KNOWN_ISSUES.md#m155-equipment-and-combat-entry). Both Kree barbarians can be attacked and fight back. Machined Plate Mail works. Magnus remains attackable before recruitment. His historical failure remains unexplained. | The player also confirmed the [Kree statue container and altar](KNOWN_ISSUES.md#m155-campaign-saves). Other quest branches remain unverified. Audio and animation follow-ups are separate. |
| **M156 · Merchant save integrity** · SAVE-003 · Complete | [Generated and placed merchants](#merchant-save-integrity) retain their stock, account and schedule. Invalid identities fail before the candidate replaces the campaign. | [Native acceptance passed in full](KNOWN_ISSUES.md#m156-native-checkpoints). Camera-independent restocking is a separate design change. |
| **M157 · Vermillion Station tickets** · DLG-001 · P1 · Native acceptance passed | [Counter transactions](#m157-vermillion-station-tickets) run through the shared SCR, DLG and currency paths. | The player confirmed reservations, purchases, refunds and persistence for [both characters](SAVEGAMES.md#m157-native-checkpoints). |
| **M158 · Dialogue presentation and text overflow** · DLG-005, DLG-006, DLG-011 · Complete | Opening voice, overhead farewells and adaptive layout for voiced and unvoiced speech. | [Full native acceptance](#m158-dialogue-presentation-and-text-overflow) · [Regression checkpoints](SAVEGAMES.md#m158-native-checkpoints) |

### Merchant save integrity

**M156 · SAVE-003 · Native acceptance passed in full.** The player confirmed recovery of the original `learning schematic` save, merchant transactions, apprentice training, restocking and subsequent save/load behavior. The [installed replay](../src/content/world/inventory/stock/merchants.rs) also covered both purchase and training orders and a pending timer across distant sectors. [Original slot IDs and hashes](KNOWN_ISSUES.md#preserved-campaign-saves) · [Native checkpoints](KNOWN_ISSUES.md#m156-native-checkpoints) · [Five additional Esquire saves](KNOWN_ISSUES.md#m156-campaign-findings)

QUEST-030, DLG-012 and UI-027 stay independent. Technical Manuals contribute to their carrier's effective manufacturing expertise. M171 uses the selected crafter's learned disciplines and expertise.

### M157 Vermillion Station tickets

**17 December 2026 · Native acceptance passed in full.** The player confirmed reservations, purchases, refunds and persistence for Raethrys and Esquire. [Esquire's failure](SCR_COVERAGE.md#m157-group-visibility-and-ticket-reservations) occurred in the nested group loop after a successful attachment change. The installed dialogue sells reservations for Ashbury and Blackroot to both characters. Answers influence the carriage recommendation. Neither aptitude blocks purchase. The [campaign tests](../src/content/world/interaction/tests/tickets.rs) check both destinations, refunds, independent and repeated bookings, cancellation, affordability, reload and sector replacement.

**Post-acceptance responsiveness.** The [release measurements](DIALOGUE.md#m157-timing-and-input-checks) isolated a wait for an unrelated timer between dialogues. Matching replacement dialogues now open in the response handler. The railway regression controls passed native acceptance in M158.

**Separate railway follow-up.** Start from the two [Conductor slots](SAVEGAMES.md#m157-native-checkpoints), each with an unused Ashbury reservation. The player confirmed that “Can we board then?” reaches the [SCR 1748 blocker](KNOWN_ISSUES.md#tarant-vermillion-station) at statement 18 (`SAT_GET_STAT`, opcode 33). Detector presentation, actual aptitude thresholds, carriage assignment, refusals, Persuasion exceptions, boarding and arrival remain separate. Rail Use has its own historical action 18 report.

### M158 dialogue presentation and text overflow

**17 December 2026 · Full native acceptance passed.** The player confirmed
[opening voice and overhead closing speech](DIALOGUE.md#speech-lifetime),
[adaptive text dimensions](DIALOGUE.md#adaptive-dialogue-layout), overflow
scrolling and camera input isolation. [Escape behavior](DIALOGUE.md#dialogue-exits)
and the M157 railway regression controls also passed. DLG-005, DLG-006 and
DLG-011 are closed. [Native checkpoints](SAVEGAMES.md#m158-native-checkpoints)

**Automated verification.** The 15 focused installed-data checks passed,
including the mixer, HUD, campaign replays and M157 transactions. The
voiced handoff check supplies the result of a nested script call using
installed recordings. The railway checks run the original replacement
scripts. Both portable suites passed (352 default, 401 windowed), along
with formatting and strict Clippy. SHA-256 matched all 503 original saves.

## D. M143 scope and acceptance

**Choose COMBAT-013 and MOVE-003 first.** Movement resumes with the wrong pose or continues sliding during a nonlethal collapse. That affects any sufficiently exhausted PC, including a caster outside an ordinary weapon exchange. It has stronger before/after evidence than Brehgo’s missing apparition and fewer unknowns than reconstructing an older full-pack handoff. The current scheduler already chooses a nonfatal fall for an unable combat participant and removes the held pose when able. Ground walking has an unconscious check. Inspect in-flight movement, out-of-combat updates and restoration at those boundaries before changing them. [Combat scheduler](../src/content/world/inventory/combat.rs) · [Existing fall presentation](../src/content/world/inventory/combat/presentation.rs) · [Movement orders](../src/content/world/prefetch.rs)

1. On a copy of **pre unconscious, cast fire flash**, reproduce the transition using ordinary spell expenditure. Use **unconscious no animaton** (original spelling) to compare restored and live behavior. CE’s fatigue setter requests knockdown and ends the critter’s turn when it first becomes unconscious. Its recovery event requests get-up when fatigue crosses from ≤0 to >0. Use the existing directional actor ART and authoritative vitals. [Named slots and hashes](KNOWN_ISSUES.md#m141-native-playtest) · [CE collapse](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/critter.c#L475) · [CE recovery](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/critter.c#L1331)
2. Verify a pending route stops advancing on collapse, the actor falls once, and subsequent updates hold the downed pose and tile while unconscious. Test recovery in the same area, get-up, idle, then an ordinary new walk. Exercise a cast outside the turn scheduler and one turn-based case. Use the same behavior for a follower where its fatigue follows that path. Preserve normal cast cost, recovery cadence, HP and turn ownership.
3. Save/reload while down and after recovery. Keep pose, actor identity and movement eligibility consistent with restored fatigue. Cover a healthy control and a lethal hit through the existing death regression. Leave stun grenades, spectral disappearance and general follower pathfinding to their own milestones. [Existing fatigue/death control](../src/content/world/inventory/casting/actors.rs) · [Wheel Clan scripted-fatigue regression](../src/content/world/interaction/tests/wheel.rs)
4. **Player acceptance.** From the pre-cast slot, cast Fireflash, attempt movement during collapse, wait for positive fatigue and walk again without changing maps. Request matching vanilla and RS frames at collapse, while down and on the first step after recovery, plus the player’s observation of any sliding between frames. Record the result before closing either issue.
