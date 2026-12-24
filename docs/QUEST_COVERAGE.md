# Campaign quest coverage · M159 census through M175 Black Root

M159 established the inventory. [M160 Crash Site](#m160-crash-site-branch-matrix), [M161 Shrouded Hills](#m161-native-findings), [M162 Gladys](#m162-gladys-and-the-family-ring) and [M163 Praetor](#m163-praetors-taxes) passed native acceptance. See the [regional order](#regional-testing-order) and [trainer inventory](TRAINER_COVERAGE.md) for scope. The [counts](#coverage-totals) measure records. [Blockers](#blockers-and-first-milestone) · [Slot key](#checkpoint-key) · [Excluded records](#excluded-and-uncertain-records)

[Main routes](#1-main-campaign-and-alternative-progression) · [Regional jobs](#2-regional-side-quests-and-companions) · [Bessie's mine](#quest-031-mine-audit) · [Companions](#companion-jobs-recruitment-and-personal-events) · [Mastery](#3-skill-and-magickal-college-mastery) · [Ancient Gods](#4-ancient-gods-blessings-curses-and-altars)

## Tarant and Cumbria native routes

**22 December 2026 and follow-up checks.** The maintainer played these
routes after [M169](#m169-branch-matrix). The [saved states](SAVEGAMES.md#tarant-and-cumbria-playtest)
provide checkpoints for comparison. Later automated checks are identified separately.

* **U30 · P. Schuyler & Sons.** Both resolutions were playable. On the
  negotiated route the necromancers lived and their father's conjured
  spirit supplied the Bates information. D1054.50 is the saved origin of
  1011 Completed and 1012 Accepted in the factory pair. Keep other access
  methods, the seated corpse, undead emergence, Magnus's recruitment
  and his later intervention independent.
* **1040 · Factory defense.** The guards allowed authorized entry
  (QUEST-007 did not recur). The midnight saboteurs never appeared,
  even after waiting until 00:30. The maintainer subsequently confirmed
  the [M172 raid](KNOWN_ISSUES.md#bates-factory). The captain's report
  and gate are covered by the [installed tests](../src/content/world/interaction/tests/bates.rs).
* **M01 and U10 · Bates Mansion.** After the entrance deaths, interior
  guards were neutral at first, failed dialogue at S1160 and attacked
  on approach. After Bates died, the player destroyed the unusable
  entrance door to leave. The Human Noble appeared at close range.
  Paying 100,000 gold awarded **Owner of the Bates Mansion**. The
  [M172 replay](KNOWN_ISSUES.md#bates-mansion-sale) now covers activation
  at 30 tiles, refusal, key ownership and return through both gate states
  after reload. [Estate evidence](SAVEGAMES.md#factory-and-mansion-checkpoints)
* **1164 · Lianna Pel Dar and Maximillian.** The maintainer confirmed
  every stage through reporting back to Lianna in Dernholm. The
  [checkpoints](SAVEGAMES.md#lianna-and-schuyler-checkpoints) precede the
  first conversation and the hand-in. `liana2` has f2750 set and 1164
  Accepted at D1349.201. Completion is confirmed in play. The opposite
  encounter order (1072) and ending slides remain separate comparisons.
* **1070 · Norian's moonshine.** The maintainer confirmed delivery to
  Maximillian and the return to Norian in native play. The earlier M144
  full-pack check covers receiving the jug.

## What the evidence means

Steven W. Carter's local walkthrough of 18 June 2004 supplies discovery leads, especially §§03, 04, 06–08 and 10.01–32. Section numbers below refer to that copy. It describes 1.0.7.4, mostly good play. An approach from the guide is a test case, not an RS result. Names below are short descriptions of objectives. Installed IDs take precedence over names and spelling.

* **Resource survey.** The configured UAP tree under the release CLI's default CE mount order has 713 DLG paths, 2,426 SCR paths and 12,732 standalone MOBs. Surveyed dialogue conditions and effects separately, both arms of the 132-byte SCR statements, and common instance fields including location, name, flags and script array with prototype inheritance (844 referenced prototypes). Numeric prefixes alone can collide (1853, 2899). Match the SCR stem when resolving dialogue. These are counts of files, including test material. They do not measure encounters.
* **Precedence.** `modules/Arcanum.PATCH1` wins normal `mes/gamequestlog.mes`, `gamebless`, `gamecurse` and `rules/gamerep.mes`. Normal journal text differs from the base at 1000, 1056, 1075, 1092, 1097, 1157, 1161 and 1162. Module DAT supplies `gamequestlogdumb`, `rules/gamequest.mes`, `rules/maplist.mes` and the reputation log. Arcanum3 supplies `rules/xp_quest.mes`. PATCH6's descriptions matter for the amulet. XRiddlers replaces D/S1034–36, XBetaIODPortal affects Teach, XRaces includes guard/foreman changes, XVirgilDebug alters Virgil entry scripts. Do not count debug 60000, test trainers or alternate modules. Recheck with `target/release/arcanum-rs mounts GAME`, `resolve GAME PATH`, `mes inspect GAME PATH` and `mes get GAME PATH ID` after any install change.
* **CE basis.** See `game/quest.c` (quest_parse, quest_state_set and quest_state_set_internal), `dialog.c` (conditions, actions, dialog_ask_money_for_rumor), `script.c` (condition dispatch and script_execute_action), `rumor.c`, `reputation.c`, `bless.c` and `fate.c`. RS counterparts include [quests](QUESTS.md), [dialogue](DIALOGUE.md), [SCR](SCR_COVERAGE.md), [object layout](../src/sector/objects/instances.rs) and [transitions](ORIGINAL_TRANSITIONS.md). Search `dlg/0NNNN*.dlg` and `scr/0NNNN*.scr`, including Arcanum2 scripts with later dialogue overrides. DLG `qu` is exact in tests and a write in effects, `qa/qb` inclusive bounds. SCR conditions 6/7 read PC/global, actions 16/17 write them. Follow targets and temporary assignments, e.g. S1913 loads 1140 into temp 0. A condition, an ending slide check or a matching number in another namespace is insufficient.
* **Reachability.** A real offer or event write plus a placed speaker, bound handler or demonstrated chain qualifies for the working inventory. Placement does not prove that a spawn, dialogue line or ending can be reached. This is a static candidate census with saved and historical execution evidence, not exhaustive control-flow or sector reachability proof. Unresolved entries stay visible outside the totals. Presence of an unhandled opcode does not by itself establish a player blocker.

### Reading a record

Each row's heading supplies the origin unless the row names a different one. Follow numbers to the other region **without adding another record**. A number is the original journal ID. Letter keys are local audit references, never game IDs. For those keys the default is **no journal transition**, even when rumors, story, party, items or reputations change.

* **Resources and systems.** D = dialogue and corresponding entry SCR where present, S = additional script, dot = line or zero-based statement. Lists inherit the prefix. All formal rows require quest state, time stamps, rewards and persistence. The verbs specify additional dependencies, e.g. hand-in requires item identity, inventory space and removal, escort requires follower AI and sector travel, death requires combat and Dying callbacks. Test refusal, missing evidence, death before turn-in, repeat, area change and reload wherever relevant. If the requirement fails, expect no payout or progression unless a different path is specified.
* **Journal.** Each compact set lists observed **authored writes**, not a required sequence. 1 Mentioned, 2 Accepted, 3 Achieved (shown as Accepted), 4 Completed, 5 Other Completed, 6 Botched, g global only, u explicit unbotch. PC starts 0, global starts 2. Earlier states may be skipped. Normal writes cannot reverse or repeat a terminal result. Global closure can force 5 or 6. Botching an unknown quest need not produce a visible entry. A trailing death script usually accounts for 6, subject to its own conditions. Absence of 6 means a dead giver or lost object can strand the entry. INT ≤4 selects the alternate journal, with normal fallback for 1164. Dialogue access depends separately on the signed intelligence field.
* **Award.** `XP/adjustment` gives the level lookup and **raw** alignment adjustment on ordinary completion, before separate effects. It is not a promise that state 4 is reachable. Coins are marked g, R is a reputation ID, F one Fate Point, B/C a blessing/curse ID, f a global flag, v a global variable. Named extras apply only to the indicated branch. No extra listed means none established here. Includes explicit awards and selected handoffs, excludes incidental loot, combat XP and generic reactions. Keep quest, reputation, rumor, item name and serialized prototype IDs separate.
* **State and gaps.** U **Untested**, P **Partially verified**, A **Automated verified**, N **Native verified**, B **Blocked**, FUL **All intended branches verified**. A/N require evidence for the stated encounter as a whole within its defined scope. A single successful route in a larger quest stays P. B takes precedence for a confirmed obstructed objective. FUL requires all intended routes including failure and persistence. Lowercase **n** marks player evidence, **a** an installed regression or headless replay, **rpc** a semantic replay, **s** a stored state only. The latter establishes a transition or checkpoint, never who played it or acceptance. A prepared state alone earns no credit. M numbers and issue IDs refer to [the tracker](KNOWN_ISSUES.md), [save notes](SAVEGAMES.md) and [triage](BACKLOG_TRIAGE.md). Qnn abbreviates QUEST-0nn. Slot keys below link the [checkpoint index](#checkpoint-key). For U, all branches are outstanding. For P/B, every branch beyond the named evidence remains open. Missing slot/issue/evidence means none matched in the reviewed material, not proof none exists.

## 1. Main campaign and alternative progression

Keep the ring, Bates access, route-specific leads and final allegiances distinct. Optional work with its own local purpose stays in §2 even when it opens a shortcut. [Pillar and passage](../src/content/world/interaction/tests/pillar.rs) · [Wheel](../src/content/world/interaction/tests/wheel.rs) · [Qintarra](../src/content/world/interaction/tests/qintarra.rs) · [Void](../src/content/world/interaction/tests/void)

| ID and origin | Resources | Activation, alternatives and consequences | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| 1010 Crash Site · identify ring | D1324,1099,1054 S1120 | Virgil or Radcliffe lead, show ring to Pelonious or take the purchase order. Opens Bates. | 24 · 1000/0 | P a M160 opening, ring examination and retention. s CS, BT. Later investigation and spoken solution open. |
| 1011 Shrouded Hills · ring maker | D1040,1054 S1241,1120 | Ristezze bargain 1037 or receipt, then Schuylers or records. Both investigations can close together. | 24 · 1000/0 | P s RI, BT. Check receipt-only route. |
| 1012 Tarant · question Bates | D1054,1047 S1120,1038 | Commission identifies Bates. Interview him or obtain his journal. Split 1013/14. | 24 · 1200/0 | P s BT, BM. Compare living audience and dead owner. |
| 1039 Tarant · Appleby's evidence | D1056,1060,1305 S1056,1255,1690 | Accept theft before siding with Bates, infiltrate, surrender journal 5202. Check sponsor hostility and death. | 1246 · 800/−100, 25/50/500/700g, R1011 F | U BT is adjacent only. Retain journal vs sell. |
| 1040 Tarant · protect prototype | D1060,1056 S1169,1186,1253,1988–89,1692 | Captain's timed factory defense, kill saboteurs and report for admission. Taking sides can botch 1041 or this job. | 1246 · 800/+100 | P n factory entry and raid, a [defense and report](KNOWN_ISSUES.md#bates-factory), one payout and [gate access](KNOWN_ISSUES.md#lock-001--remaining-access-dependencies). |
| 1041 Tarant · sabotage prototype | D1056,1060 S1194,2021,1255,1690 | Destroy controller/engine for Appleby access. Captain's offer can preclude job. | 1246 · 800/−50 | P s BT and D1060.48 botch only. Need actual sabotage and entry. |
| M01 Tarant · mansion bypass | D1060,1160 S1151,1157,1261–62,1266–67,2302,2833 | Distinguish day, clothing and group checks from tunnel infiltration. Traverse tunnel toward mansion for F. | access, trespass or combat | P n BT, DLG-008 entrance, [admitted visitor greeting](KNOWN_ISSUES.md#bates-mansion-guards). a intact gate, disguises and intrusion response. Test tunnel F once. |
| 1013 Tarant · report on Black Mountain | D1047,1065,1168 S1037–38 | Living Bates sends PC to mines. Read Pillar, return for Isle lead. Bates death can abort, F on death script. | 1246 · 2500/0 | P s IS botch, a M122 Pillar. Need living report and expenses. |
| 1014 Tarant · independent mine search | S1037–38 D1065,1168 | Death/journal route without patron. Gudmund before/after Pillar, story 5 and 1015 mention. | 24 · 2500/0 | P n/a M122 Q08 BM. Check order and skipping Gudmund. |
| 1015 Mines/Tarant · Isle exile | D1168,1047,1061,1066 S2646 | Lead from Pillar or Bates. Reach Thorvald by pit, Ogdin or bypass. Talk or use journal, reveal Wheel and arm road scene. | 124 · 2800/0 | P a M122–125, s IS/WH. Journal and patron variants open. |
| M02 Ashbury · Teach's crossing | D1061,2651 S2358 | Story/Isle lead, patron introduction vs paid passage. Preserve party, land, leave with route evidence. | fare, map and travel | P n/a M123 [ship](../src/content/world/interaction/tests/ship.rs), DLG-010 IS. Compare referral, generator condition and return restrictions. |
| 1017 Isle · Wheel investigation | D1066,1067,1071 S2646,1123 | Thorvald or his journal. Randver, Dredge or Persuasion shortcut to Loghaire. Letter 5203 or found note advances leads. | 124 · 3600/0 | P n Dredge, a M144 WH/LG INV-007. Shortcut and alternate note open. |
| M03 Wheel approach · apparition | D1864 S2646 | Armed by f2701. Intercept Kerghan posing as Arronax, compare companions and solo, clear once. | fatigue, f2648 | P n/a M125 Q10 WH. Spell pose outstanding. |
| M04 Wheel · secret entrance | S1202 D1066 | Carry vs wear spectacles 2806 on trigger, reveal and re-enter with f2095. | scenery and passage | N n/a M125 Q09 WH, including removal and reload in tests. |
| 1018 Wheel · locate Qintarra | D1071,1076,1082,2816 S1123,1643 | Get directions via 1043, 1160 or arrival. Separate map reveal from journal closure. | 24 · 4900/0 | P n/a M126 Q12/13 MY. Check direct guard and teleport. |
| 1016 Wheel · fate of lost clan | D1071,1087,1108 S1123,1146 | Ask Loghaire, get answer from M'in Gorad, read correspondence or learn from Nasrudin. | 24 · 7600/0 | P a/s M128 TS note. Check live confession and late answer. |
| 1019 Qintarra · Falcon's Ache | D1074,1080 S2350–51,2506–07,2175 | Raven requests removal. Talk Bench out or provoke first surveyor hit. Wrong first hit, including follower, can kill party. Report to Raven. | 1246 · 6400/0 | P n/a M127 FA. Peaceful exit, animals and death open. Negative alignment alone did not block Raven. |
| 1020 Qintarra · locate Dark Elves | D1074,1096 S1102 | Raven's directions to research. Real book acquisition supplies location. Gate entry separately. | 124 · 6000/0 | P s RV/TS. Check bypass vs book. |
| 1021 Qintarra · Terwilliger | D1074,1078 S1155,2483 | Raven or love note, Tarant records clerk or newspaper to identify author. | 124 · 3100/0 | P s clerk, n M158 speech RV. Test newspaper. |
| 1022 Tarant · Horror book | D1078,1086 S2426,2483,1102 | Clerk, publication or reading lead, library trail to Misk. Genuine book InsertItem closes both leads. | 24 · 5300/0 | P s TS. Check substitutes and buying vs grave. |
| 1048 Misk lead · find Victor | S2426,1236 D1083,1098 | Follow book to Caladon. Ask Lillian or examine grave, hire Bingham or dig. Keep 1052 separate. | 24 · 4300/0 | P s grave TS. Check widow first. |
| 1046 Qintarra · report to Raven | D1074,1082 S1088,3051,1146,2175 | Discover M'in Gorad. Insert note sets f2744, Use advances story. Report with story ≥15, f1098/2003 clear, or alienate guards. | 1246 · 8500/0 | P n/a/rpc M128 Q14 TS. Test nonlethal information and defection. |
| M05 T'sen-Ang · Gideon Laier | D1903,1905 S1904,2965–66 | After chambers and note, approach First Blade. Persuade Hand to change sides vs fight, compare Vollinger. | f2600, possible R1024 | P n/a/rpc M128 Q15 TS peaceful departure. |
| 1024 Qintarra · find Nasrudin | D1073,1108 S2509 | Silver Lady sends PC to Panarii trail. Reach living Nasrudin on Thanatos, play revelation. | 24 · 12600/0 | P n/a M129–130 Q19 NA. Check early arrival and hostile temple. |
| 1049 Caladon · supposed remains | D1090,1089 S1183,1177,2152 | Hadrian, examine cases, open tomb and bring bone evidence. Challenge identity, distinguish invitation from forced office entry. | 1246 · 6000/+15 | P n/a M129 Q16–18 PA. Remaining denial and death branches. |
| M06 Caladon · Mannox truth | D1089 S2882–83 | Follow temple contradictions to Roseborough coast secret, read journal, report to Alexander. | revelation, f2689 F | U PA adjacent. Check discovery without Hadrian and differing report orders. |
| M07 Ports · acquire independent ship | D1749,2098,2869,1110 | Buy at Black Root (50000g vs Haggle 25000g), win Drake's master wager, take Pete's ship by combat or settle 1054–56. Sail to Thanatos. | ownership, destinations, fare | P n reached NA. Compare purchase, gamble and pirate access. |
| 1053 Thanatos · Bogaroth | D1108 S1252 | Nasrudin demands proof from evil PC. Kill beast, report f2049 or test earlier kill and conversation bypass. | 1246 · 6400/+500 | P n/a M130 NA, s completion TU. Check refusal/death. |
| 1051 Thanatos · Nasrudin's Device | D1108,1171,1077 S1252 | Bring Device to Brodgar, open Void and 1111. Compare 1027. Nasrudin's death can send party directly to 5007 without Device and botch this and 1053. | 1246 · 17100/0 | P s BR/VO, n travel. Check death shortcut. |
| 1025 T'sen-Ang · Stillwater massacre | D1087,1074,1842 S1088,1199,2893,2185–86 | Accept f2003 or report prior slaughter f2010. Check remaining victims, return, Virgil and Raven. M'in Gorad death aborts. | 1246 · 8500/−500, R1025 F on massacre path | P a/rpc M128 only abort Q14 TS. Need full evil and INT≤4. |
| 1026 T'sen-Ang · contact K'an Hua | D1087,1092,1176 S1095,2509 | Prove loyalty, f2029, enter high priest's office and report. His death closes route. | 246 · 6000/0 | U PA includes prepared invitation only. |
| 1050 Caladon · free Tollo | D1092,2546,1647 S3098 | K'an Hua's alternative guide in Dernholm pits. Reach prisoner, obtain lead 5237, compare recruitment and escape. | 124 · 10900/−50 | U. Test prison access, bypass via Weldo. |
| 1027 Caladon · K'an Hua's Device | D1092,1172 S1095 | Accept after briefing, fetch 5616, surrender at Brodgar. Compare keeping Device and sponsor death. | 1246 · 17100/0 | U. Preserve before 1051 conflict. |
| 1047 Gateway · Weldo's part | D1077 S2090,2123 | Retrieve wreck part 5605 in wastes. Turn in for aid vs pay, coerce, befriend or explore alone. Check reuse of engine part. | 1246 · 10900/0 | U TU is downstream only. |
| M08 Tulla · city admission | D2348 S2341,2346,2342 | Present qualification to guards, compare technological party, follower transfer, expulsion or force. | gate, potential R1045 | P n/a M131 Q20 TU. Check Esquire. |
| 1139 Tulla · Pelojian | D1890,1921 S2210–25,3022 | Simeon Tor, solve school plates and cantos, wear amulet for midnight pool ritual, learn ruins at D1921.25. | 124 · 9900/0 | P n/a M132–133 Q21/22 TU/PO. Check M12 alternate discovery and interrupted ritual. Separate from mastery. |
| M12 Caladon → Dark Elf Camp · dead agent | D1092.210/273/425 S1947,1946 | On K'an Hua route, 1050 mentioned, Gateway 20 and camp 15 revealed, f2088 set. Heartbeat switches on and kills agent 17278 at (22179,41510), then detaches. Loot and **use** the Vendigroth Journal (5200, description 30521). | S1946.1 reveals area 22, bypassing Pelojian as a source of directions | U. Test camp before orders, after briefing, after corpse decay and without 1139. Both records reference each other. S1147 also marks 15 but its binding is uncertain. |
| M09 Vendigroth · recover Device | D1171,1172 S2379,2387 (travel), see 1051/1027 | Explore ruins and vaults, preserve unique Device for sponsor or shell. Do not require Velorien. | item, travel, party | P s BR/VO, a M138 end use only. Check acquisition and ownership. |
| 1029 Brodgar · find Arronax | D1172,1116 | K'an Hua route to prisoner, meet target alive. Compare assassination first. | 124 · 17100/0 | U. VO is the other sponsor. |
| 1111 Brodgar · stop Arronax | D1171,1116 S1637 | Nasrudin route, hear defense or kill prisoner. Can open 1057. | 24 · 10900/0 | P s VO/AR, a death controls. Check kill before talk. |
| 1057 Void · release Arronax | D1116 S1179,1197,3081 | Disrupt jailers' binding, wait for heartbeat and vulnerability. Threaten vs rescue, then recruit or kill. | 124 · 6400/+20 | P n/a M140 Q24 AR. Check simultaneous final jailer and party changes. |
| M10 Void · prison and fortress crossings | S2642–43,2472–73 [gate records](ORIGINAL_TRANSITIONS.md#kerghans-fortress) | Island portals, guards and entrance state. Compare peaceful/violent approach and already dead guards. | passages, f2718 | P n/a/rpc M134–135 Q23 WORLD-008/014 VO/KE. Legacy guard deaths remain separate. |
| 1030 Void · defeat Kerghan | D1116,1105,1187 S2794,3086–87 | Arronax sets story 22. Debate (1105.134–136 CH20 Persuasion20 with 5616, 2008 or both, also 689) vs attack, survive dragon and shell, use Device or Falchion. | **2 only** · nominal 25500/0, R1073 on debate path | P n/a M136–138 Q25–27 KE. No direct 4 found. Verify persuasion and final journal separately from ending. |
| M11 Void · Kryggird's Falchion | S2721 D1115 | Use altar and obtain weapon, retain through shell. Alternative to Device. | item, combat finisher | P a M138 KE. Check native pickup and ending specifically. |
| 1031 Void · join Kerghan | D1105,1187,1116 S1637,2868 | Take assignment and Void Ring, kill Arronax, Bane, Gorgoth and Kraka-Tur. Return incomplete vs complete. Check earlier kills, companions, resurrection and betrayal. | 124 · 13800/−300, R1068 F on allegiance branch | P n/a M137–141 Q26/28/29 KR. Alternative ending accepted, not all permutations. |

## 2. Regional side quests and companions

Use this section as the active queue. A companion's qualifying job is filed at its origin, with a separate follower row only for distinct recruitment, retention or personal events. The slot table and test references apply to both. See [NPC tests](../src/content/world/npc/tests.rs), [inventory gifts](../src/content/world/interaction/tests/gifts.rs), [Arbalah](../src/content/world/interaction/tests/arbalah.rs) and [bank](../src/content/world/interaction/tests/bank.rs).

### Crash Site, cave, Arbalah and Fahrkus · 10.01

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| U01 Wreck and dead pilot | S1118,1327,1341,1382,1695–96,1787,2014 | Recover Zapruder's camera, Radcliffe papers, Wilhemina's note and ogre amulet. Preserve for 1037, 1132, 1141 and U22. | evidence, rumors, companion comment | P a M145/160 CS. n Preston and Merik return accepted. |
| U02 Shrine and exit agent | S1238,1328,1716–17,1724,1728,1778 D1714–15,1777,1780 | Examine shrine, cross with Virgil, let him answer or take over. Solo deception, combat and second amulet. | f2320/22/23/24, hostility or safe exit | P a M160. n NPC-009, WORLD-002 inscription and map choice accepted. Vanilla walk-past confirmed. |
| 1158 Brehgo's curse | S2884,2768 D2789 S2787 | Cave entry f2672 and unreleased spirit f2645. Hear accusation, kill Arbalah and report f2643, or expose lie, extract partner's location and refuse. | 1246 · 1700/0, separate −50 or −100 | P n apparition, overhead plea, talk and both reports. a M147/160 accept, reconsider, betray, release and repeated approach. Alternate treasure and later taunt open. |
| 1159 Arbalah's artifact | D2786,2789,2792 S2788 | Daytime house visit. Obtain Fahrkus's location. Bluff, steal or kill for 5697. Deliver or lose priest. | 1246 · 1700/+100, B67 +5 reaction | P n outcomes accepted. a M147/160 hand-in, death on either side and persistence. Vanilla confirms no curse and retention. Night entry open. |

**Crash placement checks.** Under `maps/arcanum1-024-fixed`, `g_c31d2cb8_0b08_11d4_8f1d_00e02920220c.mob` is Preston Radcliffe (description 30105, prototype 17198, S1382 Examine) at (92959,82592). The instance has 32000 HP damage, FLAT and NO_BLOCK set, with OFF, DONTDRAW and INVISIBLE clear. M160 traced that GUID through import, dead pose selection, picking and inventory access. The passport 5701 (description 31070, S1327 sets f2130) and Roseborough matchbook 5671 (30522, D1966.13) both reference this actor's GUID and the actor references both item GUIDs. A separate gift card was not identified. The Roseborough pamphlet S2785 is placed in Caladon. The same two-way check links 5242 to Wilhemina (92939,82609) and 5607 to Isaac (92942,82586).

The exit agent is placed too, name 6627, prototype 17144, (92965,82698), flags `0x4032` including OFF. S1716 sets f2320. S1717.0–8 checks f2323, local 1, f2320 and switched-off state, changes standpoints and dispatches dialogue near the party. D1714 can set f2322, S1714 sets f2323, S1728 sets f2324 and S1724 can remove the agent. Capture all four flags before crossing and returning. A missing approach alone does not distinguish failure to wake, missed dialogue and intended cleanup.

### Shrouded Hills, temple and mine · 10.02

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| U03 William Radcliffe and bridge ambush | D1329,1704 S1330,1705–07,1744,2955 | Meet impersonator, retain or sell ring 2804 (50–65g branches). Track f2311/2312 separately from gate. | timed approach, ambush or missed contact | P n/a M161 automatic keep, manual sale, both ambushes and note. Tested encounters and physical crossing accepted. DLG-004 lacks a line ID. |
| 1032 Owens · clear bridge | D1039,1041 S1043,2064,1799 | Take job before choosing Lukan. Kill crew vs Persuasion 4 bluff. Compare toll and key theft. | 1246 · 1000/+50, 25/50g. F at D1041.228 or S1043.3 | P n/a Q03 three deaths and report, M161 LU bluff then combat, toll and theft. Q01 red notice separate. |
| 1033 Lukan · sabotage new bridge | D1041,1437 S1043,1106 | Negotiate before committing to Owens, bust three materials, report for key 4402 and Underground lead. | 1246 · 1000/−100 | P n/a M161 materials accepted, LU automated through report and rumor 2185. Conflicting obligations remain. |
| 1034 Jongle · destroy engine | D1128,2601 S2020,1107,2062,2604–06 | Damage control box in temple 5017. Report f1017. | 1246 · 800/−50, one/two potions | P n/a Q04, M161 sabotage, AP and guard hostility accepted. Installed live/dead witness checks. |
| 1058 Jongle · Dolan's packet | D1128,2111 S2062,2928 | After sabotage get Dernholm marked, collect from Charles Dolan and return before repair or expose deal. | 1246 · 800/0, 70g | P n/a M161 packet hand-in and automated repair-first botch. Ending slides outside scope. |
| 1035 Owens · restore power | D1039 S1128,2064 | After destruction surrender sprocket 5605. Check suspect vs helpful PC and order with 1058. | 1246 · 800/+50, 50–130g | P n/a M161 repair accepted, 100g purchase and repair-first consequences. No physical reset in D1039.290. |
| 1036 Lloyd · pure ore | D1140 S2065 | Buy, craft or loot 5622, surrender, return after f2069 for Fine Dagger. Compare R1047 and low INT. | 1246 · 800/+10, delayed serialized 6071 | P n/a M144 Q06 INV-007 LL, M161 mine ore, low INT, delayed reward and repeat. Reward accepted, floor fallback automated. |
| 1037 Ristezze · price of appraisal | D1040 S1045,1118,1241,2066 | Show ring, trade boot vs camera, bargain vs receipt after death. Keep camera for other proof. | 1246 · 1200/0, Tarant and 1011 | P a M161 RI both exchanges, earlier death, key and receipt. Later Caladon use outside scope. |
| 1060 Doc Roberts · defend bank | D1280,1278–79 S1296,1301,1310,1323,1689,1759 | Speak outside by day vs overnight, let Doc follow, defeat three Bowens and report. Prior entry/robbery can conflict. | 1246 g6 · 1000/+20, R1049, sword/gun/axe by request | P n/a M86-R Q02, M161 S1310 repaired. Defense and reward accepted. Daytime axe, night appointment, betrayal and Doc death automated. |
| 1059 Jacob Bens · payroll | D1278–80 S1346,1308–09,2072,2749 | Take slip, open safe f2106, remove 500g, pay 250 before callback. Late f2115 prevents payment **while still Accepted**. Compare individual/Take All, betrayal and early death. | 1246 · 1000/−25 | P n/a M148 SH-007 BS/JB. M161 confirms INT≤4 reply 15 completes without debit and Doc betrayal botches. Exact vanilla cutoff open. |
| U04 Teller holdup | D1279 S2772 | Threaten with firearm vs other weapon, leave or call guards. Compare Doc, no guards and an earlier Hero. | key, f2116/2126, alarm, −R1049 +R1050. Does not finish 1059. | N n/a M149 SH-006 BS/HO. Optional night comparison outstanding. |
| 1152 Percival · free Bessie | D2636,2638,2635,2639 S2637,2631,2928 | See mine audit below. Follow Sarah to Dernholm and Stanton in Tarant. Buy or bluff for deed, choose sibling. | 124 · 1700/0, R1047, Sarah can add +25 | P n/a M161 GH interaction, both resolutions, ore, wandering, Molotov and hover accepted. |
| 1163 Dernholm · Sarah's claim | D2635,2639 S2631 | Ask about sale, accept f2584, test deed pickup before/after request and sibling choice. D2635.220 separate from freeing spirit. | 1246 · 2000/+200 plus xp1 (800) at 220 | P n/a M161 Sarah completion and Percival botch. Early acquisition remains separate. |
| 1160 Gaylin · N'Tala | D2816,1076 S2185,2516 | Ask herbalist for work. Recover amulet from Myrth by theft or death, return name 2864, ask about Qintarra at story 8. | 14 · 1700/0, 1000g, areas 6/17 | P n/a M126 Q12 MY/GA. M161 first offer through original corpse loot and hand-in. Row 30967 resolves from PATCH1. Live theft and early delivery remain. |

#### QUEST-031 mine audit

[Player report](KNOWN_ISSUES.md#quest-031-bessie-toones-ghost) and GH agree on the **blocked interaction**. The filename says Sarah, the missing ghost is Bessie. In map 5001, module DAT `maps/bessietoonesmine-fixed/g_46602902_8719_4683_b3a5_d48026faaa63.mob` is at (120,87). Prototype 17087, name 6400, flags `0x00404030` include invulnerability, with OFF, DONTDRAW and INVISIBLE clear. Slot 9 is 2638, slot 19 is 2637. Sarah shares the prototype but has name 6699, D2635 at Dernholm. Percival uses 17102, name 6700. Searching by prototype or display label alone risks misidentification.

Esquire is at (120,91), 1152 Accepted from D2636.51, f2577 clear. The saved switched-off set excludes `2:0229604619878346b3a5d48026faaa63`. M161 reproduced a missing raster for this resident. ART 0xd1102020 resolves to `art/unique_npc/hmfc2/hmfc2xaa.art`. CE object rendering and TIG interpret blit 0x100 as constant alpha. RS rejected the blit before picking. The installed control now resolves the living actor, a pickable frame and alpha 95. First and repeat S2638 interaction float line 1 and set f2577. The original name 5606 boot transfers once from the can at (115,85). Its serialized prototype 15085 differs from the ore.

Percival's report sets f2578 and rumor 2210. D2636.140 tests known area 5. Sarah gives her account, f2584, 1163 Accepted and rumor 2207, which wakes Stanton through S2640. Separate installed branches acquired one deed 6698 through Persuasion 4 or for 350/250/200 gold. CE reads the first integer in D2639.192's unusual `ha4, -4` before moving to the money condition. The 200 option needs effective Haggle 8, including sufficient Willpower. No direct pre-history purchase is implied.

| Sibling | Installed outcome from the same deed |
|---|---|
| Percival | f2585, 1152 Completed, S2631 botches 1163. +500 gold, +1700 XP, unchanged alignment. |
| Sarah | f2586, 1152 and 1163 Completed. +4500 XP in total, +225 raw alignment, no gold. |

Both grant R1047, retain Fate Points and consume the deed through its own InsertItem. On returning to map 5001, S2637 switches Bessie off, creates three distinct pure ore objects (basic 15085, serialized 15105) near her and detaches. Rehydrating the save and ticking again preserves their IDs and her absence. The boot is independent of either hand-in.

The player accepted the restored interaction, both deed resolutions and ore. The [follow-up](KNOWN_ISSUES.md#quest-031-bessie-toones-ghost) confirmed the near-black translucent figure, wandering and unchanged behavior after a Molotov. The only remaining mine check is color while hovering.

### Cumbria · Dernholm, Black Root and Liam's Workshop · 10.03, 08–09

See also 1058, 1163, 1072/1164 (succession), 1050 (pits), 1155 and training. Black Root is area 3, not the test dialogue D1004.

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| 1000 Praetor · taxes | D1000,1009,1013 S1027,2115,2923 | Deliver 5601 with or without a change of allegiance. | 12346 · 800/+50, normally 200g and possible 75g | N n/a [M163](#m163-praetors-taxes) chain and alternative resolutions. See automated route details below. |
| 1001 Praetor · Princess Aria | D1000,1005,2600 S1028–29,2115 | Revisit Praetor at story ≥12. Ask Auguste about the Elizabeth Dane, recover Aria's amulet at Razors Pointe and report to the king. | 12346 · 800/+100, report ±100, truth 250g | N n/a [Aria](#m174-princess-aria) passed native acceptance. The replays cover early pickup, the truthful report, reload and the [accusation](#m174-prince-auguste). |
| 1002 Praetor · kill Prince Auguste | D1000,1005 S3101,2115 | Blame prince at 194, accept revenge, kill in Caladon and return or retract at 209/210. Distinct from King Farad. | 2346 · 800/−400, 500g | N n/a [Prince Auguste](#m174-prince-auguste) passed native acceptance. The replays cover refusal, retraction, death, report, confession and reload. |
| 1003 Gladys · heirloom ring | D1006–07,2600 S2708. S2116 unbound | Follow the docks lead, hear Bernard out and use Persuasion 4. Theft and corpse loot also work. | 1246 · 800/+20 plus +50 on return, another 800 XP for reconciliation. Optional 50g or +50. | N n/a [M162 branches](#m162-gladys-and-the-family-ring). |
| 1005 Mayor · ceremonial dagger | D1009–10 S2118 | Buy 2002 for 300/200/150g, steal, fight, or do 1006/7. | 12346 g6 · 800/+50 | A M163 taxes vs 100/200g, prior possession and loss. |
| 1006 D'ak Taan · statuette | D1010–11 S2174 | Pick or break the Hedgewizard's chest, deliver 5604. | 12346 g6 · 800/−200 | A M163 trap, force, handover, destruction and thief death. |
| 1007 D'ak Taan · poison | D1010,1012 S2174 | Buy from Grunwalde or steal 3611. | 12346 g6 · 800/−200 | A M163 failed explanation, retry, theft, exchange, loss and switch to buying. |
| 1009 Black Root · ancient game | D1034–36 S2176,2988 | Answer three halflings in order. XRiddlers randomizes each question. Wrong answers botch the game and the last Riddler attacks on failure. | 12346 · 800/0, Mysterious Gem 5700, f2730, R1071 | N [M175](#m175-the-riddlers) passed native acceptance. Installed replays cover all 16 questions, death, the prize and reload. |
| 1083 Hallaway · strongbox | D1726–27 S1725–26,2109,2391,2429,2452 | Object to inn rate. Negotiate or bypass the key, return the box, obtain or forfeit lodging. | 12346 · 3100/+10, bed access | A [M168 branches](#m168-hallaway-and-garret), GG and M144. n Tested campaign route accepted. |
| U05 Garret's loss | D1727 | Ask about half-orc ancestry and Gurney. Sympathy, dismissal or neutral reply. | gauntlets, reaction | A [M168](#m168-hallaway-and-garret) independent of 1083. |
| U06 Kietzel's pupil | D1008,2852 | Meet bowyer in Black Root, pass relocation news to Dudley Crosston in Dernholm. Return to bowyer. Distinguish Caladon master offer. | rumor 2216, 1700 XP at 1008.148 | U. Test arrival order. |
| 1119 Lydia Cameron · find Liam | D1730 S1731–33 | Reveal workshop area 42. Examine son or journal and bring 5240 to mother, before/after portal. | 12346 · 4600/+40 | U. Check report without physical journal. |
| 1120 Liam's portal | S1733,1734,2259 D1730 | Read journal, discuss destruction with Lydia. Destroy portal at workshop, verify summoned creatures disappear vs leave active. | 124 · 4600/+40 | U. Compare journal-first and premature destruction. |

### Tarant, sewers, Elven Ruins and return visit · 10.04–07, 20

Bates jobs and wrong-side entry are in §1. The Boil, fences and party scenes have separate tables. Tarant area 21, sewers 5015/5075, Elven Ruins 30, Half Ogre Island 45. For city violence distinguish the offense from a quest consequence. Catching thieves S2839–43 grants town-specific R1057–61, citizen deaths S2844–49 can trigger R1062–67. Hostile guards do not establish quest failure.

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| U07 Wellington admission | D1292,2818 | Compare male access with female request to Wendell, invitation theft or bouncer key. Preserve access for 1061/63, 1130 and training. | entrance vs refusal/hostility | U |
| 1061 Stranger · sealed note | D1281–82 S1347,2067,2156 | Deliver to 36 Low Dervish. Read to learn address vs keep sealed. Rorry Limes confrontation and passport can feed 1063. | 1246 · 1000/−10, 100g | U. Check whether opened delivery causes combat before credit. |
| 1062 Cassandra Pettibone · funerary stone | D1287,2652,1305 S2654,1694 | Raid Elven Ruins, negotiate or fight guardians, conceal client vs name her and botch. Carry large stone back. | 1246 · 1000/−50, 200–450g | U. Check bag size, race and Lurker lead. |
| U08 Elven Ruins · expedition | D2284,2652 | Speak With Dead on Professor James after ambush, compare guardians' account. | information on killings | U. Preserve body. |
| 1063 Evelyn Garringsburg · stolen painting | D1291–92,1299,1078,1284 S2068 | Guest list, passport, opened note or psychic clue to 57 Mulligan Bone Alley. Return 5627 vs fence it with Mynor. | 1246 · 1200/+30, 300/600g | U. Save before psychic reward and sale. |
| 1064 Beston · steal crystal | D1297,1299 S2946,2069 | Steal Toussaude's ball, deliver for cash vs accept counterjob. Killing psychic risks C50 (S1313). | 1246 · 1200/−30, 200g | U. Check simultaneous 1065 closure. |
| 1065 Toussaude · deliver crystal | D1299,1297 S1299,1297,1313 | Side with psychic, complete transfer to Delores and return. Compare unresolved painting clue vs blessing. | 1246 · 1200/0, B52 | U. Save before delivery. |
| 1068 Jameson · wedding ring | D1304 S2070 | Accept at 44/46. Recover name 2809 in sewer 5015, return vs keep. | 1246 · 1200/+40, 150g | U Q05 suspected match only. Check prototype 8074 at (195,150), wading, occlusion and pickup. |
| U09 Wright · crash interview | D1894,1498 | Sell account of crash, bargain or refuse publication. Compare recognition and opening of 1134. | 500/800g, R1051 at 127 | U |
| 1134 Wright · payment note | D1894,1770 | Deliver to Mrs Halster, return to editor. Keep separate from Lil's package. | 234 · 1200/0, 75g | U |
| 1132 Jared · Wilhemina | D1793 S2014,2134 | Present wreck note vs discover fate after request. Compare tactful report and cruel reply. | 1246 · 1700/+20, possible −50 | U CS upstream only. |
| 1133 Jared · headstone | D1793,1797 S2135 | After news, relay order to Joseph stonecutter, keep recipient alive. | 1246 · 1700/+20 | U |
| 1131 Simon Plough · warehouse rats | D1773 S1774,2133 | Clear both warehouses, obtain second key from smaller building or bypass lock. Verify death count and report. | 1246 · 3100/+20, storage access | U. Compare kills before offer. |
| 1125 Lil · Cassie's necklace | D1762,1768 S1806 | Opening job, negotiate with Laura at Mooreland's, pay, threaten or steal. Give 2826 vs keep. | 2346 · 2500/+10, service credit | U |
| 1129 Lil · Franklin appointment | D1762,1771–72 S1809 | Female offer 91/103 with local 4 clear, compare refusal/appearance route to 1125. Get past butler and report. | 23456 · 2500/0, 300g | U. Check alternative state 5. |
| 1126 Lil · Langley's debt | D1762,1769 S1807 | After necklace or Franklin. Wait five days per guide vs advance own 400g. Return debt once. | 2346 · 2500/0, −400g and credit | U. Check deadline, reload and refusal. |
| 1127 Lil · Halster gift | D1762,1770 S1808 | Male route 194/219 after debt. Deliver 5667 as husband's gift. Compare loss or misrepresentation. | 2346 · 2200/+10, credit | U |
| 1128 Lil · beauty medallion | D1762 S1810 | After gift or female debt path. Obtain 2827 in sewers or elsewhere. Check pre-owned medallion vs newly acquired. | 234 · 2500/0, credit | U. Random loot absence alone is inconclusive. |
| 1069 Gershwin · twins' skulls | D1306,2669 S2071,2672 | University commission. Enter warehouse at 17 Quilton Bend, recover 5629. Hand to phrenologist vs conspiracy contacts. | 1246 · 1000/+20, 100g | U. Trace S2672 on transfer before assuming both jobs possible. |
| 1130 Thom Grak · locate de Cesare | D1760–61 S2665–68,2132 | Claim acquaintance, carry message into Wellington, expose trailing assassin and follow contact outside. | 1246 · 1700/+10 | U. Compare early violence and club restrictions. |
| 1154 de Cesare · secure skulls | D1761,2669,1306 S2670–72 | Meet outside after ambush, bring twins' remains before giving to Gershwin. | 124 · 3100/0, takes 5629 | U. Check actor switch S1761.11. |
| 1155 de Cesare · find Tyron | D2669,1953 S2673 | Reclaim evidence for courier trip. Follow Black Root shack clue to Caladon or go directly. | 124 · 3100/0, 5629 returned on assignment | U. Check competing skull ownership. |
| 1144 Wheeler · kill Throgg | D2028–29,2026,2060 S2040,2051,2138 | After strike, obtain entry, kill leader and report vs rival deals. | 1246 · 10900/−150, S2051 has two F sites | U. Check killer and award count. |
| 1145 Wheeler · surrender | D2028,2026,2060 S2048,2051,2138 | Persuade Donn to emerge, distinguish betrayal, fighting and inciting attack. | 1246 · 10900/0, riot alternative R1043 F | U. Guard orders and actual survival. |
| 1146 Babcock · escape | D2029,2026,2060 S2040,2048,2139,2927 | Use councillor's key, agree on night escape instead of turning over Donn. Refusal or sponsor death can botch. | 246 · 10900/+100, cooperation F | U. Verify departure, faction and slide. |
| U10 Bates estate | D2890 S1037 S2891 S1338 | After owner's death check sale eligibility, pay vs decline, revisit ownership and guards. | key 4423, f2676, R1069 | P n [purchase and reputation](#tarant-and-cumbria-native-routes). a [NPC-011](KNOWN_ISSUES.md#bates-mansion-sale) activation, refusal, full price, departure and gate access after reload. Discounts and guard response to ownership remain open. |
| U11 Vermillion reservations | D1751,1750,2233,1752–54,2237–39 | Buy for eligible group, cancel or refund, compare aptitude, invisibility, fares, conductors and destination transfer. | reservation ledger, gold, roster, travel | P n/a M157 TR purchase/refund only. Rail Use and travel open. |
| 1104 Jenks · assassinate King Farad | D1602,1563,1515,1640 S1516,1642,2172,2952 | After Willoughsby, accept vs decline. D1602.164–166 leads 2143/44/42. Bullors' dock crate vs Vernon's key 4425. Kill king and return. Can wreck diplomacy 1098. | 1246 · 10900/−350, R1055, 5000/20000g F on report | U. Fork before agreement and death. |

### Thieves Underground · 10.07, 19

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| 1067 Tarant · sewer plans | D1437,1305,1561 S1693 | Follow Lukan/Lurker or prior theft leads to Mynor. Steal Water clerk's key or open safe, return 5222. Compare admission without this job, sale of painting and paid work after membership. | 1246 · 1200/−10, R1001 or 300–500g variants | U. Confirm membership and fence availability separately. |
| 1107 Tarant · Kree idol | D1305,1929 S3026,1693 | Member, ask after fence contact, compare D1305's le−17 and le18 alternatives. CE and RS negate level here, so do not assume normal level 18 access. Take idol 5661 unseen vs kill barbarians. | 24 g6 · 10900/−10, 1000–2000g, F checks S3026 and D1305.743–48 | U KK adjacent combat only. Check nonlethal F once. |
| 1122 Caladon · Maxwell's book | D1739 S1745,2240,2247 | Member at Dragon's Turnabout. Steal Divinations book from Misk household, sell vs destroy. | 1246 · 3100/−20, 250/350g | U |
| 1123 Caladon · queen's necklace | D1739 S1746,2241,2247 | Maxwell's museum theft. Deliver K'na S'ea's necklace vs retain/destroy. | 1246 · 6400/−40, 550/750g | U |

**Rumor assignments.** Each row below is U with no matched checkpoint or dedicated regression. These are **rumor IDs**, separate from the identically numbered quests. Tarant street thieves D/S1928 → Mr Black D/S1929, Caladon D/S2262 → Razzia D/S1930. Compare nonmember and R1001, pre-owned vs stolen later, purchase or force vs quiet theft, and retaining valuable gear. CE selects unknown, unquelled leads from the offered range. Test the fourth job and refusal of a fifth in each city, including after reload. Inspect `ru`, item **name**, removal, `rq`, gold and XP once. Without clue or item, no qualifying return. No separate journal, alignment, R or F award identified on these turn-ins. Check theft consequences independently. The item and payout columns use the fence effects, including XP table differences from Carter.

| Rumor | Origin and target | Name | Fence line | Gold / XP |
|---|---|---:|---:|---:|
| 1131r | Tarant · Pettibone looking glass | 5675 | 168 | 100 / 1000 |
| 1132r | Tarant · Halster's Napha water | 3607 | 120 | 150 / 1000 |
| 1133r | Tarant · Parnell wisp essence | 5643 | 102 | 200 / 1000 |
| 1134r | Tarant · Zoological Society venom | 3606 | 114 | 200 / 1000 |
| 1135r | Tarant · Bates Factory pistol plans | 5245 | 108 | 400 / 1500 |
| 1136r | Tarant · ship's dwarven rubies | 5672 | 126 | 500 / 1200 |
| 1137r | Tarant · Poone's vagrant, lucky medallion | 2828 | 132 | 150 / 1000 |
| 1138r | Tarant · Appleby's Derian Ka sword | 2025 | 156 | 500 / 1500 |
| 1139r | Tarant · Lil's music box | 5630 | 138 | 150 / 1700 |
| 1140r | Tarant · Panarii Jewel of Hebe, compare B54 | 2830 | 174 | 500 / 1500 |
| 1141r | Tarant · Franklin's Ring of Virility | 2829 | 162 | 200 / 1700 |
| 1142r | Tarant · Fitzgerald's potion | 3604 | 96 | 500 / 1700 |
| 1143r | Tarant · Cassie's jewels behind Winno | 5673 | 144 | 400 / 1500 |
| 1144r | Tarant · guarded Heron Device at Bates warehouse | 5670 | 90 | 500 / 1700 |
| 1145r | Caladon · Mushroom Inn room 3 necklace | 2851 | 59 | 250 / 1500 |
| 1146r | Caladon · Ryan Sanders's watch, before 1136 | 5689 | 65 | 300 / 1500 |
| 1147r | Caladon · southern wreck gold chest | 5674 | 71 | 700 / 1000 |
| 1148r | Caladon · guardhouse armory chain | 2850 | 77 | 400 / 2200 |
| 1149r | Caladon · Ryan Marshall's police records | 5690 | 83 | 300 / 3100 |
| 1150r | Caladon · docks postal bag | 5676 | 89 | 350 / 2000 |
| 1151r | Caladon · Sanders basement restoration staff | 2028 | 95 | 500 / 2800 |

### The Boil · 10.11

Save **before introductions at Malloy's pub**. The halfling points to Tears, the half-orc to Muggs. Test neutral access vs R1002, R1003 and enemy R1004. The journal alternates Darian and Damian for Maug. Compare boss-death credit against Sebastian's 1161/62 and S2926, without assuming that one kill closes both ledgers.

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| 1084 Maug · Larrs | D1412–13,1457 S1469 | Join Muggs. Pay 200g on behalf of debtor (f2171) or kill (f2170), report for introduction. | 1246 · 3100/−50, R1002, possible R1004 if hostile | U |
| 1087 Maug · Treat | D1457,1456 S2129 | Milo at Bentley demands Treat's death. Identify shapeshifter, return for door access. | 1246 · 4600/−40 | U |
| 1090 Maug · kill Pollock | D1461 S1467–68 | Gain audience. Persuasion 12 for rifle, rumor 2135 secret entrance at 55, defeat rival and report before patron dies. | 1246 · 4600/−30, 1000/1500g completion lines | U |
| 1085 Pollock · ale | D1414,1433 S2166 | Join Miranda Tears, bypass or kill warehouse guards, return crate for access. | 1246 · 3100/−20, R1003 | U |
| 1089 Pollock · kill Maug | D1464,1455,2282 S1467–68 | Enter gang house. Ask for magic scrolls vs technological kit, negotiate, fight through guards, return. | 1246 · 4600/−30, 1500–1800g branches | U. Test stated preference vs aptitude. |
| 1086 Malloy · whiskey | D1439,1441–42 S1444,2167 | Collect 5647 from Biggs on Garrillon Bridge. Pollock ambush vs Malek Nebbs demand. Fight, surrender, name culprit or conceal. | 1246 · 3100/+10, 500g success, guide reports 100g consolation | U. Verify repeated claim and destroyed cargo independently. |

### Ashbury and the Isle of Despair · 10.12–13

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| 1117 Theo Brightstart · pigs | D1718 S1719,2094 | Kill three crop raiders. Compare good party present vs waiting. Verify last death count. | 12346 · 1700/+10, 50/75g | U |
| 1118 Theo · boulders | D1718 S1720–21,1723,2093 | Move five heavy rocks into cart. Compare encumbrance, follower pickup and removing one before report. | 1246 · 1700/+10, 50/100g | U |
| 1076 Mayor Miller · Bettington monument | D1377 S1364–69 | Evening meeting, podium and crowd questions. Compare INT 9/10, persuasion, score and leaving hall. | 12346 · 1500/+30, R1056, top answer +800 XP, bad answer 6 | U. Save before podium. |
| 1008 Theodore · improved plate | D1033 S2705,2119 | Enter 12 Trellis Way, survive machines. Keep 2803 or deliver and bargain. | 1246 · 800/+10, 200–400g branches | U. M155 armor control is not this delivery. |
| 1075 Geoffrey · cemetery | D1358 S2161,2963 | Investigate recurring undead and remove catacomb gem 5637. Return for cash vs retain. Compare evil recruitment and party conflict. | 1246 · 1500/0, 500g, f2142 branch | U. UI-023/024 label evidence only. |
| U12 Spectacle maker | D2518,1066 | Ask Raymond Pierce for glasses with kathorn supply vs schematic or Thorvald's pair. | crystal 5693 and 1000g on maker route, see M04 | U WH only tests subsequent use. |
| 1071 Enclave guard · Sorcerous Beast | D1363 S2125 | Ask about tracks outside camp, kill crusher at lair, report vs enter without hunt. | 1246 · 1200/+20, necklace 2810 | P s IS accepted. Check pre-kill and guard death. |
| 1073 Jones · Shades Beach | D1350 S1351,2160 | Collect wreck salvage, offer watch, glass, gears or filament vs schematics. Keep unused pieces. | 1246 · 1500/0, weapon 5692 | P s IS/WH accepted. Check each eligible trade. |
| 1070 Norian · moonshine | D1348–49 S2158 | Accept jug 3602, reach Maximillian, deliver and report for own jug. Separate lost cargo from full bag. | 1246 · 1200/+20, area 31 and moonshine | N [Delivery and return](#tarant-and-cumbria-native-routes). M144 covers full-pack handoff. |
| 1072 Maximillian · contact Pel Dar | D1349,1907 S2159,2950,2923,2925 | Learn identity, f2750 clear, return news to Lianna at D1907.127. Compare father named in log vs actual recipient. | 1246 · 1500/+50, succession slide inputs | U. Split from `liana` before meeting her. |
| 1164 Maximillian · Lianna known | D1349,1907 | Meet Lianna first, set f2750. Alternate offer 200–202, report at 160. | 124 · 1500/+50, no dumb entry | N [Full Lianna-first route](#tarant-and-cumbria-native-routes). See 1072 for the other order. |
| 1074 Cynthia Boggs · escape | D1352–53,1356 S1360,1496,2126,2953 | Male scarf vs female camp access. Lorria offers pistol. Send Cynthia alone, escort by gate/window, camp or mainland. Protect from guards/party. | 1246 · 1500/+60, locket, −25 or F +75 at 275 depending on branch | P n Q11 failed handoff, s WH line 262 already completed before escort end. Check S1353.12 and no second credit. |
| 1044 Ogdin · The Hand | D1069 | Seek access to Thorvald. Bring book 5251 vs pit qualification, theft or force. | 124 · 800/+10, entrance | U IS. Test possession before request. |
| U13 Gorrin · pit champion | D1243,1069 [pit tests](../src/content/world/interaction/tests/pit.rs) | Have followers wait. Kill Borag f1038 or accept surrender f1059 for admission, continue five bouts or stop. | key 29 via Ogdin, f1036, R1042 | N n/a/rpc M124 IS/PT. Both first-bout outcomes covered by tests. |
| 1042 Thorvald · notify Wheel | D1066–67 S2378,2408 | Promise to tell Randver, report captivity vs extract Thorvald. Death botches, resurrection may unbotch. | 246 u · 800/+50 | P s WH botch. Check living report vs R1053 escort. |

### Wheel, Stonecutter, Iron Clan and Stillwater · 10.14–16, 26

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| 1091 Thrayne · find Erland | D1472,1478 S2130,2470–71 | Obtain Stonecutter marker, find surviving technologist on map 5041, relay message. Compare direct discovery and sleeping giver. | 1246 · 6400/+75, lab key lead | U WH |
| U14 Erland · lost laboratory | D1478 S2472–73 | Unlock store or bypass, fight undead, read Kerghan's journal and recover necromizer plans. | lore, schematic, cursed gear | U |
| 1092 Vegard · heirloom | D1471 S2168 | Enter Dredge even if Randver bypass available, return heirloom vs keep. | 1246 · 6400/+20 | U LG after traversal only. |
| 1156 Arvid · miners | D2957 S2687,2694 | Kill Dread Crystal Spider threat before or after accepting, report at 96. | 1246 · 8500/+300, R1048 | P s MY completed, n Wheel traversal. Check death counter and early clear. |
| 1093 Erick · Durin Stone | D1473 S2169,2204,2205,3102,2599,2535 | Craft key with heartstone and mithril, Tarant chest, three drums at Lost Voices, Misk's book and Hadrian's glass key. Open vault, defeat machines, return stone or retain. | 1246 · 6400/+50, Magnus scene separate | U PA upstream only. Compare clue skipping, drum order and companion. |
| 1096 Richard Leeks · rescue Cyrus | D1481,1486 S1488,2170 | Track blood to cage. Kill Drog before unlocking vs release into danger, report survival or death. | 1246 · 6400/+10, weapon 2018 | U. Check malformed mention token separately. |
| 1095 Brigitte · stolen idol | D1483,1482 S1483,2186 | Hear rumor about Marley. Bargain for blessing, steal or kill for key, restore 5657. | 1246 · 6400/+20, B53 | U. Distinguish ordinary reward from altar chain. |
| 1109 Gildor · Great Ruby | D1633 S2537,3039–40,2192 | Listen to history, find Ruby Glade, get jewel past beasts, surrender vs keep. | 1246 · 4600/0, 1500g | U |
| 1043 Myrth · giant pelt | D1076,1068,1072,1079 S1191,2185 | Ask directions. Hippington trail or museum directly. Haggle 1250–2000g for key 4406 vs theft. Admit theft to keep pelt or claim kill with Persuasion 8 and give 5612. | 246 · 4300/0, f1092/1093, 2000 XP acquisition, 1018 | P n/a M126 MY Q13. Check genuine pelt and prior possession. |
| U15 Hippington · capture | D1068,1072 S1198,2082,2373–74 | Take cage and scent, target blue rabbit in cave, carry to Hippington then Fenwick in Tarant. Compare no scent, dead quarry and direct museum. | caged animal, museum lead | U |
| U16 Genuine giant · road encounter | S2907–09 D1079 | Travel nearby after pelt story. Compare entering combat and killing rabbit first, transformation f2682, death f2295 and real pelt 5613. Sell to Parnell vs refuse. | F, guide reports 2000g | U. Test repeated sale without treating old exploit as confirmed. |

### Qintarra, Bedokaan and T'sen-Ang · 10.17, 24

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| 1077 Ellumyn · mithril | D1374 S2162 | Bring ore from Wheel or Stonecutter, compare reserving for Iron key. | 1246 · 1700/0, bow 2014 | U FA nearby. |
| 1078 Swyft · escort | D1375 S1424,2127 | Accept only when ready for Tarant. Compare direct trip, detour, warnings and death. | 1246 · 1700/0, disband | U. Time/sector sensitivity, save before accepting. |
| 1079 Winde · lost hunter | D1394,1384,1380,1390 S1385–87,2685,2163 | Visit occupied pit, convince Kan Kerai, dispatch hunter home or betray village to poachers. | 1246 · 2000/+80, item 2813 | U. Check tile closure vs Winde report. |
| 1080 Kan Kerai · poachers | D1380,1390 S2164 | Accept to populate camp, kill Milton's party and report f2146. Compare reconciliation by persuasion vs double-cross. | 1246 · 2000/+80 | U. Test empty camp before commitment. |
| U17 Milton · betray village | D1390,1392 S1393,1636 | Reveal Bedokaan, inspect settlement on return. Opposes both jobs above, can lose Waromon. | 1079/80 →6, 1000g F at D1392.1 | U |
| 1081 Jormund · Wrath's death | D1381,1398–99,1405,2690 S1403–06,1415,2128 | Discover body, investigate Sharpe and Ivory, establish suicide vs accusation. Report to captain, return to freed dwarf. | 1246 · 2000/+70, +100 F at 340, Staff of Xoranth | U. Compare spirit testimony and evidence order. |
| 1082 Whysper · Vol'ars Wisp | D1397 S2165 | Tell story for gem, acquire essence in wilderness or later, hand in vs keep. | 1246 · 2200/0, scroll 4002 | U. Do not equate name with 1133r. |
| 1140 Maug Maulman · free half-ogres | D1917,1911 S1913,1920 | Talk to Maug then kill controlling mage (T'val in log). S1913 temp 0, f2381, release Maug, Lug and Thrall. Compare prior kill. Risk Z'an and 1046. | 124 · 7200/+20, R1070 F | U TS. Test area combat and hostile guards. |

### Caladon, Pit of Fires, Roseborough and coast · 10.18–23, 25

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| 1052 Lillian · identify leak | D1098,2290–92,2294,1078 S2864–65,2298,2153 | Question Wesley and Brinda, trace passport and Elmer note to Tarant records. Find Wales in Ashbury, living/dying vs dead evidence. Return to widow. | 1246 · 800/+50 | U. Check late contact after assassination. |
| 1136 Ryan Sanders · patricide | D1895–96 S1897–98,2245 | Kill Jonathan for son or warn him. Collect normal payment vs extort and face violence. | 12346 · 9900/−100, 1000/2000g | U. Keep both alive for fence alternatives. |
| 1137 David Wit · rabbit deaths | D1940–41 S1938,1942,1948–49,1951,2339 | Watch at night, witness change, hold companions back, report vs kill wolf. | 12346 · 3600/+10 | U. Save before night and before first hit. |
| 1138 Wit · cure Cynthia | D1940–41,1979 S1950,2339–40 | Protect daughter, obtain cure 3605 from Morph master in Tulla, return vs death. | 1246 · 5600/+50, F | U. Check price, locked room, transformation and post-cure nights. |
| 1143 Tyron · Half Ogre Island | D1953,1749 S2084 | Present skulls 1155, sail or teleport. Take lab journal from safe. Pickup itself completes, before return. | 124 · 8500/+20, F | U. Preserve safe and pre-return saves. |
| U18 Foster and false journalist | D2085,1963,1894 | Revisit Tyron's home after island. Challenge substitute, keep 5247 or sell to Sam Longwell, ask Tarantian later. | evidence lost, possible 100g | U. Check impostor disappearance and skull resale. |
| 1100 Henderson · Whytechurch murders | D1518,2748 S1534,1523,1528,1524,2131 | Inspect trapdoors and blood vs question spirits. Obtain sewer entry. Kill Vincent with Xerxes vs release demon and kill separately. | 1246 · 8500/+100, R1052, 2000g report | U. Check party last hit and investigator refusal. |
| 1103 Eakins · Blade of Xerxes | D1519,1908,2715,2748 S1891,2722,2734,1556 | Learn demon name. Visit university, telegram or book, travel to Pit of Fires. Obtain blade, equip before 1100. | 124 · 8500/0, weapon and permission lead | U. Check early recovery and alternative item. |
| U19 Auguste · return Aria's amulet | D1005 S1028–29 | Examine 2802 from **Razors Pointe**. Tell Auguste about the wreck, then give or keep the amulet. Praetor accepts the report either way. | 500g at 153 and 500g at 156, +10 reaction. News can earn another 100–300g. | N n/a [Amulet return](#m174-amulet-return) passed native acceptance. Replays cover possession, bargaining, both report orders, revenge and reload. |
| U20 Renford and Tarry · beans | D1922,1924 | Hear park story, buy three 5677 for 1000g vs steal/decline. | unidentified restorative items | U. Test identification and use. |
| 1135 Trevor Lynwood · Lethe Wyvern | D2267 S2269,2519 | Roseborough inn, accept camera, target roaming beast alive, return 5669. Compare destroyed camera or premature kill. | 12346 · 6400/+10, sighting area 49 | U |
| 1157 Renzo · frame Frederik | D2754–55,2762 S2756–61 | Rumor 1185 to Thieves Cave, use small race or Shrink twice. Plant 5696, notify captain and report f2638. Betray thieves or lose witness. | 1246 · 4600/+50, alternate cash 150g, D2754.120 gives 300g with 6 | U. Compare reverse pickpocket vs ordinary transfer. |
| U21 Jason Guy · technological cycles | D1916 | Ask about wards at inn. Return after Vendigroth (21 tests story 19 and rumor 2159 not quelled). | line 142 quells 2159 and awards XP level 5 (1700) | U BR late control. |
| U22 Stennar · passport trail | D1966,1930 S1327 | Show matchbook to innkeepers, ask Razzia about forged passport. Compare missing crash items. | identity clue, no separate quest | U CS upstream NPC-006. |

### Stringy Pete, Vooriden, Tulla and outlying encounters · 10.27–31

| ID and objective | Resources | Activation and forks | Writes · award | Coverage and next fork |
|---|---|---|---|---|
| U23 Black Root · pirate map | D1097,1163 S2455,2178 | Buy Salty Seadrick drinks and steal map vs Teach's advice. Take rowboat to cove and find Pete. | location, dialogue vs crew combat | U. Branch before first attack. |
| 1054 Pete · restitution | D1110,1268,2940 S1969,2155 | Find treasure area 29 and return 5624/5625 including buckles to Williamsons, report or retain. Killing Molly risks C51. | 1246 · 6000/+50 | U. Compare earlier restitution. |
| 1055 Pete · restore altar | D1110,1269 S2154–55 | Pete's contract vs independent 1151, collect stone and account to Pete. Check which ledger Edwin closes. | 1246 · 6400/+50 | U. Do not presume both awards. |
| 1056 Pete · Scourge | D1110,1115 S1275,2155,2960 | Place weapon in furnace at Bangellian Deeps vs keep cursed weapon. Confirm crew release after final task. | 1246 · 6800/+100, ship for full set | U. Test different last job. |
| 1151 Vooriden · Edwin Wallows | D1269,1270 S2154,2944 | Meet Edwin independently, take Murgo or carry Torin Quarry stone alone, hand in 5621. | 1246 · 4600/+50, f2749/2435 F at 185 | U. Ordinary regional task, then test altar separately. |
| 1150 Tulla · Herzod Munk | D1909 S2607–16,2173 | Take coin 5695, solve Fa'al Kin's maze for student's chalice. Keep chalice vs claim promised scroll. | 1246 · 8500/0 | U TU. Student's final, not PC mastery. |
| 1142 Tulla · water purity | D1975,2343 S2137 | Eckes wants Albert's gem outside gates. Persuade, rob or kill, check hostility and return 5680. | 1246 · 3100/+10, possible R1045 | U TU. Keep separate from Water trial. |
| U24 Tarant · street toll | D2194,2209 | Encounter half-orc gang, compare race dialogue, pay 25g f2483 vs refuse and fight. | passage and hostility | U. Compare XRaces lines and second approach. |
| U25 Ancient Shipwreck · night dead | S2750 D2518 (consumer) | Area 60. Eight initially OFF skeletons 28460 with heartbeat 2750. Compare day/night and leaving before dawn. Three have two-way inventory links to 5693 at (31893,56991), (31883,56988) and (31886,56987). | kathorn crystals for U12 | U. Test switch, combat, loot and persistence across dawn. |

### Cross-region jobs, special encounters and follow-ups

| Key and origin | Resources | Activation and forks | Result | State and open checks |
|---|---|---|---|---|
| U26 Caladon · Maxim's rifle | D1923.300–301 S1923.2–11 | Compare before/after proof 1141 and rumor 2175. Offer loading mechanism 5678 and Clarington 2026 together vs one missing. | consumes parts for basic 6104 | **B** code only. Line 301 → −2 requires named destruction 126 at 3 and 7 for a correct exchange. Test atomic creation, repeat and reload. |
| U27 Tavern · Game of Wits | D1952,2017 S99 D1957,3100 | Accept 500g wager vs decline. Branch at each question, lose or finish, try again. | ±500g, local 17 | U. Distinguish from gambling 1108. |
| U28 Overland · orc bandits | D3007 S3006 | Start flag 2627, world encounter tables 50604–07/50803–06, level bands. Compare race, pay 200g vs resist. | avoidance, cost or combat | P a MAP-004 M104-R WM payment and reload. Check fight, group size, native resume. |
| U29 Overland · Bates bounty | D3009 S3008 | D1056 sets f2094 on 1039 payout. Tables 50008–09/50203–04. Persuasion 9 vs bluff failure including low INT. | evade vs fight hunters | U. Compare patron route and repeat spawns. |
| U30 Tarant · Schuyler family | D1059,1049,1054–55,1046 S1120 | Bluff James Kingsford for key vs rob or kill him. Confront Winston and Pelonious, silence or expose the necromancers, compare Magnus present and dead speakers. | rumors 2036–37, undead, 1011 lead, C11 | P n [both resolutions and spirit lead](#tarant-and-cumbria-native-routes). a NPC-003 population. Magnus betrayal open, MG. |
| U31 Overland · Molochean Hand | D3011 S3010 | D1324 f2626, tables 50002–07/50608–13 by level. Check Persuasion 9, f2030 recognition, f1085, amulets and Gideon truce. | escape vs assassin combat | P a MAP-004 M104-R WM persuasion and reload. Check hostility, post-TS eligibility and native travel resume. |

For U28, U29 and U31 use `rules/wmap_rnd.mes` and prototype attachment, e.g. basic 17307 → serialized 17327. [Travel regression](../src/content/world/inventory/casting/encounters.rs) also passed the dialogue/restart case in M125 and M137 logs. The [screenshots](MAP_UI.md#native-encounter-acceptance) described in MAP-004 concern vanilla. Treat the 2% Vorpal Bunny (50400) and generic fights as spawn checks. Keep Stillwater's particular transformation U16 separate.

### Companion jobs, recruitment and personal events

Every entry tests the original join or scripted party change, sufficient room vs full party, approval, dismissal and rejoin where allowed, waiting across travel, retained equipment, death and resurrection. No generic XP or journal reward assumed. Check party membership by identity, including summoned and compulsory followers, before and after reload. The DLG `jo` alternate line matters as much as the successful join. Check area predicates (`ia`) separately from plot flags. Escort records 1060, 1074 and 1078 remain with their givers. Dedicated resurrection dialogues are continuations. Compare good and evil Virgil as changes to an existing story.

Carter §03 supplies the roster and route leads. The DLG join survey also captures compulsory and replacement actors. See [party and written-item tests](../src/content/world/npc/tests.rs) for the Virgil and inn controls and [M146 movement](KNOWN_ISSUES.md#move-004--friendly-companions-obstruct-ordinary-movement) for VT, PA and VO. M146 has automated evidence. Native passage with waiting and moving followers remains open.

| Key and origin | Resources | Activation, forks and consequences | State and open checks |
|---|---|---|---|
| C01 Crash Site · Virgil | D1324,1715,1777,1780,1849 S1696 | First conversation, accept vs refuse. Ask directions, cave, shrine and exit. Check party identity, map knowledge and church reaction. | P n/a PARTY-001 M86-R CS/SH, travel, staff, resurrection. a M160 opening voice, refusal, reconsideration, INT, agent handoffs and map choices. n map reply accepted. Cave variants and NPC-005 church open. |
| C02 Shrouded Hills · Joachim's note | D1687 S1688,1691,1567 | Virgil crosses the room threshold, pickup sets f2302. Read entry 1080, record f1100 and rumor 2146. Virgil's opening sets f2301. | P n/a M161 JO/BS. Entry and note accepted. Automated first crossing, line 24, voice request, line 25 on reentry, solo, pending reload and double read. |
| C03 Tarant and Stillwater · Joachim | D1574,1697,2357,1699 S1698,1702 | Ask at telegraph office and follow message 5238, compare approach with Virgil absent and inn visit first. | U. Check f2307, possession and delayed speech. |
| C04 Caladon · Lawrence | D1708,1883,1078 | Visit brother's grave with Virgil. Allow private moment vs interrupt or leave. Check separation and return before T'sen-Ang. | U PA vicinity. Test event ordering against C05. |
| C05 T'sen-Ang → Caladon · Virgil leaves | D2019,1712,1842,1912,1863,1880–82 S2498,2034 | Leave after revelation. Follow to Sobbing Onion, witness fight, restore Virgil, meet Joachim. Compare good, surly, permanent loss, already dead and no PC resurrection. | U TS/PA are route controls. Later plot interjections alone cannot establish this sequence. |
| C06 Shrouded Hills · Sogg Mead Mug | D1644,2271 | Ask about his past. Recruitment needs CH9 and party space. Race 8 changes the insulting reply. | P n/a M161 recruitment accepted, refusal at 8 and join at 9 with Virgil, a departure PARTY-001 SH. |
| C07 Dernholm · Jayna Stiles | D2886–87 | Compare technological aptitude 10 vs ≤9 and hostile reaction. Test recruitment, learned manufacturing and transfer of crafted goods. | U DE. Compare Esquire with Raethrys. |
| C08 Dernholm · Vollinger | D1650–51,1905,2956,2273 S2106 | Inn, accept vs leave. Carry through area 47, meet Gideon with party vs alone. Test exposure, defection and truce. | P n join, a ammunition PARTY-001 DE/TS. Betrayal open. |
| C09 Black Root · Dante | D1013,1000 S1013,1015,1000 | Recruitment, eligibility and return to Praetor. | A M163 taxation encounter only. D2461 is resurrection dialogue. |
| C10 Tarant · Franklin Payne | D1677,1857,1855 S1167,2202 | Compare club before and after T'sen-Ang, accompany explorer vs decline, check story-specific newspaper and return. | U TS upstream. |
| C11 Tarant · Magnus | D1046,1828,1866–67,1868,2398,1869 S1918–19,2078 | Before Schuylers, etiquette and good vs evil. Betrayal at 1046.1004 can award R1075 F. Follow to Iron Clan with/without Loghaire, check f2462 and F. | P n/a MG M155/M158 opening and pre-join combat. M170 passed native acceptance for recruitment including D1046.194 refusal via D1868.12016 and eligible join via 198. M171 covers [404](DIALOGUE.md#follower-manufacturing-m171) after recruitment. DLG-009 etiquette, U30 intervention and 1156 open. |
| C12 Tarant · Gar | D1605,1079,1837 | Discuss tea, confront Parnell (Persuasion 8, race 7 branches). Free or abandon, compare actual join after f2270. F and +100 on release path. | P a meeting only MY. Verify reward and departure. |
| C13 Tarant · Chukka | D1058,1166,2395 | Compare CH17 and lower, living Bates' sponsorship after assignment vs betrayal. Recruit before loss of patron. | U BT. |
| C14 Tarant · Perriman Smythe | D1646,1506,1558,2265 | Return after Qintarra, compare Geoffrey present (party checks 6577/6591), choose whom to retain. | U FA upstream. |
| 1161 Tarant · Sebastian against Pollock | D2834.197–207,2835 | Willoughsby's measures in Boil. Accept vs defend gang R1003. Kill Pollock f2187 or arrive after death and seek recruitment. **124 · 6400/0**. | U. Fork before either boss dies, compare both dead. |
| 1162 Tarant · Sebastian against Maug | D2834.187–209,2835 | Rival route, including Pollock already dead. Compare R1002 hostility, Maug f2188 and joining after reward. **124 · 6400/0**. | U. Check exclusivity vs 1089–90. |
| C15 Ashbury · Dog | D1825,2911–12 | Intervene before dog is kicked to death. Compare delayed approach, full party, rail eligibility and boarding. | U TR only for travel. Save outside trigger. |
| C16 Ashbury · Geoffrey Tarellond-Ashe | D1358,1858,1860 | Work through undead investigation 1075. Compare evil PC, refusal, Torian and Perriman incompatibility. | U. Verify prior undead clearance. |
| C17 Isle · Thorvald | D1066,1158,2377 S2709 | Gain entry via 1044/U13. Persuasion and race branches from 1066.184. Compare spectacles, actual escort, waiting outside Wheel vs dismissal and R1053. | U IS/WH. Reaching clan does not prove escort. |
| C18 Wheel Clan · Loghaire | D1067,1071.270,1758,1839 | Learn Stone and Shape from son, compare INT and f1050. End exile (R1054 F and 1700 XP branch) vs R1072. Return after 1016 to recruit. | P n audience, a letter LG M125/M144. Check recruitment and C11. |
| C19 Qintarra · Jormund | D1381,3095 | Clear murder 1081 vs leave accused. Check local 11, freedom, invitation and refusal. | U FA. |
| C20 Bedokaan · Waromon | D1380,1645,2105,2277 | Negotiate with village after poachers vs treachery U17. Compare persuasion, chief alive, guide and follower. | U. |
| C21 Qintarra · Raven | D1074,1875–78,1874 | Return from T'sen-Ang. Compare Z'an in party (6426/6613 checks), sex and romance, Brodgar departure and reunion. | P n/a RV M158 dialogue presentation only. Join and romance open. |
| C22 T'sen-Ang · Z'an Al'urin | D1649,1886–89 | Seek dark elf on evil path. Avoid killing her during 1140. Compare allegiance, Raven and rejection. | U TS. |
| C23 Ancient Temple · Torian Kel | D1653,1661,1850,1879,2701,1844 S2539,2545,2548 | Talk to skeleton at 5065, bring Dragon Blood from pool 5066, restore body vs attack. Compare alignment and Bane. | P n M107 NPC-007 blocked then, current U/P1 reproduction. At (325,368) placed 28460 overrides KOS/mute. Separate faction from initial flag. |
| C24 Dernholm pits · Tollo Underhill | D1647,2275 S1648,3098 | Pursue pit route 1050. Compare evil acceptance and release vs leaving behind, check shame dialogue after escape. | U. |
| C25 Vooriden · Murgo | D1270 S2179,3068 | Accept hauling job 1151, test forced carrier with full roster vs moving stone without him. Check release on delivery. | U. |
| C26 Gateway · Weldo Rubin | D1077,3083 | After 1047 or friendly bypass compare reaction 60, persuasion, local 30 and joining vs directions alone. | U TU upstream route needed. |
| C27 Void · Arronax | D1116,2393 S1851 | Free or kill prisoner. Test restored identity, rejoin, 1030 and alternate allegiances at Kerghan. | U AR/KR. Assassination checkpoints alone do not prove recruitment. |
| C28 Void · Gorgoth | D1113,1129,2872 S1130,30283 | Offer carcass 5620 vs attack or leave. Check removal and survival through portal. | U VO/KR. |
| C29 Void · Kraka-Tur | D1114,2871 S2120,3096 | Invoke Bellerogrim's testament vs evil or charismatic approach, choose alliance or kill. | U KR. Test earlier lair visit. |
| C30 Void · Bane of Kree | D1115,1850,2394 | Check CH17, ancestral sword 2008, 5616 and Torian. Recruit vs kill, verify inventory against 1030. | U KR/KE. |

## 3. Skill and magickal college mastery

### Skill training · §04

Include ordinary training and relevant skill masteries in regional coverage. Preserve camera 5607, access to the Boil and Caladon, both knights, and the pre-negotiation council. Treat 1098 and 1141 as regional playtest dependencies even if not seeking the title. They count once here. The original census found no matching journal entries in its sample for these 17 IDs. T is the training index. Typical DLG guards pair `tr N 2` and `tr N -2` for exactly Expert and `sk N 18` for an effective skill of at least 18. Verify specific thresholds and persistence of rank 3 independently of journal completion. The earlier teacher in parentheses is one expert lead from Carter.

| ID, skill and origin | Resources | Activation and branching | Writes and award | State and open checks |
|---|---|---|---|---|
| 1004 T0 Bow · Caladon | D1008 S2117 | Kietzel after relocation U06 (Dernholm elite captain). Ruins of Szabo torch shots, last right, bring Ecclesiastes 2001 vs keep it. | 246 · 800/0, R1012 | U. Test ranged scenery, prior possession and death. |
| 1105 T1 Dodge · Stillwater | D1626,1672,1680 S1675–76 | Chambers' revenge, opening dodge at E20. | 12346 · 8500/−100, R1013 | P a M169, both turn-in orders, missing proof and refusal. |
| 1116 T1 Dodge · Stillwater | D1626,1672,1680 S1676 | Separate proof demand after the cure. D1626.263 accepts E18. | 1234 · 8500/−100, R1013 on training | P a M169, cure first while Stout lives. |
| 1114 T2 Melee · Dernholm | D1672,1680,1626 S1674,1710 | Stout's commission opens at E18. Quest completion precedes training. | 12346 · 8500/−50, R1014 | P n M169 negotiated return and mastery. a negotiated and coerced returns. |
| 1115 Druella · restore sight | D1680,1672,1626 S1675 | Stout gives 3603 on a willing return. | 12456 · 6400/+100, f2292, extra +100 F | P n M169 cure and reunion. a before or after Dodge and Roseborough reload. |
| 1097 T3 Throw · Black Root | D1497 S1501 | Clarissa Shalmo (Lianna). K'na Tha, thrown switches, return Azram's Star 2019 vs keep it and attack (179/181). | 12456 · 4600/0, R1015 on training | U RD. Test low INT and Clarissa's death. |
| 1153 T3 practice · Black Root | D1497 | Clarissa's remedial branch. Improve to 18, return with 1000g or remain short. | 24 · 1700/0, −1000g R1015 | U. Check practice after obtaining Star. |
| H01 T4 Backstab · Roseborough | D2853 | Dr Edmund Craig after Mr Black or Razzia. Skill 18, accept training vs refuse, survive subsequent attack. | rank, rumor 2166 | U. Check actual hostility and training retained. |
| 1094 T5 Pick Pocket · Tarant | D1512 S1474,1477,1743 | Find Sammie White in park after Poone or Mr Black. Run naked in town, compare clothed, witnesses, return to trainer. | 1246 · 6400/0, Pervert reputation risk | U. Check equipment trigger and reaction penalty. |
| 1110 T6 Prowling · Tarant | D1929,1618 S2243 | Mr Black's note, Mushroom Inn room 4 portrait, Mysterious Location, then Albert Leek at Caladon's Sobbing Onion. Compare direct approach, drink penalties, death. | 146 · 4600/0, ring of silence | U. No direct 2 required by inventory. |
| 1101 T7 Spot Traps · Tarant | D1625 | Fitzgerald after Herkemer or Vegard. Castle of S'nel N'fa, trapped route, K'an T'au and staff 2020. Bring staff before vs after offer. | 124 · 8500/0, surrender or retain staff | U. Check detection and escape hatch. |
| 1108 T8 Gambling · Tarant | D1620 S1742 | Rockharrow at Wellington (bartenders). Wagers v1019, win progression to local 7 then line 124. Compare losses and de Cesare before game. | 1246 · 4600/0, R1016, separate R1009/10 bets | U. Check counters and stakes, do not treat guide's approximate total as a guard. |
| 1106 T9 Haggle · Tarant | D1624 S1741 | Morat at Grant's (bartenders). Carry 10000g for 3, pay vs leave. Compare prior ring theft. | 12346 · 8500/0, −10000g, 2817 R1017 | U. Check single debit. |
| H02 T10 Heal · Qintarra | D1489 | Fawn after Gaylin. Skill 18 and alignment 400 vs Persuasion 16, refusal below threshold. | 2816, R1005, rumor 2170 | U FA. Check already stolen amulet. |
| 1098 T11 Persuasion · Tarant → Caladon | D1558,1565,1535–44,1639,1602 S2056,2171,2949,2952 | Willoughsby after Qintarra (Madam Lil). Persuasion 20, compare 1076. Dossier, Renard, podium, ten terms, lobbyists vs fair or Tarant-favorable pact. Death of king or patron. | 1246 · 8500/0, v1030, 0/7000/11000g, R1044 best, R1018 training | U PA. Check collapse, terms, ending and 1104. |
| 1141 T12 Repair · Caladon | D1923 S2136,2924 | Maxim (Mellin, Garret or junk dealer). Prove flight with crash camera 5607, compare direct evidence vs delayed return, proof without training vs master. | 1246 · 9900/+30, 5679 medical arachnid, 5253 plan, R1019 training | U CS upstream. Check missing camera, later U26 and ending. |
| 1113 T13 Firearms · Ashbury | D1655–56 S1658,1663,3090 | William Thorndop (Doc Roberts). Follow messenger. Save Mrs Rolland from gang before execution, compare seven kills v1031, hostage death and resurrection. Demand title vs compassion. | 1234 g6 u · 8500/+75, training −100 R1020 vs 2022 F and +100 branches | U. Check combat order, forced failure and restoration. |
| 1112 T14 Pick Locks · Roseborough | D1665–66 S1670 | Mrs Morgan after Garret or Adam Maxwell. Smuggle tools through Caladon police prison, sneak vs kill guards. Train with J.T. before he dies. | 1246 · 8500/−40, f2277 R1021 | U. Compare 1102 and 1121 exclusions. |
| 1099 T15 Disarm Traps · Caladon | D1510 S1517,2242,2249,2536 | McPherson after Thrayne Iron Heart. Enter house maze, survive traps, final door vs teleport, report back before trainer dies. | 12346 g3 · 4600/0, 2815 R1022 | U. Check PC/global progress separately. |

#### M169 branch matrix

**Native acceptance passed.** The maintainer confirmed Melee and Dodge
mastery, the rescue and cure, and the corrected Roseborough reunion.
The [native saves](SAVEGAMES.md#m169-reunion-retest) have 1114 and 1115
Completed with both Dodge jobs absent. Keep the 1105/1116 journal paths,
alternative hand-in orders and negative controls below as installed evidence.

The [trainer inventory](TRAINER_COVERAGE.md) and [save index](SAVEGAMES.md#m169-regional-training)
give the prerequisites. These results use the mounted English campaign.
Arcanum5 wins D1619, D1626, D1672 and D1680 over Arcanum3 and S2037
over Arcanum2. In particular the winning training rows explicitly add
R1013 or R1014. The death scripts and lair heartbeats are from Arcanum2.
Loose `rules/effect.mes` supplies 177 and 178. Use the module journal,
reward rules and PATCH1 overrides described above.

| Fork | Installed execution and resulting state |
|---|---|
| Stout before Chambers | D1672.3/14 asks about melee at A or E. E17 leads to .82, E18 to .81. Refusing .156 leaves 1114 Mentioned. Return .15,155,176 to accept and discover area 41. Without the Lady, .16,181 keeps Accepted. |
| Chambers before or after the commission | D1626.47 requires exactly E. His first attack uses .82 at 20 and .83 through 19. At 18, leave via .192 and return with 20. .127 leaves 1105 Mentioned, .143,135,130 accepts later. .152,159 leaves Accepted. The direct promise uses .125,135,130. |
| Rescue | Area 41 is on map 5000. S1710 reveals actors on 1114 Accepted and puts the Lady prone. S2713 counts deaths in v1074. At six it calls S1680.36, releasing her protection. S2826 also checks above six. Process queued dialogue calls before the next heartbeat, as the viewer does. The run killed all eleven S2713 actors before talking. |
| Refusal and death | D1680.196,213,225 leaves 1114 Accepted and botches the unknown 1115. No escort. Killing her runs S1674, sets f2290 and botches 1114. D1672.17 becomes available in place of delivery. |
| Bargain | D1680.4,38 and the duel story lead to .181 if pledged, or .182,188 if unpledged. .194,202,227 gives 1114 Achieved and R1074. S1680.10 uses forced follow without a capacity test and adds 178 (+2 BE, +2 CH, +5 Persuasion). Virgil stays. The same Lady arrives in Dernholm after reload. |
| Coercion | .196,215,455 costs 300 raw alignment. 1114 remains Accepted. D1672.18,192 takes the unwilling return, .239 completes and .241 leads to .244 Melee Master. Leaving via .245 keeps Stout alive and 1115 unknown. |
| Willing delivery | D1672.19,191 reaches .195 for 1114 Completed, 8500 XP, −50, 1115 Mentioned and the existing 3603. .197 reaches .200 for Melee Master and R1014. The escort ends and 178 and R1074 are removed. .203 starts a fight. .201 leaves him alive. |
| Death after the promise | S1676 sets f2291. For either Dodge quest at Mentioned or Accepted it tries to transfer the existing 5660, then sets Achieved. S3059 reveals the eyes on insertion. A full grid can leave hidden eyes on the body while the quest advances. Make room before the kill. |
| Death before the promise | D1672.3,81,97 then combat. Stout dies before Melee training and the eyes stay with him. D1626.99,337,340,344 accepts your word. Dodge M, Melee E, 1105 Mentioned and 1116 Completed. These two journal entries can coexist. |
| Both masters | After Stout dies D1680.374,382,387 accepts 1115. D1626.5,163,168 turns over 5660 for .170, 1105 Completed and Dodge Master. .173,199,204,207,212,221 delivers the cure. The two hand-ins give 8500 XP/−100 and 6400 XP/+200/+1 Fate respectively. 1116 stays unknown. |
| Cure before revenge | With 1105 untouched and Stout alive, .4,201,213,401,354,253 completes 1115 and accepts 1116. Melee is M, Dodge still E. D1672.13,253 starts combat. After the kill .315,263,272,221 completes 1116 with Dodge Master, leaving 1105 unknown. |
| Chambers killed first | S1675 sets f2286 and botches 1115 before it appears. D1672.153 reaches .208. At Persuasion 11 the response is .211, at 12 .210 proposes lying to Druella. .223,228,176 accepts 1114. The persuasive line is one way into the lie. D1680.39,121,143 sustain the deception through the bargain and 1114 Achieved. |
| Lost potion | Dropping 3603 before speaking removes .4 while .5 remains. Pick it up, give it to Virgil and use .4,199,204,207,212,223,163,168,171 to cure first and finish 1105. Chambers now holds both original item identities. |
| Full pack at delivery | With no other ground item, D1672.191 fails safely on .190. The hidden gift stays on Stout and no quest reward is paid. With an item at the PC's feet the junk pile receives the potion, S3059 reveals it and the handover succeeds. |
| Sight | D1626.207 or .201 calls S1626.10 to remove effect 177 originally applied by S2037. DX/PE recover from 1/1 to 17/14. D1626.211 sets f2292, takes 3603, completes 1115 and explicitly adds 100 alignment and one Fate Point over the journal award. |
| Reunion | Druella's departure is armed in Dernholm. Telling the cured Chambers she is waiting arms his own departure. Each script moves its owner independently. The [direct journey](#roseborough-reunion) tests both without a return to the barracks. |

These are semantic world tests. Travel uses the existing map arrival
helper and combat uses equipped weapon impacts with the death queue.
They do not measure native journey timing, real-time combat difficulty,
every countdown or the minimum kill count. Other Completed writes,
all low-intelligence variants and every cross-product of the two Dodge
ledgers remain outside this evidence.

##### Roseborough reunion

The two trips use ordinary Heartbeat slot 19. Neither has a timed
reunion callback. Neither is awarded by changing a training rank.

* **Druella.** D1680.387/388 accepts 1115 and transfers control to
  S1680.38–40. The potion refusal .383/385 also goes to .38, with
  Other Completed instead. These statements assign her day and night
  standpoints and replace her heartbeat with S3072. It moves her to
  (111957,96972) when the party is far enough away, then detaches.
  It does not test the cure. The separate S3073 on the refused,
  coerced and broken-pact controls does not order this trip.
* **Chambers.** D1626.212/216 requires 1114 Completed, f2290 clear
  (Druella alive) and f2291 set (Stout dead). S1626.19 and the .221
  farewell through S1626.15 set his standpoints and call S2037.10 to
  set heartbeat local 2. Once local 1 (blindness initialized) and
  local 2 are set, a pulse at distance ≥15 moves him to
  (111956,96974), subtracts one from v1062 and detaches. Their night
  standpoints are (111946,96971) and (111946,96973) respectively.
  S1680, S3072, S3073 and S1626 come from Arcanum2. The effective
  S2037 and the three dialogues come from Arcanum5.

**Original native finding.** On the maintainer's first direct journey only
Chambers was present. Approaching the barracks on a later trip let
Druella depart. Earlier automated play moved the PC to (79052,105592)
and advanced ten seconds in Dernholm before going to Stillwater.
That gave S3072 a local pulse. Even the old **Claim Dodge** and
**Both masters** checkpoints already contain the detached heartbeat.
The [revised route](../src/content/world/interaction/tests/trainers.rs)
leaves both departures pending until travel. [Native save replays](../src/content/world/interaction/tests/trainers/reunion.rs)
also cover the route where 1105 and 1116 are both unknown.

**Direct journey control.** The installed overland planner rejects
a single straight waypoint from this Stillwater save. The replay uses
Raethrys's learned Teleportation and previously discovered area 13.
This tests a direct journey without inferring how the maintainer
travelled. Matching the elapsed time between the two native saves
in Stillwater did not move Druella. The spell's destination picker
selected (112027,96883) from PATCH1's `mes/gamearea.mes`. Streaming
the residence by camera from there left her departure pending.
Positioning the PC at the residence activated it without loading the
barracks. The separate source control walked into range after panning
over Druella at all six zoom levels. The maintainer [accepted the corrected
reunion](SAVEGAMES.md#m169-reunion-retest). The [scheduling exception](SCR_COVERAGE.md#one-shot-departures)
is an intentional RS compatibility deviation. CE source and the scripts
show how a local pulse could be missed. Vanilla timing was not independently
verified.

### Tulla trials · 10.30

All 16 share one choice per PC. Each row gives the index for `sc N 5`, master, entry pair, issued item name, trial map, success flag and reputation. **B** applies to the shared admission and award paths. No individual dungeon completion was observed. Start from TU before committing. Speak while f2411 is clear, learn all five spells, test MA 29/30, local introduction and alternative lines. D1975.3/7 test Water separately from later MA checks (262, 416, 418), D1977 and D1979 have offers without local 1. Decline vs accept, verify f2411 and item, equip for S2699, finish the corresponding battle vs die or withdraw. S2698 sets f2615, tests the item, writes the matching flag and reputation, grants mastery at statement 33 + N and routes back to 5031. Check fatigue, return gear, refusal of a second college and reload. No normal quest ID. The Pelojian plates (1139) and Eckes' water job (1142) are independent.

| N | Tulla master and college | D/S | Item → map | Flag / reputation | State |
|---|---|---|---|---|---|
| 0 | Ve'Tura · Conveyance | 1970 | 2832 → 5042 | 2412 / 1026 | B |
| 1 | Cassandra Johanson · Divination | 1971 | 2833 → 5043 | 2413 / 1027 | B |
| 2 | Wel' K'ene · Air | 1972 | 2834 → 5044 | 2414 / 1028 | B |
| 3 | Addo Terrin · Earth | 1973 | 2835 → 5045 | 2415 / 1029 | B |
| 4 | Naph'Tha · Fire | 1974 | 2836 → 5046 | 2416 / 1030 | B |
| 5 | V'ed Eckes · Water | 1975 | 2837 → 5047 | 2417 / 1031 | B |
| 6 | Rys'Ard · Force | 1976 | 2838 → 5048 | 2418 / 1032 | B |
| 7 | Edgar Jerryl · Mental | 1977 | 2839 → 5049 | 2419 / 1033 | B |
| 8 | Liam Raymond · Meta | 1978 | 2840 → 5050 | 2420 / 1034 | B |
| 9 | S'Btin'ka · Morph | 1979 | 2841 → 5051 | 2421 / 1035 | B |
| 10 | Ferko Lydell · Nature | 1980 | 2842 → 5052 | 2422 / 1036 | B |
| 11 | D'Ary · Necromantic Black | 1981 | 2843 → 5053 | 2423 / 1037 | B |
| 12 | Bilko Gavin · Necromantic White | 1982 | 2844 → 5054 | 2424 / 1038 | B |
| 13 | Daemon Gardi · Phantasm | 1983 | 2845 → 5055 | 2425 / 1039 | B |
| 14 | Harold Sumner · Summoning | 1984 | 2846 → 5056 | 2426 / 1040 | B |
| 15 | S'yala · Temporal | 1985 | 2847 → 5057 | 2427 / 1041 | B |

**MAG-005.** The player reported missing offers at multiple masters. TU's `mastery quest` has 5 in Conveyance and Force, no mastery and neither commitment nor success flag. CE `DIALOG_COND_SC` reads `spell_college_level_get`. RS [condition parsing](../src/content/dialogue.rs) lacks this comparison. Its `sc` **effect** is an order. CE `SAT_GIVE_SPELL_MASTERY_IN_COLLEGE` calls `spell_mastery_set`. RS [script dispatch](../src/content/script.rs) lacks action 112. Reading an existing mastery for fatigue costs cannot grant it. These are code findings covering every award path, independent of which colleges the player attempted.

## 4. Ancient Gods, blessings, curses and altars

**G01 · Ancient Gods · U.** Aldous T. Buxington, Tarant University D2260, is an information source. Compare direct offerings before meeting him. No journal. Follow Carter §07, the installed `mes/gamebless.mes` and `gamecurse.mes` keys 10 × ID + 0/1/2 for description, effect and feedback, then `rules/effect.mes` 191–210. The columns give the offering name ID or type and the two SCRs for the offering and Use where applicable. These are steps of one chain. KK and FA are nearby, BR is a late approach. No complete offering or curse cycle was established. The existing `installed_written_altar_use_opens_authored_plaque` case targets Ter'el S2802 and only checks that the plaque opens. M119/M147 effect and Arbalah controls do not certify these altars.

| Step | Location and deity | SCR | Test input | Installed result |
|---|---|---|---|---|
| 1 | Falcon's Ache · Ter'el | 2140,2802 | Li'tani 5682 | B55 PE +1, Bow +4 |
| 2, 12 | Bedokaan · Makaal | 2141,2803 | Heartstone 5683, compare f2157 | B56 DX +1 |
| 3, 11 | Wheel Clan · Alberich | 2142,2804 | Lava rock 5685 | B57 ST +1 |
| 4 | Stillwater · Geshtianna | 2143,2805 | Passion root 3609 | B58 BE +1 |
| 5 | Vooriden · Halcyon | 2144,2806 | Olive branch 5686, compare before and after repair 1151 | B59 WP/PE +2, Heal/Spot Traps +4 |
| 6 | Torg's Altar 69 | 2145,2807 | Ruby 5684 | B60 CN +1 |
| 7, 14 | Bolo's Altar 71 | 2146,2808 | Ring, type check at 1–2. Compare mundane and magical | B61 Pick Pocket/Pick Locks +4 |
| 8, 13 | Kerlin's Altar 70 | 2147,2809 | Mnura coin 5691 | B62 Haggle/Persuasion +4 |
| 9 | Kree · Shakar | 2148,2810 | Bone weapon 2027, compare both guide examples by name | B63 Melee/Dodge +4 |
| 10 | Ancient Temple · Moorindal | 2149,2812 | Black diamond 5687 | B64 Backstab +8, Melee/Prowling +4, critical chance +10 |
| 15 | Gorgoth Pass · Kai'tan | 2150,2811 | Geode 5688 | B65 Persuasion +8, Haggle/Bow +4, CH/BE +1 |
| 16 | Vendigroth Ruins · Velorien | 2151,2191 | PC on platform after v1065 reaches 15. Lethal risk on early attempt | B66 HP/fatigue maxima +100, magic/damage resistance +30, DX +4, Melee/Pick Pocket/Persuasion/Firearms/Dodge +12 |

* **Success.** Save before each circle and the final tile. Test single offerings, wrong item, duplicate gift, reordered and repeated lesser gods, leaving with partial bonuses, then uninterrupted sequence. Inspect v1065, consumed/hidden offering, follow-up 2885, effect identity and persistence. S2190 entry points 13, 18 and 23 remove the corresponding lesser sets (55–58, 60–63, then 57/56/62/61). Final branch kills the PC, schedules S2191 (spell 64 then B66) and calls S2190.28 to strip 59/64/65. Test death handling before assuming resurrection completed.
* **Failure.** Test opposed pairs 55↔61, 56↔60, 57↔63, 58↔62 without and with the greater protection. Check for loss/reset and the opposite curse, e.g. giving to Bolo can yield C55 (PE −1 and Bow −4). Lesser curses reverse the corresponding lesser bonuses. Do not infer extra paths from C59/64–66 text alone. C52–54 are placeholders.
* **Regional effects.** Keep B67 on 1159, B52 CH +1 on 1065 vs C50 CH −2 (S1313), B53 BE +1 on 1095, B54 BE +2 CH +1 from Jewel of Hebe (S30010–11 equip/remove, 1140r) and C51 CN/ST/DX/BE −1 on Molly's death (S1969, 1054) in the active queue. Imineemee B50 and Sacred Chalice B51 have text but no independent award route established.

## Excluded and uncertain records

The normal log has **163 keys**. There are 162 in 1000–1164, with no 1147–49. These gaps are unrelated to the fence rumors of those numbers. One out-of-range entry plus nine in-range IDs are outside the working count. All are unverified as playable objectives. Values below are nominal only.

| ID | Evidence and disposition |
|---|---|
| 1 | Mrs Randolph's ancient tome, 800/0. Outside campaign range. S1517.3 uses temp **1** assigned **1099** at 0. No Randolph activation established. |
| 1023 | Learn about Arronax, 800/0. Story subject is active, no separate DLG/SCR journal path found. |
| 1028 | Travel to Ring of Brodgar, 800/0. Real travel under 1051/1027, no independent write found. |
| 1038 | Milly Fender's grandfather in Shrouded Hills, 800/+50. Text only in this survey. |
| 1045 | Explicitly marked duplicate, 800/0. Use 1043 for the pelt. |
| 1066 | Mynor's sewer plans, 1200/−10. D1305 has a bound check but 1067 receives the writes. Check effect of stale gate on dialogue. |
| 1088 | Explicitly removed in journal text, 4600/0. No missing third Boil route inferred. |
| 1102 | Morgan prison job, 8500/−20. No separate write, see 1112 with different adjustment. |
| 1121 | Possibly inaccessible Underground courier → Roseborough. D1737.16/22 gives 5664, S1738,1747,2246 and Mrs Morgan D1665 support delivery vs destruction, 12346 · 2200/0 and 250g. No reachable sender established. |
| 1124 | Possibly inaccessible Underground hot jewels → Adam Maxwell, Caladon. D1735.18/24 gives 5666, S1736,1740 and D1739 support 1246 · 2200/−10. Same sender problem. |

For the last two, the R1001 checks in the courier heartbeats warrant a membership test. No direct placed or inherited attachment or incoming literal script call establishing those offers was found in the surveyed resources. Check sector-bound or indirect activation before calling them cut. Likewise keep **rumor 1130** outside the 21 leads. Mr Black D1929.150 can accept 5674 (Low Dervish treasure, 350g and 800 XP), but the placed Tarant offer range starts at 1131. D1906 lacks a demonstrated speaker and the placed item found was near Caladon (1147r). A missing speaker, a stale comparison or a terminal story without a 4 (1030) is insufficient to label the original campaign broken.

**Location cross-check.** Use `mes/gamearea.mes` for atlas indices and `rules/maplist.mes` for map IDs. The main table also covers Carter 10.10 (Black Mountain Mines) and 10.32 (Void). Cross-check the Iron Clan entrance 57 and Place of Lost Voices 72 against 1093, Hardin's Pass 17 and Gorgoth Pass 18 as alternate approaches, Vollinger's meeting 47 against C08, Bellerogrim 48 against C29, and mysterious ruins 73 against 1047. On Thanatos read the camp book from landing 50 for Ashlag village 51 and land bridge 54, compare direct canopy travel to the shack 23 and Bogaroth 52. Record area discovery and loot separately.

S1616 marks area 38, S2122 marks 48, S2204 marks 57 and S2820 marks 72. S2514 is the Thanatos journal. For Dark Elf Camp 15 see M12 and for Ancient Shipwreck 60 see U25. Carter §06 also lists Ancient Ruins 14, Uncharted Cave 61, Strange Ceremony 63, Secret Village 64, Forbidden Pit 65, Wolf Cave 68, Strange Pond 74, Bog 75, Broken Cathedral 76, Old Lagoon 77, Ancient Maze 78, Cold Place 79, Small Camp 80, Small Pond 81, Old Blind Master's House and Fan Graveyard (D3053). These remain scouting leads for items, lore, unique combat and local triggers. For instance the scripted objects found at 63, 75, 76 and 79 include weapon effects. No additional independent assignment established. Exclude generic services, free-standing loot, ordinary combat spawns, individual training grades, greetings and ending slides from encounter counts.

## Coverage totals

These are **M159 audit units**, counted once by the first column of the tables. A formal unit is one journal ID. Distinct outcomes sharing that ID are branches. Alternate IDs remain separate even if mutually exclusive. Count one other unit for each distinct non-journal objective or consequential scene, each fence assignment and each college, and one for the entire divine sequence. The first table partitions the inventory. The second cuts across it. A checkpoint, an actor, a reward, and a walkthrough heading are never counting units in themselves.

**M168 recount.** [1083 and U05](#m168-hallaway-and-garret) moved to A from P and U respectively. [1000](#m163-praetors-taxes) moved from P to A on installed tests and then to N on player acceptance of the taxation chain and its alternative resolutions. The player reported results for the chain as a whole. Separate records for 1005–07 and C09 retain A based on their individual automated checks.

**M169 and 22 December.** The four [knight records](#m169-branch-matrix)
1105, 1116, 1114 and 1115 move from U to P. The [playtest](#tarant-and-cumbria-native-routes)
moves U10 and 1164 from U to P and 1040 from P to B. U30 remains P with
both resolutions played and companion variants still open.

**M172.** The factory defense returns 1040 from B to P. The alternative
routes remain open.

**M174.** [Native confirmation](#tarant-and-cumbria-native-routes) moves
1070 and 1164 from P to N. The separate 1072 encounter order stays U.
[Princess Aria](#m174-princess-aria), [Prince Auguste](#m174-prince-auguste)
and the [amulet return](#m174-amulet-return) (U19) now count as N.

**M175.** [The Riddlers](#m175-the-riddlers) (1009) moved from P to A
on installed replays and then to N on native acceptance. Liam's Workshop
and the summoning portal remain U.

| Primary scope | Formal | Other | Total | Native verified | Automated verified | All intended branches verified | Partially verified | Blocked | Untested |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Main campaign including alternatives | 33 | 12 | 45 | 1 | 0 | 0 | 36 | 0 | 8 |
| Regional side quests including Underground | 101 | 52 | 153 | 10 | 5 | 0 | 28 | 1 | 109 |
| Companion jobs and encounters | 2 | 30 | 32 | 0 | 1 | 0 | 9 | 0 | 22 |
| Skill mastery | 17 | 2 | 19 | 0 | 0 | 0 | 4 | 0 | 15 |
| Magickal college trials | 0 | 16 | 16 | 0 | 0 | 0 | 0 | 16 | 0 |
| Divine blessing and altar chain | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 1 |
| **Total** | **153** | **113** | **266** | **11** | **6** | **0** | **77** | **17** | **155** |

| Overlapping views | Total | Verified (N/A/FUL combined) | Partial | Blocked | Untested |
|---|---:|---:|---:|---:|---:|
| Formal journal candidates | 153 | 11 | 51 | 0 | 91 |
| All non-journal records | 113 | 6 | 26 | 17 | 64 |
| Significant unlogged main, regional and companion encounters including fence jobs | 94 | 6 | 26 | 1 | 61 |
| Same, excluding the 21 rumor assignments | 73 | 6 | 26 | 1 | 40 |
| **Active regional and companion queue** | **185** | **16** | **37** | **1** | **131** |

* Reconcile 153 by subtracting the ten exclusions from 163. These are the IDs with located writes and evidence of a campaign path after filtering. They include indirect writes and objectives like 1030 without a located completion write. No claim that all 153 can be completed in one campaign or even that every route works in UAP.
* Reconcile 113 with M01–12, U01–31, 1131r–1151r, C01–30, H01–02, 16 college rows and G01. The 19 skill records span 16 skills with extra Throw, Dodge and cure stages. G01 contains 12 altars, three circles and 16 ordered interactions. Counts of optional scenes depend on scope, especially recruitment, alternative encounters, unplaced offers and item-only secrets. This work list can grow with reachability evidence.
* M161 moved 1152 and C02 from B to P, and 1163, 1033 and 1035 from U to P. The eleven N records are M04, U04, U13, U19, 1000, 1001, 1002, 1003, 1009, 1070 and 1164. B covers the 16 college trials and U26.

## Checkpoint key

The historical sample below predates the [22 December slots](SAVEGAMES.md#tarant-and-cumbria-playtest).
That supplement gives full IDs, including two candidates whose names differ from the report.

Read-only review of 74 ordinary slot files and 451 fixture copies yielded 226 additional distinct archived slot IDs after deduplication. Use the embedded display names and IDs below, **prefixing each suffix with `0000000000000000`** for the complete 48-character slot. For example GH's mine save is `000000000000000018f1d25d8ea70edf000b5fe300000001`. Names can repeat or describe a later state. Prefer the preserved fixture for historical reproductions. Check character, quest, flags, time, inventory, followers and position first. No copies were imported or written. [Save locations, migration and fixture details](SAVEGAMES.md) · [M144 variants](KNOWN_ISSUES.md#m144-playtest-checkpoints)

L denotes the normal save store. Other numbers denote `regression-fixtures/m<number>-playtest` unless the folder name is given verbatim. WM adds three locally present generated scenarios outside those stores. The index lists 95 selected checkpoints. Multiple names and IDs align in order. The initial probes may already be after a one-shot decision.

| Key | Store | Exact name | Slot suffix |
|---|---|---|---|
| CS | L | crash site gnome corpse<br>crashshiteogre<br>b4enteringcrashsitecave | `18f13caf2d61e7cf0007c92400000000`<br>`18f13cb39a7904270007c92400000001`<br>`18f15f9b7ad38cd70008519000000000` |
| AB | L | getblessingfromarbalah | `18f15fc1ffda321a0008519000000001` |
| SH | L | weird<br>hero of shrouded hills again tech run | `18ec3beabaa49a37000224eb00000000`<br>`18ee6d42d10e6c13000a3ed000000000` |
| RI | 156 | riztezze test<br>riztezze test 02 | `18f1d2d179c7796c000b5fe300000006`<br>`18f1d301b9ff7f00000b5fe300000007` |
| JO | L | shrouded hills can't read virgils note<br>JoachimsNoteToVirgil | `18f1cdf8e1458cbf000b220d00000000`<br>`18f1ce0b24ba7175000b220d00000001` |
| BS | L | raethrysbank<br>esquireb4bank | `18f1661f429d74130008896500000000`<br>`18f1673f588eafd10008896500000004` |
| JB | 148 | M148 Pay Jacob | `18f16929df6894b20008ab1a00000009` |
| HO | 149 | M149 Hero and Doc<br>M149 Outlaw | `18f16e5ea1e7f44b0009044a00000007`<br>`18f16e63da0100ba0009044a00000009` |
| GH | 156<br>post-m156-evidence | ptone<br>nosarahtooneghost | `18f1d24ac7f66d0d000b5fe300000000`<br>`18f1d25d8ea70edf000b5fe300000001` |
| LU | 156 | payluka | `18f1d367528f57c2000b5fe30000000a` |
| LL | 144 | M144 Lloyd - full | `18f130ab7ce3d023000788b900000008` |
| GA | L | shrouded hills herbalist | `18f1ce36a79dafe3000b220d00000002` |
| WM | target/m104-acceptance | M104-R – Roadside robbers<br>M104-R – Molochean Hand<br>M104-R – Vendigroth spiders | `18ed8af4991079350004d5de00000001`<br>`18ed8aeb9bc4fdcf0004d5de00000000`<br>`18ed8afd18897c210004d5de00000002` |
| DE | L | Raethrys Telvanni in Dernholm<br>Praetor my man<br>praetor quest got | `18ed6485476d9d92000335eb00000000`<br>`18edac0bde69435a00053b5f00000000`<br>`18edac12445ed12b00053b5f00000001` |
| RD | L | ask away | `18eba67a566b9b0d0004ec7d00000000` |
| GG | L | blackroot, full inventory<br>strongbox quest, full inventory | `18f12f459037e61800077bb700000000`<br>`18f12f6202b2b97900077bb700000001` |
| MG | L<br>155 | magnus<br>M155 - Magnus before recruitment | `18f1c70fe6e8dd55000aeba700000000`<br>`18f1c9543525bf24000aff7900000005` |
| VT | L | virgil block door | `18f15b74b8cf1b310008217e00000001` |
| BT | L | bates?<br>killing bates<br>bates mage | `18ee6e6b9b963564000a473c00000001`<br>`18ee6ee5fb79e810000a473c00000002`<br>`18ee6f74ca0571bd000a473c00000004` |
| BM | L | bates killed bmm<br>bmm crazy dwarf | `18ef822ca0efca3100000cbd00000000`<br>`18ef8266ae788c0000000cbd00000001` |
| TR | L<br>post-m156-evidence | raethrysticket<br>trainticketsesquire | `18f1d428ae6e3249000b666300000000`<br>`18f1d386a205a148000b5fe30000000b` |
| KK | 155 | kree statue<br>kree altar | `18f1cbaff239b952000b1a9800000000`<br>`18f1cbc4ad7a8b37000b1a9800000001` |
| IS | L | norian full inventory | `18f13102d6767240000786f400000000` |
| IS | m123 | M123 - Tarant docks<br>pit fight<br>M123 - Ashbury docks | `18ef89bece97f12d00004fc300000001`<br>`18ef8bf0379c0c980000663100000000`<br>`18ef8cc1104f1d1e00006d7600000003` |
| PT | m124 | M124 - Gorrin at the pit entrance<br>M124 - Champion after five bouts | `18ef8f4b71d794f70000866500000001`<br>`18ef901d13ea0c2e0000910e00000004` |
| WH | m124 | generic shades beach<br>wheel clan entrance<br>pre wheel clan journey | `18ef935090c6d5f30000a86e00000000`<br>`18ef93da3de69b1e0000a86e00000001`<br>`18ef93e26f794c6b0000a86e00000002` |
| LG | 144 | loghaire | `18ef9b846dc83a0b0000e79b00000001` |
| MY | m126 | stillwater elf<br>cant loot pelt<br>no note<br>gaylin in srhouded hills missing | `18ef9bbd07af707a0000e79b00000002`<br>`18ef9bed30b123170000e79b00000004`<br>`18ef9c05e20e05030000e79b00000005`<br>`18ef9c47bfac8b4a0000eb9200000000` |
| MY | 126 | M126 - Gaylin hand-in<br>M126 - Museum purchase<br>M126 - Museum theft | `18efa3963f382b2400010f1e00000001`<br>`18efa3a5a270196400010f1e00000005`<br>`18efa3bec9f92f6700010f1e0000000c` |
| FA | 126 | meeting raven evil elf female<br>falcons ache | `18efa7ce7dd5407c000127cc00000000`<br>`18efa7fe93d23c35000127cc00000001` |
| RV | 158 | M158 - Raven - Silver Lady<br>M158 - Raven - Dark Elves<br>M158 - Hall of Records | `18f204b08cc02ca2000c29da00000003`<br>`18f204ba2cfce9c7000c29da00000006`<br>`18f204bbe65dc9ab000c29da00000008` |
| TS | 127 | tsenang<br>tsenangblacksquare<br>zanalurin npc<br>mingoradnoteraven | `18efadaff34a4faa000161c200000000`<br>`18efadd148d533d9000161c200000001`<br>`18efade014ee8178000161c200000002`<br>`18efae0cdfd77389000161c200000003` |
| PA | 128 | panariitemplecaladon<br>cantopentomb | `18efcbe36e01261b0001b56a00000001`<br>`18efcc106bf21b190001b56a00000002` |
| PA | 129 | M129 Hadrian asked for evidence<br>M129 Tomb entrance open<br>M129 Control - invited office | `18efd19d97fdb0690001d23800000001`<br>`18efd27f1d75dc070001dd3900000004`<br>`18efd2f4680158cc0001e25e0000000b` |
| NA | 129 | thanatos landbridge<br>nasrudin | `18efdf27a203899a00021bce00000000`<br>`18efdf5caf73b43b00021bce00000001` |
| TU | 130 | tulla | `18efe7ab1d867ce9000263de00000000` |
| TU | 131 | mastery quest<br>firedoesnotactivate | `18efedada1224bf000029b9c00000000`<br>`18efee65d061b48b00029b9c00000002` |
| PO | 133 | M133 - Before Pelojian ritual<br>M133 - Vendigroth Ruins revealed | `18eff7ae2a9f58f40002fb4300000001`<br>`18eff7b5482164190002fb430000000c` |
| BR | 133 | prevendigrothdevice<br>ringofbrodgar | `18effd0f4ce1170d0003131c00000000`<br>`18effd19d32082280003131c00000001` |
| VO | 133 | thevoid<br>voidportalsnotworking | `18effd1ec2362c5c0003131c00000002`<br>`18effd26f04568a30003131c00000003` |
| AR | 134 | releasingarronax | `18f01a06982ac5d60003889200000000` |
| AR | 140 | M140 - Arronax imprisoned<br>M140 - Arronax released | `18f07ac68b1325830005b0f200000004`<br>`18f07ac7a66cf6530005b0f200000006` |
| KE | 135 | M135 - Before Kerghan encounter | `18f01edd30db11a80003d5af00000000` |
| KE | 138 | M138 - Kerghan's Void Ring task<br>M138 - Shell with Vendigroth Device<br>M138 - Shell with Kryggird's Falchion | `18f03a26e8bd5988000497e300000003`<br>`18f03a642af38fae00049c0d00000005`<br>`18f03ac12fb842000004a14e00000003` |
| KR | 140 | talking with khergan after killing arronax<br>gorgoth<br>krakatur<br>baneofkree<br>kherganafterkillingthebanished | `18f0e0afdc0ddaaa0006828500000006`<br>`18f0e0d33edccc880006828500000007`<br>`18f0e0e2b9bf61660006828500000008`<br>`18f0e0edfaf2b09e0006828500000009`<br>`18f0e101f2edd9b8000682850000000a` |

## Regional testing order

This is the regional inventory. The [M170–M177 order](BACKLOG_TRIAGE.md#proposed-work-after-m169)
groups the next comparisons by dependency and preserves the later regions below.

**Regional scope.** Include ordinary trainers and associated skill
masteries as each region is covered. [M169](TRAINER_COVERAGE.md)
records the remaining service and mechanical checks. Keep the college
trials and Ancient Gods separate.

**Controls.** Use Raethrys for magick, spell-dependent shortcuts, evil alignment and the later campaign. Use Esquire for technology, firearms, crafting and the second route. Confirm the actual sheet in each slot. SH's tech run, LL and the first two BT saves are J.G. Landje controls. They cannot establish an Esquire replay. Record effective INT, CH, reaction, race, sex, aptitude, training, party, current hour and story state before a split. Keep unrelated variables fixed. No need to replay a whole campaign for each branch.

* Add a good, persuasive character where neither control qualifies, especially Magnus, Chukka and later idealistic followers. Use a focused INT ≤4 start for alternate log and responses, then an ordinary INT and a high INT comparison for deductions. A negative DLG intelligence field is a ceiling. Compare Persuasion just below and at the named gates.
* Use opposite-sex entries for Wellington, Lil, the women's camp and Raven, a small body or Shrink for 1157, and a half-orc or half-ogre for suspected race gates (Sogg, gangs, road). Use neutral aptitude for suspected threshold bugs. Branch a control for stealth/locks and the Underground. Reserve specialized Expert and five-spell sheets for §3.
* Start with a new slot **before** the event in the indicated column. Record a second slot after commitment but before report or timeout. Use the actual trigger, inspect both ledgers and the stated deltas, reload and repeat the final interaction. Compare absent, waiting and present companions where relevant. Check f, v, local flags and rumor state separately. Time notes identify windows or event ordering to test. No elapsed deadline is assumed where none is documented.

| Order and region | Start and build | Save before these forks and clocks | What to verify first |
|---|---|---|---|
| 1 · Crash Site, cave, Arbalah's House, Fahrkus | New games for both, CS/AB, then WM | Before Virgil, first corpse loot, entering cave, crossing shrine and taking sides. Visit house by day vs night. | U01/02, 1158/59, C01. NPC-006/009, WORLD-002, INV-005/006, SAVE-001. Check trigger order, amulet identity, map access and return. |
| 2a · Shrouded Hills town and mine | SH, GH, JO, RI, LL, GA. Esquire with Virgil, solo and low INT | Before entering inn room or taking note, first Use vs tile and 20s wait. Pre-Percival, pre-mine and pre-deed. Return to Lloyd before and after his timer. | **QUEST-031 first**, Q30 and DLG-012. Compare visibility, callbacks, deed ownership, reward capacity, Sogg CH9, Ristezze camera trade and temple witness. |
| 2b · Bank, power plant and bridge | BS/JB/HO, LU. Both, firearm drawn vs carried, persuasive and thieves' branch | Before entering bank or taking Doc/Jacob job. Fork overnight, pending 1308, Hero vs Outlaw. Before sabotage, before repair, before Owens or Lukan. | S1310 baseline, Doc vs teller vs Jacob, reputation replacement, theft alarm, key vs bluff vs killing. Keep 1058 available. Recheck Radcliffe at both ends and after leaving. |
| 3a · Cumbria, Dernholm | DE and incoming SH. Esquire for Jayna, Raethrys for Vollinger | Before Praetor, Gladys, Sarah and first Lianna conversation. Split 1072/1164 here. Keep later story ≥12 return. | Taxes, Dolan, deed, family ring, party cap, alignment, prior visits. Preserve living Auguste and the pre-pit route. |
| 3b · Black Root, Wolf Cave, Liam's Workshop | RD/GG, DE. Technologist, persuasive and half-orc comparison | Before Mayor, Dante, paying at inn, each riddle, portal destruction and journal reading. Compare newspaper before accepting. | All three dagger trades, pressure for taxes, hand-in space INV-007, XRiddlers, summoning cleanup, teacher moves. |
| 4a · Tarant, sewers, Elven Ruins | MG, VT, RV clerk, TR. Both, female/male, persuasive good PC and stealth | Before Schuylers, reading sealed mail, painting or crystal handoff, Lil's first offer, skull delivery and Wright interview. Keep corpses available. | DLG-009, NPC-003, Q05, MOVE-004. Check party obstruction, ghost speech, Gar's release, inventory space, telegram and note predicates. Revisit after Qintarra and T'sen-Ang. |
| 4b · Bates, factory, Black Mountain Mines and second Tarant | BT/BM, [raid and estate saves](SAVEGAMES.md#factory-and-mansion-checkpoints), both, solo vs party, lawful technological entry | Before audience, offer and factory clock. Compare before, during and after assigned hours. Split captain/Appleby, journal, death, prototype and tunnel. Later split Wheeler/Babcock and night departure. | Q32 raid, Q07, DLG-008 and COMBAT-010 separately. Verify property permission before aggression, Pillar paths, bounty, estate, Throgg outcomes and F. Leave diplomacy and assassination forks. |
| 4c · Underground, Kree and return to Caladon | LU before bridge lead, KK before violence, PA vicinity. Stealth/locks, nonmember control | Before R1001, finding plans, each clue, first Kree kill and fourth fence job in each city. Keep quest items before selling. | Check 1067/1107, perception and guards, rumor ranges/caps, item name collisions, stolen property and exactly one payment. Seek 1121/24 offers separately. |
| 4d · Boil | New pre-Malloy split from Tarant, both aptitudes | Save before joining either faction, liquor pickup, ambush and first boss death. Return after Willoughsby with neither, one or both bosses dead. | Muggs → Maug vs Tears → Pollock, rival access, clothing/weapon rewards, faction R1002–04, Sebastian 1161/62 independently. |
| 5 · Ashbury and docks | IS dock approach, TR if eligible. Both, evil and INT10 orator | Save **outside Dog's approach**, before cemetery gem, Theo's pigs, evening monument meeting and ship departure. Preserve hostage for later training. | Dog rescue on time vs delayed, Geoffrey, undead recurrence, crowd scripts, salvage and passage with party. Check generated stock and display names separately. |
| 6 · Isle of Despair, Shades Beach, Women's Camp | IS/PT/WH, both sexes, alternate Lianna history, followers waiting | Before first pit fight, surrender, book trade, moonshine, Cynthia release, Maximillian and boarding return ship. | Q11 historical escort failure, escort survival vs journal, INV-007, salvage choices, five bouts, Thorvald departure, report to Lianna. |
| 7 · Wheel, Stonecutter, Iron Clan | WH/LG, later PA. High INT, Magnus and Thorvald separately | Before entrance, son and father talks, Dredge bypass, spider death, spending mithril and final vault. Return with Loghaire after clan news. | Check 1042 resurrection, full-pack letter, lost lab, crafting, clue/drum order, companions and F. Hold ore for 1077. |
| 8 · Stillwater, Ruby Glade, passes | MY/GA. Both, lockpicker, Persuasion 8 | Before Myrth, stealing versus killing, cage release, giant scent and museum choice. Preserve town before evil order. | Test Cyrus survival, Brigitte's regional blessing, 1043 vs true giant, 1160 and both routes to Qintarra. Leave Chambers alive. |
| 9 · Qintarra, Falcon's Ache, Bedokaan, poachers | FA/RV. Persuasive good vs evil, solo vs party | Before trespassing, accusation, Swyft departure, chief's offer or selling village location. Compare direct travel with detours. | Nonlethal removal, follower actions, Jormund and Waromon eligibility, combat credit, hostility on return. |
| 10 · Caladon, sewers, Half Ogre Island, Pit of Fires | PA, RV, preserved camera/skulls, Virgil, spirit speaker and Esquire | Before night surveillance, attacking wolf, king, Sanders choice, killing Vincent, taking journal and returning to Tyron. | U26, living witnesses, transformations, equipped blade vs released demon, impostor and item consumption. Check C04 before elven return. |
| 11 · Roseborough, Thieves Cave, Razors Pointe, First Panarii Temple | PA/NA upstream, U01 items. Small or Shrink, persuasion, both royal branches | Before framing, photographing wyvern, handing over amulet and revealing tomb evidence. Retain the matchbook. | Check planted object owner, photograph targeting, Stennar clue, Auguste vs Praetor, Mannox and invited vs trespass access. |
| 12 · T'sen-Ang, Caladon and Dernholm return | TS, RV, PA. Vollinger/Virgil present vs absent, Raven vs Z'an | Before M'in Gorad, releasing half-ogres, Gideon, town exit and Sobbing Onion fight. Keep pre-massacre and pre-Tollo saves. | Good and evil sponsor branches, betrayal, departure timing, resurrection, conflicts and disappearance across maps. |
| 13 · Ports, Stringy Pete, Vooriden, quarry, Deeps, Thanatos | New pre-ship split, NA downstream. Rich, stealth and evil variants | Before ship acquisition, first pirate attack, Molly's fate, placing sword or stone and killing Nasrudin. | Check 1054–56 vs 1151, Murgo release, inventory weight, faction and voyage ownership. On land check book, canopy, Virgil interjection and Bogaroth. |
| 14 · Wilderness, Ancient Temple and Dragon Pool | New unvisited temple and WM. Evil recruitment vs neutral, travel solo | Before first sight of Torian, applying blood, entering passes, night wreck visit and overland interruptions. | NPC-007, faction hostility, transformation and travel persistence. Use excluded locations as discovery checks. Defer offerings. |
| 15 · Gateway, Dark Elf Camp, Tulla and Vendigroth | TU/PO/BR, WM. Both aptitudes, Weldo and solo | Before entering camp with f2088, spending part, admitting party, gem, student maze, committing to any college, midnight ritual and Device. | Compare M12 journal vs 1139. Check expulsion, cure for Wit, student vs PC trial, hostile guardian scripts, wards and unique items. |
| 16 · Brodgar and Void | BR/VO/AR/KR/KE, both sponsors, CH20 Persuasion20 vs combat | Before crossing, releasing or killing each exile, accepting Void Ring, choosing argument and entering shell. | Retention, competing allegiance, both finishers, endings and final ledger separately. Use accepted regressions as controls. |

## Blockers and first milestone

### Priorities for the active queue

**Native check · [Bates gate](KNOWN_ISSUES.md#lock-001--remaining-access-dependencies).**
After reporting the [factory defense](KNOWN_ISSUES.md#bates-factory),
enter, close the gate, save, reload and leave through the same gate.
Keep the historical comparisons below as regression controls.

| Priority and evidence | Scope of confirmed obstruction | Next discriminating check |
|---|---|---|
| 1 · P1 [QUEST-031](#quest-031-mine-audit) | Interaction and both mine returns accepted. | Check constant-alpha color under the pointer. |
| 2 · P2 [QUEST-030](KNOWN_ISSUES.md#quest-030-joachims-note-to-virgil) and DLG-012 | Written Use and repeated callbacks corrected. Natural follower movement reached the first voiced line. | Room entry and note accepted. |
| 3 · P2 S1310 | Reproduced three unavailable robbers, corrected activation order. Unchanged Doc test passes. | Defense and reward accepted. M149 teller acceptance stands. |
| 4 · P2 branch reports | Magnus DLG-009 failed at action 99 statement 42. Cynthia Q11 failed at S1353.12 action 81. Later generic handlers and successful greetings do not settle either path. | Reproduce exact etiquette reply and Lorria handoff with NPC identity and current attachment. Check Cynthia's destination even when 1074 already reads 4. |
| 5 · Shared code findings | U26's S1923 needs action 126. S2408 and S3090 need 119 for **unbotch** in 1042 and 1113. Follower area conditions such as D1358/1646/1649/1650 use `ia`, CE `area_of_object`, absent from RS condition dispatch. | Test actual guarded lines vs ordinary join, atomic item destruction and the two resurrection branches. No blanket follower or quest failure inferred. Defer MAG-005's two shared gaps to §3. |

**Reproduce before scheduling a correction.** P1 NPC-007 (M107), DLG-008 and COMBAT-010 need matched hostility, clock and gear checks. QUEST-007 did not recur on authorized entry. P2 QUEST-005 needs identified items and qualified events. NPC-006/009 have M160 corrections. SAVE-001 showed no duplication on fresh replay. Keep historical pending controls separate, especially M144 gifts, M145 loot, M146 movement, M147 blessing feedback and MAP-004 travel. Do not reopen M155–158 on the basis of pre-fix logs. [Current tracker](KNOWN_ISSUES.md) · [Regression history](BACKLOG_TRIAGE.md)

### M175 The Riddlers

**1009 · Native acceptance passed on 24 December 2026.** In this installation
`ArcanumXRiddlers.dat` supplies all three dialogues and scripts. The
[fixed original answers](QUESTS.md#installed-data-fixture) are only one
possible sequence. Each checkpoint saves the random stream before the
next question.

| M175 checkpoint | What to check |
|---|---|
| First Riddler | At the waterfront (70112,92211), choose 2 → 23. One of five questions leads to Accepted on success. |
| Second Riddler | At (70201,91992), choose 2 → 6. One of five questions leads to Achieved. Approaching before starting the game gives only a floating line. |
| Third Riddler | At (70170,91953), choose 2 → 6. One of six questions leads to Completed, 800 XP, unchanged alignment and the Winner of the Ancient Game reputation (1071). Speaker line 16 gives the original gem and sets f2730. Talking again after reload gives no second prize. |
| Riddlers prize | Right-click the [Mysterious Gem](KNOWN_ISSUES.md#m175-mysterious-gem) or drag it to the Use box. The gem disappears and one Naked Halfling appears nearby. Save and reload immediately. The same halfling still answers you and the gem stays consumed. |

The [installed tests](../src/content/world/interaction/tests/riddlers.rs)
select each question through the original script and try a correct and
an incorrect answer. Failure botches the quest without payment. The first
two Riddlers send you away. The third also starts combat. Killing the
first Riddler during the game runs S2176, sets f2731 and botches 1009.
The second attacks on contact after reload. In a separate replay, looting
the third Riddler and using the gem without winning triggers Quench Life.
The player dies and no halfling appears.

Run the ignored `installed_m175_riddlers_` tests with isolated copies of
[RD, **ask away**](#checkpoint-key) and [**blackroot, full inventory**](SAVEGAMES.md#m168-black-root-playtest).
Set `ARCANUM_M175_EXPORT=1` for the four checkpoints. The tests skip the
walk between speakers and use scripted deaths. The windowed
`installed_m175_gem_right_click` test uses the exported prize slot.

### M174 Princess Aria

**1001 · Native acceptance passed on 23 December 2026.** The maintainer
confirmed that speaking with Auguste in Caladon leaves Razors Pointe
unmarked. Exploring the coast revealed it in RS. In the **waypoint sector
blocked** save, area 59 is already known and 1001 is Accepted. The direct
world-map route from the Caladon side fails in both RS and vanilla.

**Approach from Cumbria.** The RS route planner accepted two legs from
Dernholm via **1330 W, 1560 S** to **1499 W, 1765 S**. A separate headless
check started at that coastal waypoint, walked to the wreck, recovered the
amulet and walked back to a sector where world travel was available.
The map clicks and the full trip remain untested in native play.

**Installed replay.** The truthful report and reload passed.
The [tests](../src/content/world/interaction/tests/aria.rs) start with a
copy of [M163 - Return to Praetor](SAVEGAMES.md#m163-praetor-playtest)
and use the original conversations, inventory transfer and quest scripts.
They skip travel between scenes and set the story prerequisite directly.

| Checkpoint | Observed result |
|---|---|
| Dernholm, after returning the taxes | Ask Praetor for another task (306). Story state 11 offers 411 and leaves 1001 Unknown. At 12, 412 gives Mentioned. Leave at 122, return via 309 → 121 → 124 → 127 → 131 and check Accepted and Caladon marked. Reply 310 is available before recovering the amulet. |
| Caladon castle | With Charisma set to 15 and three ranks invested in Persuasion, Auguste explains the Elizabeth Dane via 2 → 17 → 93 → 117 → 173 → 181 → 200 → 205 → 210. The quest stays Accepted. |
| Razors Pointe, area 59 | Take the amulet (prototype 8075, name 2802) from the container at (96366,113340). [InsertItem S1029](KNOWN_ISSUES.md#m174-princess-aria) advances 1001 to Achieved. Examining the amulet in the backpack runs S1028 and separately sets f2696 for Auguste. |
| Dernholm, report to Praetor | Reply 311 offers the truth (193) and the accusation (194). Choose 193 → 198 → 200. Praetor leaves the amulet with the player. After reload and 312 → 190, 1001 remains Completed and 1002 Unknown. The total gain is 800 XP, 250 gold and +200 raw alignment (+100 from the reply and +100 from completion). |

**Early discovery.** Before Praetor offers the quest, a character with
speech Intelligence 4 can take and examine the amulet without starting
1001. Return it to the container and take it again at 5 to reach Achieved
directly. Examination and journal progress are independent.

**Playtest.** Run the ignored `installed_m174_princess_aria` test with the M163
checkpoint in an isolated save store and `ARCANUM_M174_EXPORT=1` to
create four new slots. Use **M174 - Praetor offers Aria**, **M174 - Auguste
in Caladon**, **M174 - Razors Pointe** and **M174 - Report to Praetor**
for the rows above. Keep the report slot for the accusation and revenge
route (1002) and the separate [amulet return](#m174-amulet-return) (U19).

### M174 Prince Auguste

**1002 · Native acceptance passed on 24 December 2026.** The maintainer
confirmed the accusation and revenge route. The individual choices and
reload checks below come from the installed replays.

**Playtest.** Start the
[Auguste tests](../src/content/world/interaction/tests/aria/auguste.rs)
with the **M174 - Report to Praetor** slot from the [Aria replay](#m174-princess-aria).
Run the ignored `installed_m174_auguste_` tests in that isolated store with
`ARCANUM_M174_EXPORT=1` to create the other three checkpoints below.

| Checkpoint | Choices and observed result |
|---|---|
| Report to Praetor | Choose 311 → 194 to accuse Auguste. This completes 1001 for 800 XP. The accusation offsets the completion alignment gain and skips the 250 gold paid for the truth. Decline at 206 to leave 1002 Unknown or accept at 205 to start it. |
| Revenge accepted | Praetor asks for news at 207. Reply 208 → 178 leaves the job Accepted. Either 209 or 210 botches it without payment, including after reload. |
| Confront Auguste | At Caladon castle the prince has Dialogue 1005 and Dying 3101. Player weapon strikes trigger S3101 and move 1002 from Accepted to Achieved. The death and quest state survive reload. |
| Report vengeance | Praetor opens at 212. Reply 213 reaches 214, completing 1002 for 500 gold, 800 XP and −400 raw alignment. Leave at 215. Speaking again after reload gives no second reward. Confessing at 216 instead starts combat with Praetor and leaves the reward intact. |

If Praetor dies after Auguste but before payment, S2115 botches 1002.
Quest 1001 stays Completed and the player receives no bounty.

The replay skips travel between castles and uses combat impacts directly.
See [U19](#m174-amulet-return) for returning the amulet during revenge.

### M174 Amulet return

**U19 · Native acceptance passed on 24 December 2026.** The maintainer
confirmed the hand-in to Auguste. The alternate choices, rewards and
reload checks below come from the installed replays.

Examine Aria's amulet in the backpack
to set f2696. Auguste then offers the amulet topic on first meeting (19)
or on a later visit (40). If he previously told you about the Elizabeth
Dane, choose the news about the ship (38). Reporting the wreck at Razors
Pointe (148) puts Auguste into mourning. Only a party carrying the amulet
(name 2802) can offer it at 153. Choosing 154 keeps it and closes the
opportunity. On the next visit you can only offer condolences (5).

| M174 checkpoint | Observed result |
|---|---|
| Return Aria's amulet | Choose 3 → 38 → 148 → 153. Auguste takes the original amulet and gains +10 reaction. Reply 153 and the floating thanks at 156 each pay 500 gold, for 1,000 total. |
| Auguste in mourning | After reload Auguste still owns the amulet. Condolences pay nothing. XP, alignment and both quest states are unchanged. |
| Report without amulet | Praetor still offers the truth (193) and the accusation (194). Telling the truth completes 1001 and pays 250 gold. The amulet can also be returned after telling the truth. |
| Amulet during revenge | After accusing Auguste and accepting revenge, returning the amulet leaves 1002 Accepted. Killing him still advances it to Achieved. |

Asking for money for the news (150) pays separately. The replay covers
the 100-gold counteroffer after a failed demand, 200 gold at Haggle 10+
and 300 gold at Haggle 15+ followed by the hand-in for 1,300 total.

Run the ignored [`installed_m174_u19_` tests](../src/content/world/interaction/tests/aria/amulet.rs)
with isolated copies of [M163 - Return to Praetor](SAVEGAMES.md#m163-praetor-playtest)
and [M174 - Report to Praetor](#m174-princess-aria). Set
`ARCANUM_M174_EXPORT=1` to create the four slots above. The replays skip
travel, vary Haggle directly and use combat impacts for the revenge check.

### M168 Hallaway and Garret

[Playtest slots](SAVEGAMES.md#m168-black-root-playtest) · [Installed tests](../src/content/world/interaction/tests/strongbox.rs) · [M144 gift controls](../src/content/world/interaction/tests/gifts.rs)

**Native acceptance granted.** The maintainer accepted the Hallaway and
Garret gameplay observed on the tested campaign route. No individual
alternative or separate U05 outcome was identified. The census therefore
records route-level player evidence alongside the automated coverage of
1083 and retains automated coverage for U05.

**Effective UAP content.** Arcanum5 wins both dialogues over Arcanum3. D1726
changes wording only. D1727.84/89 now stop at CH 6, removing an overlap at 7.
Arcanum2 supplies S1725–27, 1729, 2109, 2391, 2429 and 2452. Module DAT
supplies the map and `rules/gamequest.mes` (1083 begins `10 10`). PATCH1 wins
the normal journal. Arcanum3 `rules/xp_quest.mes` level 10 is 3,100 XP.
CE `dialog.c` uses inclusive bounds, signed speech Intelligence and NPC
inventory followed by substitute stock for gifts. `quest.c` timestamps
advances and applies the raw +10 alignment and speaker adjustments.

**M167 baseline.** The installed M144 probe already passed the gift,
full-pack and trunk checks. A direct 145 return changed XP and alignment
but gave zero reaction instead of +10. Paid lodging already used working
bed scripts. M168 applies CE's reaction adjustment in the shared quest
write. Other rows describe coverage of existing paths. The final column
names automated tests and suggested player checks.

**Route key.** Numbers are resource lines. The ordinary speech options start
at IN 5. IN ≤4 has parallel, shorter exchanges, including 15/57/64/88/95/106
for acceptance. Classic labels both Accepted and Achieved as Accepted.

| Branch | Installed behavior and M167 comparison | Automated test suffix · suggested player check |
|---|---|---|
| Hallaway | Reaction ≥41 opens the 25g offer. At ≤40 the 35g offer has no work proposal. CH ≥11 or Melee ≥12 can instead win a +10 apology. The unconvincing threat and repeated insults can end in combat. | `greetings`, `rental` · compare the room offers |
| Assignment | Object via 61 or 120, then 87. 92 or 93/100 reaches 103 (Mentioned). 105 leaves it open, 9 returns, 104 accepts. 10 asks for patience. Unknown hides the job at Garret, Mentioned already enables it. | `rental`, `loss` · inspect journal after each step |
| Garret | More → 47/48 → 71/72 → 76–78. CH ≤6 rejects goodwill. CH 7–10 gives 80g (−10 reaction), 11–14 gives 50g (−5) and ≥15 gives the key free (+5). At effective alignment ≤−50, 85/87 → 178/179 → 185/186 costs 20 reaction and no gold. At ≥−49 the threat fails. 140 or 150 gold can settle hostile negotiations. | `bargains`, `social` · compare identical wording at different stats |
| Payment | 122/134/138 remember offers through locals 5/4/6. Repeat via 7/6/8. The 50/80/140/150g offers generally require that balance. 151/154/171/190 set f2325, request Achieved and give key 4420. Backing down at 180 after a credible threat can reach 117 even below CH 7. | `bargains` · check purse and keyring |
| Trunk | Key prototype 12080 matches lock 31, difficulty 40 at (70219,92106). Original box 5645 is loose prototype 15085, 4×3. S2109 on insert requests Achieved only from states 1–3. Taking it independently does not set f2325. | M144 `installed_garret_trunk_key`, M168 `return`, `early`, `cantrip`, `force`, `lock_and_breakage`, `smith_death` · free a rectangle and retry |
| Early possession | 94 at the first explanation incurs −10 reaction, hands over at 113 and botches. 114 starts combat. Asking for the job first allows normal return. | `early` · compare both answers |
| Death and breakage | S1725 on Hallaway's Dying event botches a known, unfinished job (states 1–3). Garret's death leaves it open and permits taking his key from the corpse. Destroying the trunk spills the intact box. Destroying the box itself after retrieval fires S2391 and botches the job without a completion award. | `greetings`, `smith_death`, `force`, `lock_and_breakage` · compare the journal and dropped contents |
| Handover | 11/24 tests party possession and states 1–3. 144 takes that instance before the explanation. 145/147 → 156 and 149 → 159 grant the suite. Admitting theft also works via 146/162/167/173. M167 omitted the +10 completion reaction. M168 totals are +10, +20 and +15 respectively. No gold refund. | `return`, `rpc_return` · inspect inventory and journal |
| Claiming a killing | 148 tests no death flag. Leaving via 186/191 completes without lodging, sets local 2. Threatening via 184/196 gets the suite too. Both net +5 reaction. | `return` · compare bed access |
| Rest | D1726.119 or .70/.126 resumes S1726 at statement 2. Attachment counter 9 selects v1051. The script sets expiry to current hours + 24 and recomputes local 10 on entry. Clean S2429 requires f2326 and either an unexpired rental or f2400. Dirty S2452 requires f2326 clear and unexpired time. S1729 is not the binding on these beds. 132/195 set both flags indefinitely. | `rental`, `return`, `installed_reload_m168` · use the actual bed, compare the town Wait selector |
| U05 | 49/53 asks about ancestry regardless of race. 57/58 leads to Gurney. Sympathy 63/65 adds 10 and 67 gives 2824. Dismissal 61/64 costs 5. 62/66 gives nothing. All set local 3. Exiting earlier at 59 leaves the topic open. No journal entry, XP or cash. | `loss`, `loss_full`, `half_orc`, `return` · compare the ground gift with direct delivery |

**Content limits.** The walkthrough's 50g is one outcome and buys a key.
Neither encounter uses Persuasion or Haggle to negotiate. Garret's 7/10
and Hallaway's 119/121 lack affordability tests on return. CE's dialogue action
does not check the gold transfer result. RS retains its existing atomic
rejection on insufficient funds. The agreement, key, quest and balances
stay unchanged on failure. The speaker's explicit effects and the new
quest reaction share a transaction. No campaign overrides were added.

**Identity checks.** The original key `2:d1835f281ac4724ead73b7511a6e6fcd`
goes onto the carried ring. The lock reports the ring as its match. With
no ring, M144 checks direct delivery and the full-pack ground fallback,
sector reactivation, reload and retry. The trunk
`2:3e7df55cb291614e8390ea78c33f277c` contains
`2:daff47216d1fb24a93b6bfe84a60969d`. Dropping it hides 11 until pickup.
The gauntlets `2:f68fa536a032cd47a4401f56f8c5ac99` follow the same
full-pack recovery path. Lockpicking and theft use the ordinary tools or
skill with Fate. The spell check teaches Unlocking Cantrip. Structural
damage, lethal attacks and the Dying event use the existing simulation
entry points. These tests establish consequences independently of aim,
combat tactics and the native interface.

**Stat controls.** Test the same choices at CH 6/7, 10/11 and 14/15. The
separate −50/−49 comparison removes background 61, whose effect caps
alignment at −200. The social controls retain it. Hallaway's parallel tests
cross reaction 40/41, Melee 11/12 and speech Intelligence 4/5. M162's
`prior_contacts_and_fee` and `controls` demonstrate a genuine Persuasion
gate in D1007. Effective 3 selects 122, 4 selects 121 with identical text.
For independent barter, open Garret's B: service and buy one Dread Armour
(`2:eeb42adf0f47244c96e8eb9d2095d444`). With CH 18, WP 21, reaction 32,
unchanged stock and no training, the displayed and charged prices agree.
Haggle 0 costs 4,275g and Haggle 20 costs 2,384g at both Persuasion 0 and
20. Each purchase starts from the same balances. The four builds all reach
the free offer at 151.

**Automated verification.** All 13 installed M168 campaign tests, the separate
reload and the socket handover passed. The socket test also loaded and
validated all 17 playtest slots. After leaving and returning to map 5000,
the paid bed still worked through hour 1303 and refused at 1304. The
earned bed still worked at 1328. Another conversation changed neither
reward nor ownership. The only other journal transition in the second
day came from the existing S1037 timer. The 24 historical controls cover
M144 gifts, M149 bank, barter, M162, M163, M165 inventory feedback, M166
local routes and M167 offscreen Vulkan overview.

### M163 Praetor's taxes

**Native acceptance passed.** The player extensively tested Praetor's taxation quest chain and its alternative resolutions and reported no further discrepancies.

**Installed UAP 2.0.2, headless.** The route details below come from CE, installed resources and [automated tests](../src/content/world/interaction/tests/praetor.rs). These include the newspaper timing comparisons and the six-death guard counter. The tests run real DLG turns, original actors and object transfers, travel and saves. They shorten walking by placing the PC near the next speaker. The two new [controls](SAVEGAMES.md#m163-praetor-playtest) are already inside map 5070. [M105](KNOWN_ISSUES.md#dlg-007--king-praetors-dialogue-entry-in-dernholm-castle) established native castle access.

Arcanum5.dat overrides D1000, 1009–13 from Arcanum3.dat and S1000/1027 from Arcanum2.dat. The latter supplies the other local handlers. Use the module's patched journal and the winning gamequest rows. On merged M162, refusing at D1000.40 and returning reached 93 with an unresolved `Q:1000`. That also removed the ordinary handover. CE `quest_parse`, `quest_dialog_line` and `sub_416C10` select the complete reply by player state. The same row can redirect again. CE DLG `in` and `ni` tests and the `in` action also search the follower list for positive names. Both fixes are shared.

**Audience and allegiance**

* S1000 checks Dante first, then spell and dress restrictions, Intelligence, later royal quests and reaction. Normal first/return pairs are 244/260 at ≤40, 1/93 at 41–60 and 279/283 above 60. The ordinary first offer (37 or 252) mentions 1000 and marks area 3. Refusal leaves Mentioned, 302 reopens it, 303 covers Accepted, 304 leads to 430 for Achieved, and after completion the nested 305 selects the next task. Story 12 changes the follow-up at 410. No race or Persuasion gate on acceptance. CH 15 adds banter. Speech IN ≤4 has its own 217/230 sequence.
* D1009.9 → 401 → 411 before the assignment produces no offer. Even with the original dagger, 4 requires 1005 Accepted or Achieved. Once 1000 is Accepted, the first tax inquiry (2, 403, 471 or 491) consumes local 1. D1009.40 explains the switch to Tarant and sets **v1001 = 1**. Probe guard effectiveness to reach 80, mentioning 1005. Accept at 81, defer and accept later at 3, or present the dagger already held at 84.
* The switch back to Cumbria is **f1000**. D1009.121/351 (dagger), 190 (diplomacy or unprotected mayor) and 260 (theft argument) also mark 1000 Achieved and set local 5. S2923 reads the result for later ending selection. No separate allegiance reputation award was observed. Returning the case to Praetor alone does not set this flag.

**Dagger and the two jobs**

| Route | Installed behavior |
|---|---|
| Buy | D1010.3 → 9 → 25 → 46 → 72 → 75. At 94 anyone with 300g can buy. Haggle ≥10 unlocks 200g, ≥15 unlocks 150g. Debits are 102/106/108. At 111 or 147 the speaker attempts three gifts named 5602 and one 2002. Only existing items can move. Both rows explicitly write 1005 Achieved. |
| Theft or violence | D'ak Taan's original dagger is name 2002, prototype 6071, ID `2:52e2ac871a3b68428c2e5247c9571d11`. Pick Pocket or kill and open his corpse. The object has no S1032 insert handler. If 1005 was Accepted it stays there until handover. S2174 on his death botches known unfinished jobs. |
| Statuette | D1010.79 → 62 → 66 mentions and accepts 1006, setting local 5. The Hedgewizard's chest `2:3131f92da277d4118f1d00a0cc6511c6` at 70287,92090 is the owner, with lock difficulty 60, key ID 0, and a separate magical Use trap S30000. Pick the lock and trigger Use, or break the chest and pick up 5604 (15118, `2:8f43015ad8b85540aee19cdaae9edadb`). No need to kill the wizard. D1011.15 offers a scroll for turning against the thieves, with D1010.134 leading to combat. |
| Poison | D1010.80 → 83 → 89 mentions and accepts 1007, setting local 6. Grunwalde offers 12 with Accepted and no sale or price lock. Infestation → rats → as big as orcs unlocks 100g, 75g at Haggle 10–14 or 50g at ≥15. Roaches fails and allows retry. Theft also works. Name 3611, prototype 10085, ID `2:9606bbfe4925f2408debb3ea9c72f741`. |
| Exchange | Neither object has its proposed S1024/1025 insert binding. The job stays Accepted. S1010 returns to 128. Local 5 plus 5604 permits 130, local 6 plus 3611 permits 129. Each takes the named object, completes only that job (+800 XP, −200 alignment), and enters 147. The other job is unavailable. Global completion leads to float 161 on repeat. Lines 135/136 allow switching to purchase without completing the job. |
| Mayor | 4 → 101 → 111 → 121 returns 2002 and requests taxes. CH ≥13 adds the equivalent 103 → 341 and 122 → 351 variants. 102 hands over the dagger **before** bargaining. Asking for taxes at 431 now pays 100g and refuses them. Haggle ≥13 at 432 pays 200g. Both cash options leave 1000 Accepted. No second dagger payment. Independent theft remains possible. All completed dagger returns pay +800 XP and +50 alignment. |

**Witnesses.** The chest notifies name 6619, the Hedgewizard. CE `skill.c` and `magictech.c` call `ai_notify_portal_container_guards` in `ai.c`. RS previously recorded these notices only. With the PC at 70288,92090 and wizard at 70286,92094 the silent pick succeeded unnoticed. With the wizard beside the PC it provoked him. Breaking the chest and Unlocking Cantrip were loud enough at his original position. Unlocking left the Use trap armed. In the forced entry test the player picked up the spilled item and moved on without simulating the ensuing fight.

**Conflicting obligations and loss.** The purchase gave all three original 5602 objects. A 299g offer failed without a debit. Returning with 300g after accepting the poison job bought the dagger and left 1007 Accepted. Early possession has a different result. D1010.90 → 171 → 147 exchanges poison before acceptance, marks the dagger Achieved and leaves 1007 **Mentioned**, without its reward. The parallel 67 sets local 9 but 172 tests malformed `l9 1`. CE returns false for an unknown condition. Choose the ordinary job instead. No attempt to reinterpret the typo.

Destroying each dropped item by busting and then destroying it left both ledgers Accepted and the named response unavailable. S1026/1020/1019 contain global botch writes for the dagger/statuette/poison but did not run on these objects. The case is independent of the dagger. A lost dagger still permits the theft ending.

**Late dagger.** Buy it during 1005, steal the case and complete 1000 without confronting the mayor. The mayor can still switch sides afterward at 4 → 103 → 341 → 111 → 122 → 351 → 131. His `re - 5` on 122 is a zero adjustment under CE's `atoi` rules. With the spaced sign supported, reaction remained unchanged. Only the dagger quest paid XP. The original case stayed with Praetor. No extra case or repeat payment appeared. If the mayor paid cash instead, his reconsideration path 23 → 420 offers refusal or combat.

**Newspaper and theft**

The exact check at D1009.33 is speech IN ≥5, **v1001 = 1 and possession of name 5201** at turn 30. The Dernholm paper at 79132,105620 is prototype 14084, written start 1090, ID `2:72456153a5542e4b9fb0e4cf1675f35f`. Other editions with a different name do not count. D1013.30 can establish knowledge before the inquiry, even before accepting the job. D1009.40 establishes it one turn too late. Meeting the mayor without opening 30 is safe. His low-reaction apology entries can lead to the same turn. There is no additional reaction or skill check on 33.

Both unread after acceptance and read before acceptance worked, including the paper in Virgil's inventory. Reading through ordinary Use opened the document and left v1001 unchanged. Rereading, reopening and returning across maps did not restore local 1. At 170 Persuasion ≥8 gets 172. Through 7, take **173 → 281** without a further check. Through 6 the similar 171 instead loses 10 reaction and ends the pitch. Success does not consume the paper or start 1005. These installed checks explain the apparent dependence on timing. There is no evidence for a mandatory reread or an area-reset workaround. No independent vanilla executable playthrough was performed.

The original tax case is 5601, prototype 15119, ID `2:c67c009364a85046b141d88c8a65336f`. S1027 marks known 1000 Achieved on insertion. Pick Pocket with Fate took the case from the living mayor (raw alignment −2 on Raethrys). A detected attempt closed theft, left the case with him, provoked him and did not immediately provoke every guard. D1009.12 costs 15 reaction, requires the case, at most Achieved and local 5 clear. Use 141 → 231 → 241 → 251 → 261 → 271 to change allegiance. Direct delivery skips this. Killing the mayor and looting his corpse also works, with S2118 botching unfinished 1005. No ordinary currency substitutes for the case.

Before the assignment, taking 5601 leaves 1000 Unknown under the UAP S1027 guard. The original Arcanum2.dat version checks for a PC recipient instead. The mayor's 12 argument can still move Unknown to Achieved. The first royal offer cannot downgrade that state. Reopening with Praetor then allows normal completion.

**The unprotected mayor.** D1009.10 (through Achieved) and 32 (at the first inquiry) require **v1003 exactly 6**. Only five distinct placed NPCs on map 5000 have S1018 on Dying, counting inherited attachments. Killing all five left 10 unavailable. S1018 counts deaths. Resurrecting one of the five and killing him again advanced 5 → 6. The test dispatched the deaths via the engine's Kill action, used the original Resurrect spell and never edited the counter. Line 10 → 201 → 191 yielded the case and Cumbria, then Praetor took it and paid normally. This establishes the script route independently of surviving combat or keeping the mayor friendly. At low Intelligence the separate 7 → 363 → 381 refers to 390 (f1000) but contains no transfer of 5601 and no Achieved action. The case still has to be obtained.

**Dante**

* S1013 checks local 30, follower status, local 4, reaction and f1003. First contact with speech IN ≥5 takes 2 → 11 at reaction ≤40 (sets 41) or 3 → 102 above 40. At 20, ask 24 even before the offer or 21 from Mentioned when v1001 and f1000 are clear. Either reaches 30. Once allied, 22 → 192 tells Dante the news. His unrelated resurrection dialogue D2461 is separate. S1016 reads later v1004 values. No S1017 was found in the installed script set. D1017 alone is not evidence of such a handler.
* Accepted allows 64 or 71. From Mentioned, 72 requires Persuasion ≥13 and accepts 1000. Through 12, 73 → 91 joins while 1000 stays Mentioned. From 30, 35 → 161 is also available from Mentioned, with no Persuasion gate. Declining at 163 enables a later request at 5 while Accepted. Leaving at 315 can allow 256 (Accepted, f1003 clear).
* CE `ai_check_follow` and the live packet give level 12, alignment 350, minimum reaction 16, PC level ≥11, effective alignment ≥−60 and a free follower slot for ordinary recruitment. Master Persuasion bypasses those checks. No explicit half-orc ban. The successful half-orc comparison changed race on a qualifying character. Sold Your Soul (background 61, effect 341) caps Raethrys at −200 alignment even when base alignment rises. Esquire starts below minimum level.
* S1000 checks for nearby follower 6408 with v1004 unset. S1015 can start the encounter on approach. At 350, 351 defends him, 352 starts combat. After 351, float 360 and a scheduled return to 370 lead back to the quest reply. With Dante active, 111 → 381 or 113 → 391 → 381 hands control to S1013.14. Line 330 sets local 30 and removes him. 331 calls back to Praetor at 400. No second bonus. UAP removes the base 75g from 111 and links 113 to 390, so the walkthrough's silent exit after bargaining is absent. Solo 110/112 require Dante absent from the active party.

* To keep him, ask him to wait in Black Root via 222 → 313. This excludes him from the court encounter. The full-party refusal, later successful recruitment, dismissal, re-recruitment and return to resume via 222 → 314 → 271 after solo completion all passed. In RS a rejected recruitment leaves the choice open and reports the cause. CE displays a refusal and a generic reply. Native refusal wording and presentation remain unverified.

**Handover**

For an ordinary delivery without bargaining, the totals below add the tested quest rewards and cash transactions from acceptance through the king's payment. Alignment is in raw save units (50 = 5 displayed points before caps). Separate combat XP and alignment, purchases of tools and other incidental expenses are excluded. The same reputation 1049 was present at the start, after theft and on the allied return. No dialogue on these success paths grants a new reputation.

| How the case arrived | Cumbria | Other quest results | XP | Raw alignment | Net gold |
|---|---|---|---:|---:|---:|
| Dagger bought at 300 / 200 / 150g | Yes | 1005 Completed | 1600 | +100 | −100 / 0 / +50 |
| Dagger stolen or looted | Yes | 1005 Completed | 1600 | +100 before theft or combat | +200 |
| Statuette or poison job completed | Yes | 1005 and one job Completed | 2400 | −100 before theft or combat | +200 less any price of poison |
| Editorial or six guard deaths | Yes | 1005 can stay Unknown | 800 | +50 | +200 |
| Stolen case, with or without confrontation | Only after convincing the mayor | No dagger quest required | 800 | +48 including −2 for theft | +200 |
| Mayor's corpse | No | Accepted 1005 botched | 800 | +50 before combat | +200 |

D1000.304 → 430 tests possession again. With the case, ≤49 reaction gives 431 (set 50), ≥50 gives 432 (+10). The actual item moves to Praetor, including from Virgil. D1000.109 completes 1000 once for **800 XP, +50 alignment and 200g**. Persuasion ≥8 adds 75g at 110 or 113. No extra fate point or reputation. Without the case, 435/436 at ≤41 provoke combat, 437/438 at ≥50 cost 10 reaction and allow recovery. The resource leaves a gap at 42–49. Repeated completed audiences pay nothing. A full pack can put a gift on the ground, so check possession before returning.

Low IN 234 → 239 takes the case and pays XP and alignment. Float 241 promises 100g but there is no gold action and the purse did not change. S2115 on Praetor's death botches known unfinished 1000, grants R1067 and sets f2686.

**Reaction below 20 is a genuinely different handover.** With 1000 Achieved, the bad-reaction bank resolves to 317 instead of 304. S1000.75 tests 500g and sends insufficient funds to 72 (hostility). Otherwise it deducts 500g, adjusts reaction and opens 109. The tested case remained in the pack while 1000 completed at a net loss of 300g before bargaining. The case had been obtained through Pick Pocket to reach Achieved. The script's legacy payment is not a way to buy quest progress with ordinary gold.

### M162 Gladys and the family ring

**1003 · Native acceptance passed.** The player verified peaceful reconciliation, monetary negotiation, pickpocketing, insulting Archibald, taking the ring by force and Gladys's rejection after learning of Archibald's death. Raethrys retained the expected alignment restriction from **Sold Your Soul**. The rewards below give raw alignment changes before background restrictions.

All 10 [installed regressions](../src/content/world/interaction/tests/gladys.rs) passed on M161 `a835d3e` without a production change. Carter's Dernholm walkthrough identifies the right people but omits two gates. Bernard may need a second greeting, and Archibald's identical attraction replies have opposite outcomes. See the [player checkpoints and exact responses](SAVEGAMES.md#m162-gladys-playtest).

**Evidence.** In UAP 2.0.2, Arcanum2.dat supplies SCR 1006, 1007, 2600, 2708 and 2116. Arcanum5.dat overrides D1006 and D1007 from Arcanum3.dat, which still supplies D2600. The earlier D1006.101 already transfers the ring before the price discussion, conflicting with 141's possession check and the refusal at 142. The winning 101 waits for 141 or 261. D1007.152 differs only in punctuation. These are archive differences. The installed files alone do not identify the patch author. No separate UAP-only Persuasion gate was found.

The original module's map 5000 and loose NPC prototypes identify Gladys (17101, 79110/105563), Archibald J. Sloane (17102, 79102/105640) and Bernard (27330, 79089/105639 in the MOB, 79106/105661 in these campaigns). Gladys gave her grandmother's ring to her son. He gave it to Bernard's sister when they became engaged. The plague killed the couple and Gladys's husband. Bernard says his father and Gladys have kept in touch through this supposed theft for ten years. Archibald owns the ring, name 2801, armor prototype 8074, original slot 5, instance `2:166f94af9e89bb44a8394d3b46b5ffb1`. Both PCs already have another 8074. Only the named heirloom counts.

**Conversation gates.** CE `dialog.c` functions `sub_414F50`, `sub_4150D0` and `sub_419260` explain signed Intelligence, inclusive comparisons and greeting overrides. The installed executable at 0x4151A9 calls 0x4C5EB0 with skill 11. The comparisons at 0x4156F4 and 0x415713 reject below the positive threshold or above the absolute negative threshold. This matches CE `basic_skill_level`, including effects and the Charisma cap. No Persuasion roll, alignment, aptitude, story, other quest, training or Archibald reaction test gates the offer.

| Step | Authored conditions and consequences |
|---|---|
| Gladys | Normal G greeting redirects to 160. Speech IN ≥5. D1006.20 mentions the quest. Asking when she last saw the ring sets local 0, and 92 reaches 180, setting f2620 and rumor 2212. Line 40 accepts via 191, 52 or 62. Leaving at 199 can retain Mentioned, with the lead. Accepting for no pay can precede the lead. Refusing at 39 or 59 costs 5 reaction and allows another request. Insults 12/53/61 set local 2, closing contact at 213 without writing Botched. |
| First confrontation | f2620 allows 11 or 71 after asking his name or challenging his tone, or 5 on a later visit with local 1 set and local 10 clear. D1007.60 sets f2618. Outrage 61 costs 5 reaction, threat 62 costs 10. Both lead to 80. Leave at 89. Neither forces surrender. Choosing 81 clears f2618 and starts combat. An earlier challenge at 3 → 72 also starts combat. No scripted summons of Bernard. Without the ring Gladys can hear the report at 166 before f2619 or the accusation at 167 once afterward. Neither advances the quest. No writer for f2622 in the surveyed path. |
| Bernard | With local 1 clear, reaction ≥41 allows 2. At ≤40 and CH ≤9, 4 targets reaction 41 and the work menu, so exit and reopen. CH ≥10 permits 3 targeting 50, then 41 or 42. Melee ≥12 also permits 5 at low reaction but 55 has no family question. After introduction use 8. Both 19 and 48 need f2618 with local 10 clear and consume that local. Only reaching D2600.100 via 91 sets f2619. His other job has no bearing on the ring. |
| Archibald again | S1007 checks f1001 first (thanks 162), then f2619 (opens 100), otherwise 1. Reply 121 requires effective Persuasion ≥4 and adds 5 reaction. Through 3, 122 costs 5, floats 130 and allows retry. CH ≥6 permits level 4. Use 21/33 or recover from 23 with 142/151. Both reach 40. Insults 22/32/152 start combat. The disparaging 123 and failed reassurance 141 end the conversation without the ring. |
| Voluntary transfer | 42 gives the ring freely. The fee request through Persuasion 7 takes 43 (−5 reaction), then 171 to apologize, 179 to set local 3 and return via 102, or 172 to fight. At ≥8 (CH ≥9), 41 offers 50g. Accept at 51, waive for +50 alignment at 52 or provoke combat at 53. Every voluntary transfer uses `in-2801` and sets f1001. CE skips the gift if it is already gone, so a prior thief can still reconcile without a duplicate. |
| Theft and violence | Pick Pocket with the PC's existing Fate Point gives critical access to worn equipment. CE `ai_timeevent_process` requests best gear on first heartbeat. RS prepares it on interaction. Opening the corpse unpacks gear. S2708 sets f2621 on Archibald's death, leaving the quest open. If f2618 survives, telling Bernard at 62 starts combat. Gladys's return conditions never check Bernard's survival. |
| Low IN and death | At speech IN ≤4 Gladys offers only the exit in her ordinary greeting. D1006.170 has no incoming link here. Archibald dismisses the PC at 4 and Bernard has a work inquiry at 7/18. The alternate journal text exists. S2116 tests player state and requests 6 unless Unknown. It is absent from Gladys's effective Dying attachment. Her death can strand Accepted. |

**Returning the ring.** D1006.165 (generic 6) needs at least Mentioned and possession. S1006 checks local 5, local 2 and Completed before starting normal dialogue. Repeated completed contact floats 150. CE `quest_state_set` makes terminal results irreversible. The module's `rules/gamequest.mes` and Arcanum3's `rules/xp_quest.mes` give 800 XP and +20 raw alignment on completion. Both successful returns add another +50. Combat XP, theft and killing adjustments are independent of these totals.

| Choice | Journal, ring and rewards |
|---|---|
| f1001 set, 102 → 130 | Give ring to Gladys, Completed, +25 explicit reaction (+35 with M168 completion), 800 XP and +70 alignment. Follow with 131 → 200 for f1002 and another 800 XP. Total 1,600 XP. The two flags and spoken invitation mark reconciliation. No meeting or move is scripted. |
| f1001 clear, 101 → 250 | Theft or death can be concealed. Hand over at 261 or ask for 50 at 260 and relent at 141. Both reach 110, Completed, +10 explicit reaction (+20 with M168 completion), 800 XP, +70 alignment. Gladys pays nothing. |
| Hold out at 142 | Botched, keep ring, no gold or XP, −50 alignment, −20 reaction, local 2 then 213 on repeat. |
| f1001 clear and f2621 set, confess at 103 | Botched, keep ring, no quest XP, gold or alignment change, −20 reaction, local 5 then 280 on repeat. |

**Automated evidence.** The tests shorten travel, run original dialogue and script dispatch, use player weapon impacts and the death queue, and check inventory transfers, local and global effects, journal time and repeated contact. Critical theft left alignment unchanged. Raethrys's kill cost 1 raw alignment before the return. The completed reconciliation survived a round trip from map 5000 to 5017 and a disk reload. The failed extortion also survived a disk reload. Four earlier controls passed for Lukan's bluff, toll and theft, Gaylin's amulet and worn armor theft. Equivalent insults and exits are mapped from the dialogue files. The original executable comparison was static.

### M161 Shrouded Hills branch matrix

The [installed tests](../src/content/world/interaction/tests/shrouded_hills.rs) use Esquire and Raethrys copies with short arrivals, original dialogue, script calls, inventory and persistent world state. See [native findings](#m161-native-findings) for accepted paths. Later regions supply only the named dependencies.

All 22 M161 installed tests passed. Of 21 historical controls, 20 passed on the first run, including the two previously failing Virgil and Doc tests. The Myrth corpse test stopped at an obsolete label assertion. After checking `mes/gamedesc.mes` and the M133 fallback, the corrected name, same GUID, prototype 8181 and transfer to the PC passed on rerun.

Portable tests passed in both configurations (353 default, 402 windowed). Formatting, strict all-target all-feature Clippy and both optimized Linux builds passed. The windowed tests did not launch a native game.

| Branch | Installed evidence and limits |
|---|---|
| 1152, 1163 | [Mine audit](#quest-031-mine-audit). The pre-offer control uses ptone beside Percival. Both hand-ins consume the same deed in isolated branches. Repeat contact floats D2636.250 or D2635.229 without another award. |
| C02 | Virgil must step on S1688 at x90233, y84207–11. First contact calls S1687.6, sets f2303 and requests v7_m.mp3. A later crossing before pickup gives the hint. S1691 sets f2302. S1567 changes attachee to the reader for the nearby name 6409 search. The callback keeps PC triggerer and Virgil owner, due after 160 game seconds. Rereading across a pending save produced a single opening. S1688.9 can open it independently after pickup. Tarant and Stillwater remain untouched. |
| U03 | S1330 needs an eligible heartbeat within four tiles while the PC is free. Esquire kept the ring, Raethrys sold it for 50g. Both set f2132 and f2312, only sale set f2311. S1707 crossing sets f2315 independently of bridge clearance. Both branches reached D1704, combat, the agent's death, original amulet and orders 1150, then reload with f2711. The test dispatched the placed tile event and used scripted death after verifying combat. S1744 sets f2314 for alternate S1706. No Virgil or worn amulet prerequisite appears in the tested approach or ambush paths. |
| 1032, 1033 | Existing Owens assignment, three deaths and single report remain the kill control. LU used D1041.5/384/389 before the offer. Paying 1000g or stealing key 4402 via Pick Pocket gave the key without clearance. M74-R verified opening the leaf through S30019 and traversing the changed collision edge. Bluff gave 200g, 800 XP, a key and one Fate Point. S1043.3 checks f1015 and withholds the walkthrough's extra point even after f1016. D1042 gives henchman chatter. Carter's half-ogre/Sogg advice concerns loot. Pre-Owens sabotage needed exactly three S1106 Bust callbacks, then Lukan gave the key, 1000 XP, −100 alignment and the Underground lead (2185). |
| 1034, 1058, 1035 | Destroying the controller busts the engine via S2020 and sets f1017. S2606 schedules S2605 for 180 real seconds. Death before the callback sets f2572 and suppresses f2573. Surviving Hervor produces D1039.515 and −10 alignment. Jongle's report awards 800 XP and −50 alignment, marks Dernholm and starts 1058. Dolan's packet 5623 returns for 70g and 800 XP. A separate copy gives Owens the original sprocket 5605 for 100g, 800 XP and +50 alignment. S1128 then routes to D170 and botches 1058. The 1035 completion and busted machine persist on reentry and reload. D1039.290 has no unbust write. |
| 1060, 1059, U04 | The unchanged daytime Doc test now reaches three Bowens, allied combat, axe 2011 and R1049. Night D285/286 sets the appointment. Raethrys exposed Jacob (+15 alignment, 1059 botched), chose the gun offer and lost Doc (f2640, 1060 botched). Low INT D1278.15 needs 250g but omits the debit and completes 1059. Preserve the ordinary timely debit, late f2115 with Accepted status, and M149 holdup award replacement as separate outcomes. |
| 1037, 1011 | Esquire's information branch paid 50g with the ring retained. A later sale transferred the same ring for 150g. Separate RI choices transferred only boot or camera to shop storage, gave 1200 XP, marked Tarant and opened 1011. The death control uses the chest map and receipt. Later investigation and Caladon camera use remain open. |
| 1036, 1160, C06 | Low INT Esquire picked up generated mine ore and handed that identity to Lloyd for 800 XP. D1140.125's compact `qu10361` does not imply a write to 1036. CE parses a single number followed by zero. D128/89 completes, S1192 sets f2069 after 150 real seconds, and D15 gives the dagger once. Reuse M144's floor fallback. M126 covers Myrth corpse → N'Tala, 1160 hand-in, +1000g, +1700 XP and areas 6/17. Sogg refused at effective CH8 and joined at CH9 with Virgil, then left and rejoined after a save round-trip. |

**Additional installed dialogue evidence.** These conditions were inspected separately from the played branches.

* William's D1329.33/34 switch on the passport flag 2130. Giving him the ring via 49 leads to 54 and 25g. Line 87 gives it without that payment. Lines 125–127 offer 55/60/65g by Haggle. Neither D1329 nor D1704 tests for Virgil or an amulet. D1704.53 can still take the ring at the bridge, with 86–88 leading to combat.
* Lukan's D1041.89 offers sabotage through status 1 of 1032. With 1032 Accepted, 88 instead leads to refusal at 127. A failed deception can raise the toll to 1100g at 280–281. Owens pays 25g on the low-INT route at D1039.350 versus 50g at 125. His sprocket offers span 50g at 373 to 130g at 284.
* Sogg's D1644.2–5 split at reaction 41. The race 8 insult at 19 and alternative at 18 both start combat. The CH9 responses use `jo 0 73` (ordinary join). The portable party test `waiting_retains_the_leader_and_rejoining_rechecks_available_capacity` verifies that the shared join path enforces the limit.

**Remaining comparisons.** S1706 after town death, the reported disabled line if identifiable, solo and amulet variations, an early deed, opposite bridge obligations and competing sheriff accusations remain open. Additional price permutations, the explosive delivery path, full overnight wait and non-axe reward collection have no new end-to-end result. Live Myrth theft, alternate ore sources, full-party Sogg and sustained follower approval remain partial. Keep daily newspaper rotation, restocking and follower equipment outside this region.

### M161 native findings

The player accepted Bessie's interaction, both mine returns and ore, Virgil's room reaction, Joachim's note and delayed conversation, William's tested encounters, physical bridge traversal, material destruction, engine sabotage, delivery and repair, Doc's defense and reward, Lloyd's reward and Sogg recruitment.

**Corrective follow-up accepted.** The player accepted Bessie's ordinary appearance, wandering and Molotov behavior, manual fast turn-based movement, control-box AP, Gaylin's offer and Expert Heal checks and Lukan's bluff. The follow-up left the authored Ristezze inquiries and Myrth's story gate in place. [Merged PR 168](https://github.com/xi-void/arcanum-rs/pull/168) records all native checks passed at `a835d3e`, closing the [hover and guard retests](SAVEGAMES.md#m161-final-native-retest). Both checks belong to partial records.

* **Hover.** The original placement was still pickable. The extra additive hover draw restored its colors. The installed control now picks Bessie, retains one RGB (0,0,0) layer at alpha 95 and activates f2577. An ordinary NPC still receives the additive pass.
* **Hervor.** The damage path already lacked CE's guard notification at M160. The [control-box replay](KNOWN_ISSUES.md#combat-targeting-and-loot) starts at reaction 85. Ordering a shot leaves reaction unchanged until impact. Warnings lower it to 65, 45, 25, 5 and −15. The fifth impact starts combat with 4 AP remaining, 1034 Accepted and f1017 clear. A direct bust provokes immediately and fires S2020 → S1107. The later accusation still depends on Hervor surviving until the callback.

**Comparison with accepted M160 `bb64dfa`.** No reported path demonstrated the loss of a working M160 interaction. The first M161 renderer change used the wrong light for a previously rejected blit. The correction separates that mode from spell translucency. Missing wander goals, radius target filtering, expert refusal lookup and the absence of a manual player turn predate M161. The control-box Bust change did not touch attack costs. See [the defect analysis](KNOWN_ISSUES.md#quest-031-bessie-toones-ghost) and [installed follow-up tests](../src/content/world/interaction/tests/shrouded_hills/followup.rs).

**Follow-up verification.** All 10 new installed checks and 28 regional and historical controls passed across runs. The first run passed 35. Two unchanged M160 tests needed their exit and passenger slots copied to the isolated store. M88-R's active-turn assertions passed, then its final destruction loop expected real-time repeats with fast TB still selected. The test now verifies one paid manual attack without repetition before explicitly selecting real time for destruction. All three passed on rerun.

The first corrective build passed 353 default and 402 windowed portable tests, formatting, strict Clippy for all targets and features, and both optimized Linux builds.

**Final correction checks.** All 17 focused and historical installed tests passed, including `installed_m161r_hover`, `installed_m161r_guard`, both S2605 outcomes, the M88-R attack sequence and the original control-box Bust test. The guard test restored the save after hits one and five, preserving damage, AP, reaction, hostility and quest state. Uncredited destruction still sets f1017 without provoking Hervor. Both portable suites passed again (353 default, 402 windowed), along with formatting and strict all-target, all-feature Clippy. The hover test inspects the draw list and picking.

* **Ristezze.** Both native saves entered D1040.1 with prior contact. Reply 3 opens 30. Response 32 requires ring 2804 and story ≤1. D367 already set story 1, rumor 2031, Tarant 21, lf11, 1037 Completed and 1011 Accepted. f2697 is clear. The `qb1037 3` exchange and `lf11 0` imprint tests fail. The explicit cycle is 32 → 102, 104 → 119, 121 → 108, 110 → 119. No writes or replacement calls occur on that path. The saves differ in lf4–6, so one still offers the town question at 120. Repeating then exiting via 113 preserved gold, XP and the ring. The separate camera, boot, information, sale and death routes remain the SH-003 controls.
* **Gaylin.** The M126 generator `g_e15f5beb_54bf_4531_82da_84da2bc623fc.mob` supplied the D2816 speaker. In `gaylinnoquestnotfound` reaction is 55, story 0 and the saved journal already records her request. Work replies 28/85/98 (speech INT ≥5) and 29/86/99 (≤4) require exactly Unknown. There is no reaction, prior contact, gender, race, aptitude, story or flag test on these replies. The fresh herbalist save took 28 → 116 → 120 → 128. Line 119 writes Mentioned. There is no Accepted write. Return 24/25 needs at least Mentioned and item name 2864.
* **Myrth.** Map 5000, original `2:a352f131aa49d2429f105dcc49bc47c1`, prototype 17132, D1076, both shifts (76072,48124). Initially OFF. Arcanum2.dat `scr/02516myrthhb.scr` reads story state, returns through 7, then toggles OFF and detaches at 8 or above. No time, teleport type or direct quest check. An isolated early arrival plus story 7 and 8 boundary checks exercised the heartbeat. The player's vanilla early absence agrees. No specific early debug-teleport save was found. The separate `stillwater elf` campaign already has Loghaire's D1071.301 entry for 1018 and story 8. Myrth was active before shortening the approach. His D1076 opens after reload.
* **N'Tala return.** The new first-contact test isolates the intervening story threshold and uses scripted death. Opening Myrth's corpse unpacks equipped amulet `2:564679491df971428ef88a697f9ea583`, prototype 8181. The PC transfers that exact object back to the same Gaylin via 24 → 130 → 135 → 140. D132 completes 1160, awards 1000g and 1700 XP. The story-8 question advances to 9 and D139 reveals areas 6 and 17. The Expert Heal refusal on this speaker was an independent resource error.
* **Lukan.** The existing qualified copy starts with both 1032 and 1033 Unknown. Low reaction first requires amends. The [visible sequence](SAVEGAMES.md#m161-native-follow-up) earned the key, 200g, 800 XP and one Fate Point. Both shifts changed to (90081,84168) and Lukan moved away. S30019 opened the initially closed gate on use. The open leaf, key, f1015 and reward survived reload with f1016 clear. The player accepted the peaceful route.

**Resource risks.** D1140.125 and D1481.181 contain compact `qu10361` and `qu10961` effect strings. Compare the selected line and CE token consumption with the well-formed alternatives before reporting an original data fault. Check thief detection separately from guard response, and forced death or resurrection separately from ordinary kill credit. No new original-game implementation failure was established by this survey alone.

### M160 Crash Site branch matrix

**M160 native acceptance passed.** The player accepted Preston and the linked quest outcomes, followed by the [four Classic corrections](SAVEGAMES.md#m160-follow-up). The first automated pass had 28 distinct installed tests including nine M160 scenarios. Portable tests passed 352 default and 401 windowed. Native evidence comes from the player.

**Follow-up results.** 42 distinct installed tests passed, including the Classic map response, both Brehgo reports and fresh-process Merik and blessed-death checks. One historical control reproduced [QUEST-030](KNOWN_ISSUES.md#quest-030-joachims-note-to-virgil) on written Use after all three Virgil captions passed. The portable suites again passed 352 default and 401 windowed tests. Formatting, strict all-target/all-feature Clippy and both optimized Linux builds passed. SHA-256 verified all 74 ordinary originals, 24 original playtest saves and 27 follow-up files. The 24 copies also matched byte for byte.

**SAVE-001 retest.** The previous passenger check missed the first drawable frame and used the wrong clock for its export. Three installed passenger tests and 16 controls passed after the correction, including M145 loot, both Arbalah death timings, saved fall animation, corpse inventory and overdue cleanup. The [replacement slot and two later player saves](SAVEGAMES.md#m160-merik-lifecycle) have separate SHA-256 evidence. These tests overlap the earlier set. No campaign coverage count changes.

The [opening and pass regressions](../src/content/world/interaction/tests/crash_site.rs) use fresh Raethrys and Esquire builds. The [linked quest regressions](../src/content/world/interaction/tests/arbalah.rs) use the original CS and AB campaigns in isolation. Short scene changes retain campaign state. Movement across local triggers, responses, inventory operations, player weapon impacts and Dying callbacks run through the game systems. Prepared arrivals and impacts omit long journeys and combat tactics. The [decision store](SAVEGAMES.md#m160-crash-site-decisions) separates native checks. M159's slot count and original read-only survey above predate this work.

| Scope | Installed RS evidence | Native evidence and remaining limits |
|---|---|---|
| C01 and 1010 opening | Movie 1 skip targets Game. Start at (92958,82592). S1100 invokes Virgil's opening, D1324.1 selects speech 01324/v1_m. Ring 2804, Accepted 1010 and f2129 precede recruitment. Esquire joins directly. Raethrys refuses and reconsiders at 235/236. INT 4 uses 221–230 and 237. Following survives reload and travel, with story still 0. | Prior party and presentation evidence retained. Mixer decodes speech. Continuous native movie handoff, sound and cave-specific questions remain outside the new automated observations. Later church and ring investigation remain open. |
| U01 passengers | NPC-006 failed during pose loading before the actor entered the draw and pick lists. TIG single-rotation semantics restore the actual MOB. Both items transfer individually in CS and together on a fresh start. Passport examination sets f2130 and prints D1327.1. The matchbook keeps name 5671 and GUID `2:870a0cfbc658ac40949f01c8e4c7dae1` in the same possession facts used by D1966.13. Isaac `2:39ebe998f113d4118f1d00e02920220c` (17088) carries camera 5607. Wilhemina `2:dd753c8fb655d4118f1d00a0cc6511c6` (17099) carries 5242. Use sets f2346, examine alone does not. Ring examination names Schuyler. After cave save/load and return, original owners stay empty for transferred items, with one each in the pack. | Four vanilla frames confirm the sprite, dead hover, two-item grid and descriptions. Native RS Preston accepted. U22 dialogue deferred. |
| U01 SAVE-001 | In-range S1781 was already stable. Merik Luggerton, prototype 17232, is 40 tiles away. First registration runs [S1787's one-shot choice](SCR_COVERAGE.md#m160-actor-location-and-vicinity). [Lifecycle regression](../src/content/world/interaction/tests/crash_site/passenger.rs) tracks one scripted death, empty loot, unchanged XP, immediate corpse ART, two round trips, both player return routes and expiry. The old checkpoint started its timer 15 hours early. | [Merik's return](SAVEGAMES.md#m160-merik-lifecycle) accepted. Player confirmed vanilla disappearance. Exact vanilla interval unmeasured. |
| U01 wreck | The installed map control finds blocking `small_plane_crashed.art`. Pilot `2:06775d283bbf764da47e36bbdbb06ba2` (17262) at (92913,82547) carries 8179/name 2807, GUID `2:fd68e454bade8849b23021ffd9f3b598`. [M145](../src/content/world/interaction/tests/crash_site_loot.rs) covers individual, bulk, full pack, reopening, S1341 and reload. With f1085 clear the eye description appears. A waiting Virgil stays behind across reload. Taking the amulet then resuming via 392/519 still gives the rumor-absent D1696.7 branch. S1695 requires Virgil crossing, D1696 ends with f2304. | Native pilot transfer and alternate rumor 2015 response open. INV-005 chest randomization remains separate. |
| U02 shrine | S1238 Examine sets f2128 and rumor 2012. Virgil stepping across S1778 starts D1777 independently. Replies 2/7 set f2348 and rumor 2127. | Native inscription visible. The missing ART 444 is in the deferred HUD audit. |
| U02 exit | See flag matrix below. [NPC-009](KNOWN_ISSUES.md) needed the CE AI range, action 95 and actor-event vicinity support. Travel unavailable inside town 2 becomes available in town 0. S1328 marks area 1 for the PC. Virgil crossing separately triggers f2380 and D1324.250 after the action 49/81 correction. Reload, select Crash Site in the atlas and apply its arrival. The same follower returns and re-crossing cannot revive the removed agent. | Hostile handoff, timed proximity and map choice accepted. Vanilla permits walking past. |
| 1158 | Cave S2768 raises the apparition under spell 216. D2789.3 hears the accusation. 23/35 accepts, 26/73/90 declines with Mentioned, 9 reconsiders. Arbalah’s account f2644 enables 5/143/164 at Brehgo. D182 gives f2647 and area 66. D183 leaves 1158 open, D185 botches it. D7/113/123 reports the death for 1,700 XP. D253/261 after betrayal gives −50 raw alignment, no XP and no reversal. Both set f2645 and end the spell. Recontact cannot pay twice. | Player accepted apparition, overhead plea, talk and both outcomes. Treasure dialogue and taunt at 19/201 remain open. |
| 1159 | Door permission tested at 06, 07, 21 and 22. D2786 marks the explanation, mentions and accepts the artifact task. M147 intimidation, D2792.61 bluff with Persuasion ≥4, failed bluff 62/98 then combat and corpse loot, and theft with one Pick Pocket Fate Point all yield the original 5697. Revealing the lie via 9/81 starts combat despite [missing line 179](DIALOGUE.md#absent-floating-replies). D2786.9 transfers the artifact for completion. Only 261 grants B67. Recontact and reload cannot duplicate it. See [the death matrix](QUESTS.md#arbalahs-blessing-and-death-in-the-installed-campaign). | Player accepted RS outcomes and confirmed no curse and blessing retention in vanilla. Preserve 67/670. Defer missing HUD icon. Nighttime forced entry and every reaction greeting were not exercised. |

**NPC-009 follow-up.** From Esquire's exit choice, D1714.5 → D1715.2/7/16 → D1714.33/36/41/46/51 reproduced D1714.1 during hostility. Virgil temporarily uses 1715 and returns to 1324. The corrected replay enters combat, restores hostile state after loading, allows D1780 after death and keeps the corpse on return. The slot named `hostile` is actually on the peaceful branch, with dialogue locals 1, 2 and 4 and f2323.

**Approach and bypass accepted.** The player confirmed in vanilla that a newly created elf with Dexterity 14 can walk past the Molochean Hand agent without triggering dialogue. In the [RS timed movement replay](../src/content/world/heartbeat/replay.rs), walking from the north triggered D1714 automatically with and without Virgil. With a different initial pulse phase, running passed the agent between checks, reaching (92964,82690) in town 0 with f2320 alone. Coming back from the south triggered speech automatically at two and three tiles respectively in the solo and party runs. S1717 samples distance ≤4, sets a fixed standpoint and never tests the amulet. Preserve timed proximity, free passage and travel eligibility independent of the four encounter flags.

**C01 and NPC-010.** The installed L: row 251 now appears alongside 252. Only 251 requests the map, once. S1328 requires Virgil to cross and guards the hint with f2380. Brehgo's S2789.9 floats line 1 over `2:589f66b481072f4480cba3ace5703c4a` with a six-second expiry and independent conversation. In `bregofloat`, walking back toward the entrance rearms f2672 via S2884. S2768 consumes it once on the next approach while f2645 is clear. No extra award or automatic conversation is attached to the plea.

| U02 event | f2320 | f2322 | f2323 | f2324 | Distinguishing state |
|---|---|---|---|---|---|
| Before S1716 | 0 | 0 | 0 | 0 | Agent `2:5f34ca2e741b5b469e702fb1c5aff1bf` off. Examining the shrine alone does not wake him. |
| Cross y82670, before greeting | 1 | 0 | 0 | 0 | S1717 wakes the placed actor 28 tiles away. Both standpoints lead to the pass. The four original CS/AB controls already have this flag pattern. Flags alone do not prove dialogue. |
| D1714.1 | 1 | 1 | 0 | 0 | Within four tiles. GET_LOCATION fixes both standpoints to the actor's current position. Local flag 1 records the first response. |
| Virgil speaks throughout | 1 | 1 | 1 | 0 | D1714 ↔ D1715, rumor 2177 and local 4. S1717 sends him back. S1724 destroys the departing agent at the exit. |
| Player takes over or speaks alone, then kills agent | 1 | 1 | 0 | 1 | INT 4 handoff and solo hunting lie both provoke hostility, f1045 and rumor 2176. S1728 records death. Nearby Virgil receives delayed D1780, f2349. Solo corpse yields the second 2807, `2:1e97ac78e379d4118f1d00a0cc6511c6`. |
