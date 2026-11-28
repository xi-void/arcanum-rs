# Agent workflow: Arcanum-RS diagnostics

This is a **compact command reference**, not a milestone test plan. `AGENTS.md` is authoritative for scope, editing, verification, GUI authorization, and Git ownership. Examples below show available mechanisms; **do not reenact historical playtests** to satisfy an unrelated milestone. Original technical details remain in Git history and the subsystem documents linked below.

## Default development loop

1. Inspect the relevant **Arcanum-CE implementation** and original installed SCR/DLG/prototype/rules resources. Identify the generic execution path and the defect.
2. **Edit Rust directly** with contextual patches. Do not generate Python/string-replacement source patches, GUI robots, or disposable test harnesses.
3. Run **focused Rust regression tests** for the actual mechanism, including rejected operations and persistence where applicable.
4. Use **existing RPC commands** for semantic scenario setup, engine transitions, diagnostics, and state inspection. Extend the shared command registry only when a necessary reusable capability is missing.
5. Reserve **native mouse/keyboard checks for explicit user authorization**. The user performs manual gameplay acceptance by default. A Rust or RPC test can prove nonvisual engine behavior, but not a specific GUI control. Report the distinction.

Prefer a short reproduction and a targeted fix over repeated traversal, full-session replays, screenshots, and wide test sweeps. Never set the expected final quest flag directly and claim that the original dialogue/script transition passed.

## Using the existing RPC process

Use an already running developer-enabled instance and its announced Unix socket whenever possible. Do not spawn a second Vulkan window or terminate a process that you do not own.

```sh
bin=target/release/arcanum-rs
sock=/tmp/arcanum-rs.REPLACE_ME/engine.sock
rpc() { "$bin" rpc "$sock" "$@"; }
rpc commands
rpc help objects
rpc pos
```

Only if runtime RPC is needed, no suitable instance exists, and launching it is permitted for the task, build and launch **one optimized** instance. This is for RPC; do not operate its GUI without authorization.

```sh
cargo build --locked --release --features windowed
rpc_dir=$(mktemp -d /tmp/arcanum-rs.XXXXXX)
chmod 700 "$rpc_dir"
target/release/arcanum-rs play --debug --rpc "$rpc_dir/engine.sock"
```

This uses the configured installation; see [application configuration](APPLICATION_CONFIG.md). In a second terminal set `sock` to the created path. Reuse the process for related checks. Finish with `rpc quit`; remove the empty socket directory after the process exits. Developer mode and RPC must remain disabled in normal configurations.

## Runtime inspection and world state

```sh
rpc commands                         # Discover supported commands and schemas
rpc help player
rpc maps Tulla
rpc pos                              # World, player, scripts, dialogue, quests, UI
rpc sectors                          # Cached, required, speculative sectors
rpc objects category npc
rpc objects near 28446 31171 1
rpc objects id 32682017212:7
rpc resource 'proto/001021 - wall.pro'
rpc trace on
rpc events
```

Inspect `pos.result.streaming` and `camera.view_ready` before interpreting a newly loaded location. Use `objects` for stable original identities, authored/effective fields, collision, attachments, and source provenance. Use `resource` to verify VFS winners and overrides. Prefer `jq` projections of relevant fields over dumping entire state trees repeatedly.

For **focused setup**, `coc MAP [X Y]`, `teleport X Y`, `settime HOUR`, `tcl`, developer `player` commands, and isolated saves may be useful. All mutate the real simulation, not a separate test model. Record setup changes and verify the actual transition under test through its production engine action, not by manufacturing its resulting state.

## Dialogue, scripts, quests, and followers

- Inspect `rpc pos` fields such as `dialogue.active`, `dialogue.last_result`, `scripts.last_call`, `scripts.followers`, `quests`, `npc_events`, and `player.navigation` when present. Match identifiers and winning SCR/DLG files to CE's interpreter and event dispatch.
- `dialogue.last_result` can expose the entry/response, destination, effect, stage, and script fault. Compare preconditions and committed effects, then add a focused regression reproducing the missing interpreter behavior.
- Discover which **semantic dialogue or interaction operations are actually implemented** via `rpc commands`; do not invent commands or substitute GUI-coordinate clicking. Add a minimal shared-registry operation only if its reusable value justifies it.
- Party identity, script flags, item transfers, and quest state must persist by the same rules as normal gameplay. Test both successful transitions and rejection/idempotency.

