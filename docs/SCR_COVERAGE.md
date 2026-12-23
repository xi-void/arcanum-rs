# Original SCR interpreter coverage

M171's [manufacturing service](DIALOGUE.md#follower-manufacturing-m171)
is a DLG effect. S1046 already dispatched the correct follower branch.
No new SCR opcode or campaign override is required. The M170 Harm replay
also exposes a separate [EnterCombat limitation](KNOWN_ISSUES.md#m171-follower-controls).

## Tarant script diagnostics

**22 December 2026 · M169 baseline.** The maintainer reported the
following failures in native play. The installed VFS confirms the winning
resources. These are context-specific limits of existing handlers.
[Checkpoints](SAVEGAMES.md#tarant-and-cumbria-playtest)

* **S1160 · DLG-014.** [CE condition 21](https://github.com/xi-void/arcanum-ce/blob/main/src/game/script.c#L926-L953)
  looks for an object name in equipped slots 1000–1008. For a player
  trigger, the [RS interpreter](../src/content/script.rs) checks the
  player and active followers. Focus 13 requires every member to match,
  focus 14 any member. A speaking follower counts once. Packed items
  and substitute stock do not count. S1160.0 requires everyone to wear
  name 2805 (Servant's Clothes for Gilbert Bates Estate). It floats
  D1160.1 for servants or D1160.2 for citizens.
* **S2833 · [NPC-015](KNOWN_ISSUES.md#bates-mansion-guards).** Upstairs
  guards check sight before the estate flags. On the intrusion route
  the disguise check at statement 10 concerns the triggerer alone.
  Without disguise or admission, statement 14 calls S1160 at statement 4,
  bypassing the greeting and issuing the attack.
* **S1151 · LOCK-001.** `Unlock scr/01151batesmansiondoor.scr` in
  `Arcanum2.dat` stopped at action 5, statement 1 with f1024 set.
  CE's `SAT_REMOVE_THIS_SCRIPT` clears the current attachment and
  continues execution. [Door::may_open](../src/content/world/interaction.rs)
  stages removal of this door's Unlock attachment. Route searches,
  diagnostics and failed attempts discard the request. Opening the
  door commits the removal, which survives a save and reload. Other
  script writes remain unsupported during Unlock inspection.
* **Shadow Shield · EQUIP-001 · M173.** Prototype 8216 and both scripts
  resolve from `Arcanum5.dat`. S30304 reads the wearer's effective alignment
  (stat 19) at statement 2 and returns for zero or positive values. For
  negative alignment it negates the value, [divides](#sat_divide-discrepancy)
  by 20 and then by 2, and stores effect 63 (`ac +1`) in counter 2. Action 91
  scales the strength by item power and rounds to the nearest copy in
  counter 0. S30305 calls attachment 24 at entry 1, which jumps to statement
  13 to remove those copies. The [wield decoder](../src/content/script/wield.rs)
  checks both loops. The save records alignment alongside aptitude for this
  calculation so later alignment changes cannot alter the worn bonus on reload.
  In the [Tarant save](SAVEGAMES.md#tarant-interaction-checkpoints), −414 at
  full power gives ten copies. CE's `object_get_ac` applies the effect to
  armor and again through `STAT_AC_ADJUSTMENT`, for +20 total AC.

**Factory defense · [1040](KNOWN_ISSUES.md#bates-factory).** Three initially
hidden actors run S1169 on recurring Heartbeat. Despite the resource name
`scr/01169sabotuers_first_heartbeat.scr`, they need no scheduled call.
The installed script tests Appleby's quest, hours 0 through 3, owner-to-PC
distance and f2459. Its final reveal effect (action 104, statement 17)
used to reject the whole callback. FirstHeartbeat and Heartbeat now stage
the effect and resolve its target after the visibility changes commit.
S1253 still counts the deaths and D1060 handles the report.

The captain's final reply (D1060.128) resumes S1060 at statement 62.
Dialogue now supplies nearby doors to focus 19 loops. Action 53 sets
the current door's lock through the same map state as a direct Use
script. Changes publish only when the reply commits. The
[corrected CE implementation](https://github.com/zsogg/arcanum-ce.combat/blob/fcbec00e00100a313e628730b59b0252571c55c3/src/game/object.c#L4259-L4294)
preserves the numeric mode. Only 1 locks, and only 0 schedules a relock
one hour after unlocking. S1060.64 uses 2 to unlock the gate permanently.
The gate's own Unlock callback is covered separately under
[LOCK-001](KNOWN_ISSUES.md#lock-001--remaining-access-dependencies).

The [RS range table](../rules/rs_heartbeat_ranges.mes) deliberately changes
S1169's inclusive limit from 3 to 30 tiles. Columns identify the distance
statement, comparison, expected literal, new limit and group spread.
One extra tile lets an adjacent actor read f2459 when the nearest is
exactly 30 tiles away. The group shares a callback deadline and runs
nearest first. This lets the others read f2459 during the same pass,
before combat can suspend heartbeats. Unrelated actors keep their places
in the callback order. Movement and perception keep their normal limits.
Loose and mod scripts keep their own gates. A VFS
override of the table with `{1169}{10 12 3 3 1}` restores the original
distance.

**Mansion sale · [U10](KNOWN_ISSUES.md#bates-mansion-sale).** S1037
sets f1009 when Bates dies. Moreau is already placed at (61997,65598)
with `OF_OFF`. The winning `scr/02891realtorhb.scr` in `Arcanum5.dat`
checks f1009 and switches him on. It has no distance test. CE's
`ai_timeevent_process` gates recurring callbacks at 30 tiles and can
schedule a distant check five seconds later, with up to five more
seconds on first registration. RS keeps that radius but wakes an
initially hidden actor whose callback was skipped for distance when
the player enters range. Group encounters keep their shared timers.

D2890.33 pays 100,000 gold. Line 60 sets f2676, transfers key 4423
and awards R1069. S2890 then skips the sale and S2891 replaces its
own heartbeat with S1338. Beyond ten tiles with unrestricted scrolling,
S1338 hides and destroys the seller. Heartbeats now provide the owner
to action 68 and use the same staged removal as tile and timer scripts,
including the object's Destroy callback. A successful removal cancels
the actor's pending heartbeat and persists through the existing save data.

## M170 follower relationships

SCR action 21 still performs a forced scripted join. Actions 22 and 67
remove or park the relationship. New scripted memberships retain that
origin across waiting and resume, so the follower sheet cannot unlock
manual spending for a scripted escort. Normal dialogue recruitment
uses the same party state with the [original follow checks](DIALOGUE.md#follower-responses-m170).
The `ce` sheet request and the refusal acknowledgement belong to DLG.
No new SCR opcodes were required.

## M169 actor scripts

The historical counts below describe their original audit. The regional
tests exercise self-name and invulnerability checks, heartbeat knockdown,
changing a heartbeat attachment, calling the owner's heartbeat at a
specific statement from dialogue, reading unrestricted scroll distance
and teleporting the original mobile after the party leaves its vicinity.
Actor effects (77/78) store effect and cause on the affected identity.
Player and NPC statistics resolve their modifiers through the mounted
effect rules. Older saves default to an empty list.

CE action 41 continues on a missing named item. When the receiving PC
cannot fit an item, the original owner retains it and subsequent
statements run. Compare S1676 with a full pack and the dialogue gift
fallback in M144. In the latter case the object can be dropped on the
ground. Only the script opcode stages an optional transfer. A required
transfer that cannot fit still rejects the entire staged transaction.

### One-shot departures

CE's `ai_timeevent_process` in `game/ai.c` processes the first AI
event for a living actor separately. It can settle an unled actor's
waypoints or standpoint and runs FirstHeartbeat before the ordinary
heartbeat gate. `sub_4AD420` excludes dead actors, turn-based combat
and distances above 30. `object_dist` uses the larger absolute tile
delta. A distant non-follower in an unloaded sector can stop receiving
events altogether. The next pulse otherwise takes 250–5000 ms, plus
up to 5000 ms of initial jitter. CE can also snap an eligible actor to
its current shift on **source** reactivation in `ai_standpoints_process`.
RS normally settles a shift only if the goal sector is simulated.

The [two knights](QUEST_COVERAGE.md#roseborough-reunion) expose a gap
between AI scheduling and the authored trip. Druella has no applicable
FirstHeartbeat. S3072 measures self to PC (71), gets the scroll limit
(90), adds 10 and tests limit ≤ distance. Unrestricted scrolling gives
zero, as in RS. CE's restricted mode uses PE/2 + 3. Thus an ordinary
RS pulse has a departure window of **10 through 30**. Fast travel can
skip it entirely. The script has no elapsed-time test. CE source and
the installed data establish the risk. The reported missing actor and
walk back to the barracks were reproduced in RS. The maintainer has
since [accepted the corrected reunion](SAVEGAMES.md#m169-reunion-retest)
in RS. Vanilla timing was not measured.

**Intentional compatibility deviation.** On load or entry within 30
tiles of a saved scripted day standpoint, the [scheduler](../src/content/world/heartbeat.rs)
checks for an outstanding departure there. The PC position drives
this check independently of zoom, camera and the source sector. The
owner must be an available living original on this map beyond normal
AI range, without follower, combat or scripted walking duties. The
lookup uses the authoritative displacement or the original mobile
index. It does not activate the source sector.

The [SCR check](../src/content/script.rs) accepts only a distance
test against the PC, a literal self-teleport to the assigned day tile,
an optional single counter decrement, detachment and return. A local
flag guard can bypass an already completed initializer only when the
departure flag is also set. The normal interpreter evaluates the
actual distance and runs that path on staged state. Only a matching
same-map teleport with detachment commits through the existing actor
transaction. The normal schedule can then handle the night shift.
Other scripts, nearby actors and FirstHeartbeat keep their ordinary
dispatch. No remote AI loop or new saved queue is involved.

## M105 census

M105 baseline against master `095ea5a` and Arcanum-CE `fb721982`, using CE's `src/game/script.h` enums and `script_execute_condition`, `script_execute_action` and `script_resolve_focus_obj` in `src/game/script.c`. The installed stock campaign with UAP resolves 2,426 SCR paths comprising 24,376 statements. The census decoded every winning direct `scr/*.scr` resource using the production VFS and SCR decoder.

Of 142 CE actions on master, 21 have ordinary handlers, 61 have restricted handlers and 60 lack general dispatch. Of 53 conditions, the corresponding counts are 9, 21 and 23. Missing handlers account for 1,224 action sites and 292 condition sites. A restricted operation can block a script even when every opcode in it has a handler.

To repeat the census on a different installation, set `ARCANUM_GAME_DIR` and run `cargo test --locked --lib installed_scr_opcode_census -- --ignored --nocapture`. The tables count static condition sites and both action arms, including unreachable arms. Files are distinct winning paths per opcode. To establish reachability, exercise the relevant attachment and branch.

## M160 actor location and vicinity

**Initial placement.** CE `ai_timeevent_process` runs FirstHeartbeat on activation and uses `sub_4AD420` to gate ordinary pulses at 30 tiles. The installed S1787 is an ordinary pulse 40 tiles from the new PC. Its entire program chooses between hiding self and detaching (f2356) or killing self and returning. On first registration RS also evaluates that bounded placement pattern on loaded distant actors. This is a compatibility accommodation for the reported opening timing. CE's range test alone does not establish an offscreen pulse at that distance. Ordinary AI, generators and subsequent pulses retain their range. The existing death transaction and saved actor state prevent replay. S1781 has the same structure with f2350.

**Scripted death and decay.** CE `script.c` sends SAT_KILL through `critter_kill` → `combat_dmg` (CDF_DEATH, animation 7) → `critter_notify_killed`. With default Dying allowed and the victim still present, `critter.c` schedules the same game-time decay event as for combat deaths unless OCF2_NO_DECAY (0x40) is set. `critter_decay_timeevent_schedule` uses 86,400,000 ms for a critter. The player confirmed disappearance in vanilla. The interval comes from CE and remains unmeasured in vanilla.

The installed Merik instance has 2 damage, flags 0x4030 and no field 65 override. Prototype 17232 supplies CRITTER_FLAGS2 = 0. Merwin Tumblebrook (17212, S1781) has 0 damage and the same flag inheritance. Preston (17198), Isaac (17088), Wilhemina (17099) and the pilot (17262) also inherit zero, but arrive with 32,000 damage, flags 0x4434 and no kill heartbeat. Reading an already dead placement does not dispatch a new kill or start a timer. See [SAVE-001](KNOWN_ISSUES.md#save-001--zephyr-passengers-appear-to-die-again-on-return-to-the-crash-site).

**Exit timing.** S1716 sets f2320. S1717 wakes its owner and sets both standpoints to (92964,82671). Action 71 compares the actor and PC on the pulse. At distance ≤4 it calls the dialogue attachment at statement 0 and freezes the standpoints at the actor. CE's `ai_timeevent_delay` is 250 + 4750 × min(distance, 30) / 30 milliseconds, with initial jitter. Neither a continuous interception goal nor a travel gate follows from this program. Dialogue local 1 belongs to the dialogue attachment. It cannot alone prevent the heartbeat from calling again. See [dialogue eligibility](DIALOGUE.md#scripted-speech-and-map-replies).

The exit agent's heartbeat S1717 reached statement 9 after requesting a greeting. Missing action 95 rejected the transaction, losing the greeting as well. CE `SAT_GET_LOCATION` reads the object's location once and writes X then Y through `script_set_value`. RS shares action 71's location lookup for the triggerer, attachee, local PC and current scenery loop object. Missing locations and invalid destinations still fault. The installed test compares both resulting standpoints with the moving actor's real position.

On death, S1728.1 separately failed at action 18. CE resolves focus 8 around the attachee, including PC and NPC objects. Actor event dispatch now prepares the existing bounded vicinity snapshot on demand and clears it before committing. S1728 can finish setting f2324 even with no Virgil nearby. See the [exit regressions](../src/content/world/interaction/tests/crash_site.rs). The M105 tables below remain historical.

S1328.0 also rejected action 49 when the agent or Virgil stepped across the map hint tile. CE calls `area_set_known` on the resolved object and continues regardless of its return. A non-PC cannot mark the local map. That entrant can still trigger the rest of the script. S1328.4 uses action 81 to invoke the stepping NPC's dialogue attachment at statement 14 with the local PC as triggerer. This uses the same deferred speech dispatch as an NPC selected by a vicinity loop, including any current attachment replacement.

## M157 group visibility and ticket reservations

**First divergence.** Esquire opened SCR 2232 at statement 0 and reached statement 12, DLG 1. Reply 2 selected continuation −14. Before the fix, the production response diagnostic named stage `script_continuation`, statement 15, `writes_committed: false` and the following error (local directory omitted).

```text
scr/02232ticket_agent_front.scr from Arcanum5.dat (mount 7, zlib): Arcanum2.dat (mount 4, zlib): unresolved script condition 15 at statement 4 at statement 15
```

Action 6 at 14 had already staged the new Dialog attachment. Action 7 at 15 invoked SCR 1751 at statement 3. Its condition at 4 failed on the first group member. The earlier action 6 reports did not reproduce. The same agent is the attachee throughout, with the player as triggerer.

**Condition 15, `SCT_OBJ_IS_INVISIBLE`.** CE `script_execute_condition` resolves operand 0 using `script_resolve_focus_obj`. It counts targets with `OBJ_F_SPELL_FLAGS & OSF_INVISIBLE` (0x00000001). The true action requires at least one match and either every target matching or an “any” focus. An empty set takes the false action. Focus 10 means the single current loop object. There is no numeric threshold or second operand. A spell that reveals invisible targets does not remove this bit.

RS already handled the player. Conditions 12–16 now use the shared single-actor resolver, including looped actors. The dialogue snapshot includes effective spell flags by stable NPC identity for active followers and nearby actors. Unresolved targets still fault. The change does not add direct set-valued tests for all focus kinds.

**Winning installed UAP resources.** The front SCR and DLG 2232 and both destination DLGs come from `Arcanum5.dat` (mount 7). The destination SCRs come from `Arcanum2.dat` (mount 4). After the initial appearance and associate checks, action 84 at 8 reads the agent's area. Statements 9–11 set or clear local flags 5, 6 and 7 for areas 8, 3 and 21 respectively. Tarant sets flag 7, hiding the Tarant return route (1750). DLG 1 offers Ashbury, Blackroot, refunds and farewell. The refund menu starts at 12.

| Destination | Buy / refund reply (ordinary IQ) | SCR 2232 buy / refund statements | Called SCR and matching DLG | Reservation flag / seats |
|---|---|---|---|---|
| Ashbury | 2 / 13 | 14–16 / 17–19 | `01751ticket_agent_tarant` | gf 2327 / gv 1037 |
| Blackroot | 3 / 14 | 20–22 / 23–25 | `02233ticket_agent_blackroot` | gf 2487 / gv 1066 |

CE action 6 changes the script number and continues. Action 7 (`sub_44B030`) loads a private header, inherits the attachment point and resolves triggerer and attachee from operands 2 and 3 (focus 0 and 1). The caller resumes at its return statement. RS queues the callee's requested dialogue with its own script number and statement. The authored −1 exits execute statement 1 of the replacement, restoring 2232, then return at 2.

* **Buying** starts at callee statement 3. Action 18 snapshots focus 13, the triggerer's followers followed by the triggerer. At 4 the invisible arm does nothing and the else arm adds one to temporary 0. Action 19 at 5 repeats from 4 until exhausted. Statements 6–7 copy the result to gv 1035 and cap it at 13. Statement 8 opens DLG 1.
* **Pricing** follows the answers. Lines 142 and 149 recommend the mage's caboose or first class. Both reach line 16. The counter has no aptitude gate. Persuasion 15 can skip a repeated questionnaire. Responses 17–29 match gv 1035 exactly and nominate 1–13 seats. The authored price is 75 per seat, or 50 via Haggle 12 and lines 59 and 35. With two seats the regular path is 18 → 177 → 178 → 310 → 311. The short-funds reply 180 and decline 182 clear the count and float line 313. An existing flag routes another request to 62.
* **Refunding** starts at statement 10, DLG 339. The seat count selects the eligible responses. For two seats either 341 or 369 pays 100, clears both fields and reaches 325, then 326 exits. A zero count leads to denial at 320. The refund is 50 per seat even after a discounted purchase. CE `DIALOG_ACTION_GOLD` transfers a debit to the speaker and creates a positive award for the player.
* **Ownership** is the saved reservation. No ticket prototype, creation action or item transfer appears in these branches. Conductor SCR 1748 and 2237 read the corresponding seat counts at 12 and 14. Their boarding replies clear the same fields. [Transaction safeguards](DIALOGUE.md#payment-confirmation) · [Installed campaign tests](../src/content/world/interaction/tests/tickets.rs) · [Native checkpoints](SAVEGAMES.md#m157-native-checkpoints)

## M155 wield scripts and combat entry

CE `item_equipped` and `item_unequipped` call the item with its wearer as triggerer. The installed `Arcanum.exe` pushes 24 at 0x46783D and 25 at 0x467D3F before calling 0x441980. The winning instance or prototype supplies those attachments. CE `sub_44B170` (action 81) can call the item's WieldOn attachment at a specified statement, including its removal code. Statement numbers below are zero-based.

| Winning UAP pair | Effect on the wearer | Removal via attachment 24 |
|---|---|---|
| 30059 / 30060, Cursed Berserker Staff | Global flag 2531 clear selects strength 3 for effects 221, 223, 225 (+1 ST, DX, CN per copy). Set selects strength 4 for 220, 222, 224 (−1 each). | Entry 1 jumps to 36. Both sides test the same flag in each populated counter loop. |
| 30153 / 30154, Hexed Barbarian Armor | Strength 20 for 219 (+1% to each of five resistances per copy). Strength 3 for 257, 220, 222, 230 (−1 Dodge, ST, DX, PE per copy). Both groups apply together. | Entry 1 jumps to 33. The second group removes 257 last. Each counter, flag branch, effect ID and copy count must balance. |
| 30303 / 28005, Machined Plate | Strength 3 for 103 (+1 ST per copy). The nonzero arm of the exit test at 2 adds the effect. | Entry 5 copies counter 0 and removes one effect per iteration. The axe filename is incidental. |

Both Kree pairs and 28005 resolve from `Arcanum2.dat` (mount 4). The winning 30303 is the ten-statement `Arcanum5.dat` version (mount 7), ahead of eleven statements in `Arcanum4.dat`. The loose prototypes 8065, 8081, 8093, 8101 and 8311 all bind 30303/28005 and have complexity −30. The recovered campaign item is 8093. The effect definitions come from loose `rules/effect.mes`.

Action 91 uses CE `item_effective_power_ratio` and rounds `(strength × power + 50) / 100`. The attachment stores its activation inputs with the original item ID. Rebuilding statistics and restoring a save use that snapshot. Removal withdraws the copies contributed by that instance. Both Kree WieldOn programs also request script EyeCandy 30 for an identified equip outside an aptitude rewield. None of these pairs schedules a timer.

The staff binds **30056 to both Hit and CriticalHit** (7 and 34). CE dispatches Hit first, then CriticalHit on critical impact. Action 91 scales 100 by the staff's power. Action 80 reduces it by the target's opposing aptitude under `sub_461620`, with the wielder mitigating that opposition. If the inclusive 1–100 roll succeeds, a 1–2 roll chooses clear or set. The SCR calls entry 1, writes flag 2531 and calls entry 0. The interpreter stages the draws, flag write and matching callback pair together. Other equipment stays applied. An unmatched callback or unsupported pair remains diagnostic, including the unrelated Baneful Gauntlets timer.

[Campaign evidence and native checks](KNOWN_ISSUES.md#m155-equipment-and-combat-entry) · [Installed tests](../src/content/world/inventory/combat/entry.rs)

## M149 bank dialogue and alarm

**[Native acceptance passed](KNOWN_ISSUES.md#m149-native-checks).** SH-006 is closed. The player confirmed the M149 reputation behavior under PROG-003.

The winning `dlg/01279shrouded_hills_bank_teller.dlg` comes from `Arcanum3.dat` and `scr/01279shrouded_hills_bank_teller.scr` from `Arcanum2.dat`. The two [player saves](KNOWN_ISSUES.md#shrouded-hills-bank-checkpoints) first diverged at statement 27, after the correct weapon check at 7–9. Reply 15 entered at 25 and reply 11 at 14. Both rejected **action 36** with focus pair (10, 0). The earlier action 74 fault did not recur.

| SCR statements | Behavior |
|---|---|
| 14–18 | Set dialogue local flag 2 and both standpoints. Request a run toward (90232, 84175) and float DLG 22 on the teller. Re-entry via 0, 2, 5–6 can repeat the cry without repeating the transfer. |
| 19–24 | Snapshot the speaker’s vicinity. For the first name 6560, float line 20 from the teller’s DLG on that actor, provoke the actor and break. |
| 25–29 | Start a new vicinity loop. Provoke each name 6566, then return at 29 even if none matched. |

**Outlaw without a guard.** SCR 1279 statements 7–9 select surrender by weapon subtype. DLG 1279 line 10 has an empty condition and applies `rp-1049, rp1050`. Only after reply 11 or 12 resumes the script at 14 does the guard check run at 25–28. The player’s no-guard award agrees with this ordering. Live vanilla comparison remains open.

[CE SAT_ATTACK](https://github.com/alexbatalov/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/script.c#L1774-L1783) selects attackers with operand 0 and passes operand 1 first to `ai_attack`. The same executable as [M148](#sat_divide-discrepancy) confirms this at `0x447d2f`–`0x447d95` with loudness 1 and flags 2. At `0x448fc8`–`0x448fda` it passes range 3 to the run goal. RS now resolves the actual PC triggerer and stages the loop actor’s ID through the existing dialogue transaction and combat queue. A non-player triggerer cannot stand in for the PC.

**Faction assistance.** The teller and guard share faction 50. Previously the combat scan enlisted the teller as another attacker. Her AI packet 4 has a level gap threshold of 3, compared with 1,000 for the guard’s packet 0. At full health both saved parties exceed the teller’s threshold. RS shares the [flee decision](https://github.com/alexbatalov/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/ai.c#L2008-L2046) with scripted surrender. CE’s `ai_calc_party_size_and_level_internal` adds the leader’s level again for each follower. The executable loads the current list node’s handle at `0x4ae0e9`–`0x4ae0ec` and calls the level getter at `0x4ae0f0`. RS uses each active follower’s own level. Independent scripted movement continues during real-time combat and pauses during turn-based initiative. This change covers assistance and existing orders. General unscripted flight remains separate.

## M148 bank safe callback

[SH-007](KNOWN_ISSUES.md#shrouded-hills--world-interactions) closed after all eight native checks passed. The gold’s InsertItem script receives the original stack as attachee and the recipient as triggerer. Actions 54/55 now support focus 0 for the scheduled attachee independently of the scheduled triggerer. SCR 1309 uses focus 0 for both, so SCR 1308 runs on the player even after the stack merges. The [installed regressions](../src/content/world/interaction/tests/bank.rs) check rollback and restoration of a single pending call. [Quest outcome and remaining comparisons](QUESTS.md#m148--shrouded-hills-bank-safe)

### SAT_DIVIDE discrepancy

**Upstream reproduction for action 14.** In [Arcanum-CE `fb721982`, `script_execute_action`](https://github.com/alexbatalov/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/script.c#L1585-L1595), `SAT_DIVIDE` reads operands 1 and 2, skips the write when operand 2 is zero and otherwise writes `value1 + value2` to operand 0.

The installed `Arcanum.exe` (SHA-256 `57efb05733949d3b094251811a786fa3bbe9ca9c5382433163c4787adebab077`) dispatches action 14 to `0x4474ce`. It tests the divisor at `0x4474f6`, skips the write on zero and executes `CDQ` / `IDIV ECX` at `0x447500` / `0x447501`. The next instruction pushes the signed quotient from EAX for the setter. RS follows this truncation toward zero and reports signed overflow as a script fault.

To reproduce, inspect local 0 before and after statement 7 of `Arcanum2.dat`’s `scr/01309money_in_safe_ins.scr` when taking the gold during hour 11. The script computes 90,000 seconds and uses local 0 as both dividend and destination with divisor 8. Statement 8 schedules SCR 1308 through [action 54](https://github.com/alexbatalov/arcanum-ce/blob/fb721982c5d539857953d431c5a793d1baa9d09f/src/game/script.c#L1981-L2012), which scales the delay by eight (executable `0x4487a9`).

| Evidence | Local 0 after statement 7 | Delay in game seconds |
|---|---:|---:|
| Installed executable arithmetic, verified in RS | 11,250 | 90,000 |
| CE addition, predicted from source | 90,008 | 720,064 |

The CE result is a calculation from the cited revision. A live vanilla comparison of the precise cutoff remains optional.

## M145 inventory callbacks

M82-R introduced action 24 (`PRINT_LINE`) for callers that collect printed lines. M128 supplied that context to item Examine. The Crash Site amulet’s Examine and InsertItem attachments both point to SCR 1341, so examining it succeeded on M144 while acquiring it faulted. M145 supplies the print context to inventory callbacks, resolves the callback’s companion DLG and publishes its feedback on commit. An enclosing script retains its own pending lines. [Original instance and branch](ORIGINAL_TRANSITIONS.md#crash-site-ogre-bandit)

## M140 Arronax's release

SAT 57 toggles the placed actor's `OF_INVULNERABLE` bit by stable identity. Combat picking, weapon impacts and spell resolution read the effective flags. Old saves inherit the original bit until a script changes it. SAT 120 resolves a heartbeat's NPC attachee independently of any nearby scenery list. SAT 56 on a looped scenery record commits through the same map switch state as inventory callbacks.

SAT 18 with focus 10 can iterate the retained current object after a loop ends or breaks. SAT 34 recognizes a looped scenery object as type 3. This preserves the hostile branch of SCR 1179. Heartbeat quest awards use the PC's normal journal, XP and alignment transaction. For single-object quest operands, condition 6 reads the PC ledger for a PC and global status for an NPC. Action 16 applies a player award only to the focused PC. [Installed release and assassination scripts](ORIGINAL_TRANSITIONS.md#arronaxs-release) · [CE loop state](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L1622) · [CE quest state](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/quest.c#L337)

## M138 Kerghan's encounter resolution

Taking Damage runs before an incoming impact. A transformation discards damage addressed to the retired object. On a lethal impact, Dying runs before the default corpse fall, decay, kill bonus and leader-kill notification. A script that skips default may supply its own death effects. The saved actor state retains that decision.

An explicit skip-default result suppresses the ordinary Dying or turn-based Heartbeat action. A script fault records a diagnostic and allows the normal death lifecycle or AI decision. When a heartbeat creates an item or replaces its actor and then calls a dialogue, a rejected dialogue rolls back the enclosing transaction.

Actions 107 and 108 can read the attached mobile's live vitals. Action 40 replaces an NPC during Taking Damage or Heartbeat and subsequent effects address the replacement. Action 66 realizes an original basic item prototype and attempts insertion through the ordinary inventory transaction. Action 23 accepts a triggerer as speaker. InsertItem can enumerate nearby scenery, toggle its visibility and replace its own attachment. Action 132 requests the ending after the queued movies, and action 131 collects the slides selected by the installed campaign. [Installed scripts and route conditions](ORIGINAL_TRANSITIONS.md#kerghans-shell-and-endings)

The winning Taking Damage 3087, shell Heartbeat 2796, dragon Dying 3061, shell Dying 2863, Device Use 2862, and Falchion InsertItem 1239 and 2910 come from `Arcanum2.dat`. Dragon Heartbeat 2798 comes from `Arcanum5.dat`. It counts heartbeat invocations, checks its own inventory before creating scrolls, and can create an NPC near the local PC. In turn-based combat CE invokes Heartbeat before the NPC’s AI at turn entry and again when its animation goal finishes. [CE turn entry](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/combat.c#L3009) · [CE animation completion](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/anim.c#L3815)

The two finishers each request two blocking fades. Shell Dying requests script eye 74, which resolves to ART 438. Device Use requests script eye **438** directly, which has no entry in the winning `rules/scripteyecandy.mes`. Its conditional fade at row 3 supplies the death cinematic. Rows 4 and 5 request the common movie and campaign ending. Row 6 requests the same floating line as the early-use branch. [CE script-eye dispatch](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L2625)

## M137 Kerghan's confrontation

The original Enter Combat slot (13) on the placed robe form runs SCR 2794 when the PC challenges Kerghan. Action 40 replaces the critter with a newly instantiated basic prototype. In SCR 2719, action 22 disbands the current loop NPC and action 36 directs that NPC to attack the local PC. The script can enqueue multiple attackers in order. A third party’s attack can coexist with a queued dialogue continuation from another speaker. [Source chain, companion conditions and campaign checks](ORIGINAL_TRANSITIONS.md#kerghans-confrontation)

An NPC acquiring a hostile target runs Enter Combat during engagement, including when a player attack opens the fight. The triggerer is the opposing actor. A pending weapon strike or spell against an object destroyed by the script loses that target. The replacement keeps the initiative slot and runs its own attachment upon acquiring a target.

## M136 Kerghan's cinematic

The winning `dlg/01105kerghan.dlg` and `scr/01105kerghan.scr` both come from `Arcanum5.dat`. At DLG 97, replies 98 and 99 (the low-intelligence wording) have destination `-100` and no response effect. The negative destination enters the speaker's Dialog SCR at row 100. On the M135 release, row 101 rejected action 81, discarding the preceding fade and time advance.

| SCR 1105 row | Operation | Authored behavior |
|---|---|---|
| 100 | `SAT_FADE(10800, 0, 6, 2)` | Fade to black, advance three game hours, play movie 6 on its default track and schedule restoration two game seconds after playback. Each fade takes two seconds in 48 steps. |
| 101 | `CALL_SCRIPT_EX(attachee, 9, 103, local PC)` | Call the placed Kerghan's Dialog attachment with Raethrys as triggerer and no extra object. The call uses the object's attachment header. Neither a counter nor a temporary is needed by row 103. |
| 103 | `SAT_DIALOG(117)` | Request line 117 from the same speaker, with voice 26. The parent returns at 102. The active turn stays at 97 until the movie completes or is dismissed. |

The module's loose `movies/movies.mes` binds 6 to `movies/A0021.bik`, also loose. It contains 2,432 frames of 800×400 video at 15 fps and one 44.1 kHz stereo narration track, ID 0. The installed dialogue also contains text at lines 103–115. SCR row 103 selects DLG **117** directly. [CE object dispatch](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/object.c#L3867) · [CE CALL_SCRIPT_EX](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L2880) · [M130 playback semantics](#m130-scripted-fades-and-movies)

In the campaign replay, the attachee and speaker were actor `2:2ebfa03658b6a746af4aff0dec930380` at (93,667), and Raethrys was at (96,667). The installed movie regression exercised natural completion and the Escape handler with this clip. The campaign regression separately checked that a second choice during the fade was rejected, that a second completion had no effect and that the time advance and resumed turn were each applied once.

With Virgil (6409) active, reply 121 enters row 24. The vicinity loop sets temporary 0 when it finds him, assigns his Dialog attachment to SCR 1881 (action 99 at row 26), then calls it at row 5 with the local PC (row 27). His replacement keeps the object's local flags and counters. With flag 2449 clear and Geoffrey absent, SCR 1881 tests the party at rows 24–28 and returns to Kerghan through row 9. That call enters 1105 at row 30 and opens DLG 129. On his next direct greeting, Virgil's row 0 restores his usual Dialog according to flags 2449 and 2444. The eligible responses for parties without these companions can go directly from 117 to 129. [CE attachment replacement](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L2380)

## M135 fortress admission and encounter tile

The two original M135 slots both reached scenery Use 2644 and faulted at action 18, row 1, on the M134 windowed release. Focus 8 snapshots nearby PCs and NPCs around the attachee (up to 100). Scenery Use now supplies that list without a lock or conversation. Condition 20 compares the effective object name and excludes mind-controlled NPCs. Action 81 can call the current loop NPC's Dialog with the local PC or a PC triggerer. A tile initially has a null attachee and an empty actor vicinity. SCR 3071 checks for a stepping PC and binds that PC as attachee before looking for Kerghan (6437). [CE loop and name comparison](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L904)

The winning Dying SCR 2972 in `Arcanum5.dat` adds one to variable 1091, sets flag 2718 at exactly two and removes its own attachment with action 5, row 2. The shadowed `Arcanum2.dat` version omits removal. Neither version checks the killer or scans nearby NPCs. Before M135, the interpreter rejected removal in a Dying invocation and discarded its staged writes. Dying now uses the existing per-owner, per-event detachment and save transaction. The victim owns the attachment and the damage source supplies the triggerer. [CE death dispatch](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/critter.c#L671) · [CE removal](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/script.c#L1535)

Gameplay teleports dispatch the destination tile after restoring the party and the prepared viewport. A save restore places the PC without a tile-entry event. CE performs same-map relocation while the PC's teleport is pending, so a landing tile can run its effects but an immediate second teleport from that tile is refused. Cross-map entry uses CE's post-load teleported-object notification. [Same-map relocation](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/teleport.c#L115) · [Cross-map notification](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/map.c#L1347) · [Tile dispatch](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/object.c#L5250)

On the Intel HD 520 windowed release, SCR 3070 and the landing SCR 3071 ran from the original campaign and again after a process restart. The landing resolved the placed NPC named 6437 and opened Kerghan’s DLG 1105 at line 1. The installed test also checks that a second script tick does not enqueue a second greeting. The reputation-1068 exit SCR 3069 passed both branches in the installed interpreter test. [Campaign route and saved approach](ORIGINAL_TRANSITIONS.md#kerghans-fortress)

The player also reached the original greeting through ordinary gameplay and advanced through several responses. Selecting “Then what? What is it you want?” produced `Dialogue blocked: unresolved script action 81 at statement 101.` M135 covers the landing tile’s call into Dialog. [M136 cinematic and subsequent call](#m136-kerghans-cinematic)

## M134 script EyeCandy and Void travel

The M133 windowed release ran Void tile SCR 2552 when Raethrys walked onto (1038,1191) in both supplied campaigns. Action 120 failed at row 3 because the script EyeCandy handler could target a loop actor or an inventory target, but could not resolve the stepping actor (focus 0). The failed transaction discarded the following action 44. In CE, `SAT_PLAY_SCRIPT_EYE_CANDY` resolves the object operand, then calls `script_fx_play` using the script effect table.

Action 120 now sends the identified stepping PC or NPC, local PC (focus 21), or current loop actor through the existing script EyeCandy request. A PC request survives party transfer and plays on arrival. When a tile relocates an NPC alone, its effect starts on the departure raster before that NPC leaves the loaded sectors. The item-use extra object retains its item effect path. SCRs 2549–2557 use action 34, the PC type check and condition 21 before selecting their destinations. SCR 2558 omits both checks. SCR 3041 uses focus 21 for its one-time sector-entry effect. [Void placements and destinations](ORIGINAL_TRANSITIONS.md#the-void)


## M133 equipment, spell targets and death speech

The five pool tile scripts are the only installed uses of condition 21 with local-PC focus 21. CE checks the equipped object's name. Tile dispatch supplies the PC's equipment independently of the stepping actor's equipment (focus 0). On the M132 release the ordinary walk entered SCR 2226 and faulted at statement 5 even with the original amulet equipped. The fault discarded the tile transaction. [Placed objects and ritual](ORIGINAL_TRANSITIONS.md#pelojians-pool)

The winning controller 3022 uses action 61 for a resistible casterless cast and action 130 to stop the first active instance of that spell affecting the focused object. Action 136 retains its unresistible cast. All three use the spell runtime's original target and bindings. The 2,426-script census includes 13 action-61 loop-object sites in 12 scripts, including Winston Schuyler 1049 and Speak With Dead tile 2768. Another 28 sites use focus 12, which this change does not implement. The other three action-130 users, Pelonious Schuyler 1054, Brehgo 2789 and Fahrkus 2792, target their attachee.

Action 120 resolves a looped actor through the script EyeCandy table. Nine such sites occur in seven installed scripts, including Hellfire Medallion timer 2712. Action 81 on a heartbeat's current NPC can dispatch its Dialog attachment with the local PC as triggerer. The same operands appear at 152 sites in 63 scripts across all contexts. This count includes other paths, such as Nasrudin 1108, with different enclosing events. Action 54's standalone callback can read the original owner's current death state (condition 22), including after reload. The attached Dialog path respects the SCR death-speech flag. Both routes use the common dialogue presentation queue.

## M132 portal loops and scenery heartbeats

The winning Tulla tile scripts are SCR 2210–2225 in `Arcanum5.dat`. In each final script, row 14 runs action 18 with focus 19 (`SFO_EVERY_PORTAL_IN_VICINITY`) after row 2 assigns the stepping PC as attachee. Row 15 compares the loop object's name (condition 20), then row 16 reads its open state (condition 36). Row 17 opens the leaf with action 88 in SCR 2213, 2217 and 2225. SCR 2221 instead switches the portal off with action 56. Both operations preserve the lock bits. Pre-M132, the missing portal list rejected row 14 and discarded the already staged rune ART. [Placements, counter rules and doors](ORIGINAL_TRANSITIONS.md#tulla-pressure-plates)

Tile, ordinary world-object Use and NPC heartbeat invocations can supply nearby portals. A loop snapshots up to 100 effective targets, reads earlier pose changes in the same execution and commits through the map's door state. A switched-off portal disappears from subsequent lists, picking and collision. CE's `portal_toggle` advances the leaf to its final frame before returning. It issues no ordinary Use/Unlock callback or automatic closing goal. Single-frame portals retain their pose. Previously scripted opens could inherit the closing goal from ordinary door use.

The installed census found **21 focus-19 loop sites in 17 SCRs**, **13 loop-object open tests in 11 SCRs**, and **14 loop-object action-88 sites in 12 SCRs**. Other users include the Caladon throne room tile (2974), Bates's captain (1060), Pollock's guards (1462) and the prison warden (2900). M172 adds dialogue entry and reply continuations to the supported contexts. Arbitrary nested target rebinding and other operations still need individual checks. Vicinity uses the existing active-sector and viewport approximation. Ordering at the 100-object cap is not guaranteed to match CE.

The invisible rune controllers use heartbeat 2231. Row 2 checks a computed global flag (condition 43). Rows 3–7 enumerate scenery, match the name computed from attachment counter 0, restore the ART number from counter 3 (action 59) and clear the flag (action 101). NPC heartbeats previously lacked the scenery list and its commit path. This correction also reaches the five placements of 2231 near Pelojian's Pool. The ritual itself is outside M132.

## M131 movement scripts

The Tulla exterior and interior scripts (2341 and 2346) rebind their attachee to the stepping PC, iterate the triggerer's followers (focus 2), and test each loop object's leader with condition 18. A saved follower now supplies that fact during a tile event. Action 104 targets the PC, original NPCs and named scenery in the loop. It plays through the same spell EyeCandy and audio system as dialogue. A missing speaker previously faulted at statement 11 outside, or statement 4 inside. A solo PC also needed the new tile effect targets.

Action 54 retains the rebound PC as callback owner. Action 44 then goes through the normal party travel transaction. The tile path also supports an immediate teleport of the stepping NPC, as in Albert's guarded branch of 2341. Ordinary drops, click targets and camera visibility do not dispatch these crossings. Other installed users of action 104 on a loop object include SCR 2296 (Kendrick Wales tile, EyeCandy 42) and SCR 1864 (first Kerghan interaction, EyeCandy 236). Those sites are static coverage only. [Placed objects and script sequence](ORIGINAL_TRANSITIONS.md#tulla-admission)

The city student's SCR 2727 exposed another operand case at statement 2. Condition 10 passes the PC first and the NPC second here. CE's `reaction_met_before` returns true for identical objects, otherwise it requires the NPC first and the PC second. The reversed check therefore takes the false branch even on a later visit. The student then uses the character's aptitude or alignment to select a floating greeting. This is the only installed site with this reversed pair.

## M130 scripted fades and movies

The census found 21 action-103 sites in 13 scripts. The interpreter now reads four numeric operands in CE order. A blocking fade to black takes two seconds in 48 steps. Positive operand 0 advances the game clock in seconds. With a positive movie ID in operand 2, the player resolves `movies/movies.mes` through the VFS and uses operand 1 to select a Bink soundtrack. Zero selects the default track. With no movie, positive operand 1 plays a sound effect. Zero delay fades the scene back in immediately over two seconds. A positive operand 3 schedules restoration in **game seconds** and lets the script and world timers proceed under black. [CE script dispatch](https://github.com/alexbatalov/arcanum-ce/blob/main/src/game/script.c#L2444-L2507) · [CE movie binding](https://github.com/alexbatalov/arcanum-ce/blob/main/src/game/gmovie.c)

| Installed SCR | Action-103 operands | Consequence |
|---|---|---|
| 1109, Nasrudin | `0, 0, 4, 0` | Movie 4 with its default narration, then SCR 1108 requests DLG 90 for the same speaker. |
| 1093, K’an Hua | `0, 1, 4, 0` | The same movie with soundtrack ID 1. |
| 1098, Lillian Misk, statement 12 | `3000, 0, 0, 5` | Advances time by 50 minutes. The following SCR timer uses the advanced clock. |
| 2015, bordello fade | `300, 21010, 0, 60` | Advances five minutes, plays SFX 21010 and schedules restoration after another game minute. |

The interpreter validates subsequent instructions in the same gameplay transaction. During a dialogue movie, the current turn stays active. The viewer publishes the prepared continuation and its effects once after the blocking presentation, including on Escape. Non-dialogue scripts issue ordered presentation requests as part of their existing transaction. A later unsupported instruction can still reject that transaction. Action 132 requests the ending after the queued movies finish. Action 102 retains its separate teleport handler. Delayed fades currently retain one outstanding restoration deadline. Negative delays and overlapping delayed fades have no installed acceptance case.

The installed `installed_fade_time_sound_and_track_operands` regression executes the K’an Hua, Lillian Misk and bordello cases above. The windowed-build regressions decoded all eight installed movies to the end and confirmed that the two narration tracks of movie 4 produce different PCM. In the headless Classic dialogue replay, both natural completion and the Escape handler returned to Nasrudin at line 90 and reached area 52. The 800×400 image occupied a centered 1280×640 or 1920×960 rectangle at the two target resolutions. The campaign regression separately verified the one-time reward and a fresh-process reload.

**M130 native acceptance passed.** The player experienced the original movie, continued Nasrudin’s conversation, took on the Bogaroth assignment, defeated the creature and travelled to Tulla’s exterior entrance. The player’s report covers that campaign route. The separate evidence for Escape handling, timing, framing and audio decoding comes from automated checks. [Campaign evidence and Tulla entrance report](KNOWN_ISSUES.md#findings-after-the-temple)

## M105 results

| Operation | Installed exposure | Change |
|---|---|---|
| Action 18, vicinity focus 8 | 373 sites in 220 files out of 528 loop sites | Dialogue supplies the speaker's nearby original actors and PC. The loop retains their identities and the list selected by the executed arm. Conditions 18 and 20 can test the current actor's PC leader and name. |
| Condition 16, mirror image | Both sites use the triggerer, in Praetor 1000 and Gilbert Bates 1047 | Reads the focused PC's live spell flags and tests CE's `OSF_MIRRORED`. |
| Action 32, get armor | All 6 sites read the triggerer, including Praetor, Gilbert Bates, the Tarant streaker tile and three railway attendants | Reads the clothing selector from current PC ART and writes the script's numeric destination. The interpreter requires an invocation that supplies the PC's appearance. |
| Action 31, adjust reaction | 19 sites in 13 files. 16 sites address attachee/triggerer, one addresses attachee/player and two address a looped NPC. | Dialogue resolves the NPC and PC, reads signed operand 2 and commits through the same personal-reaction transaction as DLG. Looped recipients and penalties requiring follower AI reevaluation still fault. |

The headless castle test talks to the placed Praetor. Mirror image produces floating line 165 and a five-point personal reaction loss. Reloading the world and removing the spell allows the first-meeting dialogue selected by the saved reaction (line 244 in the fixture). A separate SCR regression checks line 350 with the named follower present. Gilbert Bates rejects an unclothed PC with floating line 1051 and selects line 1 for a clothed PC with quest 1040 completed. This verifies those entry branches. Praetor's later callbacks still include actions 30 and 81 with unresolved operands, and Bates has additional group-equipment gates.

The vicinity implementation uses the active original NPC list and the existing viewport test. Summons, other focus lists such as the triggerer's group, and exact CE ordering for crowded sectors remain partial. A portable regression queues delayed calls from an else-arm loop and checks owner identity and order after serialization. Native acceptance remains with the player.

## Dependencies in campaign order

- **Cumbria dialogue.** Praetor 1000 starts a vicinity loop (action 18, focus 8) at statement 1. It checks name 6408 and that actor's leader before choosing the special follower greeting. The ordinary entry checks the PC's spell flags including mirror image (condition 16), current ART armor (action 32), intelligence, quest 1002, reaction and meeting history. Refusals can adjust reaction (31) and float a line. All these branches run before the first player response.
- **Bates Mansion.** Captain 1060 uses daytime, quest 1039, flags, story state and equipment for entry. Later group loops (focus 13) test visibility and worn equipment (conditions 28 and 21). House guard 1160 tests the group's worn item at entry and can simply float speech. Gate Unlock 1151 needs attachment removal in Unlock context or an open-state predicate, toggle and delayed call (5, condition 36, 88, 54). The original DLG-008 entrance report did not identify the guard. See the [later interior and gate diagnostics](#tarant-script-diagnostics).
- **Arronax and the late campaign.** With global flag 2085 set, Arronax 1116 counts the triggerer's followers starting at statement 3. This uses action 18 with focus 2. That focus occurs at 14 sites in 12 scripts. Group focus 13 occurs at 31 sites in 22 scripts. Both need an ordered membership list distinct from actors visible near the speaker.
- **Locks and movement.** Container Use 1346 reads combination flag 2126, then unlocks the same safe (53, 15 sites in 15 scripts), sets flag 2106 and permits ordinary loot. Teller 1279 requests a run near a tile (74, 36 sites in 33 scripts) after the DLG reward. Lock mutation needs a writable container/portal transaction. Run-to needs a movement goal with CE's three-tile tolerance and running gait. Neither can be represented by skipping the action.
- **Equipment and spells.** Add/remove effect (77/78, 254/253 sites) and affinity/power queries (80/91, 52/420) dominate many equipment scripts. Paired wield/carry decoders handle specific authored shapes. Arbitrary lifetimes, object bindings, stacking and reversal require general effect ownership. Identification (condition 47, 69 scripts), spell predicates and mastery need the focused item or caster's live state.
- **World and AI.** Teleport (44, 344 files), attachment dispatch (81, 233), switching objects (56, 208), timer calls (54, 186) and changing attachments (99, 116) already execute in limited contexts. NPC versus scenery versus item identity, destination map, triggerer and attachment point determine coverage. Object creation (52/66), destruction (68/126), actor movement and perception require world transactions or navigation. Combat spell casting and game-over/slide playback are separate milestones.

## Interpreting the inventory

`Handler` means the main interpreter dispatches the operation for its normal operand domain. `Partial` denotes restricted object focus, event, effect sink, or behavior. `Gap` means no general dispatch arm on master. Specialized teleport, trap, equipment and slide readers can consume specific shapes independently. All numeric handlers share a limitation: CE's per-PC variable/flag operand types 5/6 are unavailable. A handler classification does not certify every script or CE edge case.

Known semantic differences include single-actor tests where CE aggregates every/any focus and action 69 storing a walk destination without CE's near-tile goal semantics. The baseline also derived the list type from the true arm even when the else arm started the loop. M105 corrects that lookup. The tables retain the M105 baseline. [M148 resolved action 14](#sat_divide-discrepancy) using the installed executable. CE action 30 reads operand type 2 with operand value 1, while Praetor supplies the desired literal or temporary in value 2. Verify that discrepancy against original execution before enabling the general opcode.

<details>
<summary>142 actions (SAT)</summary>

| ID | CE name | Rust on master | Sites | Files |
|---:|---|---|---:|---:|
| 0 | DO_NOTHING | Handler | 23874 | 2388 |
| 1 | RETURN_AND_SKIP_DEFAULT | Handler | 3510 | 1177 |
| 2 | RETURN_AND_RUN_DEFAULT | Handler | 2115 | 1414 |
| 3 | GOTO | Handler | 5655 | 1295 |
| 4 | DIALOG | Partial | 1739 | 501 |
| 5 | REMOVE_THIS_SCRIPT | Partial | 291 | 262 |
| 6 | CHANGE_THIS_SCRIPT_TO_SCRIPT | Partial | 164 | 117 |
| 7 | CALL_SCRIPT | Partial | 175 | 135 |
| 8 | SET_LOCAL_FLAG | Handler | 109 | 60 |
| 9 | CLEAR_LOCAL_FLAG | Handler | 31 | 24 |
| 10 | ASSIGN_NUM | Handler | 2343 | 677 |
| 11 | ADD | Handler | 388 | 184 |
| 12 | SUBTRACT | Handler | 787 | 149 |
| 13 | MULTIPLY | Handler | 68 | 34 |
| 14 | DIVIDE | Gap | 25 | 16 |
| 15 | ASSIGN_OBJ | Partial | 90 | 86 |
| 16 | SET_PC_QUEST_STATE | Partial | 210 | 173 |
| 17 | SET_QUEST_GLOBAL_STATE | Handler | 7 | 7 |
| 18 | LOOP_FOR | Partial | 528 | 335 |
| 19 | LOOP_END | Partial | 534 | 335 |
| 20 | LOOP_BREAK | Partial | 35 | 23 |
| 21 | CRITTER_FOLLOW | Partial | 23 | 22 |
| 22 | CRITTER_DISBAND | Partial | 54 | 37 |
| 23 | FLOAT_LINE | Partial | 623 | 310 |
| 24 | PRINT_LINE | Partial | 189 | 138 |
| 25 | ADD_BLESSING | Gap | 26 | 17 |
| 26 | REMOVE_BLESSING | Gap | 30 | 4 |
| 27 | ADD_CURSE | Gap | 11 | 11 |
| 28 | REMOVE_CURSE | Gap | 9 | 9 |
| 29 | GET_REACTION | Partial | 46 | 41 |
| 30 | SET_REACTION | Gap | 13 | 11 |
| 31 | ADJUST_REACTION | Gap | 19 | 13 |
| 32 | GET_ARMOR | Gap | 6 | 6 |
| 33 | GET_STAT | Partial | 118 | 92 |
| 34 | GET_OBJECT_TYPE | Partial | 171 | 156 |
| 35 | ADJUST_GOLD | Partial | 2 | 2 |
| 36 | ATTACK | Partial | 113 | 81 |
| 37 | RANDOM | Handler | 300 | 137 |
| 38 | GET_SOCIAL_CLASS | Gap | 1 | 1 |
| 39 | GET_ORIGIN | Gap | 2 | 2 |
| 40 | TRANSFORM_ATTACHEE_INTO_BASIC_PROTOTYPE | Partial (NPC combat and heartbeat attachments) | 27 | 27 |
| 41 | TRANSFER_ITEM | Partial | 11 | 5 |
| 42 | GET_STORY_STATE | Handler | 39 | 37 |
| 43 | SET_STORY_STATE | Handler | 19 | 19 |
| 44 | TELEPORT | Partial | 429 | 344 |
| 45 | SET_DAY_STANDPOINT | Partial | 97 | 74 |
| 46 | SET_NIGHT_STANDPOINT | Partial | 87 | 63 |
| 47 | GET_SKILL | Partial | 33 | 17 |
| 48 | CAST_SPELL | Gap | 0 | 0 |
| 49 | MARK_MAP_LOCATION | Partial | 22 | 21 |
| 50 | SET_RUMOR | Partial | 23 | 23 |
| 51 | QUELL_RUMOR | Partial | 2 | 2 |
| 52 | CREATE_OBJECT | Partial (heartbeat NPC creation near the PC) | 33 | 14 |
| 53 | SET_LOCK_STATE | Gap | 15 | 15 |
| 54 | CALL_SCRIPT_IN | Partial | 307 | 186 |
| 55 | CALL_SCRIPT_AT | Partial | 1 | 1 |
| 56 | TOGGLE_STATE | Partial | 231 | 208 |
| 57 | TOGGLE_INVULNERABILITY | Partial (identified actors, M140) | 4 | 4 |
| 58 | KILL | Partial | 35 | 34 |
| 59 | CHANGE_ART_NUM | Partial | 87 | 74 |
| 60 | DAMAGE | Partial | 77 | 56 |
| 61 | CAST_SPELL_ON | Partial | 81 | 63 |
| 62 | ACTION_PERFORM_ANIMATION | Gap | 7 | 5 |
| 63 | GIVE_QUEST_XP | Partial | 1 | 1 |
| 64 | WRITTEN_UI_START_BOOK | Partial | 10 | 10 |
| 65 | WRITTEN_UI_START_IMAGE | Partial | 3 | 3 |
| 66 | CREATE_ITEM | Partial (item prototypes and inventory recipients) | 61 | 30 |
| 67 | ACTION_WAIT_FOR_LEADER | Partial | 0 | 0 |
| 68 | DESTROY | Partial | 69 | 66 |
| 69 | ACTION_WALK_TO | Partial | 33 | 19 |
| 70 | GET_WEAPON_TYPE | Partial | 3 | 3 |
| 71 | DISTANCE_BETWEEN | Partial | 44 | 43 |
| 72 | ADD_REPUTATION | Partial | 54 | 36 |
| 73 | REMOVE_REPUTATION | Partial | 6 | 6 |
| 74 | ACTION_RUN_TO | Gap | 36 | 33 |
| 75 | HEAL_HP | Partial | 5 | 5 |
| 76 | HEAL_FATIGUE | Partial | 7 | 7 |
| 77 | ADD_EFFECT | Gap | 254 | 121 |
| 78 | REMOVE_EFFECT | Gap | 253 | 122 |
| 79 | ACTION_USE_ITEM | Gap | 2 | 2 |
| 80 | GET_MAGICTECH_ADJUSTMENT | Gap | 52 | 50 |
| 81 | CALL_SCRIPT_EX | Partial | 352 | 233 |
| 82 | PLAY_SOUND | Partial | 146 | 131 |
| 83 | PLAY_SOUND_ON | Gap | 2 | 2 |
| 84 | GET_AREA | Partial | 19 | 19 |
| 85 | QUEUE_NEWSPAPER | Gap | 12 | 9 |
| 86 | FLOAT_NEWSPAPER_HEADLINE | Gap | 1 | 1 |
| 87 | PLAY_SOUND_SCHEME | Gap | 3 | 2 |
| 88 | TOGGLE_OPEN_CLOSED | Gap at M105. Attached portal and M132 loop-object portal supported | 20 | 17 |
| 89 | GET_FACTION | Gap | 2 | 2 |
| 90 | GET_SCROLL_DISTANCE | Gap | 7 | 7 |
| 91 | GET_MAGICTECH_ADJUSTMENT_EX | Partial | 420 | 163 |
| 92 | RENAME | Gap | 1 | 1 |
| 93 | ACTION_BECOME_PRONE | Gap | 6 | 6 |
| 94 | SET_WRITTEN_START | Partial | 3 | 2 |
| 95 | GET_LOCATION | Gap | 2 | 2 |
| 96 | GET_DAY_SINCE_STARTUP | Handler | 2 | 1 |
| 97 | GET_CURRENT_HOUR | Handler | 11 | 11 |
| 98 | GET_CURRENT_MINUTE | Handler | 1 | 1 |
| 99 | CHANGE_SCRIPT | Partial | 149 | 116 |
| 100 | SET_GLOBAL_FLAG | Handler | 3 | 3 |
| 101 | CLEAR_GLOBAL_FLAG | Handler | 4 | 2 |
| 102 | FADE_AND_TELEPORT | Gap | 29 | 14 |
| 103 | FADE | Gap at M105, implemented in M130 (see above) | 21 | 13 |
| 104 | PLAY_SPELL_EYE_CANDY | Partial | 22 | 13 |
| 105 | GET_HOURS_SINCE_STARTUP | Handler | 15 | 9 |
| 106 | TOGGLE_SECTOR_BLOCKED | Handler | 34 | 10 |
| 107 | GET_HIT_POINTS | Partial | 6 | 6 |
| 108 | GET_FATIGUE_POINTS | Partial | 19 | 18 |
| 109 | ACTION_STOP_ATTACKING | Gap | 7 | 6 |
| 110 | TOGGLE_MONSTER_GENERATOR | Gap | 6 | 6 |
| 111 | GET_ARMOR_COVERAGE | Gap | 1 | 1 |
| 112 | GIVE_SPELL_MASTERY_IN_COLLEGE | Gap | 33 | 3 |
| 113 | UNFOG_TOWNMAP | Gap | 13 | 2 |
| 114 | START_WRITTEN_UI | Partial | 13 | 13 |
| 115 | ACTION_TRY_TO_STEAL_100_COINS | Gap | 1 | 1 |
| 116 | STOP_SPELL_EYE_CANDY | Gap | 0 | 0 |
| 117 | GRANT_ONE_FATE_POINT | Partial | 12 | 11 |
| 118 | CAST_FREE_SPELL | Gap | 4 | 4 |
| 119 | SET_PC_QUEST_UNBOTCHED | Gap | 2 | 2 |
| 120 | PLAY_SCRIPT_EYE_CANDY | Partial | 132 | 98 |
| 121 | ACTION_CAST_UNRESISTABLE_SPELL | Gap | 0 | 0 |
| 122 | ACTION_CAST_FREE_UNRESISTABLE_SPELL | Gap | 1 | 1 |
| 123 | TOUCH_ART | Gap | 8 | 6 |
| 124 | STOP_SCRIPT_EYE_CANDY | Gap | 0 | 0 |
| 125 | REMOVE_SCRIPT_CALL | Partial | 5 | 4 |
| 126 | DESTROY_ITEM_NAMED | Gap | 32 | 18 |
| 127 | TOGGLE_ITEM_INVENTORY_DISPLAY | Partial | 41 | 17 |
| 128 | HEAL_POISON | Partial | 1 | 1 |
| 129 | START_SCHEMATIC_UI | Gap | 0 | 0 |
| 130 | STOP_SPELL | Gap | 4 | 4 |
| 131 | QUEUE_SLIDE | Partial | 58 | 13 |
| 132 | END_GAME_AND_PLAY_SLIDES | Handler | 7 | 5 |
| 133 | SET_ROTATION | Gap | 2 | 1 |
| 134 | SET_FACTION | Partial (enumerated NPCs) | 4 | 4 |
| 135 | DRAIN_CHARGES | Gap | 1 | 1 |
| 136 | CAST_UNRESISTABLE_SPELL | Gap | 7 | 6 |
| 137 | ADJUST_STAT | Partial | 33 | 7 |
| 138 | APPLY_UNRESISTABLE_DAMAGE | Gap | 14 | 9 |
| 139 | SET_AUTOLEVEL_SCHEME | Gap | 2 | 2 |
| 140 | SET_DAY_STANDPOINT_EX | Gap | 1 | 1 |
| 141 | SET_NIGHT_STANDPOINT_EX | Gap | 1 | 1 |

</details>

<details>
<summary>53 conditions (SCT)</summary>

| ID | CE name | Rust on master | Sites | Files |
|---:|---|---|---:|---:|
| 0 | TRUE | Handler | 18666 | 2387 |
| 1 | DAYTIME | Handler | 22 | 21 |
| 2 | HAS_GOLD | Partial | 1 | 1 |
| 3 | LOCAL_FLAG | Handler | 506 | 245 |
| 4 | EQ | Handler | 2440 | 915 |
| 5 | LE | Handler | 583 | 325 |
| 6 | PC_QUEST_STATE | Partial | 322 | 186 |
| 7 | GLOBAL_QUEST_STATE | Handler | 16 | 10 |
| 8 | OBJ_HAS_BLESS | Gap | 32 | 13 |
| 9 | OBJ_HAS_CURSE | Gap | 9 | 9 |
| 10 | OBJ_MET_PC_BEFORE | Partial | 27 | 24 |
| 11 | OBJ_HAS_BAD_ASSOCIATES | Partial | 22 | 22 |
| 12 | OBJ_IS_POLYMORPHED | Partial | 23 | 23 |
| 13 | OBJ_IS_SHRUNK | Partial | 26 | 25 |
| 14 | OBJ_HAS_BODY_SPELL | Partial | 23 | 23 |
| 15 | OBJ_IS_INVISIBLE | Partial | 48 | 41 |
| 16 | OBJ_HAS_MIRROR_IMAGE | Gap | 2 | 2 |
| 17 | OBJ_HAS_ITEM_NAMED | Partial | 91 | 39 |
| 18 | OBJ_FOLLOWING_PC | Partial | 131 | 130 |
| 19 | OBJ_IS_MONSTER_OF_TYPE | Gap | 1 | 1 |
| 20 | OBJ_IS_NAMED | Partial | 678 | 365 |
| 21 | OBJ_IS_WIELDING_ITEM | Partial | 101 | 41 |
| 22 | OBJ_IS_DEAD | Partial | 92 | 79 |
| 23 | OBJ_HAS_MAX_FOLLOWERS | Partial | 3 | 3 |
| 24 | OBJ_CAN_OPEN_CONTAINER | Gap | 0 | 0 |
| 25 | OBJ_HAS_SURRENDERED | Gap | 3 | 3 |
| 26 | OBJ_IS_IN_DIALOG | Gap | 21 | 16 |
| 27 | OBJ_IS_SWITCHED_OFF | Partial | 138 | 121 |
| 28 | OBJ_CAN_SEE_OBJ | Gap | 17 | 16 |
| 29 | OBJ_CAN_HEAR_OBJ | Gap | 5 | 5 |
| 30 | OBJ_IS_INVULNERABLE | Gap | 1 | 1 |
| 31 | OBJ_IS_IN_COMBAT | Partial | 15 | 14 |
| 32 | OBJ_IS_AT_LOCATION | Gap | 0 | 0 |
| 33 | OBJ_HAS_REPUTATION | Partial | 36 | 30 |
| 34 | OBJ_WITHIN_RANGE | Partial | 9 | 9 |
| 35 | OBJ_IS_INFLUENCED_BY_SPELL | Gap | 9 | 6 |
| 36 | OBJ_IS_OPEN | Gap | 17 | 14 |
| 37 | OBJ_IS_ANIMAL | Gap | 9 | 9 |
| 38 | OBJ_IS_UNDEAD | Gap | 8 | 8 |
| 39 | OBJ_JILTED | Partial | 22 | 22 |
| 40 | RUMOR_KNOWN | Partial | 9 | 9 |
| 41 | RUMOR_QUELLED | Handler | 3 | 3 |
| 42 | OBJ_IS_BUSTED | Gap | 0 | 0 |
| 43 | GLOBAL_FLAG | Handler | 18 | 14 |
| 44 | CAN_OPEN_PORTAL | Gap | 1 | 1 |
| 45 | SECTOR_IS_BLOCKED | Handler | 12 | 9 |
| 46 | MONSTERGEN_DISABLED | Gap | 5 | 5 |
| 47 | IDENTIFIED | Gap | 72 | 69 |
| 48 | KNOWS_SPELL | Gap | 32 | 16 |
| 49 | MASTERED_SPELL_COLLEGE | Gap | 16 | 16 |
| 50 | ITEMS_ARE_BEING_REWIELDED | Gap | 29 | 29 |
| 51 | PROWLING | Gap | 3 | 3 |
| 52 | WAITING_FOR_LEADER | Partial | 1 | 1 |

</details>
