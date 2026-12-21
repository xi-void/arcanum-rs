# Machine-readable diagnostics

For development recipes and the Milestone 59 compatibility baseline, see the
[agent workflow guide](AGENT_WORKFLOW.md).

Arcanum-RS uses one developer registry for the console and for local automation.
Both dispatch typed engine requests and consume the same structured result.
The socket worker handles framing and I/O. The Vulkan window event thread
executes the commands and applies gameplay changes.

## Launch and discover

Run this from the repository. Use a new private socket directory per session.

```sh
cargo build --locked --release --features windowed
rpc_dir=$(mktemp -d /tmp/arcanum-rs.XXXXXX)
mkdir -p target/visual-checks/milestone-59
printf '%s\n' "$rpc_dir/engine.sock"
target/release/arcanum-rs play "$HOME/Work/arcanum-ce-test" --debug \
  --rpc "$rpc_dir/engine.sock" --diagnostics target/visual-checks/milestone-59
```

In another terminal, set `sock` to the printed path. The client emits one JSON
response on stdout. Exit code 0 is a completed or accepted request, 1 is a
structured failure, and 2 is a usage, transport, or protocol error.

```sh
bin=target/release/arcanum-rs
"$bin" rpc "$sock" commands
"$bin" rpc "$sock" help objects
"$bin" rpc "$sock" --id 10 trace on
"$bin" rpc "$sock" --id 11 pos
"$bin" rpc "$sock" --id 12 coc Tulla
"$bin" rpc "$sock" sectors
"$bin" rpc "$sock" objects near 28446 31171 1
"$bin" rpc "$sock" objects id 32682017212:7
"$bin" rpc "$sock" resource 'proto/001021 - wall.pro'
"$bin" rpc "$sock" resource art/wall/txxbseu1.art 0
```

`commands` lists aliases, typed argument descriptions and constraints,
mutation and world requirements, and result fields. The original
[console guide](DEVELOPER_CONSOLE.md) explains the gameplay operations.

The protocol is version 1. Send one UTF-8 JSON line and read one JSON response
line per Unix socket connection. Sequential requests reuse the running game.
Set a distinct unsigned integer `id` for correlation. The CLI's `--id`
defaults to 1.

```json
{"version":1,"id":42,"command":"resource","args":["art/wall/txxbseu1.art","0"]}
```

A successful response has the canonical command name, the request ID, a
`completed` or `accepted` status, a `result`, and a `warnings` array.
Failures use `status: "failed"` with `error.code` and `error.message`.
Provenance can appear in `error.details`, for example when a resource has
candidates but none is eligible. Malformed messages can have null IDs.
Examples of codes include `invalid_request`, `unsupported_protocol`,
`invalid_command`, `invalid_arguments`, `missing_resource`,
`unsupported_operation`, `busy`, and `capture_failed`.

The socket directory must belong to the process user and permit no group or
other access. The socket uses mode 0600. Requests are limited to 16 KiB and
responses to 4 MiB. I/O has deadlines and the local request queue is bounded.
Clients may disconnect while a dispatched command is running. Query state
before retrying an uncertain mutation. The engine removes its socket on
normal exit. If an abnormal exit leaves a path, verify the old process has
exited and remove only that socket, or use a fresh directory. `rpc "$sock"
quit` closes the session cleanly.

Use `play --load-slot ID` to start at a native save through the normal game
restore path. The ID is its filename without `.ars` in the active XDG save
directory. A private copy of the slot and configuration can be used for paired
benchmarks. The `pos` response includes full scene activations, active actors,
and counts of ordered and object rasters in `result.streaming.cache`.
The camera reports the preferred multiplier (`requested_zoom`), effective
scale for this surface (`zoom`), logical viewport (`logical`) and
`presented_zoom` of the last complete world frame. A surface constraint
can change `zoom` while the preference in a snapshot stays unchanged.
`simulation_sectors` counts the ordinary footprint including actor pins,
while `active_sectors` includes the additional overview geometry. Version 1
snapshots retain integer multipliers and accept 0.25, 0.5 and 0.75.

## State and capture

