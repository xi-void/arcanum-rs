# Arcanum-RS — Known Issues

M84-R developer commands passed milestone acceptance, including the original merchant and bridge payments, player-only combat protection and full-restart persistence. [Native verification](AGENT_WORKFLOW.md#gameplay-testing-commands)

## Triage

- **P0 — Critical:** crashes, data loss, duplication, corrupted state or unsafe persistence. Fix immediately.
- **P1 — Blocking:** defects that prevent ordinary gameplay or invalidate the current milestone. Fix before merging the affected milestone.
- **P2 — Compatibility:** nonblocking visual, behavioral or content discrepancies. Defer to the relevant subsystem or the Grand Compatibility Sweep unless a shared correction is already in scope.

Status: **Open**, **Needs reproduction**, **Deferred**, or **Resolved**. Keep reproduction steps, evidence and dependencies current. Do not mark an issue resolved without verifying the affected production path.

## Open issues

- **NPC activation and daily schedules (P2, open).** Some NPCs stood still until the player approached, then abruptly began wandering. Recheck the same actor from a distance and on approach at the same game time. Compare its activation radius, elapsed time while inactive and authored standpoints or daily schedule with CE. Original scheduled activities remain incomplete. The cause of the abrupt start is unconfirmed.
- **Shop doors stay open (P2, open).** The player reports that shop doors remain open indefinitely after use. In CE's `anim.c`, a non-sticky portal enters `AG_PEND_CLOSING_DOOR` after opening. The goal checks at 1,500 ms intervals and starts closing once turn-based combat is inactive and no living PC or NPC occupies the door tile. Check the affected shop portal's `OPF_STICKY` flag and those conditions before deciding the correction.
- **EQUIP-001 — Wearable equipment and remaining scripted items.** M109 restores head-slot and hand-slot equipment rejected by the reversible wield-script decoder. General helmet SCRs 30291/30292 directly add and remove effect 230 (PE −1). Chain Gloves and ordinary gauntlets use an unscaled attachment counter in 28014/28015 for effect 137 (Pick Pocket −1 per copy). Arcane Gauntlets use prototype bonuses without a wield pair. CE selects the slot from inventory ART coverage and checks race/size for torso armour. CE dispatches the item’s winning attachments with the wearer as triggerer.
  - **Native baseline, 3 December 2026.** The player's vanilla before/after screenshots at 14:35 show the Arcane Helmet in the pack and then in its head slot. Defense moves from 112 to 130. The tooltip shows AC 10 (+10), DR 12 (+8), PE −1 and 100% available power. The player confirmed an unchanged world sprite. In the Arcanum-RS captures at 14:38–14:39 the helmet has 95% available power, stays in the pack, and the HUD names an unsupported wield behavior in `Arcanum2.dat`, mount 4. The winning UAP prototype is 8287. CE's `item_equipped` changes the body ART for torso armour; Classic inventory draws the item's paperdoll ART in the head slot and retains the character image.
  - **Installed-data coverage.** All 19 head-slot and 15 hand-slot prototypes equip, show their worn icons and unequip with stable player body ART. Campaign tests exercise Nature’s Wrath Helm, the Helmet of Yzar’s Cost and Daniel McPherson’s named transfer of the Trapmaker Spectacles. Each uses its own instance attachments. Harm now reaches execution and charges the caster fatigue when targeting either Kree bandit from the original report (17107 and 17108, map 5000 near 40664,76964). The earlier Tarant messages still lack an actor/item pair.
  - **Ashen Robes · Native playtest.** The player stole the worn robes from an NPC and could equip them. The theft removed the robes from the NPC and visibly changed the NPC’s appearance. The robes appeared as generic armour and displayed none of the expected equipment statistics. Their effects on the wearer’s underlying statistics still need verification.
  - **Medallion of Beauty · Native-untested after M109.** The original report recorded no visible Beauty increase and did not record the wearer's aptitude. The player no longer has a suitable save and accepted automated coverage for this milestone. UAP prototype 8180 (complexity 40) uses SCRs 28012/28013, counters `[0, 2, 134, 0]` and effect 134 (`be +1`). Installed-data tests measure +1 BE at neutral aptitude, +2 at full power and zero at −100. They also cover a Dark Helm raising the available power of a subsequently worn medallion. Gloves of Dexterity use the same path for DX. The Classic sheet reads these effective attributes.
  - **Remaining exceptional hand equipment.** The campaign Baneful Gauntlets’ WieldOn schedules another script and changes a global flag. Equipping the pair remains blocked pending its timer and damage behavior. The installed Magnus fixture verifies +1 ST, +2 DX and +1 CN from his Iron Clan Gauntlets. Their quest-controlled transfers and critical hits need separate verification. Unsupported wield pairs report both virtual script paths.
  - **Post-fix native playtest.** The player confirmed helmet equipping and replacement, glove compatibility and equipped visual behavior. All equipment interactions they tested worked as intended.
  - The system-wide equipment-effect audit is tracked under [CHAR-001](#char-001--equipment-scripts-and-conditional-background-effects). Blocked casts and equip actions retain their P1 priority under EQUIP-001.
- **M79 character sheet (P2, open).** The Classic sheet omits the player’s name.
- Classic **Options → Video → Floating Combat Text** controls damage numbers and combat captions. See [COMBAT-001](#combat-001--remaining-combat-compatibility) for the vanilla comparison and outstanding native checks.
- **Audio output (P2, Needs reproduction).** One native Linux session repeatedly logged an ALSA `poll() returned POLLERR` after combat. The log reached 75 MiB before clean exit. A fresh launch completed the same gameplay checks. The device condition and recovery path need reproduction.

### PARTY-001 — Follower compatibility

- **Resolved in native play.** Original dialogue can establish and release an NPC's leader, including a waiting follower who resumes or leaves. Virgil followed from the Crash Site through the cave and overland to Shrouded Hills. His atlas instructions now discover the intended destinations. His staff retained its identity through removal, return and travel. Sogg’s own greeting override and Charisma branches work in the inn. In a saved-state replay his original AI packet made him leave when his reaction fell below its threshold. Vollinger joined through his original Dernholm dialogue.
- **Resolved in combat replays.** Recruited actors use the encounter scheduler, original AI packet and learned spells. Virgil used Minor Healing and earned kill credit in all three modes. Vollinger expended ammunition. Casting the original Resurrection spell on Virgil restored the same actor and party portrait. A summoned Familiar accompanied its caster through the cave exit, survived restart, fought and gained a level when its caster leveled.
- **P2, open.** Follower casting handles direct and callback vital effects. Tactical selection of maintained buffs, projectile spells and inventory spell devices needs broader caster support. Complex quest-specific SCR actions, interjections involving a second dialogue speaker and unsupported equipment scripts retain their interpreter diagnostics.

### PARTY-002 — Follower gait repeatedly stops and restarts

- **P2 · Open.** During ordinary following, the player sees the follower’s movement animation repeatedly stop and restart.
- **Reproduce.** Recruit Virgil at the Crash Site. Outside combat, click a distant point on clear ground once. Watch his gait while he is still closing the distance, then let him catch up.
- **Expected.** The walk or run cycle continues across tile boundaries while the follower is moving. It settles to idle when the follower stops within formation range.
- **Investigate.** Compare movement orders and path replanning with actor velocity and animation frame progression at each visible pause.

### PARTY-003 — Classic follower equipment paperdoll

- **M100.1 · Equipment inspection confirmed in native play.** The follower Inventory order opens the carried-items grid. The two Classic tabs switch between the grid and nine worn slots. Installed-data checks open the follower panel through that order and verify the same weapon identity at two viewport sizes. In the post-M105 playtest the player used Virgil’s paperdoll to confirm which armour he wore.
- **Remaining visual checks.** Check the portrait, slot artwork, hover text and alignment at the usual HUD scale.

### PARTY-004 — Virgil’s world sprite does not reflect equipped Dread Armour

- **P2 · Open.** In the post-M105 native playtest, Virgil equipped weapons and armour transferred to his inventory. His paperdoll showed the previously transferred Dread Armour in his worn slot. His in-world sprite still looked the same.
- **Earlier evidence.** The first report recorded no visible change after the transfer and inferred that Virgil had left the armour unequipped. The later worn-slot inspection establishes that he selected it. M91-R separately verified Dread Armour’s size checks and player equip effects.
- **Investigate appearance.** Compare Virgil’s authoritative worn slot and current actor ART before equip, after equip and after unequip. Repeat in CE with the same armour variant, race and body type to identify the expected appearance and compatible animation resources. Check the sprite after a sector or area transition and after save/load. Compare other armour on Virgil and the same armour on another eligible follower.

### PARTY-005 — Virgil’s dialogue does not open his character sheet

- **P2 · Open.** At Dernholm Castle during King Praetor’s quest interaction, the player selected “I'd like to know a few things about you, Virgil...” while Virgil was an active recruited follower. His character sheet did not open. Other followers remain unverified.
- **Expected.** The response opens Virgil’s sheet so the player can inspect his attributes, skills, level, experience and progression, and allocate available character points where CE permits.
- **Investigate.** Trace the installed dialogue response through its CE operation to the sheet-opening call. Compare how the player and follower sheets select their subject. Check how CE handles manual allocation with a follower’s auto-level scheme, then try the equivalent response with another recruited follower. PROG-001 records existing follower auto-level behavior.

### PARTY-006 — Repeated paid Minor Healing casts after loading “identify scroll test”

- **P1 · Resolved in M110 · Native acceptance passed.** The player confirmed the fix in a windowed Linux playtest. On the baseline, loading the affected save reproduced the loop headlessly without movement or using a scroll. The player's 42 captures and GIF show the effect on Virgil, full displayed HP and falling fatigue. In the baseline trace, all ten paid casts in ten seconds targeted the **player**. Each spent five fatigue, each was resisted, and the player's HP stayed at 64/89. The caster effect played on Virgil even when the target effect failed.
- **State before the first decision.** The save restores the player with 25 damage, stored magic resistance 0 and equipment-adjusted resistance 95. Virgil is the recruited level-18 actor on AI packet 5 with 74/74 HP, 63/68 fatigue and an expired cooldown. The earlier “exit test” restores the same Virgil with 74/74 HP and 68/68 fatigue and the player at 87/89. Both saves load without an active cast. The earlier save's Scroll of Exiting carries this party outdoors with its vitals intact. How the player acquired the extra damage between saves remains unknown.
- **Transition controls.** Both saved parties retained their vitals, identities and cooldowns when using Exiting and when walking out of the Tarant sewers. The outdoor save had already consumed its scroll, so its replay used a replacement scroll in memory. Loading the two checkpoints directly gave the same healing decisions. For a local replay, point `XDG_DATA_HOME` at a private fixture root, set `ARCANUM_GAME_DIR`, and supply the slot filenames without `.ars` in `ARCANUM_M110_SLOT` and `ARCANUM_M110_EXIT_SLOT`. Run `cargo test --locked --lib inventory::casting::follower::tests -- --include-ignored --nocapture`. Without supplied slots, these checks use the installed campaign and armoured-patient fixture.
- **Cause and correction.** The follower selector omitted CE's predicted failure check, and healing resolution used equipment-adjusted resistance. Together these allowed repeated paid attempts against this wounded, armoured patient. M110 uses the original stored resistance for healing in selection and resolution, including player casts. Upstream CE explicitly changed resistance handling in `b39d09c9`. CE's `sub_4AE720` ordinarily declines a spell at 38% predicted failure and allows White Necromancy for patients at or below 30% HP. The caster-first patient order and Minor Healing thresholds remain below 90% outside combat and below 70% in combat. A completely healthy party generated zero casts and no fatigue loss on the baseline as well.
- **Separate animation defect.** A fresh wounded-player fixture showed a successful heal and a formation step on the same tick, leaving the caster effect attached to the former draw position. CE schedules ordinary AI at 250–5000 ms according to distance. It skips busy actors and checks turn ownership in turn-based combat. Its throw-spell goal faces the patient, owns the actor through the animation and runs Begin once at the action marker. Arcanum-RS now protects that goal across ordinary AI and formation updates. Spell 60 costs five fatigue here. Effect 600 reaches its action frame at 198 ms and finishes at 264 ms. The existing eight-game-second cooldown starts at Begin.
- **Acceptance replay.** Load “identify scroll test”, remain still outside combat and inspect the first few seconds before ordinary fatigue recovery. The corrected headless trace at game seconds 5817467, 5817477 and 5817487 gave player HP 64 → 71 → 78 → 85/89 and Virgil fatigue 63 → 58 → 53 → 48/68. Watch for the player to receive each heal, Virgil to stay at 74/74 HP, and ordinary following to resume. The developer `combat` history records both identities and each charge. The preserved local regression copy has SHA-256 `3b434bdddc06c08703acefe414fe3b4eecbb980926c51de2aac0cd0c763bf72e`.

### FAMILIAR-001 — Fluorescent green Familiar

- **Priority P2. Status Needs reproduction.** The player reports that the Familiar uses the expected creature sprite but appears fluorescent green.
- Compare the same initial form and caster aptitude in vanilla and Arcanum-RS using the installed resources. Record the winning prototype and ART, creature AID, selected palette and summon appearance state. Palette selection, ART palette interpretation, the creature AID and the summoned object's appearance state are hypotheses. The cause is open.

### CAM-002 — Camera scroll distance from the player

- **Priority** P2. **Status** Needs reproduction.
- The player reports that manual panning can continue far across the map after the player sprite leaves the viewport. They recall vanilla at 800×600 stopping the camera when the sprite reaches the viewport edge.
- With follow off and the player stationary, pan in each direction in vanilla at 800×600 and record where scrolling stops relative to the sprite. Check the rule in CE, then compare viewport sizes and world zoom levels to determine what sets the boundary. Verify the rule before changing behavior. Preserve independent camera positioning and optional follow mode.

### SAVE-001 — Zephyr passengers appear to die again on return to the Crash Site

- **Status** Needs reproduction.
- After loading a save and returning to the Crash Site, the player saw Zephyr passengers who had already become corpses appear to die again. The save may predate the recent New Game changes.
- On a fresh campaign, record a passenger’s corpse state and the identity and owner of an item taken from the body. Leave the Crash Site, save, reload and return. Repeat with the older save if available. Compare the visible death animation with heartbeat and death script execution, persisted event and corpse state, and item ownership across load and map re-entry.
- Escalate to **P0** if a fresh save shows state corruption or inventory duplication.

### COMBAT-001 — Remaining combat compatibility

- **P2 · Partially resolved in M107.** The existing resolver provided half-AC hit adjustment, channel resistance, difficulty, skill and critical rolls, damage bonuses, XP, AP and initiative in all three modes. M107 adds CE's random location distribution (70% torso, 15% leg, 10% arm, 5% head), weapon and body charts, constitution saves, equipment condition and ambient light penalties. The weapon's aptitude-adjusted critical effects and the character's hit and fumble severity modifiers (including Born Under a Sign) feed the chart. Fate resolves the final attack outcome through the same chart. [Upstream attack and critical resolution](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/combat.c#L2327)
- **Consequences.** Blindness and crippled limbs affect attacking, dodging, speed and equipment eligibility. Scars use installed effect 50. Injury flags, scars and equipment condition survive reload. Critical Heal and full healing spells can remove injuries. Fatigue knockouts use fatigue recovery. Fumbles can hurt the attacker, cause weapon wear, loss or destruction, and consume ammunition. Armour damage uses the struck location's slot. High-damage deaths select an available directional death sequence.
- **Open engine dependencies.** Transient stun and non-fatigue knockdown require the original animation goals, action interruption and get-up timing. The chart records these rolls. Called shots, the injury logbook, arbitrary equipment damage/drop scripts and automatic weapon switching remain open. Ordinary combat sets facing directly. CE's incremental turn animation and tactical NPC spell or weapon selection remain separate work.
- **Floating feedback trace.** CE's melee impact and ranged impact (`sub_4B2F60`) call `combat_calc_dmg` and `combat_dmg`. Each damaging spell component calls `combat_dmg` for its recipient after the spell resistance check. That function applies resistance, totals health damage, commits the hit and sends combat.mes captions to `tf_add`. Verbose feedback includes an absorbed hit (zero HT), optional fatigue (FT) and a separate green poison line. A rejected spell and an ordinary miss produce no numeric caption. Dodge and critical outcomes use message entries. Healing uses `combat_heal` without a numeric caption. [Weapon damage and messages](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/combat.c#L1390) · [Spell damage](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/magictech.c#L2220) · [Healing](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/magictech.c#L2555)
- **Vanilla presentation.** Supplied vanilla frames 0030–0033 show white `54 HT` and `21 HT` over separate recipients of an area attack. They establish amount-first ordering for health. Upstream formats that field as `HT 54`. Interface ART 229 resolves to Flare12Font. CE centers shadowed glyphs in a 200-pixel strip per target, with five line heights above a 90-pixel offset from its ground anchor. New hits queue one line apart on the same actor. At default speed the lines rise three original pixels every 50 ms, fade, and expire. The world draws them after objects, roofs and speech bubbles and before the interface. PC damage is red, party damage yellow and other damage white. The Classic switch defaults On, matching the supplied capture and the installed verbose preference. Upstream registers minimal as its fresh default. [Floater layout and lifetime](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/tf.c#L165) · [Draw order](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/gamelib.c#L1702)
- **Native verification.** The player checked the windowed release against vanilla at 800×600 / 100% and at the larger HUD scale, and confirmed the feedback works as intended. Capture `20261203-120553/0060.png` shows Fireflash's `45 HT` above the recipient in the 1280×720 Arcanum-RS window with the enlarged Classic HUD.
- **Repeat the comparison.** Cast Fireflash near two opponents at 800×600 and 100% UI scale, then at a larger resolution with increased HUD scale and the same world zoom. Strike one moving target twice and pan while the lines rise and fade. Toggle Floating Combat Text Off during a fight, verify damage and other feedback continue, then restart and check the saved preference.
- Recruitable followers use the original dialogue, party orders, equipment, travel and kill credit. An allied summon can fight using its current form and ownership. Encounters use original hostility, sight, faction and supported script attachments. Some original dying and encounter scripts use operations beyond the script interpreter, reported by `rpc combat`.
- **Installed regression baseline.** The M79-R installed-data run reproduced the pre-M78 failures in the Bates lighting composition, the dining-room mobile shadow probe and the Kna Tha rabbit position. The other 74 installed checks passed, including the external VFS smoke check with its mod fixture. M83-R and M84-R reproduced those same three failures in the 43 installed library checks. The other 40 passed, as did all 11 installed prototype and effect checks. The dropped-item eviction assertion follows the item's original identity through the rendered pickup target.

### GAME-OVER-001 — Original player-death lifecycle

- **M108 implemented · Native acceptance pending.** Previously the local PC could reach the corpse pose and gameplay continued indefinitely. The frontend now observes the PC's current health, finishes the directional dying ART, holds the final frame for five seconds and runs the death slides. A replacement playerless menu world releases the campaign and its sector worker. Existing slots remain available through Load Game and Last Save. [CE death callback and menu reset](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/ui/anim_ui.c#L159) · [CE delay](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/ui/tb_ui.c#L289)
- **ART and actor audio.** Zero current health qualifies as death. Fatigue collapse, stun and nonfatal knockdown have separate conditions. Ordinary lethal hits use fall-down (7). Damage over 20 can select head, torso or leg death (17–19) using the hit location and available directional ART. The dying goal plays the actor's original sound-effect bank offset +1 for fall-down or +2 for a gruesome death. [Combat selection](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/combat.c#L1853) · [Dying animation and sound](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/anim.c#L9594)
- **Slide selection and playback.** Installed `00998pcdeath.scr` checks global flag 2632. The ordinary outcome is slide 0, `slide/death.bmp` with `sound/speech/slide/DeathSound.mp3`. The alternate is slide 2, `slide/DeadWorld.bmp` with `sound/speech/slide/v40_m.mp3`. The interpreter reads the active campaign and resolves each pair through `rules/slide.mes`. The original bitmap supplies the complete 800×600 image. After the world fades out, the outgoing audio fades and looping `sound/music/DwarvenMusic.mp3` starts on the music channel. The slide recording starts on the voice channel after fade-in. Playback ends with the recording or on a key or left/middle/right mouse release. Escape release skips the remaining slides. The slide fades out, its music stops, and the Classic menu and its sound scheme return. The original UI requests 48 steps over two seconds per visual fade. [CE slide presentation, audio and input](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/ui/slide_ui.c#L101)
- **Vanilla evidence and player check.** The supplied 800×600 captures `20261203-130438/0013.png`, `0014.png` and `0016.png` show the fallen PC, the transition and the full grave artwork. The player confirmed hearing audio in vanilla. For native Arcanum-RS acceptance, die with a disposable unsaved change, let the recording finish, load the earlier slot, then die again and release a key or mouse button during playback. Compare the artwork, fades and sound at 800×600 / 100% and at the larger Classic HUD scale.

### PROG-001 — Remaining character and ability execution

- **Priority** P2. **Status** Deferred.
- The Classic spellbook executes the installed programs for the 16 colleges through the casting and progression systems. Remaining spell dependencies are tracked in MAG-001.
- The schematic book supports the 56 degree recipes and schematics learned from found documents. Followers supplying components and powered-device use need further runtime support. Recovery consumables use their installed Use scripts and Item_Used programs. Conditional equipment scripts outside the supported reversible effect operations report the winning script when blocked.
- Manual point allocation, original skill training tiers, dialogue, quest and combat XP, and kill and theft alignment operate for the player. Followers spend earned points using their installed auto-level schemes. Player auto-leveling and college mastery quests remain deferred. Some background and item effect operators remain outside the statistic subset and appear in character diagnostics.

### PROG-002 — Fate Points

- **M100 implemented. Player acceptance pending.** SCR action 117 and DLG `fp` award a point to the PC through the script transaction. Classic displays the balance from stat 20. The top button or **F** opens the installed Fate panel. **Space** closes it. Full healing immediately restores health and fatigue and clears poison. Each other choice reserves one point and can be clicked again for a refund until it resolves. CE stores the eleven choices as independent flags.
- The deferred choices cover a good reaction at dialogue entry, the player's critical hit, an opponent's critical miss against the player, saving against magick, casting at maximum aptitude, and critical successes at Gambling, Heal, Pick Pocket, Repair, Pick Locks and Disarm Traps. CE's `magictech.c` gives the run ten points of component resistance for the Fate save and still checks an authored attribute save. Maximum spell sets aptitude to 100 and bypasses the target's technological aptitude bonus and the Unlocking Cantrip's difficulty check.
- Installed-data Rust regressions cover the QUEST-003 bridge award across reload and repeated death, merchant wagers, bandage charges, living theft, locks and traps. The HUD test loads interface ART 137, 229, 292 and 293 and all twelve strings from `mes/fate_ui.mes`. Portable tests cover activation, refunds, independent one-shot resolution, old saves, combat outcomes and repair AP. Native controls, presentation and feedback await a player check in the windowed release.

### MAG-001 — Spell interactions with combat, party and environmental systems

- **Priority** P1. **Status** Open for full M77-R acceptance.
- The interpreter reads all 80 original programs. Living targets, resistance, health and fatigue, movement, temporary effects, summons, forms and dispel use session-owned state. Combat consumes fear, hostility, paralysis and control flags. Controlled actors and summons select nearby hostile participants. Unarmed strikes use the current form and applicable equipment bonuses. Active summoned creatures accompany the caster through map transitions. Familiar retains its generated identity and installed aptitude-selected form. Spell maintenance, control bindings and NPC recruitment retain their respective lifetimes.
- Damage to carried and loose items has a persistent structural-damage field. Disintegrate can damage or destroy a portable item. Damaging spells now reach eligible structural objects through the shared destruction transaction. The player renderer reads sinkable terrain and the water-walking flag set by Body of Air and Body of Water. Native shore transitions, NPC wading and water shadows remain unverified. Detect Traps bypasses the passive Spot Trap roll on approach or use. Player transformations store or drop worn gear according to available backpack space and re-equip previously worn items still carried. For authored NPCs, the combat resolver reads equipped armor and resistance. Full NPC loadout restoration after a transformation and selection of spell devices still need coverage. Recruited actors can equip a better usable weapon and consume its ammunition.
- Spell-specific results from the native input checks, including maintained state and renderer provenance, are available in the local M77-R visual captures. Representative casts covered every college. The original gate still resists Unlocking Cantrip at aptitude 10 and opens at 20 for ten fatigue each. A controlled summon and the player each receive one Regenerate binding, with its caster EyeCandy on the player.
- **MAG-003 — Teleportation · M106 corrected in headless tests, native acceptance pending.** The UI previously opened the map at spell selection, before casting began. Closing the map then cancelled the queued cast even after a valid marker selection. Teleportation now plays the installed caster effect (entry 40, action frame 14 of 15). The spell's Begin components start effect 42 and open the destination picker. An eligible marker release commits one ordinary map transition. Cancelling the picker leaves the party at the origin after the cast.
  - **Vanilla reference.** In the player's capture set `20261203-091636`, frames 0008–0010 show the learned Teleportation spell on the hotbar, the purple caster effect and then the picker. Frames 0016–0018 show the Ancient Temple selection and party arrival. Fatigue changes from 697 at selection to 672 on arrival. The second cast changes fatigue from 672 in frame 0022 to 647 in frame 0023 as the picker opens. CE's eligible marker callback charges the player spell again on arrival. A scroll supplies its own spell and incurs neither player charge.
  - **Arcanum-RS native check.** From an unrestricted area, cast Teleportation, capture the effect before the map opens, then select a different discovered location. Record the origin, selected marker and arrival. Repeat with Escape to check the cancelled journey and scroll count.
  - **Blocked travel.** In Fal'kins Maze the installed AntiTeleport rules block both Teleportation and Exiting. CE checks Teleportation at invocation, before the caster animation or fatigue charge. Exiting checks during its Movement component. Either attempted item use consumes one scroll and leaves the party in place with feedback.
- **MAG-004 — Entangle allows movement toward a portal · P2 · Open.** In the post-M99 native campaign, clicking the ground correctly kept the entangled player in place. Clicking an interactive portal while still entangled started the walk toward it. Compare the ground movement order with the portal's approach order from the same tile. CE's path builder in `anim.c` checks `OSF_ENTANGLED`. Trace that flag through route creation and the first step, accounting for legitimate dispels and any movement exceptions allowed by CE.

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
  service-specific dialogue. Companion recruitment uses the installed join and refusal branches. Scriptless NPCs have no conversation panel.
- The Wise Woman's previously disabled identification response now opens her service through the authored `ii` directive. TRADE-001 tracks verification.
- **DLG-008 — Cannot speak to the human guard at the Bates Mansion entrance, Tarant · P1 · Open.** In the post-M99 native campaign, the player explored P. Schuyler & Sons, read the telegram recovered from a cabinet, then went to request an audience with Gilbert Bates. Trying to speak to the human guard at the mansion entrance opened no dialogue. The player believes this was the captain. The actor's identity and the prerequisites for an audience remain unverified.
  - Identify the selected placed actor and its effective dialogue attachment. The installed resources include separate captain (`01060captbatesguard.scr`) and house guard (`01160bateshouseguarddialog.scr`) scripts. Compare the campaign's quest flags and talk eligibility with the original conditions in CE and the attached SCR/DLG. Trace the talk request from target selection through dialogue activation, and record any rejected script operation and statement.
  - M105 verified Gilbert Bates's own clothing, spell and quest-dependent entry checks in SCR 1047. The captain's group loop and visibility checks and the house guard's group-equipment predicate remain dependencies for the entrance.

### DLG-006 — Conversation-ending line appears in the lower HUD

- **P2 · Open.** In the fresh native campaign, some closing NPC lines appeared in the lower HUD message box. The player expected the line to float above the speaker. Compare CE's routing for the authored closing line with the order in which Arcanum-RS closes the dialogue panel and dispatches floating speech. Early panel closure is a possible cause.

### DLG-007 — King Praetor’s dialogue entry in Dernholm Castle

- **Resolved for the tested entry · Native acceptance after M105.** The player reached King Praetor in Dernholm Castle, opened his original dialogue and accepted his quest.
- **Earlier failure and regression evidence.** Action 18 previously stopped `scr/01000praetor.scr` from `Arcanum5.dat` at statement 1 because dialogue lacked the speaker’s vicinity list. M105 restored the named-follower check and the PC condition, clothing, quest and reaction branches. Headless talk reached the placed king’s authored refusal and greeting across save/load. Other action 18 contexts, later item and reaction callbacks, and completion of Praetor’s quest remain outside this native check. [SCR coverage report](SCR_COVERAGE.md)

### NPC-007 — Torian Kel's skeleton starts hostile in the Ancient Temple

- **P1 · Open · Campaign compatibility.** The player reports that in vanilla, Torian Kel's skeleton is initially neutral and can be spoken to. He asks for Dragon Blood from the Dungeon of the Dragon Pool. Using it on him restores his body and opens the path to recruitment. In the native M107 playtest the skeleton started hostile, blocking the first conversation. The player reports the same failure in upstream CE.
- **Placed actor.** In the installed `Arcanum.dat`, the Temple of the Derian Ka (map 5065) places the “Crumbling Skeleton” at (325, 368), object name 6697, prototype 28460. The loose prototype has kill-on-sight, wandering and mute set. The placed MOB replaces the NPC flags with `0x2` (day waypoints) and the critter flags with `0x04008004` (undead, monster, fatigue-immune). Its object flags are `0x4030`. It inherits faction 19, AI packet 19 and base reaction 50. Its initial state has no fighting flag, combat focus or last attacker. Packet 19 has a hostility reaction threshold of 0.
- **Authored quest path.** The placement attaches SCR 1653 to Dialogue and 2539 to Taking Damage. SCR 1653 opens DLG 1653 at line 1 on first contact or line 24 when the PC carries item name 3619. Line 17 gives directions and reveals map marker 55. The winning Dragon Pool Blood Use script (2545, `Arcanum5.dat`) checks for target name 6697 and sets global flag 2559. A second actor (prototype 17088) starts switched off at the same tile. Its heartbeat 2547 uses that flag to reveal it. DLG 1661 lines 130–131 offer recruitment.
- **First transition to verify.** Arcanum-RS reads the placed NPC flags, but `scan_combat` can enlist an actor when a hostile of the same faction is already fighting. Upstream CE checks Will KOS, faction, reaction and alignment, and separately checks whether to protect a faction member. The skeleton has no placed Will KOS script. Compare first approach in matching vanilla, CE and Rust saves, first with the room quiet and then with a nearby undead opponent engaged. Record who starts combat, the skeleton's first target and whether dialogue line 1 opens. The cause of the divergence remains unverified. [Upstream CE hostility and protection checks](https://github.com/alexbatalov/arcanum-ce/blob/a7ff41b300ef712f0e7d088183a3d08957110cdd/src/game/ai.c#L3423-L3521)

### QUEST-001 — Quest rewards and broader logbook coverage

- **Priority:** P2 | **Status:** Deferred
- The Classic book exposes Quests, Rumors & Notes, Reputations, and Background. Reputation changes light the logbook button until it opens. The quest and rumor notifications remain pending.
- Completion awards original quest XP and alignment. Quest-specific NPC reaction changes, the completion sound and unbotching are pending.
- **Fresh native campaign, P2.** Accepting a quest produced no acceptance jingle. Recording a new quest or a new rumor also left the upper-HUD logbook button in its normal state. Compare CE's quest-acceptance sound dispatch and the quest and rumor update events that select the red button artwork. Check when opening or reading the logbook acknowledges each notification.
- The waterfront riddler uses floating lines and reputation changes. M86-R added those dialogue effects for Shrouded Hills. The riddler's wrong-answer and prize branches still need a separate recheck.

### DLG-002 — Generated greetings and talk eligibility

- **Priority:** P2 | **Status:** Deferred
- Plain `G:` greetings and several original generic response directives
  use installed tables. Variant selection currently uses the first matching
  entry. Ordinary greetings can draw a gender-specific reputation line for a matching NPC. Complex greeting branches and alternate dialogue
  overrides require the corresponding systems.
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
- **Tarant paperboy (P2, open).** During M93 verification, `pos` reported that the first heartbeat in `01499paperboy_first_heartbeat.scr` from `Arcanum2.dat` rejected action 54 at statement 1.

### Campaign playtest — Tarant and Caladon

#### Tarant terrain and navigation

- **WORLD-005 — Missing Tarant terrain · Corrected, pending manual acceptance.** Approaching Bates Mansion from Tarant's arrival, sectors (968, 1025) and (968, 1026) retained only 4,012 and 3,780 of their 4,096 surfaces. Intel HD 520 and Lavapipe drew the same black bridge diamond and missing mansion facade. The frame cache refused new artwork once all 4,096 entries had live owners. Partial sector import then omitted those cells on every activation of the cached sector. The installed regression failed on M92 and M93.
  - The cache now evicts its own reference and shares any frame still held by a scene. On the corrected Intel release, all 12 resident sectors supplied 4,096 surfaces at the mansion. The bridge tile matched a direct load pixel for pixel. The installed regression checks the original bridge and mansion frames through a camera pan and return. [Installed regression](../tests/installed_sector.rs)
- **MOVE-001 — Repeated destination rejection · Needs exact endpoints.** The installed Tarant route crosses the bridge from (62004, 65664) to (62015, 65664). Its edge piece at (62013, 65665) and the Bates facade at (61955, 65667) have the original walkable bit clear, which CE checks in `tile_is_blocking`. Both affected sectors retained their collision data during WORLD-005. Other reported clicks, including apparently clear ground at the Crash Site, still need their start and destination tiles.

#### P. Schuyler & Sons

- **NPC-003 — Missing burial-complex encounters · P1 · Corrected in M99, pending native acceptance.** The player saw no buried undead emerge or attack beneath P. Schuyler & Sons. A fresh headless load reproduced the cause. The mobile importer rejected concealed critters before registering their sprites and combat targets. An older save was unnecessary to reproduce the failure.
  - **Original encounter.** `Arcanum.dat` places eight zombies on map 5002 and sixteen on 5003 in sector 67108865. They use basic prototype 28322 (serialized 28342), object flags `0x4030` and critter flags `0x0400a007`, including undead, concealed and moving silently. Their current ART holds frame 12 of the lesser zombie's `lz1uwxaf.art`. There is no activating heartbeat or spawn script. CE's `ai_find_target` checks perception, hearing or sight, and kill-on-sight hostility. A movement or attack goal pushes `AG_UNCONCEAL`, which reverses the current conceal-fidget at its stored 10 fps before returning to standing ART.
  - **Headless verification.** `installed_schuyler_buried_encounters` checks all 24 original identities and exercises the actors at (93, 92) on 5002 and (97, 115) on 5003. It checks the dormant pose, proximity acquisition, all 13 emergence frames, an attack by the original actor, and sector exit and re-entry. Reloads before activation, halfway through emergence, after the attack and after death preserve the corresponding state. Native acceptance remains pending for the existing campaign and a fresh campaign.
- **TRAP-001 — Poisoned chests · Corrected in M96, pending native acceptance.** The chests on Schuyler maps 5002 and 5003 attach `30006trap_poison.scr` with counters 10 and 50. The SCR contains no statements. CE identifies it by its file flags and applies poison in engine code. A jammed chest stays armed. First discovery interrupts opening, and triggering an undetected chest applies poison once. Disarm Traps uses the Classic skill target and hotbar. Installed regressions exercise both chests, save/load, sector reactivation and a mechanical floor trap in Vendigroth.
- **NPC-004 — Pelonius Schuyler's seated corpse · P2 · Open.** The patriarch's seated corpse sprite was missing. Check the placed object's artwork, pose and visibility flags. Whether the dialogue can summon his spirit remains a separate, untested interaction.
- **COMBAT-008 — Magnus initial encounter and attack targeting · P1 · Open.** At the entrance to P. Schuyler & Sons in Tarant, the player met Magnus for the first time. He had never been recruited and was outside the party. While Magnus was neutral, neither an ordinary left-click in combat mode nor Ctrl + left-click started an attack. When Magnus became hostile during the encounter, he did not initiate combat, and the player still could not attack him.
  - **Scope.** Ordinary combat-mode left-click already attacks neutral, non-party NPCs elsewhere. Current followers (COMBAT-007) and eligible destructible world objects (COMBAT-005) require the deliberate Ctrl + left-click override. The confirmed targeting failure concerns Magnus before recruitment.
  - **Investigation.** Compare the initial encounter with vanilla/CE. Inspect Magnus's original object flags, faction and allegiance at placement and after dialogue. Trace the hostility transition into his combat AI. His first encounter rules out a prior recruitment in this playthrough.
  - **Planned manual comparison.** For Virgil, Geoffrey Tarellond-Ashe, Jayna Stiles, Vollinger and Sogg Mead Mug, try an ordinary combat-mode left-click before recruitment, then check the forced attack after recruitment. Virgil was attackable earlier in development. Current results for all five are pending, so the scope across recruitable NPCs remains open.
  - **Later Schuyler betrayal · Needs reproduction.** The earlier entry also called for following the betrayal dialogue under its authored conditions and observing Magnus's scripted reaction, allegiance and hostility without issuing an attack. That scenario remains a separate follow-up.
- **DLG-005 — Magnus's initial greeting displays without voice · P2 · Open.** Outside P. Schuyler & Sons, the evil-aligned Raethrys saw Magnus's hostile introductory greeting without hearing it. The installed wording is “What?  You're bothering me...” in `dlg/01868magnus_overrides.dlg` (line 11001, speech 15). CE selects this first-meeting override for a suspicious or disliking reaction. Raethrys's alignment is playtest context.
  - **Resource and dispatch.** The winning dialogue comes from `Arcanum5.dat`. The clip `sound/speech/01868/v15_m.mp3` resolves from `modules/Arcanum.dat`. CE's `dialog_copy_npc_override_msg` carries the override script and speech number into `dialog_ui_speech_start`, which falls back to the male clip when the female variant is absent, as it is here.
  - **Pending verification.** The Rust greeting path returns the override text, then looks up voice on the base `G:` line (DLG 1046, line 1, speech 1). Neither gender variant of that base clip resolves. Trace the dispatched ID during a repeat of Raethrys's encounter and compare playback on another Magnus greeting to establish the affected scope.

#### Sewer entrances

- **WORLD-006 — Tarant and Caladon sewer grates · Corrected in M95, pending native acceptance.** The installed Use scripts stopped at action 59, statement 2. They now switch from `manhole-closed.art` to `manhole-open.art` on first use and teleport on second use. These scenery objects retain their authored collision flags and have no portal lock. Delayed SCR 1337 restores the closed artwork and calls the original Use attachment at statement 7 to clear its counter.
  - Installed round trips cover Tarant SCR 1314 to map 5015 at (172, 178), returning via the ladder to (62135, 65666), and Caladon park SCR 2854 to map 5008 at (233, 238), returning to (102630, 116954). CE places the player at the scripted coordinates even when ordinary walking cannot enter that tile. Tests cover save/load while open, picking the displayed frame, approaching the grate and expiring the timer while underground.
  - Tarant’s welded cover still gives its sealing notice. Caladon’s heavy trapdoor still refuses to open. Both installed checks retain the original artwork and produce no transition.
  - **Full native acceptance pending.** The player confirmed working entrances in Tarant and Caladon. Live RPC also reported Tarant Sewers-01 (5015). Exact return positions, artwork alignment and save/load still await explicit native acceptance.

- **QUEST-005 — Matthew Jameson's Fancy Ring in the Tarant sewers · P2 · Open.** After the sewer entrances were restored, the player could not find the ring during native playtesting. Its original placement and whether availability depends on quest state remain unverified.
  - Locate the ring's placement in the installed sewer map and check whether it imports, draws and can be picked up at the authored tile. Compare the same tile before and after quest acceptance, and check the original quest scripts for any condition that changes the ring's visibility.

### Manual gameplay findings — Crash Site, Shrouded Hills and Classic HUD

These observations come from manual playtesting. The subsystem leads below are hypotheses. P1 marks a blocked gameplay action or quest step.

#### Crash Site

- **INV-005 — Randomized chest contents · Corrected in M98, pending player acceptance.** The Crash Site magickal chest at (92999, 82591) inherits prototype 3055 and source 69, “M1 Treasure Set.” Its first successful opening rolls −100 through 250 coins (positive amounts pay out) and 62 independent item entries at 1–30%. The installed Schuyler level 2 chest at (94, 107) inherits the same source. The level 3 mystic chest at (100, 74) uses prototype 3059 and source 70, with −500 through 750 coins and 67 independent entries. The nearby Crash Site factory discards use source 56, with zero gold and technological loot.
  - CE opens the loot inventory in `inven_ui.c::sub_572640`. Its `item.c::sub_463E20` replaces nonpersistent contents and clears the source and `OCOF_INVEN_SPAWN_ONCE` after the roll. Rust previously generated inventory only for other systems. Installed regressions verified a rejected open, an unidentified Charmed Helmet, partial and complete looting, an empty roll, sector reactivation and save/load. The fixed-inventory and Shrouded Hills merchant regressions also passed, including a scheduled restock.
  - **Player check.** Start a new game, open the Crash Site magickal chest and note its contents. Take an item if available, save, reload and return to the chest. The remaining items should match. A fresh game can roll an empty chest.
- **INV-006 — Take All fails on the crashed aircraft's ogre corpse · P2 · Open.** In the fresh native campaign, pressing **Take All** failed to loot this corpse. Individual transfers remain unverified. Check the original corpse inventory and interaction eligibility, then compare the bulk transfer with taking a single item from the same body. M88-R verified selection of overlapping bridge ogre corpses (INV-002) and Take All on a cave junk pile (INV-004). Those cases used different inventory owners.
- **NPC-006 — Stennar's missing corpse at the Crash Site · P2 · Open.** During native playtesting, the player could see other corpses at the Zephyr Crash Site but could not find Stennar's body. In vanilla Arcanum, his body can be looted for a pack of matches and the Roseborough gift card. The card is used in later optional content in Roseborough.
  - **Placement and death state.** Locate Stennar's actor record and prototype in the installed map data. Check his initial visibility and object flags, then trace his activation and death scripts to determine whether he starts dead or dies by script. Distinguish an absent actor from a present but invisible corpse or an actor whose activation or death script never finished.
  - **Loot and persistence.** Before implementing a fix, compare the body and its inventory in vanilla/CE with the installed records, including the matches and gift card. Compare a fresh game with a saved game after reload and return to the site. Check whether corpse state persists and whether the same transition explains the passengers appearing to die again in [SAVE-001](#save-001--zephyr-passengers-appear-to-die-again-on-return-to-the-crash-site). A shared cause remains unverified.
- **WORLD-002 — Shrine inscription · P2 · Open.** The original Crash Site shrine attaches script 1238 to Examine. That script prints a DLG line. The inscription still needs the scenery Examine path.

#### Shrouded Hills — NPCs, dialogue and quest items

These cases extend [SH-001](#sh-001--shrouded-hills-interaction-follow-up). Related interpreter and quest coverage is tracked in [DLG-001](#dlg-001--dialogue-requires-unimplemented-script-and-game-state) and [QUEST-001](#quest-001--quest-rewards-and-broader-logbook-coverage).

- **INV-002 — Overlapping bridge ogre corpses · Resolved in M88-R.** Middle-click over the overlapping pixels to highlight the next body, then left-click to loot it. The installed bridge regression opens both original inventories on one tile. Each corpse keeps its location and ownership.
- **SH-002 — Malochean Hand bridge encounter · P2 · Needs reproduction.** Cross the bridge. The tester expected the Malochean Hand encounter with William Radcliffe, but it did not trigger. Establish the original quest and script prerequisites and repeat the crossing with those conditions met. The relevant quest state or encounter trigger may determine whether the encounter should occur.
  - **Fresh native campaign.** Crossing the bridge out of Shrouded Hills again produced no visible William Radcliffe, threat or note warning that the player is being hunted. Check the authored quest prerequisites in CE, then trace spawning or activation, heartbeat/proximity triggers and the note's original inventory owner or delivery action.
- **DLG-003 — William Radcliffe does not initiate dialogue · P2 · Needs reproduction.** With William present, approach him or walk past him. He does not start the expected conversation. Check when his original script calls for automatic dialogue. Proximity detection, NPC heartbeat dispatch or an authored condition may be involved.
  - The fresh bridge crossing (SH-002) ended before William was visible, so initiation with him present still needs a separate check. Once the spawn conditions hold, trace the first threatening line and the route by which the player receives the note.
- **DLG-004 — William Radcliffe’s disabled responses · P2 · Needs reproduction.** With William’s dialogue open, try selecting the greyed-out responses. They cannot be selected. Responses whose authored conditions are met should be selectable. Record the affected lines and character and quest state to distinguish an intended restriction from a response-condition or action the dialogue system cannot evaluate.
- **SH-003 — Ristezze · Resolved in M86-R.** RPC verified his living greeting, repeat responses and camera bargain. Response 37 moved the original Crash Site camera into the shop chest. Line 370 completed quest 1037, recorded the information about P. Schuyler & Sons and marked Tarant. The installed regression also loots his key after death, opens his locked chest, uses the map to mark Tarant and reads the receipt to advance the story. Image-type documents currently show their item name. Their original full-size artwork remains pending.
- **QUEST-002 — Doc Roberts · Resolved in M86-R.** SCR action 7 calls the walk script at statement 30. Doc's own movement triggers his new bank standpoint. The installed encounter regression accepts his offer, recruits him as a forced follower, activates the three robbers, checks his combat allegiance and dispatches their deaths. His heartbeat disbands him and opens reward line 186. The reward weapon's InsertItem script reveals it in the backpack.
  - Combat targeting now reads the same scripted `OF_OFF` state as scene projection, interaction and collision. Previously a visible robber could reject an ordinary attack. RPC completed quest 1060 through combat with Doc in the party. The installed regressions also cover all three robbers before activation, a Tarant actor moved beyond its original sector and the Crash Site passengers' scripted deactivation.
  - **PROG-003 — Reputation awards and recognition · P2 · Hero logbook presentation verified in native play.** After completing Doc Roberts's quest, the M101 playtester saw *Hero of Shrouded Hills* (1049) and its original description in the Classic **Logbook → Reputations** spread. Doc's reward dialogue (1280, line 186) completes quest 1060 and grants the award. The old engine stored only the ID. M101 added acquisition times, logbook presentation and NPC recognition.
    - **Gameplay acceptance remains open.** Installed-data regressions verified Hero's +15 reaction with NPCs of origin 1 and the teller's explicit replacement of Hero with *Outlaw of Shrouded Hills* (1050), worth −500 with the same residents. Ordinary NPC hover showed no disposition during the playtest (UI-022), so native reaction changes remain unverified. The full robbery and native Outlaw award (SH-006), the logbook notification and recognition after a full restart also await acceptance. [M101 implementation and regression evidence](https://github.com/xi-void/arcanum-rs/pull/108) · [Final Codex review](https://github.com/xi-void/arcanum-rs/pull/108#issuecomment-7352951976) · [Passing CI](https://github.com/xi-void/arcanum-rs/actions/runs/46931973520)
- **SH-006 — Armed bank teller dialogue stops at script action 74 · P1 · Open.** In the M101 native playtest the teller responded to the armed threat and offered the safe combination. Continuing produced `unresolved script action 74 at statement 17`. Escape closed the blocked conversation. The player could kill the teller and guard and loot the teller's key. The full robbery sequence and the Outlaw logbook entry remain unverified in native play.
  - **Award and escape sequence.** In installed DLG 1279 the teller's line 10 removes 1049 and awards 1050. Replies 11 and 12 set flags 2116 and 2126, transfer back-room key 4409, and resume `scr/01279shrouded_hills_bank_teller.scr` at statement 14. The script sets local flag 2 and the teller's day and night standpoints. At statement 17 CE's `SAT_ACTION_RUN_TO` calls `anim_goal_run_near_tile` for the teller, within three tiles of (90232, 84175). The following statements raise the alarm and can order an attack. Action 74 controls the teller's movement. The reputation effect precedes it in dialogue, and Jacob Bens's separate turn-in completes robbery quest 1059 (SH-007).
- **PERF-001 — Persistent outdoor slowdown after Doc Roberts’s bank robbery · P1 · Resolved in the simulation.** The completed save held 36 overdue corpses. On each eligible combat tick, decay searched every projected scene row once per absent body. In 31 ticks that produced 992 unsuccessful searches outdoors in Shrouded Hills, 899 in the church and 1,116 in Tarant. All three counts fell to zero. The active actor list now limits decay dispatch to present actors. Doc had already left the party, with no outstanding callback or movement order in that save.
  - CE schedules one decay event per dead critter after one game day (`critter.c`, `critter_decay_timeevent_process`). The installed regressions cover active expiry, expiry while away, return from Tarant and native-save restoration in a fresh process. Eligible items retain their IDs when transferred to the ground or a junk pile. CE's two-day item timer applies to eligible drops. The recovered shop key stays with the player.
  - On an i5-6300U, a single headless release executable alternated both implementations on identical per-location checkpoints. Each had five warm-up ticks and 31 measured ticks at 100 ms simulation intervals, repeated five times after a discarded warm-up run. The machine was 88–91% idle before measurement. Median/p95 combat and AI tick latency in milliseconds went from 35.51/42.80 to 0.18/0.32 in Shrouded Hills, 29.34/35.61 to 0.013/0.018 in the church and 43.27/90.53 to 0.52/44.09 in Tarant. The Shrouded Hills checkpoint used normal party travel so Virgil arrived with the player. A continuous church visit, outdoor return, Tarant arrival and reload also produced zero off-sector decay searches. Native frame pacing awaits manual acceptance.
  - **Tarant performance follow-up.** Both implementations completed 14 of 14 NPC route steps per 31 ticks with 98 actors present. Each step rebuilt the active scene through `SectorCache::activate`, accounting for 9.48 ms of the corrected 10.07 ms mean tick. Pathfinding averaged 0.03 ms and corpse processing 0.08 ms. Incremental scene updates after movement are a separate performance opportunity.
- **QUEST-003 — Constable Owens · Resolved in M86-R.** All three bridge crew members run Dying script 1043. The third death sets flag 1016 and grants a fate point if the alternative resolution flag 1015 is clear. RPC verified the assignment, all three deaths through combat, and Owens's turn-in at line 125. The journal completed quest 1032 and the player gained 50 coins and 1,000 XP. The installed regression checks the repeat greeting after payment.
- **INV-003 — Joachim’s note and Virgil · Resolved in M86-R.** Picking up the note runs InsertItem 1691. Reading it runs Use 1567. Virgil's NewSector callback gives the inn-near-the-bank hint in Shrouded Hills. His entry onto the room tiles drives lines 24 and 25 of dialogue 1687. The note conversation sets flag 2301 on opening, which also stops its delayed repeat.
- **NPC-005 — Cannot start conversation with Virgil inside the Shrouded Hills church · P2 · Needs investigation.** A player reported that Virgil was present in the church but attempting to talk to him did not open dialogue. The original conditions remain unverified. In a separate investigation, record party and quest state, check Virgil's installed dialogue attachment and greeting conditions against CE, and compare the same interaction inside and outside the church.

- **SH-004 — Shrouded Hills herbalist missing · P2 · Open.** Visit the herbalist’s expected location in Shrouded Hills. The NPC is missing from the world, so the expected interaction is unavailable. Original mobile placement, visibility or activation conditions may be involved. SH-001 records the working Black Root Herbalist greeting and barter at that separate location.
- **SH-005 — Shrouded Hills guard training · Resolved in M91-R.** SCR 1934 asks for the speaker's area before choosing a greeting. The interpreter previously accepted only a player-area lookup supplied by a sector event. SCR action 84 now follows CE's `area_of_object` for the selected object's location. DLG 1934 offers Dodge, Melee, Throwing and Spot Trap. The bow guard's separate DLG 2877 offers Bow and Prowling. The original training dialogue checks eligibility, quotes a price, and charges on acceptance.

M86-R verification used installed resources, Rust tests and semantic RPC. Native input, follower navigation through the inn and presentation remain for manual acceptance.

#### Shrouded Hills — World interactions

- **SH-007 — Bank safe Use stops at script action 53 · P1 · Open.** Using the safe during the M101 native robbery reported `Use scr/01346shrouded_hills_safe_use.scr`, `Source: Arcanum2.dat (mount 4, zlib)` and `Unresolved script action 53 at statement 1`. Opening and looting the safe remain unverified in native play.
  - **Access.** The teller gives the combination **12-03-70** and identifies her key as the back-room key. Her replies 11 and 12 set flag 2126 (SH-006). Jacob Bens's DLG 1278, line 90, also sets 2126 when he gives the player the combination slip. The safe's Examine script 3057 describes a combination lock with no keyhole. CE's loot path in `inven_ui.c` checks ordinary container access before dispatching Use. The placed safe starts with its locked flag clear. When flag 2126 is clear, Use script 1346 reports that the combination is required and suppresses default looting. When it is set, action 53 (`SAT_SET_LOCK_STATE`) calls `object_locked_set(safe, false)`. The script then sets flag 2106, reports success and allows normal looting.
  - **Contents and quest.** The installed safe at (90242, 84166), prototype 3044, contains one stack of **500 gold**. The stack (prototype 9076) names the safe as its parent. Jacob's turn-in replies 9 and 15 check accepted quest 1059, flag 2106 and at least 250 gold. His line 108 completes the quest.
- **WORLD-003 — Open windows block traversal · Resolved in M92.** Collision treated the wall behind an open window as solid. Eligible actors can now cross straight through the opening from either side. The installed Jongle Dunne regression approaches the south window from outside, checks its night lock, opens it during the day, crosses the sill and restores the open state on reload. Fixed bars still block passage. The M92 manual playtest confirmed that traversal works.
  - Release RPC confirmed the player walked from (90272, 84179) to (90272, 84178) with collision enabled and the south window on frame 1. The nearby barred window reported one fixed, closed pose.
- **Window traversal animation · P2 · Open.** During the M92 manual playtest, the player used the ordinary walking animation when passing through an eligible window. In vanilla the character grabs the ledge and climbs through. CE routes the crossing through `AG_JUMP_WINDOW` in `anim.c`. Preserve the working traversal verified in WORLD-003 when restoring the pose.
- **WORLD-004 — Destructible object HP not displayed on ordinary hover · P2 · Open.** During manual playtesting, the Shrouded Hills steam-engine control box became inspectable and showed its HP only while Ctrl was held. Ordinary hover also failed to show structural HP for chests and other containers.
  - **Expected.** Ordinary hover over the steam-engine control box, chests, other containers, and portals displays the object’s name and appropriate contextual information in the Classic HUD without Ctrl. Include current structural HP only where the original CE rules give the object applicable durability. Portals retain their original destructibility, including any door-specific exceptions. Preserve CE’s inspection and durability exceptions for other objects as well.
  - **Investigate.** In a future interaction-compatibility pass, trace object picking through to the HUD display. Assess hover inspection independently of ordinary click interaction and attack eligibility. Ctrl modifies forced-attack targeting only.
- **NPC-002 — Stationary church rats · P2 · Open.** Enter the Shrouded Hills church and observe the rats near the steam engine. They remain stationary instead of exhibiting their original movement. Ambient NPC movement goals, standpoints or script activation may be involved.
- **QUEST-004 — Steam-engine control box · Resolved.** The installed control box takes structural damage. Its Bust script damages the adjacent engine, whose own Bust script sets flag 1017. The player accepted quest 1034 at dialogue line 105, broke the box, and returned to Jongle through response 52. Line 121 completed the quest and transferred two healing potions. Breaking the box before accepting also enabled the original response 106.

#### Combat targeting and loot

- **COMBAT-003 — Overlapping actors obstruct target selection · Resolved in M88-R.** The ordinary pick follows sprite opacity, scale, depth order and roof occlusion, as in CE’s `sub_43D9F0`. Middle-click adds an explicit way to cycle through overlapping actors. Hover and attack use the same selected identity. The bridge regression selects both living actors before repeating the check on their corpses.
- **COMBAT-004 — Combat cursor persists after combat · Resolved in M88-R.** Leaving combat clears the pending attack order and hover target. The HUD reads the current stance and hovered target each time it chooses a cursor. The control-box regression exits with an outstanding repeat and verifies that the attack cursor and further strikes stop.
- **COMBAT-005 — Repeated clicks on destructible scenery · Resolved in M88-R.** Ctrl + left-click orders an attack. In real time, further strikes use the weapon cooldown and stop when the object breaks or the player cancels the order. During an active turn, ordinary and fast turn-based combat both spend AP for one strike per order. This follows CE’s enabled auto-attack path in `anim.c` (`sub_429760`). The installed control-box regression exercises all three modes.
- **COMBAT-006 — Ordinary walls selectable with spells, grenades and potions · P2 · Open.** M101 first reproduced wall selection in the Crash Site cave. M106 native play reproduced it with spells, hotbar grenades and potions. Ordinary melee, bow and firearm targeting behaved normally. The M88-R weapon regression rejects an ordinary wall and accepts a forced attack on a damageable control box.
  - **Shared hover path.** With an ability selected, `InteractiveWorld::update_hover` accepts the frontmost opaque raster from `pick_raster` and filters for eligible objects only for Pick Locks. A visible wall can therefore become the hover object before the selected spell or consumable has checked its target rules.
  - **Click resolution.** Ground-targeted spells project the pointer to a map tile. A grenade can use the picked object's tile as its destination. Potions check for a living recipient. These paths can produce the same wall highlight with different cast outcomes. The reports establish selectable walls. Damage to a wall or consumption of a potion on a wall remains unverified. A future correction should apply the selected ability's object filters during hover and preserve ground targeting for area effects.
- **COMBAT-009 — Entering combat leaves the player in the exploration pose · P2 · Open.** In the fresh native campaign, pressing `R` changed combat mode but left the player sprite in its ordinary stance, both unarmed and with a staff or other weapon equipped. Expect an unarmed combat stance or a visibly drawn equipped weapon with the appropriate original animation. Trace stance entry through weapon visibility and idle/draw animation selection in CE and Arcanum-RS. UI-014 covers the separate AP display.
- **COMBAT-007 — Friendly combat targeting · Resolved in M91-R.** The combat cursor and attack order now check party allegiance, including controlled followers and allied summons. An ordinary click in combat stance leaves a living ally unharmed. Ctrl + click permits an intentional attack through the same combat path. Arcanum-RS uses Ctrl for the override that CE checks with Alt in `sub_54ED30`. After Virgil joined, RPC rejected an ordinary attack. A forced order produced a player attack roll against him.
- **INV-004 — Empty loot piles remain visible · Resolved in M88-R.** Cleanup previously considered only generated piles. Transfers and Take All now apply CE’s `sub_463540` rule to authored junk piles too. An empty pile disappears. A sole remaining item moves to the pile tile with its original ID. The Crash Site Cave regression covers a rejected transfer, individual transfers, Take All and reload. Live RPC confirmed the pile’s removal and pickup of the surviving item.

M88-R native pointer appearance, middle-click routing and manual gameplay acceptance remain unverified.

#### Classic HUD

- **UI-023 — Geoffrey Tarellond-Ashe’s name displays as “NPC” during dialogue · P2 · Visual/UI parity · Open.** During native play at the Ashbury cemetery, the Classic HUD labelled Geoffrey “NPC”. His portrait, reaction of 57 (Neutral), level 12, health (53/53) and fatigue (53/57) displayed correctly. A dialogue response addressed him as Geoffrey. The HUD should show his proper name according to vanilla name-resolution behaviour.
  - **Possible cause.** The HUD or dialogue speaker path may resolve the actor’s name inconsistently. The cause and any impact on other named NPCs remain unverified. This finding is outside M104-R.
  - **Native evidence.** `Screenshot_2026-12-02_22-23-21.webp`
- **UI-022 — NPC disposition on ordinary hover · Accepted in native play in M102-R.** The previous HUD showed only the NPC's name. In the player's 800×600 original-game capture, Virgil shows `Reaction: 197 (Love)` and `Level: 100`. In the 1280×720 Arcanum-RS capture he shows `Reaction: 61 (Courteous)` and `Level: 1`. Both place the portrait on the left, the white reaction beneath the name, the level on the right and the gauges below. The player confirmed the presentation and clearing on pointer exit. Installed-data checks cover live score changes from Beauty, equipment, reputation and dialogue.
  - **P2 · Prowling awareness.** Prowling suppresses disposition and Detect Alignment. The HUD shows the installed prowling label. CE also grades the examined NPC's ability to see and hear the PC. The engine lacks that combined awareness query.
  - **P2 · Personal hostility.** CE's `reaction_get` returns zero when the NPC has placed the PC on its personal hostility list. Arcanum-RS tracks encounter participants and numeric reaction but lacks this distinct AI memory.
- **UI-021 — Inventory item classification indicators · Accepted in native play in M103-R.** Classic examination uses the original item-class ART, magickal and hexed name colors, and separate property, power, speed, weight and condition fields. The player's vanilla Charmed Great Sword and Arcanum-RS Magick Staff kept their blue names and classification icons after identification. Both revealed the enchantment and available magick power in the bottom message pane. The player confirmed the Classic presentation against vanilla.
- **UI-018 — Empty ammunition counter · P2 · Open.** During native play, the rectangular counter beside the lower-left health meter stayed empty. In vanilla, it shows the ammunition icon for the equipped weapon and the player's total available quantity of that ammunition type.
  - The Tesla Gun and tesla rod show charges, all bows show arrows, pistols and other bullet-firing firearms show bullets, and the Flamethrower shows fuel.
  - With no ammunition-consuming weapon equipped, the counter shows the player's gold. An equipped magical weapon that uses no ammunition and has a positive `OBJ_F_ITEM_MANA_STORE` shows its stored energy and the mana icon.
  - The icon and count should reflect changes immediately when the player equips or unequips a weapon, fires, otherwise consumes ammunition, or buys, sells or transfers ammunition. Use `intgame_counters_refresh` and `intgame_ammo_icon_refresh` in CE's `src/ui/intgame.c` as the references for quantity selection, icon artwork and placement.
- **Classic HUD draw-count test · Resolved.** M82-R restored the clock pointer, but the test still expected 35 draws. M85-R and master `b48a180` submitted the same 36 draws at 100%. CE's `intgame_clock_refresh` draws interface ART 216 (`TimePnts.ART`) over the time strip. The corrected check asserts the exact total and the order of the clock face, strip and pointer at all four tested scales.
- **UI-011 — Missing level-up notification on the character-sheet button · P2 · Deferred.** Gain a level and leave character points unspent. The Classic character-sheet HUD button should turn red, but its appearance does not change. Check the level-up notification state and its button artwork in a later UI compatibility pass. [UI-006](#ui-006--missing-inventory-change-notification) tracks the separate inventory-button notification.
  - **Fresh native campaign.** Gaining a level produced neither the level-up jingle nor the upper-HUD character-sheet button's red state. Check which original level/point events dispatch the sound and select the artwork, and whether viewing the sheet or spending points acknowledges the button.
- **UI-012 — Missing experience progress bar · P2 · Open.** With the Classic HUD visible, gain XP and check progress toward the next level. The original experience progress indicator is absent. Check the original HUD artwork and how it reflects authoritative XP and level state. Any restoration should use the shared theme components and bindings.
- **UI-013 — Written documents lack their original viewer · Corrected in M89-R, awaiting manual acceptance.** Manual playtesting found the world still visible after reading an item. RPC reported the resolved document, but the HUD omitted the reader’s paper and text from its draw list. Both layers now draw over the gameplay area. An offscreen Vulkan regression matched Joachim’s rendered note to its original paper and ink. Installed-data tests cover the book’s page arrows, pointer capture, closing the reader, and the original newspaper artwork and text. For manual acceptance, open a note or newspaper from inventory, turn a book forward and back, and close the reader using its lens or Escape.
- **UI-014 — Action-point indicators appear late · P2 · Corrected, awaiting manual acceptance.** Earlier playtesting found that the AP counter and bar appeared only after a subsequent action or state transition. In the latest native playtest, pressing `R` to enter turn-based or fast turn-based combat left the AP bar hidden until the second turn.
  - **Expected HUD behavior.** Pressing `R` to enter either turn-based stance should show the bar and counter immediately, even before an opponent joins. Both stay visible at zero AP and while another combatant acts. If an enemy acts first, show a waiting-for-turn state, then display the player's actual AP as soon as their turn starts.
  - Combat stance controls visibility. Turn ownership determines the waiting state, and AP determines the count. Displaying the indicators must preserve encounter creation, scheduling and turn order, including who acts first.
  - The HUD previously required an encounter participant list before showing AP. It now previews the player's Speed (minimum five) on stance entry, shows “0 AP (waiting)” while another actor takes a turn, and reads the player's remaining AP on their turn.
- **UI-015 — Character-sheet world preview extends beyond the glass · P2 · Cosmetic · Open.** The Classic character-sheet world preview renders outside its intended circular glass aperture. It should be clipped to the original circular opening. The reference is the original Arcanum/CE character-sheet composition. This is a visual clipping issue with no known input defect, deferred to a future Classic UI polish milestone.
- **UI-017 — UI text rasterization and scaling fidelity · P2 · Cosmetic · Open.** At 800×600, manual playtesting found text in the Classic written-document viewer noticeably less crisp than in vanilla Arcanum, particularly in *The Orcish Question*.
  - **Expected.** Original bitmap fonts retain their intended sharpness, proportions, spacing, and readability across supported resolutions and UI scales.
  - **Future Classic UI polish.** This cosmetic issue is nonblocking. The cause is unconfirmed. Compare the viewer with Arcanum-CE’s original font rendering, including glyph sampling, texture filtering, and scaling behavior.
- **UI-019 — Incorrect colors in the Classic skills panel · P2 · Open.** Opening the lower HUD skills panel showed visibly distorted colors on Pick Pocket, Repair and other active skills compared with vanilla. A palette mismatch is one possible cause. Compare the original ART, palette selection and transparency with CE, then trace how the Classic HUD renders those assets.
- **UI-020 — Missing introductory page for schematic disciplines · P2 · Open.** In the Classic crafting interface, selecting a technological discipline showed the game-world view where the introductory page should appear. In vanilla, the first page shows the discipline's general description and artwork. From there the player can turn to that discipline's recipes. Compare the page background, content and navigation with CE's schematic book.

#### World map

- **INPUT-002 — WASD does not scroll the world map · P2 · Open.** Open the world map and try scrolling with the arrow keys, then with WASD. Arrows scroll the map, but WASD has no effect. Both should pan the map as they do the normal camera. Compare the world map’s directional input bindings with the camera bindings.

### LOCK-001 — Remaining access dependencies

- **Priority:** P2 | **Status:** Deferred
- Key checks read carried keys and authored key-ring entries. Automatic collection into rings and follower key sharing remain open. Eligible locked containers can be broken open.
  - **Fresh native campaign.** With a keyring acquired, newly collected eligible keys did not automatically enter it. Verify CE's handling of keys already owned when the ring is acquired, subsequent pickups, capacity and multiple rings. Compare key identities, ring contents and lock access after save/load.
- Pick Locks and Unlocking Cantrip change the original lock bit. Ordinary use still checks jam, magical hold and original Unlock and Use scripts. A successful Cantrip on a jammed lock leaves it jammed.
- Lock attempts expose the authored guard notification, loudness and outcome. Guard hearing, Catching Thief scripts and responses to lock attempts remain deferred. Difficulty adjustments for lockpicking, timed equipment enchantments and party-assisted skill use are deferred. The pick delay represents the original work interval. Lockpicking still lacks a dedicated character pose. Cantrip uses its original caster and target EyeCandy. Other spell execution and character dependencies are tracked in MAG-001 and PROG-001.
- Unsupported script operations still refuse access. Bates Mansion's pedestrian gate has key ID 64 and Unlock script 1151. With global flag 1024 set, the script requests attachment removal at statement 1. The engine reports that dependency even with the right key. Its timed gate-control branch also needs the event scheduler. Container Use and Unlock checks support read-only predicates.

### TRADE-001 — Merchant service and equipment dependencies

- **Priority:** P2 | **Status:** Deferred
- Classic barter accepts a merchant item dropped on the original gambling box. NPC equipment selection and inventory scripts with unsupported side effects need their corresponding gameplay systems. A purchase predicate that the interpreter cannot evaluate rejects the sale. Shop stock uses original item records and probability tables for replacement.
- **Wise Woman identification · Accepted in native play in M103-R.** The installed Shrouded Hills dialogue offers the service through its original Intelligence branches. The player's vanilla captures show the sword identification taking gold from 80,518 to 80,418. In Arcanum-RS, identifying a staff took gold from 50,527 to 50,427 and changed the quote to the already-identified reply. The player confirmed the result. The installed-data regression also covers insufficient funds, repeat attempts and Divine Magick on an equipped Ring of Protection. The ring's actual armor and resistance bonuses apply before identification and persist through the reveal.

### TRADE-002 — Barter dialogue response requires a second click

- **P2 · Open.** Speak to a merchant who offers the original **Barter** response, such as the Wise Woman. Click that response once and wait for the trading interface. The player reports that it opens only after a second click.
- **Expected.** A single click on the available **Barter** response opens trading with the speaking merchant.
- **Investigate.** Trace the first click through shared dialogue action dispatch and merchant service activation. Check when the accepted response requests trading and when the trading interface opens.

### TRADE-003 — Ammunition quantity selection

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

- **P2 · Open.** Entering the shop in Tarant did not reproduce its original Void-associated soundtrack. Compare the interior's authored sound scheme and track with the scheme selected on entry. The playtest did not identify a scheme number or establish a connection to AUD-002.

### AUD-001 — Missing resources in the authored wasteland scheme

- **Priority:** P2 | **Status:** Open
- The installed `sound/schemelist.mes` entries 4300–4302 reference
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
- **Priority:** P2 | **Status:** Open
- **Observed:** M63-R manual playtest.
- **Reproduce:** Open the world map and hover over a discovered location, e.g. Vendigroth Ruins.
- **Actual:** The location description appears beneath the map panel; the bottom HUD remains empty.
- **Expected:** Contextual location information appears in the bottom HUD, following CE behavior.
- **Investigation:** Shared contextual-description rendering, panel layout and HUD state. Root cause unconfirmed.
- **Target:** M64-R if the shared hover mechanism is already being modified; otherwise UI compatibility sweep.

### WORLD-001 — Incomplete window rendering

- **Restored in M92.** The portal importer required a door wall piece and dropped window leaves before scene preparation. It now orders a window after its matching wall and reads its ART, rotation, frame and offset from the original record. The Shrouded Hills fixtures cover the two-frame village window and one-frame barred window. Native appearance and hover presentation await manual acceptance.

### WORLD-007 — Outdoor lanterns and street lamps fail to illuminate their surroundings at night

- **P2 · Open.** During native playtesting in Tarant, street lamps and lanterns left nearby terrain and objects dark at night. This issue covers outdoor lamp lighting across maps. Tarant is the confirmed observation.
- **Expected behavior.** Outdoor lamps and lanterns should activate according to their original day/night rules and cast light on surrounding terrain and objects.
- **Investigation.** Compare a placed lamp before and after nightfall in vanilla or Arcanum-CE and Arcanum-RS. Check its original light-source definition, object flags and artwork. Trace static and object-attached light sources from import through day/night activation to the renderer. Compare the radius, intensity and color on nearby terrain and objects to identify where the illumination diverges.
- Track the Bates Mansion lighting and shadow baselines separately unless investigation establishes a shared cause.

### UI-004 — World map HUD toggle
- Priority: P2
- Clicking the world map HUD button while the map is open does not close it.
- Escape closes the map correctly.
- Investigate modal input routing and shared toggle behavior.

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

- **P1 · Open · Confirmed quest-item loss in native play.** The Black Root innkeeper sent the player to the local smith for a strongbox. With the player’s inventory full, the smith attempted the handoff. The strongbox appeared neither in inventory nor on the ground beneath the player’s sprite. The player could not retrieve it. Its final owner, location and persistence are unknown.
- **Expected vanilla behavior.** If the inventory is full when a script or NPC dialogue gives the player an item, the item drops on the ground beneath the player’s sprite. It retains its original identity and properties and can be picked up.
- **Scope and investigation.** Black Root is the confirmed reproduction. A defect in the shared transfer could make other unique quest items irretrievable. Trace the smith’s installed dialogue and transfer script through the shared transaction, and locate the full-inventory fallback in CE. Follow the same item ID through the capacity check, ownership change and ground placement to distinguish rejection, destruction and inaccessible placement. Preserve the authored dialogue and quest flags.
- **Regression coverage to add.** Exercise the full-inventory handoff with the strongbox, other NPC gifts, quest rewards and direct scripted item deliveries. Verify stacking, tile collision and pickup, then check the item’s identity, ownership and retrievability after save/load and sector reactivation.

### UI-008 — Quick-access hotbar

- **M94 · Partial native acceptance · Open.** The player successfully activated assigned spells with keys `1`–`0`. The ten Classic slots hold learned spells, active skills or owned item instances. Installed regressions exercise the mage loadout, matching potion replacement, scroll casting without learning the spell, targeted shovel and lockpick selection, and grenade, Molotov and dynamite use. Drag feedback, quantity placement and scaling still await native acceptance.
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

### WORLD — Missing merchant signs

- **Restored in M92.** The importer rejected scenery with the original town-map marking flag. Ordinary hover reads the placed description and adds a local map note unless a marker already covers that point. Fixtures cover Jongle's Enchantments in Shrouded Hills and both Castleton's General Store and the Wellington Gentlemen's Club in Tarant. All three have original artwork, distinct offsets and descriptions, and no Use script. Native visibility, picking and HUD presentation await manual acceptance.
  - Release RPC reported all three signs eligible for scene submission. Installed Rust checks picked exposed sign pixels through the ordinary depth and alpha tests and read the authored shop names.

### UI — Local map toggle
- Priority: P2
- Clicking the local map HUD button opens the map but does not close it.
- Escape works.
- Investigate alongside the existing world-map toggle issue through shared modal input routing.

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
- The game world remains visible around the pause menu.
- Render a black background outside the menu artwork.
- Preserve existing menu dimensions and scaling.

### SAVE — New save name entry
- Priority: P2
- Clicking New requires an additional click on the green confirmation arrow before entering a save name.

### HUD — Day/night indicator artwork

- **Resolved in M82-R.** The GameClock binding drew the strips onto a one-pixel surface. It now uses the theme aperture, the original day and eight moon strips, and the clock pointer. Native captures cover afternoon, evening and morning, including after a save, restart and map change.

### Recovery and rest presentation

- **MOVE-003 — Collapsed pose persists after fatigue recovers · P2 · Open.** In the fresh native campaign, the player collapsed at zero or negative fatigue. At 1 or more fatigue, movement resumed, but the collapsed sprite slid across the terrain without a walking animation. Changing areas restored the standing and walking animations.
  - On regaining consciousness the actor should get up and select the appropriate idle or movement animation in the same area. Compare the normal fatigue-recovery callback, animation goals, pose flags and walking-animation selection with actor-state reconstruction on a map transition. Preserve the observed fatigue recovery and restored movement.
- **P2, deferred.** Rest uses the original selector and hourly healing. The bed pose, sleep fade and follower sleep notifications need animation and party integration. See [MAP-004](#map-004--random-encounters-during-world-map-travel) for overland encounter transitions.
- Recovery items dispatch their installed Use SCR or supported Item_Used program. Unsupported scripted operations report their dependency and leave the item in the backpack. Remaining non-recovery device programs need their respective gameplay systems. Recruit inventory uses the shared transfer and equipment transactions.

### AUDIO — Incorrect inventory opening sound
- Priority: P2
- Opening inventory plays a different sound from vanilla.
- Verify the original sound ID and activation event against CE.
- Preserve the existing audio event and mixer architecture.

## Historical issues requiring revalidation

The M61 rollback removed the first M62–M64 implementation. The following observations must not be assumed to affect the reworked engine until reproduced.

| ID | Priority | Observation / reproduction | Expected behavior |
| --- | --- | --- | --- |
| MAP-001 | P2 | Open Tarant's local map. An earlier build reported `townmap/tarant/tarant.tmi: invalid atlas tile grid`. | Decode and display the original local atlas through normal VFS precedence. |
| NPC-001 | P2 | Recheck Tulla Interior and previously unresolved scaled NPC/creature appearances against CE. | Resolve original appearance data through the generic mobile renderer. |
| UI-002 | P2 | Inspect the top HUD time/sky display. M63-R screenshots show an empty pale field. Determine whether this is an inactive component or a rendering discrepancy. | Display the applicable original ART/state once its dependencies are available. |

## Deferred gameplay dependencies

These are planned capabilities, not regressions. Implement in their own milestones rather than attempting to fix them through UI workarounds.

- **M64-R:** interactive inventory rearrangement, transfers, Take All, Arrange, ground pickup/drop and drag cancellation; developer unlocking of ordinary locked containers (verify existing command behavior first).
- **Inventory extensions:** generated loot, consumption, decay and scripted inventory behavior as their dependencies become available.
- **Later systems:** combat, broader script and spell execution, and uses of crafted devices.
- **Use action:** the inventory Use box accepts original lockpicks. Other targeted items need their own gameplay mechanics.

### Pending campaign checks and optional field repair

- **Grave digging · Campaign test pending.** M94 runs the shovel's SCR 2942 against an original grave. The changed artwork and replacement Use script survive a reload. The specific quest outcomes at Caladon and Roseborough still need a campaign check.
- **Tulla mural and plate puzzle · Campaign test pending.** When the main quest reaches Tulla, compare the mural and plate interactions with the original scripts. Verify the required order and resulting puzzle state changes.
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

- **Dynamic actor shadows (M93).** A caster used to stay at its authored spawn tile after its NPC moved or disappeared. Shadow membership now follows the active raster, including follower and summoned critter placements. Movement samples the sprite's current gait offset against the original light lookup. CE's `object_draw` skips flat bodies, `sub_42FF40` sets the flat flag as a death animation finishes, and the decay event destroys the object. The shadow pass follows those transitions and derives membership anew when loading a save or activating sectors. Native visual acceptance is pending.
  - The installed Bates kitchen stride changed the directional mask with zero uploads on warm Vulkan replay. Tarant sector exit and reactivation, Virgil's relocation, scripted deactivation and corpse decay across restart passed. The full M93 installed suite passed 109 of 112 checks and reproduced the three historical preview failures listed above.
  - Live `objects` RPC reported a Tarant NPC authored at (62139, 65663) casting at (62137, 65648). After a trip to Bates and back, the same identity cast at the latter tile with the current nighttime masks.
- **NPC movement and scene activation (M87-R).** Walking previously reran sector activation for each successful step. A step now updates the actor's draw order, shade, target and occupancy, and moves its scheduled heartbeat to the new tile. Sector activation reconstructs the same state from saved placements when the active sectors change. The active actor index continues to limit corpse decay to present actors, and script-enabled actors use their effective flags for rendering, collision and combat targeting. [Installed replay and timings](PERFORMANCE_BASELINE.md#m87-r-npc-movement).
- **Warm sector changes (P2, deferred).** A Tarant camera traversal required 36 real activations with zero reads or evictions. Median time to a ready view was 31.10 ms and p95 was 60.96 ms. Check ordering and lighting preparation on genuine footprint changes before changing the streaming or GPU upload policy. At a fixed camera, CPU preparation of visible draws averaged 1.48–1.63 ms across the three tested locations. Frame presentation remains for manual acceptance.

- **CAM-001 and MOVE-002. Verified in M81-R.** WASD and arrows pan independently of the player. Scrolling works across the passive bottom HUD. The character name, save name and developer console accept WASD without moving the view. CE’s `scroll_speed_changed` uses 20 horizontal or 10 vertical pixels per normal isometric update. The playable engine uses a configurable screen-pixel rate in every direction. [Camera configuration](APPLICATION_CONFIG.md#settings-and-precedence)

- **M79 opening events and camera. Resolved.** A fresh campaign opens Virgil’s authored dialogue from his heartbeat. Scripted passengers fall and the original flat corpse poses expose Isaac’s camera and Wilhemina’s note. The independent camera stays put while walking and across save/load, and centers on map arrival. [Native reproduction](AGENT_WORKFLOW.md#crash-site-opening).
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
- Scenery-ART containers fail to render or open. M63-R reports generic classification and reachability corrections; verify ordinary locked containers still reject access.
- Inventory transfers lose object identity, duplicate items, or mutate state on rejected placements. M62-R reports atomic whole-object transactions across map changes and sector eviction.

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
