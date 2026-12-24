# Arcanum-RS — Known Issues

M84-R developer commands passed milestone acceptance, including the original merchant and bridge payments, player-only combat protection and full-restart persistence. [Native verification](AGENT_WORKFLOW.md#gameplay-testing-commands)

## Triage

- **P0 — Critical:** crashes, data loss, duplication, corrupted state or unsafe persistence. Fix immediately.
- **P1 — Blocking:** defects that prevent ordinary gameplay or invalidate the current milestone. Fix before merging the affected milestone.
- **P2 — Compatibility:** nonblocking visual, behavioral or content discrepancies. Defer to the relevant subsystem or the Grand Compatibility Sweep unless a shared correction is already in scope.
- **P3 — Polish.** Optional presentation refinements to working features.

Status: **Open**, **Needs reproduction**, **Deferred**, or **Resolved**. Keep reproduction steps, evidence and dependencies current. Do not mark an issue resolved without verifying the affected production path.

The [M142 backlog audit and roadmap](BACKLOG_TRIAGE.md) indexes these reports by their status after the M141 merge. Earlier milestone observations and acceptance procedures below retain their original context.

## M175 Mysterious Gem

**P1 · Resolved. The Riddlers passed native acceptance on 24 December 2026.**
Winning the ancient game in Black Root awarded the gem, but using it
returned “Item has no supported backpack Use action”. The backpack only
ran tool scripts that needed a second target. CE's `item_use_on_obj` runs
`SAP_USE` directly for a usable tool without `OIF_NEEDS_TARGET`. Classic
right-click also allows this use.

The [backpack](../src/content/world/inventory/casting/consumable.rs)
now runs the same script transaction with or without a target and checks
placement before spending the item or action points. For the Mysterious
Gem (15150), S2988 checks the winner flag f2730. A winner hears sound
8812, loses the gem and gets one nearby Naked Halfling. The
[Riddlers replay](QUEST_COVERAGE.md#m175-the-riddlers) checks the original
prize, a second use attempt and the halfling's identity after reload.
Using a looted gem without winning casts Quench Life (59) on the player,
as specified by S2988.

## M174 Princess Aria

**P1 · Resolved. Amulet pickup passed native acceptance on 23 December 2026.**
Taking Aria's amulet at Razors Pointe failed before and after accepting
quest 1001. The original InsertItem script S1029 stopped at statement 2
with unsupported action 33 (`SAT_GET_STAT`). The inventory callback lacked
the triggering player's effective stats. CE's `script_execute_action` reads
the stat from the specified character and applies the speech override for
Intelligence. [Inventory callbacks](../src/content/world/inventory.rs) now
supply the existing script stat values when the player triggers the event.
The [replay](QUEST_COVERAGE.md#m174-princess-aria) covers the Intelligence
threshold, examination, truthful report, rewards and persistence.

## Tarant playtest on 22 December 2026

The maintainer's [native campaign results](QUEST_COVERAGE.md#tarant-and-cumbria-native-routes)
and [save evidence](SAVEGAMES.md#tarant-and-cumbria-playtest) cover the
accepted M169 baseline `2cefca9`. The [factory raid](#bates-factory)
passed native replay in M172. The [mansion guards](#bates-mansion-guards),
[exit](#lock-001--remaining-access-dependencies) and [sale](#bates-mansion-sale)
have different triggers. See the [proposed work packages](BACKLOG_TRIAGE.md#proposed-work-after-m169)
for the remaining Tarant checks.

## M169 regional trainers and mastery

* **P1 · Roseborough reunion · Resolved in installed replays and accepted in native play.** On the direct
  journey after curing Chambers, Druella could remain at the barracks
  indefinitely. Her departure needs an ordinary pulse while the PC is
  at least ten tiles away but still within AI range. The old campaign
  test supplied that pulse before leaving Dernholm. Loading the first
  native Roseborough save reproduced the omission. RS now allows a
  [bounded departure at the destination](SCR_COVERAGE.md#one-shot-departures).
  The direct Teleportation test and all three reported saves passed.
  The main route and the five negative checkpoints kept their authored
  outcomes. This intentionally protects against a missed local pulse
  even where CE scheduling permits one. The maintainer confirmed Druella
  and Adkin Chambers together in Roseborough. Vanilla departure timing
  remains unmeasured. See the [isolated retest](SAVEGAMES.md#m169-reunion-retest).
* **Resolved on the tested route.** Compact
  signed training checks blocked some Expert offers. NPC skill reads,
  scripted stat effects, callback and relocation support were missing
  from the linked encounters. [Training](TRAINER_COVERAGE.md) and
  [the quest branches](QUEST_COVERAGE.md#m169-branch-matrix) now include
  the two Master titles and sight recovery. The maintainer verified
  the rescue, escort, ranks, Stout's death and items, the cure and
  hostile Stun. The [native index](SAVEGAMES.md#m169-regional-training)
  separates the main route from the negative controls.
* **P2 · Inventory space.** Leave 2×2 free before killing Stout.
  S1676 advances the proof quest even on a failed transfer. Without
  insertion, S3059 never reveals the eyes for normal looting. This
  matches the script and CE transfer paths. In the full pack potion
  control an empty tile would strand a hidden object. RS retains the
  M144 safeguard and rejects that response. Make room and retry.
  Inserting into a junk pile exposes the potion normally.
* **P2 · Remaining comparisons.** The installed combat tests cover
  learned direct Stun and an eligible single-use offensive poison.
  They do not establish parity for the complete CE action planner,
  target priorities or animation timing. Detailed hostile turn, recovery
  and escort timing comparisons remain open.
  The trainer inventory identifies unplayed speakers and noncombat
  effects still needing independent comparisons.

## M168 Black Root inn

**[Native acceptance granted for the tested route](SAVEGAMES.md#m168-black-root-playtest).**
The maintainer accepted the observed Hallaway and Garret gameplay. The
additional [player save](SAVEGAMES.md#m168-player-checkpoint) is available
for future regression work. Its name alone establishes no defect.

**P2 · Resolved in M168 · Quest giver reaction.** On M167, returning the box through D1726.145
awarded XP and alignment but left Hallaway's reaction unchanged. The shared
quest write now stages CE's acceptance floor and completion bonus through
the existing speaker account. This also adds 10 to the two successful Gladys
returns, on top of her explicit dialogue effects. See the [branch matrix](QUEST_COVERAGE.md#m168-hallaway-and-garret).

**Installed content and existing limits.** D1726.119/121 and D1727.7/10
can offer a payment without a sufficient balance. RS rejects the whole
transaction. The normal guarded offers hide below the price. Completion
sound remains a separate [logbook issue](#m147-arbalah-checkpoint-and-native-checks).
The second day of rest from these saves can also cross an existing
Gilbert timer (S1037.11, minute 79166, quest 1013). This independent
event leaves Hallaway's reward and permanent bed permission in place.

## M167 live world overview

**[Native acceptance granted](SAVEGAMES.md#m167-live-world-overview).**
The maintainer accepted the visual presentation and observed zoom behaviour
in Tarant by day and night at all six scales, at 1920×1080 with Classic UI
at 175%. Fractional zoom extends the live RS camera.
CE's `location_xy` and `location_at` projection and ordinary interaction,
collision, script and travel rules remain the reference.

* **P2 · Large-window zoom and resize · Corrected and tested offscreen.**
  [PR #175](https://github.com/xi-void/arcanum-rs/pull/175#discussion_r4999631318)
  identified a fatal 25-sector limit. At 1920×1200 a pan could cross
  that limit even after a successful zoom. The [coverage calculation](SECTOR_PREFETCH.md#live-camera-coverage)
  now accounts for the worst camera alignment before streaming. Quarter
  scale remains available through 2560×1440. A 3440×1440 or 3840×2160
  window uses 0.5× for that request and keeps the original preference.
  The [Vulkan resize control](GPU_RENDERER.md#validation) passed on
  Intel HD 520. Native display transitions remain unverified.
* **Resolved in automated checks.** The previous 12-sector footprint
  also limited collision preview. The [worker](SECTOR_PREFETCH.md#live-camera-coverage)
  now holds both views during handoff and reserves extra route sectors.
  At fixed time, the Tarant comparison found identical script state,
  heartbeat report and combat report at all six scales. The 1080p
  script vicinity stays at 26 tiles and ordinary AI retains its 30-tile
  range. Atlas discovery still observes the player's committed position.
* **Local walking.** From (90236,84209), the installed regression plots
  (90228,84211), (90230,84211), (90236,84209), (90237,84209),
  (90238,84209), (90241,84209). Both 1× → 0.25× and the reverse
  complete all six legs with an uncached final sector at 40 ms updates.
  At 250 ms updates the inn door closes on the return approach and
  ordinary collision stops the queue. The test checks both outcomes.
* **Picking at fractional scales.** Filtering retains edge coverage.
  Picking tests the original opaque sample at the display pixel centre.
  A thin blended fringe alone is not a hit target.
* **P3 · Deferred · Scrolling defaults.** Increase default keyboard and
  edge scrolling speeds for modern resolutions. Preserve explicit
  `keyboard_scroll_speed` and `edge_scroll_speed` settings.
* **P2 · Deferred · Camera performance.** Investigate slower rendering
  while scrolling, the cost of experimental 0.25× and occasional holds
  during sector streaming. The last complete frame stays visible during
  worker loads. Scene ordering and lighting can still stall the presentation
  thread. Repeat the [offscreen measurements](PERFORMANCE_BASELINE.md#m167-live-world-overview)
  under lighter desktop contention when convenient.

## M165 inventory, attributes, poison and traps

**Implemented · [Native acceptance pending](SAVEGAMES.md#m165-combat-and-status-feedback).**
M164 was accepted and merged into master at `18972e1`. Its native findings
identified undersized totals, generic Weapon hover, white modified values
and missing poison and trap feedback.

* **Classic.** The readable inventory role displaced the large ART digits.
  The controls lacked a shared hover target and the inventory exposed only
  totals. Both pictures and values now use the [structured window](UI_THEMES.md#classic-message-window).
  The weapon and defense formulas already agreed with CE at the rating level.
* **Character sheet.** The renderer had no source-aware adjustment sign.
  CE `charedit_refresh_stat` and `effect_adjust_stat_level_no_innate` exclude
  innate causes. RS evaluates worn, award and temporary effects (including
  scars) without race, gender or background. Positive is green, negative
  red and zero white. Derived and resistance values keep ordinary colors.
  Counting the direct poison penalty in that same sum is an explicit M165
  extension to CE's effect-only color test.
* **Gameplay.** Accumulation, timers, damage channels and trap dispatch
  existed. Missing pieces included the extraordinary Constitution write
  check, physical resistance on pulses, the Wine flag, offensive poison
  consumables, the poisoned HUD and TrapEyeCandy playback. See
  [calculations and installed sources](CONTENT_FORMATS.md#m165-combat-ratings-and-poison).
  Observed ownership alone cannot establish autonomous use of an offensive
  item. That AI decision remains unverified. A nonresident poisoned actor
  uses its last saved vitals and defenses until the actor is resident again.
  Physical hover, live sound and presentation still need the maintainer's check.
* **P2 · Corrected in portable tests.** The [PR 173 finding](https://github.com/xi-void/arcanum-rs/pull/173#discussion_r4988383110)
  reproduced at `db2c288`. An NPC with 100 poison and 27 damage took a
  one-point pulse after reaching CN 20. RS scheduled death and decay at
  28 damage before clearing poison. CE `combat_dmg` checks death after
  the poison write. [Vital updates](../src/content/world/inventory/casting/actors.rs)
  now retain all 28 damage against the restored 30 maximum. Recovery also
  refreshes NPC maximum HP before a simultaneous pulse. The review fix
  passed 14 focused portable checks, 10 installed controls, 370 default
  and 420 windowed tests, formatting and strict Clippy.
* **P1 · Corrected in headless tests.** The [second PR 173 finding](https://github.com/xi-void/arcanum-rs/pull/173#discussion_r4989005479)
  reproduced at `bc5bdd0`. A strike with one poison and one normal damage
  took a living NPC from 28 damage against 30 HP to 29 against 28 HP.
  Testing the old damage against the new maximum skipped the fall,
  Dying and kill credit. [Strike resolution](../src/content/world/inventory/combat/resolution.rs)
  now uses the same [health transition](CONTENT_FORMATS.md#poison-and-attribute-effects)
  for death effects, dispatch and rewards. The 100 XP fixture awards
  3 damage XP and a 20 XP kill bonus once. The installed Arbalah
  checkpoint ran Dying once and paid the deferred bonus. The review fix
  passed 22 focused checks, 14 installed controls including Dying
  interception, 376 default and 426 windowed tests, formatting and
  strict Clippy.
* **Targeting follow-up.** M164 capped the preview at 100 and used
  malfunction risk for the magick/tech badge. The [CE preview calculation](CONTENT_FORMATS.md#displayed-attack-effectiveness)
  now uses actual opposition and retains values above 100. In Schuyler ·
  Esquire, Expert Firearms with rifle 6065 still incurs a six-point light
  penalty against the Zombie at (99,92), RGB (216,195,153). The expected
  result is 119% with ART 585. At (100,86), RGB (74,80,98), the penalty is
  20 and the result is 105%. Expert melee next to the first target shows
  125% with no icon. The vanilla 127% screenshot verifies layout separately.
* **Vial counters.** The previous 15-row transparent labels let the HUD
  show through. The [Classic fields](UI_THEMES.md#classic-message-window)
  restore 12 rows for centering and 13 for black fill. The original
  y offset of 137 already gives the reference baseline. Poison keeps
  its transparent background.

**Automated verification before PR review.** 55 distinct installed-data tests passed,
including M150, M152, M155 and M164 controls. Coverage includes actual
walks by Raethrys and Esquire, disarm outcomes, scene transitions, a
fresh-process poisoned save, a follower, weapon and natural attacks,
and decoding and mixing the two sounds. Both Classic typography profiles
ran offscreen on Intel HD 520 Vulkan. The initial 46 captures include inventory
at 800×600, 1280×720, 1920×1080, 1365×813 and 1027×711 (requested scales
100%, 125%, 175%, 150% and 75%), plus sheet and poison transitions.
Portable suites passed 364 default and 414 windowed tests. Formatting,
strict all-target, all-feature Clippy and both optimized Linux builds
passed. SHA-256 verification matched 830 original saves, 3,538 protected
entries including the installed data and walkthrough, and 12 isolated slots.

**Follow-up verification.** The [Schuyler comparison](../src/content/world/interaction/tests/combat_feedback.rs)
checks the same Zombie and light with a rifle, all four melee training
states, a reload and the re-equipped rifle. The [Vulkan checks](../src/viewer/hud/messages.rs)
add 20 captures across the same profiles and sizes. In the 800×600
Original Classic capture, the foreground masks for “To Hit:”, 127%,
165 HP and 133 fatigue matched vanilla at a 65% grayscale threshold.
Changing both counters to 088 and back reproduced the first frames.
The installed M152, M155, M164, weapon counter and M165 poison and
inventory controls passed on rerun.

**P2 · Existing lighting and cover limits.** The attack calculation handles
critter emission flags, Dark Sight and live scene lights. CE also derives
emission from worn item flags in `item_recalc_light`. RS still lacks that
equipment light source. Esquire's loadout has no such item. Partial cover
also has no distinct RS flag. Neither limitation calls for hiding a genuine
lighting icon or changing strike resolution in this display correction.

**Offscreen testing.** One two-worker run exited with SIGSEGV while
M164 and M165 were capturing frames. A subsequent single-worker run
was terminated before completion. The test helper now serializes each
offscreen device's lifetime. The same four tests passed together with
two workers. The cause of the original fault is unconfirmed. Production
Vulkan device handling is unchanged.

## Equipment destroyed during insertion

**P2 · Resolved in headless tests.** The [PR 168 review](https://github.com/xi-void/arcanum-rs/pull/168#discussion_r4975053753) reproduced on the M163 baseline. `ItemCallbacks` recorded the IDs targeted by `SAT_DESTROY`. Player equipment committed the other script writes but placed both items unconditionally. Follower auto-equipment always returned the old item when the new one survived. Consuming the new item skipped the staged return entirely.

**Correction.** Both paths now resolve the two placements independently. A consumed item keeps its ID in `Place::Consumed` with no cell or active wield effect. Armor ART and wield preparation use the surviving equipment. [Transaction results](MACHINE_DIAGNOSTICS.md) identify consumed items separately. The existing save representation handles these placements.

**Original behavior.** CE `item_wield_set` and the installed executable agree. A swap removes incoming then worn, checks room for the old item (0x464BB8), then inserts old and new (0x464C0E, 0x464C27). Unequipping checks room first (0x464CE0). A later destruction request cannot supply the required cell. RS keeps validation ahead of publication so a rejection commits no callback effects. `item_force_remove` dispatches RemoveItem (28) after unlinking and unwielding. `item_insert` dispatches InsertItem (21) after linking. CE's destroy action calls `object_destroy` and continues. It has no event guard, but the swap does not test destruction on removal before reinsertion. There is no evidence for treating RemoveItem as a cancellation of that insertion. The interpreter remains unchanged.

**Installed UAP.** The [attachment census](../src/content/script/coverage.rs) checked winning prototypes and MOB overrides, both action arms and the equipment replacement S1239.8 → S2910. No equippable item among 1,105 prototypes and 3,172 placed instances requested self-destruction. No equipment RemoveItem attachment was found. Unattached SCRs do not establish an encounter. The three self-destroying InsertItem matches are all non-equippable. Statements are zero-based and prototype IDs are serialized.

| SCR | Item and binding | Required branch |
|---|---|---|
| S1494.2 | Idol 5657, prototype 15085, `arcanum1-024-fixed/g_4eb1a76d_9bc3_4bc4_aab3_50d753fa6636.mob` | Flag 2478 set and recipient name 6669. Static match. |
| S2631.4 | Bessie Toone's deed 6698, prototype 15200 | Recipient 6700 (Percival) or 6699 (Sarah). [Both ordinary handovers](QUEST_COVERAGE.md#quest-031-mine-audit) consume it. |
| S30283.0 | Void animal carcass flank 5620, prototype 15218 | Recipient name 6550. Static match. |

**Verification.** All six [synthetic equipment regressions](../src/content/world/inventory/equipment/destruction.rs) failed before the fix and passed afterward. They mount a test SCR on real equipment and use normal equipment and transfer operations. Checks cover empty slots, swaps, unequipping, independent follower outcomes, full-pack rejection, weapon and shield restrictions, armor ART, bonuses, flags, XP and save restoration. Failing the second insertion also rolled back the first item's staged destruction and reward.

The 22 focused installed checks and eight historical controls passed, including both deed returns, Joachim's note, Gaylin's amulet, Gladys's ring, Praetor's handovers and Virgil holding the tax case. Portable suites passed with 356 default and 405 windowed tests. No campaign checkpoint exercises the equipment defect. Native visuals and input were not tested.

### Other inventory callback paths

**P2 · Needs reproduction, separate from equipment.** Code inspection found two other possible ways to miss staged destruction. A keyring's deferred InsertItem in `Layout::insert_with` runs after the transfer's destruction check. When a dropped dialogue gift gathers other loose items, `Spill::dialogue_gift` stages their insertions but `Spill::commit` uses their planned destinations. The transfer checks only the gift ID. Neither has a matching installed self-destruction case. Ordinary transfers also check destruction before the final grid fit, whereas CE `sub_461CA0` checks insertion first. These paths are unchanged.

## M163 Praetor's taxes

**P1 · Resolved, native acceptance passed.** The player extensively tested the taxation chain and alternative resolutions without further discrepancies. M162 displayed the first task but dropped Praetor's `Q:1000` on return, including the handover. The shared response evaluator now follows the installed quest reply table including nested redirects. Headless checks also verified positive DLG item checks and handovers with the original item on an active follower. See [route evidence](QUEST_COVERAGE.md#m163-praetors-taxes) and [playtest slots](SAVEGAMES.md#m163-praetor-playtest).

**P2 · Corrected in headless tests.** Lockpicking and lock spells logged a guard notice without dispatching the witness response. They now use the same observer checks and CatchingThiefPc handler as structural damage. The Hedgewizard did not detect the quiet pick from his starting position. Moving him beside the PC provoked him. Breaking the chest or using Unlocking Cantrip provoked him from his original position.

**P2 · Corrected in headless tests.** The mayor's CH 13 reply 122 was disabled by `re - 5`. CE reads zero when whitespace separates the sign from the digits. The reply now reaches 351 with unchanged reaction, including after a prior stolen-case handover.

**Authored restrictions.** Learn about Tarant from Dante before first asking the mayor for taxes. Rereading the paper cannot undo the consumed inquiry. Giving the dagger unconditionally at 102 closes the tax bargain even if the player asks for taxes at 431. The thief's early statuette trade tests malformed `l9 1` at 172. Use the ordinary job. Early poison exchange can leave 1007 Mentioned. Lost or destroyed side items can leave the journal open. S1019/1020/1026 global failure and S1025/1024/1032 insertion leads did not fire on the tested originals.

**Reward exceptions.** At reaction below 20, reply 317 runs S1000.75. Its legacy 500g payment leads to the usual 200g reward with the case still in the pack. With low Intelligence, line 241 promises 100g without awarding it. Missing the case at 430 leaves a gap at reaction 42–49. UAP sends both active-Dante handovers through his departure. Sold Your Soul can prevent recruitment even after raising base alignment.

**Guard count.** All five placed S1018 guards dying once only raises v1003 to 5. The mayor requires exactly 6. Resurrecting one and triggering a second death on him activated the ordinary handover. The low-Intelligence alternative says to take the taxes but lacks the item transfer. Neither condition was changed.

## M162 Gladys's family ring

**Quest 1003 · Authored restrictions, native acceptance passed.** Archibald's attraction reply fails through effective Persuasion 3 and succeeds from 4, with identical wording. The [full sequence](SAVEGAMES.md#m162-gladys-playtest) works on the M161 engine. Bernard's reaction gate can also hide the introduction until the next conversation.

**Campaign inconsistencies.** Insulting Gladys can leave 1003 Mentioned with all future contact blocked. S2116 would botch a known open quest, but the installed Gladys has no such Dying binding. The installed dialogue also allows reconciliation after theft. The missing gift is skipped and the same ring can go back with regards. Preserve the [resource behavior](QUEST_COVERAGE.md#m162-gladys-and-the-family-ring). No evidence calls for an NPC exception.

## M160 follow-up

**M160 native acceptance passed.** The player accepted Preston's restored corpse, the Arbalah/Brehgo outcomes and the [four follow-up corrections](SAVEGAMES.md#m160-follow-up). The presentation and input reports below remain separate.

### Classic HUD feedback and tooltips

**M164 · Resolved · Native visual acceptance granted.** The maintainer accepted the implemented scope, including the floating selector preview and persistent learned-spell information during targeting. Both are intentional RS enhancements. The [Classic window](UI_THEMES.md#classic-message-window) now retains message categories and typed hover data. Script feedback previously lost its second operand, awards reached the HUD as joined text, combat used a formatted hint and learned abilities exposed only their captions.

The following references and checks support future regressions. See the [acceptance and automated evidence](SAVEGAMES.md#m164-classic-feedback) and [Raethrys originals and hashes](SAVEGAMES.md#m160-follow-up).

* **Passport.** In `altarpasswordinventory`, inspect Preston's passport. S1327.1 uses PRINT_LINE 1, type 6. CE `script_print_line` passes that category to UI_MSG_TYPE_FEEDBACK, interface ART 444. Compare `passport_symbol_vanilla.png` and `noicon_passport_rs.png`. The ring in `nosymbol_passport_rs.png` also emits type 6. The ordinary matchbook uses a separate examination with name and weight (`matchbook_symbol_vanilla.png`). Its generic ART 432 and feedback ART 444 resolve to the same file here.
* **Shrine.** In the same slot hover the shrine. Independently traced S1238.2 to PRINT_LINE 1, type 6 and the same ART 444 in the lower message window. `symbol_shrine_vanilla.png` also shows a separate overhead remark. `nosymbol_shrine_rs.png` shows the inscription alone. Keep the companion trigger and WORLD-002 state separate.
* **Combat.** `tohit_icon_not_shown_rs.png` shows Kite Scout at 37%. The target frame is ART 582 (`Pen_BullsEye.ART`). Its labels depend on current attack penalties. The existing hit calculation has no independent cover flag, so the HUD does not infer a cover badge.
* **Awards.** Compare `arbalah` against `blessing_got_rs.png`. Blessings use ART 441 and curses 440. The notice and effect description are separate. The +5 Reaction Modifier, journal and distinct grant 67 / removal request 670 remain unchanged.
* **Learned spells.** `harmspell_vanilla.png` shows the red icon, Harm, “Minimum WP: 6”, “Fatigue: 5” and a damage description. `harmspell_rs.png` showed only the name. Check the restored quickbar fields and the selector preview, which shows the same information above the open selector.
* **Targeting.** Vanilla leaves the window empty. The requested RS enhancement keeps the selected learned spell in the lower window across empty terrain. Check switching spells, leaving a target, a rejected cast, cancellation, successful casting and returning from a panel. Only the open selector lifts the preview.
* **Sheet.** The December 18 vanilla captures show the four skill illustrations, a red next-investment minimum even when already met, maximum Bow without that line, and different Novice descriptions for Healing Salve and Molotov Cocktail. Check these alongside the identity fields, stats, categories and spell rows, including unlearned Disarm. Hover must leave points and selection unchanged.
* **Save and Load.** Compare the 23:52:46 reference with the 23:52:25 RS capture. The old panel drew only metadata, rounded away the clock phase and placed the toggle over the missing portrait. The selected snapshot supplies the identity, date, time, area and story. The 23:53:20 reference shows the ART 442 save confirmation. Check normal and quick operations and a switch to Esquire.
* **Atlas.** The 1280×720 capture `2026-12-18_22-16-09-399720875.png` shows black bars under 1078 W and 1000 S. Filled 60×21 labels covered the lower trim at 120%. The [atlas](MAP_UI.md#original-data-and-coordinates) now draws transparent 60×18 labels over the original plate.

### Combat mode keyboard cycle

**P2 · Deferred input compatibility check.** The player reports Space should alternate ordinary turn-based and real-time combat, with Fast selected in Options. Compare repeated presses starting from each of the three modes, both outside combat and mid-turn. CE `intgame.c` calls `combat_turn_based_toggle`, which writes the turn-based preference. RS `toggle_turn_based` retains the separate fast preference. Check its effective state on returning from real time. Preserve Fast, initiative, AP, pending actions and settings. No key handling changed in M160.

### Corpse equipment in the loot window

**P2 · Deferred inventory presentation.** Load `fahrkuspaperdoll` and loot the dead actor. The player reports that vanilla displays the deceased actor and equipped items. Compare portrait, paperdoll, weapon, armour and accessory slots against each worn item's real identity. Check individual removals, immediate slot refresh, Take All, capacity and reload. Ensure one owner and one instance across carried and worn inventory. Reuse M155 NPC gear and [M145 corpse transfers](SAVEGAMES.md#m160-crash-site-decisions) as controls. Living follower auto-equipment is a separate behavior.

## Post-M155 native findings

**16 December 2026 · [M156 merchant save integrity](BACKLOG_TRIAGE.md#merchant-save-integrity) passed native acceptance in full.** The player reported these issues while preparing Esquire for Vermillion Station. The note, room reaction and inventory reports remain separate. [Additional Esquire campaign findings](#m156-campaign-findings)

### Preserved campaign saves

Originals are in `$HOME/.local/share/arcanum-rs/saves/<slot>.ars`. Read-only, byte-compared copies are in `$HOME/.local/share/arcanum-rs/regression-fixtures/post-m155-evidence/<slot>.ars`. All five version-1 payloads pass CRC-32. The hashes cover whole files. Replay only on further copies in an isolated store. Never overwrite, repair in place or remove the failing slot.

| Embedded name | Slot ID | SHA-256 |
|---|---|---|
| `learning schematic` | `000000000000000018f1ce568e748920000b220d00000003` | `b452e24b01ced7f2e0f056247b56b91a9425ec2acee32933d3c76f3fbb350647` |
| `shrouded hills herbalist` | `000000000000000018f1ce36a79dafe3000b220d00000002` | `fbff5df21243b065a28e1bb06f813e64c1ec11771add987f74678c0cc0f268a1` |
| `JoachimsNoteToVirgil` | `000000000000000018f1ce0b24ba7175000b220d00000001` | `737b8f8bbcfb0d2fa5e272c2f1c401cdffaa974d320f3c6372e6fb9128325051` |
| `shrouded hills can't read virgils note` | `000000000000000018f1cdf8e1458cbf000b220d00000000` | `29f19ff2997b13711bcf0936e582791c06be556889fd9b1c59d82d1a4d29c7b1` |
| `vermillion station train fun` | `000000000000000018ef82b6bff634b000000cbd00000002` | `54f9da2556e76b45b82d4901953da13e2a4f5351214ff8a7bf745ebb44d7e8a3` |

### SAVE-003 Merchant restock identity

**P1 · Resolved in M156 · Native acceptance passed in full.** The player confirmed recovery of Esquire’s unchanged `learning schematic` save, merchant transactions, apprentice training, restocking and subsequent saves and reloads. The original loader rejected these bytes with `Invalid merchant restock identity`. Opening barter with Gaylin is sufficient to create the affected record on `arcanum1-024-fixed`. The later request to change when visible merchants restock is tracked separately under [TRADE-004](#trade-004-merchant-restocking-and-camera-visibility).

- **Before interaction.** In `shrouded hills herbalist` at (90216,84110), group 14 generator `2:eb5b5fe1bf54314582da84da2bc623fc` already has child `65535:5b000000000000000000000000000000` at (90215,84107). She is absent from the met list, merchant accounts and restock events. This is a verified pre-barter checkpoint. For an earlier approach use the [Esquire bank saves](#shrouded-hills-bank-checkpoints).
- **After interaction.** At (90221,84110) the same child is the speaker in DLG 2816 line 119’s quest 1160 record and holds 2,533 gold. A new restock for substitute container `2:f01210e3826fd4118f1d00a0cc6511c6` names that child as merchant and is due at game minute 10179. Esquire’s gold fell from 94,734 to 93,344, Heal changed to Apprentice and both new schematics remain in the pack. The pending event predates their consumption.
- **Load boundary.** CE’s `inven_ui_create` selects substitute or direct stock and `item.c` schedules respawn on that owner. [Opening trade](../src/content/world/inventory/trade.rs) schedules nonzero stock sources before any purchase. [Restore](../src/content/world/inventory/save.rs) accepted map-owned generated accounts but required original map records for both ends of a restock. That excluded generated merchants generally, including those with direct stock. Accounts and timers now share the map identity check after actor reconstruction. A timer must also identify a live NPC record with the corresponding direct or substitute stock source. No ID, item, account or timer is rewritten.
- **M126 control.** QUEST-012 established a pending off-screen heartbeat and corrected two weapons cloned into one worn slot. Both Esquire saves already have one weapon equipped (6117) and the other (6049) in Gaylin’s inventory. The same generator is involved, but the restock check is a distinct persistence defect. The [M126 hand-in regression](../src/content/world/interaction/tests/qintarra.rs) covered generation, transfer and reload without barter. In `regression-fixtures/m126-playtest/arcanum-rs/saves/`, `gaylin in srhouded hills missing` (`000000000000000018ef9c47bfac8b4a0000eb9200000000`) has no child. `M126 - Gaylin hand-in` (`000000000000000018efa3963f382b2400010f1e00000001`) and `M126 - Gaylin - Qintarra revealed` (`000000000000000018efa3965887d36d00010f1e00000003`) have a child and no Gaylin restock.

**Headless verification.** The [shared identity test](../src/content/world/inventory/save.rs) reloads Lloyd Gurloes with his original chest alongside a script-generated NPC (prototype 17305) with direct stock. A dangling child, container used as an actor, wrong-map actor, hidden generator and both mismatched owner combinations fail before the candidate world can replace the active campaign. Active objects, scripts and player position compare equal after each rejection. [Campaign tests](../src/content/world/inventory/stock/merchants.rs) also reconstruct a distant sector and return with the same child, event and account. A fresh greeting and training alone leave the timer absent. Opening barter creates it even without a purchase.

The original slot retains the complete saved item list, accounts, event deadline and random stream. The replay holds stock until the deadline, replenishes once, reloads without repeating the roll, then buys through the trade transaction and persists the next deadline. This last purchase opens trade directly in the test. The fresh purchase sequence uses Gaylin’s dialogue. No native input or overnight navigation was automated.

**M156 verification.** All seven M156 installed checks and 15 adjacent checks passed, including M126’s Gaylin hand-in and fresh-process campaign endings. Formatting, strict all-targets/all-features Clippy, 351 default and 400 windowed portable tests and both optimized Linux builds passed. All 73 original save hashes matched.

#### M156 native checkpoints

The isolated `m156-playtest` store contains byte copies of the two shop slots [listed above](#preserved-campaign-saves) and separate headless checkpoints. From the repository, start on the unchanged recovered slot. Switch saves with **Load Game**. Use fresh slots for manual saves.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m156-playtest" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f1ce568e748920000b220d00000003
```

In `learning schematic`, verify 93,344 gold, Heal Apprentice and both papers in the pack. Save, restart and reload. The following **M156 -** slots branch from this save. The restock branch uses a controlled clock advance and the ordinary off-screen stock update. It does not simulate overnight NPC activity.

| Load Game suffix | Isolated slot | Check |
|---|---|---|
| Before restock | `000000000000000018f1d083b1d3aad1000b46a80000000d` | At 01:35 pan the shop off screen before 01:39. Opening barter replaces the deadline and a visible chest can postpone the roll. |
| Restocked | `000000000000000018f1d0874c3b7c7e000b46a80000000f` | The due event fired once. Check stock on returning to trade, buy something and reload. |
| Bought after restock | `000000000000000018f1d08b04287da8000b46a800000011` | 93,236 gold, training retained and next timer due at minute 11458. |
| Fortifier learned | `000000000000000018f1d07c3840cf56000b46a800000009` | Found → Chemistry lists Fortifier. Fuel is still in the pack. |
| Fuel learned | `000000000000000018f1d080ad465edd000b46a80000000c` | Both papers consumed. Fuel also appears under Found → Explosives. |

For the full interaction start from `shrouded hills herbalist`. Open and close barter, buy Fuel, buy Fortifier, complete the remaining purchases and request Heal training. Finish with the farewell. Save and reload after each step. The replay bought the 12 original item instances in saved transaction order. The **M156 -** slots below let the player resume between operations.

| Load Game suffix | Isolated slot | Esquire’s gold and state |
|---|---|---|
| Barter only | `000000000000000018f1d0d58419a43d000b4c9f00000004` | 94,734 · no purchases, timer pending |
| Fuel bought | `000000000000000018f1d0d8facd8423000b4c9f00000007` | 94,344 · Fuel in pack |
| Fortifier bought | `000000000000000018f1d0dc878aeb84000b4c9f0000000a` | 93,981 · both papers in pack |
| All purchases | `000000000000000018f1d0e0016676ce000b4c9f0000000d` | 93,488 · 12 purchases, no training |
| Heal apprentice | `000000000000000018f1d0e37db2a152000b4c9f0000000f` | 93,368 · training completed, same timer due at 10372 |
| Restocked after training | `000000000000000018f1d0e6f79e729d000b4c9f00000011` | 93,368 · timer fired, training retained |
| Greeting only | `000000000000000018f1d0d22fc4436a000b4c9f00000002` | 94,734 · separate branch without barter |
| Training only | `000000000000000018f1d0d5a84b4918000b4c9f00000006` | 94,590 · Heal Apprentice, no timer |
| Training then purchases | `000000000000000018f1d0dc9d874dad000b4c9f0000000b` | 93,344 · all 12 purchases after training |

The order changes the fee. Trading increased Gaylin’s reaction by 12, reducing subsequent training from 144 to 120 gold. Training first reproduced the original item list, accounts, basic skills and generated identity. This comparison does not establish the player’s exact input order. Each fresh barter has its own schedule. Only the original branch should retain deadline 10179.

To repeat the installed campaign checks, set `ARCANUM_GAME_DIR` to the UAP installation and `XDG_DATA_HOME` to the isolated store above. Run `cargo test --locked --lib installed_m156 -- --ignored --test-threads=2` and `cargo test --locked --features windowed --bin arcanum-rs installed_m156 -- --ignored --nocapture`. The library tests use temporary saves by default. Setting `ARCANUM_M156_EXPORT=1` writes additional named slots to the selected store.

### M156 campaign findings

The player reported five additional observations during native play with Esquire. These are follow-ups only. The originals are in `$HOME/.local/share/arcanum-rs/regression-fixtures/m156-playtest/arcanum-rs/saves/<slot>.ars`. [Save preservation and verification](SAVEGAMES.md#m156-campaign-evidence) covers the separate read-only copies and SHA-256 manifest. Tiles identify Esquire’s saved position. The mine slot reported as `no sarahtooneghost` is stored as `nosarahtooneghost` and displays “Shrouded Hills” in its metadata.

| Embedded name | Slot ID | Saved map and tile | SHA-256 of the entire file |
|---|---|---|---|
| [`nosarahtooneghost`](#quest-031-bessie-toones-ghost) | `000000000000000018f1d25d8ea70edf000b5fe300000001` | `bessietoonesmine-fixed` (120, 91) | `a75e3d0b450e2f0cbde669421a17a56c69375915b3ad03a28f473e3adbc3299e` |
| [`testrestock`](#trade-004-merchant-restocking-and-camera-visibility) | `000000000000000018f1d2a46201148d000b5fe300000002` | `arcanum1-024-fixed` (90223, 84111) | `da73e8d1fc6a25fa8e59ca1e40c1cc7eb6041e99c50c460a94a5ce4b15089560` |
| [`testarrows`](#trade-003--ammunition-quantity-selection) | `000000000000000018f1d333c816cd55000b5fe300000008` | `arcanum1-024-fixed` (90258, 84152) | `5303c993380cbacc8eebcc2af7ba24894c91b7d3a58ea9b111743f5953e67806` |
| [`trashrestock`](#inv-013-renewable-trash-containers) | `000000000000000018f1d33f08fbeed1000b5fe300000009` | `arcanum1-024-fixed` (90257, 84167) | `1af9d03cb6a177f56a562afe981408c75c8f36971957c88b525ed3df8ba55a3c` |
| [`trainticketsesquire`](#tarant-vermillion-station) | `000000000000000018f1d386a205a148000b5fe30000000b` | `arcanum1-024-fixed` (62066, 65587) | `5cc27414c2bf1f683d15d571e7e00e4260395cb592396e94225506d7bc806c23` |

#### QUEST-031 Bessie Toone’s ghost

**P1 · Interaction and both resolutions accepted in M161.** In [`nosarahtooneghost`](#m156-campaign-findings) the player saw no sprite, hover or interaction and could not report the encounter to Percival. RS decoded the right resident, effective flags and ART. The critter loader rejected the constant-alpha blit mode before producing a raster, so the actor was also missing from picking. M160's corpse selection is independent.

The [mine checks](QUEST_COVERAGE.md#quest-031-mine-audit) also reproduced a missing area condition, deed destruction rejected inside InsertItem and S2637 failing on the first CreateObject after completion. Both sibling routes now leave the original ghost switched off and three persistent ore objects. See [native decisions](SAVEGAMES.md#m161-shrouded-hills).

**Presentation and combat follow-up · Native acceptance passed.** Compared with accepted M160 `bb64dfa` before correction. The player confirmed the near-black translucent appearance and wandering in RS, and accepted the Molotov correction against vanilla.

* **Hover · Corrected and [accepted](SAVEGAMES.md#m161-final-native-retest).** M160 rejected this blit entirely. M161's ambient correction worked until hover replayed the body with `AdditiveTint`, sampling the original palette again. CE `object_hover_obj_set` and `sub_43C690` use a separate marker for critters. The RS hover pass now omits the additive copy for constant-alpha rasters only. Installed picking and draw-list checks retain Bessie's single black layer at alpha 95, her identity and f2577 on interaction. Ordinary Hervor still gets his additive highlight. This checks the production draws before Vulkan submission.

* **M161 rendering error.** M160 rejected blit 0x100. The first M161 fix admitted it but shared the spell-translucency path, so local lights still colored the figure. CE `object_setup_blit` replaces the normal flags. TIG's constant-alpha blend uses the ambient palette. CE `sub_4DE0B0` uses outdoor tint for critters. The mine produces RGB (0,0,0) at alpha 95, including on the displaced actor. Spell translucency keeps M160 behavior. The regression checks the prepared draw, not native Vulkan output.
* **Pre-existing movement omission.** NPC flags 0x1006, no usable waypoint entries and both standpoints at (120,87). RS allowed the four-tile tether but issued no wander goal. CE `ai_standpoints_process` and `sub_425930` sample around that tether. The heartbeat now hands eligible ONF_WANDERS routes of up to four steps to ordinary NPC movement. The mine replay reaches walking ART while retaining the blit. No change to darkness-seeking AI.
* **Pre-existing radius selection gap.** The instance carries OF_INVULNERABLE. The direct strike and object aim were already ineligible. In `bessiemolotov` the real thrown program 219 landed at (118,83), included her at (118,85) and displaced her to (120,83). CE `magictech_build_aoe_info` and `target_context_build_list` apply the target flags per object. RS now applies the direct eligibility check to each radius candidate. The ghost never enters the hit, knockback or provocation path and S2638 still sets f2577. This does not suppress reactions based on zero damage, alter scripted damage protection or disable ordinary blast targets.

#### Gaylin, Myrth and Expert Heal

**Quest 1160 · Authored state.** In `gaylinnoquestnotfound` D2816.119 had already set Mentioned at minute 9114 on generated Gaylin `65535:5b000000000000000000000000000000`. The work offer needs Unknown. A [fresh contact and original amulet return](QUEST_COVERAGE.md#m161-native-findings) passed. The player confirmed early Myrth absence in vanilla. S2516 keeps the placed elf OFF through story 7 and activates him at 8 or later. No changes to eligibility, map generation, merchant identity or restocking.

**Expert refusal · Pre-existing resource path corrected and accepted natively.** D2816.26 reached ET10 with Apprentice Heal 4 and selected nonexistent `mes/gd_f2m.mes`. At M160 and initial M161 this branch guessed a resource name. CE `dialog_copy_npc_generic_msg` tries the NPC override, then the gender pair under `mes/gd_npc_*.mes`. Arcanum3.dat supplies f2m, f2f, m2m and m2f. The shared generic lookup now handles both identification and expert refusals. Skill below 9 uses group 6200, missing Apprentice uses 6300. Effective IN 9 is the first cap allowing Heal 9. The qualified IN 11, Heal 11 copy reaches the 500g offer. Checks include 499g, paid Expert and rumor 2170, reload, another greeting and a male Doc Roberts refusal. No replacement data.

#### TRADE-004 Merchant restocking and camera visibility

**P2 · Future merchant lifecycle · Explicit RS design decision.** Gaylin’s inventory replenished only with the relevant area out of view. The player considers this consistent with vanilla. [Current RS stock handling](../src/content/world/inventory/stock.rs) can reschedule a visible stock container. In `testrestock` the saved game minute is 12048 and Gaylin’s next event is due at 12868. The save provides a starting point for the next deadline.

**Elapsed game time and the merchant’s authored interval must govern restocking regardless of camera visibility.** Preserve merchant-specific intervals and inventory generation rules. Compare the same deadline with the shop visible and off screen. Protect active barter, including pending selections, and apply each due refresh once across closing trade and reloading. This policy change leaves SAVE-003 accepted.

#### INV-013 Renewable trash containers

**P2 · Open.** In `trashrestock`, trash cans near the Shrouded Hills blacksmith and Ristezze’s shop did not replenish. RS should roll fresh contents once per game day for renewable trash containers. Inspect the placed objects, original prototypes, inventory sources and scheduling before classifying them. Check the day boundary, repeat visits and save/load. Preserve ordinary persistent containers, quest containers, player storage and the spawn-once behavior covered by INV-005. A shared inventory source alone is insufficient to opt a container into daily renewal.

### QUEST-030 Joachim’s note to Virgil

**P2 · Natively accepted in M161.** Written Use now supplies the PC context when S1567 changes attachee. Due callbacks yield to queued dialogue so a second call sees the opening line's writes. Both old slots open entry 1080 and record 1100 and 2146. Reloading a pending interruption, reading twice, finishing D1687 and rereading produced one conversation. The solo pickup control left no pending call.

- **Separate existing test failure during M160 follow-up.** `installed_virgil_arrival_room_and_reading_joachims_note` passed the three speaker-relative Virgil lines and note pickup, then reproduced the recorded S1567.4 error on `use_backpack_item`. The reader assertion remains in place. No Shrouded Hills implementation change.
- Both inn saves at (90228,84211) already have the note (`2:2d3ea5c66c5c964eb49a39e86585da11`, written entry 1080) in Esquire’s pack. InsertItem 1691 set flag 2302. Flag 2301 is clear. In both later shop saves 2301 is set by DLG 1687 line 1. Flag 1100 and rumor 2146 are absent in all four saves.
- Installed Use SCR 1567 in `Arcanum2.dat` stages 1100 and rumor 2146, skips the search if 2301 is set, then assigns the PC as attachee. Row 4 loops over nearby actors (focus 8) to find name 6409 and schedule SCR 1687 after 20 seconds. [Written Use](../src/content/world/inventory/casting/consumable.rs) supplies heartbeat vicinity, while [the loop](../src/content/script.rs) looks for player vicinity after reassignment. An error exits before publishing those writes, scheduling the call or opening the default reader. A later tile event can independently open the conversation. Which event opened it in play remains unverified.
- The [historical installed regression](../src/content/world/npc/tests.rs) reproduced the fault before the change and passed afterwards. The original observation of a later interruption remains compatible with an independent S1688 crossing.

### DLG-012 Virgil’s room-entry reaction

**P2 · Room-entry reaction natively accepted in M161.** M161 reproduced the authored reaction with ordinary follower movement from a fresh Esquire arrival. Installed `modules/Arcanum.dat` sector `88248157569.sec` binds SCR 1688 to five tiles at x = 90233, y = 84207–84211. The stepping actor must match Virgil (name 6409, free of mind control). The PC crossing alone cannot trigger it. With 2303 clear, the tile calls SCR 1687 at statement 6 and sets 2303. There is no corpse inspection requirement.

DLG 1687 line 24 in `Arcanum3.dat` reads `Good god!  What's happened here?  These men...I've never seen them before...` in both text fields. SCR 1687 uses action 23. CE’s `script_float_line` and `dialog_ui_float_line` present a timed white bubble over Virgil with speech 7. The module supplies `sound/speech/01687/v7_m.mp3`. On later crossings with 2301 clear, 2302 clear selects line 25’s note hint and 2302 set selects the line 1 conversation. Both SCRs are in `Arcanum2.dat`.

Both old inn saves already have 2303 set. The [fresh M161 decision](SAVEGAMES.md#m161-shrouded-hills) uses an earlier Esquire bank save with Virgil following and 2301–2303 clear. The installed test checks Virgil's actual crossing, speaker, text and requested recording. Reentry after restoring the state produced line 25.

### UI-027 Learning a schematic closes inventory

**P2 · Open, independent of SAVE-003.** The player confirmed “learning a schematic” refers to the same 16 December `learning schematic` slot. No second slot of that name was found. The older `learn schematic` belongs to J.G. Landje. In Esquire’s save, the serialized `found_schematics` field defaults to an empty list. The restored list is empty and neither recipe is available in Found. The separate degree vector is `[0,0,2,1,3,0,1,0]`. This establishes the saved state independently of the two papers in the pack. The original sequence of clicks is unknown.

| Purchased paper | Instance in Esquire’s pack | Prototype / slot | Recipe and page after use | Manufacturing expertise |
|---|---|---|---|---|
| Fortifier | `2:9e3bb4002b11a049a04cd161de690c75` | 14099 / 90 | 4220 · Found → Chemistry | Chemistry 10 |
| Fuel | `2:e03e8da71d634c4584931d5ff487a34f` | 14100 / 88 | 4230 · Found → Explosives | Chemistry 25 |

- **Learning.** CE’s `written_ui_start_obj` routes a schematic to `tech_learn_schematic`. A new ID is appended once and consumes the paper. An already known ID leaves the duplicate intact. Learning requires neither expertise nor materials. In RS the [headless Classic check](../src/viewer/hud/inventory.rs) reproduced closure after successful quick use of each paper and displayed both titles under Found. The [save replay](../src/content/world/inventory/stock/merchants.rs) checked ownership and recipe lookup before use and after each reload. Each original instance became consumed, both IDs persisted and the restock was unchanged. No learning failure was found.
- **Manufacturing.** Installed UAP `rules/schematic.mes` groups 4220 and 4230 resolve to `mes/schematic_text.mes` keys 564 and 570. CE `schematic_ui.c` and [RS crafting](../src/content/world/inventory/crafting.rs) check each ingredient’s discipline and negated complexity against effective expertise. Wine (prototype 10113) contributes zero. The other component prototypes 10087 and 10108 have discipline 1 and signed complexity −10 and −25 respectively. The product determines the Found page. Materials and effective expertise, including carried Technical Manuals, gate manufacturing. The [manual regression](../src/content/world/inventory/creation.rs) covers the Chemistry bonus on carry and its removal. Reserve follower manufacturing using each follower’s own learned disciplines and expertise for the follower milestone.
- **Requested RS behavior.** Keep inventory open and refresh the grid after successful schematic use, regardless of original panel behavior. Check quick use and drag to Use separately, including the duplicate case. The current [inventory handlers](../src/viewer/hud/inventory.rs) dismiss the panel on success even though [learning](../src/content/world/inventory/casting/consumable.rs) needs no reader. No live UAP comparison or native input check was performed. M156 leaves the UI unchanged.

## Open issues

- **Falcon’s Ache · P1 · Resolved in M127. Native acceptance passed.** The player completed the encounter, continued the main quest through Qintarra and travelled to T’sen-Ang.
  - **Reference campaign.** In the **falcons ache** save, Raethrys and Virgil arrive with Raven’s quest 1019 accepted. William Bench’s SCR 1080 initially opens DLG 1080 at line 1. The winning dialogue is in `Arcanum5.dat`. Greeting 2 requires a first meeting and reaction of at least 30. Response 33 checks for the accepted quest. Both require Intelligence of at least 5. At line 44 the character qualifies for the low-Persuasion answer 46. Answer 45 still requires Persuasion 8. The holy-ground objection at 47 has no Persuasion requirement.
  - **Missing warning state.** Response 176 floats speaker line 180. RS displayed its text but skipped its actions. CE’s `DIALOG_ACTION_FL` visits that speaker line and executes its actions. RS now applies them in the same dialogue transaction. Bench’s local counter 1 becomes 1, global flag 1071 is set, and speaking to him again opens line 185. The dare at 226 enters SCR 1080 at statement 12. Bench shouts, attacks the player and schedules SCR 2351 after two seconds.
  - **Who the curse hits.** CE’s weapon Hit and CriticalHit events run before the victim’s TakingDamage event. The surveyors’ sword and axes use SCR 2350. A hit by a wielder with the surveyor name sets flags 2529 and 2530 and invokes SCR 2351 with the local PC as both participants. This includes a critical fumble that hits the wielder. The named-wielder condition excludes mind-controlled actors. If a surveyor receives damage first, SCR 2349 sets 2529 alone, invokes the same curse and detaches. This event runs before mitigation and has no attacker identity test. Entering combat or an ordinary miss leaves attribution open. Bench’s scheduled call also reads the side selected when it runs.
  - **Effect and completion.** With 2530 set, SCR 2351 casts irresistible, casterless spell 221 on named surveyors in the PC’s vicinity. With it clear, the script selects the PC and active followers. Quench Life (Full) selects living, non-undead, nonmechanical targets, plays target EyeCandy 2212, paralyzes, then clears paralysis and applies remaining-HP damage on the callback. The script requests sound 20050 for living recipients and retries after ten seconds while any remain. Its guard prevents the resulting deaths from reversing sides. SCR 1075 counts the four surveyor deaths in variable 1006 and sets 1070 on the fourth.
  - **Headless campaign replay.** The installed-data replay used an isolated byte copy of the named slot. Passing turns after the dare left Raethrys and Virgil alive. The separate player-first replay killed both and left all four surveyors alive. The campaign was reloaded after the dare, after the curse and after the hand-in. Using a prepared return position by Raven, response 110 reached line 280, completed quest 1019 and awarded 6,400 XP once. After reopening her dialogue the hand-in was gone. Her introduction granted rumor 2053, which the chamber entrance checks. Using the entrance and speaking to the Silver Lady reached her vision of M’in Gorad at line 63. [Campaign regressions](../src/content/world/interaction/tests/falcons_ache.rs)
  - **Follower aggression in native play · Accepted.** On the first attempt Virgil attacked as soon as the surveyors became hostile. His first hit triggered the sacred-ground punishment against the player’s side. The player reports that vanilla Virgil holds back in this situation, likes the more proactive RS behavior, and accepts asking followers to wait for this encounter. Selectable vanilla-style and proactive follower combat behavior is a deferred design consideration. The cause and extent of the difference remain open.
  - **Raven alignment observation closed.** The player confirmed that vanilla Raven is also cooperative with Raethrys at −81 alignment. Her reaction behavior is preserved.
  - **Verification.** Formatting, strict all-feature Clippy, 332 default-feature tests, 377 windowed-feature tests and eight focused installed-data checks passed. The encounter checks observed target EyeCandy 2212 and sound 20050 in both outcomes. Independent code and resource review covered event order, damage re-entry and one-time rewards.
  - **Native replay.** From the repository, run `XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m127-playtest" ./target/release/arcanum-rs play --windowed` and load **falcons ache**. Ask companions to wait. Ask Bench what he is doing, object to the survey on holy ground and insist he does not understand. Speak to him again, insult him and dare him to hit you. Pass turns and report the outcome to Raven. For the other outcome, reload the starting copy and land a hit on a surveyor before the dare.

- **QUEST-014 — Reporting M’in Gorad’s note to Raven · Resolved in M128 · Native acceptance passed.** The player reported the note to Raven and reached the First Temple of the Panarii in Caladon.
  - **Note scripts.** K’an Hua’s note to M’in Gorad is prototype 14086, internal name 5212, written entry 1030. Its placed instance has three separate handlers. InsertItem 3051 sets global flag 2744. Use 1146 advances story states below 15 to 15, completes quest 1016 and grants rumor 2107. Examine 1145 identifies the note, sets 1099 and suppresses the default description. The affected campaign recorded acquisition and reading, but RS displayed the inventory description without dispatching Examine. Hovering over the item now runs its attachment, as in CE’s inventory and message-window examination path.
  - **M’in Gorad’s death.** Dying 1088 clears 2002, sets 1097, botches quest 1025 and calls her Dialog attachment at statement 21 with the killer as triggerer. RS previously rejected that nested call and rolled back the death-script writes. In the affected saves she is physically dead and 1097 is clear. A replay now records both. Existing deaths retain their saved state.
  - **Raven’s conditions.** For the campaign’s ordinary-intelligence greeting (INT ≥5, met Raven, reaction ≥41), DLG 1074 offers 113 or 114 with quest 1020 completed, story ≥15, globals 1098 and 2003 clear, and Raven locals 17, 18 and 22 clear. Local 12 selects the greeting variant. Flag 1097 selects what the player can say about killing M’in Gorad. The initial note replies (558, 565, 582, 642) require 1099. A deferred discussion (116/117) uses local flags 17/18 and requires the same completed quest and clear 1098, 2003 and local 22. Its note replies (717/726) additionally require 2001 clear, 1099 set and local counter 4 equal to 2. RS discarded accesses to that counter. CE’s original x86 shift of the packed counter word addresses the low byte for index 4. Showing Raven the note now reaches 653, sets 1098 and opens the audience with her mother. The Silver Lady sets 1088, accepts quest 1024 and advances the story to 16. Raven then identifies the First Temple of the Panarii in Caladon (rumor 2056).
  - **Save coverage.** **tsenang** is outside the village at (96412,18911), story 14, with Virgil and without the note. **tsenangblacksquare** is in the village at (2015,2004), story 15, note acquired and read, with Virgil. **zanalurin npc** at (2039,2003) also preserves Z’an Alurin and precedes Raven’s deferral. In the later **mingoradnoteraven** slot, examining the note recovers 1099. Raven already has local flag 17 set and `lc4` at zero. Reopening at line 710 cannot recover the missing conversation step at this character’s current Intelligence. [Campaign regressions](../src/content/world/interaction/tests/tsen_ang.rs)

- **QUEST-015 — Gideon Laier, First Blade of the Molochean Hand · Resolved in M128 · Native acceptance passed.** The player accepted the corrected T’sen-Ang progression and continued through Raven to the Caladon temple.
  - **Encounter conditions.** The winning T’sen-Ang placement on map 5040 puts initially hidden NPC 17106 (name 6640) at (2017,2005). Heartbeat 1904 detaches if the greeting flag 2600 is set. Otherwise, when 2744 is set **or** story state exceeds 14, the heartbeat reveals Gideon. At a tile distance of three or less on both axes it invokes standalone SCR 1903 with the local PC and Gideon. RS could not evaluate that distance instruction for these participants. The installed script has no time-of-day, amulet, M’in Gorad death or Raven report requirement. The T’sen-Ang campaign slots after looting qualify. The opening sets 2600. After response 2 the SCR tests whether the player carries item name 2807 to select line 11 or 5.
  - **Departure.** The peaceful “wrong side” reply sequence ends at 136 and sets Gideon’s local flag 2. Its SCR continuation sets his standpoints and orders a run to (2032,2011). Tile scripts 2965 and 2966 send the stepping NPC on to (2033,2028) and (2039,2038). Tile 2967 destroys him. Each tile checks the stepping actor’s name. Run orders persist through a save, and destruction removes the actor through the same path used by timed scripts. The installed-data replay also checks the inactive story-14 approach. [Encounter regression](../src/content/world/interaction/tests/tsen_ang.rs)
  - **Release verification.** Using semantic RPC on Intel HD 520 Vulkan, the copy of **tsenang** was placed beside the living M’in Gorad. Ordinary combat killed her, dispatched Dying 1088 and botched 1025. Transferring her note from the corpse, examining it and using it produced 2744, 1099, quest 1016 and rumor 2107. Raven then offered both the kill response (553) and the note response (565). From **zanalurin npc**, walking to (2015,2004) triggered Gideon. His no-amulet conversation reached the peaceful departure. This campaign used Raven’s alternative 554/558, reached the Silver Lady’s vision and returned to Raven’s line 753 with Virgil and Z’an Alurin still in the party. RPC prepared inter-map arrivals. The Rust replay used the scripted chamber entrance. Separate release processes loaded a mid-departure save and a post-report save. Gideon completed his exit, and Raven’s report stayed completed. Formatting, strict Clippy, both release builds, 332 default and 377 windowed tests, three M128 installed-data cases and eight adjacent installed-data regressions passed.
  - **Native playtest for both issues.** From the repository, run `XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m128-playtest" ./target/release/arcanum-rs play --windowed --load-slot 000000000000000018efade014ee8178000161c200000002`. In **zanalurin npc**, hover over the note in Raethrys’s pack until the description names K’an Hua, then open and close it. Walk to (2015,2004) before leaving the village. Ask Gideon who he is and why the Hand wants you dead, discuss Stennar and Arronax, tell him what the Dark Elves are doing and say he is working for the wrong side. In Qintarra, tell Raven about finding the village. In this older slot choose “I hope you get the chance”, then “I obtained this note” and show it to her. Speak with the Silver Lady behind Raven and return to Raven with her words about Nasrudin.

- **WORLD-010 — Black square in T’sen-Ang · P2 · Needs reproduction.** The player reported a black square in T’sen-Ang. The save-menu capture identifies **tsenangblacksquare** as the intended reproduction slot. The rendering cause remains open.

#### M129 · First Temple of the Panarii, Caladon

**Native player acceptance passed for the tested campaign route.** The player completed the Panarii temple investigation in ordinary gameplay. After Gunther’s lead, the player purchased a ship in Black Root, sailed to the Isle of Thanatos, traversed the island to the land bridge, reached Nasrudin’s hut and started his original dialogue. M130 restored the cinematic in that conversation (QUEST-019).

The four player saves are successive points in Raethrys Telvanni’s story-16 campaign with Virgil and Z’an Alurin. **panariitemplecaladon** starts outside, before Alexander grants access to the scholars. **cantopentomb** starts inside the burial chamber. The outer door is already unlocked, its Use timer is recorded in the save, Alexander and the tomb guards are dead, and Hadrian has yet to meet the player. The save does not identify how the player unlocked the door. **strangeglassdevice** has Hadrian’s assignment, all three case-examination flags and no permission to take the relics. **kanhuaofficedoor** also has both of K’an Hua’s guards dead and no appointment. The milestone uses isolated copies of all four.

- **QUEST-016 · P1 · Resolved in M129.** Container Use was evaluated as a read-only permission check. In `Arcanum2.dat`, SCR 1183 at (87,39) changes the sarcophagus’s own ART number to 13 (action 59, statement 0), sets flag 2016, awards rumor 2003 and changes the nearby named lid’s ART number to 17. The default opening then exposes the skull. Examine 1153 distinguishes the sealed tomb from the skeleton missing its right finger. Examine 1203 on the opened lid records the writing in blood (2096). The separate outer portal runs 2970 and its delayed 1597 callback. Access, door pose, lid appearance and skull ownership have distinct persistence.
- **QUEST-017 · P1 · Resolved in M129.** The clickable objects are three display cases. Their Examine scripts set flags used by Hadrian’s dialogue. The Use path now executes the SCR print, lock and skip-default operations. CE’s `script_print_line` looks for the script’s companion DLG and quietly returns when the line is absent. Only the glass case has installed refusal text. All three remain closed during the investigation.

  | Display case in Hadrian’s office | Examine / Use SCR | After Hadrian gives permission |
  |---|---|---|
  | Strange Glass Device (89,86) | 1137 / 1232, sets 2018 on examination | Insert 2993 sets 2733. The held glass key has Use 3047. |
  | Finger of Mannox (85,86) | 1136 / 2991, sets 2017 | Insert 2994 sets 2734. The held finger has equipment callbacks. |
  | Eye of Kraka-tur (87,86) | 1138 / 2990, sets 2019 | Insert 2992 sets 2732. |

  These SCRs come from `Arcanum2.dat`. The glass case’s winning DLG is in `Arcanum5.dat`. In the separate Mannox-journal branch (2020), Hadrian’s DLG 1090 line 251 grants permission (2097). Taking a relic updates its own case to ART number 12 and prevents a second collection. All three cases use Transfer 2995 to refuse a deposit. The placed rewards have no backpack Examine attachment.

- **QUEST-018 · P1 · Resolved in M129.** The winning office door Use is SCR 1177 in `Arcanum5.dat`. Action 18 at statement 5 needed the door’s actual nearby actors. It looks for a dark-elf guard named 6555, checks death and conversation state, and calls the guard’s SCR 1176. With a live guard, three attempts warn, and the fourth provokes an attack and detaches the script. A matching dead guard allows opening immediately. Flags 2038 or 2090 bypass the guard check. In the invitation branch the guard grants 2090 through DLG 1176 when quest 1026 is accepted. The scholars’ office doors have a separate permission (2087) from Alexander.
- **NPC-012 · Entrance hostility corrected.** CE’s `ai_check_kos` calls the observer’s Will KOS script with the potential target as triggerer. Alexander has the KOS flag, but SCR 2989 vetoes the default attack against everyone except K’an Hua (internal name 6433). Skipping this gate made Alexander attack the player and drew in allies. On the exterior campaign copy his original story heartbeat enables him, he remains peaceful in sight of the player and he grants access through dialogue. M129 preserves the deaths already recorded in the three later slots.
  - The winning `Arcanum.PATCH1` mobiles explicitly clear the dialogue and Will KOS slots on all three human guards. The base module's Bates estate script 1157 is shadowed. Those guards and Alexander have origin 46. The two dark-elf office guards have origin 16 and apply the campaign's Enemy of T’sen-Ang reputation (1046), a −100 reaction modifier. The entrance replay kept Raethrys’s campaign history, including the earlier guard killing. Alexander’s target check and the office guards’ reputation modifier explain the different responses.
- **Onward lead.** From the campaign that already reached the burial chamber, Raethrys told Hadrian the full story, accepted quest 1049, discussed the three exhibits, examined the opened tomb and lid, and brought him the skull. DLG 1090 accepted the item, completed 1049 and recorded the human remains and Mannox evidence (2033 and 2034). Gunther’s DLG 1091 line 193 named the **Isle of Thanatos**. Story 17, flag 2037 and rumor 2073 persisted. The ship captain’s installed DLG 1749 recognizes that story/flag combination and refers the player to Black Root. The replay ends at Gunther. The later relic reward and K’an Hua appointment use separate controls. [Installed-data regressions](../src/content/world/interaction/tests/temple.rs)
- **Tomb access in this campaign.** The player’s burial-chamber save already has an unlocked outer entrance. The replay uses that entrance again after Hadrian assigns the investigation. With a living guard, DLG/SCR 2969 separately checks for pilgrim’s robes on the player and accompanying followers before admitting pilgrims. The supplied party has no such robes. The replay does not establish a fresh pilgrimage or the separate secret-door password route.
- **Save and regression evidence.** The installed campaign regressions reopen the same tomb, reload its outer door with a callback pending, check Hadrian’s known name in dialogue and examination, and reload all three emptied relic cases. After the skull hand-in, all 1,140 original item records and both original followers match the reference save. The skull belongs to Hadrian and the character’s only changes are the authored 6,000 XP and 15 alignment points. Formatting, strict all-feature Clippy, 332 default-feature tests, 377 windowed-feature tests and 19 focused installed-data checks passed. The dense-sector metadata limit passed at its existing budget. Both Linux release configurations built. Independent review checked the winning mobile overrides, case attachments, guard responses and timer persistence.
- **Release RPC on Intel HD 520 Vulkan.** A fresh process loaded **M129 Tomb evidence** with the skull in the player’s inventory, the sarcophagus empty and quest 1049 accepted. Using prepared positions and ordinary dialogue replies, Hadrian received the skull under his revealed name and Gunther reached line 193. A second process loaded **M129 Thanatos lead** and confirmed the same followers, skull owner, completed quest, story 17 and rumor 2073. Talking to Hadrian again returned without another hand-in. A third process loaded **M129 Tomb entrance open**. The door at (54,93) was open before the saved 1597 callback and closed after it ran. All four original slot copies remained byte-identical to their sources.
- **Native replay.** From the repository, run `XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m129-playtest" ./target/release/arcanum-rs play --windowed --load-slot 000000000000000018efcc106bf21b190001b56a00000002`. Use Load Game to switch among the isolated slots.

  | Slot label | Manual check |
  |---|---|
  | **panariitemplecaladon** | Enter and speak to Alexander. He can grant access to the scholars. Approaching the dark-elf office guards still risks combat. |
  | **cantopentomb** | Open the sarcophagus, hover over the skeleton and lid, and take the skull. The outer door is already unlocked in this save. |
  | **M129 Hadrian asked for evidence** / **M129 Tomb entrance open** | The first checkpoint has the assignment and all three case examinations. The second catches the unlocked outer door open with its close timer pending. |
  | **strangeglassdevice** / **M129 Control - relic reward** | Examine and click each case. The first slot has no collection permission. The separate control starts after Hadrian granted his post-journal reward. Take the relics and try the empty cases again. |
  | **kanhuaofficedoor** / **M129 Control - guarded office** / **M129 Control - invited office** | The dead guards allow opening in the campaign. In the first live control, try the closed door four times to hear the warnings and provoke combat. The invited control can open it immediately. |
  | **M129 Tomb evidence** / **M129 Thanatos lead** | Give Hadrian the skull, discuss the missing finger and ask Gunther where Nasrudin went. The second checkpoint has the lead. Reopen after saving and check that the HUD still names Hadrian. |

  The player confirmed the campaign route as a whole. Separate controls cover the journal reward and the live office-guard branches in Rust. Exact HUD label placement and reveal timing against vanilla remain unverified.

#### Findings after the temple

- **QUEST-019 — Nasrudin’s cinematic · P1 · Resolved in M130, native acceptance passed.** The player saw the original cinematic during Nasrudin’s conversation and continued the dialogue afterwards. They progressed through his assignment, defeated the Bogaroth and travelled to the exterior entrance of Tulla.
  - **Cause and repair.** The isolated **nasrudin** campaign reproduced `unresolved script action 103 at statement 0 at statement 20`. The winning `dlg/01108nasrudin.dlg` and attached `scr/01108nasrudin.scr` both come from `Arcanum5.dat`. DLG 84 goes to 1505. “More” 1506 goes to 1507. “More” 1508 grants rumor 2117 and follows destination −20. Attached SCR statement 20 calls `scr/01109nasrudinmovie.scr` from `Arcanum2.dat` at statement 0 with the player and the same placed NPC. The missing action there was `SAT_FADE(0, 0, 4, 0)`. Statement 1 then calls 1108 at statement 22, whose `SAT_DIALOG(90)` continues Nasrudin’s account. The installed loose module movie table binds ID 4 to `movies/02112.bik`, 2,100 frames at 15 fps, 800×400, with two 44.1 kHz stereo tracks. Nasrudin uses the default track. The viewer streams it into the active window and retains the campaign and dialogue participants. [SCR coverage](SCR_COVERAGE.md#m130-scripted-fades-and-movies)
  - **Reference campaign.** Line 59 grants rumor 2111 about Arronax’s parentage. Line 90 sets flag 2063 and completes quest 1024, *Find Nasrudin*. This character qualifies for response 95 (`na -800`). Responses 500, 505 and 510 lead to the offer. Response 515 accepts quest 1053, to kill the Bogaroth and earn Nasrudin’s help. Line 524 marks area 52, **The Lair of the Bogaroth**. Response 525 ends the conversation. Story state stays at 17. On return Nasrudin asks about the beast at line 540. The Vendigroth-device assignment requires a different branch or the later Bogaroth hand-in.
  - **Persistence.** The installed campaign regression loaded a pre-cinematic save, verified that the 12,600 XP reward was applied once at line 90, then saved with quest 1053 accepted. A fresh process restored the marker, both followers and all 1,257 restored item records. Reopening and leaving Nasrudin’s conversation preserved XP, inventory, quests and rumors.
  - **Automated verification.** The Classic response path reached the onward objective using both the completed movie and the Escape handler. All eight installed movies decoded to the end with audio. The alternate narration, introductory and menu destinations, player-death presentation and save-preservation checks passed. The offscreen Vulkan overlay test passed on the Intel HD 520. Formatting, strict Clippy and the portable suites passed (332 default and 379 windowed). Independent review covered campaign suspension, audio restoration and dismissal input.
  - **Reproduction.** From the repository run `XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m130-playtest" ./target/release/arcanum-rs play --windowed --load-slot 000000000000000018efdf5caf73b43b00021bce00000001`. Ask about the grave and Arronax, then select “More” twice. Nasrudin’s first line after playback begins “When I regained consciousness”.
- **QUEST-020 — Tulla entrance gateway · P1 · Resolved in M131, native acceptance passed.** The player walked through the intended entrance, explored Tulla’s interior and reached Simeon Tor’s chamber. In the pre-fix Vulkan release the copied **tulla** campaign reached DLG 2348 line 33 and set global flag 2527. Walking onto (28450,31171) then reported `unresolved script condition 18 at statement 11` in SCR 2341. The engine found the tile, but its follower check required a dialogue speaker. The movement event also lacked EyeCandy dispatch for party and scenery targets. Both entrance and exit now run their original delayed teleport. [Admission and native test](ORIGINAL_TRANSITIONS.md#tulla-admission)
  - **Reference campaign.** Raethrys Telvanni starts at (28455,31171), story state 18, effective alignment −367 and magickal aptitude +100. Nasrudin’s DLG 1108 completed quest 1053 at line 541 and accepted quest 1051 at line 362. K’an Hua’s device quest 1027 is unknown. Virgil (6409) and Z’an Alurin (6613) are present and following. The gatekeeper is alive, with no saved meeting, dialogue-local override or replacement. Flags 2527, 2395 and 2635 are clear and reputation 1045 is absent.
  - **Hostility after bypass.** On a separate pre-fix replay, enabling TCL, walking to the inner arrival, restoring collision and walking to (28434,31162) started combat with faction-25 guardians. The nearby guardian at (28435,31161) has the original kill-on-sight flag and the spell flag `OSF_STONED`. RS recruited petrified NPCs during its autonomous combat scan. CE skips their AI update. M131 respects petrification during combat acquisition. Guard death separately awards reputation 1045, *Enemy of Tulla*, which reduces reaction by 100 for origin 11. The admission flag has no resident-hostility reader in the installed campaign.
  - **Verification.** On the Intel HD 520 Vulkan release, ordinary walk commands over RPC stopped safely one tile short of the exterior strip, then crossed it with Virgil and Z’an Alurin. The party passed the same guardians peacefully, talked to a city student, exited and re-entered without another conversation. Jorian’s DLG 1835 opened at line 1 from a prepared position in the tower. The full route to his room and the appearance of the pillar effects await player verification. Three installed Tulla regressions covered both permission routes, refusal, Albert, effect targets, pending and completed transition saves, and preservation of campaign, equipment, vitals and all 1,257 item records. Six related installed travel regressions passed.
- **Tulla guardian awakening · P2 · Deferred.** Killing a citizen with Dying SCR 2728 sets flag 2635. On their next heartbeat, guardians take SCR 2729 statement 2, action 61, a casterless *Disperse Magick* (41) on the attachee, before the attack and detach instructions. M133 added casterless dispatch for action 61. CE's dispel also clears an authored `OSF_STONED` bit on a critter. The guardian’s dispel and subsequent awakening remain unverified in RS. The gatekeeper has a different death script and leaves 2635 clear. This finding comes from the installed SCR and CE, outside the peaceful campaign replay.

#### Findings inside Tulla

- **QUEST-021 — Tulla pressure plates · P1 · Resolved in M132, native acceptance passed.** The player activated the plates in ordinary gameplay, entered the intended passages, obtained Pelojian’s Amulet and reached Pelojian’s Pool. During M131 the player had reached Jorian, examined the mural, returned to Jorian and spoken with Simeon Tor.
  - **Baseline.** On the Intel HD 520 Vulkan release, walking from the copied **firedoesnotactivate** slot onto (28389,31142) reached Fire SCR 2217 and faulted at row 14, action 18. The first three steps and their lit artwork had been saved. The missing portal loop discarded Fire's staged ART change and prevented the door operation. NPC controller 2231 separately faulted at row 3 when asked to reset a rune.
  - All sixteen original tile scripts now use the shared world transaction for their scenery, door state and authored sound. Three circuits open a leaf directly. Phantasm switches it off. A completed circuit keeps its GV at 3. Older saves can have outstanding reset requests that extinguish previously lit artwork when the controller resumes. The supplied save can continue directly with Fire. [Plate and door records, sequence rules and original effects](ORIGINAL_TRANSITIONS.md#tulla-pressure-plates)
  - **Installed replay.** All four sequences opened the intended passage while preserving the other doors. The player walked in, collected the original amulet and read all four cantos. All five item identities, four passages and two followers survived reload and the tower round trip. A second campaign slot covered interruptions, repeated entries, interleaved counters, controller resets and a follower stepping onto Earth. Lockpicks and Unlocking Cantrip changed the lock state on the Fire door, whose Use script still refused ordinary opening.
  - **Vulkan and vanilla comparison.** On Intel HD 520, the corrected release showed Fire change from a dark carving to red as the leaf opened, and Phantasm change from dark to purple as the leaf disappeared. Both matched the player's before/after vanilla captures, and both sent SFX 8065 to the audio output. The PC entered Fire's room and picked up both placed items through RPC. A fresh process loaded the collected fixture with all five item identities owned by the PC, both followers, and the four correct portal states.
- **QUEST-022 — Pelojian’s Pool ritual · P1 · Resolved in M133, native acceptance passed.** The player equipped Pelojian’s Amulet, walked the five plates, saw Pelojian appear and learned the location of the Vendigroth Ruins from him. The ritual and its presentation matched the player’s recollection of vanilla.
  - **Cause and installed replay.** The unmodified release reached SCR 2226 on Star but rejected condition 21 at statement 5 despite the PC wearing the original amulet. The tile invocation lacked equipment for local-PC focus 21. All five scripts now read that equipment. The placed controller casts and stops its spell on the original body and calls his dialogue through the shared script, spell and speech systems. The M132 campaign copy completed the ritual during the afternoon. Quest 1139 awarded 9,900 XP and asking for the location revealed area 22. [Equipment, times, reset behavior and dialogue](ORIGINAL_TRANSITIONS.md#pelojians-pool)
- **INV-009 — Pelojian’s Amulet displays as “armor” · P2 · Resolved in M133.** The placed item retained its identity and original unknown-description ID. Its winning archive table omitted row 30864. The inventory now uses the existing guarded archive fallback and displays the installed “Pelojian's Amulet”.
- **WORLD-012 — Water rune extinguishes after stepping on Conveyance · P3 · Needs reproduction.** After completing the elemental circuit, the player stepped on Conveyance and saw the previously lit Water rune go dark. The elemental door stayed open and accessible. The only observed effect was visual. Compare this sequence in vanilla and inspect pending rune-reset flags and controller execution across the two circuits before changing reset behaviour.
- **WORLD-013 — Horizontal humanoid visible when hovering over Pelojian’s Pool · P2 · Draw order corrected in M133.** The flat critter under the fountain is Pelojian's authored dead dwarf. Painting its additive hover tint over the fountain exposed the death frame. The tint now stays with the body in the flat draw layer, and the foreground apparition effects render above the fountain. The player accepted the pool and apparition presentation during the native ritual. [Original records and ART](ORIGINAL_TRANSITIONS.md#pelojians-pool)
- **MAG-005 — Tulla mastery training dialogue · P2 · Open, needs investigation.** None of the master mages the player tested offered mastery training. The observation spans multiple colleges. Compare the character’s known spells in each college, Willpower and other attributes, magickal aptitude, existing mastery and campaign state with the original DLG conditions and attached SCR operations. Eligibility, medallion distribution, access to mastery trials, and the granting and persistence of mastery remain unverified. This affects optional character progression.
- **WORLD-011 — Simeon Tor’s destination portals · P3 · Open, compatibility investigation.** The portal artwork renders. Clicking it in Arcanum-RS reaches the interpreter and reports `Arcanum5.dat (mount 7, zlib): unsupported SCR action SAT_GET_STAT (opcode 33) at statement 0`. Opcode 33 already has partial support. Inspect the installed scripts for the requested statistic, actor context, access conditions and subsequent operations.
  - **Vanilla comparison.** The player also tried the portals in vanilla and observed no travel. The cause remains unknown. Check prerequisites, intentional restrictions and campaign state before concluding there is a vanilla defect or choosing compatibility behavior. These portals provide optional travel.

#### Findings in the Void

- **QUEST-023 — Void portals block onward travel · P1 · Resolved in M134, native acceptance passed.** The player explored the Void through ordinary gameplay and reached Arronax's prison and Kerghan's fortress approach. Additional portals beyond the acceptance route also worked wherever the player tested them.
  - **Cause.** Both legitimate campaign saves reproduced the fault on the unmodified windowed release. Walking onto the banishment island platform ran tile SCR 2552. Statement 3 could not play EyeCandy 27 on the stepping PC, so the script transaction discarded its teleport. Resolving the triggerer through action 120 restores the authored ring check, effect, sound and destination. [Void platform routes and interior passages](ORIGINAL_TRANSITIONS.md#the-void)
  - **Reference saves.** The player supplied **thevoid** (slot `000000000000000018effd1ec2362c5c0003131c00000002`) and **voidportalsnotworking** (slot `000000000000000018effd26f04568a30003131c00000003`). Byte-identical copies of both M133 playtest saves are in `$HOME/.local/share/arcanum-rs/regression-fixtures/m134-playtest/arcanum-rs/saves/`.
  - **Prison island landing.** The first successful crossing placed Raethrys and Virgil at (947,1100). Virgil then took the landing's only walkable exit at (947,1101), trapping the PC. Follower spacing now checks that the PC can still step off before a companion occupies an adjacent tile.
  - **Campaign verification.** On Intel HD 520 Vulkan, the party walked onto the first platform, fought through the prison approach, used the stairs, received permission from the Dark Champion and spoke with Arronax. The circle behind him led to Kerghan's island. The party reached both fortress guards with permission flag 2718 clear. Across that journey all 1,272 saved item records, including the carried Vendigroth Device, matched the departure save. Quests, global flags and reputations matched. Greeting Arronax legitimately advanced story state from 20 to 21 through DLG 1116 line 1 (`ss21`). Virgil remained with Raethrys and Z'an remained waiting in Vendigroth. [Isolated checkpoints and route](ORIGINAL_TRANSITIONS.md#native-void-playtest)

#### Other campaign playtest findings

- **INV-008 · P3 · Open · Transferring the quest book to Virgil.** In **thanatos**, transferring *How Nasrudin Defeated the Nefarious Arronax* from the player’s inventory to Virgil reports `unresolved script action 50 at statement 0`. The player could retrieve the book from the grave in Caladon, carry it and drop it on the ground. Trace the installed item script and compare the attempted transfer in vanilla to determine whether it permits transfer, refuses it, or applies another authored effect.
- **NPC-013 · P3 · Needs reproduction · Missing ogre guards at the Black Root ship merchant.** The player saw the ship merchant and bought a ship successfully. Both expected ogre guards were absent. Their placement, possible generators, first heartbeat, schedules, visibility and quest conditions are candidates for comparison with the original. The cause and expected presence in this campaign state remain unverified.

- **Tarant Ship Captain · P1 · Resolved in M123 headless replay.** Map 5000 places prototype 17100 at (62182,65719) in sector 68853695435. The module mobile `g_908f402e_5dc3_11d4_8f1d_00a0cc6511c6.mob` is a hidden, invulnerable generator. RS loaded the source and never made its Ship Captain. CE's `ai_timeevent_process` and `monstergen_process` create a distinct, visible NPC at the source tile. Group 21 allows one living copy and four total, day or night. The source must be off-screen with the player within 30 tiles. An on-screen check starts the same weekly retry interval. Both fresh state and the M122 “no ship captain” slot reproduced the distinction. The working copy keeps its own identity, inventory and SCR 1749 Dialog attachment. The script counts the party and derives the captain's local port flag from his authored counter. At story state 5 the Tarant branch offers Ashbury. Response 522 reaches line 524 and marks area 8. The marker survives travel and reload.

- **DLG-010 — Edward Teach and Isle of Despair passage · P1 · Island arrival confirmed in native play.** The post-pillar Bates-dead campaign reproduced the line-1 numbered greeting rejection in `dlg/01061edward_teach.dlg` from `ArcanumXRaces.dat`. CE's `sub_419260` selects the greeting from the primary column before applying the speaker text for the player's gender. With flag 1009 set, flag 1008 clear and quest 1015 mentioned, responses 67 and 562 lead to the 500-gold offer. Response 222 pays. Teach accepts an explicit deferral and later departs without charging again. The living-Bates referral offers free passage. SCR 1061 advances the party 240,000 game seconds and places it at (20691,56027) on map 5000. Its subsequent timer runs SCR 2375 and moves Teach to (20680,56024). Virgil, equipment, inventories, vitals, the pillar note and story state survived the island reload. The player reached the island in the first M123 native build after clicking Teach again. The current ship transition changes scenes directly. CE also fades the screen.

  **Follow-up on actions queued by dialogue.** Teach's final reply (201, or 232 after paid deferral) queued the scene transition. Virgil's barter reply (386 in `dlg/01324virgil.dlg`) queued his follower inventory. Both closed the conversation and requested a redraw. The viewer consumed both requests only when a player movement update was due. A stationary player could wait through ordinary clock updates until another world click scheduled movement. CE's `dialog_ui_process_option` dispatches the selected continuation or inventory operation from the reply. The corrected viewer consumes both requests at the end of the event batch. Installed-data regressions dispatched the Classic dialogue choices with the player stationary. The next update opened Virgil's inventory or started Teach's voyage exactly once. Response 198 kept the party in Ashbury, and the later departure honored the original payment. The player confirmed in native play that Virgil opened his inventory and Teach sailed with the party on the final reply, without another click.

- **Isle of Despair pit fights · Resolved in M124 · Native acceptance passed.** The player accepted the pit-fight implementation after native playtesting. In the isolated **pit fight** save, the player is at (20695,55949) on map 5000 with Virgil, at story state 6. At about 03:00 Gorrin is at (20691,55938), one tile from his night standpoint. During the day he walks to the pit entrance at (20698,55946). The original placement is `g_d1b1c5dd_0a7f_11d4_8f1d_00e02920220c.mob`, prototype 27330, with dialogue 1243 and ordinary NPC flags 0x42. His schedule accounts for the empty daytime post. The save already has Ogdin’s permission (flag 1060).
  - **Scheduling and combat.** Gorrin’s SCR checks nearby followers, including whether each is waiting. The missing waiting check on the current loop object and the unsupported PC teleport blocked the conversation. His original response now sends the player to (94,95) on map 5010. Opponent heartbeats activate the authored fighters. The death scripts advance variable 1009 and schedule SCR 1254, which returns the player to (20696,55947) and enables the next opponent. The fifth bout requires all three halflings. The first four returns have a five-second delay and the last has a ten-second delay in ordinary elapsed game play.
  - **Admission and championship.** Defeating Borag qualifies the player to ask Ogdin for admission. DLG 1069 checks flag 1038 for killing Borag or 1059 for accepting his surrender. Ogdin transfers key 29 and sets 1036. The same key opens the outer and inner doors to Thorvald’s DLG 1066. After five wins, asking Gorrin who is next reaches DLG 1243 line 119 and awards reputation 1042, **Champion of the Pit on the Isle of Despair.**
  - **Installed-data verification.** The reference campaign passed both Borag outcomes and completed the five bouts with ordinary attacks. A conscious Borag can yield under AI packet 18. His surrender dialogue runs SCR 2932, which dispatches his Destroy attachment and retires his pending calls. Reloads during combat, before the timed return, between bouts and after the championship preserved progression, inventory, equipment and Virgil’s waiting order. The Classic Reputations panel displayed one dated entry from the earned save. [Campaign regression](../src/content/world/interaction/tests/pit.rs) · [Classic Logbook regression](../src/viewer/interaction_tests.rs)
  - **Windowed release, semantic RPC.** On Intel HD 520 Vulkan, Gorrin initially refused the player with Virgil following. Virgil’s own dialogue put him on Wait. The release completed all five bouts, returned outside each time, admitted the player through Ogdin after Borag, and recorded one dated 1042 award after the three halflings. With collision enabled, a walk to (20702,55926) reached Thorvald Two Stones and opened DLG 1066 line 1.

- **QUEST-009 — Dwarven Spectacles and the Wheel Clan entrance · Resolved in M125, native acceptance passed.** The player revealed the entrance with the spectacles and entered the Wheel Clan. In the **wheel clan entrance** save the spectacles (prototype 8227) already occupy the helmet slot. Tile SCR 1202 stopped at its first worn-item check. It now reads the stepping actor's equipped item names, assigns that actor as the center of the scenery search, and can change the matching object's ART through the persistent scenery record.
  - Walk across one of the four trigger tiles (x 61042–61043, y 42558–42559) wearing item name 2806. SCR 1202 finds scenery name 1612 at (61039,42557), sets flag 2095 and switches its art to `ancientcaveentrance.art`. Equipping in place takes effect on the next trigger-tile entry. Removing the glasses after discovery leaves the entrance exposed. Examine SCR 1200 and Use SCR 1201 check only 2095. Use takes the party to map 5006 at (696,96).
  - Installed-data verification from the copied save covers already-equipped arrival, an unsuccessful approach with the glasses in the pack, equipping on site, removal after discovery, reload, and entry with Virgil. The transition preserves item identities and owners, equipment, balances, character, quests and reputations. Using the stairs at (699,96) returns the party to the exterior, where they can use the revealed entrance again with the spectacles in the pack. [Entrance regression](../src/content/world/interaction/tests/wheel.rs)
- **QUEST-010 — Kerghan on the Wheel Clan approach · Resolved in M125, native acceptance passed.** The player encountered Kerghan and completed the scene in manual play. Thorvald's dialogue (1066) or journal (2646) arms flag 2701. In the installed `Arcanum.PATCH1` encounter table, chart 30001 covers 128 tiles around (61050,42562). A scheduled roll there selects table 55, whose entry 55500 can place one apparition (basic prototype 27366). Three daytime plains entries can also select him. CE's `wmap_rnd.c` checks on a 300–700 game-minute schedule. A short crossing can reach the destination between checks.
  - The exterior also has an initially hidden apparition at (61051,42556). Its additive blit flag caused the critter loader to reject its appearance, so the actor's heartbeat never ran. Following CE's `object.c`, placed and generated actors can now use additive rendering. SCR 3050 reveals the placed actor and invokes his dialogue when story state exceeds six and 2701 is set. With those prerequisites met, a prior greeting (2648) or the player in combat detaches the heartbeat. The generated actor uses SCR 2743, which also checks 2648.
  - Kerghan calls himself Arronax in DLG 1864. The greeting sets 2648, the first reply clears 2701, and SCR 1864 chooses its threat according to nearby followers. RS now supports the script's follower fatigue reads, irresistible fatigue damage and targeted effects. The final warning can resolve a generated speaker's identity as well as a placed speaker's. The player and accompanying followers recover normally, and timed SCR 2744 destroys the apparition. The scene adds no notebook entry, leaves story and quest stages intact, and does not read or write entrance flag 2095.
  - Installed-data verification uses the **pre wheel clan journey** save. From the Ashbury docks, (32257,62593) is a reachable departure point. A waypoint at 940 W, 710 S leads to the Wheel Clan. Tests cover a roadside interruption, the exterior fallback, Virgil's and the solo dialogue branches, and a disk reload between the farewell and disappearance. The removal fires at 96 game seconds, travel becomes available after fatigue recovery, and reaching the Wheel Clan after the roadside scene does not repeat the greeting. [Approach, dialogue and reload regressions](../src/content/world/interaction/tests/wheel.rs)
  - **Spell presentation · Minor · Open.** During native play the player and companions kept their standing animations when Kerghan cast his scripted spell. They should visibly enter an exhausted or lying-down pose. The cause of the pose discrepancy is unverified.
- **QUEST-011 — Cynthia Boggs quest · Very low priority · Deferred.** The player could not complete the quest. The dialogue reported `unresolved script action 81 at statement 12`. Pressing Escape exited the blocked conversation, after which Cynthia wandered away.

- **QUEST-012 — Gaylin and the Amulet of N’Tala · Resolved in the saved campaign.** In **gaylin in srhouded hills missing**, the PC is two tiles from Gaylin’s hidden generator at 08:59. It has no living child and its next hourly check is pending. The winning module `Arcanum.dat` placement `g_e15f5beb_54bf_4531_82da_84da2bc623fc.mob` uses prototype 17139, name 6623 and SCR/DLG 2816. Its day and night standpoints are both (90215,84107). Group 14 can generate one living Gaylin, day or night, while the origin is off screen. CE checks generator heartbeats within 30 tiles of the PC. The vanilla captures show Gaylin behind the counter at 07:03. From the copied save, advancing two hours with the counter out of view allowed the ordinary heartbeat to generate her.
  - **Generated equipment and reload.** Gaylin’s source inventory assigns two weapons to the same worn location. RS formerly cloned both as equipped and subsequently rejected the saved game. CE’s `item_wield_get` selects the first matching item in inventory-list order. RS now clones distinct items, equips the first compatible match and fits the other into the child’s inventory.
  - **Hand-in.** Ask Gaylin for work and accept her request, then speak again. DLG 2816 recognizes item name 2864, transfers that instance to Gaylin, pays 1,000 coins and completes quest 1160. The copied PC gained 1,700 XP. At story state 8, ask about Qintarra before leaving. The dialogue advances the story to 9 and marks Qintarra (6) and Hardin’s Pass (17). After reload and an area change the same Gaylin owns the amulet and the hand-in is absent from her greeting.
  - **Amulet label.** In **no note**, Myrth carries instance `2:564679491df971428ef88a697f9ea583`, the same ID later held by the PC. Prototype 8181 is a medallion in the armor category. Both descriptions point to 30967. The winning `Arcanum.PATCH6` version of `mes/gamedesc.mes` omits that row. The inventory fallback introduced in M133 finds “Amulet of N'Tala” in PATCH1, also present in the base module. M161 corrected the historical test's stale “armor” expectation. Dialogue uses authored name 2864 independently.
- **QUEST-013 — Tarant museum and the Stillwater Giant pelt.** Both residents exist in **cant loot pelt** at 08:42. Parnell (module `Arcanum.dat`, prototype 17096, SCR/DLG 1079) is saved at (62029,65648). Gar (module `Arcanum.PATCH1`, prototype 17320, SCR/DLG 1605) is at (62031,65649). Their daytime posts are (62020,65649) and (62025,65646), and their night standpoints are (62033,65647) and (62031,65650). Vanilla shows Parnell beside the glass display and the “Orc City Dweller” inside the roped exhibit at 07:51. RS omitted the first-heartbeat schedule adjustment in CE’s `ai_timeevent_process`. The independent actors now take their authored posts when the sector becomes active. In the copied save, ordinary talk opens Parnell’s greeting and Gar introduces himself.
  - **Purchase.** Parnell’s greeting includes a floating-line branch (`4 fl 30`) and his prices test Haggle (`ha`). Both previously blocked original choices. With Myrth’s commission accepted, DLG 1079 offers the pelt for 2,000 coins at the copied PC’s skill level. Accepting pays once, sets flag 1093, awards 2,000 XP and hands over the display key (name 4406). The pelt remains in the case until the player takes it. Higher Haggle has authored prices of 1,750, 1,500 and 1,250.
  - **Taking the pelt.** The sole instance is `2:3a6c739df40bd4118f1d00e02920220c`, prototype 15085, item name 5612. The failing callback was its InsertItem attachment, `scr/01191stillwatergiantinsert.scr` in `Arcanum2.dat`. CE’s action 18 loops over nearby containers, with the item as attachee and its recipient as triggerer. The script selects the case named 1208, changes its ART number to 73 and sets flag 2102. If unpaid, it sets theft flag 1092 and awards 2,000 XP. Both paths detach the callback. RS stages the ART, script writes and XP with the ownership transaction. The emptied case and its appearance survive reload.
  - **Myrth.** DLG 1076 distinguishes the player’s *answer* about the pelt. Admitting the theft at line 206 leads to 223. He reveals Qintarra and Hardin’s Pass and lets the player keep it. With sufficient reaction and Persuasion 8, claiming to have skinned the giant leads to line 211, where he takes the actual pelt. Asking about Qintarra at 214 then reveals both locations. Both branches complete quests 1043 and 1018 and advance the story to 9. [Installed campaign regressions](../src/content/world/interaction/tests/qintarra.rs)
  - **Disk verification.** A fresh process loaded all three endings and checked the purse, equipment, follower identities, quest state, item owner and both destinations against the original campaigns. Every previously saved item ID survived. The museum tests also rejected an unaffordable purchase and an invalid inventory placement without charging money, moving the pelt or granting its reward.
  - **Native acceptance passed.** On 9 December 2026 the player confirmed the M126 windowed playtests passed. To replay either route, launch `XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m126-playtest" ./target/release/arcanum-rs play --windowed` from the repository. Open **Load Game** and choose a slot prefixed `M126 -`.
    - **Gaylin hand-in** — Tell her you located the amulet and ask about Qintarra.
    - **Museum purchase** or **Museum theft** — Buy the pelt from Parnell and collect it with his display key, or take it before paying. Speak to the green exhibit to meet Gar.
    - **Myrth - purchased pelt** or **Myrth - stolen pelt** — Offer him the pelt. On the purchase branch, maintain that you skinned the giant and ask about Qintarra. That isolated character spent spare points on Charisma and Persuasion. On the theft branch, admit where it came from.
    - After a hand-in, open the world map, save in a new slot, restart and check both destinations. **Gaylin - Qintarra revealed** is ready for continuing the Myrth-dead campaign.
- **Stillwater campaign timer · P2 · Open.** The saved last-call diagnostic in **cant loot pelt** and **no note** records standalone SCR 1500, owner `2:44cc0bcca5040444954ca140afbefdd4`, due at game second 7288353. It reports `unresolved script condition 22 at statement 0`. The museum inventory callback is a separate attachment. The gameplay consequence of the timer failure is unverified.

- **NPC activation and daily schedules (P2 · Open).** Some NPCs stood still until the player approached, then abruptly began wandering. Recheck the same actor from a distance and on approach at the same game time. Compare its activation radius, elapsed time while inactive and authored standpoints or daily schedule with CE. The cause of the abrupt start is unconfirmed.
  - **Merchant shift movement corrected in M114.** Standpoint and waypoint movement previously skipped the door-capable planner. Turning lighting off could also freeze the hour used by AI and locks. CE selects the new standpoint at 06:00 and 21:00, with a 1-in-1,000 departure roll per ordinary AI check during those hours. At 07:00 and 22:00 that restriction lifts. The player identifies 22:00 as the vanilla Tarant handover and supplied a nighttime capture at 22:38:55. Both merchants use AI packet 0, carry key 27 and have separate day/night standpoints. Their placed records have no waypoint array or door-control script. Installed regressions exercise both shifts in Tarant, Shrouded Hills and Dernholm. Bed use, off-sector schedule catch-up and more distant NPC activation remain open.
- **Shop door closing and NPC key access (M114 · Resolved).** The player confirmed native acceptance of the Tarant Magick Shoppe handover and door checks on 4 December 2026. The original opening animation previously ended without a pending-close goal. Movable non-sticky doors now wait for their ART sequence, check the leaf tile after 1,500 ms and start the close animation a further 1,500 ms after a clear check. Living critters and active turn-based combat delay closure. The pending goal survives save/load. At the final deadline RS rechecks the tile and combat so a newly arrived follower can hold the passage. Ordinary closing preserves lock flags. CE references are `anim_goal_node_animate_door_open`, `anim_goal_node_pend_closing_door`, `ai_attempt_open_portal`, `sub_463370` and `object_locked_get`.
  - **Permissions.** Actor-aware planning checks the same locks and Unlock permission used for opening. Use runs on the committed interaction. An independent NPC may use an ordinary lock without a key under CE's rule. A PC-led NPC needs key authorization unless the door grants indoor egress. ALWAYS_LOCKED disables these exceptions. Jammed and magically held doors retain their restrictions. A key grants passage without clearing the stored lock bit. Ristezze in Shrouded Hills carries key 23. The Dernholm junk dealer completes both shifts with no key. The tested shops use per-leaf day/night flags. In CE, SCR action 53 can explicitly clear a stored lock and queue a lock event one game hour later. The tested shops have no such dependency. Unsupported Unlock SCRs, including the Bates gate dependency recorded below, can still deny opening.
  - **Native handover check.** Use a separate save on map 5000 and `teleport 62028 65624` with developer controls enabled. Start at `settime 12` and let the two merchants settle. The ordinary merchant (17140, dialogue 1812) works near (62031,65631). The dark merchant (17139, dialogue 1820) retires near (62019,65615). Open an ordinary public leaf at (62038,65633) or (62038,65634), stand on it, then step away. Listen and watch for one close, then reopen it from the street.
  - Use `settime 22` with the player and followers clear of the doorways. In the installed replay the ordinary merchant crossed the private door at (62027,65630) and retired near (62029,65621). The dark merchant crossed (62026,65625) and took the counter near (62020,65624). Both leaves retained their lock. Standpoints allow one tile of arrival tolerance. From the street, the ordinary entrance now denies ordinary use and the dark entrance at (62020,65630)/(62021,65630) admits it. Pan as they cross. Save to a separate slot, reload, check positions and locks, then use `settime 7` and check the reverse shift. Save once with an opened leaf occupied and step off after loading to check its pending close. Keep the M113 performance save intact.
- **EQUIP-001 — Wearable equipment and remaining scripted items.** M109 restores head-slot and hand-slot equipment rejected by the reversible wield-script decoder. General helmet SCRs 30291/30292 directly add and remove effect 230 (PE −1). Chain Gloves and ordinary gauntlets use an unscaled attachment counter in 28014/28015 for effect 137 (Pick Pocket −1 per copy). Arcane Gauntlets use prototype bonuses without a wield pair. CE selects the slot from inventory ART coverage and checks race/size for torso armour. CE dispatches the item’s winning attachments with the wearer as triggerer.
  - **Shadow Shield · P1 · Resolved in M173 · Native acceptance granted.** The player confirmed that the shield equips in the [Tarant checkpoint](SAVEGAMES.md#tarant-interaction-checkpoints). The decoder now recognizes the alignment calculation in [WieldOn 30304 and WieldOff 30305](SCR_COVERAGE.md#tarant-script-diagnostics). With Sold Your Soul, effective alignment −414 and magick aptitude 100, the shield grants ten copies of effect 63. The replay measured +10 AC adjustment and +20 total armor class. Reloading preserved the bonus. Removing or replacing the shield cleared it.
  - **Native baseline, 3 December 2026.** The player's vanilla before/after screenshots at 14:35 show the Arcane Helmet in the pack and then in its head slot. Defense moves from 112 to 130. The tooltip shows AC 10 (+10), DR 12 (+8), PE −1 and 100% available power. The player confirmed an unchanged world sprite. In the Arcanum-RS captures at 14:38–14:39 the helmet has 95% available power, stays in the pack, and the HUD names an unsupported wield behavior in `Arcanum2.dat`, mount 4. The winning UAP prototype is 8287. CE's `item_equipped` changes the body ART for torso armour; Classic inventory draws the item's paperdoll ART in the head slot and retains the character image.
  - **Installed-data coverage.** All 19 head-slot and 15 hand-slot prototypes equip, show their worn icons and unequip with stable player body ART. Campaign tests exercise Nature’s Wrath Helm, the Helmet of Yzar’s Cost and Daniel McPherson’s named transfer of the Trapmaker Spectacles. Each uses its own instance attachments. Harm now reaches execution and charges the caster fatigue when targeting either Kree bandit from the original report (17107 and 17108, map 5000 near 40664,76964). The earlier Tarant messages still lack an actor/item pair.
  - **Ashen Robes · Native playtest.** The player stole the worn robes from an NPC and could equip them. The theft removed the robes from the NPC and visibly changed the NPC’s appearance. The robes appeared as generic armour and displayed none of the expected equipment statistics. Their effects on the wearer’s underlying statistics still need verification.
  - **Medallion of Beauty · Native-untested after M109.** The original report recorded no visible Beauty increase and did not record the wearer's aptitude. The player no longer has a suitable save and accepted automated coverage for this milestone. UAP prototype 8180 (complexity 40) uses SCRs 28012/28013, counters `[0, 2, 134, 0]` and effect 134 (`be +1`). Installed-data tests measure +1 BE at neutral aptitude, +2 at full power and zero at −100. They also cover a Dark Helm raising the available power of a subsequently worn medallion. Gloves of Dexterity use the same path for DX. The Classic sheet reads these effective attributes.
  - **Remaining exceptional hand equipment.** The campaign Baneful Gauntlets’ WieldOn schedules another script and changes a global flag. Equipping the pair remains blocked pending its timer and damage behavior. The installed Magnus fixture verifies +1 ST, +2 DX and +1 CN from his Iron Clan Gauntlets. Their quest-controlled transfers and critical hits need separate verification. Unsupported wield pairs report both virtual script paths.
  - **Post-fix native playtest.** The player confirmed helmet equipping and replacement, glove compatibility and equipped visual behavior. All equipment interactions they tested worked as intended.
  - The system-wide equipment-effect audit is tracked under [CHAR-001](#char-001--equipment-scripts-and-conditional-background-effects). Blocked casts and equip actions retain their P1 priority under EQUIP-001.
  - **Machined Plate Mail · M155 · Native acceptance passed.** The player confirmed that the armor works correctly. The recovered Machined Plate and all five checked UAP variants bind `scr/30303tech_techplate_wield_on.scr` and `scr/28005magic_axe_strength_wield_off.scr`. The second script calls the first at statement 5. The recovered plate grants +3 ST to J.G. Landje. [Fixtures and checks](#m155-equipment-and-combat-entry)
  - **Kree combat entry · M155 · Native acceptance passed.** The Cursed Berserker Staff and Hexed Barbarian Armor previously blocked combat through the shared equipment decoder. The player can now attack both wearers and both fight back. See [COMBAT-008](#m155-equipment-and-combat-entry) and [authored effects](SCR_COVERAGE.md#m155-wield-scripts-and-combat-entry).
  - **Hexed equipment removal · Explicit RS design decision.** Keep hexed items removable. A hex alone must never lock an item permanently into a worn slot. Preserve authored negative modifiers, curses and other effects while worn and honor the item's removal effects. Whether earlier vanilla releases restricted removal or UAP changed that behavior remains unverified. Future animation and sound work must preserve this rule.
  - **Hexed equipment animation and sound · P2 · Partially verified.** In M173 the player confirmed that the Cursed Berserker Staff works in Kree and plays its hexed animation. The [Wise Woman report](#m155-campaign-saves) also covered staff audio and the Hexed Barbarian Armor's animation and audio. Those cues still need verification. Check Gloves of Dark Magicks, Serpentine Amulet and Baneful Gauntlets individually before extending the finding. Installed `data/mes/gamedesc.mes` entry 30823 names the last item **Baneful Gauntlets** (“Baleful Gauntlets” in the report). Its timer and damage blocker remains separate.
    - **Future presentation check.** Compare each winning WieldOn script and its conditions with CE. Follow effect dispatch through animation resources and sound mappings. Both confirmed scripts request EyeCandy 30 on an identified equip outside an aptitude rewield. Verify which steps actually run for each item. Preserve the authored bonuses, penalties and removal behavior. Check that loading an equipped save retains the effects without replaying a completed animation or sound.
- **EQUIP-002 — Companions do not equip a second Arcane Ring · P2 · Open.** The player reports the same behaviour in `cantopentomb`, `strangeglassdevice`, `kanhuaofficedoor` and `panariitemplecaladon`. The second ring’s slot eligibility, the companion’s automatic equipment choice and the cause remain unverified.
- **M79 missing character name · Resolved in M164.** The sheet now displays the inspected character's name above Level. This fix is part of the [accepted Classic UI scope](SAVEGAMES.md#m164-classic-feedback).
- **Character sheet schemes button · Native acceptance passed in M170.** M164 opened crafting at the upper right. The button now opens advancement schemes and uses `charedit.mes` 140 for help. The bottom cogwheel opens Schematics. See [the replay](SAVEGAMES.md#scheme-selection-replay).
- Classic **Options → Video → Floating Combat Text** controls damage numbers and combat captions. See [COMBAT-001](#combat-001--remaining-combat-compatibility) for the vanilla comparison and outstanding native checks.
- **Audio output (P2, Needs reproduction).** One native Linux session repeatedly logged an ALSA `poll() returned POLLERR` after combat. The log reached 75 MiB before clean exit. A fresh launch completed the same gameplay checks. The device condition and recovery path need reproduction.

### M155 equipment and combat entry

**M155 complete · Native acceptance passed in full.** The player confirmed both Kree barbarians can be attacked and participate in combat, Machined Plate Mail works correctly and Magnus remains attackable before recruitment. This closes COMBAT-008 and the M155 cases of EQUIP-001. The separate audio and animation reports remain open.

#### Campaign evidence

The player reproduced both Kree failures on post-M154 master (`979797c`). The attacks reached the equipment checks. The HUD's 26 AP showed readiness before an encounter had started.

The original files are in `/home/anon/.local/share/arcanum-rs/saves/<slot>.ars`. These positions are saved **player** tiles on map 5000 (`Arcanum1-024-fixed`). The first five slots belong to Raethrys Telvanni, the last three to J.G. Landje.

| Save | Original slot | Player tile | Use |
|---|---|---|---|
| kree woman neutral | `000000000000000018f1c7b89ce2b35d000aedb500000003` | (40592, 76963) | Primary reproduction for both actors. Game clock (447, 109415), facing 7, camera offset (326, 32), fast turn-based, out of combat, Virgil recruited. Saved at 1797437322016 ms. |
| magnus | `000000000000000018f1c70fe6e8dd55000aeba700000000` | (62116, 65641) | Outside P. Schuyler & Sons before recruitment, hour 446, camera offset (274, 120). |
| seams | `000000000000000018f1c7948c2391b4000aedb500000000` | (62116, 65641) | Nearby roof view, hour 446, camera offset (29, 134). Neither the roof seam nor the inaccessible pavement tile has a recorded coordinate. |
| kree test 01 | `000000000000000018f1c7a3b74e640f000aedb500000001` | (40689, 76973) | Earlier approach. |
| kree test 02 | `000000000000000018f1c7b091df571f000aedb500000002` | (40624, 76967) | Earlier approach. |
| bates? | `000000000000000018ee6e6b9b963564000a473c00000001` | (62002, 65684) | Source of the plate checkpoint, hour 535. |
| killing bates | `000000000000000018ee6ee5fb79e810000a473c00000002` | (83690, 48174) | Same ground plate. |
| rewind | `000000000000000018ee6f66e1990815000a473c00000003` | (83690, 48174) | Same ground plate. |

`kree woman neutral` SHA-256 is `184bc3d05251e208c796266f3fd5b437bc2372d8f7eec5c39c2d3233719dccb5`. Both actors have reaction 52. The winning instance attachments come from `Arcanum2.dat` (mount 4, zlib).

- **Woman** at (40592, 76961), prototype 17107, `2:04b413b3ab7ae04d9b96bd2fc154e9cd`. Slot 1004 holds staff 6057, `2:17e3c465d1cea84682c32c743c7ac617`. The HUD showed `scr/30059cursed_beserker_staff_wield_on.scr` and `scr/30060cursed_beserker_staff_wield_off.scr`. The earlier written 30096 belongs to Boorigan's Weight. Both Hit and CriticalHit bind 30056.
- **Man** at (40593, 76967), prototype 17108, `2:27b2bab6beae4c48840f0695d64de88a`. Slot 1006 holds armor 8116, `2:464c660a45d8f9479c6d24a3f44e2a6d`. The HUD showed `scr/30153hexed_barbarian_armor_wield_on.scr` and `scr/30154hexed_barbarian_armor_wield_off.scr`. The woman's own 8116 uses 30287/30288.
- **Machined Plate** 8093, `65535:a7010000000000000000000000000000`, is on the ground at (62106, 65651). The earlier `technologist-bates-factory` fixtures also contain copies of the first two technologist saves. No saved pack with the exact 8065 Machined Platemail was recovered. The installed test checks that prototype separately. Both items bind 30303/28005.

#### Failure and correction

An opaque actor pixel resolves to the actor's current world order. In combat stance `combat_click` consumes an ordinary party click. `request_attack` checks eligibility and queues the stable identity. Ctrl permits a deliberate attack on a follower. Hidden, click-through, dead and invulnerable targets retain their restrictions.

The combat tick consumes the request through `order_attack` and `act_target`. Both ordinary Kree requests reproduced the HUD errors before the fix. In `engage`, `prepare_gear` validates the worn items before joining the fight. `prepare_wield` rejected the staff's flag guards and the armor's different removal order. The rejection canceled the queued attack before hostility and initiative. The same check applies when `scan_combat` acquires an enemy. The plate failed at a third pattern in the same decoder, an effect in the nonzero arm of a loop test.

[Script semantics and CE references](SCR_COVERAGE.md#m155-wield-scripts-and-combat-entry) · [Installed regressions](../src/content/world/inventory/combat/entry.rs). Both Kree actors join as opponents, receive an attack and retaliate with their own weapons on ordinary and forced requests. A separate negative reaction triggers acquisition by the staff wielder. The tests cover her ST/DX/CN change from 20/19/9 to 18/16/6, the man's resistance bonus and Dodge/ST/DX/PE penalties, equipment removal, repeated application and reload. Magnus already accepted an ordinary attack on master. No historical fix has been attributed.

#### M155 verification

- **M173 follow-up · Kree staff replay.** In M155 (`2585ce2`), a hit during combat entry consumed two script draws before the test's explicit Hit and CriticalHit. On `4e046f7` the same save reached those callbacks without the earlier hit. The [regression test](../src/content/world/inventory/combat/entry.rs) now starts the explicit pair from the saved script stream. After reload, 63 exceeds the staff's 49% activation chance, leaving flag 2531 set. The next roll of 1 fails against full technological opposition but clears the flag against the player, restoring ST/DX/CN to 20/19/9. Gameplay is unchanged.
- **Installed data.** All five M155 regressions passed. The wider equipment and combat selection passed 22 of 23. The existing Doc Roberts reward test passed the follower checks, then SCR 1310 reported `Actor unavailable` for all three bank robbers, as in M143, M144 and M149. This remains a separate P2 baseline. The independent Virgil test confirmed that an ordinary party click queues nothing and Ctrl queues his identity after equipment transfer and reload.
- **Checkpoints and RPC.** [The headless check](../src/viewer/interaction_tests.rs) loaded all four exported saves and validated their maps. Local RPC attack requests reached the selected Kree and Magnus actors through the combat tick. The plate equipped through the production inventory reader.
- **Portable checks and builds.** Formatting and strict all-targets, all-features Clippy passed. All 351 default and 400 windowed portable tests passed. Both optimized Linux builds succeeded.
- **Save integrity.** SHA-256 matched the original manifest for all 69 player saves. The three replay copies also matched their source files byte for byte.

To repeat the installed checks, use the three source copies for the library tests and the four derived checkpoints for the RPC test.

```sh
export ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test"
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m155-replay" \
  cargo test --locked --lib installed_m155 -- --ignored --test-threads=2
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m155-playtest" \
  cargo test --locked --features windowed --bin arcanum-rs installed_equipment_checkpoint_interactions -- --ignored
```

#### M155 native checkpoints

Run from the repository. This opens the woman's checkpoint. Use **Load Game** to switch in the same instance. Each row has a fresh slot under `$XDG_DATA_HOME/arcanum-rs/saves/` in this isolated store.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m155-playtest" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --ui classic --no-debug --no-rpc \
  --load-slot 000000000000000018f1c94049aa1570000aff7900000000
```

| Load Game | Isolated slot | Player check |
|---|---|---|
| M155 - Kree woman - staff | `000000000000000018f1c94049aa1570000aff7900000000` | Enter combat stance. Left-click the neutral staff wielder. Allow the strike, then end the turn so she can respond. Reload and repeat with Ctrl + left-click. |
| M155 - Kree man - armor | `000000000000000018f1c940588e42f6000aff7900000001` | From the same untouched encounter, target the adjacent male barbarian. Check both attacks on separate loads and let him retaliate. Neither actor should produce an unsupported wield message. |
| M155 - Machined Plate in pack | `000000000000000018f1c9509c48414f000aff7900000004` | Equip the medium Machined Plate from the backpack. ST should rise from 8 to 11. Save in a new slot and reload. ST should remain 11, then return to 8 on removal. Repeat once. |
| M155 - Magnus before recruitment | `000000000000000018f1c9543525bf24000aff7900000005` | Enter combat stance and left-click Magnus before recruiting him. Confirm a normal attack starts. |

Both Kree copies preserve the same starting state. For the plate only, a copy of `bates?` was moved to the dropped armor, items in the lower pack were put on the ground to make room and the original plate was picked up. No changes were made to the campaign inventory.

#### M155 campaign saves

The player made these two additional saves in `/home/anon/.local/share/arcanum-rs/regression-fixtures/m155-playtest/arcanum-rs/saves/<slot>.ars`. Both are Raethrys Telvanni on map 5000 (`Arcanum1-024-fixed`). The coordinates are the saved player positions.

| Save | Exact slot | Location | Native evidence |
|---|---|---|---|
| kree statue | `000000000000000018f1cbaff239b952000b1a9800000000` | Kree (40581, 76965), hour 447 | [Statue container and altar accepted](#kree-statue-and-altar). |
| identifz wise woman with divine magick | `000000000000000018f1cbdaed78b74d000b1a9800000003` | Shrouded Hills (90158, 84179), hour 448 | Check [identification service audio](#trade-001--merchant-service-and-equipment-dependencies), staff sound and the Hexed Barbarian Armor's animation and sound (EQUIP-001). |

### M113 — Black Magick Shoppe movement and music

- **M114 recheck.** The same save measured 59.68 FPS on the M113 control and 58.93 FPS with scheduled NPC door traversal. The largest forward search in a 200-tick replay visited 128 tiles. [M114 frame timings](PERFORMANCE_BASELINE.md#m114--scheduled-npcs-and-doors)

- **Movement.** Native measurements on the Intel HD 520 put the saved interior at 8.26 FPS before the correction and 58.35 FPS after it. Three nearby residents were retrying unreachable nighttime standpoints. The player had to leave their update radius for the original slowdown to subside reliably. Panning alone left enough of the scene active to reproduce it. The shared path search now recognizes an enclosed destination using the same directed movement edges. All 80 saved stock entries and their barter quotes matched before and after. [Frame times, control scenes and reproduction](PERFORMANCE_BASELINE.md#m113--black-magick-shoppe)
- **Music on older saves.** Saves made inside the shop before M113 lack a recorded doorway selection. Walk outside and back in once. Subsequent saves retain the script's selection. [AUD-003 doorway and playback evidence](#aud-003--music-in-zeramins-house-of-darke-magick)
- **Regression coverage.** Installed tests passed for the named save, stable barter frames, buy/sell quantities and quotes, restocking after reload, equipment-dependent effects, doorway scheme persistence, Vulkan texture retirement and M87 actor movement. The independent review reproduced the frame-time table from the native captures.
- **Pending player acceptance.** Launch the windowed release, choose **Load Game → dark magick shoppe bad performance**, and close the town map. Walk around the clerk, pan away while standing still, then move the player several buildings away and look back. Return and open, scroll and close barter several times. Check Arcane item artwork, quoted prices and responsiveness. Buy and sell on a separate slot and check quantities and gold after reloading it. Cross the doorway in each direction and listen for the music transition. The named fixture should always be loaded without overwriting it.

### PARTY-001 — Follower compatibility

- **Resolved in native play.** Original dialogue can establish and release an NPC's leader, including a waiting follower who resumes or leaves. Virgil followed from the Crash Site through the cave and overland to Shrouded Hills. His atlas instructions now discover the intended destinations. His staff retained its identity through removal, return and travel. Sogg’s own greeting override and Charisma branches work in the inn. In a saved-state replay his original AI packet made him leave when his reaction fell below its threshold. Vollinger joined through his original Dernholm dialogue.
- **Resolved in combat replays.** Recruited actors use the encounter scheduler, original AI packet and learned spells. Virgil used Minor Healing and earned kill credit in all three modes. Vollinger expended ammunition. Casting the original Resurrection spell on Virgil restored the same actor and party portrait. A summoned Familiar accompanied its caster through the cave exit, survived restart, fought and gained a level when its caster leveled.
- **P2, open.** Follower casting handles direct and callback vital effects. Tactical selection of maintained buffs, projectile spells and inventory spell devices needs broader caster support. Complex quest-specific SCR actions, interjections involving a second dialogue speaker and unsupported equipment scripts retain their interpreter diagnostics.
- **Automatic weapon selection · RS requirement for the [follower equipment milestone](BACKLOG_TRIAGE.md#follower-equipment-and-character-sheets).** First trace CE's follower equipment selection, switching triggers and handling of deliberate player choices. Followers should automatically equip the best suitable weapon they carry. Compare relevant skills and proficiency, Strength requirements, expected damage per action point, available ammunition, magickal aptitude and technological compatibility, weapon condition and harmful equipment effects. Price or maximum listed damage alone cannot establish suitability.
  - Reevaluate after relevant inventory changes, weapon breakage and ammunition depletion. Respect deliberate player equipment choices where applicable. Keep a suitable weapon equipped when switching offers no meaningful benefit. Test the loss and return of usable ammunition, a broken weapon and a harmful alternative alongside EQUIP-002's second-ring investigation.

### PARTY-002 — Follower gait repeatedly stops and restarts

- **P2 · Open.** During ordinary following, the player sees the follower’s movement animation repeatedly stop and restart.
- **Reproduce.** Recruit Virgil at the Crash Site. Outside combat, click a distant point on clear ground once. Watch his gait while he is still closing the distance, then let him catch up.
- **Expected.** The walk or run cycle continues across tile boundaries while the follower is moving. It settles to idle when the follower stops within formation range.
- **Investigate.** Compare movement orders and path replanning with actor velocity and animation frame progression at each visible pause.

### PARTY-003 — Classic follower equipment paperdoll

- **M100.1 · Equipment inspection confirmed in native play.** The follower Inventory order opens the carried-items grid. The two Classic tabs switch between the grid and nine worn slots. Installed-data checks open the follower panel through that order and verify the same weapon identity at two viewport sizes. In the post-M105 playtest the player used Virgil’s paperdoll to confirm which armour he wore.
- **Remaining visual checks.** Check the portrait, slot artwork, hover text and alignment at the usual HUD scale.
- **AC and Attack symbols · P2 · Open.** The player found both symbols missing from the companion paperdoll. The report concerns the displayed symbols. Accuracy of the underlying combat statistics remains unverified.

### PARTY-004 — Virgil’s world sprite does not reflect equipped Dread Armour

- **P2 · Open.** In the post-M105 native playtest, Virgil equipped weapons and armour transferred to his inventory. His paperdoll showed the previously transferred Dread Armour in his worn slot. His in-world sprite still looked the same.
- **Earlier evidence.** The first report recorded no visible change after the transfer and inferred that Virgil had left the armour unequipped. The later worn-slot inspection establishes that he selected it. M91-R separately verified Dread Armour’s size checks and player equip effects.
- **M124 native observations.** Virgil equips both Arcane Robes and Dread Armour. His behavior when equipping an ordinary robe after the player takes back Dread Armour needs reproduction. With Dread Armour equipped, Virgil appears naked while stationary and displays the armour when moving. Changing maps or teleporting restores his armoured appearance while stationary. The cause remains open.
- **M155 native recurrence.** Virgil's inventory shows Dread Armour equipped while his world sprite lacks the armour. The greyed-out dialogue response in [PARTY-005](#party-005--virgils-dialogue-does-not-open-his-character-sheet) prevents checking his effective statistics through the native sheet. Whether the armour bonuses apply correctly remains open.
- **Reproduction saves.** Use `identifz wise woman with divine magick`, slot `000000000000000018f1cbdaed78b74d000b1a9800000003`, or `kree statue`, slot `000000000000000018f1cbaff239b952000b1a9800000000`, in the [M155 playtest store](#m155-campaign-saves). Both record identified, unbroken medium Dread Armour (prototype 8068, item `65535:8f000000000000000000000000000000`) as `WornBy` Virgil (`2:a09dcd637a15d4118f1d00e02920220c`) in the `armor` slot. The player wears a separate copy. These records establish the equipped item. Reload may change the visible symptom, as observed in M124.
- **Verify effects and appearance together.** In the [follower equipment milestone](BACKLOG_TRIAGE.md#follower-equipment-and-character-sheets), use installed-data tests to compare Virgil's simulated armor class, resistances and scripted modifiers before equip, while worn and after removal. Check the selected follower's sheet against those values. Trace torso ART selection and body sprite substitution against CE for the same race, gender and body type. Check idle, movement and combat animations with different weapon variants. Compare another armour on Virgil and the same armour on another eligible follower.
  - Check the worn item, effective statistics and sprite immediately after equipping, unequipping, bartering and automatic equipment changes. Repeat after save/load and sector re-entry. Capture the stationary and moving appearances before leaving the area.

### PARTY-005 — Virgil’s dialogue does not open his character sheet

- **P2 · Native acceptance passed in M170.** At Dernholm Castle during King Praetor’s quest interaction, the player selected “I'd like to know a few things about you, Virgil...” while Virgil was an active recruited follower. His character sheet did not open.
- **M155 native recurrence.** The follower character-sheet dialogue option remains greyed out and unavailable. The inventory paperdoll shows worn items, but the player cannot inspect the follower's attributes, skills, resistances or effective equipment bonuses through the sheet. This blocks native verification of Virgil's Dread Armour statistics under PARTY-004.
- **M170.** The unsupported `ce` action disabled D1324.396/413. The Kree replay now completes the transition twice. Dialogue and portrait command 7 use the same [sheet](../src/viewer/hud/sheet.rs). Virgil with Dread Armour has AC 37, reaction adjustment −10 and resistances 5/2/0/20/0. Magnus joins at level 8 with two degrees each in Mechanical and Smithy and aptitude −22. PARTY-004 remains separate.
- **Progression boundaries.** See [manual mode](APPLICATION_CONFIG.md#optional-follower-advancement) and [native checks](SAVEGAMES.md#m170-follower-checkpoints). Only eligible followers can opt in. Player crafting and point transactions remain separate.

### PARTY-006 — Repeated paid Minor Healing casts after loading “identify scroll test”

- **P1 · Resolved in M110 · Native acceptance passed.** The player confirmed the fix in a windowed Linux playtest. On the baseline, loading the affected save reproduced the loop headlessly without movement or using a scroll. The player's 42 captures and GIF show the effect on Virgil, full displayed HP and falling fatigue. In the baseline trace, all ten paid casts in ten seconds targeted the **player**. Each spent five fatigue, each was resisted, and the player's HP stayed at 64/89. The caster effect played on Virgil even when the target effect failed.
- **State before the first decision.** The save restores the player with 25 damage, stored magic resistance 0 and equipment-adjusted resistance 95. Virgil is the recruited level-18 actor on AI packet 5 with 74/74 HP, 63/68 fatigue and an expired cooldown. The earlier “exit test” restores the same Virgil with 74/74 HP and 68/68 fatigue and the player at 87/89. Both saves load without an active cast. The earlier save's Scroll of Exiting carries this party outdoors with its vitals intact. How the player acquired the extra damage between saves remains unknown.
- **Transition controls.** Both saved parties retained their vitals, identities and cooldowns when using Exiting and when walking out of the Tarant sewers. The outdoor save had already consumed its scroll, so its replay used a replacement scroll in memory. Loading the two checkpoints directly gave the same healing decisions. For a local replay, point `XDG_DATA_HOME` at a private fixture root, set `ARCANUM_GAME_DIR`, and supply the slot filenames without `.ars` in `ARCANUM_M110_SLOT` and `ARCANUM_M110_EXIT_SLOT`. Run `cargo test --locked --lib inventory::casting::follower::tests -- --include-ignored --nocapture`. Without supplied slots, these checks use the installed campaign and armoured-patient fixture.
- **Cause and correction.** The follower selector omitted CE's predicted failure check, and healing resolution used equipment-adjusted resistance. Together these allowed repeated paid attempts against this wounded, armoured patient. M110 uses the original stored resistance for healing in selection and resolution, including player casts. Upstream CE explicitly changed resistance handling in `b39d09c9`. CE's `sub_4AE720` ordinarily declines a spell at 38% predicted failure and allows White Necromancy for patients at or below 30% HP. The caster-first patient order and Minor Healing thresholds remain below 90% outside combat and below 70% in combat. A completely healthy party generated zero casts and no fatigue loss on the baseline as well.
- **Separate animation defect.** A fresh wounded-player fixture showed a successful heal and a formation step on the same tick, leaving the caster effect attached to the former draw position. CE schedules ordinary AI at 250–5000 ms according to distance. It skips busy actors and checks turn ownership in turn-based combat. Its throw-spell goal faces the patient, owns the actor through the animation and runs Begin once at the action marker. Arcanum-RS now protects that goal across ordinary AI and formation updates. Spell 60 costs five fatigue here. Effect 600 reaches its action frame at 198 ms and finishes at 264 ms. The existing eight-game-second cooldown starts at Begin.
- **Acceptance replay.** Load “identify scroll test”, remain still outside combat and inspect the first few seconds before ordinary fatigue recovery. The corrected headless trace at game seconds 5817467, 5817477 and 5817487 gave player HP 64 → 71 → 78 → 85/89 and Virgil fatigue 63 → 58 → 53 → 48/68. Watch for the player to receive each heal, Virgil to stay at 74/74 HP, and ordinary following to resume. The developer `combat` history records both identities and each charge. The preserved local regression copy has SHA-256 `3b434bdddc06c08703acefe414fe3b4eecbb980926c51de2aac0cd0c763bf72e`.

### M171 follower controls

- **P2 · Manufacturing reply disabled.** The installed D1046.404 passed the original dialogue checks. The missing [`su` handler](DIALOGUE.md#follower-manufacturing-m171) blocked Magnus and four other authored providers. M171 opens the speaker's Learned book. Combine rechecks individual expertise and [ingredients across accessible party inventories](CONTENT_FORMATS.md#m171-manufacturing).
- **P2 · Long breaks between offensive casts.** Eight game seconds were eight completed rounds, including for urgent treatment. [Scheduler replay](CONTENT_FORMATS.md#m171-follower-decisions) now permits a new party decision on the next round. Real-time pacing and the PARTY-006 resistance and animation checks remain. Incoming blows can still knock the caster out.
- **P3 · Separate SCR limitation.** In the original Harm checkpoint Virgil's EnterCombat event reports `SAT_GET_STAT` (action 33, statement 1, Arcanum2.dat). This predates M171 and the same actor proceeds to cast. The effect of skipping this script is unverified.
- [M171 native acceptance](SAVEGAMES.md#m171-follower-checkpoints) remains pending, including speech, sounds, physical controls and the live inset.

### FAMILIAR-001 — Fluorescent green Familiar

- **Priority P2. Status Needs reproduction.** The player reports that the Familiar uses the expected creature sprite but appears fluorescent green.
- Compare the same initial form and caster aptitude in vanilla and Arcanum-RS using the installed resources. Record the winning prototype and ART, creature AID, selected palette and summon appearance state. Palette selection, ART palette interpretation, the creature AID and the summoned object's appearance state are hypotheses. The cause is open.

### CAM-002 — Camera scroll distance from the player

- **Priority** P2. **Status** Needs reproduction.
- The player reports that manual panning can continue far across the map after the player sprite leaves the viewport. They recall vanilla at 800×600 stopping the camera when the sprite reaches the viewport edge.
- With follow off and the player stationary, pan in each direction in vanilla at 800×600 and record where scrolling stops relative to the sprite. Check the rule in CE, then compare viewport sizes and world zoom levels to determine what sets the boundary. Verify the rule before changing behavior. Preserve independent camera positioning and optional follow mode.

### SAVE-001 — Zephyr passengers appear to die again on return to the Crash Site

- **Status** Resolved and natively accepted in M160. The player originally saw both an absent corpse and an apparent second death on return. The [adjacent checkpoint](SAVEGAMES.md#m160-merik-lifecycle) preserves the corrected state.
- After loading a save and returning to the Crash Site, the player saw Zephyr passengers who had already become corpses appear to die again. The save may predate the recent New Game changes.
- `installed_m160_virgil_and_passengers` recorded the placed S1781 actors, left for map 5078, saved, loaded and returned. Their corpses were already present before the first new heartbeat. S1781 did not run again. Preston's inventory stayed empty and the PC retained exactly one of each tracked item by original identity. The separate f2350 toggle/detach control remains applicable. Compare the native animation with these results if it recurs.
- **Follow-up.** The supplied 17:44:50 frame identifies **Merik Luggerton** (reported as Luggorton). Track `2:8e0bbc5e56b7a9459a0f482eda09f693`, prototype 17232 at (92957,82632), ordinary Heartbeat 1787, no FirstHeartbeat or Dying attachment. The S1781 control is Merwin Tumblebrook. At the opening tile Merik remained alive 40 tiles away. The six later native slots already store this GUID dead. No evidence of resurrection or a duplicate award in those files.
- **Early disappearance in the old test store.** The previous `Merik return` generator fired S1787 at simulation second 0 and saved a 15:00 campaign. Its deadline was 86,400 instead of 140,400. The seven-hour route from `merik return` crossed that early deadline. From `merikreturn2` the ten-hour route ended before the correct deadline. Both saves already had the same dead GUID. The new generator uses the campaign clock before the first heartbeat. No existing save was rewritten.
- **First frame defect.** A restored, stationary corpse had lethal damage but no pose until the next combat update. The old test checked logical death and later ticks. Before that update, picking returned standing `hmmcdxaa.art`. On stream readiness RS now resolves saved or settled poses before drawing and picking. A settled corpse uses the last frame of `hmmcdxah.art` immediately. The trace found no replay of the kill, animation or sound on re-entry. It cannot establish the exact sequence seen in the earlier native report.
- **Decay remains enabled.** The [authored kill and CE scheduler](SCR_COVERAGE.md#m160-actor-location-and-vicinity) distinguish Merik from the already dead passengers. The player confirmed that he disappears in vanilla. The precise vanilla delay is unknown. Preserve ordinary decay, the original actor, and the original placement after loading. Escalate to **P0** for state loss or duplication.

### COMBAT-001 — Remaining combat compatibility

- **Stun Grenade · P1 · [Implemented in M151](#m151-stun-grenade), native acceptance pending.** A non-actor candidate aborted preparation of the whole impact before any recipient could be stunned.
- **P2 · Partially resolved in M107.** The existing resolver provided half-AC hit adjustment, channel resistance, difficulty, skill and critical rolls, damage bonuses, XP, AP and initiative in all three modes. M107 adds CE's random location distribution (70% torso, 15% leg, 10% arm, 5% head), weapon and body charts, constitution saves, equipment condition and ambient light penalties. The weapon's aptitude-adjusted critical effects and the character's hit and fumble severity modifiers (including Born Under a Sign) feed the chart. Fate resolves the final attack outcome through the same chart. [Upstream attack and critical resolution](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/combat.c#L2327)
- **Consequences.** Blindness and crippled limbs affect attacking, dodging, speed and equipment eligibility. Scars use installed effect 50. Injury flags, scars and equipment condition survive reload. Critical Heal and full healing spells can remove injuries. Fatigue knockouts use fatigue recovery. Fumbles can hurt the attacker, cause weapon wear, loss or destruction, and consume ammunition. Armour damage uses the struck location's slot. High-damage deaths select an available directional death sequence.
- **Open engine dependencies.** Weapon critical stun and non-fatigue knockdown still require integration of the recorded rolls with the original goals and interruption rules. Called shots, the injury logbook, arbitrary equipment damage/drop scripts and automatic weapon switching remain open. Ordinary combat sets facing directly. CE's incremental turn animation and tactical NPC spell or weapon selection remain separate work.
- **Floating feedback trace.** CE's melee impact and ranged impact (`sub_4B2F60`) call `combat_calc_dmg` and `combat_dmg`. Each damaging spell component calls `combat_dmg` for its recipient after the spell resistance check. That function applies resistance, totals health damage, commits the hit and sends combat.mes captions to `tf_add`. Verbose feedback includes an absorbed hit (zero HT), optional fatigue (FT) and a separate green poison line. A rejected spell and an ordinary miss produce no numeric caption. Dodge and critical outcomes use message entries. Healing uses `combat_heal` without a numeric caption. [Weapon damage and messages](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/combat.c#L1390) · [Spell damage](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/magictech.c#L2220) · [Healing](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/magictech.c#L2555)
- **Vanilla presentation.** Supplied vanilla frames 0030–0033 show white `54 HT` and `21 HT` over separate recipients of an area attack. They establish amount-first ordering for health. Upstream formats that field as `HT 54`. Interface ART 229 resolves to Flare12Font. CE centers shadowed glyphs in a 200-pixel strip per target, with five line heights above a 90-pixel offset from its ground anchor. New hits queue one line apart on the same actor. At default speed the lines rise three original pixels every 50 ms, fade, and expire. The world draws them after objects, roofs and speech bubbles and before the interface. PC damage is red, party damage yellow and other damage white. The Classic switch defaults On, matching the supplied capture and the installed verbose preference. Upstream registers minimal as its fresh default. [Floater layout and lifetime](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/tf.c#L165) · [Draw order](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/gamelib.c#L1702)
- **Native verification.** The player checked the windowed release against vanilla at 800×600 / 100% and at the larger HUD scale, and confirmed the feedback works as intended. Capture `20261203-120553/0060.png` shows Fireflash's `45 HT` above the recipient in the 1280×720 Arcanum-RS window with the enlarged Classic HUD.
- **Repeat the comparison.** Cast Fireflash near two opponents at 800×600 and 100% UI scale, then at a larger resolution with increased HUD scale and the same world zoom. Strike one moving target twice and pan while the lines rise and fade. Toggle Floating Combat Text Off during a fight, verify damage and other feedback continue, then restart and check the saved preference.
- Recruitable followers use the original dialogue, party orders, equipment, travel and kill credit. An allied summon can fight using its current form and ownership. Encounters use original hostility, sight, faction and supported script attachments. Some original dying and encounter scripts use operations beyond the script interpreter, reported by `rpc combat`.
- **Virgil’s EnterCombat alignment script · P2 · Open.** In both M149 bank saves, after the guard attacks, Virgil’s separate `enter_combat_script_rejected` event reports `SAT_GET_STAT` at statement 1. The winning `Arcanum2.dat` SCR 1997 reads PC alignment at 0 and attachee alignment at 1 before adjusting the NPC and selecting a script. The second read is unsupported. Virgil still joins as an ally. This occurs after the teller’s transaction and does not roll it back.
- **Installed regression baseline.** The M79-R installed-data run reproduced the pre-M78 failures in the Bates lighting composition, the dining-room mobile shadow probe and the Kna Tha rabbit position. The other 74 installed checks passed, including the external VFS smoke check with its mod fixture. M83-R and M84-R reproduced those same three failures in the 43 installed library checks. The other 40 passed, as did all 11 installed prototype and effect checks. The dropped-item eviction assertion follows the item's original identity through the rendered pickup target.

#### M151 Stun Grenade

**Reproduction.** The player’s `esquireb4bank` slot
`000000000000000018f1673f588eafd10008896500000004` holds two instances
of 15172. The original and both isolated source copies have SHA-256
`58e1e12a94938b6ee5017975ff33049865afc6b0cf0d7c528bea11ffb2ba7cac`.
Before the fix, Esquire walked to (90248,84173), aimed at the teller
(90248,84171) and rolled 73 against 25. One grenade left inventory.
It landed at (90248,84169) and dispatched program 179. Preparation then
failed with `Missing actor ART for stun` before resistance, interruption
or animation. The code requested an actor clip for every area candidate.

**Correction.** [Component filters](CONTENT_FORMATS.md#m151-area-targets-and-stun)
now gate preparation as well as execution. The location carries the impact
effect. Eligible actors get the same stun goal as spell 36 with separate
remaining times. The [installed replay](../src/content/world/interaction/tests/stun.rs)
aims at (90249,84173) and lands on empty ground at (90249,84172).
The guard and teller each lose two turns with unchanged health. The
real-time replay interrupts a moving guard and saves with 4.968 seconds
remaining. Reload preserves recovery and the guard resumes movement.
M143 fatigue collapse and M150 Entangle remain separate controls.

**Native follow-up, acceptance pending.** The player confirmed that both
victims recovered after two turns but saw another flash in the next round.
Replaying a copy of **M151 Before throw** showed a single detonation and
one program 179 dispatch. The three initial overlays expired. The impact
callback then rebuilt two silent actor overlays from stale bindings while
the game clock was held. Reloading after impact also restored both flashes.
RS now retires the finite overlays when only stun remains. The regression
checks the three initial sound cues, no further impact sounds or rolls,
silent mid-clip resume, both skipped turns and recovery.

**Other area programs.** The only other installed Stunned components are
single-target End records 2806 and 5956. Critter knockback at 11759, 11809,
12258, 13059, 13959 and 14009 already checked its own targets. The installed
175 control accepts scenery for damage and excludes it from knockback.
No second instance of the same preparation failure was established.
RS enumerates loaded actors, pickups and eligible structures. CE also
resolves occupants of scenery before filtering. This broader case and
the secondary sight checks in non-device area spells remain unverified.

**Native acceptance pending.** Launch from the repository root. The isolated
store contains the source copy and seven derived saves. Use Load Game to
switch between them. The original player directory is outside this store.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m151-playtest" \
  ./target/release/arcanum-rs play --windowed --ui classic --no-rpc \
  --load-slot 000000000000000018f18ea050ac53ec0009b52600000009
```

1. In **M151 Before throw**, use the backpack grenade at Esquire’s feet to avoid scatter, or aim at the adjacent ground toward the guard. The other grenade is in quickbar slot 3. Check the impact flash, sound, one remaining grenade, two stunned NPCs and an unaffected party. Enable Floating Combat Text to see captions.
2. Let the flash finish, then end two turns without throwing again. Expect no second flash or impact sound. Also load **M151 Stunned** or a fresh save made after the flash. Only the victims’ stun poses should continue until recovery. In **M151 Recovered**, end the turn and watch the guard act.
3. In **M151 Real time**, watch the guard resume after about five seconds. In **M151 Shielded guard**, the guard has a scripted Dweomer Shield and the teller alone is stunned.
4. In **M151 Before spell**, cast Stun on the guard. This copy grants the spell and Willpower 18. Compare **M151 Stun spell** for the single affected actor and recovery. For visual comparison, capture matching vanilla and RS frames at impact and during the stunned pose with both actors visible.

### GAME-OVER-001 — Original player-death lifecycle

- **Resolved · Native observation at M156 closure.** The player confirmed that dying displays the death screen and returns to the main menu correctly.
- **M108 implementation.** Previously the local PC could reach the corpse pose and gameplay continued indefinitely. The frontend now observes the PC's current health, finishes the directional dying ART, holds the final frame for five seconds and runs the death slides. A replacement playerless menu world releases the campaign and its sector worker. Existing slots remain available through Load Game and Last Save. [CE death callback and menu reset](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/ui/anim_ui.c#L159) · [CE delay](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/ui/tb_ui.c#L289)
- **ART and actor audio.** Zero current health qualifies as death. Fatigue collapse, stun and nonfatal knockdown have separate conditions. Ordinary lethal hits use fall-down (7). Damage over 20 can select head, torso or leg death (17–19) using the hit location and available directional ART. The dying goal plays the actor's original sound-effect bank offset +1 for fall-down or +2 for a gruesome death. [Combat selection](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/combat.c#L1853) · [Dying animation and sound](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/anim.c#L9594)
- **Slide selection and playback.** Installed `00998pcdeath.scr` checks global flag 2632. The ordinary outcome is slide 0, `slide/death.bmp` with `sound/speech/slide/DeathSound.mp3`. The alternate is slide 2, `slide/DeadWorld.bmp` with `sound/speech/slide/v40_m.mp3`. The interpreter reads the active campaign and resolves each pair through `rules/slide.mes`. The original bitmap supplies the complete 800×600 image. After the world fades out, the outgoing audio fades and looping `sound/music/DwarvenMusic.mp3` starts on the music channel. The slide recording starts on the voice channel after fade-in. Playback ends with the recording or on a key or left/middle/right mouse release. Escape release skips the remaining slides. The slide fades out, its music stops, and the Classic menu and its sound scheme return. The original UI requests 48 steps over two seconds per visual fade. [CE slide presentation, audio and input](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/ui/slide_ui.c#L101)
- **Vanilla evidence.** The supplied 800×600 captures `20261203-130438/0013.png`, `0014.png` and `0016.png` show the fallen PC, the transition and the full grave artwork. The player confirmed hearing audio in vanilla.
- **Minor regressions still unverified in native RS.** Check explicit dismissal during slide playback by key or mouse release. After returning to the main menu, load an earlier save and verify that the saved campaign resumes intact.

### PROG-001 — Remaining character and ability execution

- **Priority** P2. **Status** Deferred.
- The Classic spellbook executes the installed programs for the 16 colleges through the casting and progression systems. Remaining spell dependencies are tracked in MAG-001.
- The schematic book supports the 56 degree recipes and schematics learned from found documents. Followers supplying components and powered-device use need further runtime support. Recovery consumables use their installed Use scripts and Item_Used programs. Conditional equipment scripts outside the supported reversible effect operations report the winning script when blocked.
- Manual point allocation, original skill training tiers, dialogue, quest and combat XP, and kill and theft alignment operate for the player. M170 restores the [installed advancement schemes](CONTENT_FORMATS.md#installed-advancement-schemes) for players and extends selection to eligible followers. The original upper-right button now selects the scheme page. Changing a scheme preserves banked points until the next level gain. M170 passed native acceptance. College mastery quests remain deferred. Some background and item effect operators remain outside the statistic subset and appear in character diagnostics.

### PROG-002 — Fate Points

- **M100 implemented. Player acceptance pending.** SCR action 117 and DLG `fp` award a point to the PC through the script transaction. Classic displays the balance from stat 20. The top button or **F** opens the installed Fate panel. **Space** closes it. Full healing immediately restores health and fatigue and clears poison. Each other choice reserves one point and can be clicked again for a refund until it resolves. CE stores the eleven choices as independent flags.
- The deferred choices cover a good reaction at dialogue entry, the player's critical hit, an opponent's critical miss against the player, saving against magick, casting at maximum aptitude, and critical successes at Gambling, Heal, Pick Pocket, Repair, Pick Locks and Disarm Traps. CE's `magictech.c` gives the run ten points of component resistance for the Fate save and still checks an authored attribute save. Maximum spell sets aptitude to 100 and bypasses the target's technological aptitude bonus and the Unlocking Cantrip's difficulty check.
- Installed-data Rust regressions cover the QUEST-003 bridge award across reload and repeated death, merchant wagers, bandage charges, living theft, locks and traps. The HUD test loads interface ART 137, 229, 292 and 293 and all twelve strings from `mes/fate_ui.mes`. Portable tests cover activation, refunds, independent one-shot resolution, old saves, combat outcomes and repair AP. Native controls, presentation and feedback await a player check in the windowed release.

### PROG-004 — Buying HP or Fatigue below maximum

- **P2 investigation · Needs reproduction · 2026-12-15.** The player suspects a point might buy the wrong increase or be spent without a benefit while injured or tired. No incorrect purchase or lost point has been observed. UI-025 confirms only the character-sheet display error.
- **Source check.** CE’s `charedit_ui.c` charges one character point and increments the invested point count. In RS, `Sheet::investment` routes purchases through `world.invest` to `src/content/character/progression.rs`. That path increments `hp[0]` or `fatigue[0]` independently of damage. Both CE and `src/content/character.rs` add four per point before effects and subtract damage to obtain current values.
- **Focused test.** With no modifiers or intervening recovery, buy one point of HP while wounded and one of Fatigue while tired on separate copies. Repeat each at full strength. Compare the underlying point balance, current and maximum values before purchase, after purchase and after reload. Expect one point spent, +4 to the selected maximum and current value, the same deficit and no change to the other stat. Check that a same-visit refund restores the baseline.

### Conjure Spirit and Resurrect lifecycle audit

**Pending mechanics and compatibility audit.** No new defect classification. Schedule a [dedicated verification milestone](BACKLOG_TRIAGE.md#future-necromancy-and-npc-lifecycle-audit) separately from regional coverage. Bring forward only a demonstrated blocker for an active quest.

* **Conjure Spirit.** Inventory winning UAP DLG and SCR attachments for named postmortem speakers, generic replies, fallback and silence. Follow the actual dead and spirit conditions, quest clues, testimony and completion writes. Check duration, repeated casts, cleanup and save/load while active. Candidate leads include Fahrkus S2792/D2792.180–200 and Brehgo's scripted apparition S2768/D2789 as a comparison. Scripted appearances alone do not prove player spell eligibility. The player confirmed in vanilla that casting Conjure Spirit on Arbalah's corpse gives no unique additional dialogue. Preserve that result.
* **Resurrect.** Compare gameplay deaths with pre-placed corpses. Establish original restrictions and eligibility first for the ogre pilot, Preston and Arbalah. Recheck the same GUID, appearance, statistics, attachments, dialogue, unique items and ownership, merchant stock and services, faction, hostility and follower eligibility. Repeat death and resurrection, inspecting subsequent corpse visibility and interaction. Change areas and load from a fresh process at each important transition.
* **Quest consequences.** Compare a giver's death botch with explicit resurrection handlers. [SCR action 119](QUEST_COVERAGE.md#priorities-for-the-active-queue) appears in S2408 for 1042 and S3090 for 1113. Verify their exact guards, journal and global state against CE and the installed data. Do not infer universal unbotching or undo irreversible decisions. Check repeated death callbacks and guard against duplicate XP, currency, reputation and Fate Points. Track blessing and curse identities, modifiers and timestamps.

Use CE event paths, winning UAP placements, DLG and SCR resources, and matched native original-game comparisons for unresolved behavior. M160 records the scope only.

### MAG-001 — Spell interactions with combat, party and environmental systems

- **Priority** P1. **Status** Open for full M77-R acceptance.
- The interpreter reads all 80 original programs. Living targets, resistance, health and fatigue, movement, temporary effects, summons, forms and dispel use session-owned state. Combat consumes fear, hostility, paralysis and control flags. Controlled actors and summons select nearby hostile participants. Unarmed strikes use the current form and applicable equipment bonuses. Active summoned creatures accompany the caster through map transitions. Familiar retains its generated identity and installed aptitude-selected form. Spell maintenance, control bindings and NPC recruitment retain their respective lifetimes.
- Damage to carried and loose items has a persistent structural-damage field. Disintegrate can damage or destroy a portable item. Damaging spells now reach eligible structural objects through the shared destruction transaction. The player renderer reads sinkable terrain and the water-walking flag set by Body of Air and Body of Water. Native shore transitions, NPC wading and water shadows remain unverified. Detect Traps bypasses the passive Spot Trap roll on approach or use. Player transformations store or drop worn gear according to available backpack space and re-equip previously worn items still carried. For authored NPCs, the combat resolver reads equipped armor and resistance. Full NPC loadout restoration after a transformation and selection of spell devices still need coverage. Recruited actors can equip a better usable weapon and consume its ammunition.
- Spell-specific results from the native input checks, including maintained state and renderer provenance, are available in the local M77-R visual captures. Representative casts covered every college. The original gate still resists Unlocking Cantrip at aptitude 10 and opens at 20 for ten fatigue each. A controlled summon and the player each receive one Regenerate binding, with its caster EyeCandy on the player.
- **MAG-003 — Teleportation · M106 corrected in headless tests, native acceptance pending.** The UI previously opened the map at spell selection, before casting began. Closing the map then cancelled the queued cast even after a valid marker selection. Teleportation now plays the installed caster effect (entry 40, action frame 14 of 15). The spell's Begin components start effect 42 and open the destination picker. An eligible marker release commits one ordinary map transition. Cancelling the picker leaves the party at the origin after the cast.
  - **Vanilla reference.** In the player's capture set `20261203-091636`, frames 0008–0010 show the learned Teleportation spell on the hotbar, the purple caster effect and then the picker. Frames 0016–0018 show the Ancient Temple selection and party arrival. Fatigue changes from 697 at selection to 672 on arrival. The second cast changes fatigue from 672 in frame 0022 to 647 in frame 0023 as the picker opens. CE's eligible marker callback charges the player spell again on arrival. A scroll supplies its own spell and incurs neither player charge.
  - **Arcanum-RS native check.** From an unrestricted area, cast Teleportation, capture the effect before the map opens, then select a different discovered location. Record the origin, selected marker and arrival. Repeat with Escape to check the cancelled journey and scroll count.
  - **Blocked travel.** In Fal'kins Maze the installed AntiTeleport rules block both Teleportation and Exiting. CE checks Teleportation at invocation, before the caster animation or fatigue charge. Exiting checks during its Movement component. Either attempted item use consumes one scroll and leaves the party in place with feedback.
- **MAG-004 — Entangle allows movement toward an object · P2 · [Resolved in M150](#m150-entangled-approaches).** Ground clicks held the player in place but Use could walk to a passage or chest. Both spell and trap effects now prevent automatic movement while preserving actions within reach.
- **MAG-006 — Existing summons replay their arrival animation · P2 · Open, native observation.** Cast Summon Familiar, then Hellgate. The familiar replays the summoning ground animation when the demon appears. Cast Hellgate again and both earlier summons replay it. Drinking a fatigue potion with summons present also reproduced the replay.
  - The arrival animation should play once beneath each new summon. Existing summons should keep their authored persistent effects, and the potion should retain its own presentation. Possible causes to investigate include EyeCandy ownership and lifetime, rebuilding a summoned actor from active spell state, or refreshing actor presentation after inventory or vital changes. The cause remains unverified.

#### M150 entangled approaches

**First divergence.** CE queues Use in `intgame.c`. In `anim.c`, `AG_USE_OBJECT` and `AG_USE_CONTAINER` check reach and obstruction (`sub_425130`, `sub_425840`) before requesting `AG_MOVE_NEAR_OBJ`. That approach, ground movement and `AG_MOVE_NEAR_OBJ_COMBAT` all reach `sub_425BF0`, which rejects `OSF_ENTANGLED` before path creation. Attacks in range and spell casting have separate action checks. Applying the flag interrupts movement goals in `magictech_component_obj_flag`.

In Rust, ground orders already rejected movement in `plan_route`. Use went directly through `approach_adjacent` to pathfinding, installed the route and queued `pending_use`. Before the fix, the post-combat chest at (96,115) planned an approach to (97,115) and committed (104,108) → (103,109) with the flag still set. The shared check now allows a valid zero-step Use and rejects the approach before pathfinding. Applying Entangle also drops a pending walk, unfinished stride, door continuation or associated Use. Expiry requires a fresh order. Combat already checked approaches separately from attacks and now uses the same predicate.

**Player checkpoints.** The four originals are Raethrys Telvanni in Tarant, P. Schuyler & Sons level 2 (map 5003), hour 447. Tests use copies. The last name below is the on-disk spelling of the requested `entanglepostcombat2`.

| Save name | Tile | Game second | State on load |
|---|---|---:|---|
| `entangle?` | (107,99) | 1609872 | Out of combat, no binding. The floor trap at (104,108) is armed. |
| `entangleindeed` | (104,108) | 1609907 | Fast turn-based, round 1, enemy turn, 6 AP. Trap triggered, two ticks left. |
| `entanglepostcombat` | (104,108) | 1609926 | Combat ended, two ticks left. Both the chest and passage need movement. About 17.5 unpaused seconds remain. |
| `entangleposcombat2` | (96,111) | 1610019 | Combat ended, one tick left. Passage (95,111) to map 5004 is in reach, chest (96,115) still requires movement. About 6 seconds remain. |

The three active saves share the same spent trap, origin (104,108), spell 51, effect 62 and player flag `0x01000000`. The binding began at 1609906, ticks at 1609986 and expires at 1610066. The final tile is also the destination of a legal approach from the earlier save after expiry. The saves do not record the click that got the player there.

**Installed traps.** CE `trap.c` reads trap flags from the Use SCR and the spell from the high byte of its placed counters. The [campaign scan](../src/content/world/inventory/traps.rs) checked winning sector records and mobile containers, including inherited Use fields, for SCR 30000–30006. Across 1,663 sectors and 906 containers it found four placements, all floor prototype 26020 in sector 67108865 with SCR 30000 and counters `[0,0,0,51]`.

| Map | Record and tile |
|---|---|
| 5003 · P. Schuyler & Sons, level 2 | 237 (104,108), 246 (105,110), 252 (106,112) |
| 5014 · Cave of the Bangellian Scourge | 47 (67,67) |

No such placement appeared at the Crash Site on map 5000 or in Crash Site Cave (5078). The magickal chest at (92999,82591) has no Use SCR. This scan covers authored placements, excluding spells added dynamically by scripts.

**Headless evidence.** The [regressions](../src/content/world/interaction/tests/entangle.rs) walked from `entangle?` onto record 237, triggering the installed `Arcanum2.dat` magical trap (SCR flags 6). The installed `rules/spelllist.mes` entries 3550–3559 apply and clear the movement flag. Entangle excludes self, so the spell control gives Virgil Reflection Shield and casts learned Entangle at him. The resulting player binding survives reload and allows Shield of Protection. The door control applies the effect during a stride and again while waiting to cross. Rejected attacks spent no AP. An adjacent attack spent AP without moving.

**Native acceptance passed.** The player confirmed M150 and merged it. The isolated eight-slot store remains available for regression checks. The four `M150` controls are derived test setups.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m150-playtest" \
  ./target/release/arcanum-rs play --windowed --ui classic --no-rpc \
  --load-slot 000000000000000018f17a96706556a200093dc400000000
```

1. In `entanglepostcombat`, try open ground, the passage and the chest. Expect no step and no remote Use. Let Entangle expire. Nothing should resume until a fresh click. Retry and cancel an approach.
2. In `entangleposcombat2`, immediately use the adjacent passage. In `M150 Chest` (moved beside the chest), open it in place. In `M150 Door` (Bates Mansion), try the door before and after expiry.
3. In `entangleindeed`, wait for the PC turn and attack a distant foe. Expect no advance or movement AP. In `M150 Melee` (PC placed beside a foe), attack in place.
4. In `M150 Reflected Entangle`, cast a valid stationary spell and check movement before and after expiry. Save to a new slot while bound and reload to check the remaining duration.

### DLG-001 — Dialogue requires unimplemented script and game state

- M105 audited all 142 CE actions and 53 conditions across 2,426 installed scripts. The [SCR coverage report](SCR_COVERAGE.md) lists opcode frequencies, runtime restrictions and deferred dependencies, including the bank safe (SH-007) and teller (SH-006).
- **Priority:** P2 | **Status:** Deferred
- The initial SCR instruction subset and DLG script-state effects are
  implemented. Unsupported instructions, mixed effects, implicit exit
  handlers, and alternate dialogue overrides still need their original
  gameplay dependencies. The Bates house guards use equipment and combat
  checks and floating lines.
- Direct quest state and signed reputation conditions are implemented. Generated quest responses and encounter checks require broader gameplay support. Party presence, waiting and membership checks use the saved leader relationships. Skill, training and alignment conditions read the acting character.
  Initial reaction includes the player's matching reputation effects for the NPC's origin and faction.
  Authored reaction changes and previous meetings persist in the NPC account and script state. Live AI reaction changes remain pending.
- Some greetings and response directives need class-, race-, quest- or
  service-specific dialogue. Companion recruitment uses the installed join and refusal branches where supported. [DLG-013](#p-schuyler--sons) tracks native replay of the alignment refusal. Scriptless NPCs have no conversation panel.
- The Wise Woman's previously disabled identification response now opens her service through the authored `ii` directive. TRADE-001 tracks verification.
- **DLG-008 — Bates Mansion entrance guard dialogue, Tarant · P1 · Needs reproduction.** In the post-M99 native campaign, the player explored P. Schuyler & Sons, read the telegram recovered from a cabinet, then went to request an audience with Gilbert Bates. Trying to speak to the human guard at the mansion entrance opened no dialogue. The player believes this was the captain. The actor's identity and the prerequisites for an audience remain unverified.
  - **Technologist campaign.** The player successfully initiated conversation with the mansion guard and progressed past this point. This verifies dialogue initiation for that encounter. The earlier failure and other guard dialogue branches remain unverified in this campaign.
  - Identify the selected placed actor and its effective dialogue attachment. The installed resources include separate captain (`01060captbatesguard.scr`) and house guard (`01160bateshouseguarddialog.scr`) scripts. Compare the campaign's quest flags and talk eligibility with the original conditions in CE and the attached SCR/DLG. Trace the talk request from target selection through dialogue activation, and record any rejected script operation and statement.
  - M105 verified Gilbert Bates's own clothing, spell and quest-dependent entry checks in SCR 1047. The captain's group loop and visibility checks and the house guard's group-equipment predicate remain dependencies for the entrance.
  - The [22 December interior encounter](#bates-mansion-guards) identifies S1160. The earlier entrance guard's identity remains unknown.

### DLG-006 — Conversation-ending line appears in the lower HUD

- **P2 · Closed in M158 · Native acceptance passed on 17 December 2026.** The player confirmed that closing speech stays above the NPC after the response panel closes. In M127 and after M154, RS sent floating greetings and deferred closing speech to the lower HUD. Following CE, the [caption](DIALOGUE.md#speech-lifetime) now follows the speaker for six seconds independently of the recording. The [Magnus checkpoint](SAVEGAMES.md#m158-native-checkpoints) exercises line 277 with recording 54 as combat starts.
- **Technologist campaign.** In Shrouded Hills, the player initiated dialogue with Radcliffe and saw his final line in the lower HUD information area. DLG-003 tracks his approach separately.

### DLG-011 — Long NPC speech ends mid-sentence

- **P2 · Closed in M158 · Native acceptance passed on 17 December 2026.** The player confirmed complete dialogue visibility, adaptive dimensions and overflow scrolling. Scrolling the text leaves the camera unchanged.
- **Original evidence.** The RS captures cut Raven's Silver Lady warning at “what you wish to know, and” while her voice continued, the second passage at “because of” and the clerk's Terwilliger passage at “Oh”. The supplied 800×600 UAP capture shows the complete warning ending “come and find me...” above Raven without a More button.
- **Cause.** The DLG and HUD strings were complete. CE's 200 × 200 content rectangle survived as a Classic wrap width and a height cap on the visible slice. Existing scroll had no visible cue. At 1280×720 with Readable Classic (IM Fell English, dialogue/speech/responses 15 logical px), the two Raven passages measured 261 px tall and the clerk's 221 px at width 200. All three fit at 479 × 101 logical px with [adaptive wrapping](DIALOGUE.md#adaptive-dialogue-layout). The saved UI/HUD/inventory settings are 175/125/150%. The shared UI scale takes precedence and is fitted to the window. Inventory scale does not govern speech.
- **[Regression checkpoints](SAVEGAMES.md#m158-native-checkpoints).** Both Raven passages and the Hall of Records clerk remain available with Original Classic, Readable Classic and a separate oversized typography profile for forced overflow.

### DLG-007 — King Praetor’s dialogue entry in Dernholm Castle

- **Resolved for the tested entry · Native acceptance after M105.** The player reached King Praetor in Dernholm Castle, opened his original dialogue and accepted his quest.
- **Earlier failure and regression evidence.** Action 18 previously stopped `scr/01000praetor.scr` from `Arcanum5.dat` at statement 1 because dialogue lacked the speaker’s vicinity list. M105 restored the named-follower check and the PC condition, clothing, quest and reaction branches. Headless talk reached the placed king’s authored refusal and greeting across save/load. Other action 18 contexts, later item and reaction callbacks, and completion of Praetor’s quest remain outside this native check. [SCR coverage report](SCR_COVERAGE.md)

### NPC-007 — Torian Kel's skeleton starts hostile in the Ancient Temple

- **P1 · Open · Campaign compatibility.** The player reports that in vanilla, Torian Kel's skeleton is initially neutral and can be spoken to. He asks for Dragon Blood from the Dungeon of the Dragon Pool. Using it on him restores his body and opens the path to recruitment. In the native M107 playtest the skeleton started hostile, blocking the first conversation. The player reports the same failure in upstream CE.
- **Placed actor.** In the installed `Arcanum.dat`, the Temple of the Derian Ka (map 5065) places the “Crumbling Skeleton” at (325, 368), object name 6697, prototype 28460. The loose prototype has kill-on-sight, wandering and mute set. The placed MOB replaces the NPC flags with `0x2` (day waypoints) and the critter flags with `0x04008004` (undead, monster, fatigue-immune). Its object flags are `0x4030`. It inherits faction 19, AI packet 19 and base reaction 50. Its initial state has no fighting flag, combat focus or last attacker. Packet 19 has a hostility reaction threshold of 0.
- **Authored quest path.** The placement attaches SCR 1653 to Dialogue and 2539 to Taking Damage. SCR 1653 opens DLG 1653 at line 1 on first contact or line 24 when the PC carries item name 3619. Line 17 gives directions and reveals map marker 55. The winning Dragon Pool Blood Use script (2545, `Arcanum5.dat`) checks for target name 6697 and sets global flag 2559. A second actor (prototype 17088) starts switched off at the same tile. Its heartbeat 2547 uses that flag to reveal it. DLG 1661 lines 130–131 offer recruitment.
- **First transition to verify.** Arcanum-RS reads the placed NPC flags, but `scan_combat` can enlist an actor when a hostile of the same faction is already fighting. Upstream CE checks Will KOS, faction, reaction and alignment, and separately checks whether to protect a faction member. The skeleton has no placed Will KOS script. Compare first approach in matching vanilla, CE and Rust saves, first with the room quiet and then with a nearby undead opponent engaged. Record who starts combat, the skeleton's first target and whether dialogue line 1 opens. The cause of the divergence remains unverified. [Upstream CE hostility and protection checks](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/ai.c#L3423-L3521)

### Campaign playtest — direct travel to the Void

The early observations came from a `coc` visit with unknown campaign prerequisites. The M134 findings below come from a campaign that reached the Void through the Ring of Brodgar.

- **UI-024 — Arronax's displayed name · P2 · Open, native confirmation.** The player could interact with Arronax in prison, but his displayed name was “NPC”. The M134 windowed replay at (351,331) also opened DLG 1116, line 1, with speaker `NPC`. UI-023 tracks this presentation symptom for other named characters. The cause for Arronax and the corresponding vanilla name at first greeting still need verification.
- **NPC-008 — Creatures near Arronax's gate · Original placements accounted for in M134.** The prison approach contains placed Slaver Araya and Araya Slaves. Raethrys encountered them there. Inside, both Dark Champions (prototype 28427) and Warven (Spirit Snake, 27383) were present. The guard at (354,347) opened DLG 1112 through proximity heartbeat 3081 and admitted the party. Warven's placement at (358,349) carries DLG 2630 and heartbeat 2632. The prison interior has no generator for a Bludgeoner or a Slitherer. The exterior Bludgeoner (28431) is on the fortress island at (1063,841) and carries the Void Ring. The earlier report of a Slitherer patrolling outside the prison has no matching placement in the installed approach.
- **WORLD-008 — Kerghan's fortress entrance · P1 · Resolved in M135, native acceptance passed.** The player entered the fortress, traversed its interior and reached Kerghan’s chamber through ordinary gameplay. The first native screenshot shows Kerghan giving his opening greeting. The player accepted his appearance, the chamber and its lighting, then advanced through multiple responses. QUEST-025 records the later dialogue blocker.
  - **Baseline.** On the unmodified windowed release, Use approached the passage from **kherganscastleprekillingguards** and reached the same SCR 2644 action-18 fault as **kherganscastlenotaccessible**. The player had reported no visible HUD feedback. The RPC diagnostic recorded the fault at (1052,871).
  - **Closed passage.** The installed object-name table calls 6720 “Kerghan's Guard” and 6675 “Dark Champion”. Both placed MOBs inherit 6675 from prototype 28427. SCR 2644 compares 6720, so completing its vicinity loop leaves the party outside. The north guard has Dialog 1111 and can be addressed directly. [Original admission conditions](ORIGINAL_TRANSITIONS.md#kerghans-fortress)
  - **Missed deaths in the older save.** On the unmodified release normal attacks dispatched SCR 2972 on each victim and each invocation rejected action 5, statement 2. In **kherganscastlenotaccessible** both identified guards are dead and decayed, the pending deaths list is empty, variable 1091 is zero and flag 2718 is clear. The entrance cannot reconstruct the counter from the corpses. Continuing from the pre-combat slot lets the original attachments award admission. [SCR transaction and resource precedence](SCR_COVERAGE.md#m135-fortress-admission-and-encounter-tile)
  - **Vulkan RPC and installed tests.** Raethrys and Virgil defeated both guards, entered, returned to the Void, re-entered, crossed the four interior jumps and reached DLG 1105 line 1. The pre-encounter checkpoint reproduced the opening in a fresh windowed release process. An installed-data test exercised the alternative permission greeting with its evil-path prerequisite. [Four isolated checkpoints](ORIGINAL_TRANSITIONS.md#kerghans-fortress)

- **QUEST-025 — Kerghan’s cinematic and dialogue continuation · P1 · Resolved in M136, native acceptance passed.** The player confirmed that “Then what? What is it you want?” plays Kerghan’s cinematic and that opposing him in the resumed conversation reaches his hostile farewell. On the M135 windowed release, the same route from **b4khergan** (step onto (428,112), then choose replies 4, 47, 80, 85, 89, 93 and 98) reproduced `unresolved script action 81 at statement 101` with no writes committed.
  - Row 100 requested movie 6. Row 101 could not call the speaker's own Dialog attachment at row 103. After the fix, the movie returns to Kerghan at line 117. Raethrys’s next reply calls Virgil's original encounter SCR, which returns her to Kerghan at line 129. She can ask about his motives and argue with him up to the confrontation choice. QUEST-011 remains open. Cynthia's installed SCR 1352 has no action 81 at row 12, so her original fault still needs its calling resource identified. [Script chain and movie binding](SCR_COVERAGE.md#m136-kerghans-cinematic)
  - **M136 reference save.** The save was found in the isolated M135 store. The ordinary campaign store had no slot named **b4khergan**. The verified byte-identical copy is `$HOME/.local/share/arcanum-rs/regression-fixtures/m136-playtest/arcanum-rs/saves/000000000000000018f0213b020175190003db0200000001.ars`. Slot ID `000000000000000018f0213b020175190003db0200000001`. Source and copy SHA-256 `48c270d0215ba40fdce992ce64bbe5e52815bf103a5ff92346951e99fe222bae`.
  - **Verification methods.** The Vulkan RPC replay observed natural playback through the final frame, return to voiced line 117 and entry into round one. A fresh release process reloaded the confrontation checkpoint with Raethrys, Virgil and the existing summon. Installed Rust tests exercised natural completion, Escape dismissal, exactly-once continuation and checkpoint persistence. [Checkpoint IDs and launch command](ORIGINAL_TRANSITIONS.md#kerghans-conversation) · [Player findings beyond the farewell](#kerghan-confrontation-follow-up)
- **Fortress scenery appearance · P2 · Open.** An installed world scan of all 30 map 5072 sectors decoded every object list and prepared all 83 resident mobile rasters. It reported 42 rejected scenery appearances across three sectors. One example is prototype 4046, record 9 at (440,66), with blend flags 64 and object flags `0x500c30`. The specific visual difference from vanilla still needs a matching screenshot.
- **QUEST-024 — Arronax retains his prison visual and invulnerability after release · P2 · Closed in M140, native acceptance passed.** Warven's death set flag 2091, but Arronax's Heartbeat 1179 could not execute action 57 at statement 2. Weapon targeting also read the original MOB protection after the script changed it. The heartbeat now toggles that actor’s live protection, plays the end effect on him and switches off the named bubble scenery. The change survives reload. Raethrys can talk to him or attack. A lethal hit reaches Dying 1637 and records his death for Kerghan. [Release sequence and resource identifiers](ORIGINAL_TRANSITIONS.md#arronaxs-release)
  - **Reproduction save.** Reported as `arronaxinvicible`, displayed in Load Game as **arronax invicible** in the isolated `m139-playtest` store. Slot `000000000000000018f06e4eb83035230005825b00000001`, SHA-256 `c6d92a3c9d318d1246bb6ec2c6b56d9b285bf8b0a4cea7535649edfcd55efb81`. The earlier **releasingarronax** fixture is listed below.
  - **Original quest boundary.** Flag 2043 records Arronax's death. With the other objectives outstanding, Raethrys retains quest 1031 as accepted. UI-024 separately tracks his displayed name.
- **INV-010 — Kryggird's Falchion pickup · Resolved in M138.** The player collected the original Falchion from its altar and equipped it in native gameplay. InsertItem SCR 1239 previously lacked the nearby scenery list for action 18 at row 1. From **falchiion**, approach (390,327), make room in the backpack and transfer the weapon. The installed regression also verified the switch on scenery record `335544326:74`, the blade’s identity after reload and its lethal strike on the shell. [Falchion and shell scripts](ORIGINAL_TRANSITIONS.md#kerghans-shell-and-endings)

The four M135 reference slots were copied from `m134-playtest` to `$HOME/.local/share/arcanum-rs/regression-fixtures/m135-playtest/arcanum-rs/saves/`. Each copy matched its original byte for byte.

| Save menu name | Slot ID | SHA-256 |
|---|---|---|
| kherganscastleprekillingguards | `000000000000000018f01ad6ab5a287000038af400000000` | `b04770a6e31aeae47ede09ba5f276c015f5d9bd377cd70b018c9f7f384498908` |
| kherganscastlenotaccessible | `000000000000000018f01a219db259e70003889200000001` | `a9ff78fa8a6644e50cacd7e69ea26eb8d126bae61d88595d1931f87f3528672d` |
| releasingarronax | `000000000000000018f01a06982ac5d60003889200000000` | `526978b641d52582062fc2d4aee18e157c5ffd01aa85344361d14256fd0c6380` |
| falchiion | `000000000000000018f01a59e99db6800003889200000002` | `5f1badc371fe7dd474642fb51654641f5ab29413644ba42abb5725e256c30477` |

### Kerghan confrontation follow-up

The player tested both choices from **M136 - Portal to Kerghan** with Raethrys’s saved party. M136 restored the cinematic and resumed conversation. M137 passed native acceptance through Kerghan’s first attack on refusal and his task explanation on joining. [Dialogue route and isolated checkpoints](ORIGINAL_TRANSITIONS.md#kerghans-conversation)

- **COMBAT-011 — Kerghan stays in his original form and never visibly attacks · P1 · Resolved in M137.** From the portal save, oppose Kerghan at line 165 (reply 168) and let his turn run. The M136 engine skipped Enter Combat SCR 2794. The player confirmed the visible transformation into the dragon and his attack in M137. The installed regression resolved a five-AP miss against Virgil and restored the dragon in a fresh process. [Original trigger and playtest route](ORIGINAL_TRANSITIONS.md#kerghans-confrontation)
- **QUEST-026 — Accepting Kerghan’s offer blocks the join consequence · P1 · Resolved in M137.** Choosing “Your offer is tempting. Yes, I will join you...” previously produced `unresolved script action 22 at statement 68 at statement 53`. SCR 1105 row 53 calls SCR 2719, whose row 68 disbands Virgil. The player confirmed that he leaves, turns hostile and Kerghan continues through his task explanation. The installed regression reached DLG 336 and verified allegiance and possessions after a fresh-process reload. [Companion conditions and continuation](ORIGINAL_TRANSITIONS.md#kerghans-confrontation)
- **QUEST-027 — Vendigroth Device · Fixed in M138.** The player confirmed original ending cinematics play in native gameplay. In the installed replay, inventory targeting through local RPC and use from a hotkey reached the Device’s death cinematic on shell name 6711. Headless playback covered movies 3 and 5 to their natural ends and through Escape, reload at the handoff, one ending request and six recorded slides. Early use requests a floating line on Raethrys through action 23. [Movie and slide chain](ORIGINAL_TRANSITIONS.md#kerghans-shell-and-endings)
- **COMBAT-012 — Dragon damage and Disintegrate · P1 · M138 native acceptance pending.** The attached dragon's HP read failed in Taking Damage SCR 3087 and vetoed normal hits. Disintegrate also omitted the prototype's spell exclusion. The installed replay damaged the replacement dragon with a weapon and Harm, reached the shell on a subsequent hit from at most 50 HP, and restored the dragon after the shell healed past 720 HP. [Protection and regeneration](ORIGINAL_TRANSITIONS.md#kerghans-shell-and-endings)
- **QUEST-028 — Void Ring handoff · P1 · Fixed in installed replay.** SCR 1105 row 68 lacked action 66. Reply 362 now gives Raethrys one serialized prototype 8298 in her campaign backpack and opens DLG 364. Reply 385 accepts quest 1031, and Virgil stays hostile after restart. M139 native acceptance confirmed the ring can be equipped and used from the task checkpoint. [Joining dialogue](ORIGINAL_TRANSITIONS.md#kerghans-shell-and-endings)

### M141 native playtest

**QUEST-029 · P1 · Resolved in M141, native acceptance passed.** The player accepted Kerghan’s alternative ending. Both return saves reached SCR 1105 statement 94 with Arronax dead in Kerghan's chamber. The dialogue invocation supplied nearby actor identities but lacked their current health for condition 22. The shared interpreter now reads the selected actor's health. In the installed replay the incomplete report kept quest 1031 accepted and produced line 410. The completed report awarded 13,800 XP once and restored with the quest completed and one ending request. [Return branches, ending and launch commands](ORIGINAL_TRANSITIONS.md#reporting-the-assassinations-to-kerghan)

**Arronax/Kerghan companion dialogue loop · Withdrawn.** The player identified the earlier observation as mistaken. There is no outstanding loop report from this playtest.

**COMBAT-013 / MOVE-003 · P2 · M143 implemented, native acceptance pending.** M78 selected and released its nonlethal fall only while iterating encounter participants. Both Void checkpoints have an empty encounter roster. A ground order checked incapacity at issue time, and ordinary route cancellation left the current stride running. The renderer could therefore draw the held fall at a moving player's anchor. Leaving the map cleared the pose table. M108's death regression checked fatigue, recovery and survival without exercising that live animation and stride sequence.

M143 uses the existing directional motion table for fatigue falls and get-up. Loss of consciousness interrupts the route and unfinished stride at the last committed tile. It preserves facing, holds the final fall frame and releases the get-up clip to the actor's ordinary idle and gait. Save snapshots carry the phase of a nonlethal fall or rise. A restored unconscious player from an older slot holds the prone frame. CE requests knockdown on the threshold crossing and get-up on recovery. [CE fatigue setter](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/critter.c#L475) · [CE recovery event](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/critter.c#L1331) · [Shared actor presentation](../src/content/world/inventory/combat/presentation.rs)

**Intentional compatibility exception.** CE's `item_ui_activate` and `item_ui_apply` reject unconscious users. M143 permits a living player incapacitated solely by fatigue to use a carried fatigue restorative on themselves outside an encounter. Light Fatigue Restore uses SCR 30282, which also handles other kinds of potion. The backpack and hotkey paths validate the selected item's actual recovery effect before committing the original transaction. A dose that leaves fatigue at or below zero is spent and the actor stays down. [CE item UI](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/ui/item_ui.c#L71) · [Backpack Use](../src/content/world/inventory/casting/consumable.rs)

**Headless evidence.** In the copied pre-collapse slot, Fireflash at tile (1053, 872) changed fatigue from 2 to −5 without starting combat. The stride stopped on its committed tile. Natural recovery selected get-up and the first same-area walk used the player's walking asset. The copied unconscious slot restored prone at 0 fatigue. One Light Fatigue Restore raised it to 30. Reloads covered the held pose, frame 1 of get-up, and ordinary movement after recovery. The Wheel Clan road encounter exercised the scripted fall and rise on both the player and a follower.

The installed turn-based fixture verified turn handoff at zero fatigue and rejection of the same potion during combat. Outside combat, both partial restoration and an aptitude failure spent exactly one dose while leaving the player unconscious. Formatting, strict Clippy, both portable suites (341 default and 388 windowed), 36 installed integration tests, 13 targeted gameplay and animation tests, and both optimized Linux builds passed.

**Separate baseline · P2.** The installed Wheel Clan map-approach and solo dialogue tests stop before fatigue is applied. The map-approach heartbeat (SCR 3050) reports “Dialogue actor unavailable” at (61050, 42562). The solo fixture has no conversation at its first reply. Both failed identically on the pre-M143 test binary with the same installed data. The road-encounter variant reaches the fatigue statements.

**Player acceptance.** Launch the optimized windowed build with the isolated M143 store.

```sh
cd "$HOME/Work/arcanum-rs"
export XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m143-replay"
./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --load-slot 000000000000000018f0e04e0448d1540006828500000001
```

To start directly at the potion check, close the first instance and run this in the same shell.

```sh
./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --load-slot 000000000000000018f0e0493b4ae3c00006828500000000
```

In **pre unconscious, cast fire flash**, cast Fireflash near a defeated actor. Watch Raethrys fall, click a walk destination while down, then wait for positive fatigue and watch her stand. Walk in the same area. Repeat from **unconscious no animaton** using the Load menu. Open the backpack and drag **Light Fatigue Restore** onto **Use**. Check the fatigue gain, the loss of one dose and the first ordinary walk. Save into new slots while down and after getting up, then reload each. Capture the fall, held pose, rise and first walking step with the fatigue bar visible. Matching vanilla frames for natural recovery and an observation of whether the sprite moved between clicks are the outstanding presentation evidence. [Void save replays](../src/content/world/interaction/tests/fatigue.rs) · [Wheel Clan scripted fatigue](../src/content/world/interaction/tests/wheel.rs)

**NPC-014 · P2 · Resolved in M154, native acceptance passed.** The player reported variable corpse appearances across UAP reloads and chose consistent disappearance for new Dark Champion, Berserker and Bludgeoner deaths in RS. The two M141 aftermath saves and the Bludgeoner pre-death save document the original observation. [M154 verification](#m154-spectral-death-compatibility)

The original files are in `$HOME/.local/share/arcanum-rs/regression-fixtures/m140-playtest/arcanum-rs/saves/`. Hashes cover the entire `.ars` file.

| Player-assigned name | Slot ID | SHA-256 |
|---|---|---|
| kherganafterkillingthebanished | `000000000000000018f0e101f2edd9b8000682850000000a` | `8e555eb1f103bd02187f64fdaac156f1a706e7b895ce3d48ce1758c03c4538a0` |
| talking with khergan after killing arronax | `000000000000000018f0e0afdc0ddaaa0006828500000006` | `8d4ea5ec3fc19289407b524a0e9154dcec29e18c51684f554915e33f296fadef` |
| pre unconscious, cast fire flash | `000000000000000018f0e04e0448d1540006828500000001` | `e93f85acfb39b1d8db3bbc2ca0d3d2033e1a3a96f5d4f458a227f38dd9cfdfab` |
| unconscious no animaton | `000000000000000018f0e0493b4ae3c00006828500000000` | `8aafb35250b00c8debc722fb780263e21b33c109bd771ffc3e7e6f2837a96efd` |
| berserker bodies persisting | `000000000000000018f0e0714bf4873f0006828500000003` | `3efc9e9d78f91e61d945b87dcc19237c7b3645ee1927fa958e64c75999211c0c` |
| dark champion bodies persisting | `000000000000000018f0e0557248c3780006828500000002` | `de405cdbeb22e197b3c92d75e5582d77b85ed3f47ea51b1c44b0c6e92baa3b1c` |
| bludgeoner bodies persisting pre death - cast fireflash | `000000000000000018f0e08351c66f5f0006828500000004` | `8a233a5a84c5517d298cab4eb4d28143650f1d5cdab4fef25c7992fe89f695d1` |

### M154 spectral death compatibility

**NPC-014 · Native acceptance passed.** The maintainer accepted M154 and explicitly chose to keep Harm’s fall-down animation. In the Bludgeoner replay, the full 14-frame fall plays before the actor disappears.

**Deliberate RS presentation choice.** The player first saw Bludgeoners disappear visually after Fireflash and remain visible after Harm and melee. Fireflash left partially disintegrated Dark Knights. Repeated UAP loads of the same encounter produced different appearances. Neither the winning ART nor the reference code establishes general removal. RS now removes newly killed Dark Champions, Berserkers and Bludgeoners after their ordinary death animation. Disintegrate retains its own effect and destruction callback. The rule leaves existing saved bodies on their original decay schedule. [Winning resources, CE, executable and RS behavior](ORIGINAL_TRANSITIONS.md#castle-deaths)

**Sound.** RS selected the normal death sound when missing head or leg artwork resolved to the fall-down clip. The original selects the gruesome sound from the requested animation. M154 corrects this shared choice. Both sound IDs use the same WAV for these three actors. Disintegrate now emits the death cue once at lethal impact alongside its spell effect.

**Save evidence.** The three original M141 files and their isolated copies matched the SHA-256 values above. At (551,95) the Dark Champion save restored four bodies. At (410,124) the Berserker save restored six. The Bludgeoner save at (400,111) starts with two living opponents. For fresh Dark Champion and Berserker encounters the [installed tests](../src/content/world/interaction/tests/spectral.rs) took a copy of **M135 - Fortress entrance accessible** directly to the respective rooms on map 5072. All three prepared encounters use the player's Fireflash hotkey. Each **before Fireflash** slot follows one nonlethal cast.

**Headless verification.** All three Fireflash encounters used the 29-frame torso death and queued sound 342 once per kill. A save at frame 10 resumed there and ran through frame 28. Harm, melee and the arrow impact used the 14-frame fall and sound 341. Disintegrate used the spell effect and creature sound 342. Removal left no actor, pose, hover, interaction, attack target or collision after reload and sector reactivation. XP and death audio did not repeat. A final Fireflash killed the remaining Bludgeoner and ended combat. Controls cover the Ogre Bandit, Schuyler undead, Ristezze, the bridge quest, the fortress guards, M138 suppression and ordinary decay across restart and inactive sectors. The [in-memory mixer test](../src/viewer/audio.rs) checks output beyond the fall and separate normal and gruesome human samples.

**Validation.** All 20 focused installed checks passed across the runs, along with the installed mixer test, formatting, strict Clippy, both portable suites (350 default, 399 windowed) and both optimized Linux builds. The first ranged setup ran out of pack space and the late-game zombie had already died. The reruns used the isolated equipment swap and a fresh Schuyler scene. For M154 headless reruns use `XDG_DATA_HOME=$HOME/.local/share/arcanum-rs/regression-fixtures/m154-replay`, `ARCANUM_GAME_DIR=$HOME/Work/arcanum-ce-test` and `cargo test --locked --release --lib installed_m154_ -- --ignored --test-threads=2`. Setting `ARCANUM_M154_EXPORT=1` also writes new checkpoints in that replay store.

**Native regression replay.** Use Easy difficulty and fast turn-based combat. The launch command opens the Bludgeoner Fireflash checkpoint. Load the other isolated checkpoints from the same window.

```sh
cd "$HOME/Work/arcanum-rs"
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m154-uap" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --follow --no-rpc \
  --load-slot 000000000000000018f1c3b1798ac068000acc5e00000009
```

| M154 encounter | Before | After | Action |
|---|---|---|---|
| Bludgeoner, Fireflash | `000000000000000018f1c3b1798ac068000acc5e00000009` | `000000000000000018f1c3b17a50d735000acc5e0000000a` | **2** at (401,111) between the enemies. Repeat to finish the survivor. |
| Dark Champion, Fireflash | `000000000000000018f1c3b79bb16efb000acc5e00000011` | `000000000000000018f1c3b79c481e04000acc5e00000012` | **2** at (544,90), three tiles from Raethrys. |
| Berserker, Fireflash | `000000000000000018f1c3b0fdd18daf000acc5e00000007` | `000000000000000018f1c3b0feaea162000acc5e00000008` | **2** at (392,125), three tiles from Raethrys. Expect two kills. |
| Bludgeoner, Harm | `000000000000000018f1c3bf18cca368000acc5e0000001b` | `000000000000000018f1c3bf195990e0000acc5e0000001c` | **1** on (401,110). |
| Bludgeoner, melee | `000000000000000018f1c3bf3eb1cfe1000acc5e0000001d` | `000000000000000018f1c3bf3f75b17d000acc5e0000001e` | Attack (401,110) with the equipped staff. |
| Bludgeoner, ranged | `000000000000000018f1c4331a8ff882000ad0c700000005` | `000000000000000018f1c43323900478000ad0c700000006` | Shoot (401,110) with the equipped Short Bow. |
| Bludgeoner, Disintegrate | `000000000000000018f1c3b7d283f5af000acc5e00000013` | `000000000000000018f1c3b7d3764407000acc5e00000014` | **3** on (401,110). |
| Lesser zombie | — | `000000000000000018f1c4020b3018a3000ad0c700000001` | Inspect (97,115) on Schuyler level 2. |
| Ogre Bandit | — | `000000000000000018f13cb39a7904270007c92400000001` | Open the adjacent body. |

The Harm, melee and ranged copies start the victim at 1 HP. The weapon copies have Critical Hit fate selected. In the ranged copy a sword and railroad spike already lie at Raethrys’s feet (400,111) to make room for the equipment swap. Disintegrate uses the original 84 HP target. The zombie control uses a fresh placement and a script kill.

1. Watch the complete fall (about 1.2 seconds) and disappearance, or the distinct Disintegrate effect. Listen for one death cue at the start of the fall or lethal spell impact and its natural tail beyond removal. Simultaneous deaths may overlap. Capture impact and settled frames and a short recording if anything differs.
2. Hover, click and walk across the vacated tile. Expect no outline, attack or loot target, dropped items or obstruction from the victim. Check that killing the last hostile ends combat.
3. If saving mid-sequence is available, verify a silent resume. Reload **after** and leave and re-enter the sector. Check for no actor, extra XP, effect or repeated cue across rounds or reload.
4. Load **M154 - Ordinary undead corpse** and check the lesser zombie remains. In **crashshiteogre**, take the adjacent Ogre Bandit's amulet and save in a new slot. After reload the corpse should be empty and the player should have one amulet. [Loot control](ORIGINAL_TRANSITIONS.md#crash-site-ogre-bandit)

### SAVE-002 — Prepared Falchion checkpoints fail to load from the native Load Game menu

**P1 · Fixed in M139, native acceptance passed.** The player loaded the previously failing Falchion saves through Classic’s Load Game menu. The three slots list valid metadata and pass the save checksum. On the shell checkpoint the pre-fix release exited from `--load-slot` with `Saved door void - cave of kriggyrd's falchion/335544326:74 is unavailable`. Classic dispatches the selected slot ID to the same restore function. SCR 1239 switched off the altar scenery on pickup. All three saves preserve that record, including the two saved on a different map. The map validator required every switched-off record to be a portal. CE's `SAT_TOGGLE_STATE` applies `OF_OFF` to the selected object. M139 validates a saved switch against placed scenery or portals and retains portal-only validation for door poses and locks. The M138 headless restore omitted the all-map validation step.

The prepared slots in `$HOME/.local/share/arcanum-rs/regression-fixtures/m138-playtest/arcanum-rs/saves/` derive from **falchiion**, slot `000000000000000018f01a59e99db6800003889200000002`. The replay collected the original weapon and used the chamber portal after shortening the trip from the altar. These are the three candidate files present at closeout.

| Save menu name | Slot ID | SHA-256 |
|---|---|---|
| M138 - Falchion from the altar | `000000000000000018f03a958989e3bc0004a14e00000001` | `0e242572aaae1224074bef58be3ba19ad443a9a158f96706491fa3ebb1e82cad` |
| M138 - Shell with Kryggird's Falchion | `000000000000000018f03ac12fb842000004a14e00000003` | `2d90e6e68abb0845e5901eaf4915f21c9f07768b8f0bf06bb3aac55fa230b6f7` |
| M138 - Falchion ending | `000000000000000018f03ac1480928de0004a14e00000005` | `cfad3e6726d910e62e76a0dbd7af63f3d433052dc0e92de849ae25e45774a2f2` |

The installed Classic regression selected each named row, checked the dispatched slot ID and passed the gameplay map validator. With the corrected Vulkan release, `--load-slot` restored each byte-identical copy. RPC found the same Falchion equipped at (390,327) in the cave and (96,667) in the chamber. The ending resumed its movie 2 fade with movie 5 queued.

**INV-012 — Falchion absent from the prepared altar checkpoint · P3 · Deferred.** In native play, the player found the weapon absent from both the altar and inventory in **M138 - Falchion from the altar**. An earlier save permits normal pickup. The release RPC check on the documented altar checkpoint reported prototype 6054 equipped in the weapon slot. The discrepancy remains open.

### WORLD-014 — Kerghan’s castle entry fails after loading an older pre-Falchion campaign

**P1 · Legacy campaign state.** The player identified **falchiion** as the affected save. Both exterior guards are already dead and decayed, variable 1091 is zero and flag 2718 is clear. **kherganscastlenotaccessible** has the same missed deaths from before the M135 Dying SCR 2972 fix. Loading either save preserves that history. Scenery 4047 at (1051,871), record `872415248:69`, runs Use SCR 2644. With admission clear, it looks for a nearby actor named 6720 and leaves the party outside. In **kherganscastleprekillingguards** the guards are alive, use name 6675 and the north guard can be addressed directly. In **M135 - Fortress entrance accessible**, both deaths counted, flag 2718 is set and the destination is map 5072 at (696,93). [Fortress admission and guard dialogue](ORIGINAL_TRANSITIONS.md#kerghans-fortress)

The M139 installed regression used the placed entrance twice on each campaign, with a save/load between attempts. Only the admitted control entered. For **falchiion**, the fixture shortened the walk from the weapon cave to the exterior passage with the saved party and script state. Native castle entry remains unverified in M139.

### INV-011 — Void Ring missing in the prepared task save during native play

**P1 · Closed in M139, native acceptance passed.** The player found the Void Ring in Raethrys’s inventory, equipped it and confirmed that it works. Before running gameplay, the M139 inspection found exactly one prototype 8298, instance `65535:63050000000000000000000000000000`, directly in her backpack at slot 63 (row 7, column 4 from the top left). The save records `no_display=false` and no off override. A fresh windowed release loaded that same file. Read-only RPC returned the same instance, player owner, slot and 1×1 footprint. Classic’s installed inventory test resolved the label **Void Ring**, hit that cell and submitted `art/item/void_ring.art` for drawing.

The reported file is slot `000000000000000018f03a26e8bd5988000497e300000003` in the M138 isolated store, SHA-256 `ea7550c7090519bdc4a1805d1b73e22ec12d847ecdbe0e978e28fad22808ce2f` at closeout. Its source is **M136 - Portal to Kerghan**, slot `000000000000000018f0265391c4f1190003f82100000000`. **M138 - Before the Void Ring dialogue** provides the earlier comparison point. [Dialogue and source hashes](ORIGINAL_TRANSITIONS.md#kerghans-shell-and-endings)

### QUEST-001 — Quest rewards and broader logbook coverage

- **Priority:** P2 | **Status:** Deferred
- **Logbook button · M119 native acceptance.** M119 restored the red notification for visible player quest transitions, newly learned rumors, newly quelled known rumors, and additions or removals of reputations, blessings and curses. Opening the Logbook acknowledges all changes at once. Changes received while it is open stay acknowledged. Reopening, rereading and receiving the same entry again leave the button normal. Saves retain either state. Older saves start acknowledged.
  - **Constable Owens · P2 · Open.** In the native technologist campaign the player accepted Owens’s quest in Shrouded Hills. The new entry appeared in the Logbook, but its HUD button did not turn red. This quest gives a counterexample to the M119 notification coverage.
- **Original bindings.** CE's `quest_state_set_internal` checks the underlying player quest state, so a global-only change or a quest botched before the player learns of it stays silent. The reputation, bless and curse handlers notify on real changes. `intgame_toggle_primary_button` ignores activation while the Logbook is open, `logbook_ui_create` clears the notice, and CE saves the selected button ART. Installed interface IDs 560 (`log_on.art`, two frames) and 187 (`log_but.art`, three frames) share the same 34×34 control at (41, 2). Both Classic presets use these resources.
- **Vanilla evidence.** The player saw the button turn red for new rumors and blessings. Their captures show it still red after opening the character sheet and back to the normal released artwork with Rumors & Notes open. CE's rumor setters record knowledge and quelling without an explicit button call. The rumor notification follows the player's vanilla observations.
- **Automated verification.** Installed-data regressions exercise Doc Roberts's quest, rumor 2146 from Joachim's note, and the blessing awarded by Arbalah's farewell. They cover reload before acknowledgment, silent rereading, and award effects across reload and rollback. Offscreen Vulkan checks the button at 800×600 in Original Classic and 1920×1080 in Readable Classic.
- **Blessing coverage.** M119 implemented PC award membership, stat effects and the Logbook button notice. M147 connects those records to the yin-yang spread and the installed award feedback. [Arbalah checkpoint and native checks](#m147-arbalah-checkpoint-and-native-checks)
- **Equipment prerequisite, P2.** The installed Jewel of Hebe uses wield scripts 30010 and 30011 to grant and remove blessing 54. The equipment-specific wield decoder still rejects this script pair before an award is recorded.
- Completion awards original quest XP and alignment. M168 added quest giver reactions. The completion sound and unbotching are pending.
  - **Quest-completion sound · P2 · Open.** The player finished quests in the technologist campaign without hearing the original completion cue. M119’s accepted level-up sound is a separate event (UI-011).
- **Fresh native campaign, P2.** Accepting a quest produced no acceptance jingle. The original sound conditions for quest acceptance remain unverified.
- M86-R added floating lines and reputation changes for Shrouded Hills. The [M175 Riddlers replay](QUEST_COVERAGE.md#m175-the-riddlers) confirms the wrong-answer and prize branches, including the [Mysterious Gem](#m175-mysterious-gem).

### DLG-002 — Generated greetings and talk eligibility

- **Priority:** P2 | **Status:** Deferred
- Plain `G:` greetings and several original generic response directives
  use installed tables. Variant selection currently uses the first matching
  entry. Ordinary greetings can draw a gender-specific reputation line for a matching NPC. M123 supports numbered greeting redirects including Edward Teach. Other dialogue overrides still require their corresponding systems.
- Talk eligibility uses available object, stat and flag data. Temporary
  effects, hostility scripts, and scripted or autonomous NPC behavior need
  their respective runtime systems.

### SH-001 — Shrouded Hills interaction follow-up

- **Priority:** P2 | **Status:** Deferred
- Doc Roberts's initial and repeat greetings were verified in an earlier milestone. See QUEST-002 below for the bank encounter.
- Native clicks reach the Wise Woman's and Black Root Herbalist's greetings and barter responses. The Wise Woman's identification service is covered under TRADE-001.
- **Bridge gate resolved in M74-R.** Paying Lukan transfers his original bridge key. Clicking the leaf opens the gate and runs Use script 30019. The changed collision edge allows passage. [Installed-data reproduction](AGENT_WORKFLOW.md#shrouded-hills-interaction-check).
- First and recurring NPC heartbeats now run on active mobiles. Some script operations in Shrouded Hills still require implementation. Doc's first heartbeat
  `01302docfirst_heartbeat.scr` can change his day standpoint and remove the
  attachment. His `01759docroberts_heartbeat1.scr` and the bridge copy's
  `02770docbridgehb.scr` use reputation 1050 and state toggles.
  Lukan's `02774bridgethugshb.scr` also checks reputation 1050 and can kill
  its attachee. The bridge copy starts with `OF_OFF`. The Wise Woman and
  Black Root Herbalist have no First Heartbeat or Heartbeat attachment.
- Outside the four M86-R scenarios, RPC recorded an unresolved action 71 at statement 5 of `01330molochean_agent1_hb.scr`. That agent's heartbeat remains open (P2).

### Campaign playtest — Tarant and Caladon

#### Tarant, Vermillion Station

- **[M157](BACKLOG_TRIAGE.md#m157-vermillion-station-tickets) · P1 · Resolved · Native acceptance passed in full on 17 December 2026.** The player confirmed reservations, purchases, refunds and persistence for Raethrys and Esquire. Both [dedicated campaigns](SAVEGAMES.md#vermillion-station-checkpoints-for-m157) begin at (62066, 65587), beside the ticket agent. The [older Raethrys slot](#preserved-campaign-saves) records previous meetings and remains historical evidence.
- **First divergence.** Esquire's Ashbury reply reproduced `unresolved script condition 15 at statement 4 at statement 15`. [The full trace](SCR_COVERAGE.md#m157-group-visibility-and-ticket-reservations) identifies the inner statement as the loop object's invisibility check in SCR 1751 and the outer one as the call in SCR 2232. The attachment change at 14 already worked. All four historical vendor action 6 sites (14, 17, 20, 23) now run in the campaign tests.
- **Headless results.** Raethrys (+100) and Esquire (−86) can each book and refund Ashbury and Blackroot. The questionnaire recommends a carriage according to answers. The vendor does not restrict sales by aptitude. Two visible travelers cost 150 gold and return 100 on cancellation of a paid booking. The discounted fare is 100 for two. A destination flag and seat count represent the reservation. The pack gains no item. Independent bookings, cancellation at the quote, duplicate and wrong-route requests, stale balances, insufficient funds, save/load and distant sector reconstruction are covered by the [installed regressions](../src/content/world/interaction/tests/tickets.rs). [Launch command and acceptance checks](SAVEGAMES.md#m157-native-checkpoints)
- **M157 verification after the responsiveness change.** All 27 installed-data regressions passed, including the Classic input regression and seven M156 controls. Formatting, strict Clippy across all targets and features, 352 default tests, 401 windowed tests and both optimized Linux builds passed. SHA-256 checks confirmed 102 unchanged original saves and all 11 files in the M157 store, including the ten prepared checkpoints.
- **Destination selection pause · P2 · Native regression passed in M158.** The player reported a roughly 500 ms pause on either destination and immediate results in vanilla/UAP. The old reply left no active dialogue until an unrelated timer fired. World input could pass through in that interval. No duplicate charge or interrupted conversation was reported or reproduced. The [optimized comparison and input checks](DIALOGUE.md#m157-timing-and-input-checks) confirmed all 24 replacement dialogues opened before returning to input. The player confirmed the railway controls during M158 native acceptance. See [Escape and recovery rules](DIALOGUE.md#dialogue-exits).
- **Ticket vendor name · P2 · Open.** Native Arcanum-RS displayed “NPC” as the ticket vendor’s name. UI-023 records the same displayed name for Geoffrey Tarellond-Ashe in Ashbury.
- **Boarding and travel · P1 · Open, confirmed natively.** On 17 December 2026 the player spoke to the conductor and selected “Can we board then?” The game reported `Dialogue blocked: unsupported SCR action SAT_GET_STAT (opcode 33) at statement 18`. The historical conductor action 6 report at SCR 2234 statement 14 no longer reproduces for Ashbury. From the [two preserved Conductor checkpoints](SAVEGAMES.md#m157-native-checkpoints), replies 2 → 8 → 12 reach SCR 1748. Reply 2 checks the reservation and reaches DLG 20 for both campaigns. Reply 21 resumes at statement 16. CE reads stat 16 (magick/tech aptitude) from focus 10 (current loop actor) at 18. RS lacks that operand combination. Headless checks preserved the two seats and gold on rejection. Blackroot conductor action 6 at 17 and steam rail Use action 18 at 0 remain historical reports. Detector animation, actual carriage eligibility, refusal, Persuasion exceptions, ticket consumption and arrival remain unverified.

#### Tarantian newspaper boy

- **P2 · Needs reproduction.** The player reports that the paperboy does not work correctly. The failing interaction and any progression dependency are unknown. Record the campaign event or quest state, the dialogue and response selected, whether a purchase completes, and which issue or article is offered and received. Original articles can reflect events and quest outcomes.
- **Earlier RPC evidence.** During M93 verification, `pos` reported that the first heartbeat in `01499paperboy_first_heartbeat.scr` from `Arcanum2.dat` rejected action 54 at statement 1. Its connection to the current report is unverified. Compare dialogue, purchase, stock selection and script execution with vanilla at the same campaign state.

#### Tarant terrain and navigation

- **WORLD-005 — Missing Tarant terrain · Corrected, pending manual acceptance.** Approaching Bates Mansion from Tarant's arrival, sectors (968, 1025) and (968, 1026) retained only 4,012 and 3,780 of their 4,096 surfaces. Intel HD 520 and Lavapipe drew the same black bridge diamond and missing mansion facade. The frame cache refused new artwork once all 4,096 entries had live owners. Partial sector import then omitted those cells on every activation of the cached sector. The installed regression failed on M92 and M93.
  - The cache now evicts its own reference and shares any frame still held by a scene. On the corrected Intel release, all 12 resident sectors supplied 4,096 surfaces at the mansion. The bridge tile matched a direct load pixel for pixel. The installed regression checks the original bridge and mansion frames through a camera pan and return. [Installed regression](../tests/installed_sector.rs)
- **MOVE-001 — Repeated destination rejection · Needs exact endpoints.** The installed Tarant route crosses the bridge from (62004, 65664) to (62015, 65664). Its edge piece at (62013, 65665) and the Bates facade at (61955, 65667) have the original walkable bit clear, which CE checks in `tile_is_blocking`. Both affected sectors retained their collision data during WORLD-005. Other reported clicks, including apparently clear ground at the Crash Site, still need their start and destination tiles.
  - **Post-M154 native report.** A visually clear pavement tile near P. Schuyler & Sons was inaccessible. The exact attempted destination was not recorded. Capture the selected ground tile and check its walkability, occupants and approach path in the Tarant navigation investigation.
- **Tarant rendering follow-up to WORLD-005 · P2 · Open.** The player saw a visible seam in the nearby roof artwork after M154. Load `seams`, slot `000000000000000018f1c7948c2391b4000aedb500000000` in `~/.local/share/arcanum-rs/saves/` (`.ars`). The saved player is on map 5000, `Arcanum1-024-fixed`, at (62116, 65641), camera offset (29, 134), hour 446. The roof seam’s coordinates were not recorded. Its connection to the earlier missing terrain is unknown.

#### P. Schuyler & Sons

- **DLG-013 — Magnus recruitment refusal · P2 · Native acceptance passed in M170.** The player saw `Dialogue blocked: NPC refuses the player's alignment.` RS treated an ordinary refusal as an interpreter error. Both isolated evil saves now resolve D1868.12016, speech 20 and the original acknowledgement to D1046.201. Magnus stays outside the party. The [eligible control](SAVEGAMES.md#m170-follower-checkpoints) reaches 198 and recruits him. See [dialogue ranges](DIALOGUE.md#follower-responses-m170).
  - **Controls.** Use `magnus` and `M155 - Magnus before recruitment` to check the NPC reply, speech when available, acknowledgement and unchanged party. Compare with eligible recruitment and Dante's refusal. The greeting, etiquette response and later intervention are separate checks.
- **DLG-009 — Magnus’s etiquette response · P2 · Open.** In conversation with Magnus, select the response beginning “Forgive me, I wasn't aware it was such a breach in etiquette”. The response was blocked with `unresolved script action 99 at statement 42`. COMBAT-008 records the separate attack retest.
- **NPC-003 — Missing burial-complex encounters · P1 · Corrected in M99, pending native acceptance.** The player saw no buried undead emerge or attack beneath P. Schuyler & Sons. A fresh headless load reproduced the cause. The mobile importer rejected concealed critters before registering their sprites and combat targets. An older save was unnecessary to reproduce the failure.
  - **Original encounter.** `Arcanum.dat` places eight zombies on map 5002 and sixteen on 5003 in sector 67108865. They use basic prototype 28322 (serialized 28342), object flags `0x4030` and critter flags `0x0400a007`, including undead, concealed and moving silently. Their current ART holds frame 12 of the lesser zombie's `lz1uwxaf.art`. There is no activating heartbeat or spawn script. CE's `ai_find_target` checks perception, hearing or sight, and kill-on-sight hostility. A movement or attack goal pushes `AG_UNCONCEAL`, which reverses the current conceal-fidget at its stored 10 fps before returning to standing ART.
  - **Headless verification.** `installed_schuyler_buried_encounters` checks all 24 original identities and exercises the actors at (93, 92) on 5002 and (97, 115) on 5003. It checks the dormant pose, proximity acquisition, all 13 emergence frames, an attack by the original actor, and sector exit and re-entry. Reloads before activation, halfway through emergence, after the attack and after death preserve the corresponding state. Native acceptance remains pending for the existing campaign and a fresh campaign.
- **TRAP-001 — Poisoned chests · Corrected in M96, pending native acceptance.** The chests on Schuyler maps 5002 and 5003 attach `30006trap_poison.scr` with counters 10 and 50. The SCR contains no statements. CE identifies it by its file flags and applies poison in engine code. A jammed chest stays armed. First discovery interrupts opening, and triggering an undetected chest applies poison once. Disarm Traps uses the Classic skill target and hotbar. Installed regressions exercise both chests, save/load, sector reactivation and a mechanical floor trap in Vendigroth.
- **NPC-004 — Pelonius Schuyler's seated corpse · P2 · Open.** The patriarch's seated corpse sprite was missing. Check the placed object's artwork, pose and visibility flags. On 22 December the maintainer verified both [U30 resolutions](QUEST_COVERAGE.md#tarant-and-cumbria-native-routes), including obtaining the Bates lead from his conjured spirit with the necromancers alive. The sprite and NPC-003 emergence checks remain open.
- **COMBAT-008 — Kree equipment blocks combat entry · Resolved in M155, native acceptance passed.** The player confirmed attacks and combat participation for both barbarians. On post-M154 master the woman was neutral. The HUD showed 26 AP and reported 30059/30060 for her staff and 30153/30154 for the adjacent man’s armor. Both messages identify `Arcanum2.dat`, mount 4. [Reproduction and results](#m155-equipment-and-combat-entry)
  - **Magnus · Working control.** The player confirms that Magnus can now be attacked before recruitment outside P. Schuyler & Sons on master at `979797c`. Previously neither ordinary nor Ctrl + left-click worked and he did not initiate combat when hostile. The earlier failure has no equipment trace or identified historical fix. Before M155 changes, replaying `magnus` reached a normal strike against `2:799f51fcb9f0d31194190048543afaa6` (DLG 1046).
  - **Scope.** Current followers (COMBAT-007) and eligible destructible world objects (COMBAT-005) still require the deliberate Ctrl + left-click override. EQUIP-001 tracks the remaining Iron Clan Gauntlets transfer and critical-hit questions.
  - **Planned manual comparison.** For Virgil, Geoffrey Tarellond-Ashe, Jayna Stiles, Vollinger and Sogg Mead Mug, try an ordinary combat-mode left-click before recruitment, then check the forced attack after recruitment. Virgil was attackable earlier in development. Current results for all five are pending, so the scope across recruitable NPCs remains open.
  - **Later Schuyler betrayal · Needs reproduction.** The earlier entry also called for following the betrayal dialogue under its authored conditions and observing Magnus's scripted reaction, allegiance and hostility without issuing an attack. That scenario remains a separate follow-up.
- **DLG-005 — Magnus's initial greeting displays without voice · P2 · Closed in M158 · Native acceptance passed on 17 December 2026.** The player confirmed opening voice playback. Outside P. Schuyler & Sons, the evil-aligned Raethrys previously saw Magnus's hostile introductory greeting without hearing it. The installed wording is “What?  You're bothering me...” in `dlg/01868magnus_overrides.dlg` (line 11001, speech 15). CE selects this first-meeting override for a suspicious or disliking reaction. Raethrys's alignment is playtest context.
  - **Resource and dispatch.** The winning dialogue comes from `Arcanum5.dat`. The clip `sound/speech/01868/v15_m.mp3` resolves from `modules/Arcanum.dat`. CE's `dialog_copy_npc_override_msg` carries the override script and speech number into `dialog_ui_speech_start`, which falls back to the male clip when the female variant is absent, as it is here.
  - **Cause.** RS previously looked up voice on the base `G:` row (1046/1, speech 1). Neither gender variant resolves there. The override now supplies both words and recording. A single committed-turn dispatch covers ordinary and script-driven entry. The [isolated encounter](SAVEGAMES.md#m158-native-checkpoints) checks 1868/15 followed by 1046/51.
  - **Other reports.** Intermittent first-line silence in the Technologist campaign recurred consistently during M127 and after M154. Individual historical recordings outside these checkpoints remain unidentified.

#### Sewer entrances

- **WORLD-006 — Tarant and Caladon sewer grates · Corrected in M95, pending native acceptance.** The installed Use scripts stopped at action 59, statement 2. They now switch from `manhole-closed.art` to `manhole-open.art` on first use and teleport on second use. These scenery objects retain their authored collision flags and have no portal lock. Delayed SCR 1337 restores the closed artwork and calls the original Use attachment at statement 7 to clear its counter.
  - Installed round trips cover Tarant SCR 1314 to map 5015 at (172, 178), returning via the ladder to (62135, 65666), and Caladon park SCR 2854 to map 5008 at (233, 238), returning to (102630, 116954). CE places the player at the scripted coordinates even when ordinary walking cannot enter that tile. Tests cover save/load while open, picking the displayed frame, approaching the grate and expiring the timer while underground.
  - Tarant’s welded cover still gives its sealing notice. Caladon’s heavy trapdoor still refuses to open. Both installed checks retain the original artwork and produce no transition.
  - **Full native acceptance pending.** The player confirmed working entrances in Tarant and Caladon. Live RPC also reported Tarant Sewers-01 (5015). Exact return positions, artwork alignment and save/load still await explicit native acceptance.

#### Tarant sewer ring

- **QUEST-005 — Ring missing after accepting a Tarant sewer retrieval quest · P2 · Open.** In native play the quest activated, but the player could not find the ring at its expected location. An earlier playtest reported a missing ring after the sewer entrances were restored. The latest report gives no NPC name or Logbook text to confirm the two sightings concern the same quest.
  - **Installed quest match.** Logbook entry 1068 names Matthew Jameson and his wedding ring. In `dlg/01304matthew_jameson.dlg`, responses 44 and 46 set `qu1068 2` (accepted). The hand-in checks object name ID 2809. The associated NPC script is `scr/01304matthew_jameson.scr`.
  - **Original placement.** The winning `modules/Arcanum.dat` contains `maps/tarant sewers-01/g_72d05ae0_153e_11d4_8f1d_00e02920220c.mob`. This placed object has name ID 2809, serialized prototype 8074 and tile (195, 150) on map 5015. Its authored flags include `OF_WADING` and leave `OF_OFF`, `OF_DONTDRAW` and `OF_INVISIBLE` clear.
  - **Open investigation.** Match the affected save's quest entry to the installed dialogue. For quest 1068, compare that same object in vanilla and Arcanum-RS before acceptance, after acceptance and after save/load. Check whether a script creates, moves or hides it, whether the map importer renders it and allows pickup at the authored tile, and whether persisted state moves or removes it. The cause of the native absence remains undetermined.

#### Bates Mansion guards

- **DLG-014 — Interior guard dialogue · P2 · Resolved in M172.** Clicking a guard failed at condition 21, statement 0 of `scr/01160bateshouseguarddialog.scr` in `Arcanum2.dat`. The [group equipment check](SCR_COVERAGE.md#tarant-script-diagnostics) now distinguishes the servant and citizen greetings. Both are overhead lines. The maintainer confirmed the admitted visitor route in native play. The earlier DLG-008 entrance report is separate.
- **NPC-015 — Interior guard hostility · P2 · Scripted response confirmed on the saved route.** The [intrusion checkpoint](SAVEGAMES.md#factory-and-mansion-checkpoints) loads upstairs with f2117 set and admission flag f1024 clear. One of four guards sees the player from (92,91). S2833 calls S1160.4, which shouts “Intruder!” and orders an attack. The [installed replay](../src/content/world/interaction/tests/bates.rs) triggers this on the first scan without moving or talking. Isolating a greeting before the scan also leads to the attack. The guard initiates it directly. The captain's admitted party remains neutral. The original timing before the save and wider faction assistance remain unverified.

#### Bates Mansion sale

- **NPC-011 — Seller appears at close range · P2 · Resolved in M172.** The Human Noble, W. Thomas Moreau, is already placed in Tarant. After Bates died, a distant [heartbeat](SCR_COVERAGE.md#tarant-script-diagnostics) could leave him hidden for another five to ten seconds. RS now checks his script on entering the normal 30-tile radius. Panning alone leaves him hidden. The original engine uses the same radius with a timer. The immediate check is an RS timing change. The maintainer confirmed the seller fix in native play.
  - The [installed replay](../src/content/world/interaction/tests/bates/sale.rs) covers the 31-to-30 step, Bates alive, refusal, the original owner save and purchases with both [gate states](SAVEGAMES.md#factory-and-mansion-checkpoints). A single 100,000-gold debit, f2676, key 4423 and **Owner of the Bates Mansion** (R1069) survive reloading. The gate can be crossed in both directions. S1338 formerly rejected action 68 at statement 6. The seller now leaves beyond ten tiles and stays gone on return after reload.

#### Bates factory

- **QUEST-032 — Missing midnight saboteurs · P1 · M172 raid passed native replay.** On 22 December the maintainer waited until 00:30 without seeing attackers. The [factory saves](SAVEGAMES.md#factory-and-mansion-checkpoints) contain three initially hidden NPCs. [S1169](SCR_COVERAGE.md#tarant-script-diagnostics) ran at close range but rejected action 104 at statement 17, rolling back the reveal. RS now supports the effect and deliberately widens the original three-tile trigger to 30 tiles from the nearest saboteur.
  - The [installed replay](../src/content/world/interaction/tests/bates.rs) covers midnight rollover, Wait from 23:30 to 00:30, an eight-hour wait, entering range at night, the 30/31 boundary, the 04:00 reset and reloading during the raid. The three original actors fight, authorized guards stay neutral, and S1253 records the third death. Appleby's accepted, achieved and completed states still suppress the raid.
  - Report in daylight. At night the captain asks the player to return in the morning (D1060.331). The daytime hand-in, including reply 128's nearby-door loop, completes 1040, pays experience once and unlocks the [physical gate](#lock-001--remaining-access-dependencies). After reload the captain grants admission (line 309).
  - Starting inside the mansion with the reported state, S1195 changes Bates's dialogue from 1937 to 1047. Approaching him reaches his living greeting (D1047.1). This check places the party on map 5012 and skips the gate.
- **QUEST-007 — Guards attack on factory entry · Historical potential P1 · Did not recur on the tested route.** The earlier campaign reported immediate attacks after acceptance. On 22 December the authorized guards stayed neutral. Preserve this control and compare entrance, authorization, faction and first aggressor if the original route recurs. No cause or general fix established.
- **COMBAT-010 — Repeater Rifle damage against factory guards · Potential P1 · Needs reproduction.** Partway through the fight the player’s Repeater Rifle appeared to stop damaging the guards. The ammunition count, target HP, damage messages, critical outcomes, equipment condition and combat mode were not recorded. On replay, record those values for one attack. Check weapon and ammunition state, target eligibility, the damage roll, armour and resistance, and damage applied to HP. Whether the behavior is rifle-specific remains unknown.
  - **Local save evidence.** The `bates?` and `killing bates` slots were copied intact to `regression-fixtures/technologist-bates-factory/` under the local Arcanum-RS data directory. Their timing relative to factory entry needs confirmation. Use a separate slot for any replay.

### Manual gameplay findings — Crash Site, Shrouded Hills and Classic HUD

These observations come from manual playtesting. The subsystem leads below are hypotheses. P1 marks a blocked gameplay action or quest step.

**Technologist campaign coverage.** The player traversed the Crash Site, substantially completed Shrouded Hills and reached Tarant. Several optional Shrouded Hills interactions remain blocked. Esquire’s later mine visit revealed a [missing ghost](#quest-031-bessie-toones-ghost). The player spoke to the Bates Mansion guard (DLG-008) and accepted the saboteur investigation. After the factory guards attacked, the player abandoned the technological approach, killed Gilbert Bates using magick, obtained and read his journal, and reached the final chamber of Black Mountain Mines. The player accepted the M122 Pillar of Truth fix in a native playtest (QUEST-008). M123 restored the Tarant captain's Ashbury directions and Teach's paid voyage. The player reached the Isle of Despair with Virgil (DLG-010), accepted the M124 pit fights, Thorvald admission and championship reputation in native play, and continued to the Wheel Clan. That campaign bypassed the [factory investigation](#bates-factory). Technological combat remains partially verified.

**Wheel Clan and Stillwater.** The player accepted Kerghan’s encounter and the Dwarven Spectacles entrance, completed the Dredge, reached Loghaire and followed his entire dialogue. The persuasion option with Loghaire’s son that bypasses the Dredge remains untested. A full inventory interrupted Loghaire’s note handoff in a separate observation. The Myrth-dead campaign can continue through Gaylin (QUEST-012). [Full-inventory handoffs (INV-007)](#inv-007--scripted-item-handoff-loses-a-quest-item-when-the-players-inventory-is-full)

**Follow-up priorities**

- **Main campaign through Kerghan’s confrontation.** Native acceptance covers the M136 cinematic, the M137 transformation, attack and Virgil’s revolt, the M138 ending cinematics and Falchion pickup and equipment, and the M141 alternative ending (QUEST-029). Shell regeneration, the Falchion finisher, Void Ring handoff and slide lifecycle have installed regression coverage. [Checkpoints and choices](ORIGINAL_TRANSITIONS.md#kerghans-shell-and-endings)
- **SCR and quest execution.** INV-006 awaits the M145 native corpse-looting check. QUEST-006 has a separate reward regression. M160 covers the exit agent and Preston's body (NPC-009, NPC-006). DLG-003 remains separate. See NPC-010 for Brehgo.
- **Tarant progression and equipment.** The estate gate (LOCK-001) awaits native replay after the report. Keep the earlier guard hostility and Repeater Rifle reports (QUEST-007, COMBAT-010) separate. Machined Plate Mail passed M155 native acceptance (EQUIP-001). The Magnus etiquette reply (DLG-009) blocks a dialogue branch. Its broader impact is unknown.
- **Technological combat.** Check [Stun Grenade effects](#m151-stun-grenade) (COMBAT-001), firearm sounds (AUD-005) and the combat music transition (AUD-006).
- **HUD, audio and interactions.** Check XP progress (UI-012), quest feedback (QUEST-001), crafting sounds (AUD-004), hotbar drag feedback (UI-008), and container inspection and destruction (WORLD-004, WORLD-009).

#### Crash Site

- **INV-005 — Randomized chest contents · Corrected in M98, pending player acceptance.** The Crash Site magickal chest at (92999, 82591) inherits prototype 3055 and source 69, “M1 Treasure Set.” Its first successful opening rolls −100 through 250 coins (positive amounts pay out) and 62 independent item entries at 1–30%. The installed Schuyler level 2 chest at (94, 107) inherits the same source. The level 3 mystic chest at (100, 74) uses prototype 3059 and source 70, with −500 through 750 coins and 67 independent entries. The nearby Crash Site factory discards use source 56, with zero gold and technological loot.
  - CE opens the loot inventory in `inven_ui.c::sub_572640`. Its `item.c::sub_463E20` replaces nonpersistent contents and clears the source and `OCOF_INVEN_SPAWN_ONCE` after the roll. Rust previously generated inventory only for other systems. Installed regressions verified a rejected open, an unidentified Charmed Helmet, partial and complete looting, an empty roll, sector reactivation and save/load. The fixed-inventory and Shrouded Hills merchant regressions also passed, including a scheduled restock.
  - **Player check.** Start a new game, open the Crash Site magickal chest and note its contents. Take an item if available, save, reload and return to the chest. The remaining items should match. A fresh game can roll an empty chest.
- **INV-006 — Crash Site Ogre Bandit corpse · P1 · M145, awaiting native acceptance.** Both individual transfer and Take All reproduced `unresolved script action 24 at statement 1` on copies of the player's save. The amulet instance runs SCR 1341 on InsertItem. The inventory callback now resolves its printed description through the companion DLG and publishes it with the successful transfer. [Original event sequence and playtest checkpoint](ORIGINAL_TRANSITIONS.md#crash-site-ogre-bandit)
- **UI-QOL-001 — Right-click Quick Equip · Deferred, optional QoL.** Right-click a wearable backpack item to equip it, preferring an empty eligible slot and using a predictable swap when all eligible slots are occupied. Right-click equipped gear to unequip where existing controls allow it. Use the normal eligibility checks, wield scripts, capacity checks and equipment transaction so every displaced item retains its identity and an owner.
- **NPC-009 — Molochean Hand assassin at the Crash Site exit · Resolved and natively accepted in M160.** S1716 activated the agent 28 tiles away, beyond the previous 16-tile ordinary movement limit. CE uses the same 30-tile gate for Heartbeat and ensuing AI. [Two SCR corrections](SCR_COVERAGE.md#m160-actor-location-and-vicinity) cover S1717 greeting rollback and S1728 death. In native play the player took over from Virgil. The exit-choice replay reproduced D1714.1 after the hostile response 51. Dialogue eligibility missed combat focus, including a queued attack. The shared check now covers both phases. Preserve the later D1780 reaction to death.
  - **Confirmed original behavior.** In vanilla the player walked a newly created elf with Dexterity 14 past the agent without triggering dialogue. The accepted RS behavior checks proximity on each heartbeat. A player can pass between checks. Keep dialogue optional and preserve ordinary movement and world travel rules.
- **C01/U02 — Virgil's map hint · Natively accepted in M160.** D1324.251 was filtered out as an unknown directive. [L: selection](DIALOGUE.md#scripted-speech-and-map-replies) requests the world page. Declining closes normally.
- **NPC-006 — Preston Radcliffe's missing body · P2 · M160 accepted by the player.** The placed actor `2:b82c1dc3080bd4118f1d00e02920220c` starts dead. Its valid 51 × 30 unique NPC ART `ghmstxah.art` stores a single rotation. RS rejected the decoded frame at the critter pose check, dropping both the draw and target. TIG aliases the other directions to table zero, as the shared decoder already does. The installed regression finds pickable pixels and opens the original inventory. It contains passport 5701 and Roseborough matchbook 5671. No separate gift card was found. Keep the passenger animation report separate.
  - **Vanilla reference supplied by the player.** The four 800 × 600 frames from 15:07:43, 47, 54 and 56 on 17 December show the body, “Preston Radcliffe” and red “Dead” hover, two-item grid, passport sentence and “Matchbook from The Roseborough Inn”. Compare the [pre-loot slot](SAVEGAMES.md#wreck-and-valley) in Classic. The images are external reference material.
- **Fahrkus, M160 dialogue correction.** [The absent floating reply](DIALOGUE.md#absent-floating-replies) is a content gap. Rolling back the following attack was an RS defect. No replacement dialogue was added.
- **WORLD-002 — Shrine inscription · P2 · Text confirmed.** Examining the placed shrine dispatches S1238, shows the inscription and sets f2128 and rumor 2012. Virgil crossing S1778 independently starts D1777 (f2348, rumor 2127). Native RS shows the text. [Symbol deferred](#classic-hud-feedback-and-tooltips).

#### M147 Arbalah checkpoint and native checks

**Player checkpoint.** The original file is `$HOME/.local/share/arcanum-rs/saves/000000000000000018f15fc1ffda321a0008519000000001.ars`, embedded name `getblessingfromarbalah`, SHA-256 `dc71c396ac2c354a2e92e2a70fd5bdc7133afc851f36df08b7d960c0fa378262`. Raethrys Telvanni stands at (92894,83342) on Arcanum, one tile from Arbalah. Quest 1158 is botched by Brehgo response 185. Quest 1159 is accepted by Arbalah response 91. The PC carries the original item named 5697. Flags 2642, 2644, 2647 and 2672 are set. Flags 2643 and 2645 are clear. Brehgo's Dialog local flags are 38, Arbalah's are 2, and both counter words are zero. The saved global variable values are 1005=3, 1013=3, 1035=2, 1036=2, 1041=3 and 1081=1. The award branch uses the quest state and item condition.

**Character.** Before the hand-in the character has level 25, XP 257473, 2 character points, Reaction Modifier −3, HP 103/103, fatigue 20/89, effective alignment −534 and magical aptitude 100. Effective ST/DX/CN/BE/IN/PE/WP/CH are 14/19/7/9/8/7/21/8. Race effect 66, Sold Your Soul background 61 (effect 341) and reputation 1049 are present. There are zero PC blessings and curses. The active Speak With Dead spell 216 belongs to Brehgo. Hand-in and level advancement take HP to 105/105, fatigue to 22/91, effective alignment to −434 and carried weight from 995 to 985. The subsequent blessing changes only Reaction Modifier. The installed checkpoint test prints the full before/after statistics when run with `--nocapture`.

**Authored transitions.** SCR 2884 sets the cave-entry flag 2672. At the cave approach, tile SCR 2768 checks for a PC, the release flag 2645 and entry flag 2672. It consumes 2672, finds the nearby object named 6707, casts spell 216 and calls its Dialog attachment at statement 9. Brehgo's SCR 2789 floats line 1. Speaking to him opens line 2. Response 3 leads to his account of the curse. Line 32 marks area 67 and mentions quest 1158. Arbalah's explanation sets 2644. Brehgo's line 182 marks Fahrkus's shack and sets 2647. Response 185 botches the killing quest. Fahrkus's lines 40 and 70 each author the handover of item 5697. The winning scripts are in `Arcanum2.dat`, Brehgo dialogue in `Arcanum5.dat`, Arbalah and Fahrkus dialogue in `Arcanum3.dat`.

**Reward.** At the primary checkpoint Arbalah's entry SCR selects DLG line 1, “Welcome.”, at NPC reaction 72. Available responses are 9, to give him the artifact, and 19, to leave. Response 9 (10 for low speech intelligence) requires possession and `qa1159 1`, meaning at least Mentioned. It transfers the item and completes 1159, giving the class-5 reward of 1700 XP and +100 internal base alignment. XP reaches 259173, level 26 and 3 character points. Base alignment changes from −334 to −234. Speaker line 260 announces the blessing. Farewell 261 links to SCR statement 4, action 25, which grants the PC blessing 67. Only this last step changes Reaction Modifier to +2. Repeat greetings for completed 1159 float line 270.

**Mechanics and presentation.** Winning `mes/gamebless.mes` in `modules/Arcanum.PATCH1` supplies name 670, effect selector 671 and description 672. The installed loose `data/rules/effect.mes` record 327 contains only `beautyreaction +5`. It lasts until explicitly removed, with no expiry or conditional check. CE's `bless_add` and `curse_add` deduplicate PC ID/timestamp arrays and append the effect and its cause to the critter arrays. The object loader restores those persisted fields. M119 already recorded awards, highlighted the Logbook button and derived modifiers on load. M147 wires the previously inert Classic tab to the acquired records and dispatches a one-shot acquisition notice. CE's `intgame_message_draw` uses interface IDs 3002 and 3003. Both originals resolve from `Arcanum2.dat` via `sound/snd_interface.mes`, to `sound/bless1.wav` and `sound/cursed.wav`. Removal and restoration have no award jingle.

**Regression coverage.** The earlier cave save reproduced the apparition and floated greeting, Brehgo’s account and offer, Arbalah’s account, Brehgo’s disclosure of Fahrkus’s location and the botching of quest 1158. Fahrkus surrendered the same artifact instance at line 40. The test visits the original speakers without replaying the journeys between locations. The primary save reproduced both stages of the reward, full character-state restoration, and Arbalah’s repeat greeting. The low-intelligence hand-in, Fahrkus’s persuasion route and the branches that kill Arbalah or release Brehgo have resource evidence only.

**Verification.** Formatting and strict all-target, all-feature Clippy passed. Both optimized Linux release builds succeeded. The portable suites passed 343 tests in the default configuration and 390 with `windowed`. All 47 selected installed-data tests passed, including six campaign and character tests, five UI and audio tests, and 36 resource tests. Both Classic presets opened an empty category before acquisition. Offscreen Vulkan rendered the acquired blessings in blue and curses in plain red. The shared controls included Velorien’s blessing 66 and Geshtianna’s curse 58 (effect 206, −1 Beauty). The audio mixer decoded both original samples and kept a dialogue voice active alongside the blessing cue.

**Native comparison, 2026-12-15.** The player's vanilla capture (`10-32-25-173684396`) shows Arbalah’s dated record ending with “you have been given his blessing.” The first M147 build (`10-31-25-921485794`) also printed the acquisition description on the page. The player confirmed that the bottom panel already displayed that description correctly. The shared formatter now follows CE's `logbook_ui_format_blessing_or_curse` for both blessings and curses. The book uses the timestamp and field 0. Field 2 stays in the acquisition panel.

The [installed text regression](../src/viewer/hud/journal.rs) compared the full dated entries against `gamebless.mes` 670 and `gamecurse.mes` 580 and checked that descriptions 672 and 582 were available for feedback and absent from the book. Both Classic presets passed the offscreen rendering check again. The isolated Arbalah replay and mixer tests also passed.

**Native recheck pending.** From the repository, launch the optimized windowed build against the isolated copy.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m147-playtest" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --ui classic --no-rpc \
  --load-slot 000000000000000018f15fc1ffda321a0008519000000001
```

Return the artifact and dismiss Arbalah's farewell. Listen for the separate blessing jingle. Open the yin-yang tab and capture the page with the bottom panel still visible. The dated entry should end at “his blessing.” The warm sensation belongs in the panel. Save to a new slot in this store, reload and speak to him again. Check the same timestamp, 259173 XP, Reaction Modifier +2 and a single blessing. For the cave approach, use the same command with slot `000000000000000018f15f9b7ad38cd70008519000000000` (`b4enteringcrashsitecave`, SHA-256 `3450254053d2284569a3230f1f9fcc05c13e2f8ca25b7df71d9e69e60ef7dd50`). Enter the cave and approach Brehgo's body. NPC-009 tracks the separate assassin departure report.

#### Shrouded Hills — NPCs, dialogue and quest items

These cases extend [SH-001](#sh-001--shrouded-hills-interaction-follow-up). Related interpreter and quest coverage is tracked in [DLG-001](#dlg-001--dialogue-requires-unimplemented-script-and-game-state) and [QUEST-001](#quest-001--quest-rewards-and-broader-logbook-coverage).

- **INV-002 — Overlapping bridge ogre corpses · Resolved in M88-R.** Middle-click over the overlapping pixels to highlight the next body, then left-click to loot it. The installed bridge regression opens both original inventories on one tile. Each corpse keeps its location and ownership.
- **SH-002 — Molochean Hand bridge encounter · P2 · Crossing and tested encounter accepted in M161.** Two player crossings missed the ambush. S1707 rolled back f2315 because SAT_QUEUE_NEWSPAPER lacked support. RS now records priority and ordinary issues with CE's 20 future slots and story deduplication. The installed tile event queues 1190, 1230, 1070. Daily issue rotation and newspaper sellers remain outside this correction. S1705 then activates the placed bridge agent in range. Both tested paths give the agent's own orders (written entry 1150) and amulet as loot. S2955 sets f2711 on death. The automated test dispatched the actual tile event separately from positioning at the ambush.
- **DLG-003 — William Radcliffe does not initiate dialogue · P2 · Tested encounter accepted in M161.** The player could talk manually. S1330.5 rejected GET_DISTANCE to the player in the vicinity loop. The looped PC now supplies position, talking state and nested triggerer. An installed heartbeat starts D1329. The original timing and distance gate remain bypassable.
- **Lukan · M161 materials and peaceful departure accepted natively.** The bluff rejected S1041.10 when assigning a looped NPC's standpoint. S1106.2 rejected PRINT_LINE on the last material and rolled back f1014. Both now complete in the shared interpreter and structural callbacks. Persuasion then combat awards one Fate Point under UAP S1043.3. The [qualified bluff sequence](SAVEGAMES.md#m161-native-follow-up) verifies departure, key use and gate persistence in the installed game data.
- **NPC-010 — Brehgo’s spirit · Natively accepted in M160.** The player confirmed the ordinary route and both reports. [Arbalah’s death callback](QUESTS.md#arbalahs-blessing-and-death-in-the-installed-campaign) preserves the 67/670 mismatch and gives no curse. Native vanilla retains the blessing after death. The accepted [queued speech correction](DIALOGUE.md#scripted-speech-and-map-replies) presents the S2789.9 FLOAT_LINE plea above the spirit.
- **QUEST-006 — Lloyd Gurloes’s Fine Dagger reward · Collection accepted in M161.** The original report saw `unresolved script action 66 at statement 5`. The Shrouded Hills save records the Pure Ore delivery at DLG 1140 line 89 and the elapsed timer flag 2069. Greeting response 9 resumes SCR 1140 at statement 5, creates basic prototype 6051 (serialized 6071) and reaches line 101. M144 verified one reward in the backpack with room and at the PC’s feet with a full grid. The next greeting offered response 10. [Checkpoints and launch commands](#m144-playtest-checkpoints)
- **DLG-004 — William Radcliffe’s disabled responses · P2 · Needs reproduction.** With William’s dialogue open, try selecting the greyed-out responses. They cannot be selected. Responses whose authored conditions are met should be selectable. Record the affected lines and character and quest state to distinguish an intended restriction from a response-condition or action the dialogue system cannot evaluate.
  - **M161.** The retain and 50g sale paths and both matching D1704 replies were available. D1329.125–127 have distinct Haggle tests. No blanket change to response eligibility. The original report has no line IDs.
- **SH-003 — Ristezze · Resolved in M86-R.** RPC verified his living greeting, repeat responses and camera bargain. Response 37 moved the original Crash Site camera into the shop chest. Line 370 completed quest 1037, recorded the information about P. Schuyler & Sons and marked Tarant. The installed regression also loots his key after death, opens his locked chest, uses the map to mark Tarant and reads the receipt to advance the story. Image-type documents currently show their item name. Their original full-size artwork remains pending.
  - **M161 native findings · Authored repeat.** Both `ristezzeloop` and `ristezzeringagain` have 1037 Completed and 1011 Accepted via D1040.367. The PC retained ring 2804 at story 1. CE's inclusive `ss -1` still allows line 32. The G.B. and metal questions link back to each other at 119 and 108. Responses 107, 124 and 113 terminate. No replacement dialogue was queued. The completed bargain and imprint stay unavailable. [Trace and controls](QUEST_COVERAGE.md#m161-native-findings).
- **QUEST-002 — Doc Roberts · Resolved in M86-R.** SCR action 7 calls the walk script at statement 30. Doc's own movement triggers his new bank standpoint. The installed encounter regression accepts his offer, recruits him as a forced follower, activates the three robbers, checks his combat allegiance and dispatches their deaths. His heartbeat disbands him and opens reward line 186. The reward weapon's InsertItem script reveals it in the backpack.
  - Combat targeting now reads the same scripted `OF_OFF` state as scene projection, interaction and collision. Previously a visible robber could reject an ordinary attack. RPC completed quest 1060 through combat with Doc in the party. The installed regressions also cover all three robbers before activation, a Tarant actor moved beyond its original sector and the Crash Site passengers' scripted deactivation.
  - **PROG-003 — Reputation awards and recognition · P2 · M149 scope native-accepted.** The player confirmed Hero replacement, Outlaw recognition and persistence after reload. The M101 playtester previously saw *Hero of Shrouded Hills* (1049) and its original description in the Classic **Logbook → Reputations** spread after completing Doc Roberts’s quest. Doc’s reward dialogue (1280, line 186) completes quest 1060 and grants the award. M101 added acquisition times, logbook presentation and NPC recognition.
    - **Headless evidence.** Neither original save starts with Hero. A separate copy with Hero verified +15 with an origin-1 resident, then −500 relative to base when line 10 replaced it with Outlaw (1050). The unmodified Esquire route changed a town guard’s reaction from 38 to −462. A fresh process restored that reaction, one dated award and the logbook notice. The Raethrys route left the same guard at 52. Ordinary NPC hover previously omitted disposition (UI-022). [M101 evidence](https://github.com/xi-void/arcanum-rs/pull/108) · [Final Codex review](https://github.com/xi-void/arcanum-rs/pull/108#issuecomment-7352951976) · [Passing CI](https://github.com/xi-void/arcanum-rs/actions/runs/46931973520)
- **SH-006 — Bank robbery dialogue and alarm · P1 · Resolved in M149.** The player [confirmed both branches in native play](#m149-native-checks). Before the fix, replies 15 and 11 on the [two checkpoint copies](#shrouded-hills-bank-checkpoints) both failed with `unresolved script action 36 at statement 27`. Esquire already had Outlaw at line 10, but the key still belonged to the teller and the rejected continuation did not commit flag 2116. M101’s earlier action 74 fault did not recur.
  - **Mage.** Load `raethrysbank`, choose the withdrawal threat ending in “Reach for the sky!” and select “You'll regret that...” after the teller mocks the idea of using a sword or spell. From DLG 1279 line 13, reply 15 (low-intelligence variant 17) jumps straight to SCR statement 25. Leaving politely via 14/16 ends the dialogue.
  - **Firearm.** Walk Esquire to the counter with the Repeater Rifle equipped. Surrender line 10 gives combination **12-03-70**. Replies 11/12 set 2116 and 2126, deliver the original key 4409 (`2:47a5c5de092f5d469f40247c71041d4f`), set local flag 2 and both standpoints, order a run and raise the alarm. If Doc Roberts (6560) is nearby, the script queues his shout and attack before it checks for guards. [Branch and reward table](QUESTS.md#m149--shrouded-hills-teller)
  - **Shared guard response.** The [installed regressions](../src/content/world/interaction/tests/bank.rs) now reach statement 29 on both hostile branches. Each selects one bank guard (6566) in the original scenes. Combat history records attacks on the PC. The faction scan previously recruited the teller too, overriding her escape. [CE, executable and packet evidence](SCR_COVERAGE.md#m149-bank-dialogue-and-alarm)
  - **Persistence.** Separate processes reloaded both encounters with their hostile participants, flags, inventory ownership and reputation intact. Stale selections could not repeat the transaction. Speaking to the surrendered teller again can repeat her cry at statement 5. Turn-based initiative suspends her run. Switching to real time resumes it. With guard and Doc absent she reached (90232, 84175) and cleared the order.
- **PERF-001 — Persistent outdoor slowdown after Doc Roberts’s bank robbery · P1 · Resolved in the simulation.** The completed save held 36 overdue corpses. On each eligible combat tick, decay searched every projected scene row once per absent body. In 31 ticks that produced 992 unsuccessful searches outdoors in Shrouded Hills, 899 in the church and 1,116 in Tarant. All three counts fell to zero. The active actor list now limits decay dispatch to present actors. Doc had already left the party, with no outstanding callback or movement order in that save.
  - CE schedules one decay event per dead critter after one game day (`critter.c`, `critter_decay_timeevent_process`). The installed regressions cover active expiry, expiry while away, return from Tarant and native-save restoration in a fresh process. Eligible items retain their IDs when transferred to the ground or a junk pile. CE's two-day item timer applies to eligible drops. The recovered shop key stays with the player.
  - On an i5-6300U, a single headless release executable alternated both implementations on identical per-location checkpoints. Each had five warm-up ticks and 31 measured ticks at 100 ms simulation intervals, repeated five times after a discarded warm-up run. The machine was 88–91% idle before measurement. Median/p95 combat and AI tick latency in milliseconds went from 35.51/42.80 to 0.18/0.32 in Shrouded Hills, 29.34/35.61 to 0.013/0.018 in the church and 43.27/90.53 to 0.52/44.09 in Tarant. The Shrouded Hills checkpoint used normal party travel so Virgil arrived with the player. A continuous church visit, outdoor return, Tarant arrival and reload also produced zero off-sector decay searches. Native frame pacing awaits manual acceptance.
  - **Tarant performance follow-up.** Both implementations completed 14 of 14 NPC route steps per 31 ticks with 98 actors present. Each step rebuilt the active scene through `SectorCache::activate`, accounting for 9.48 ms of the corrected 10.07 ms mean tick. Pathfinding averaged 0.03 ms and corpse processing 0.08 ms. Incremental scene updates after movement are a separate performance opportunity.
- **QUEST-003 — Constable Owens · Resolved in M86-R.** All three bridge crew members run Dying script 1043. The third death sets flag 1016 and grants a fate point if the alternative resolution flag 1015 is clear. RPC verified the assignment, all three deaths through combat, and Owens's turn-in at line 125. The journal completed quest 1032 and the player gained 50 coins and 1,000 XP. The installed regression checks the repeat greeting after payment.
- **INV-003 — Joachim’s note and Virgil · M86-R regression control.** Picking up the note runs InsertItem 1691. Reading it runs Use 1567. Virgil's NewSector callback gives the inn-near-the-bank hint in Shrouded Hills. His entry onto the room tiles drives lines 24 and 25 of dialogue 1687. The note conversation sets flag 2301 on opening, which also stops its delayed repeat. Track the post-M155 [reading fault](#quest-030-joachims-note-to-virgil) and [missing reaction](#dlg-012-virgils-room-entry-reaction) separately.
- **NPC-005 — Cannot start conversation with Virgil inside the Shrouded Hills church · P2 · Needs investigation.** A player reported that Virgil was present in the church but attempting to talk to him did not open dialogue. The original conditions remain unverified. In a separate investigation, record party and quest state, check Virgil's installed dialogue attachment and greeting conditions against CE, and compare the same interaction inside and outside the church.

- **SH-004 — Shrouded Hills herbalist missing · P2 · Open.** Visit the herbalist’s expected location in Shrouded Hills. The NPC is missing from the world, so the expected interaction is unavailable. Original mobile placement, visibility or activation conditions may be involved. SH-001 records the working Black Root Herbalist greeting and barter at that separate location.
- **SH-005 — Shrouded Hills guard training · Resolved in M91-R.** SCR 1934 asks for the speaker's area before choosing a greeting. The interpreter previously accepted only a player-area lookup supplied by a sector event. SCR action 84 now follows CE's `area_of_object` for the selected object's location. DLG 1934 offers Dodge, Melee, Throwing and Spot Trap. The bow guard's separate DLG 2877 offers Bow and Prowling. The original training dialogue checks eligibility, quotes a price, and charges on acceptance.

M86-R verification used installed resources, Rust tests and semantic RPC. Native input, follower navigation through the inn and presentation remain for manual acceptance.

#### Shrouded Hills bank checkpoints

Player reports from 2026-12-15. Slot IDs are filenames without `.ars` in `$HOME/.local/share/arcanum-rs/saves/`. Names, state and whole-file hashes were read from the originals. Use copies for replay.

| Embedded name | Slot ID | SHA-256 |
|---|---|---|
| `raethrysbank` | `000000000000000018f1661f429d74130008896500000000` | `a9cd9be7e695a4cbbbc1120f17cad7988fe61963ee5f13dfc6be041d69f94dd0` |
| `esquireb4bank` | `000000000000000018f1673f588eafd10008896500000004` | `58e1e12a94938b6ee5017975ff33049865afc6b0cf0d7c528bea11ffb2ba7cac` |
| `esquirecantlootsafeeither` | `000000000000000018f1675c9c6687960008896500000005` | `0eccdbb50c6f8ae372e1b5bcdac1f96e256f7ed8b4265a446e57a8c3119f164f` |

All three have accepted Jacob Bens’s quest 1059 and already know the combination (2126). The first two lack flag 2106. The third places Esquire at (90242, 84167) with 2106, Outlaw and the back-room key, but without 2116. That snapshot alone cannot establish which teller effects committed before the fault.

**M149 headless verification.** All six teller regressions passed, including two fresh-process reloads. The M148 safe, rollback and timer controls passed, including a separate replay of `M148 Pending - Individual`. The only failure in the 11 controls matched the M143/M144 baseline. In Doc’s separate quest 1060, SCR 1310 still rejects all three robbers as unavailable at `npc/tests.rs:281`. This occurs during their activation, independently of the teller’s Doc response.

#### M149 native checks

**Passed.** The player confirmed both robbery branches, the alarm, hostility, key delivery, teller escape, Hero replacement, Outlaw recognition and reload behavior.

- **No guard present · Non-blocking vanilla comparison.** The player still received Outlaw. [Installed DLG and SCR 1279](SCR_COVERAGE.md#m149-bank-dialogue-and-alarm) grant the award before checking for guards. Compare the same firearm threat in vanilla with no guard nearby and check the reputation at surrender and after continuing. No divergence has been established.
- **Nighttime robbery · Separate, non-blocking check.** The nighttime route remains unverified.

**Preserved checkpoints.** Run from the repository. The isolated store contains byte-for-byte copies of the first two slots above and five additional saves. Save any further progress to new slots.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m149-playtest" ./target/release/arcanum-rs play --windowed --ui classic --no-rpc
```

1. **`raethrysbank`** — Threaten the teller, then leave politely. Repeat and choose “You'll regret that...” instead. Only the second choice should bring the guard into combat. The teller keeps the key and no Outlaw award appears.
2. **`esquireb4bank`** — Approach the counter with the rifle equipped. Threaten and continue after the combination. Check the cry, one back-room key, Outlaw in **Logbook → Reputations** and the guard attacking. Turn-based combat pauses the teller’s run. **Space** switches to real time.
3. **`M149 Hero and Doc`** — This Esquire copy starts with Hero and Doc relocated near the counter. Repeat the robbery. Outlaw should replace Hero. Doc should shout and join the guard.
4. **`M149 No guard`** — The bank guard is switched off and Doc is away. Check the teller’s alarm and uninterrupted run. Compare with **`M149 After escape`**.
5. **Restart** — Reload each outcome. **`M149 Dismissal`** and **`M149 Outlaw`** also resume the two original encounters after the guard attacks. Check ownership, local reaction and a single dated award on surrender. Later contact may repeat the cry.

#### Shrouded Hills — World interactions

- **SH-007 — Bank safe gold transfer blocks at InsertItem · P1 · Resolved in M148.** The player confirmed all eight native acceptance checks passed. In [`esquirecantlootsafeeither`](#shrouded-hills-bank-checkpoints), opening the adjacent safe previously worked but taking the gold reported `unresolved script action 14 at statement 7` from `Arcanum2.dat`. Raethrys also failed to loot it. M101’s action 53 fault was an earlier Use failure.
  - **Access.** The ordinary lock on safe 3044 at (90242, 84166) starts clear. [CE checks access before Use](https://github.com/alexbatalov/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/ui/inven_ui.c#L570-L589). In `Arcanum2.dat`, `scr/01346shrouded_hills_safe_use.scr` (0–6) prints line 2 and denies loot without 2126. With 2126 it clears the lock, sets 2106 and allows loot automatically. The winning DLG 1278 (`Arcanum5.dat` over `Arcanum3.dat`) accepts quest 1059 at reply 86 and grants slip 5218 and 2126 at line 90, independently of the teller.
  - **Receipt.** In `modules/Arcanum.dat`, safe `2:98eda831fc12d4118f1d00e02920220c` owns one 500-gold stack (9076, `2:f940df77fe12d4118f1d00e02920220c`). [CE passes the recipient as triggerer and the incoming item as attachee even on merge](https://github.com/alexbatalov/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/item.c#L3721-L3760). InsertItem slot 21 runs `Arcanum2.dat`’s `scr/01309money_in_safe_ins.scr`, setting 2482 and, with 2126, setting 2341 and scheduling the deadline. The existing `inventory.rs` transaction stages those effects until placement succeeds.
  - **Statement 7, `SAT_DIVIDE`.** [RS](../src/content/script.rs) follows the installed executable’s signed division. CE adds the operands for a nonzero divisor. See the [executable evidence and upstream reproduction](SCR_COVERAGE.md#sat_divide-discrepancy).
  - **Statement 8, `SAT_CALL_SCRIPT_IN`.** Actions 54/55 lacked focus 0 for the [delayed attachee](https://github.com/alexbatalov/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/script.c#L1981-L2012). RS now resolves the original player or NPC triggerer as owner independently of the scheduled triggerer. Here both are the player. SCR 1309 divides `(24 − pickup hour) × 3600 + 43200` by 8. Action 54 multiplies the delay by 8 (`0x4487a9`).
  - **Deadline.** DLG 1278 promises noon the next day, but the relative delay retains minutes and seconds. In the RS headless test, Esquire’s 11:06:56 pickup triggered the callback at 12:06:56 the next day (game seconds 212816 → 302816). SCR 1308 (`Arcanum2.dat`, `scr/01308jacob_bens_didnt_get_money.scr`, entry 0) sets 2115 unless 1059 is completed or botched. An unpaid accepted job stays accepted. Jacob’s SCR 1278 then prints line 136 and blocks payment.
  - **Installed headless regressions** in [bank.rs](../src/content/world/interaction/tests/bank.rs) verified denial, slip access, individual pickup and Take All. Both Esquire copies went from 94,734 to 95,234 gold once and produced identical saved gameplay state. The safe stayed empty across reopen and reload. A fresh process restored the flags and one pending call. Full-pack rejection preserved objects, money and script state. Completed and botched (Jacob’s Dying SCR 2072) jobs ignored the stale deadline.
  - **Payment.** Jacob was hostile in Esquire’s pre-deadline state, so the timely test used a separate character who obtained the slip and gold without the teller. Replies 9/15 require accepted 1059, 2106 and at least 250 gold. The standard dialogue took the shortfall branch at 249. At 250, reply 9 deducted 250 and line 108 completed the job once (+1,000 XP, −25 alignment). A repeat produced line 111.
  - **Non-blocking verification.** Compare the exact deadline in live vanilla after a pickup partway through an hour. Check the gold balance and quest outcome for low-intelligence reply 15, which lacks reply 9’s explicit debit. Both comparisons remain open. [M149 teller and reputation checks passed](#m149-native-checks).
  - **Preserved regression fixtures.** Run `XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m148-playtest" ./target/release/arcanum-rs play --windowed --ui classic --no-rpc` from the repository. Load Esquire separately for the full stack and Take All. Reopen, save to a new slot and reload. The two `M148 Pending` saves start just after pickup. Compare `M148 Before combination` and `M148 With Jacob's slip`. From `M148 Pay Jacob` at the inn, pay promptly on one copy and wait past next noon on another.
- **WORLD-003 — Open windows block traversal · Resolved in M92.** Collision treated the wall behind an open window as solid. Eligible actors can now cross straight through the opening from either side. The installed Jongle Dunne regression approaches the south window from outside, checks its night lock, opens it during the day, crosses the sill and restores the open state on reload. Fixed bars still block passage. The M92 manual playtest confirmed that traversal works.
  - Release RPC confirmed the player walked from (90272, 84179) to (90272, 84178) with collision enabled and the south window on frame 1. The nearby barred window reported one fixed, closed pose.
- **Window traversal animation · P2 · Open.** During the M92 manual playtest, the player used the ordinary walking animation when passing through an eligible window. In vanilla the character grabs the ledge and climbs through. CE routes the crossing through `AG_JUMP_WINDOW` in `anim.c`. Preserve the working traversal verified in WORLD-003 when restoring the pose.
- **WORLD-004 — Destructible object HP not displayed on ordinary hover · P2 · Open.** During manual playtesting, the Shrouded Hills steam-engine control box became inspectable and showed its HP only while Ctrl was held. Ordinary hover also failed to show structural HP for chests and other containers.
  - **Technologist campaign.** Hovering containers did not show the expected information panel with container health and lock status (locked, unlocked or jammed, where applicable).
  - **Expected.** Ordinary hover over the steam-engine control box, chests, other containers, and portals displays the object’s name and appropriate contextual information in the Classic HUD without Ctrl. Include current structural HP only where the original CE rules give the object applicable durability. Portals retain their original destructibility, including any door-specific exceptions. Preserve CE’s inspection and durability exceptions for other objects as well.
  - **Investigate.** In a future interaction-compatibility pass, trace object picking through to the HUD display. Assess hover inspection independently of ordinary click interaction and attack eligibility. Ctrl modifies forced-attack targeting only.
- **WORLD-009 — Container near Lukan’s camp stops at 2 HP · P2 · Open.** In Shrouded Hills the player continued attacking the container, but it stayed at 2 HP. The HUD also reported `Ground ART unavailable: missing ground ART name`. Whether the ART diagnostic is related to the failed destruction remains unverified. Raise to P1 if this blocks required access or loot.
- **NPC-002 — Stationary church rats · P2 · Open.** Enter the Shrouded Hills church and observe the rats near the steam engine. They remain stationary instead of exhibiting their original movement. Ambient NPC movement goals, standpoints or script activation may be involved.
- **QUEST-004 — Steam-engine control box · Resolved.** The installed control box takes structural damage. Its Bust script damages the adjacent engine, whose own Bust script sets flag 1017. The player accepted quest 1034 at dialogue line 105, broke the box, and returned to Jongle through response 52. Line 121 completed the quest and transferred two healing potions. Breaking the box before accepting also enabled the original response 106.

#### Combat targeting and loot

- **Rapid attack clicks during a swing · Resolved.** The maintainer confirmed the fix in native playtesting. In the [installed combat regression](../src/content/world/inventory/combat/presentation.rs), two orders 1 ms apart originally spent 10 AP for two 5 AP misses. The second order replaced the first swing before its action frame. Both outcomes were logged. CE checks active goals in `intgame.c` and consumes AP in `AGbeginAnimAttack`.
  - **Regression coverage.** In ordinary and fast turn-based combat, repeated orders during the swing now cost no extra AP and queue no follow-up. A fresh order works when the last frame ends. The [control box test](../src/content/world/inventory/combat/objects.rs) also checks that repeated clicks cause no extra damage and real-time attacks still repeat on cooldown.
- **COMBAT-003 — Overlapping actors obstruct target selection · Resolved in M88-R.** The ordinary pick follows sprite opacity, scale, depth order and roof occlusion, as in CE’s `sub_43D9F0`. Middle-click adds an explicit way to cycle through overlapping actors. Hover and attack use the same selected identity. The bridge regression selects both living actors before repeating the check on their corpses.
- **COMBAT-004 — Combat cursor persists after combat · Resolved in M88-R.** Leaving combat clears the pending attack order and hover target. The HUD reads the current stance and hovered target each time it chooses a cursor. The control-box regression exits with an outstanding repeat and verifies that the attack cursor and further strikes stop.
- **COMBAT-005 — Repeated clicks on destructible scenery · Resolved in M88-R.** Ctrl + left-click orders an attack. In real time, further strikes use the weapon cooldown and stop when the object breaks or the player cancels the order. During an active turn, ordinary and fast turn-based combat both spend AP for one strike per order. This follows CE’s enabled auto-attack path in `anim.c` (`sub_429760`). The installed control-box regression exercises all three modes.
  - **M161 follow-up · Manual turns and control-box AP accepted natively.** M88-R engaged a foe before its turn-based attacks. In M160 and the first M161 build, manual arming alone left initiative empty. The HUD could show ready AP while movement ran in real time and the controller's 2 AP shot had no turn to debit. M161's Bust feedback occurs after this decision. CE `combat_critter_toggle_combat_mode` calls `combat_turn_based_start` for the local PC even without a hostile. Both TB modes now create the player's subturn, including on restoring old armed saves. A solo turn can end, disarm or switch to real time. Active saves retain spent AP. The existing attack economy handles ordinary costs, overspending from 1 AP for 2 fatigue and rejecting at zero. No scenery-specific cost change. [Both reproductions](SAVEGAMES.md#m161-native-follow-up).
  - **M161 guard hostility · Pre-existing omission, [corrected and accepted](SAVEGAMES.md#m161-final-native-retest).** Both `bb64dfa` and the earlier M161 damage queue omitted CE `combat_dmg` → `ai_notify_portal_container_guards`. In the isolated save, a 12-damage hit cost 2 AP but left Hervor at reaction 85. Even a direct bust left him peaceful. Map 5017 sector 67108865 record 89 at (73,83) uses loose `data/proto/004032 - Scenery.pro`, name 1600, flags 0x30, 200 HP. Only Bust has a damage-related attachment. Arcanum5.dat S2020 damages engine 1601, whose S1107 sets f1017. Neither orders combat.
  - **Trigger.** After TakingDamage permits a party hit, nearby guards or the configured portal/container observer must perceive the offender. CatchingThiefPc can suppress the default. Awake witnesses warn and lose 20 reaction on an intact hit, attacking at their AI threshold. A lethal hit or sleeping witness goes directly to provocation. Hervor (17116, class 5, packet 6) crosses 0 on hit five. This is separate from the S2606/S2605 report, S2604 death and Owens's accusation. Uncredited scripted damage retains its Bust effects without blaming the player. The test room has an open path. Hearing uses the existing unobstructed ray and loud range. Detailed sound attenuation through barriers and stealth modifiers remain outside this check.
- **COMBAT-006 — Ordinary walls selectable with spells, grenades and potions · Closed in M152, [native acceptance passed](#m152-ability-targeting).** M101 first reproduced wall selection in the Crash Site cave. M106 native play reproduced it with spells, hotbar grenades and potions. Melee, bow and firearm targeting behaved normally.
  - **First divergence.** With Harm selected in `walltest`, `update_hover` accepted the first opaque raster from `pick_raster`. Only Pick Locks filtered candidates. The spell and potion handlers checked eligibility later, while `use_explosive` could already have converted an invalid object to its coordinates. M151's impact enumeration runs after scatter, too late to correct the destination.
  - **Correction.** [Ability targeting](CONTENT_FORMATS.md#m152-ability-target-selection) now checks visible candidates in depth order for hover and click. A valid location under the pointer can still receive a ground spell or throw. Ordinary structural walls never receive the object highlight. Locks, living actors, corpses, items and scenery retain their individual targeting rules.
- **COMBAT-009 — Entering combat leaves the player in the exploration pose · P2 · Open.** In the fresh native campaign, pressing `R` changed combat mode but left the player sprite in its ordinary stance, both unarmed and with a staff or other weapon equipped. Expect an unarmed combat stance or a visibly drawn equipped weapon with the appropriate original animation. Trace stance entry through weapon visibility and idle/draw animation selection in CE and Arcanum-RS. UI-014 covers the separate AP display.
- **COMBAT-007 — Friendly combat targeting · Resolved in M91-R.** The combat cursor and attack order now check party allegiance, including controlled followers and allied summons. An ordinary click in combat stance leaves a living ally unharmed. Ctrl + click permits an intentional attack through the same combat path. Arcanum-RS uses Ctrl for the override that CE checks with Alt in `sub_54ED30`. After Virgil joined, RPC rejected an ordinary attack. A forced order produced a player attack roll against him.
- **INV-004 — Empty loot piles remain visible · Resolved in M88-R.** Cleanup previously considered only generated piles. Transfers and Take All now apply CE’s `sub_463540` rule to authored junk piles too. An empty pile disappears. A sole remaining item moves to the pile tile with its original ID. The Crash Site Cave regression covers a rejected transfer, individual transfers, Take All and reload. Live RPC confirmed the pile’s removal and pickup of the surviving item.

M88-R native pointer appearance, middle-click routing and manual gameplay acceptance remain unverified.

#### M152 ability targeting

**Native acceptance passed.** The player confirmed that ordinary structural walls no longer highlight or become selectable object targets. This closes COMBAT-006. [UI-026](#ui-026--ability-cursors-and-targeting-presentation) tracks the separate cursor observations.

The [installed cave tests](../src/content/world/interaction/tests/targeting.rs) use a copy of Raethrys Telvanni's `walltest` at (2082, 2016). The original SHA-256 is `91b8c7b537788c92eab622ba7f66d37d79398f2d23b24156792a47a39ef09ec4`. At one foreground wall pixel the raster belongs to (2087, 2018), while the pointer projects to visible ground at (2085, 2016). The Molotov request uses the latter and spends one of four bottles. A blocked projection issues no request and leaves saved gameplay state unchanged. [Classic cursor checks](../src/viewer/hud/inventory.rs) run headlessly.

Both checkpoints passed headless restore and map validation. The overlap copy changes Virgil's position from (2084, 2018) to (2086, 2017) and recenters the camera. It omits the preview and transient item examination event. For the ignored Rust tests, use `ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test"` and `XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m152"`. The playtest has a separate save directory.

Launch the isolated playtest from the repository root.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m152-playtest" \
  ./target/release/arcanum-rs play --windowed --ui classic --no-rpc \
  --load-slot 000000000000000018f1ac51575e9ac2000a14d600000000
```

1. Select **1 Harm**, **3 Disintegrate**, **4 Molotov** and **6 Light Fatigue Restore** in turn. Try the high cave wall above and left of Raethrys. Expect no wall tint or cost on rejection. Right-click to cancel.
2. Aim **2 Fireflash** and **4 Molotov** at nearby floor and the lower wall edge. A valid ground projection should accept the cast or throw without highlighting the wall. Throw once and check that three bottles remain. Reload between destructive checks.
3. Use **6** on Raethrys. Expect a recipient highlight and one use. **5 Unlocking Cantrip** should reject the wall.
4. Load **M152 Wall overlap** (slot `000000000000000018f1ad457294a9df000a1eba00000000`). This copy places Virgil behind the foreground wall. Aim **1** at his sprite while holding Ctrl. Check that only Virgil highlights, then right-click to cancel.

#### UI-026 — Ability cursors and targeting presentation

**P2 · Closed in M153, native acceptance passed.** The HUD previously
treated all targeted item actions as skills and replaced the cursor with
the ordinary arrow whenever M152 found no eligible aim. The selected
[ability cursor](UI_THEMES.md#m153-ability-cursors) now remains visible
over an ineligible wall. An accepted item recipient temporarily shows
**Use**. Wall highlights, ground projection, reach and costs still come
from the shared gameplay paths. The player's vanilla captures confirm
the potion, salve and thrown-item appearances. Vanilla recipient and
wall comparisons remain open.

**Isolated checks.** [Installed cave tests](../src/content/world/interaction/tests/targeting.rs)
cover selection without spending resources, Virgil outside and inside
potion reach, salve use and ground targeting. [Classic HUD tests](../src/viewer/hud/inventory.rs)
exercise cursor choice and inventory actions headlessly. The playtest
contains unchanged copies of **walltest** and **M152 Wall overlap** plus
**M153 Cave items**. The latter recenters the camera, moves Virgil to
(2082, 2017), assigns the carried Fatigue Restorer to **8** and adds a
Healing Salve, a Stun Grenade and a Greater Healing potion. The potion
replaces the spell in slot **0** on this copy. To regenerate the
checkpoint, run the ignored `installed_m153_cave_items`
test with `ARCANUM_M153_EXPORT=1` in an isolated M152 test store.

Launch from the repository root.

```sh
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m153-playtest" \
  ./target/release/arcanum-rs play --windowed --window-size 1280 720 \
  --ui classic --zoom 1 --no-follow --no-rpc \
  --load-slot 000000000000000018f1bc9f5fc6681e000a71c800000008
```

At 1280 × 720 with the camera centered and zoom 1, the tested points in
window pixels are (540, 240) on the high wall, (520, 425) at the lower
edge, and (560, 360) on open floor.

1. On open floor switch between **6 Light Fatigue Restore**, **7 Healing Salve**, **8 Fatigue Restorer** and **0 Greater Healing**. Expect animated blue for **6/0** and mechanical for **7/8**. Try Greater Fatigue Restore and Morgana's Tears via backpack **Use**. Check `[` and `]` without moving the pointer off its target.
2. Aim **6** at Raethrys or adjacent Virgil, then move off. Expect **Use** and a highlight only within reach. In **walltest** Virgil starts two tiles away. Aim **7** at wounded Raethrys, click once and check that one salve is spent and the cursor clears.
3. Right-click to cancel each selection. Try **1 Harm**, **2 Fireflash**, **4 Molotov** and **9 Stun Grenade** on the high wall above and left of Raethrys. Expect the spell or item pointer to persist, no wall tint and no cost. In **M152 Wall overlap**, Ctrl-aim Harm at Virgil through the wall and cancel.
4. Reload **M153 Cave items** between casts or throws. Try Fireflash and the two throws on open floor and at the lower wall edge. Expect a ground impact without a wall highlight. The throw pointer combines the arrow with the selected item. Check that four Molotovs remain during selection and three after one throw.
5. Toggle combat with **R**. Ctrl-hover Virgil, select Harm, then right-click. Expect the attack pointer to return. Compare vanilla and RS captures with the pointer and active quickbar visible over a recipient and each wall position.

#### Classic HUD

- **UI-025 — Character-sheet crosses display current HP and Fatigue · P3 · Open, player confirmed 2026-12-15.** Open the Classic character sheet while wounded and tired. The red HP and blue Fatigue crosses show the depleted values. Vanilla shows both maxima. The `sheet-health` and `sheet-fatigue` fields in `ui/classic/theme.toml` read current values through `Sheet::text` in `src/viewer/hud/sheet.rs`. CE’s `charedit_ui.c` draws `object_hp_max` and `critter_fatigue_max`.
  - **Acceptance.** Both crosses show the effective maxima at full and reduced values. Damage and recovery change the current HUD readings while the sheet maxima stay fixed. A genuine maximum change updates the corresponding cross. Point spending has a [separate unverified check](#prog-004--buying-hp-or-fatigue-below-maximum).
- **UI-023 — Named NPCs display as “NPC” · P2 · Visual/UI parity · Open.** During native play at the Ashbury cemetery, the Classic HUD labelled Geoffrey Tarellond-Ashe “NPC”. His portrait, reaction of 57 (Neutral), level 12, health (53/53) and fatigue (53/57) displayed correctly. A dialogue response addressed him as Geoffrey. The HUD should show his proper name according to vanilla name-resolution behaviour.
  - **Ashbury native evidence.** `Screenshot_2026-12-02_22-23-21.webp`
  - **Hadrian, Caladon · Corrected in M129.** His unknown description 17157 is “Gnome Priest”. The winning module `Arcanum.PATCH6` game-description table omits known description 30071. The earlier installed `Arcanum.PATCH1` and module archive supply “Hadrian the Archaeologist”. The NPC resolver fills missing known names from eligible lower installed archives, preserving loose and mod overrides. Dialogue and the Classic HUD use the same persistent met state. The first meeting retains the unknown description until conversation closes. **strangeglassdevice** already knows him. The installed replay checks his revealed name on reload. Geoffrey’s native Ashbury report remains open.
- **UI-022 — NPC disposition on ordinary hover · Accepted in native play in M102-R.** The previous HUD showed only the NPC's name. In the player's 800×600 original-game capture, Virgil shows `Reaction: 197 (Love)` and `Level: 100`. In the 1280×720 Arcanum-RS capture he shows `Reaction: 61 (Courteous)` and `Level: 1`. Both place the portrait on the left, the white reaction beneath the name, the level on the right and the gauges below. The player confirmed the presentation and clearing on pointer exit. Installed-data checks cover live score changes from Beauty, equipment, reputation and dialogue.
  - **P2 · Prowling awareness.** Prowling suppresses disposition and Detect Alignment. The HUD shows the installed prowling label. CE also grades the examined NPC's ability to see and hear the PC. The engine lacks that combined awareness query.
  - **P2 · Personal hostility.** CE's `reaction_get` returns zero when the NPC has placed the PC on its personal hostility list. Arcanum-RS tracks encounter participants and numeric reaction but lacks this distinct AI memory.
- **UI-021 — Inventory item classification indicators · Accepted in native play in M103-R.** Classic examination uses the original item-class ART, magickal and hexed name colors, and separate property, power, speed, weight and condition fields. The player's vanilla Charmed Great Sword and Arcanum-RS Magick Staff kept their blue names and classification icons after identification. Both revealed the enchantment and available magick power in the bottom message pane. The player confirmed the Classic presentation against vanilla.
- **UI-018 — Empty ammunition counter · Corrected in M117.** The Classic HUD now follows CE's `intgame_counters_refresh`. It reads owned ammunition for the equipped weapon, including zero, then positive personal weapon mana, then gold. Item-spell uses are a separate resource. The player's Short Bow, Rifle, Tesla Gun, Flame Thrower and Arcane Staff screenshots supplied the native references. Installed-data checks cover equipment changes, projectile release, ammunition transfer, and a Mage's Dagger spending, saving and recharging its mana.
  - At 800×600, the optimized Vulkan game matched the five reference counts of 70 arrows, 1,015 bullets, 1,038 charges, 83 fuel and 80 staff mana. Dropping and picking up the Rifle's ammunition changed its HUD count from 1,015 to zero and back. The Mage's Dagger displayed 10 mana. Equipping the Shocking Staff restored the player's gold count.
- **Classic HUD draw-count test · Resolved.** M82-R restored the clock pointer, but the test still expected 35 draws. M85-R and master `b48a180` submitted the same 36 draws at 100%. CE's `intgame_clock_refresh` draws interface ART 216 (`TimePnts.ART`) over the time strip. The corrected check asserts the exact total and the order of the clock face, strip and pointer at all four tested scales.
- **UI-011 — Character-sheet button and level-up sound · Accepted in native play in M119.** The player confirmed both the level-up sound and the character-sheet notification. CE's `level_recalc` sends one level message per gained level. `intgame_message_draw` plays Effects sound 3005 (`level_up.wav`) on delivery. The Classic package uses interface ART 561 (`Char_ON.ART`, one 34×34 frame) for the red button and 169 (`Char_But.ART`) for normal controls.
  - **Acknowledgment.** The player's vanilla level-33 captures show red immediately after gaining a level, normal with the sheet open and one point still available, and normal again after closing. CE's `charedit_open` acknowledges the local player's notice. `intgame_toggle_primary_button` ignores new activations while a character editor is open. Opening Schematics or a follower's sheet preserves an existing notice. Point allocation is independent.
  - **Save/load.** CE saves the selected primary-button ART. Arcanum-RS stores the acknowledgment state and dispatches audio only for live level gains. Older saves start with the normal button because they have no acknowledgment history. [Native acceptance steps](#m119-native-acceptance)
  - **Visual verification.** The original-size Vulkan render places the red 34×34 button at (4, 2) inside the game viewport, matching the player's vanilla capture. The Readable Classic regression also renders the notification at 1920×1080 and checks the scaled control's hit area.
- **UI-012 — Missing experience progress bar · P2 · Open.** With the Classic HUD visible, gain XP and check progress toward the next level. The original experience progress indicator is absent. Check the original HUD artwork and how it reflects authoritative XP and level state. Any restoration should use the shared theme components and bindings.
  - **Technologist campaign.** The player saw no progress update in the experience bar on the lower Classic HUD.
- **UI-013 — Written documents lack their original viewer · Corrected in M89-R, awaiting manual acceptance.** Manual playtesting found the world still visible after reading an item. RPC reported the resolved document, but the HUD omitted the reader’s paper and text from its draw list. Both layers now draw over the gameplay area. An offscreen Vulkan regression matched Joachim’s rendered note to its original paper and ink. Installed-data tests cover the book’s page arrows, pointer capture, closing the reader, and the original newspaper artwork and text. For manual acceptance, open a note or newspaper from inventory, turn a book forward and back, and close the reader using its lens or Escape.
  - **Loose handwritten note arrows · P3 · Deferred.** The player confirmed that the arrows turn pages correctly. Their original artwork shows a rectangular background or outline against the wood or parchment. The player would prefer transparent arrow backgrounds. This visual preference concerns only the artwork. Navigation geometry and document typography are outside its scope.
- **UI-014 — Action-point indicators appear late · P2 · Corrected, awaiting manual acceptance.** Earlier playtesting found that the AP counter and bar appeared only after a subsequent action or state transition. In the latest native playtest, pressing `R` to enter turn-based or fast turn-based combat left the AP bar hidden until the second turn.
  - **Expected HUD behavior.** Pressing `R` to enter either turn-based stance should show the bar and counter immediately, even before an opponent joins. Both stay visible at zero AP and while another combatant acts. If an enemy acts first, show a waiting-for-turn state, then display the player's actual AP as soon as their turn starts.
  - Combat stance controls visibility. Turn ownership determines the waiting state, and AP determines the count. Displaying the indicators must preserve encounter creation, scheduling and turn order, including who acts first.
  - The HUD previously required an encounter participant list before showing AP. It now previews the player's Speed (minimum five) on stance entry, shows “0 AP (waiting)” while another actor takes a turn, and reads the player's remaining AP on their turn.
- **UI-015 — Character-sheet world preview extends beyond the glass · P2 · Cosmetic · Open.** The Classic character-sheet world preview renders outside its intended circular glass aperture. It should be clipped to the original circular opening. The reference is the original Arcanum/CE character-sheet composition. This is a visual clipping issue with no known input defect, deferred to a future Classic UI polish milestone.
- **UI-017 — Classic typography · M111 implemented · Player acceptance pending.** The player reported softer type in *The Orcish Question*. At 800×600, the supplied vanilla and CE first-page captures and the Arcanum-RS offscreen Vulkan render have the same title, line breaks and column starts. In the two 200×290 text columns the RGB mean absolute difference between vanilla and RS is under 1.2 levels per channel (0–255). Vanilla exhibits low-bit-depth color steps. CE's supplied image presents the 800×600 client at 1.8× inside a 1920×1080 frame.
  - **Book metrics.** Entry 1410 ends its title paragraph with a newline. Previously the reader dropped that final 15-pixel line and based tab indentation on the space frame. Casablanca16 advances 3 pixels for a space and 7 for its last frame. With TIG's 20-pixel tab adjustment the indent increases from 23 to 27 pixels. Both columns now match the vanilla first spread without a book-specific offset.
  - **Dialogue.** In `dialogue_virgil.png` and `dialogue_ce.png`, “What can I answer for you?” measures 139 native pixels in Flare12. The previous Flare14 assignment measured 158. The first three responses measure 244, 157 and 185 pixels in both clients, on a 19-pixel pitch. `dialogue.png` shows the constable's three centered speech lines at 196, 157 and 136 pixels in a 200-pixel strip. The two clients show different farewell strings for Virgil.
  - **Inventory and render path.** Vanilla inventory frame `20261203-092026/0005.png` shows an attack value of 29. At a palette intensity of at least 200, those digits span 22 rows in LatinXCN30 and 11 in the previous Cloister18 face. CE uses LatinXCN30 for the player totals and centers Cloister18 in the five counter boxes. M111 also separates palette-tinted glyphs and shadows from source alpha, uses the ART advances and line pitch, and corrects fractional-scale sampling at texel boundaries. See [Classic font sources and roles](UI_THEMES.md#assets-and-fonts).
  - **Vulkan and player verification.** The Intel HD 520 offscreen book test passed at 800×600/100%, 1280×720/125% requested (120% viewport fit), and 1920×1080/175%, with world zooms 1, 2 and 3. It retained the same ink texture. The test accepts an optional `ARCANUM_BOOK_CAPTURE` path to a new PNG. For player acceptance, open book entry 1410 or Virgil's questions at the two widescreen sizes, change world zoom and check the text against the surrounding artwork. Also check the inventory totals, logbook strike, sheet values, damage captions and Options lettering in normal play.
  - **[M165 attribute colors](#m165-inventory-attributes-poison-and-traps).** Advancement rows retain their separate learned, next and locked colors.
  - **Extended reading.** The player withheld native acceptance of the original bitmap type at widescreen sizes. Readable Classic now offers separate item, book, dialogue and character styles. Their package defaults use IM FELL English Regular. The player's configuration also uses IM FELL English for HUD, journal and combat. Reproduce the comparison with the first spread of book 1410, Virgil's opening conversation and a populated quest log. Readability and physical response selection at the player's preferred HUD scale await player confirmation. [Preset and overrides](UI_THEMES.md#classic-typography)
  - **Widescreen comparison.** With `ARCANUM_GAME_DIR` set to the installation and `ARCANUM_TYPOGRAPHY_CAPTURES` set to an existing output directory, run `cargo test --locked --features windowed --bin arcanum-rs installed_typography_presets_at_widescreen_reading_sizes -- --ignored`. It writes offscreen Vulkan PNGs covering both presets at 1280×720 and 1920×1080. The journal fixture seeds three additional installed quest descriptions. The comparison also checks every word across the book's spreads and hit testing on a wrapped choice.
  - **M112 document typography.** The player supplied vanilla references for Joachim’s note, M’in Gorad’s letter to Loghaire, the Bates–Schuyler telegram, the Franklin Payne Tarantian and the Hunley Vendigroth Times. Readable Classic now distinguishes manuscript passages, printed books, newspapers and telegrams. Installed checks exercise the signed messages, mixed-font journal, telegram form and both newspaper layouts. The player confirmed that multipage notes are expected and that loose-note arrows turn the page. Native reading comfort, navigation in other document types and closing the panel await player confirmation. [Roles, native examples and fitting](UI_THEMES.md#written-documents) · [Tarantian paperboy gameplay](#tarantian-newspaper-boy)
  - **M112 hardware comparison.** On Intel HD 520 Vulkan, all 12 paired M111 and M112 Original Classic PNGs matched byte for byte at 1280×720 and 1920×1080. The first spread of *The Orcish Question* also matched under Readable Classic at both sizes. The installed note checks reach Joachim’s signature on the continuation and M’in Gorad’s signature on the first sheet.
  - **Fixed fields and Save/Load.** The player reports improved book and inventory-description readability. Previously, several counter and sheet font profiles lacked mappings, quick-slot badges rasterized at 100%, and Save/Load always drew through the bitmap menu font. Readable Classic now uses inventory, character and HUD roles in those fields. CE's `inven_ui.c` centers gold and the four ammunition counts in 58×20 rectangles. For native acceptance, check a large gold or ammunition balance, sheet statistics, and the last characters of a long save name at both widescreen HUD scales. Panel inscriptions baked into original ART retain their original lettering.
  - With the same game and capture directories, `cargo test --locked --features windowed --bin arcanum-rs installed_readable -- --ignored --test-threads=1` checks the slot list, inventory, sheet and quick-slot badges. The Vulkan captures use the package fonts. The inventory fixture displays 1234567890 gold and 1234567 arrows. The save fixture tests an 80-character name at a fractional window fit.
  - **Character creation and hierarchy.** Creation formerly drew through the bitmap menu helper. Inspect Initial Stats, the background description and the editable name in New Game → custom character at both widescreen scales. The same installed suite captures the original and readable character creation and item examination panels. The book check covers the original illustration font and centered verse. Main-menu buttons remain Morph ART. Reading comfort and physical input remain for the player to confirm.
- **UI-019 — Incorrect colors in the Classic skills panel · Corrected in M117.** The theme loaded `skill_ro.art`. CE uses interface ART 274, `Skill_Rot.ART`. The replacement matches the four skill wells and centered caption in the player's vanilla Pick Pocket capture. Spells and Skills now stay selected while their face hides over the world, and reveal it again over the lower HUD. Installed tests cover both typography presets, mutual exclusion, control hits and the ten original button-help messages. The player confirmed that physical hover on Spells, Skills and Combat Toggle and the latched panel's hide/reveal behavior match vanilla in the release build.
- **UI-020 — Missing introductory page for schematic disciplines · Resolved in M116.** The Classic schematic book now loads each of the eight title pages and its authored component display from installed MES/ART resources. Discipline tabs, page turns, Found/Learned view changes, and close/reopen preserve the CE page-selection behavior; degree pages still use the existing crafting path. The visual pass restores the authored readiness arrows and lens frame, and aligns the Smithy and Therapeutics selected tabs. Verified with installed-resource and navigation regressions, successful crafting of the installed Healing Salve recipe through the existing Combine path, and optimized Vulkan captures across both Classic typography presets and 1280×720/1920×1080. The player confirmed that native acceptance passed after the visual fixes.

#### World map

- **INPUT-002 — World-map keyboard scrolling · M121, WASD confirmed in native play.** The modal input handler handled only arrow presses. WASD and arrows now share the camera's held-key timer, speed and diagonal normalization. The atlas consumes press and release and clamps its own view. CE's `wmap_ui_handle_scroll` polls held arrows in the detail view. [Map controls](MAP_UI.md)

### LOCK-001 — Remaining access dependencies

- **Wider access work · P2 · Deferred.**
- **Original keyring · Resolved in M115.** The player confirmed that native Arcanum-RS acceptance passed. Their vanilla reference shows 13 keys and a weight of 1 stone. CE's `item_insert` sweeps carried key objects when the first ring arrives. Later keys append their lock codes to the preferred ring, including duplicates and code zero. The first populated ring takes precedence, otherwise the last empty one does. An incoming second ring transfers its contents in reverse order and stays in inventory as an empty item.
  - The installed Key Ring is basic prototype 13061, serialized 13081. Its ring flags are zero and its item flag is `OIF_NO_NPC_PICKUP`, which CE checks when AI searches for ground loot. Ordinary inventory transfers remain available. Castleton's General Store in Tarant has it in stock source 2. Both inventory icons occupy one column by two rows. Examination shows the count and the journal's Keyring Contents tab lists names from `mes/gamekey.mes`. Stored keys contribute no additional carried weight. Dropping, transferring or destroying the ring moves or removes access with it. Vanilla has no individual retrieval operation.
  - Installed regressions bought the ring at Castleton's, picked up a later key, opened the Magick Shoppe private door and the Iron Clan Chest, and confirmed the public after-hours lock still rejected the ring. They also covered dropping and recovering the ring across reload, transferring it to a chest, map transitions, and old saves. Headless UI checks exercised both typography presets at 800×600, 1280×720 and 1920×1080.
  - **Native check with isolated saves.** From the repository, run `XDG_DATA_HOME="$PWD/target/m115-native" target/release/arcanum-rs play --debug --no-rpc --map 5000 --center 62136 65665`. Use the same data directory when relaunching. At noon, visit Castleton's near (62154, 65659). Before buying, use the console to grant the original Iron Clan Key (`player additem 12081`) and an unassigned key (`player additem 12080`). Buy the Key Ring and examine it. Expect one ring, two keys, and 1 stone. Check both names in the journal.
  - Visit the Magick Shoppe (`coc 5000 62028 65624`). Try the private door at (62030, 65626) before taking the shop key. Pick Pocket either magician for the Magick Shoppe Key. A reserved Pick Pocket Fate Point makes the attempt reproducible. Expect three keys, the same weight, and access through the private door. Drop the ring, check the journal, then recover it. Save in a new slot, exit, and reload that slot. Visit Bates Mansion (`coc 5011 80 102`), then return to Tarant and open the Iron Clan Chest at (61985, 65605) with the recovered ring. For visual acceptance, compare the ring examination and journal at the usual HUD scale and a widescreen scale with each Classic typography preset.
- Player use of keys carried by followers remains open. M114's follower door checks can use a key carried by the player. Eligible locked containers can be broken open.
- Pick Locks and Unlocking Cantrip change the original lock bit. Ordinary use still checks jam, magical hold and original Unlock and Use scripts. A successful Cantrip on a jammed lock leaves it jammed.
- Lock attempts expose the authored guard notification, loudness and outcome. Guard hearing, Catching Thief scripts and responses to lock attempts remain deferred. Difficulty adjustments for lockpicking, timed equipment enchantments and party-assisted skill use are deferred. The pick delay represents the original work interval. Lockpicking still lacks a dedicated character pose. Cantrip uses its original caster and target EyeCandy. Other spell execution and character dependencies are tracked in MAG-001 and PROG-001.
- **Bates Mansion gate · P1 · M172 correction, native check pending.** The player had to break the gate to leave after killing Bates. The same `unresolved script action 5 at statement 1` occurred after the captain granted admission with Bates alive. With f1024 set, [S1151](SCR_COVERAGE.md#tarant-script-diagnostics) removes its own Unlock attachment and allows normal opening. Only a successful use consumes that attachment.
  - **Physical lock.** Gate (61998,65660), name 806, starts with flags 17. The party lacks key 64. S1060.64 sends mode 2 to action 53, which permanently unlocks the gate. Treating the mode as a boolean left it locked even with the captain's permission.
  - **Regression checks.** Use both the [pre-report and intact gate saves](SAVEGAMES.md#factory-and-mansion-checkpoints). Preview the path, check refusal under a magical hold, then cross, close, save, reload and return through the intact gate. The separate timed gate-control branch remains unverified.
- Container Use and Unlock checks support read-only predicates. Unsupported script operations still refuse access.

### TRADE-001 — Merchant service and equipment dependencies

- **P2 · Open service checks.** Wider merchant equipment dependencies remain deferred.
- **Paid repair · Accepted in native play in M173.** In [`norepairmerchant`](SAVEGAMES.md#tarant-interaction-checkpoints), the docks junk dealer's D1994.21 disabled response 24 because the parser rejected the `ri` effect. The [repair service](DIALOGUE.md#paid-item-services) now opens from that response. The maintainer confirmed that the Enchanted War Boots took two repairs in the prepared save, consistent with the dealer's 48% effectiveness. The automated replay verified a 23-coin shield repair, a 47-coin first repair for the equipped boots, both balances and item conditions after reload, and refusal without charge on the original slot. [Repair training](TRAINER_COVERAGE.md) remains a separate response.
- **Revolver sale to a Tarant junk dealer · P2 · Needs reproduction.** The player tried to sell their Revolver to the dealer. Barter rejected the sale with `item requires an inventory script transaction`. The local slot is named `cannot sell revolver`. Check the dealer’s original buying rules for this item first. If eligible, inspect the item’s inventory scripts and the merchant transfer operation.
- Classic barter accepts a merchant item dropped on the original gambling box. NPC equipment selection and inventory scripts with unsupported side effects need their corresponding gameplay systems. A purchase predicate that the interpreter cannot evaluate rejects the sale. Shop stock uses original item records and probability tables for replacement.
- **Wise Woman identification · Accepted in native play in M103-R.** The installed Shrouded Hills dialogue offers the service through its original Intelligence branches. The player's vanilla captures show the sword identification taking gold from 80,518 to 80,418. In Arcanum-RS, identifying a staff took gold from 50,527 to 50,427 and changed the quote to the already-identified reply. The player confirmed the result. The installed-data regression also covers insufficient funds, repeat attempts and Divine Magick on an equipped Ring of Protection. The ring's actual armor and resistance bonuses apply before identification and persist through the reveal.

- **Identification service audio · P2 · Open.** In [the Wise Woman save](#m155-campaign-saves), successful identification of an unidentified item through her service lacked the sound expected from Divine Magick. The service transaction remains accepted. In a future audio milestone, trace the original service dialogue, identification script and sound dispatch against Divine Magick on equivalent unidentified items. Verify the cue on successful identification.

### PERF-002 — Magick Shoppe purchase latency

**P2 · Resolved in M173.** The player reported a pause
of about a third of a second on each right-click purchase. Rebuilding the
two panes reread the item ART tables for every icon, even when the frame
was already loaded. Inventory layout and drawing now share the reader's
cache. Each pane reuses player statistics for display and each transaction
still checks its own price.

The [release replay](PERFORMANCE_BASELINE.md#m173-magick-shoppe-purchases)
of [`laggymerchant`](SAVEGAMES.md#tarant-interaction-checkpoints) reduced
median CPU time from 321 ms to 26 and 56 ms in two runs. Six purchases
preserved both balances, item identities and remaining stock after reload.
The maintainer confirmed the improvement in native play. TRADE-002
concerns opening barter.

### TRADE-002 — Barter dialogue response requires a second click

- **P2 · Open.** Speak to a merchant who offers the original **Barter** response, such as the Wise Woman. Click that response once and wait for the trading interface. The player reports that it opens only after a second click.
- **Expected.** A single click on the available **Barter** response opens trading with the speaking merchant.
- **Investigate.** Trace the first click through shared dialogue action dispatch and merchant service activation. Check when the accepted response requests trading and when the trading interface opens.

### TRADE-003 — Ammunition quantity selection

- **M156 native follow-up · P2 · Open.** In [`testarrows`](#m156-campaign-findings) the stack quantity selector opened correctly during purchase. Moving the pointer to the screen edge aborted the transaction. In a future UI milestone, trace edge scrolling, modal input capture and barter state. While the selector is active, suppress camera movement and unrelated world interaction. Keep the chosen quantity, quote and trade intact until explicit confirmation or cancellation.
- **Regression check.** Repeat with both buying and selling stacks. Move to each screen edge and back, then confirm and separately cancel. Check both inventories and purses for exactly one transfer on confirmation and no change on cancellation.
- **Corrected in M90-R, awaiting manual UI acceptance.** Right-clicking ammunition previously traded the whole stack immediately. In the starting shop and ordinary barter, right-clicking a stack or dragging it between owners opens the Classic quantity selector. Type an amount or use the plus, minus and all buttons. Enter or the check mark trades the selected units at the displayed unit price. Escape or the cancel button leaves both inventories and purses intact. Single units trade directly.
- **Verified.** Installed-data regressions cover the starting shop’s arrow stack, all four ammunition types across the two shops, insufficient funds on either side, rejected quantities and restored inventory and merchant balances. During RPC barter, Ristezze paid 6 gold for three units of fuel. Buying back two cost 32 gold and left one in his stock.
- **Manual check.** Right-click the starting merchant’s arrows, choose three and confirm. Right-click the purchased arrows, choose two and cancel, then repeat and confirm. Check the arrow count and both gold balances. The same controls apply to bullets, charges and fuel at merchants who stock or buy them.

### UI-016 — Barter error text appears twice and is poorly placed

- **P2 · Cosmetic · Open.** When barter rejects a purchase, the player reports duplicated error text in a poorly placed part of the barter interface. Show the message once where it is easy to read alongside the transaction.

### MAP-003 — Installed town-map resources rejected

- **Shrouded Hills and Tarant · Corrected in M92.** CE selects the town by its sector and MES entry. The Shrouded Hills version-2 TMI has a zero embedded ID. Tarant's 140 × 140 tile sheet exceeded the old 16,384-cell limit. Both maps now accept sign notes using their authored coordinates.

- **Priority:** P2 | **Status:** Needs reproduction
- M69-R native fixture discovery reported an invalid version, ID or length
  for `townmap/void-islands/void-islands.tmi` from `Arcanum.PATCH9`.
  The Void map loaded. Town-map interpretation remains to be investigated.

### AUD-002 — Unknown sound scheme ID 29

- **Priority:** P2 | **Status:** Needs reproduction
- M69-R native fixture discovery reported SchemeIndex ID 29 on Void and
  Tulla Interior – Battle – Morph. Map playback and dialogue testing continued.

### AUD-003 — Music in Zeramin's House of Darke Magick

- **Corrected in M113 · Listening check pending.** The Black Magick Shoppe originally failed to play `Void.mp3`. M113 supplied the player's alignment to the doorway tile script and implemented its sound-scheme action, `SAT_PLAY_SOUND_SCHEME` (87). In the installed sector the default pair is 5/33. On entry, `scr/30286soundschemeplayer.scr` checks the triggerer and its alignment and selects 29/56 for the tested player. Scheme 29 supplies no track here. Scheme 56 selects `music\Void.mp3 /loop /vol:50` from `sound/schemelist.mes`.
- **Verification.** Native playback diagnostics showed the winning loose `data/sound/music/Void.mp3` looping on the music channel upon entry and the city-night loop returning on exit (5/33). An installed-data save/load regression preserved the selected pair. Player confirmation of the audible transitions is pending. [Doorway and legacy-save checks](#m113--black-magick-shoppe-movement-and-music)
- **Other interiors.** The pre-M113 installed script census counted three action-87 sites across two scripts. That static count leaves the affected locations and runtime reachability open. Identify their map attachments and compare entry and exit with vanilla before recording another interior as affected or corrected. [M105 SCR census](SCR_COVERAGE.md)

### AUD-004 — Classic Logbook and Schematics book sounds

**M118 accepted in native play.** The player listened to the Classic Logbook and Schematics in Arcanum-RS and confirmed that their book-opening and page-turning sounds match vanilla Arcanum. Arcanum-RS already used the original opening cue for an inventory book. The two other interfaces previously reached the generic HUD button sound. Their accepted actions now use the reader’s non-positional Effects channel and the existing VFS sound cache.

| Interaction | Installed binding in `sound/snd_interface.mes` (Arcanum2.dat) |
| --- | --- |
| Open or reopen any of the three books | 3008 · `book_open.wav` |
| Close a book with its control or Escape | 3009 · `book_close.wav` |
| Turn a spread in either direction, choose another Logbook tab or another schematic discipline | 3010 · `book_page_turn.wav` |
| Switch between Learned and Found schematics | 3011 · `book_switch.wav` |

CE’s `written_ui_message_filter` and `logbook_ui_message_filter` turn spreads on arrow release. Schematic arrows, discipline tabs, Learned/Found controls and Logbook tabs act on press. The active radio tab is latched. The Rust HUD emits one cue when the corresponding action takes effect. Page boundaries, reselecting the active tab, crafting and redraws produce no book-navigation cue. CE also calls switch and turn while constructing the first Logbook spread. M118 follows the player's audible reference of a single opening cue.

**Headless verification.** Installed-data tests covered HUD and keyboard dispatch, book paging, reopening, successful and rejected Combine, inventory identity and schematic ownership after reload. The production mixer decoded all four WAVs to an in-memory output. Each replay hit the cache and Effects at zero suppressed playback.

**Listening procedure for regression checks**

1. With music and Effects audible, open a multipage book from inventory. Turn forward and back, then close it. Use its opening and turning sounds as the reference.
2. Open and close the Logbook several times, alternating its HUD button and **L**. Listen for one opening cue each time, including after a save/load.
3. Use a character with at least two degrees in one discipline. Open Schematics from the HUD, then try the Schematics button on the character sheet. Turn both ways, hold an arrow, change disciplines and switch Learned/Found. Each transition should sound once. Try an end of the list, the selected tab and Combine, then reopen and check the remembered page.
4. Set Effects to zero and repeat with music audible. Restore Effects and check that the book sound returns and other audio continues normally.

**Successful Combine · Implemented in M119.** CE's `schematic_ui_process` calls `schematic_ui_feedback` after creating the products. For the local player it plays 3018 plus the selected discipline. Arcanum-RS selects this one-shot Effects cue when the learned or found recipe transaction succeeds. A missing ingredient or insufficient expertise retains the usual rejection feedback.

**Technologist campaign · P2 · Open.** The player successfully crafted a technological item without hearing the expected sound. The recipe and discipline were not recorded. Identify both on recurrence to distinguish a gap in M119 coverage from a regression.

| Discipline | ID | Installed WAV in `sound/snd_interface.mes` |
| --- | ---: | --- |
| Herbology | 3018 | `Com_Herbal.wav` |
| Chemistry | 3019 | `Com_Chemistry.wav` |
| Electrical | 3020 | `Com_Electrical.wav` |
| Explosives | 3021 | `Com_Explosive.wav` |
| Gunsmithy | 3022 | `Com_GunSmithy.wav` |
| Mechanical | 3023 | `Com_GunSmithy.wav` |
| Smithy | 3024 | `Com_Smithy.wav` |
| Therapeutics | 3025 | `Com_Therapeutics.wav` |

**Audio verification.** The installed mixer test decodes sound 3005 and all eight crafting bindings on the centered Effects channel and checks half volume and mute. A 70-level stress case starts 54 cues together, matching TIG's effect voice capacity, and plays the remaining 16 as voices free up. This preserves feedback for extended XP tables. Loading a game or muting Effects clears any waiting cues.

#### M119 native acceptance

**Passed, 2026-12-05.** The player accepted M119 for publication and confirmed the level-up sound, character-sheet notification and red Logbook notification in native Arcanum-RS gameplay.

1. Launch `target/release/arcanum-rs play --debug` with the configured installation. Use a fresh level-one player with zero XP, ordinary XP gain and free backpack space. Set Effects above zero. With the sheet closed, press **F10**, enter `player addxp 2100`, then close the console. Listen for the level-up jingle on the award and check the red upper-left button.
2. Save to a new named slot and reload it before opening the sheet. The red button should return silently. Open it with **C** and note the unspent points. Close it without buying anything and check that the button stays normal. Reopen, allocate a point and close. A second save/load should preserve the normal button and the purchase.
3. From exactly 2100 XP, `player addxp 5600` takes the same player from level 2 to 4. CE dispatches the two sounds in the same award, so they can be heard together. The local RPC `pos` audio history can distinguish the individual Effects starts.
4. In the console enter `player learntech 2000`, `player additem 10081` and `player additem 10082`. Open **Schematics → Learned → Herbology → Healing Salve**. Press **Combine** once. Check for five salves and one herbal crafting sound. Press **Combine** again with the ingredients exhausted. Check the missing-components message and listen for the absence of the herbal cue. Turning a real page should still play the book sound.
5. To check a found recipe, enter `player setstat IN 19`, `player learntech 2060`, and grant one each of 14093, 10080, and 10099 with `player additem`. Use the schematic from the backpack, then combine **Found → Herbology → Invigorator**. Three Invigorators should produce one herbal cue. Repeat an award or a successful craft at Effects zero to check mute. Restore the original volume afterward.
6. With the Logbook closed, accept a new quest, for example Doc Roberts's bank assignment in Shrouded Hills. Observe the red Logbook button, save in a new slot and reload. Open the character sheet and close it. The Logbook should still be red. Press **L** or click the Logbook button. It should return to normal immediately and play the usual book-opening sound. Close, save and reload again. It should remain normal.
7. With Virgil in the party, pick up Joachim's note in the Shrouded Hills inn. Open and close the Logbook to clear earlier changes. Read the note for the first time and check for the red button. Open Rumors & Notes and check the new entry. Close the book, reread the note and verify the button stays normal. For a blessing, use a save just before returning Arbalah's sacred artifact. Acknowledge earlier changes before speaking to him. Check for red after he bestows his blessing and you finish the conversation.

### AUD-005 — Missing firearm firing sounds

- **P2 · Open.** The Flintlock Pistol, Handcrafted Flintlock and Schreck's Pistol each fired without the expected weapon sound in native play. The firing-sound dispatch cause remains unverified.

### AUD-006 — Missing combat music transition

- **P2 · Open.** Entering combat did not switch the music to the original combat track. Track combat entry separately from ambient playback and the M113 doorway sound-scheme correction (AUD-003).

### AUD-001 — Environmental ambient audio

- **Priority:** P2 | **Status:** Open
- **Kree and Glimmering Forest · Native report during M155.** Environmental ambient sounds remain missing in both locations. The affected sound resources and cause are unknown. Check the original map and sector sound definitions, environmental scheduling and playback lifecycle through entry, transitions, reload and exit. Track music and positional object sounds separately. No link to the wasteland spelling discrepancy has been established.
- **Wasteland scheme.** The installed `sound/schemelist.mes` entries 4300–4302 reference
  `wastland_day.wav` and `wastland_night.wav`. The VFS resolves the
  `wasteland_day.wav` spelling and reports the authored day path as missing.
  A content override can correct the scheme entry.

### DEV-001 — Atlas presents are absent from the frame counter
- **Priority:** P2 | **Status:** Open
- **Observed:** During M66-R native scale verification, an atlas redraw changed the displayed scale while `rpc pos` kept the previous `renderer.frames_presented` value.
- **Cause:** The existing world redraw increments the counter. The modal atlas submits through a separate redraw entry point that omits the increment.
- **Verification:** Use Vulkan capture to observe atlas redraws until the diagnostic counter covers both presentation paths.

### INPUT-001 — Synthetic X11 wheel tick advances world zoom twice
- **Priority:** P2 | **Status:** Needs reproduction
- **Observed:** One XTest Button4 press and release over the world advanced zoom from 1× to 3× in both the M66-R build and the pre-milestone native baseline.
- **Investigation:** Compare physical wheel input with the XTest sequence and inspect the wheel events delivered to winit.

### UI-001 — World-map hover description outside the HUD

**Resolved in M121. Player acceptance passed.** The player confirmed readable location labels and a single lower-HUD message, then verified the correction for descriptions appearing at the upper-left. CE's `wmap_ui_message_filter` passes the authored area description to `intgame_message_window_display_str`, which centers it in the 383×82 message frame. Classic now centers each line by its visible glyphs and centers the whole block vertically in that frame. Rejection reasons, town notes and gameplay messages retain their usual layout. The atlas continues to own the message field while open.

**Verification.** Matched offscreen Vulkan renders on the Intel HD 520 at 1280×720 and 1920×1080 show a single Tarant description and the Readable Classic label outline. Installed Rust checks exercise held keys, drag, edge clamping, switching hover targets, rejected clicks and picker cancellation. Spell checks cover the learned spell's fatigue charges on cancellation and arrival. Virgil retained his identity, health and fatigue on arrival in Tarant and after reload. To regenerate the current comparison frames, set `ARCANUM_GAME_DIR` to the installation and `ARCANUM_TYPOGRAPHY_CAPTURES` to an existing output directory, then run `cargo test --locked --features windowed --bin arcanum-rs installed_widescreen_world_map_feedback -- --ignored`. It uses the current personal typography file.

The alignment regression measures visible pixels for short, multiline and automatically wrapped descriptions in Original Classic and Readable Classic at both resolutions. Opposite margins differ by at most one raster pixel. It also checks that replacing the description with an ordinary message of identical text restores ordinary alignment. The post-correction Vulkan captures show Tarant centered in the black area at both sizes.

**Native acceptance.** Launch `target/release/arcanum-rs` and load an outdoor save with Tarant and Shrouded Hills discovered, Teleportation available, and a companion if possible.

For a reproducible fresh session, run `target/release/arcanum-rs play --debug --no-rpc --discover-all --map 5000 --center 62624 66080 --windowed --window-size 1280 720 --ui-scale 125`. In F10 enter `player additem 11083 2` to obtain two Teleportation scrolls. Use one from the backpack for each picker check. For the second resolution use `--window-size 1920 1080 --ui-scale 175`.

1. Press **M**, then **Shift+Z** if the local map opens. Hold W, A, S and D in turn, try a diagonal, then drag. Verify the map stops at its edges, the player remains in place and the parchment is clear.
2. Hover Tarant, then Shrouded Hills. For a wrapped example in the English data, hover Razors Pointe in the discover-all session. Check the left and right margins of each line and the space above and below the whole description in the black area. Move to blank parchment to clear the field. Close with **Esc**, reopen normally and check that no spell name appears.
3. Cast Teleportation. Click blank parchment to check rejection feedback, then hover and select the other discovered town. Confirm arrival with the party. Cast again and cancel with **Esc**. Verify walking and ordinary map access resume.
4. Compare Readable Classic at 1280×720 (125% requested HUD) and 1920×1080 (175%). Use the same atlas zoom and hover Tarant in both captures. Repeat with Original Classic. For alignment acceptance, capture the whole lower panel while hovering a single-line description and a wrapped description, and record the preset, resolution and HUD scale. For a map-label size check, change only `[roles.worldmap].size` in the personal typography file, restart and compare at the same HUD scale. [Typography configuration](UI_THEMES.md#classic-typography)

### WORLD-001 — Incomplete window rendering

- **Restored in M92.** The portal importer required a door wall piece and dropped window leaves before scene preparation. It now orders a window after its matching wall and reads its ART, rotation, frame and offset from the original record. The Shrouded Hills fixtures cover the two-frame village window and one-frame barred window. Native appearance and hover presentation await manual acceptance.

### WORLD-007 — Outdoor street lighting

**Corrected in M120 and accepted in native gameplay.** The player confirmed that nighttime street lighting in Tarant and Caladon matches vanilla and behaves correctly during play. They also accepted the lamp appearance in all three matched Vulkan comparisons. In both cities the original posts were present. The scenery importer rejected their separate additive flame records for `OF_OFF` and `OSCF_NOCTURNAL`. Both the lamp-head artwork and its primary light were therefore absent. CE's `sector_light_list_fold` resolves the owner at sector load. Its hourly refresh in `light.c::sub_4DDD90` switches outdoor nocturnal scenery on at 18:00 and off at 06:00, exempts indoor tiles and skips respawning owners. The player independently confirmed those hours in vanilla.

The shared scene now uses the owning tile, instance offsets, inherited prototype fields and original ART. The same active masks feed floor vertices, object and character samples, walls and the existing shadow selection. Tarant's ten-frame lamp head animates independently of its one-frame floor mask. Caladon's five-globe head has one frame. Changing the clock, reactivating a sector or restoring its owners from a save selects the appropriate lights.

| Settlement on map 5000 | Fixture | Installed illumination |
|---|---|---|
| Tarant, by the Magick Shoppe | Emitter 368 at (62040, 65632), prototype 4055. Post 367 is at (62039, 65632). | The instance overrides the prototype mask and tint with `largelight.art` and RGB (255, 188, 121), offset (+9, −10). |
| Caladon, near the park | Emitters 38 and 40 at (102626, 116942) and (102635, 116942), prototype 4066. | Both inherit `largelight.art` and RGB (193, 255, 255). The first has offset (−1, +5). |
| Dernholm control | Emitter 361 at (79131, 105624), prototype 4046. | The prototype has an invalid primary mask. The placed instance supplies `largelight.art` and RGB (255, 184, 113), offset (+5, +16). |

The three masks use the original 450 × 225 frame and hotspot (225, 112). The vanilla screenshots at 20:27, 20:32 and 20:36 show warm light on Tarant's bridge and street, and a cool green-white pool beneath Caladon's bridge globes. The matching 1920 × 1080 Vulkan views are centered at (62178, 65663), (62163, 65663) and (102760, 116895), respectively. Translation of the world image aligns the lamps, paving and building edges in all three pairs. An 11 × 11 pavement sample in the Tarant street pool, at (430, 432) in the supplied PNG, has median RGB (66, 65, 57) in vanilla and (65, 65, 57) in Vulkan. A darker street sample at (320, 320) measures (16, 20, 16) and (19, 20, 21). Local comparison images are under `target/m120/*-comparison.png`, with vanilla on the left.

**Nighttime performance.** These release-build measurements use the same save, fixed camera, zoom 1 and game hour 23 on an i5-6300U with Intel HD 520, Debian 13, X11 and Mesa 25.0.7 Vulkan FIFO. Each result pools the final 200 of 241 presented frames from three visits (600 frames per build, city and size). Classic HUD was configured at 175%, with an effective 120% at 720p and 175% at 1080p. The light count covers all active sectors around the camera. The baseline discarded these outdoor nocturnal sources.

| Street and viewport | Active outdoor nocturnal lights, before → after | Mean frame interval, ms | P95 frame interval, ms | Mean draw calls/frame |
|---|---:|---:|---:|---:|
| Tarant 1280 × 720 | 0 → 81 | 17.28 → 16.79 | 26.21 → 25.16 | 712.4 → 719.0 |
| Caladon 1280 × 720 | 0 → 42 | 17.27 → 17.33 | 25.66 → 26.21 | 676 → 678 |
| Tarant 1920 × 1080 | 0 → 81 | 18.72 → 17.23 | 25.25 → 24.14 | 1473 → 1484 |
| Caladon 1920 × 1080 | 0 → 42 | 17.55 → 17.50 | 26.06 → 25.48 | 1391 → 1393 |

Across all corrected warm samples the scene activation, sector light-grid rebuild, sector read, VFS read and ART decode counters stayed flat. Each build uploaded two textures totaling 14,024 bytes across the three Caladon 1080p samples and zero textures in the other warm samples. Tarant 720p's mean redraw duration rose from 7.09 to 8.81 ms. Its mean presented-frame interval stayed within the baseline run-to-run range. The fixed-camera day and night captures at these benchmark sites are under `target/m120/after-{720,fullhd}-{tarant,caladon}-{day,night}.png`. The three vanilla comparison viewpoints also have matched noon and 20:00 Vulkan captures. Only nighttime vanilla images were supplied.

**Transition checks.** In the native release, Caladon's outdoor count at 17:00, 18:00, 05:00 and 06:00 was 0, 42, 42 and 0. A 23:00 trip to Bates Mansion loaded its 19 prepared object-owned lights and zero outdoor nocturnal lights. Returning to the park restored all 42. A 160-pixel independent pan and return preserved that count without rebuilding the scene or grids. At zoom 2 the same park lamp remained renderable with the HUD at 175%. An installed-data quicksave/reload regression covers a damaged lamp and its scheduled return.

**Indoor baseline.** The installed Bates candle, sofa and wall-gradient reference values passed, as did the Vulkan map, resizing and cache-eviction checks. The older Bates whole-frame comparison between gameplay and diagnostic views still fails its equality assertion at 15:00. Building and running the unmodified pre-M120 source against the same install reproduced that assertion.

**Native acceptance.** Start the release game at the usual Classic HUD scale. In a developer session use the following short route, or visit the same locations in normal play.

1. Use `coc 5000 62041 65631` in Tarant and `settime 17`. Keep the camera fixed. Check the same posts at `settime 18`, `settime 20`, `settime 5` and `settime 6`. At night, compare the light on the character, pavement and nearby walls with a darker stretch of the street.
2. Repeat at `coc 5000 102630 116943` in Caladon. Compare the two five-globe fixtures. Pan past a lamp and back, then change world zoom while keeping the HUD scale fixed.
3. At 23:00 visit the lit Bates Mansion interior at `coc 5011 82 83`, then return to either street. Save there in a new slot, exit and reload. Check the clock, lamp heads, floor pools and frame pacing.

### UI-004 — World map HUD toggle

**P2 · Resolved in M166 · [Native acceptance granted](SAVEGAMES.md#m166-classic-map-navigation).**
The atlas consumed events before the visible gameplay HUD could handle them.
Both icons and the player lens now use the shared toggle. Inventory, Character
and Logbook switch directly using the same press and release checks and
panel cleanup. The clock continues during map browsing while player movement
is paused. A moving overland journey or teleport destination picker retains
control.

### UI-005 — Uneven inventory grid lines
- Priority: P2
- Some inventory grid lines appear thicker than others.
- Investigate fractional scaling, pixel alignment and texture sampling.
- Preserve original grid artwork and item hitbox alignment.

### UI-006 — Missing inventory change notification
- Priority: P2
- Picking up an item while the inventory is closed does not activate the original red inventory-button outline.
- **Fresh native campaign.** Both receiving an item through NPC dialogue and picking one up directly from the world left the upper-HUD inventory button in its normal state. Trace both transfers through inventory-change dispatch. Compare when CE selects the red artwork and which inventory interaction acknowledges it.
- Connect the notification to authoritative inventory changes through the shared HUD system.

### CHAR-001 — Equipment scripts and conditional background effects

- **P2 · Deferred.** Schedule the comprehensive equipment-effect compatibility audit after the remaining core gameplay systems are complete and before the first public release.
- Static race, gender and background modifiers and numerical equipment bonuses are active.
- **Suit reaction modifier · P2 · Needs reproduction.** Wearing a suit appeared to leave NPC reactions unchanged. Compare the same NPC’s reaction with the suit on and off against the original clothing rule.
- **Human racial reaction · P2 · Needs reproduction.** The human technologist appeared to receive reactions the player associated with a half-orc. Compare the NPC’s original race-dependent dialogue and reaction rules under equivalent conditions. For both observations, the NPCs, numeric reactions, character background, reputation and other modifiers were not captured. A shared cause remains unverified.
- Unsupported wield operations report the dependency. Recovery items dispatch Item_Used spells. Other item triggers and specialized item lighting need their gameplay systems.
- Conditional background modifiers depend on time, the standing tile, lighting and later skill systems. The Classic Attack readout depends on combat skill and damage calculations.

For each EQUIP-001 observation, trace the winning installed item prototype, original WieldOn/WieldOff SCR attachments and `rules/effect.mes` through the corresponding CE behavior. Compare the authored values with the simulation and Classic display to locate each discrepancy before implementing a correction. Use verified behavior, including the reversible Dread Armour reaction bonus, as a regression reference.

1. **Classification and presentation.** Check magickal, technological and neutral items for the correct category, slot, icon, description and visible item statistics. Compare the effective character-sheet values with the simulation.
2. **Aptitude and Magic Resistance.** Check how magickal aptitude scales item power and when technological aptitude suppresses it. Trace equipment-granted Magic Resistance into the existing resistance calculation.
3. **Attribute, combat and other effects.** Check Strength, Dexterity, Constitution, Beauty, Charisma and other authored attribute adjustments. Verify Armour Class, Damage Resistance, attack modifiers and speed, alongside other resistances, skill bonuses, special abilities and curses.
4. **Wield scripts.** Trace WieldOn and WieldOff execution, including unsupported operations. Check attachment counters and verify that removal reverses the effects applied by that item.
5. **Ownership and persistence.** Follow the same item and its effects through equip, unequip, transfer, theft, save/load and sector reactivation. For NPC wearers, also compare statistics, combat calculations and visible appearance before and after the equipment change.

### INV-001 — Stack consumption
- **Status:** Partially implemented
- Original recovery foods consume the selected inventory instance.
- Gold and ammunition can be split and merged through quantity-aware inventory transactions.
- Using charges, fuel and other ammunition depends on their associated gameplay mechanics.

### INV-007 — Scripted item handoff loses a quest item when the player’s inventory is full

**P1 · Implemented in M144 · Native acceptance pending.** The primary player reproduction is Norian on the Isle of Despair. Accepting his delivery quest displayed a pack-fit error. The earlier Black Root and Wheel Clan reports described a missing strongbox and an interrupted letter handoff. On replay, the old named transfer rejected the key and letter when the grid could not fit them. The dialogue transaction rolled back the response and left the item with its donor.

CE’s negative `DIALOG_ACTION_IN` looks up the item on the NPC, then in substitute stock, attempts delivery and checks its parent. If delivery fails, it removes that instance and places it at the PC’s location. M144 uses the shared inventory transaction, including keyrings, stack merging, item callbacks and junk-pile placement. A typed insertion failure enables the fallback for a negative dialogue gift. Missing resources, invalid ownership and failed world placement reject the transaction. An absent gift on a repeat visit is a no-op. [CE dialogue](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/dialog.c#L2004) · [CE placement](https://github.com/xi-void/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/item.c#L3906)

- **Isle of Despair.** In winning `Arcanum5.dat` DLG 1348, response 58 accepts quest 1070. Line 63 gives the existing jug of moonshine (`in -3602`) and marks Maximillian’s location (`mm31`). Merged M143 (`01ed8fb9`, production code unchanged) reproduced `Dialogue blocked: Item does not fit in the requested destination.` on responses 3, 69, 58. Dialogue stayed at 57, quest 1070 stayed Mentioned, and area 31 stayed unmarked. Norian (`2:27604aa9ef1dd4118f1d00e02920220c`) retained jug `2:2a13c5a5c1b01e4eb6fac82b7195c80c`, serialized prototype 10113, footprint 1×2. All 120 backpack cells were occupied.
  M144 delivered that jug onto the player’s tile on the untouched full-pack checkpoint and into the backpack with room. Quest 1070 became Accepted and area 31 was marked. The ground jug survived dialogue closure, sector reactivation and disk reload. After ordinary pickup the repeat conversation reached the delivery reminder at 79 and the set of jug IDs was identical to the one before the offer.
- **Black Root.** Winning DLG 1727 in `Arcanum5.dat` gives key name 4420 at lines 151, 154, 171 and 190. Replay followed the intimidation route to 190. Garret held key `2:d1835f281ac4724ead73b7511a6e6fcd`, prototype 12080. Quest 1083 reached Achieved and flag 2325 was set. The natural save’s full grid accepted the key in its existing ring. With the ring removed the key took a free cell or appeared on the ground according to capacity. The recovered key opened locked trunk `2:3e7df55cb291614e8390ea78c33f277c` at (70219,92106). Box `2:daff47216d1fb24a93b6bfe84a60969d`, name 5645, stayed there until looted. Hallaway’s DLG 1726 line 144 takes that box through positive `in 5645`.
- **Wheel Clan.** Winning DLG 1071 line 301 in `Arcanum5.dat` gives letter name 5203. Loghaire held `2:cb216b7c84f6414daba4be8dc063ba45`, prototype 14083. Replay reached story state 8, completed quest 1017 and accepted quest 1018. Both pack conditions yielded the same readable document, entry 1180. Returning to Loghaire retained a single letter.
- **Persistence.** The Norian, Garret and Loghaire replays closed dialogue with the original gift on the ground, deactivated and reactivated its sector, and restored a disk save into a fresh world. Each found the original pickup target and properties, rejected pickup while full and collected the instance after making room. The tests also exercise atomic rejection and Lloyd’s separate SCR 66 creation path. [Installed replay](../src/content/world/interaction/tests/gifts.rs)

**M144 verification.** Formatting and strict all-targets, all-features Clippy passed. The portable suites passed 342 tests with default features and 389 with `windowed`. All 36 installed-resource integration tests passed. Of 23 focused installed tests, 22 passed, including all four gift/reward campaigns and the Falchion pickup control. Both optimized Linux builds succeeded. Native Vulkan presentation and physical input await player acceptance.

**Separate regression · Bank defense and reward natively accepted in M161.** The unmodified Doc Roberts test reproduced `Actor unavailable` for all three Bowens. S1310 cleared OFF and attacked in one heartbeat. RS prepared combat gear against the previous active scene, then rolled back the toggle. Refreshing participation inside the actor transaction before the dependent action restores all three robbers, Doc's allied participation, the axe reward and Hero reputation. The original fixture passes unchanged.

#### M144 playtest checkpoints

The original path for each row is the indicated directory plus `/<slot ID>.ars`. **P** is `$HOME/.local/share/arcanum-rs/saves`. **W** is `target/m125/data/arcanum-rs/saves` under the repository. The replay used byte-identical isolated copies of the four handoff saves.

| Embedded name | Original directory and slot ID | SHA-256 | Campaign evidence |
|---|---|---|---|
| norian full inventory | P · `000000000000000018f13102d6767240000786f400000000` | `19dfd280e2b8cfc0e8d33ef5a3f7a6377311ad31b25a25a46b146917d9340f76` | Before acceptance on the Isle of Despair at (20711,55971). Norian already met, quest 1070 Mentioned at line 57, area 31 unmarked. |
| strongbox quest, full inventory | P · `000000000000000018f12f6202b2b97900077bb700000001` | `8280265648577bfe471ecf95a0bbde81fbe1e4895e81add18bc3c19181772bd8` | Before Garret at (70220,92110). Quests 1000 and 1083 accepted. Full 120-cell grid, keyring in slot 92. |
| loghaire | W · `000000000000000018ef9b846dc83a0b0000e79b00000001` | `173b26ba696463568ab21af263af28fc4479ce8d006eaed5a49f221b0c8e8247` | Before the letter at (83,377). Story 7, quest 1017 accepted, three free cells. Loghaire still owns the letter. |
| hero of shrouded hills again tech run | P · `000000000000000018ee6d42d10e6c13000a3ed000000000` | `a1794e9362885a1cdbe8841cc930f86e18b68847d86b50d16669a1091ffcdaf7` | (90251,84182), 44 carried entries. After Pure Ore hand-in and delay, before the reward. Quest 1036 completed, flag 2069 set, Lloyd’s local flag 2 set and flag 3 clear. |
| blackroot, full inventory | P · `000000000000000018f12f459037e61800077bb700000000` | `1931d626829c63cf9999cb53e70a37c6754021c1e5c1c249c20599401055c15a` | Earlier Black Root state at (70218,92096), 77 carried entries. Praetor’s quest accepted, Hallaway’s 1083 absent. |
| wheel clan throne room | W · `000000000000000018ef9aa8f970eb340000e79b00000000` | `930348221f57e903ce43ecc2190e086c4456dac714e7634c94fd09bcd4d792a8` | Earlier Wheel Clan state at (482,224), 71 carried entries. Story 7 and quest 1017 accepted, before reaching Loghaire. |

This command repeats all four headless campaign tests against the isolated saves when run from the repository.

```bash
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m144-playtest" \
  ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test" \
  cargo test --locked --lib world::interaction::tests::gifts:: -- --ignored --test-threads=1
```

For native acceptance, define the following function in Bash from the repository. Run one command at a time and exit the game before launching the next slot.

```bash
m144() {
  XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m144-playtest" \
    ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --no-rpc --load-slot "$1"
}
m144 000000000000000018f13102d6767240000786f400000000  # Norian, original full backpack
m144 000000000000000018f131ec139a13bd0007a40700000002  # Norian, room for the jug
m144 000000000000000018f1309220aaace3000788b900000001  # Garret, full and no keyring
m144 000000000000000018f1309f0d726f6a000788b900000004  # Garret, free cells
m144 000000000000000018f12f6202b2b97900077bb700000001  # Garret, original full pack and ring
m144 000000000000000018f130b06a52dee2000788b90000000a  # Loghaire, full
m144 000000000000000018f130ba5ec4c674000788b90000000d  # Loghaire, room for the letter
m144 000000000000000018f130ab7ce3d023000788b900000008  # Lloyd, full
m144 000000000000000018f130a7d74cc90c000788b900000006  # Lloyd, room for the dagger
```

Norian’s full slot is the isolated original. His space variant drops one carried item at the same location to make a 1×2 space. Garret’s prepared slots have the ring on the adjacent tile. The full variant fills its two former cells with copies of carried prototype 15109. Loghaire’s full variant fills three cells, and his space variant drops two weapons. Lloyd’s slots place the PC beside him with 21 filler items added or one bulky item removed. All retain the original campaign prerequisites and NPC inventories.

For Norian, ask for a moment, offer to deliver the moonshine and agree to return. Close dialogue, step aside and capture the jug at the handoff tile. Save, reload, free a vertical pair of backpack cells, then pick it up. Check the quest and Maximillian’s map marker, and speak to Norian for the reminder. In the space variant the jug goes directly into the backpack.

For Garret, ask about Hallaway, question the repairs and follow the intimidation replies until he offers the key. After closing dialogue, step aside, free a cell, collect the key and open the trunk by the bedroom door. For Loghaire, follow the history of the Black Mountain Clan, challenge his decision and ask what he means. Save while the letter is on the floor, reload, make a contiguous space and open it after pickup. For Lloyd, ask for the dagger, finish the dialogue and greet him again. Native Vulkan appearance and physical pickup remain for the player to verify. Screenshots of the moonshine or key on the floor and the recovered letter open after reload would record those checks.

### UI-008 — Quick-access hotbar

- **M94 · Partial native acceptance · Open.** The player successfully activated assigned spells with keys `1`–`0`. The ten Classic slots hold learned spells, active skills or owned item instances. Installed regressions exercise the mage loadout, matching potion replacement, scroll casting without learning the spell, targeted shovel and lockpick selection, and grenade, Molotov and dynamite use. Drag feedback, quantity placement and scaling still await native acceptance.
- **Shovel hotbar assignment and use · Confirmed working in the M127 playtest.** The earlier report described a failed drag into a quick slot. In this playtest the player put the shovel on the hotbar, activated it there and dug up graves. This closes the reported inability to assign and use the shovel in the tested case. The successful input gesture and the change responsible were not identified.
- **Scrolls on the Classic hotbar · Confirmed in post-M105 native play.** The player successfully activated the tested scrolls from the hotbar.
- **Scroll activation from inventory · M106 · Partial native acceptance.** The player confirmed Divine Magick scroll activation from the Arcanum-RS backpack and observed right-click activation for Divine Magick, Sense Hidden and Exiting in vanilla. Upstream CE passes the owner as the right-click target and calls the spell UI in its immediate item branch. The restored CE fork dispatches eligible scrolls through item Use and lets their spell flags select the target. Arcanum-RS now uses that route with the M94 casting system. [Item Use correction](https://github.com/xi-void/arcanum-ce/commit/d92b37c6d3e10359e11ac03c508384a2c5882b99) · [Inventory targeting correction](https://github.com/xi-void/arcanum-ce/commit/3263e9eca9ea036f7f2e6e304e72fa1d457165ec)
  - **Divine Magick scroll feedback.** Native play showed the default cursor over the open backpack and one unexpected consumption. An installed-data regression reproduced a left-button release identifying a ring and spending the scroll without a target press. The player's exact sequence remains unknown. The inventory picker now displays the Classic magick cursor and accepts a fresh left press on an item, as in CE's inventory handler. Right-click or Escape cancels before casting. A second native check found that selecting the item with a backpack scroll closed the panel. The picker now keeps the backpack open through that cast, displays the revealed item in its original slot and removes the spent scroll. Hotbar scrolls retain their existing return to the world. The backpack-scroll correction awaits native confirmation.
  - **Learned Divine Magick · Confirmed in native Arcanum-RS play.** Activating the learned spell in vanilla immediately opens the backpack and waits for the player to click an unidentified item. The December 3 captures show the magick cursor over an Unidentified Sword, then Mystic Sword with its revealed damage and power in the same slot of the still-open backpack. Installed spell entry 1450 targets inventory items. After the M106 correction, the player confirmed that Arcanum-RS opens the backpack, shows the magick cursor and reveals the item in place after a separate left-click.
  - **Installed UAP coverage.** Divine Magick selects a carried item and reveals its name and properties. Sense Hidden applies both detection flags. Its remaining upkeep and duration survive save/load. Exiting invokes item spell 218 and returns from Bates Mansion to Tarant's area location. Harm requires an eligible actor. Teleportation uses the separate destination flow in MAG-003. Cancelling target selection preserves the instance. CE destroys a used scroll after dispatch, including a failed item-power check.
  - **Vanilla Sense Hidden.** In capture set `20261203-092026`, the inventory names the item “Scroll of Sense Invisible/Traps.” Right-click returns to the world with fatigue still at 579. Reopening inventory shows one scroll gone and carried weight down by 10. The player's 09:39 capture shows the active icon and tooltip with a base cost of 25 and upkeep of 5 per 10 seconds. The player observed fatigue drain and a two-minute lifetime, with earlier dismissal by hand or at zero fatigue. The scroll pays the initial cast cost and the reader pays upkeep.
  - **CE discrepancy.** Both CE trees detach the destroyed scroll as the spell's energy source. The detached run skips reader upkeep and defaults to eight maintenance intervals. Arcanum-RS follows the observed vanilla lifetime for Sense Hidden. It uses twelve intervals as the fallback for maintained scrolls and honors explicit trigger counts in the spell program. Other maintained scrolls still need individual native timing checks.
  - **Vanilla Exiting.** Frames 0021–0025 in the same set show inventory activation indoors, the purple caster effect, loading and the effect around the player outdoors. Fatigue is 579 on arrival.
  - **Squall of Ice · Intentional compatibility correction.** The player observed vanilla inventory right-click immediately remove this scroll without a target prompt or visible effect. Upstream CE passes the owner directly to item Use, skipping target selection. Item Use attempts the spell and destroys the scroll independently of invocation success. The observation establishes the missing prompt and consumption. Whether a spell component ran invisibly in vanilla remains unverified. The installed spell (27, entry 2350) specifies a radius-one area of ground tiles for its Begin components. Arcanum-RS closes the backpack and uses the existing hotbar ground-target handler. Cancel or select an invalid area and the scroll stays in the backpack. A completed cast places ice at the selected area and consumes one instance.
  - **Arcanum-RS native check.** Right-click each scroll in the Classic backpack. Check the identification feedback, Sense Hidden's maintained icon and dismissal, the Exiting arrival effect and Harm's target cursor. Compare scroll quantities before and after cancelling a target and completing a cast.
- **Item targeting cursors · P2 · Open.** Selecting a potion from the hotbar showed the generic skill cursor. The expected cursor for magical potions and other applicable consumables is the magick targeting cursor. Technological consumables should use the technology targeting cursor. Grenades, Molotov cocktails and other thrown explosives should show the combat/throwing cursor with the selected explosive's sprite attached. Verify the exact ART and target-selection rules against CE for each item class. The reported discrepancy concerns cursor feedback.
- **Mechanical companions · Open.** The Automaton's hit/miss SCR 30008 transforms the thrown item into an actor (action 40) and adds it as a follower. SCR 30009 handles the reverse transformation. The simulation lacks that persistent item-to-critter transformation. Automaton and Mechanized Arachnid deployment and retrieval remain pending.
- **Pick Pocket · M100.1 · Native acceptance pending.** Ordinary access shows the living target’s carried items and purse. A critical transfer unlocks the NPC paperdoll for that interaction. Arming Pick Pocket Fate also exposes worn slots so the guaranteed roll can be spent directly on equipment. CE’s `inven_ui.c` exposes the tab on opening and `skill.c` rolls when an item moves. The critical-access rule follows the milestone.
- Installed NPC regressions cover animal targeting restrictions, approaching from dialogue range, cancellation before the roll, ordinary and critical rolls, training-dependent detection, restricted items, capped coin transfers, stolen staff and armor identity, changed defense and body ART, and save/load. Detection dispatches the thief and victim script events before the default hostility response. Native skill targeting, worn-item drag/drop, scrolling, appearance and HUD scaling await player testing.

### WORLD-015 — Tarant residential addresses

**P2 · Resolved in M173 · Native acceptance granted.** In
[`housesign`](SAVEGAMES.md#tarant-interaction-checkpoints), hover picked the
plaque at (61995,65605), but the installed `Arcanum.PATCH6` copy of
`mes/gamedesc.mes` omits both its address (30345) and East End Avenue (31047).
Scenery examination now recovers missing rows from older installed archives
using the existing name lookup. Current entries, including blanks, still win.

The replay checks 93 East End Avenue (The Zoological Society) and both street
names at the nearby Vermillion Road intersection. The plaque adds one town-map
note even after repeated hovers. Neither street sign adds a note. The
[M92 shop signs](#world--missing-merchant-signs) remain separate controls.
The player confirmed that the address displays correctly in the Classic HUD.

**Vanilla sign text · Very low priority · Deferred.** The player also observed
that some signs in the original game show no text on hover. The Unofficial
Arcanum Patch (UAP) may be involved. Compare the same signs with and without
UAP before attributing the issue to the patch.

### WORLD — Missing merchant signs

- **Restored in M92.** The importer rejected scenery with the original town-map marking flag. Ordinary hover reads the placed description and adds a local map note unless a marker already covers that point. Fixtures cover Jongle's Enchantments in Shrouded Hills and both Castleton's General Store and the Wellington Gentlemen's Club in Tarant. All three have original artwork, distinct offsets and descriptions, and no Use script. Native visibility, picking and HUD presentation await manual acceptance.
  - Release RPC reported all three signs eligible for scene submission. Installed Rust checks picked exposed sign pixels through the ordinary depth and alpha tests and read the authored shop names.

### UI — Local map toggle

**P2 · Resolved in M166 · [Native acceptance granted](SAVEGAMES.md#m166-classic-map-navigation).**
The local and world map icons share the toggle fixed in UI-004. The pad
supports directional scrolling and recentering. [Local walking](MAP_UI.md#local-walking)
uses the original TMI projection and ordinary player pathfinding. Installed
tests cover the Schuyler trap, Shrouded Hills doorway and Tarant editing.
The local coordinate wells retain the last world reading, including the
initial 2000 W / 0 S.

**Remaining limitation.** Very long local routes can exceed the resident
sector budget. A rejected leg leaves the previous points available for
correction.

### EQUIP — Gender-specific equipment restrictions
- Priority: P2
- The default male character can equip Ladies Boots.
- Verify original gender, race and body-type equipment restrictions against CE.
- Enforce applicable restrictions through the shared equipment validation system.

### Dread Armour and character feedback

- **Dread Armour · Resolved in M91-R.** Installed prototypes 8068 and 8084 carry the medium and small fit flags respectively, with no gender-only flag. CE checks fit before dispatching WieldOn. The rejected operation was the reversible SCR pair 30287/30288. Its attachment counter applies ten copies of reaction effect 283 to the wearer. The equipment transaction now recognizes that fixed-count loop and removes its effect on unequip. Installed tests cover both sizes, wrong-size rejection and save restoration.
- **Weapon MSR · M91-R, native appearance awaiting manual verification.** The tooltip shows the effective MSR when Strength falls short. Classic keeps CE's red slot tint behind the equipped weapon and centers the localized MSR label at the bottom of the slot. CE's `item_weapon_min_strength` accounts for magick adjustment, hand-count flags and a shield or held item. Each missing Strength point reduces the attack roll's hit chance by five percentage points. Ordinary fit, hand and ART checks still apply.
- **Skill purchase feedback · Resolved in M91-R.** When the governing attribute is too low, the Classic message window shows the original attribute-specific error and the minimum for the next rank. Basic and technical skills use CE's attribute caps. Character points and training survive a rejected purchase. Native presentation and physical controls await manual acceptance.

M91-R RPC verified paid Melee and Bow training with the two guard dialogues, the Dread Armour reaction change on equip and removal, and the Dexterity 9 requirement for a second Melee rank. At Strength 1 the character equipped a Broadsword (MSR 14), Long Bow (12), Revolver (5) and Boomerang (6).

### UI — Pause menu background
- Priority: P2
- M160 native reproduction in `altarpasswordinventory`. The game world remains visible around the pause menu.
- Render a black background outside the menu artwork.
- Preserve existing menu dimensions and scaling.

### SAVE — New save name entry
- Priority: P2
- Clicking New requires an additional click on the green confirmation arrow before entering a save name.

### HUD — Day/night indicator artwork

- **Resolved in M82-R.** The GameClock binding drew the strips onto a one-pixel surface. It now uses the theme aperture, the original day and eight moon strips, and the clock pointer. Native captures cover afternoon, evening and morning, including after a save, restart and map change.

### Recovery and rest presentation

- **M160 native finding · P2 · Deferred.** Sleep should fade to black. Compare ordinary waiting separately and preserve its presentation. Preserve elapsed time, healing and interruption handling during the eventual sleep transition correction.

- **MOVE-003 — Fatigue collapse and recovery poses · P2 · M143 native acceptance pending.** In the native campaign, walking resumed at positive fatigue with the collapsed sprite still visible until a map change. The Caladon playtest and QUEST-010 also recorded a standing sprite while exhausted. M143 covers the shared fatigue lifecycle, including same-area movement after recovery. See COMBAT-013 for the isolated saves and player checks. [M143 evidence and launch](#m141-native-playtest)
- **P2, deferred.** Rest uses the original selector and hourly healing. The bed pose, sleep fade and follower sleep notifications need animation and party integration. See [MAP-004](#map-004--random-encounters-during-world-map-travel) for overland encounter transitions.
- Recovery items dispatch their installed Use SCR or supported Item_Used program. Unsupported scripted operations report their dependency and leave the item in the backpack. Remaining non-recovery device programs need their respective gameplay systems. Recruit inventory uses the shared transfer and equipment transactions.

### MOVE-004 — Friendly companions obstruct ordinary movement

- **P1 · M146 native acceptance pending.** The player reported repeatedly needing **Spread out** with two followers. In the later **virgil block door** checkpoint, Raethrys Telvanni stands at (62118,65660) and recruited Virgil (`2:a09dcd637a15d4118f1d00e02920220c`) waits on the Tarant Telegraph Office doorway at (62119,65658). On merged M145 (`f1f4509`), an order to (62119,65656) failed with `cannot reach the destination` before the first step. The search peaked at 128 discovered tiles. The corrected headless replay crossed Virgil in both directions before and after reload, with peaks of 20 tiles inward and 21 outward. The ground order to his own tile stopped adjacent. His saved identity, position and Wait order survived.
  - **CE and the player's vanilla observation.** For ordinary movement, `sub_425BF0` sets the ignore-critters path flag when the mover is outside combat mode. CE uses that flag on traversal edges, including diagonal corner checks. Its ordinary destination scan excludes blocking living critters, scenery and containers, and respects `OF_NO_BLOCK`. The PC’s fallback straight path rechecks obstructions during execution. Actor selection, overlap resolution via `AG_PLEASE_MOVE`, follower spacing and map placement use separate paths. The transit flag itself tests combat mode and critter type, without testing party membership or technological origin. The player confirmed ordinary party passage in vanilla. M146 applies that behavior to recruited and player-controlled companions while retaining RS collision for independent NPCs. [CE path flags](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/anim.c#L4880) · [Destination scan](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/path.c#L87) · [Traversal](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/object.c#L3235) · [Fallback step](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/anim.c#L5647) · [Overlap handling](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/anim.c#L14798)
  - **Root cause.** The sector baked mobile blockers into a count. The live occupancy projection turned a whole tile into a solid obstacle if any projected actor occupied it. Both route planning and step execution lost the occupant’s identity. Follower door routes also rejected the leader’s tile explicitly. RS now retains each active blocking actor’s identity and checks its current relationship at the movement edge. A solid actor sharing the tile still blocks it. Physical occupancy continues to govern landing protection, door closing and combat.
  - **Companion evidence.** The installed Summon Familiar and Hellgate programs create player-controlled actors. The Automaton and Medical Arachnid Hit scripts (30008 and 30300) transform the object into NPC prototypes 28462 and 28467 respectively and then join them to the player. The collision rule reads the resulting relationship. The construct regression starts at the deployed NPC stage and executes the original join statement.
  - **Combat, selection and travel.** CE computes turn-based walking cost from path length at two AP per tile, or one for a PC set to always run. A normal click on a living NPC selects the talk goal. During a map transfer CE recursively schedules accompanying followers at the destination location. Those decisions are independent of whether an exploration step may cross an occupied tile. [Combat movement cost](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/combat.c#L3482) · [Actor selection](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/ui/intgame.c#L3470) · [Follower transfer](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/teleport.c#L280)
  - **Large-party replay.** The controlled test brought the two recruited **cantopentomb** followers to the Telegraph Office and added the four companions above. All six occupied three consecutive approach tiles. Raethrys crossed in both directions. Virgil and Z’an then crossed in opposite directions with Raethrys on the doorway. After the leader reversed direction, all six settled within the normal one-to-two-tile formation distance, held their positions for four consecutive checks and stayed out of combat. The short player orders each explored fewer than 128 nodes.
  - **Controls.** A neutral resident joining Virgil on the doorway stopped an already issued route and blocked a new one. Leaving the party restored Virgil’s ordinary blocking. A blocked combat order spent zero AP, a legal walking step spent two, and the player could not step on another actor’s turn. The installed M134 Void crossings retained the player’s exact landing (947,1100), the accompanying follower’s initial placement and the sole exit at (947,1101). The party continued to the next crossing, and the saved arrival survived a fresh process. Prison and fortress transition controls also passed.
  - **Build and test results.** Formatting, strict all-target/all-feature Clippy, 342 headless portable tests and 389 windowed portable tests passed. All 50 selected installed tests passed, including three M146 replays, two M134 controls, nine movement and combat regressions and 36 resource tests. Both Linux release configurations built successfully. Physical input, Vulkan presentation and a matched vanilla comparison await the player’s check.
  - **Player check.** Load the isolated Telegraph slot, leave Virgil waiting and click open ground beyond him in each direction. Save to a fresh slot, reload and repeat. Use **cantopentomb** for Virgil and Z’an in the temple corridors and **b4khergan** for a familiar in exploration. Check formation after reversing, an independent NPC, a hostile combatant and a map crossing. The larger original summon slot opens during combat. Compare matched vanilla and RS frames before and after passage if a click selects the actor or door, a follower moves unexpectedly, or an endpoint differs.

  M146 playtest copies are in `$HOME/.local/share/arcanum-rs/regression-fixtures/m146-playtest/arcanum-rs/saves/`. The original file in each directory below is `<slot>.ars`. Paths are relative to `$HOME/.local/share/arcanum-rs/`.

  | Embedded name | Original directory | Slot | SHA-256 |
  |---|---|---|---|
  | virgil block door | `saves/` | `000000000000000018f15b74b8cf1b310008217e00000001` | `d1c8cd131fc4e60deea64b39669c3d5b6e44e7dd70b1d10c5cde2f19f0ab6258` |
  | cantopentomb | `regression-fixtures/m128-playtest/arcanum-rs/saves/` | `000000000000000018efcc106bf21b190001b56a00000002` | `fca23d4d593d50924408b1b99b510f9f0935b3f5e26e2fab7be51d066fff6395` |
  | voidportalsnotworking | `regression-fixtures/m133-playtest/arcanum-rs/saves/` | `000000000000000018effd26f04568a30003131c00000003` | `7d19398d6c9326be67f5971fc54bdd3a93dec04b05eb64fbff7a1b35cf5f942f` |
  | summoning reappearing after fatigue potion | `regression-fixtures/m135-playtest/arcanum-rs/saves/` | `000000000000000018f0212809499e110003db0200000000` | `4b5ff0ad32b4b6ebd59da9deb0507ff8bb9d42b33ebbbb5ed4bd4ad229fdae4f` |
  | b4khergan | `regression-fixtures/m135-playtest/arcanum-rs/saves/` | `000000000000000018f0213b020175190003db0200000001` | `48c270d0215ba40fdce992ce64bbe5e52815bf103a5ff92346951e99fe222bae` |

Launch the primary checkpoint on this machine with the optimized windowed build.

```sh
cd /home/anon/Work/arcanum-rs
XDG_DATA_HOME="$HOME/.local/share/arcanum-rs/regression-fixtures/m146-playtest" \
  ./target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --windowed --no-rpc \
  --load-slot 000000000000000018f15b74b8cf1b310008217e00000001
```

### AUDIO — Inventory opening and saved-game load feedback

- **Inventory opening · P2.** Opening inventory plays a different sound from vanilla. Verify the original sound ID and activation event against CE. Preserve the existing audio event and mixer architecture.
- **Successful saved-game load · Open.** During the M118 native playtest, a saved game loaded successfully and the player reported missing or incomplete confirmation audio. Compare a successful load in vanilla with CE to identify the original sound ID and exact playback event.

## Historical issues requiring revalidation

The M61 rollback removed the first M62–M64 implementation. The following observations must not be assumed to affect the reworked engine until reproduced.

| ID | Priority | Observation / reproduction | Expected behavior |
| --- | --- | --- | --- |
| MAP-001 | P2 | Open Tarant's local map. An earlier build reported `townmap/tarant/tarant.tmi: invalid atlas tile grid`. | Decode and display the original local atlas through normal VFS precedence. |
| NPC-001 | P2 | Recheck Tulla Interior and previously unresolved scaled NPC/creature appearances against CE. | Resolve original appearance data through the generic mobile renderer. |
| UI-002 | P2 | Inspect the top HUD time/sky display. M63-R screenshots show an empty pale field. Determine whether this is an inactive component or a rendering discrepancy. | Display the applicable original ART/state once its dependencies are available. |

M92’s Tarant TMI grid correction under MAP-003 supersedes MAP-001. The M82-R day/night strip and pointer captures under **HUD — Day/night indicator artwork** supersede the empty-clock report in UI-002. NPC-001 still needs an identifiable scaled actor.

## Deferred gameplay dependencies

These are planned capabilities, not regressions. Implement in their own milestones rather than attempting to fix them through UI workarounds.

- **M64-R:** interactive inventory rearrangement, transfers, Take All, Arrange, ground pickup/drop and drag cancellation; developer unlocking of ordinary locked containers (verify existing command behavior first).
- **Inventory extensions:** generated loot, consumption, decay and scripted inventory behavior as their dependencies become available.
- **Later systems:** combat, broader script and spell execution, and uses of crafted devices.
- **Use action:** the inventory Use box accepts original lockpicks. Other targeted items need their own gameplay mechanics.

### Pending campaign checks and optional field repair

- **Grave digging · Hotbar use confirmed.** M94 runs the shovel's SCR 2942 against an original grave. The changed artwork and replacement Use script survive a reload. The player subsequently dug up graves from the hotbar (UI-008). The specific quest outcomes at Caladon and Roseborough still need a campaign check.
- **Field repairs · Optional QoL · Deferred.** Allow Repair to target a deployed mechanical companion in the field without first retrieving it into inventory. This would extend vanilla behavior.

### MAP-004 — Random encounters during world-map travel

- **Implemented in M104-R, pending native acceptance.** Travel previously advanced the clock without checking the sector beneath the moving party, and reopening the atlas cleared the route. Travel now uses the wilderness encounter scheduler, the original regional and terrain tables, and the normal overworld, dialogue and combat systems.
- **Vanilla reference.** The player confirmed immediate entry, hostile encounters locking travel, and the previous destination remaining plotted. Their screenshots show spiders in the Vendigroth Wastes, the Molochean Hand addressing the party, and a robber offering to accept 200 coins on the plains. Three pre-departure saves exercise these cases in Arcanum-RS. [Native acceptance steps](MAP_UI.md#native-encounter-acceptance)
- **Headless verification.** Installed-data replays reached combat with Dread Spiders, paid the robber and passed the Hand’s Persuasion checks. Reloading preserved the peaceful outcomes, gold and actor identities. The atlas regression crossed a waypoint, checked both map locks and resumed at the next sector to the exact Tarant arrival tile.

### Destructible World Objects

The original control box, steam engine, Simon Plough’s locked barrel and a temple dresser were verified in the playable engine. The break scripts and both destroyed machinery sprites come from the normal VFS. Both machines remain solid. The barrel and dresser disappear, release their collision and transfer their contents. A restored seven-item junk pile retained all seven original item identities through map changes and a process restart.

The temple door lost its blocked edge when it broke, and the player walked through it. Native Take All transferred both original barrel items to the player. A warehouse combatant subsequently occupied the former barrel tile and blocked the player there. An M84-R save loaded with its original player location and an empty device queue.

Guard hearing and responses to property damage share the outstanding guard-AI dependency in LOCK-001. Breaking a trapped structure invokes its Use trap with the melee attacker as the direct victim. Ranged destruction can set off an area trap. Alternate explosive devices with unsupported spell components and a comprehensive audit of original object scripts remain open. Timed devices in an unloaded sector resolve when the sector becomes active again.

The initial M85-R installed-data run passed 79 of 83 checks. After the Classic HUD test correction, 80 of 83 passed, including the HUD and authored control-box checks. The remaining failures are the documented Bates lighting, dining-room mobile shadow and Kna Tha rabbit cases.

## Regression watchlist — previously corrected

- **QUEST-008 — Black Mountain Mines Pillar of Truth · P1 · Resolved in M122.** The pillar was missing in both earlier native runs. The player tested the corrected build and confirmed the pillar works. The final-chamber save reported as `crazy dwarf bmm` appears in Load Game as **bmm crazy dwarf**. Verification used copies. The original slot starts at (86,157) on map 5005, at story state 4, with Bates dead and quest 1014 accepted from his journal. The earlier `bates mage` slot and first-run image `theend_bmm.png` are preserved under `regression-fixtures/technologist-black-mountain-mines/`.
  - **Placement and rendering.** Vanilla shows a carved cylindrical column among the rocks to the right of the campfire. The module places `maps/bmc/g_cd485541_6497_48e1_90a0_dd18104974b1.mob` at (87,151), sector 134217729. It is NPC prototype 17087 with scenery ART `0x41380ac0`. The loader indexed the actor, then rejected its scenery ART and lost its interaction target. The save has no visibility change for the pillar. CE resolves current ART by family in `name_resolve_path`, and `tb_ui.c` dispatches Examine and Dialog by object. The shared RS renderer now draws `art/scenery/df_column.art` and preserves the actor identity and scripts. The installed-data regression checks that the column has visible, pickable pixels.
  - **Reading on the copied campaign.** Examine runs SCR 1143 and describes the roughly hewn writing. Using the pillar runs SCR 1168 and opens five dialogue pages, matching the player's vanilla captures. Page one sets flag 1007, advances story state to 5 and mentions quest 1015, *Look for the Black Mountain Clan on the Isle of Despair*. Reaching the final page adds rumor 2023 to **Rumors & Notes**. The exit response on the Bates-journal route (line 12) completes quest 1014. The clue and logbook state survived a save and reload.
  - **Gudmund Ore Bender.** He was absent on the first native run and present on the second. His NPC (17124) starts switched off at (88,154). Heartbeat 2468 toggles visibility and detaches once story state exceeds 3. The chamber save contains both changes. On a separate copy, his dialogue (1065) directed the player to read the pillar and left story state 4, flag 1007 clear and quest 1015 unknown. The first-run absence remains unreproduced and its cause is unknown.
  - **Ashbury.** Reading the pillar left area 8 undiscovered on the RS copy. The player confirmed in vanilla that neither the pillar nor Gudmund marks the city. Asking the Tarant ship captain where Ashbury is takes response 522 to line 524 of dialogue 1749, whose `mm 8` marks the city. Bates's referral also marks it in dialogue 1047 (lines 530, 860 and 965). M123 verified the Tarant route and onward passage (DLG-010).

- **Dynamic actor shadows (M93).** A caster used to stay at its authored spawn tile after its NPC moved or disappeared. Shadow membership now follows the active raster, including follower and summoned critter placements. Movement samples the sprite's current gait offset against the original light lookup. CE's `object_draw` skips flat bodies, `sub_42FF40` sets the flat flag as a death animation finishes, and the decay event destroys the object. The shadow pass follows those transitions and derives membership anew when loading a save or activating sectors. Native visual acceptance is pending.
  - The installed Bates kitchen stride changed the directional mask with zero uploads on warm Vulkan replay. Tarant sector exit and reactivation, Virgil's relocation, scripted deactivation and corpse decay across restart passed. The full M93 installed suite passed 109 of 112 checks and reproduced the three historical preview failures listed above.
  - Live `objects` RPC reported a Tarant NPC authored at (62139, 65663) casting at (62137, 65648). After a trip to Bates and back, the same identity cast at the latter tile with the current nighttime masks.
- **NPC movement and scene activation (M87-R).** Walking previously reran sector activation for each successful step. A step now updates the actor's draw order, shade, target and occupancy, and moves its scheduled heartbeat to the new tile. Sector activation reconstructs the same state from saved placements when the active sectors change. The active actor index continues to limit corpse decay to present actors, and script-enabled actors use their effective flags for rendering, collision and combat targeting. [Installed replay and timings](PERFORMANCE_BASELINE.md#m87-r-npc-movement).
- **Warm sector changes (P2, deferred).** A Tarant camera traversal required 36 real activations with zero reads or evictions. Median time to a ready view was 31.10 ms and p95 was 60.96 ms. Check ordering and lighting preparation on genuine footprint changes before changing the streaming or GPU upload policy. At a fixed camera, CPU preparation of visible draws averaged 1.48–1.63 ms across the three tested locations. Frame presentation remains for manual acceptance.

- **CAM-001 and MOVE-002. Verified in M81-R.** WASD and arrows pan independently of the player. Scrolling works across the passive bottom HUD. The character name, save name and developer console accept WASD without moving the view. CE’s `scroll_speed_changed` uses 20 horizontal or 10 vertical pixels per normal isometric update. The playable engine uses a configurable screen-pixel rate in every direction. [Camera configuration](APPLICATION_CONFIG.md#settings-and-precedence)

- **M79 opening events and camera. Resolved.** A fresh campaign opens Virgil’s authored dialogue from his heartbeat. Scripted passengers fall and the original flat corpse poses expose Isaac’s camera and Wilhemina’s note. The independent camera stays put while walking and across save/load, and centers on map arrival. [Later Crash Site evidence](QUEST_COVERAGE.md#m160-crash-site-branch-matrix).
- **M79 menu music and creation sounds. Resolved.** The shopping map’s entry sector selects scheme 26 and the installed Arcanum theme. Native output captured the theme on launch, through creation and shopping, and again after returning from the Crash Site. Artwork buttons use the original press and release samples. At the merchant, picking up, buying and selling a dagger produced the item samples. Cancelling the drag and an unaffordable purchase produced no drop cue. A drag-purchased dagger was equipped after native save and load.
- **Classic main and pause lettering. Resolved.** Both menus use the original dark red face and bright selection. The relief uses the ART glyph coverage. Labels use their measured frame extents and configured top and center independently of the hitbox. Vulkan captures covered normal, hovered, keyboard-selected and modal-disabled entries. A narrowed external button at 120% effective scale retained the full label and its configured click area.

- **UI-009. Resolved.** Quit Game returns to the original main menu after confirmation. Native checks covered loading the previous character, creating a second character and exiting from the main menu. Starting a new campaign copies the new character and owned items from the merchant session in transaction order. Merchant state, old character effects, quests and rumors stay with their original session.
- **Combat speed (M80-R). Resolved.** Classic Options loads the original three mode labels. Fast turns skip the acting character’s movement frames. Paired native Kree encounters retained the turn order, AP, rolls, damage and summoned ally. [Combat verification](AGENT_WORKFLOW.md#combat)
- **COMBAT-002. Resolved.** NPC and summon steps previously changed tile without a walking pose. Kree bandits, the Crash Site wolf and an Orcish Champion now use their directional walking and falling ART. A saved wolf fall resumed after a full restart and stayed on its last frame after a second F8 during the player's turn. Spell targeting remains active across casts until cancelled. Native right-button release restored the ordinary pointer. Quench Life completed its callback once during turn-based combat.

These are not open defects. Retain focused regression coverage and reopen only if reproduced.

- HUD and active panels overlap at large UI scales, or opening a panel changes HUD scale. M63-R reports a stable viewport-fitted layout based on 800×600.
- Inventory button cannot close an open panel; keyboard and mouse toggle behavior diverge.
- UI-010. Classic HUD and dialogue text discarded fine strokes by reducing
  15-pixel Flare12 frames to 12 pixels with nearest sampling. M70-R restores
  native ART metrics and preserves coverage for explicit reductions. Vulkan
  checks cover both requested desktop scales and the 800×600 reference.
- DLG-002 layout. Long Classic dialogue responses used fixed, clipped rows.
  M70-R wraps and scrolls rows with shared input bounds. Native checks use a
  long VFS override at 800×600 and select a response after scrolling.
- UI-007. Classic item hover text and counters display original stack quantities. Native checks use the authored Crash Site Cave ammunition.
- UI scale changes trigger expensive asset reconstruction, texture uploads or noticeable stalls.
- Inventory transfers lose object identity, duplicate items, or mutate state on rejected placements. M62-R reports atomic whole-object transactions across map changes and sector eviction.

### Kree statue and altar

**Native acceptance passed for both interactions.** The scenery-ART container watchlist tracks M63-R's classification and reachability corrections. In [`kree statue`](#m155-campaign-saves), the player confirmed the statue opens as the container for the Golden Idol of Kree and the Kree altar interaction works. Related quest branches and the separate locked-container rejection check remain unverified.

### MAG-002 — Wrong wall, summon and elemental ART

- **Priority** P1. **Status** Resolved and checked against vanilla captures and native Vulkan gameplay.
- Spell `Proto` operands use the basic prototype numbering in CE `magictech.c` and `proto.c`. The serialized ID is the basic ID plus 20. Wall of Stone, Wall of Fire, Wall of Force and Squall of Ice use serialized prototypes 4052, 4051, 4050 and 4054 respectively. Squall uses blank scenery with animated EyeCandy. The former raw-ID lookup loaded unrelated world objects. The winning spell and EyeCandy definitions were in Arcanum5.dat.
- A second error discarded `Apply_AoE: Tgt_Summoned` EyeCandy. The generated owner now supplies the world anchor, and the installed EyeCandy record supplies animation, layer, sound and lifetime. Stock wall casts form five tiles in vanilla. Stone and Force blocked a mouse-issued route into their rendered footprint until dismissal. Fire and Squall admitted the player and applied damage on the rendered tiles.
- TIG determines the stored rotation count from bit zero of the ART header. The earlier whitelist rejected original single-rotation summon arrival frames with flags 0x11, preventing the callback that reveals the model. Palette and frame bounds remain validated.
- Actor forms and summoned creatures use the normal directional ART and palette cache. The summoned Trait reset reads the prototype’s original AID, which distinguishes the Phantasmal Fiend and Hellgate demon even though they share a monster ART file. Guardian Ogre also needs its worn armor from prototype inventory source 93. The shared inventory generator and equipment appearance rules supply the armored model. The vanilla mage already had a Familiar when comparisons began. Its visible model supplied the reference for the newly cast RS Familiar.
- The installed Earth college names its fourth spell **Body of Stone**. Each elemental form walked using its directional ART, survived F7/F8 and restored the prior player appearance on dismissal. Native audio output confirmed the original Guardian Ogre caster, arrival and reverse cues 23030, 23035 and 23038. Frame-exact timing and sound parity across every pose remain unmeasured.

## Grand Compatibility Sweep

Once the principal gameplay systems are interconnected, revisit P2 issues in focused subsystem passes. Use CE source, installed data, existing reference screenshots, RPC and world-scan evidence. Group defects by root cause rather than location. Prioritize missing dependencies before downstream symptoms.

Use [PLAYTEST_CHECKLIST.md](PLAYTEST_CHECKLIST.md) for regression checks. Extend automated coverage where practical, but verify mouse/keyboard behavior and visual presentation through the actual playable executable. Update this register when an issue is reproduced, deferred, corrected or invalidated by a later implementation.