- `sectors` reports `active_outdoor_nocturnal_lights` per sector. An inactive sector contributes zero. `pos.result.streaming.cache.sector_light_grid_rebuilds` counts resampling of cached sector light grids following a change of tint or owner state. A clock-hidden scenery record reports `daylight_off` under `objects id SECTOR:RECORD`.
- NPC records in `objects` include `actor_shadow` with the current tile, projected pixel anchor, scale, and selected mask directions, frames and grayscale values. A null value means the actor contributes no shadow at the sampled time. The anchor includes the current gait offset and any wading adjustment.
- For a portal, `objects id SECTOR:RECORD` reports its door or window kind, whether its ART can move, its open and locked state, its current rendering frame and its effective object flags. For scenery, `structure.description_id`, `structure.examine_script` and `structure.marks_townmap` identify the original examination data. The rendering entry includes the winning artwork and its projected anchor.
- `combat` reports the effective mode and retained turn-based speed, current turn and AP, participants, projectiles, poses and recent decisions. Movement events include source and destination tiles, AP and whether the actor skipped its gait. For a structure, `objects` reports `structure.attackable`, damage and busted state. See the [native combat comparisons](AGENT_WORKFLOW.md#combat).
- `inventory [OWNER]` reports the grid and items for `player` or a container
  GUID. Player results include `equipment`, `character`, `abilities`, `counters` and `hotkeys`.
  For a trapped container, `container.trap` reports the winning Use SCR, flags, four attachment counters, tile, difficulty and state. States are `armed`, `discovered`, `disarmed` and `triggered`. Inspection preserves the state. Placed floor traps expose the same fields under `trap` in `objects id SECTOR:RECORD`.
  The ten hotkeys follow keyboard order from `1` through `0`. A physical slot reports the current item ID and available quantity. Its inventory location is 2000 through 2009.
  `abilities` reports effective Pick Locks, signed aptitude, college levels, mastery, current fatigue and recovery. It also reports `fate_points` and the saved `fate_flags` mask. Bits 0 through 10 correspond to the eleven deferred options in Classic menu order, starting with good reaction. Equipped mana stores report current charge and recharge time.
  Counters follow gold, arrows, bullets, charges and fuel.
- In `pos.result.ui.hud`, `weapon_counter` is the displayed lower-left count and `hud_help` is the visible button-help text. `spell_panel` and `skill_panel` are true while their respective faces are visible. Both are false while the pointer is over the world and the latched face is hidden.
- `pos.result.player.navigation.ability` reports targeting, pending work and the last resolution. `spell_effects` alongside it reports active caster and target ART layers, frames and placement.
- `hotkey 6 use self` activates slot six with the same self-use request as Shift in the HUD. Use `help hotkey` for assignment, swapping and removal.
- `examineitem ITEM_ID` examines one item in the player's backpack. It runs the same Examine attachment as hovering over that item and returns the script's message and whether the default description is allowed.
- After `useitem ITEM_ID` or hotkey activation requests a target for a scripted item, `itemtarget ACTOR_ID` submits that actor to the ordinary item-use path. Inspect the result in `pos.result.player.navigation.ability`.
- `useitem ITEM_ID` returns the selected document kind and starting resource entry in `result.written`. Once the panel opens, `pos.result.ui.hud.written` reports the winning resource and paper artwork, the zero-based current spread, total spreads, and laid-out text on the visible spread.
- `identify ITEM_ID` uses the active dialogue service and returns the paid item's owner report. The `identified` field uses the same complexity and instance flag rules as examination.
- `itemowner ITEM_ID` reports current placement, quantity, equipment fields
  and original resource provenance. Item IDs can be original GUIDs or
  generated session IDs. Weapon reports include `player_msr`, the minimum Strength
  for the player's current aptitude and off hand. The base and magick adjustment
  from the original item appear in `item_statistics`. A consolidated key reports
  `current.kind = "keyring"` and the ring's ID in `current.id`. A populated
  ring reports its ordered lock codes in `item_statistics.key_ids`.
- `pickup ITEM_ID [SLOT]`, `drop ITEM_ID`, and
  `transfer ITEM_ID FROM TO [SLOT]` apply session transactions. `FROM` and
  `TO` are `player` or eligible container or follower GUIDs. Grid slots are zero-based
  row-major. `transferqty ITEM_ID FROM TO QUANTITY [SLOT]` also supports
  `ground` as a destination for partial drops. In barter, pass the active
  merchant ID and `player` as the owners. The result includes `unit_price`
  and the gold `total`. While the HUD is choosing a quantity, its inventory
  diagnostics include the item, source, destination, stack maximum, input,
  unit price and selected total.
- `equip EQUIPMENT_SLOT ITEM_ID` and `unequip EQUIPMENT_SLOT [SLOT]`
  change player equipment. `equipped` identifies the item left in the slot.
  `unequipped` gives the returned item ID and backpack cell as a pair.
  Each is null if no item reached that destination. A scripted equipment
  change that destroys items also lists their IDs in `consumed`. Follower
  auto-equipment in `transfer` uses the same `unequipped` and `consumed`
  fields. If the incoming item is destroyed, `to.kind` is `consumed` and
  `auto_equipped` is false. Inspect `pos.result.player.appearance` for the
  resolved standing critter ART ID and `statistics` for current values.
  Report lookup failures return `inventory_unavailable`. Rejected actions
  return `inventory_rejected` with the reason in `error.message`.

Capture saves the actual presented Vulkan surface, with its current world
and UI. Set `--diagnostics` to an existing directory. Use a fresh simple
`.png` filename. Existing files are protected, and relative paths with
directory components are rejected.

```sh
"$bin" rpc "$sock" tcl
"$bin" rpc "$sock" teleport 28447 31171
"$bin" rpc "$sock" settime 23
"$bin" rpc "$sock" pos
"$bin" rpc "$sock" capture tulla-night.png
"$bin" rpc "$sock" operation 1
```

`capture` returns `accepted` and a token. Query that token until completed
or failed. The completed response includes the path, backend and physical
viewport. One capture can be queued at a time. The surface must support
copy-source usage. Capture uses one requested redraw and one GPU readback.
Launch with `--ui off` to capture with the gameplay HUD disabled.

## Reproduction snapshots

```sh
"$bin" rpc "$sock" snapshot | jq '.result' > target/tulla-snapshot.json
"$bin" rpc "$sock" restore "$(cat target/tulla-snapshot.json)"
"$bin" rpc "$sock" pos
"$bin" rpc "$sock" events snapshot_restored
```

The snapshot restores map, tile, facing, current hour, bypass, world zoom,
UI scale, render toggles, overlays, and the selected record when it remains
available. It requires the same UI packages and declared VFS mods. Camera
coordinates, viewport dimensions and cached sector references are captured
for context. The camera is reconstructed by the normal player-follow logic
and the window retains its current size. Animation phase, route progress,
door changes, uncommitted interactions, textures and cache ordering are
outside the restoration scope.

## Headless compatibility scan

```sh
"$bin" world-scan "$HOME/Work/arcanum-ce-test" \
  > target/visual-checks/milestone-59/compatibility.json
"$bin" world-scan "$HOME/Work/arcanum-ce-test" --map 5000 --sector 32682017212
"$bin" world-scan "$HOME/Work/arcanum-ce-test" --map "Tulla Interior" --summary
"$bin" world-scan "$HOME/Work/arcanum-ce-test" --category portal --examples 3
```

The scanner uses the gameplay sector loader, script-transition recognizer,
roof and collision preparation, original map metadata, and VFS overrides.
It scans winning authored sectors and indexed terrain template files. Each
terrain grid adds a lookup check for distinct terrain words. Template
resources are loaded once as standalone fixtures. Dynamic placement at
every possible overworld tile remains untested. Mobile coverage exercises
the existing permanent-NPC decoder. The report distinguishes serialized
records, successfully imported objects, prepared collision and roofs, and
unsupported interactions. It performs no rendering or general script
execution. A successful scan can report compatibility issues.

Use `--limit N` to bound authored and template load attempts independently,
`--group CODE` or `--category CATEGORY` to filter reported issues, and
`--summary` to omit representative examples. Coverage totals remain scoped
to the selected resources. Group codes and ordering are stable for report
comparison. Representative examples expose original resource paths and
record numbers where the loader can determine them.

World scan schema 2 retains schema 1 parent issue codes and coverage counters.
The RPC protocol remains version 1. For the four principal compatibility
groups, `.issues[].causes[]` adds a stable code, stage, category, verification
label, related pipeline checks, counts, variants where available, and up to two
examples per cause and category. Each parent keeps the requested representative
examples up to 32. `--group` accepts a parent code or a cause code. A cause
filter limits the parent count to matching occurrences. `--summary` omits both
sets of examples.

Individual examples carry input evidence in `.issue.research.evidence`. For a
rejected object list this includes the declared count, decoded prefix length,
and the first failure position when known, or the post-decode metadata charge
and budget. A scan with `--map` and `--sector` adds
`.research.explicit_locations` with preparation counts and stage timings.
For standalone mobiles, `.research.mobile_headers` reports structural
observations separately from the engine's render-prefix decode. The
`.research.coverage_model` names evaluated and unevaluated stages. See the
[research report](WORLD_COMPATIBILITY_RESEARCH.md) for source evidence and
interpretation, including visibility flags and portal association.

Schema 3 adds typed mobile inspection and scan coverage. Persistent original
IDs use `2:` followed by raw serialized GUID bytes in hex. Mobile queries
return resource and prototype provenance, property origins, ownership,
placement, and rendering and collision state. Category `mobile` selects all
mobile instances. Concrete categories select a type.
See [original mobile objects](ORIGINAL_MOBILE_OBJECTS.md).

In schema 3, `mobile_records_decoded` counts full typed instances. Schema 2
counted successful probes of the narrower NPC render prefix.
`mobile_resources_attempted` and the static coverage metrics remain comparable.
`research.prepared_mobile_kinds` and `prepared_mobile_examples` describe
authored-sector raster preparation by object category and ART origin.
