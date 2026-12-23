# NPC dialogue

## Follower manufacturing (M171)

The installed winning `dlg/01046magnus_shale_fist.dlg` in Arcanum5.dat
opens at 400 via S1046 Dialogue statement 5 in the Schemes save. Magnus
is prototype 17122, actor `2:799f51fcb9f0d31194190048543afaa6`. At level
12, reaction 57 and NPC prototype flags 0, the response passed the
intelligence and waiting tests. The unsupported response effect `su`
disabled 404. There is no smith flag, repair test or degree gate on it.

All eight installed orders require `wa 0` in follower dialogue and have
no next line. The first column of lines requires speech intelligence 5
or higher. The alternate requires 4 or lower.

| Speaker | Ordinary | Low intelligence | Replay |
|---|---|---|---|
| Magnus | D1046.404 | — | Mechanical 2, Smithy 2 |
| Vollinger | D1650.148 | 149 | Chemistry 2, Gunsmithy 3 |
| Franklin Payne | D1677.271 | 272 | Authored rows only |
| Sebastian | D2834.260 | — | Authored row only |
| Jayna Stiles | D2886.215 | 216 | Authored rows only |

CE `DIALOG_ACTION_SU` calls `dialog_copy_npc_order_ok_msg`. Result 7
leaves dialogue before `schematic_ui_toggle(npc, pc)`. RS rechecks the
active speaker, commits the reply once, delivers generic order OK (2100,
override 12020, with speech if resolved) and consumes one request for that
actor's book. Closing returns to play. The separate `ce` request still
opens the character sheet. See [checkpoints](SAVEGAMES.md#m171-follower-checkpoints).

## Follower responses (M170)

The original `ce` action was missing from the response parser. D1324.388
leads to Virgil's row 395, with 396 or 413 according to intelligence.
The normal condition checks still apply. The selected reply commits once,
prepares the generic 2100 acknowledgement (override 12020), ends dialogue
and requests the active speaker's sheet by persistent ID. This follows
CE `dialog.c`, `dialog_ui.c` and the return to main mode in
`charedit_ui.c`. Closing the sheet returns to play. Unrelated conversations
still block the character editor.

An ordinary `jo` or `uw` refusal uses the speaker's override at
`11999 + range_start / 100`, including its voice, then the gender-specific
NPC message table if absent. RS takes the first available generic line.
The single PC acknowledgement uses 600–699 and follows the original
failure link. A rejected attempt discards staged writes and never follows
the join reward link. Missing interaction facts, malformed actions and
other interpreter errors retain diagnostics.

| Follow check | NPC range start |
|---|---:|
| Player too good or too evil | 1600 / 1700 |
| Reaction at or below packet threshold | 1800 |
| Existing leader with equal or higher Charisma | 2600 |
| Party full or zero capacity | 2700 / 2800 |
| Player level too low | 2900 |

An unresolved original leader remains protected. Persuasion Master bypasses
the checks. The NPC forced flag bypasses packet and capacity checks after
the leader check. The dialogue force operand skips capacity. Scripted joins
retain their own bypass.

At D1046.194 Magnus uses `jo 0 198`. Evil Raethrys receives D1868.12016,
speech 20 (`sound/speech/01868/v20_m.mp3`) and [continue] to 201. The
eligible route reaches 198. See [checkpoints](SAVEGAMES.md#m170-follower-checkpoints).

## Trainer responses

See [regional coverage](TRAINER_COVERAGE.md) for the speaker lists.
CE `dialog.c` reads the first unsigned digit run and then a signed
integer (`sub_4167C0`). Thus `tr14-1` accepts Pick Locks training
through Apprentice. A negative threshold is an inclusive upper bound
on the magnitude. A positive threshold is an inclusive lower bound.
`tr` reads the tier and `sk` reads effective skill after modifiers
and attribute limits. Neither reads character points spent.

`T:` generates a menu and an unpaid quotation. Paying stages the
rank and both balances. Already trained and unqualified characters
get the corresponding generic reply. `et` checks Expert prerequisites
and jumps to a speaker-specific offer, whose own DLG sets the price.
For example D1727.18/20 use compact training guards and jump to
216/193. D1619 uses explicit conditions and a separate Haggle route.

## Starting and following a conversation

With Classic active, hover an NPC to read their description in the bottom HUD.
Left-click to approach and talk. Click a response to continue or leave.
**Escape** is reserved for [recovery and debug play](#dialogue-exits).
**[** and **]** change the shared interface scale
while dialogue is open. A small gold scroll thumb appears beside overflowing
speech. Scroll over that text or an overflowing reply panel. **Page Up** and
**Page Down** move within the current line. You can answer during playback.
The Voice slider under **Escape → Options → Sound**
controls dialogue volume.

The world picker selects NPCs by their visible original ART. The same route
planner used for other object interactions handles approach. Talk eligibility
and distance are checked at arrival. Both actors face each other when an
authored conversation opens. Classic places the NPC’s speech above their
sprite and the responses immediately above the bottom HUD, following CE
`tb.c`, `tc.c` and `dialog_ui.c`.

### Dialogue exits

Ordinary play follows the authored reply or script. An unpaid conversation
can also be left with **Escape** after a rejected reply or when no response
is available. This recovery path covers incomplete SCR support. With
`--debug`, Escape can also cancel a working unpaid conversation. Neither
mode can interrupt a pending fade continuation or bypass the paid-response
guard. Cancellation drops the uncommitted quote and keeps committed effects.
See [payment confirmation](#payment-confirmation) for attachment cleanup.

## Original resources

The effective object script array supplies the Dialogue attachment
(`SAP_DIALOG`), with the original prototype as fallback. The engine resolves
its numbered `scr/*.scr` resource in the VFS and uses the matching
`dlg/*.dlg` stem. SCR begins at statement zero. The shared interpreter
supports equality, signed less-than-or-equal, local and global flag tests,
daytime and NPC tests, the attachee's meeting history with the local PC,
tile-distance checks for the triggerer and attachee, player and global quest conditions,
assignment, addition, subtraction and random ranges,
flag and quest writes, branches, both return modes, and dialogue entry. It reads
literals, global state, attachment counters, and invocation-local temporary
variables. It reports unsupported instructions, invalid branches, and
execution beyond 1,000 statements with the failing statement and SCR source.

CE's `script_file_load_code` defines 132-byte statements with a condition
and two 44-byte actions. The resource flags are separate from the flags and
packed counters in each object's 12-byte attachment record. Nonzero resource
flags defer execution because traps, automatic removal, speech eligibility, and
movement triggers require their original event behavior. The existing literal
Use teleport decoder shares this framing. Unlock checks evaluate read-only
handlers against the current world script state. Static worlds initialize that
state to new-game defaults.

SCR action 37, `SAT_RANDOM`, reads its first two operands as numeric
bounds and assigns the inclusive result through the third operand. CE's
`random_between` accepts either bound order and consumes no draw for equal
bounds. The shared SCR setter handles invocation temporaries, global
variables and flags, and attachment counters. It follows CE's packed-word
writes and ignores immediate destinations. Per-PC variable and flag operands
remain deferred. Read-only unlock checks reject rolls that need to advance
the random stream.

The SCR stream uses the engine's xorshift generator independently of audio.
A successful transition commits its draws together with its other script
state. A rejected transition discards the staged draws and writes. Native
save/load resumes the committed stream. Saves from before this field was
introduced start a fresh stream. See [Native saves](SAVEGAMES.md).

A DLG record contains seven brace-delimited fields in CE order.

| Field | Contents |
| --- | --- |
| 1 | Stable numeric line ID |
| 2 | Speaker text for a male player, or player response text |
| 3 | Speaker text for a female player, or optional response gender (0 female, 1 male) |
| 4 | Blank for a speaker line. Positive response minimum Intelligence or negative maximum |
| 5 | Original speaker recording number, or response conditions |
| 6 | Response destination. Positive is an NPC line, zero closes, negative references a script continuation |
| 7 | Original effect string |

The parser accepts UTF-8 and Windows-1252, with CE-style `//` comments outside
fields. Responses are the following records in numeric order until the next
speaker line. The supported response tests use Charisma, Perception, alignment,
aptitude, race, level, skill, training, gold, reaction, whether the actors have met in
this session, and shared script state. The `gf`, `gv`, `lf`, and `lc` tests
compare the addressed global flag, global variable, attachment flag, and
attachment counter to the specified value. The same opcodes can write state
in a speaker or response effect list. See [Quests](QUESTS.md) for the
`qu`, `qa` and `qb` conditions and the `qu` effect.

Response effects run in source order before the destination. Speaker effects
run when entering the line, before building its choices. A zero destination
closes the conversation after applying the response effects. A negative
destination executes the Dialogue attachment at the absolute statement index.
An explicit continuation can return or open another dialogue line. Effects
from a rejected transition are discarded together with its staged script
writes. Runtime rejections leave the current conversation open and show the
reason in the NPC context area. Themes without that binding display the reason
with the speaker text. `dialogue.last_result` records the attempted response,
destination, effect, rejection stage and the SCR fault when applicable.
The implicit exit handler and the default floating reply on an
entry return remain deferred. Diagnostics retain the original return mode.

Unresolved conditions hide the associated responses and identify their line
IDs in diagnostics. A mixed effect list with an unsupported operation cannot
commit a partial set of writes. The existing text fallback can display
speaker lines with deferred gameplay effects. Alignment, reaction, gold, training and quest rewards commit through the shared character and inventory transaction. Generated T/ET trainer choices use the installed dialogue and original skill tiers. Declining the fee leaves training and gold intact.
The [quest giver's reaction](QUESTS.md) changes in the same transaction
as a new `qu` state. Later `re` effects and conditions see the updated value.
Plain `G:` greetings use the original class or race tables and available
character state. Several simple CE generic response directives use the installed `gd_*.mes`
tables. More complex directives depend on their corresponding gameplay systems.

For a PC response such as `Q:1000`, evaluate the original row's eligibility and
select the response ID from `rules/gamequest.mes` by player quest state. Effective
Intelligence ≤4 takes precedence, then reaction below 20, then normal. A −1
slot hides the choice. A selected row supplies text, effects and destination,
and can itself redirect to another quest. Missing targets and cycles appear in
the dialogue dependencies. See CE `quest_dialog_line` and `sub_416C10`.

CE parses the signed operand of `re` and `al` with `atoi` before using the
sign to select relative adjustment. A space between sign and digits makes
`re - 5` a zero adjustment, while `re -5` subtracts five. Both leave the
choice usable.

### Switching dialogue attachments

CE's `dialog_ui_process_option` runs the continuation before returning to
input. A nested `SAT_DIALOG` calls the dialogue UI directly. RS previously
closed the front conversation and waited for an unrelated timer to service
the speech queue. A requested redraw alone could not open the next turn.
During that interval, the world could receive input.

When a completed reply queues one dialogue for the same speaker's replacement
attachment, RS consumes it through `present_script_speech` before returning
from the reply. The existing opener resolves the new resources, checks the
speaker and evaluates live conditions. Older speech, sequences, floating
lines, other speakers, travel, written messages and blocking fades retain
their normal ordering. No dialogue data is cached across the switch.

The HUD invalidates the old response hit targets until it lays out the new
turn. Speaker, script and line together identify the scroll position since
both dialogues may start at line 1. The same voice dispatch handles the
replacement's opening turn and an ordinary greeting.

#### M157 timing and input checks

The player saw about 500 ms between selecting either destination and the
next dialogue in RS, with effectively immediate transitions in vanilla/UAP.
The release build previously returned from the reply with no conversation
active. Only a later `ResumeTimeReached` event presented the queued dialogue.
For stationary characters, sampled time to the earliest unrelated deadline
ranged from 40 to 2,000 ms, including 426 and 635 ms. These are scheduled
intervals. Other events can change them.

Optimized Rust measurements used the windowed production paths on the
i5-6300U with installed UAP and Classic at 1280×720, 100% scale. Each
checkpoint ran both routes in opposite order, with a first selection and
five repeats per route after cancellation. Timings cover response dispatch,
opening the destination and refreshing the HUD. They exclude the initial
conversation, idle wait and frame presentation.

| Median across both campaigns | Before | After |
|---|---:|---:|
| First selection per route and character (4) | 8.87 ms | 8.41 ms |
| Repeated selections (20) | 9.16 ms | 9.59 ms |
| Selections requiring a subsequent timer event | 24/24 | 0/24 |

Before the change, median nested execution including attachment changes
and passenger counting took 0.14 ms. Two SCR resolutions took 0.08 ms
combined, with 0.11 ms for reads and decoding. The destination DLG took
0.17 ms to read and decompress, 1.20 ms including parsing. Building the
turn and evaluating responses took 0.012 ms. Voice lookup and generic
messages took 0.29 ms. Neither opening line requested an audio clip.
The two inventory snapshots took 1.79 and 1.86 ms. Each state clone and
the response commit took under 0.05 ms at the median. HUD refresh took
3.03 ms. Both builds made eight VFS reads per selection. The improvement
comes from removing the wait.

The [Classic regression](../src/viewer/hud/dialogue.rs) checks repeated
hits on the old response bounds and a point outside the rows before
layout, debug cancellation before redraw, the paid Escape guard and single
charges and refunds. With the [isolated store](SAVEGAMES.md#m157-native-checkpoints)
and `ARCANUM_GAME_DIR` set, run
`cargo test --locked --features windowed --bin arcanum-rs installed_m157_rapid_dialogue_input -- --ignored`.
The player confirmed the railway input and responsiveness controls during
[M158 native acceptance](SAVEGAMES.md#m158-native-checkpoints).

### Scripted speech and map replies

CE `script_float_line` resolves the DLG against each speaker. RS now sends queued SAT_FLOAT_LINE (23) on an active NPC through the speaker's timed overhead caption and recording path. The speaker can be a spirit, as in S2768 → S2789 statement 9, line 1. This path remains independent of the M158 closing response, ordinary dialogue and SAT_PRINT_LINE (24) in the information box.

Dialogue entry checks a queued provocation and the current opposing side before opening a new conversation, in addition to the social hostility check. CE `ai_can_speak` rejects combat focus. Keep surrender, control and authored death speech available. A heartbeat must leave an active conversation or pending speaker handoff alone. Starting modal speech interrupts a walk order.

CE parses `L:` as response type 30 and uses PC-to-NPC generic text starting at 2300. Selection completes the response and clears dialogue before requesting the world page once. Classic consumes this with other completed interactions. The regular map, encounter and travel checks still apply. In D1324.250 response 251 is the map action, 252 or 253 is the Intelligence-dependent decline. S1328 sets f2380 when Virgil crosses, regardless of the choice.

### Absent floating replies

The winning D2792 omits line 179. Revealing the lie to Fahrkus at response 81 requests `fl 179 ,co`. RS previously rejected the entire response, so combat never started. CE `DIALOG_ACTION_FL` calls `sub_413A30` and `sub_416840`. A failed line lookup yields a blank reply with speech ID −1 and control returns to the action loop. M160 skips the absent caption and voice while still executing subsequent effects. Invalid response targets, cycles and unsupported effects on existing lines still reject the transaction.

## Trading and scripted transfers

An available `B:` response opens the active NPC's inventory or nearby original substitute chest. Its response effects execute on selection. Closing barter follows the response destination with the current inventory and reaction. Classic reads its two panes, scroll controls, offer, portrait and purse from the shared HUD theme.

DLG `in` and `ni` inspect live ownership. Positive names search the PC and
then active followers. Negative names search the speaker and substitute stock.
An `in` action transfers that existing object from its current owner to the
speaker or, for a negative name, to the PC. CE skips a missing item. DLG `$$`
awards gold for positive values and transfers payment to the speaker for
negative values. SCR conditions 2 and 17 query gold and named items. Actions
35 and 41 change one actor's gold or move a named item between actors.
All writes for an interaction commit together after the destination and
inventory operations validate.

### Paid item services

The `ri` dialogue effect opens paid repair and `ii` opens identification.
Both use the Classic inventory service panel. Hover a carried or equipped
item to see the speaker's quote or refusal. Clicking the item pays for
one service. Closing the panel continues at the response destination.

CE's `DIALOG_ACTION_RI` selects `INVEN_UI_MODE_NPC_REPAIR`. Following
`sub_578760`, the provider halves the condition-adjusted resale value
before multiplying by damage and dividing by maximum HP. The minimum
fee is two coins. Undamaged items are refused. Only a Master can repair
a broken item, which counts as fully damaged for the quote.

As in `skill_perform_repair_service`, the provider's Repair skill sets
the number of points restored and training determines permanent wear.
A paid repair always succeeds but can leave damage. It spends no player
action points or Fate. Item condition and both gold balances update together.
Identification still costs 100 coins.

### Payment confirmation

Some DLG responses write a quantity one turn before collecting money. In
the [Vermillion Station scripts](SCR_COVERAGE.md#m157-group-visibility-and-ticket-reservations),
the refund menu checks only the quantity. Publishing it at the quote would
allow a free refund after Escape or a save followed by reload.

RS stages a single positive `gv` assignment from zero when the destination
offers both payment and cancellation and every authored response either
debits gold or clears that variable. This includes hidden responses. The
speaker line and its conditions see the staged value. Only the next
successful response can commit it, together with the live balance check,
payment and other effects. A decline runs its original cleanup. Rejection
keeps the quote open. The unpaid value never enters a campaign save.

Escape also handles a temporary replacement whose normal entry consists
only of optional no-ops, an unconditional literal action 6 and a return
that skips default behavior. If that replacement is still attached, RS
applies the redirect immediately so the next talk reaches the front
dialogue. This is an RS cancellation safeguard. Normal farewells use the
authored SCR continuation. General implicit exit scripts remain deferred.

## Voice packs and VFS overrides

Original recordings use `sound/speech/NNNNN/vS_m.mp3` and `vS_f.mp3`.
`NNNNN` is the five-digit dialogue script number, and `S` is the authored
recording number from field 5. For a female player the engine tries the female
recording before the male recording. A mod can replace an original recording
by mounting a file at that virtual path.

To map a recording to a DLG line ID, mount an optional
`dlg/<dialogue-stem>.voice.mes` beside the DLG resource. A map entry overrides
the original recording choice for that line. For example, for
`dlg/01324virgil.dlg` add `dlg/01324virgil.voice.mes` containing:

```text
{9}{sound/voices/my-pack/reply-9.wav}
```

Use a VFS-relative WAV or MP3 path. An empty value disables speech for the
line. The mapping can voice a line even if its DLG recording field is empty.
A missing mapped file is reported in dialogue diagnostics. The normal VFS
precedence applies to the DLG, map and recording independently. Use the
existing mod manifest and `[mods]` configuration to enable a dialogue or
voice pack.

### Speech lifetime

CE's `dialog_copy_npc_override_msg` replaces both the text and the speech
identity. The response tree stays on its original script. For example,
Magnus's DLG 1046 greeting can speak DLG 1868 row 11001, recording 15.
The override's own voice map applies. A generic MES message has no original
recording. An explicit mapping can still voice it.

On entry and each committed turn the world emits one voice command through
the normal sound queue. An unvoiced turn or ordinary exit stops the previous
clip. Synchronous replacements supersede that stop in the same event batch.
Layout, camera movement, rejected replies and scroll input emit no commands.
This follows CE's `dialog_ui_display` and `dialog_ui_speech_start`. Normal
speech stays up while a response is pending, even after audio ends.

CE's `dialog_ui_process_option` case 4 calls `dialog_ui_npc_say` before
closing the dialogue. RS presents a terminating `fl` line from the committed
transaction or a floating greeting with the speaker's stable identity.
The response handler records the old speech queue length before committing
effects, since a transfer or provocation can already publish staged speech.
It consumes a single new closing line for this speaker and script once.
The world projects the actor's current frame
through the camera, and the theme draws just the speech. CE's default and
the installed UAP `text duration` are six seconds. Expiry clears only the
caption. The recording can finish independently. Unrelated information-box
messages and ordered script speech sequences keep their existing paths.

### Adaptive dialogue layout

The Classic `dialogue-text` size of 200 × 200 reflects CE's `tb.c`.
The package width remains the compact starting width. The HUD measures
wrapped glyphs, line gaps and shadow in logical coordinates. A passage
taller than half the package height starts at about 45% of the world band
width. The response panel grows from the bottom. Speech can widen further
and use the remaining height between that panel and the top HUD. The
actor anchors the text, with the rectangle clamped inside the visible band.
The original bitmap and scalable presets can therefore break at different
words. The UAP comparison checks the full text and its position over the NPC.

The visible raster cache includes the wrap width and vertical slice.
Changing scale or window size remeasures the current text and clamps the
offset. The wheel is consumed only over an overflowing region, including
at either end of the range. Elsewhere it follows the usual input routing.
No extra dialogue branches or response actions are involved.

The [installed checks](SAVEGAMES.md#m158-native-checkpoints) use the
production Classic HUD at 800×600, 1280×720, 1920×1080, 903×973 and
1537×511, including both viewport corners. They compare the glyph string
and final raster slice with the selected turn. The mixer test decodes
installed clips without a sound device.

**M158 passed full native acceptance on 17 December 2026.** The player
confirmed opening voice playback, overhead closing speech, adaptive text
dimensions and scrolling through overflow without moving the camera.
Escape behavior and the railway regression controls also passed.

## Theme and diagnostics

Themes use the same HUD components and font definitions as inventory.
`dialogue_only = true` activates a component tree during dialogue. A root with this property is
placed in the shared band between the top and bottom HUDs. The
`dialogue-text` binding displays the speaker bubble. Five
`dialogue-response` bindings with `response = 0` through `4` define clickable
rows. Set `wrap = true` to wrap a response using the font metrics. Place
the rows with top-left anchors under a shared bottom-anchored dialogue
root to let the panel grow and scroll within the gameplay band. The
configured row sizes are minimums and the offsets set the gaps. Use `hover_text_color` for the available choice under the pointer.
`npc-context` displays messages and blocked-response feedback. A theme can
lay out the speaker's `npc-name`, `npc-detail`, `npc-level` and `npc-dead`
labels with the same bindings used for world hover. Themes that only bind
`npc-context` receive the combined examination text. Use `disabled_text_color` to
style a visible response with an unresolved action.

`rpc pos` includes `player.navigation.hovered_npc`, `dialogue.active`,
`dialogue.last_result`, `dialogue.farewell`, physical choice bounds in `ui.hud.dialogue_responses`,
scroll bounds and offsets in `ui.hud.dialogue_scroll`, and
`audio.output.active_voice`. The active conversation includes the
NPC identity, script attachment and entry statement, DLG source, current
line, `turn.speech_script`, `turn.speech_id`, resolved `turn.voice`,
available response IDs and unresolved dependencies.
`rpc resource dlg/01324virgil.dlg` and `rpc resource scr/01324virgil.scr`
report resource framing and VFS provenance. `rpc pos` includes committed
script state under `scripts`. Globals initialize to zero. Local state starts
from the original attachment and writes are stored by persistent object
identity and attachment point. It survives sector eviction, map changes and
native save/load. Conversations, invocation temporaries, and the session's
meeting history are transient. Diagnostic snapshots preserve the current
session's script state without capturing or restoring it.