See [dialogue](DIALOGUE.md), [quests](QUESTS.md), and [original mobiles](ORIGINAL_MOBILE_OBJECTS.md).

## Gameplay testing commands

Use `rpc help player` and [developer console commands](DEVELOPER_CONSOLE.md) for documented grants and God Mode. Examples include `player addgold`, `player additem`, `player addxp`, `player addpoints`, `player learnspells`, and `player learntech`. Confirm effects using `inventory`, `itemowner`, `progression`, `combat`, and quest/script diagnostics. Gold and items must use the authoritative inventory transaction system.

## Inventory and character state

```sh
rpc inventory
rpc inventory OWNER_ID
rpc itemowner ITEM_ID
rpc progression
rpc combat
```

Existing commands also include `pickup`, `drop`, `transfer`, `transferqty`, `equip`, and `unequip`; inspect `rpc help COMMAND` for exact arguments before mutating state. Inventory queries expose current ownership, quantities, equipment, money, and character-derived data. Preserve stable identities, transactional rejection, save/load behavior, and original VFS provenance. Use prepared fixtures rather than automating the Classic inventory UI.

## Asynchronous RPC operations and snapshots

A result with `status: completed` has finished; `accepted` means queued. For accepted operations with tokens, poll `rpc operation TOKEN` until completed or failed, with a bounded deadline. Inspect structured `error` details on failure. After a timeout, **query current state before retrying**, especially for toggles, transfers, or other mutations that may already have executed. Client exit codes are 0 for completed/accepted, 1 for structured failure, and 2 for protocol/transport/usage failure.

`rpc snapshot` and `rpc restore` support limited diagnostic context, **not complete campaign saves**. See [machine diagnostics](MACHINE_DIAGNOSTICS.md) for schema and limitations; use normal save/load for persistent gameplay assertions. Keep snapshots and outputs in ignored `target/` paths.

## World compatibility scanner

`world-scan` checks installed content without launching the GUI. Compare equal scope, VFS precedence, and schema versions; fewer warnings with reduced evaluated coverage are not an improvement.

```sh
game="$HOME/Work/arcanum-ce-test"
target/release/arcanum-rs world-scan "$game" --examples 32
target/release/arcanum-rs world-scan "$game" --map 5000 --summary
```

See [world compatibility research](WORLD_COMPATIBILITY_RESEARCH.md) and [baseline summaries](WORLD_COMPATIBILITY_BASELINES.json). Do not run full-world scans repeatedly during a small script correction.

## Combat

`rpc combat` reports combat mode, turn/round/AP, actors, damage channels, ammunition, event history, projectiles, and poses. Inspect `pos.result.player.navigation.ability` for spell targeting, costs, and resolution. Use focused fixtures and CE references; native attacks and spell clicks require explicit authorization. Consult [machine diagnostics](MACHINE_DIAGNOSTICS.md) for supported fields.

## Character progression and alignment

Use `rpc progression`, `rpc inventory`, and [developer console commands](DEVELOPER_CONSOLE.md) to inspect attributes, skills, XP, spells, tech degrees, aptitude, and alignment. Verify derived state and persistent learning through Rust tests and RPC. The normal character-sheet UI is a separate manual acceptance concern.

## Shrouded Hills interaction check

Historical Ristezze, Doc Roberts, Owens/Lukan, Joachim/Virgil, Jongle, and bridge-gate reproduction notes are available in the prior Git revision of this file and the current [dialogue](DIALOGUE.md), [quests](QUESTS.md), and [known issues](KNOWN_ISSUES.md) records. Use those identifiers **only as test fixtures**. Trace CE and original scripts rather than creating location-specific engine fixes. Do not replay old mouse-click routes.

## Validation and reporting

Run targeted Rust tests as work proceeds. Before completion run appropriate formatting, strict Clippy, relevant test suites/installed-data checks, and Linux builds, without needlessly repeating the full suite. Separate known baseline failures from new regressions. Use Vulkan only for genuinely visual changes; do not require a GPU for nonvisual tests.

Report briefly: root cause and CE/resource reference, code changes, **Rust vs RPC vs native** verification, remaining issues, and manual reproduction when needed. Update `docs/KNOWN_ISSUES.md`. Leave Git integration entirely to the user. **Never claim GUI testing that did not occur.**
