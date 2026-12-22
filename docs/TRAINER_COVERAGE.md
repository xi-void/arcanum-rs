# Regional skill training

M169 covers Dernholm (DE), Black Root (BR) and the two connected knights.
Use [the quest census](QUEST_COVERAGE.md#skill-training--04) for journal
states and other mastery leads. The local trainer guide `trainers.txt`
is a discovery aid. The installed English UAP campaign decides which
services exist. **M169 passed native acceptance.** The maintainer confirmed
regional training through Expert, Melee and Dodge mastery on the negotiated
rescue and cure route, and the corrected [reunion of Druella and Adkin
Chambers in Roseborough](SAVEGAMES.md#m169-reunion-retest). Individual
service permutations and alternative quest orders retain their automated
evidence. The [departure exception](SCR_COVERAGE.md#one-shot-departures)
is intentional. Independent vanilla timing remains unverified.

## How to read the inventory

D identifies the placed dialogue attachment and corresponding conversation
script. Numbers after a dot are example DLG responses. A is Apprentice,
E Expert and M Master. A generated A offer requires untrained effective
skill 1 or higher. The base quote is 100 gold at reaction 50. Below 50
the quote is twice 100 minus twice reaction. At and above 50 it is
120 minus the integer part of twice reaction divided by five. Haggle
is separate. ET redirects to the authored E quotation with A and skill
at least 9. An explicit DLG can impose additional requirements. Rank 3
requires E and at least 18 even if a particular route asks for more.

**Played** means a production transaction in an installed Rust test.
**Placed** means a matching original mobile and a service in its DLG.
It leaves the live approach, schedule, greeting and purchase open.
**Lead** means a reference outside this pass. Shared service coverage
does not establish the individual skill's mechanical benefit.

## Placed services

The census scans the original outdoor mobiles around both towns and
resolves prototypes through the mounted VFS. The numbers in parentheses
are prototype IDs. Shared scripts can have several appearances.

| Region and speaker | DLG / SCR | Training | Access and evidence |
|---|---|---|---|
| DE and BR ordinary guards (17098) | D1934.12/23/34/55 | A Dodge, Melee, Throwing, Spot Trap | Six DE, fourteen BR in the scan. Played in BR. Low reaction greeting .4 leads through .180. Asking for an Expert lead is separate. |
| DE Elite Bow Guards (17098) | D1933.12/18 | A Bow, Prowling | Three placed. Played both on one guard. |
| DE Elite Bow Captain (17098) | D1936.2/3/6/7 | E Bow, Prowling | Played. Reaction 41+ quotes 500 gold, through 40 quotes 600. |
| DE Dudley Crosston (17098) | D2852.14/20/25/40 | A Bow, Prowling, Backstab | Played Backstab. This named guard has his own list. |
| DE Lianna Pel Dar (17087) | D1907.49/64 | E Throwing | Played through the introductory questions and local flag 8. |
| DE Vollinger (17190) | D1650.52/62 | A Backstab, Pick Pocket, Prowling, Spot Trap | Played three after learning Prowling elsewhere. Before recruitment, ask about his profession. Party greeting .143, waiting and dismissed .281 have different responses. Virgil present can interject through S1651. |
| DE smith (17096) | D1824.3 | A Repair, Pick Locks, Disarm Traps | Played Repair. |
| DE Charles Dolan (17096) | D2111.3/28 | A Haggle | Played. First list has aptitude conditions. |
| Both towns, pub patrons (17102, 17168, 17212) | D1952.253/346 | A Gambling, Persuasion | Played Gambling in BR. Ask for news via .242. The random game-of-wits topic .245 exposes .253. |
| Both towns, pub maidens (17101, 17167) | D2017.252/364 | A Gambling, Persuasion, Pick Pocket | Played Pick Pocket in BR. Negative PC alignment (`na -1`). |
| Both towns, bartenders (17096, 17102, 17168) | D1961.6/7/17/18 | E Gambling, Haggle | Played both in BR. Compact signed training tests, 500 gold each. |
| Both towns, junk dealers (17228) | D1994.3/8 | A Haggle, Repair, Pick Locks, Disarm Traps. E Repair | Played A/E Repair in BR. E costs 500 gold. |
| BR Herkemer Oggdoddler (17098) | D1619.50/6 | E Dodge, Melee, Spot Trap, Firearms | Played. Listen to the war stories. Exactly A and 9+, 500 gold each. Haggle 11 opens .165 and a 300 gold price. Master referrals replace acquired offers. |
| BR Garret Almstead (17228) | D1727.28/40, .18/20 | A Repair, Pick Locks, Disarm Traps. E Repair, Pick Locks | Played all five before Hallaway. Open the questions menu for A. E is on the greeting at 500 gold. Low reaction 32 still permits service. |
| BR innkeeper (17096) | D1726.75/81 | A Haggle, Persuasion | Played Persuasion after Hallaway's introduction. |
| BR mayor (17088) | D1009.5/474/494 | A Persuasion | Placed. Quest 1005 completed and reaction 41+. |
| BR Grunwalde (17102) | D1012.18 | A Throwing, Heal | Played Heal. INT 5+. |
| BR magick shop (17161) | D1812.3/9/15 | A Heal, Backstab | Played Heal. |
| BR inventor (17096) | D1814.3/16/22 | A Repair, Disarm Traps, Firearms | Played Firearms. |
| BR herbalist (17161) | D1815.3/7 | A and E Heal | Played E for 500 gold. |
| BR rural merchant (17096) | D1817.3 | A Haggle | Played. |
| BR Dancing Needle tailor (17095) | D1993.3/9 | A Haggle, Persuasion | Played both. |
| DE Sir Garrick Stout | D1672.81, S1676 | M Melee | E and 18+. Played. Journal 1114 and dialogue training are distinct. |
| Stillwater Adkin Chambers | D1626.82, S1675/2037 | M Dodge | Played via 1105 and 1116. Initial test E and 20. Other DLG routes use 18. |

The guide varies between Hekmer and Herkemer. Follow the D1619 speaker.
The installed D1934 list does not give every evil guard Backstab or
Prowling. The guide's guild leads do not justify adding membership
checks or skills to that list. No separate regional gunsmith transaction
is inferred from the inventor. Kietzel Pierce (17154, D1008, death S2117)
and Clarissa Shalmo (17229, D1497, death S2866) are placed at the BR
inn. Both have mastery leads outside ordinary training.
The installed bartender's referrals use Rockhollow and Morat where
the trainer guide uses Rockharrow and Morant. The walkthrough attributes
the potion to Druella. D1672.195 takes it from Stout at the willing
handover. The Lady's later conversation advances the delivery quest.
The captain's D1936.31 calls the Bow Master Pearce. The Black Root
speaker file is named for Kietzel and the guide uses Pierce.

## What changed the offers

* **War stories.** D1619.35,70 opens the war conversation. Stay
  through .131 for a reaction increase and local flag 13. After .132
  use .50 or reopen via .6. An A8 character lacks the four E offers.
  At A12, 499 gold gives .164. With enough cash, buying Melee leaves
  Dodge available. A separate Haggle 12 character paid 300 each for
  all four. That discount is local to this conversation.
* **Bow captain.** D1936 uses different greetings at speech INT 4
  and 5. At reaction 40, 599 gold gave only the refusal and 600
  paid in full. At 41, the 500 gold offer lacks that explicit
  affordability check. Trying to pay with 499 rolled back the
  response, including inventory and script changes. With exactly
  500 the transaction succeeded. In both successful cases a second
  conversation omitted the purchased offer.
* **Smithy.** At reaction 32 each generated lesson costs 136. Garret's
  three A and two E lessons cost 1,408 together. The same menus and
  merchant stock were accessible with 1083 Accepted, after getting the
  key, after returning the box and after sympathy (+10), insult (−5)
  or neutral replies to Garret's personal story. With
  E Pick Locks, the existing Fate and tools control opened the owned
  trunk before assignment. Reaction stayed at 32 in that scene, 1083
  remained unknown until Hallaway's offer and his hand-in completed it.
  A successful unseen pick does not establish a witnessed result.
* **Social controls.** In the matched M168 smithy saves one Dread
  Armour (same ID and condition) bought and sold for 4,275/842 at
  Haggle 0, or 2,384/1,455 at 20. Persuasion 0 vs 20 left both pairs
  unchanged. With both at 20, opening the same trade at reaction 75
  gave 1,581/1,455. Setting the remaining purse to 17 capped the
  actual sale at 17. These characters were untrained. For a positive
  Persuasion gate use D1672.210 at 12 after Chambers dies, versus
  .211 through 11. The Gladys control remains independent.
* **Availability.** Placement includes original attachment and prototype
  inheritance. The pub maiden's game invitation had no training at
  effective alignment 0 and did offer it at −1. This disposable copy
  removed background 61, whose effect 341 caps alignment at −200.
  Placement does not imply access at every hour. Merchant closing,
  active hostility, every ancestry or guild combination and a live
  comparison at each duplicate placement remain unverified.

## Skill index and mechanical evidence

The last column reports measured behavior or leaves it open. Names in the
middle column are leads from the guides, including out-of-region masters.

| Index and discipline | Master lead | Mechanical evidence |
|---|---|---|
| 0 Bow | Kietzel Pierce | A/E acquisition. Combat comparison open. |
| 1 Dodge | Adkin Chambers | Critical dodge can turn the incoming strike into a critical failure at 0/10/50/100 percent across the four ranks. |
| 2 Melee | Sir Garrick Stout | A adds 5 weapon speed, no unarmed speed bonus. E ignores lighting. M suppresses ordinary attacker critical misses. |
| 3 Throwing | Clarissa Shalmo | A/E acquisition. Combat comparison open. |
| 4 Backstab | Edmund Craig, Roseborough | A acquisition. Damage comparison open. |
| 5 Pick Pocket | Sammie White, Tarant | A acquisition. Theft comparison open. |
| 6 Prowling | Albert Leeks, Caladon | A/E acquisition. Detection comparison open. |
| 7 Spot Trap | Frederick T. Fitzgerald, Tarant | A/E acquisition. Detection comparison open. |
| 8 Gambling | Gurin Rockharrow, Tarant | Wager comparison open. |
| 9 Haggle | J. M. Morant, Tarant | Effective skill changes buy and sell prices. Expert buy-list control in barter tests. |
| 10 Heal | Fawn, Qintarra | A/E acquisition and M156 Gaylin A control. Treatment comparison open. |
| 11 Persuasion | Edward Willoughsby, Caladon | A acquisition. Stout and M162 Gladys check skill separately. |
| 12 Repair | Hieronymous Maxim | A/E acquisition. Repair comparison open. The [Tarant dealer's paid service](KNOWN_ISSUES.md#trade-001--merchant-service-and-equipment-dependencies) is independent of skill training. |
| 13 Firearms | William Thorndop, Ashbury | Distinct M165 lighting behavior. |
| 14 Pick Locks | J.T. Morgan, Caladon | A/E acquisition. A Fate success does not measure a change in chance. |
| 15 Disarm Traps | Daniel McPherson, Caladon | A acquisition. Disarm comparison open. |

[Campaign tests](../src/content/world/interaction/tests/trainers.rs) use
the installed resources. [Strike controls](../src/content/world/inventory/combat/resolution.rs)
hold the roll and equipment fixed. [The checkpoint index](SAVEGAMES.md)
records deliberate changes to the characters.

The initial two portable M169 tests and 24 installed M169 tests passed across
focused runs. The installed reload checks read the saved character and
the skill label table in a new process. They compare equipped AP costs
and darkness at U8, A8, E20 and M20. The fixed-roll test isolates
training with the skill held constant. The 18 historical controls
include M91-R, M144, M156, M162–M168, barter and follower casting.
The initial M167 comparison used offscreen Vulkan. The [reunion
regressions](../src/content/world/interaction/tests/trainers/reunion.rs)
use the maintainer's saves in a separate store. They exercise player
distance, camera independence, travel and recovery.

Initial boundary checks passed for formatting, strict all-target and all-feature
Clippy, the default (384) and windowed (436) portable tests, both Linux
release builds and `git diff --check`. The integrity check matched
7,670 protected files, including both local guides, the install and the
pre-existing save and fixture files. The [playtest manifest](SAVEGAMES.md#replaying-the-installed-tests)
is separate.

**Reunion follow-up.** All 18 selected M169 installed tests passed,
including five reunion tests. Eleven historical checks covered NPC
movement and shifts, heartbeat dispatch, teleportation, party and
merchant persistence, streaming and M167 camera isolation. Both
portable suites passed (385 default, 437 windowed), as did formatting,
strict Clippy, both optimized Linux builds and the protected-file
checks. All 78 original slots and their isolated copies matched.

**Code audit, independent comparisons outstanding.** In RS, weapon
speed uses training in the weapon's skill. The explosive throwing
path also checks Expert reach. See [skills](../src/content/world/inventory/fate_skills.rs)
for the trained wagering limit, Pick Pocket size penalty and Heal
ceiling and failure protection. [Repair](../src/content/world/inventory/hotkeys.rs)
uses 10/5/1 percent maximum durability loss across U/A/E.
[Pick Locks](../src/content/world/inventory/use_action.rs) skips
lighting at E. [Traps](../src/content/world/inventory/traps.rs)
consults training for eligible attempts and rerolls. These code
paths are distinct from the installed acquisitions above.

## Ordinary leads for later regions

These are **guide leads**, without new M169 transactions. Check the
placed speakers and their scripts when visiting each region.

| Region | Leads from trainers.txt |
|---|---|
| Shrouded Hills | Halfling guard E Bow. Doc Roberts A/E Firearms and A Heal. Jongle Dunne A Heal. |
| Tarant | Thurston's tailor A Haggle. Poone E Pick Pocket. Mr. Black E Backstab, Prowling and Pick Pocket, check Underground membership. Madam Lil E Persuasion. Perriman Smythe E Heal. |
| Ashbury | Theo Brightstart A Prowling and E Throwing. Raymond Pierce A Repair. Fenwick E Persuasion. |
| Caladon | Elite guard and captain A/E Bow and captain E Prowling. Mr. Razzia E Backstab, Prowling and Pick Pocket, check Underground membership. Adam Maxwell A Pick Pocket and E Pick Locks and Disarm Traps. |
| Qintarra and Isle of Despair | Winde E Dodge and Gorrin E Melee respectively. |
| Wheel Clan | Vegard Molten Flow E Spot Trap and Thrayne Iron Heart E Disarm Traps. |
| Shared occupations | Wise women A Prowling. Check evil guards and Underground thieves for A thieving skills, gunsmiths for A Firearms and merchants for A Persuasion or Haggle. |
