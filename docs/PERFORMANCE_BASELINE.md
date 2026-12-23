# Performance baseline

## M173 Magick Shoppe purchases

The [Classic HUD regression](../src/viewer/hud/inventory/shop.rs) loads a
copy of [`laggymerchant`](SAVEGAMES.md#tarant-interaction-checkpoints)
at 1280×720 and 120% scale, opens the clerk's barter reply and calls the
right-click handler in memory. Timing starts at that handler and ends
after refreshing both panes, updating hover and collecting inventory draw
commands. Window events, GPU rendering and presentation are outside the
measurement. M113 measured idle and movement frame times separately.

Each column gives independent medians in milliseconds for the same six
purchases on the i5-6300U. Other desktop applications were running.

| CPU work | Before (`87c19ab`) | After | Repeat |
|---|---:|---:|---:|
| Transfer including payment | 13.38 | 14.64 | 22.71 |
| Inventory refresh | 309.75 | 13.64 | 22.16 |
| Layout, hover and draw preparation | 0.22 | 0.13 | 0.22 |
| Total | 321.14 | 25.92 | 55.51 |

Extra timers in the baseline measured 219 ms for icon lookup, 72 ms for
pane setup including item footprints and 8 ms for pricing. The inventory
icon table alone was 44,324 bytes. Resolving each item parsed a full table
before looking up the decoded frame. Tables now live with the frame cache
for one set of mounts. A second pass over the warm backpack makes zero
resource reads. The regression checks reads and results without imposing
a machine-specific timing threshold.

The player pays 529 coins across the six purchases. The test checks that
the player has 75 coins, the clerk has 5,133 and stock drops from 29 to 23
entries. It serializes and restores the save state, reopens barter and
checks the balances, stock quantities and six purchased items again.
With the copied slot in the isolated save directory and `ARCANUM_GAME_DIR`
set, run

```sh
cargo test --locked --release --features windowed --bin arcanum-rs -j 2 \
  installed_m173_magick_shoppe_purchases -- --ignored --nocapture --test-threads=1
```

## M167 live world overview

The maintainer [accepted the native presentation and zoom behaviour](SAVEGAMES.md#m167-live-world-overview)
in Tarant by day and night at all six scales, at 1920×1080 with Classic UI
at 175%. The timings below come from the separate offscreen Vulkan run.

The [isolated checkpoints](SAVEGAMES.md#m167-live-world-overview) place the
camera at (62182,65662) on Tarant's bridge at noon and 23:00. The test
uses fixed animation time, the live sector worker, the Classic HUD with
Readable Classic typography at 175%, and one 1920×1080 Vulkan RGBA8 target.
The host is a ThinkPad X270 with an i5-6300U, 16 GiB and Intel HD Graphics
520 (SKL GT2, Mesa 25.0.7). Other desktop applications were running.

Run one optimized offscreen test with a fresh output directory from the
repository root. The local milestone results are in `target/m167/profile.log`
and `target/m167/captures/`. Capture writes use create-new semantics.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m167-playtest"
out=$(mktemp -d "$PWD/target/m167/replay.XXXXXX")
XDG_CONFIG_HOME="$play/readable-classic" XDG_DATA_HOME="$play" \
  ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test" \
  ARCANUM_M167_FRAMES=40 ARCANUM_M167_CAPTURES="$out" \
  cargo test --locked -j 2 --release --features windowed --bin arcanum-rs \
  installed_m167_overview -- --ignored --nocapture --test-threads=1
```

Each `overview` JSON record reports microseconds. The first frame returns
to the fixed centre. Then 40 stationary frames and 40 steps of 32 original
pixels east exercise warm redraw and sector handoff. The extra daytime
nearest series returns to the centre and discards that return frame.
PNG readbacks and file writes occur outside the measurements.
Elapsed time covers scheduling through GPU completion, including any wait
for a ready view. CPU preparation runs from readiness through HUD layout,
sprite preparation and render pass encoding. GPU timestamps measure the
render pass. These serial timings exclude simulation ticks, desktop
presentation and vsync. Live play keeps the last frame during worker loads
and can overlap CPU and GPU work.

The first implementation issued 20,631 calls for 22,678 instances at
0.25× by day. Stationary frames averaged 101.1 ms, including 45.7 ms
of CPU preparation and 53.6 ms on the GPU. Nearest sampling took 62.9 ms
but visibly broke up fine bridge railings and introduced strong stippling
in the river and paving. This motivated [batching terrain](GPU_RENDERER.md)
and replacing the dynamic filter loops with fixed sample groups. The
filtered path retains the original palette colours on transparent edges.

### HD 520 results under desktop load

The final capture run used one Arcanum-RS test process. A separate game
was active on the same laptop, using roughly one CPU core. The two
implementations ran under different loads, so the drop in draw calls is
directly comparable but elapsed times cannot establish a speedup.
The experimental 0.25× overview missed the 20–30 FPS goal in this run.
Investigation of slower scrolling, quarter-scale rendering cost and
occasional sector-streaming holds is deferred. When convenient, repeat
the same stationary and moving views under lighter desktop contention.

All times below are milliseconds. Each elapsed column gives mean / P95
(nearest rank). CPU and GPU columns give stationary / moving means.
Counts are stationary instances, including HUD sprites, and GPU calls.

| Tarant | Zoom | Still | Pan | CPU | GPU | Instances / calls |
|---|---:|---:|---:|---:|---:|---:|
| Noon | 0.25× | 121.1 / 160.9 | 140.2 / 161.9 | 63.0 / 59.8 | 51.3 / 63.3 | 22,678 / 2,702 |
| Noon | 0.5× | 33.8 / 42.3 | 41.1 / 51.5 | 20.4 / 22.7 | 9.9 / 10.6 | 5,614 / 268 |
| Noon | 0.75× | 24.6 / 33.0 | 30.5 / 38.8 | 12.6 / 13.1 | 9.2 / 9.5 | 2,558 / 157 |
| Noon | 1× | 24.2 / 33.6 | 30.9 / 33.6 | 16.5 / 18.0 | 4.7 / 4.9 | 1,470 / 1,358 |
| Noon | 2× | 23.3 / 30.3 | 29.1 / 42.1 | 14.0 / 15.2 | 4.6 / 4.4 | 436 / 413 |
| Noon | 3× | 20.6 / 27.6 | 25.4 / 30.3 | 10.0 / 12.6 | 5.7 / 4.1 | 224 / 212 |
| Night | 0.25× | 120.1 / 150.1 | 150.3 / 155.6 | 59.4 / 63.0 | 55.4 / 65.2 | 22,754 / 2,816 |
| Night | 0.5× | 39.0 / 58.0 | 41.0 / 65.5 | 23.4 / 21.0 | 12.1 / 12.4 | 5,644 / 316 |
| Night | 0.75× | 29.7 / 38.8 | 33.1 / 42.2 | 14.4 / 13.5 | 11.4 / 10.0 | 2,579 / 189 |
| Night | 1× | 27.7 / 36.7 | 35.3 / 45.1 | 18.3 / 20.0 | 7.0 / 6.5 | 1,488 / 1,385 |
| Night | 2× | 22.0 / 30.5 | 24.0 / 29.1 | 13.0 / 11.8 | 6.2 / 5.2 | 445 / 428 |
| Night | 3× | 18.3 / 24.9 | 23.7 / 29.9 | 10.3 / 11.3 | 5.7 / 5.1 | 230 / 222 |

Nearest daytime still means were 77.5, 27.2 and 21.2 ms at 0.25×,
0.5× and 0.75×. At quarter scale the 4×4 filter adds significant GPU
cost. The matched captures show less river noise and more continuous
rails. No large gaps or coloured fringes were apparent on the bridge.
The six integer Tarant PNGs matched the pre-batching run byte for byte.

The first request at each scale also returns from the previous pan.
Cold means a new sector cache. The OS file cache was left alone.
Times give worker request through scene readiness / completed GPU frame.

| Scale in run order | Day ms | Night ms | Reads per scene | Active sectors |
|---|---:|---:|---:|---:|
| 1× cold | 3194.4 / 3421.2 | 2233.4 / 2352.9 | 6 | 6 |
| 0.75× | 106.4 / 190.8 | 124.7 / 187.2 | 0 | 6 |
| 0.5× | 527.4 / 567.2 | 389.8 / 423.9 | 3 | 12 |
| 0.25× | 1116.2 / 1411.6 | 643.6 / 927.5 | 8 | 20 |
| 2× | 74.1 / 85.8 | 148.9 / 167.2 | 0 | 6 |
| 3× | 146.5 / 162.0 | 124.6 / 138.6 | 0 | 6 |

At 0.25× each pan loaded five more sectors and uploaded 569 textures or
sheet slots. Peak view holds were 457.9 ms by day and 601.4 ms by night.
At the latter crossing (288,0) scene ordering took 137.9 ms and lighting
381.0 ms on the presentation thread. There were 25 active and cached
sectors, six in simulation. The whole frame took 726.9 ms. At rest
all primary samples after the first frame had zero uploads and reads.

Across all 1,165 frames, peak RSS was 400,064 KiB. Maximum reported
allocations were 63.2 MiB of GPU textures (up to 2,392 bindings),
72.2 MiB of worker ART and 56.3 MiB of raster descriptors. These are
separate high-water marks. The peak draw list had 22,979 instances,
below even the old 32,768 cap. The larger buffers leave room for
denser scenes. There were 12,195 uploads, 6,259 expired texture entries,
zero budget evictions and zero sector evictions on this short route.

Control means in ms use three still and three pan frames each. They
check coverage and rendering at smaller sizes and in other locations.

| Scene | Surface and UI | 1× still / pan | 0.25× still / pan | Quarter instances / calls |
|---|---|---:|---:|---:|
| Caladon | 1920×1080 175% | 17.8 / 23.5 | 117.5 / 113.7 | 22,337 / 4,678 |
| Shrouded Hills | 1920×1080 175% | 27.5 / 24.1 | 87.1 / 86.2 | 22,697 / 1,207 |
| Schuyler basement | 1920×1080 175% | 15.2 / 20.1 | 40.8 / 49.0 | 20,923 / 179 |
| Tarant | 1280×720 125% | 18.5 / 28.6 | 59.8 / 45.0 | 10,023 / 996 |
| Tarant | 800×600 100% | 10.2 / 10.2 | 27.1 / 29.9 | 5,253 / 302 |

## M24 portable benchmark

Milestone 24 measured release builds on `audit/runtime-consolidation`. The only code added is a [portable benchmark target](../benches/baseline.rs). Production runtime, resource loading, and gameplay behavior remain unchanged.

The primary runtime cost is **scanning every active grant to answer a single actor's stat query**. With four grants on the queried actor, three resistance reads took **6.05 µs** at 100 actors and **78.66 µs** at 1,000 actors. The activation handle lookup alone took **22.3 ns** and **67.7 ns**, respectively. Resource measurements showed a different pattern. Archive index loading and content decoding cost substantially more than a single virtual path lookup.

## M114 — Scheduled NPCs and doors

The same Black Magick Shoppe save, Intel HD 520 and RPC sampling procedure used for M113 produced the following release measurements. Each row retains the last 200 of 241 frames. The player stayed at (62021,65626) at hour 23 with the map and inventory closed.

| Build and view | Mean ms | Median ms | P95 ms | P99 ms | Average FPS |
|---|---:|---:|---:|---:|---:|
| M113 control, facing the clerk | 16.76 | 16.52 | 24.75 | 30.32 | 59.68 |
| M114, facing the clerk | 16.97 | 16.84 | 25.25 | 34.33 | 58.93 |
| M114, camera panned 1,440 px | 17.35 | 16.83 | 23.35 | 29.01 | 57.63 |

The installed regression replays 200 AI ticks from the same save. The largest forward search discovered 128 tiles and movement triggered zero full scene activations. The saved-stock regression also recovered all 80 items and their original quotes after reload.

## M113 — Black Magick Shoppe

The fixture is the native save **dark magick shoppe bad performance**, SHA-256 `31e7775b26008ff8bd6c3931c1149b89f102e7f9d44cd5069a0270588f5bca8a`. Both release executables loaded a byte-identical private copy with the installed Factory-modified stock. The baseline uses master `8e7a46d3` with the same sampling, camera and RPC barter presentation support. One window ran at a time on the i5-6300U and Intel HD Graphics 520, Vulkan FIFO, 60 Hz desktop, 1280×720, zoom 1, independent camera, effective Classic HUD scale 120%. The clock remained at hour 23. The town map and pause menu were closed. Sampling used the regular world redraw with a 16 ms wakeup request, independent of mouse activity.

Each cell below gives **baseline → corrected**. Frame time is the wall-clock interval between consecutive presentation calls. FPS is the reciprocal of the mean interval. Each sample retained 200 intervals after discarding the first 41. Camera, player, viewport and panel state were checked on both sides of each sample. GPU timestamps were collected separately because readback changes host frame pacing.

| Player and view | Mean ms | Median ms | P95 ms | P99 ms | Average FPS |
|---|---:|---:|---:|---:|---:|
| Inside, facing the clerk | 121.03 → 17.14 | 167.89 → 16.61 | 184.63 → 25.81 | 212.68 → 32.32 | 8.26 → 58.35 |
| Same player, camera 1,440 px away | 136.77 → 17.26 | 171.93 → 16.50 | 190.11 → 23.54 | 205.29 → 28.90 | 7.31 → 57.95 |
| Same player, camera 6,400 px across and 3,200 px up | 36.22 → 17.47 | 18.10 → 16.65 | 87.92 → 26.55 | 157.06 → 32.20 | 27.61 → 57.23 |
| Same player, camera returned to clerk | 150.07 → 16.97 | 173.92 → 16.57 | 188.66 → 24.48 | 197.99 → 27.74 | 6.66 → 58.93 |
| Inside, Black Magick barter open (80 entries) | 17.13 → 17.26 | 16.73 → 16.76 | 23.35 → 25.46 | 28.09 → 30.10 | 58.36 → 57.94 |
| Immediately outside the door, barter closed | 157.92 → 17.57 | 175.68 → 16.82 | 188.83 → 26.20 | 196.32 → 30.31 | 6.33 → 56.91 |
| Second Tarant magick shop, barter open (42 entries) | 17.39 → 17.58 | 16.87 → 16.95 | 22.32 → 23.00 | 27.04 → 29.76 | 57.50 → 56.88 |
| Player several buildings away, camera at player | 21.84 → 17.70 | 17.32 → 16.84 | 43.02 → 27.18 | 49.22 → 30.21 | 45.79 → 56.49 |
| Distant player, camera back over original shop | 22.37 → 17.55 | 17.44 → 16.84 | 47.82 → 25.81 | 54.58 → 30.64 | 44.70 → 56.97 |

Twelve main-thread stack samples during the original slowdown all reached the route search from ordinary NPC movement. Three residents each filled the 8,192-node A* limit repeatedly. Their start → nighttime standpoint pairs were (62030,65619) → (62036,65615), (62032,65624) → (62030,65615) and (62031,65631) → (62029,65621). The clerk already stood at the correct standpoint. CE selects the authored day/night goal in `ai_get_standpoint` and requests movement in `ai_standpoints_process`. In Rust, ordinary resident movement considers active actors within 16 tiles of the player. Dialogue and barter suspend those updates. Camera movement can change active sectors while leaving residents within that radius.

The search now checks for an enclosed destination after a forward detour grows to 128 discovered tiles. A bounded reverse traversal tests the original directed movement edges. Exhausting the destination's component proves that the route is impossible. A connection or a 256-tile budget leaves the original forward search and its route ordering in control. Subsequent requests read current collision and occupancy. The repeated baseline allocations were the ordered node map and search heap for each failed route. Allocator call counts and cloned bytes were not instrumented.

The saved view held 71 active actors and 3,588 object/roof rasters in both builds. The six active sectors contained 3,158 serialized sector-object records. Their active object/roof rasters fell to 2,647 on the short pan, and rose to 5,610 when the distant player looked back. Full world activations, inventory projections and HUD layout rebuilds were zero per frame in every steady sample, including both barter panels. M87's movement rebuild optimization was already effective. No additional world VFS reads or ART decodes occurred during the samples. In the first interior sample the GPU uploaded 2 textures before and 13 after, then 2 and 0 respectively on returning to that view. The open panels needed zero uploads in either build.

Mean host redraw in the closed shop was 4.94 → 6.88 ms. Minimum instantaneous FPS there rose from 4.29 to 27.91. The shortest intervals corresponded to 155.06 and 153.80 FPS at the presentation-call boundary on a 60 Hz display. In a separate 60-frame sample with Vulkan timestamps enabled, the sprite pass took 2.88 → 2.73 ms on average. At the second merchant with barter closed it took 3.05 → 3.02 ms, while average FPS rose from 7.74 to 57.03.

The Black Magick clerk has four personal items and a separate stock container. The winning loose `rules/InvenSource.mes` supplies source 17. Inventory layout enumerates the owner, resolves equipment properties and quotes, and prepares original icon frames when the panel opens or its revision changes. Stock generation runs on its own merchant timer. Both merchants' complete stock records and Classic panel entries matched across builds, including identities, quantities, slots, stats, ART and quotes. The Black Magick grid included 42 Arcane items across six named types.

### Repeat the native comparison

1. Copy the named `.ars` to an isolated XDG data directory under `arcanum-rs/saves/`. Use the same game data and UI configuration for both executables. With a private socket directory and the slot filename stem in `slot`, launch `"$bin" play --load-slot "$slot" --windowed --window-size 1280 720 --no-follow --zoom 1 --debug --rpc "$sock" 2>frames.log`. Use a separate log for each build.
2. Use `"$bin" rpc "$sock" pos`. The save starts at tile (62021,65626), camera (71,81). Check `world.travel.open`, `ui.paused`, `ui.hud.inventory.mode` and `camera` in the result. Issue `framebench 241` through the same RPC command. When the stderr row reaches `remaining: 0`, take the last 200 `interval_us` values and divide by 1,000 for ms. Average the two central values for the median and use nearest rank for P95 and P99. Take another `pos` snapshot. Discard a sample interrupted by a menu, player movement or camera movement.
3. Use `pan 1440 0`, then `pan 4960 -3200`, then `pan -6400 3200`, sampling after each settled view. For barter use `talk 2:e00d4c1e373ad4118f1d00e02920220c` and `reply 16`. Teleport to (62020,65633) for the exterior. At (62031,65630) the second clerk is `2:1d902fc1ce710c4cbb0482040169b2f3`. Select the available barter response reported by `talk`. Finally teleport to (62136,65665), sample, then use `pan 3111 -2999` to view the original shop with the player away. Allow the view to settle before each capture. Quit through RPC.
4. To time the GPU, repeat the desired view with `--trace`. Discard the first 21 of 81 frames and read the `gpu.gpu` duration in each remaining record. The original slot and its private copy retained the SHA-256 above after measurement. [Native interaction and audio checks](KNOWN_ISSUES.md#m113--black-magick-shoppe-movement-and-music)

After each completed 241-frame sample, this prints the statistics for its last 200 intervals.

```sh
rg '^framebench ' frames.log | tail -n 200 | cut -d' ' -f2- |
  jq -se 'select(length == 200 and last.remaining == 0) | map(.interval_us / 1000) | sort |
    {mean_ms: (add / length), median_ms: ((.[99] + .[100]) / 2),
     p95_ms: .[189], p99_ms: .[197], average_fps: (1000 * length / add)}'
```

## M87-R NPC movement

The paired reference is the measured M86-R lifecycle revision `422b11d`. The prepared M87 branch started at `28f1ebf`, which predates its active-corpse dispatch and effective object-state corrections. Both sides of the comparison include those corrections. The earlier M86 Tarant trace attributed 9.48 ms of a 10.07 ms mean combat/AI tick to scene activation.

In CE, `object.c::sub_43E770` invalidates the object's old screen rectangle and calls `objlist_move` within a sector. On a crossing it removes and inserts the object in the respective loaded sector lists. The Rust gait now updates that actor's placement, collision and draw entry. It shifts only the sprites between the old and new painter positions, carries their prepared shades along, and computes the moving actor's shade at its destination. Full activation still reconstructs a newly visible sector from authoritative placements.

The scheduler retains the mover's existing heartbeat deadline. Actor lookup uses the saved placement or original mobile tile to find its active draw key. A separated follower can have an intermediate goal outside the loaded collision data. Both NPC route searches now reject that goal before expanding any nodes and can retry when the sector loads. The original Tarant profile spent 0.03 ms per tick on pathfinding and 0.08 ms on corpses.

The installed release test `installed_scene_ticks` uses the gameplay tick functions and the combat and heartbeat reports shared with RPC. Shrouded Hills uses the saved party after travel to the village (save SHA-256 prefix `76d2af87f238`). Tarant and Bates Mansion use the same completed bank-quest save (`4ee332404885`). Both executables use the same original data through the CE VFS, noon lighting, a 1280×720 camera, fixed heartbeat seed and 100 ms of simulated time per tick. The first five ticks warm up each scene. At tick 36, the nearest resident in Bates engages the player through the encounter system.

Combat/AI measures `tick_combat`. Total simulation includes it, ability time, tile scripts, timed callbacks, heartbeats and magick. CPU draw preparation measures iteration over the visible world assets. The camera traversal measures elapsed time until the new sector set and its prefetch queue are ready. GPU submission, swapchain presentation, input and compositor frame pacing require separate verification.

The two optimized Linux executables ran three times each, alternating order on logical CPU 1 of an i5-6300U. All builds and other validation had finished or stopped during sampling. Normal desktop services remained running. Each scene contributed 189 measured ticks per build. Values below are mean / median / nearest-rank p95 in milliseconds.

| Scene | Stage | Corrected M86 | M87 |
| --- | --- | ---: | ---: |
| Shrouded Hills | Combat/AI | 0.351 / 0.292 / 0.587 | 0.406 / 0.422 / 0.580 |
| | Total simulation | 0.359 / 0.298 / 0.595 | 0.414 / 0.429 / 0.589 |
| | CPU draw preparation | 2.250 / 1.982 / 3.295 | 1.631 / 1.582 / 2.105 |
| Tarant | Combat/AI | 8.802 / 0.909 / 44.563 | 0.843 / 0.744 / 1.501 |
| | Total simulation | 8.989 / 1.058 / 44.573 | 0.853 / 0.754 / 1.514 |
| | CPU draw preparation | 2.408 / 2.228 / 3.385 | 1.557 / 1.387 / 2.173 |
| Bates Mansion | Combat/AI | 0.440 / 0.623 / 0.988 | 0.440 / 0.635 / 0.963 |
| | Total simulation | 0.884 / 0.663 / 3.254 | 0.740 / 0.668 / 2.537 |
| | CPU draw preparation | 1.990 / 1.765 / 2.952 | 1.479 / 1.302 / 2.191 |
| Tarant camera traversal | Warm sector change | 31.037 / 30.635 / 46.429 | 33.144 / 31.101 / 60.959 |

Tarant held 98 active NPCs and 18,930 ordered rasters. In both builds the NPCs took 60 steps across 48 measured ticks. Those ticks cost 32.311 / 29.123 / 53.763 ms in M86 and 1.128 / 0.921 / 2.165 ms in M87. Movement caused 60 full scene activations in M86 and zero in M87. The other 141 Tarant ticks cost 0.799 / 0.767 / 1.308 ms and 0.746 / 0.624 / 1.233 ms respectively. Shrouded Hills had 36 stationary NPCs and 686 visible draws. Its median combat/AI tick increased by 0.130 ms. Bates held eight NPCs and 744 visible draws. The two-participant encounter ran for 96 measured ticks across the three trials, with combat/AI at 0.139 / 0.084 / 0.495 ms and 0.138 / 0.081 / 0.502 ms respectively.

In each location, every run produced the same digest of original actor IDs and tiles, visible draw counts, combat outcomes and heartbeat reports. Tarant emitted 687–689 draws. The separate camera traversal made 36 full activations per build with zero sector reads or evictions. Preparing the newly active footprint remains the largest measured stall. Visible-draw enumeration also costs more than the mean simulation tick in all three scenes.

An independent installed Tarant test takes a real gait step, then compares the incremental result against full sector activation at the same animation time. It checks the ordered sprites, headless composed pixels, selection of an opaque texel on the walking sprite, targeted ability, animation membership and collision. It also checks exit into a loaded inactive sector, reactivation and restoration of the same actor and tile after save/load.

Separate offscreen Vulkan checks on the Intel HD 520 reproduced the Tarant gate and roofs after pan and resize. The existing warm brazier-frame check recorded zero texture uploads, additional ART decodes and VFS reads. The paired NPC replay measured CPU stages only.

To repeat, compile the ignored Rust test once for each revision with `cargo test --locked -j2 --release --lib --no-run`, using the same replay module on both. Run each executable with `--ignored installed_scene_ticks --nocapture --test-threads=1`. Point `ARCANUM_GAME_DIR` to the original installation and `XDG_DATA_HOME` to an isolated copy of the saves. Set `ARCANUM_REPLAY_SLOT` to the completed bank-quest slot and `ARCANUM_REPLAY_HILLS_SLOT` to the village-arrival slot.

## Environment and method

- Intel Core i5-6300U at 2.40 GHz nominal, two physical cores, four logical CPUs, 3 MiB L3, and 15 GiB of RAM as reported by Linux. Omarchy x86-64, Linux `7.2.15-1-omarchy`.
- Rust `1.100.0 (0ef1bc386)`, LLVM 23.1.5 and Cargo `1.100.0 (3acc79c0c)`. Default Cargo release and bench profiles, with no project profile overrides or CPU-specific compiler flags.
- The reported timing runs were pinned to logical CPU 2 with `taskset`, with the system's `powersave` governor and other host activity present. The sandbox run separately verified portability. These are measurements on one host, with no implied minimum hardware specification.
- The harness uses `Instant`, one unreported warm-up batch, then seven timed batches. Figures are the median of per-operation batch means, with the minimum and maximum of those means in brackets. They are neither confidence intervals nor individual-call percentiles. The harness uses `black_box` on query inputs or results and activation handles. It reports world construction separately, once per workload. The measured operation includes its small loop and dispatch overhead.
- Runtime definitions and resource fixtures are deterministic and built in memory or in temporary files. Archive timings use a warm tmpfs fixture. They do not characterize cold storage. Memory observations use separate processes and include allocator and process overhead.

### Reproduce the portable measurements

```sh
cargo build --release --offline --locked
taskset -c 2 env TMPDIR=/dev/shm cargo bench --offline --locked --bench baseline
cargo bench --offline --locked --bench baseline -- runtime-memory 1000
cargo bench --offline --locked --bench baseline -- archive-memory 32768
```

Use `-- runtime` or `-- resource` to run either timing group separately. Omit `taskset` or choose an available Linux CPU on another host. The memory modes accept actor counts from 1 to 5,000 and archive entry counts from 3 to 65,536. The benchmarks require a Rust toolchain and locally available locked dependencies. Timings and type sizes are portable. The memory modes use Linux `/proc` when available.

## Runtime timings

Every actor has two item instances and four active grants. A shared native fixture gives additive AC, Electrical additions, and Fire, Electrical and Poison floors. Each base AC lookup, activation lookup and effective-stat query rotates through actor IDs in insertion order. Lifecycle timings use the first actor and one precreated spare item. The activation pair grants and removes once on an already equipped item. The equipment cycle equips, grants and unequips the item, including removal of its grant. The existing world and grants persist across iterations.

The single-actor case models a small local workload. The 100-actor and 1,000-actor cases are scene-sized and large synthetic workloads. The 5,000-actor case is a bounded stress test. Actual actor and query counts in a future playable game have yet to be measured.

| Actors | Active grants | Setup ms, one run | Lookup iterations per batch | Other iterations per batch |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 4 | 0.028 | 1,000,000 | 100,000 |
| 100 | 400 | 0.931 | 100,000 | 10,000 |
| 1,000 | 4,000 | 81.415 | 20,000 | 2,000 |
| 5,000 | 20,000 | 4,654.754 | 4,000 | 400 |

| Actors | Base AC lookup, ns | Activation lookup, ns | Effective AC, µs | Three resistance queries, µs |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 5.2 [4.6, 5.8] | 10.7 [9.9, 13.5] | 0.033 [0.025, 0.039] | 0.098 [0.085, 0.165] |
| 100 | 15.7 [14.1, 18.8] | 22.3 [20.5, 24.6] | 1.611 [1.485, 1.674] | 6.050 [5.965, 7.219] |
| 1,000 | 40.2 [37.9, 41.1] | 67.7 [57.4, 100.2] | 19.860 [19.179, 21.955] | 78.662 [75.980, 92.674] |
| 5,000 | 92.7 [67.6, 105.0] | 135.2 [105.3, 175.3] | 290.164 [245.518, 312.556] | 977.983 [903.416, 1,111.957] |

| Actors | Activate + remove, µs per pair | Equip + grant + unequip, µs per cycle |
| ---: | ---: | ---: |
| 1 | 0.173 [0.162, 0.300] | 0.196 [0.183, 0.216] |
| 100 | 5.319 [5.147, 5.425] | 6.888 [6.780, 7.062] |
| 1,000 | 77.130 [74.288, 81.387] | 96.718 [94.249, 103.804] |
| 5,000 | 1,070.194 [977.804, 1,543.434] | 1,520.535 [1,244.567, 1,750.977] |

### What scales and why

Here `N` is actor count, `I` is item count, `A` is total active grants, and `C` is the number of clauses in one effect definition.

| Operation | Cost in the current implementation |
| --- | --- |
| Actor, item or activation lookup | One `BTreeMap` search in the corresponding collection, with logarithmic growth. Equip checks actor and item and updates the wearer. Equipment lookup is represented by source inspection here. The timing table isolates actor and activation lookups. |
| Effective AC, Fire or Poison query | One actor lookup plus one full activation traversal, filtering for the target actor. Cost grows with `A` even when that actor has few grants. |
| Electrical query | The whole activation tree is traversed for the sum and again for the floor. Reading all three resistances therefore traverses it four times. |
| Activation | Walks `C` clauses once, then scans global grants for both checked AC and Electrical totals before one tree insertion. The activation stores captured points and floor options. Each query reads these fields without walking the original definition clauses. |
| Removal or unequip | Checks both surviving totals before modifying state. Removal deletes by activation ID. Unequip then traverses the activation tree again with `retain` and removes the matching grants, in addition to checking and updating the wearer. |
| Setup with fixed grants per actor | Cumulative validation visits a growing grant tree on construction, so the scan work grows quadratically with this workload. Tree depth, data locality and host variation also affect the observed time. |

The 100-to-1,000 step increases grants tenfold and the three-resistance median by about 13×. It increases the measured activation lookup by about 3×. The stress timings are more variable and include a larger working set. As an illustration, applying the 1,000-actor median of 78.7 µs once per actor projects roughly 79 ms for a three-resistance sweep. That is a multiplication of the measured cost, with no actual frame loop behind it. Single-actor headless use is on a different scale. These results justify testing actor-local iteration in a follow-up, without replacing the tree collections on lookup evidence alone. [Runtime implementation](../src/runtime.rs)

## Resource and VFS timings

The fixture is a legacy DAT with 4,096 lexically ordered entries. The 64 KiB binary payload repeats a deterministic pseudorandom 16 KiB block four times. A separate entry holds 1,024 generated MES records. Other index entries alias the shared plain payload. The four-mount case mounts four copies and validates that the last ordered mount wins the shared path. The hit uses a mixed-case Windows-style path. Copy timings include VFS resolution, DAT reads, and any decompression and validation, streaming to a sink. MES timing includes VFS loading, parsing and dropping the resulting table.

| Operation | Iterations per batch | Median µs per operation [min, max] |
| --- | ---: | ---: |
| DAT index open + drop | 30 | 2,191.5 [2,002.7, 3,328.4] |
| Normalize a path | 100,000 | 0.145 [0.120, 0.199] |
| Resolve hit, one mount | 50,000 | 0.461 [0.412, 0.535] |
| Resolve hit, four mounts | 50,000 | 1.162 [1.096, 1.441] |
| Resolve miss, four mounts | 50,000 | 1.256 [1.213, 1.279] |
| VFS plain copy, 64 KiB | 4,000 | 25.17 [19.26, 36.66] |
| VFS zlib copy, 64 KiB output | 4,000 | 99.26 [91.74, 105.95] |
| VFS MES load + drop, 1,024 records | 300 | 476.51 [386.16, 561.75] |

DAT open validates and normalizes every entry, stores an owned name on each record, and builds a sorted vector of indices for binary search. Sorting has a general logarithmic factor and this ordered fixture does not exercise worst-case order. Mounted archives keep their entry metadata, indices, and buffered input. Payloads are streamed on demand. A zlib read creates a decoder and checks the stream terminator and declared sizes. The measured warmed zlib copy is about four times the plain-copy cost for this fixture. That ratio depends on data and compression. [DAT implementation](../src/dat.rs)

VFS lookup normalizes the request, visits each mount, performs a binary search or loose-tree lookup, and materializes candidates for precedence and reporting. The two measured hit cases expose the mount fan-out. `Vfs::copy` resolves again for callers that already performed a metadata lookup, and DAT extraction normalizes and looks up the chosen entry. `read_bounded` follows that metadata-then-copy path to enforce its byte limit and retain provenance. The normalized name and candidate vector are transient allocations. Loose mounts retain both normalized and host-relative paths and inspect filesystem metadata during indexing. [VFS lookup and copy](../src/vfs.rs) · [Bounded content read](../src/content.rs) · [Loose mount indexing](../src/vfs/loose.rs)

MES parsing and decompression dominate the measured warmed lookups. This baseline provides no basis for a general resource cache. Revisit repeated work if a real consumer repeatedly reads and parses the same resources. Full schematic validation already shares one prototype candidate scan and memoizes MES tables within an audit. Readiness also reuses checks by virtual path within a run. [Schematic audit](../src/content/schematics/audit.rs) · [Readiness](../src/content/schematics/readiness.rs)

Mod discovery opens and validates manifests using filesystem capabilities. Ordering builds a deterministic dependency plan, and applying it mounts archives or indexes loose directories once. Lookup then uses the VFS precedence path and involves no dependency planning. The four-archive timing measures mount fan-out. It does not time package discovery, dependency planning, or a representative large mod set. [Mod catalog](../src/mods.rs) · [Load order](../src/mods/plan.rs)

## Memory and startup

### Runtime and archive memory

Each memory row was sampled in a fresh process. RSS is read from `/proc/self/smaps_rollup` before and after constructing the fixture. Peak is the corresponding `VmHWM` after construction. These are one-shot observations, including resident code, allocator overhead and page reuse. The delta is an approximate incremental footprint, without an allocation census.

| Fixture | Before RSS, KiB | Retained RSS, KiB | RSS delta, KiB | Peak RSS, KiB |
| --- | ---: | ---: | ---: | ---: |
| 1 actor, 4 grants | 2,476 | 2,552 | 76 | 2,552 |
| 100 actors, 400 grants | 2,444 | 2,596 | 152 | 2,596 |
| 1,000 actors, 4,000 grants | 2,520 | 3,408 | 888 | 3,412 |
| 5,000 actors, 20,000 grants | 2,516 | 6,448 | 3,932 | 6,448 |
| DAT index, 4,096 entries | 2,788 | 3,120 | 332 | 3,120 |
| DAT index, 32,768 entries | 2,840 | 5,872 | 3,032 | 5,872 |

On this build, the runtime root is 80 bytes, each `ItemInstance` is 32 bytes, each `EffectActivation` is 64 bytes, and the typed map keys are eight bytes. An actor stores four `i32` values. The fixture's logical runtime payload is about 392 bytes per actor with two items and four grants, including map keys but excluding tree nodes, spare capacity and allocator overhead. The benchmark separately keeps a 16-byte actor/activation ID pair per actor for iteration. Shared definitions are borrowed. Activation inserts a record into the tree with no per-grant clone of the operation vector or namespaced strings. Removing grants can let the tree reclaim nodes, while the allocator can retain the freed pages.

A DAT `Entry` is 56 bytes on this build, a sorted lookup slot is eight bytes, and each fixture path has 21 bytes of owned capacity. This accounts for 340 KiB at 4,096 entries and 2,720 KiB at 32,768 entries, before unused capacity, allocation overhead and the buffered reader. The footprint excludes the fixture's shared binary payloads. RSS deltas can fall below the logical figures when allocations reuse already-resident pages.

### Startup and optional installed content

The release CLI was **1,962,776 bytes** and the benchmark executable **966,264 bytes**. The release CLI's dynamic dependencies were the Linux loader, libc and libgcc_s.

These separate fresh-process measurements ran with warm files and stdout redirected to `/dev/null`. A Python parent used `posix_spawn` and `wait4`, discarded the first execution, and measured spawn through exit. The 13,424 KiB peak reported for every short run is affected by the launcher's footprint. The table omits that figure as an estimate of CLI memory. Installed rows report the observed child high-water values above that floor. The host-specific installed rows are optional, read-only, and may vary with the local content and mount set.

| Command | Runs | Wall ms, median [min, max] | Peak RSS KiB, median [min, max] |
| --- | ---: | ---: | ---: |
| `--help` | 30 | 1.557 [1.280, 5.229] | Below launcher resolution |
| `simulate equipment-demo` | 30 | 1.535 [1.345, 5.245] | Below launcher resolution |
| `mounts <game>` | 9 | 204.313 [199.548, 280.416] | 25,780 [25,596, 27,728] |
| `schematic audit <game> --all-references` | 9 | 234.308 [231.833, 339.454] | 29,220 [27,160, 29,268] |

For wall-clock reproduction without installed data:

```sh
taskset -c 2 python - <<'PY'
import os, statistics, time

exe = "./target/release/arcanum-rs"
with open(os.devnull, "wb") as sink:
    for args, runs in [(["--help"], 30), (["simulate", "equipment-demo"], 30)]:
        samples, peaks = [], []
        for i in range(runs + 1):
            start = time.perf_counter_ns()
            pid = os.posix_spawn(exe, [exe, *args], os.environ,
                                 file_actions=[(os.POSIX_SPAWN_DUP2, sink.fileno(), 1)])
            _, status, usage = os.wait4(pid, 0)
            end = time.perf_counter_ns()
            assert status == 0
            if i:
                samples.append((end - start) / 1_000_000)
                peaks.append(usage.ru_maxrss)
        for values in (samples, peaks):
            print(args, statistics.median(values), min(values), max(values))
PY
```

For the two optional installed measurements, substitute their argument lists and use nine runs. `wait4` exposes `ru_maxrss` on Linux. These separate commands include startup and complete command work. Subtracting one median from another does not isolate a reliable runtime phase.

## Code and dependency review

Line counts include comments and whitespace, with test files counted separately. They identify where responsibility has accumulated and do not measure cyclomatic complexity.

| Area | Lines | Observation |
| --- | ---: | --- |
| Runtime and runtime tests | 478 + 992 | The runtime owns state and effect application. Per-channel getters and setters repeat a small pattern. Checks for valid survivors and subsequent mutation are separated for atomicity. Repeated global scans are the measured concern. Test size reflects lifecycle, ordering, and overflow checks. |
| CLI | 1,412 | Argument dispatch, resource and content inspection, and multiple demos share the file. Several demos repeat fixture setup and reporting while each calls the library for calculations. Moving demo presentation to a module could improve navigation if this file keeps growing. |
| DAT and VFS | 421 + 503 core lines | DAT owns bounded archive parsing and extraction. VFS owns precedence and paths. VFS has 348 additional lines across game discovery, loose mounts and ignore sidecars. Candidate reporting and repeated normalization are visible overhead with measured sub-microsecond normalization. |
| Content loading | 210 core, 722 items, 724 schematics, 351 effects | Content modules keep legacy decoding and provenance separate from runtime. Schematic audit and readiness add 210 and 163 lines. Their shared per-audit work limits duplicate parsing, while individual calls can repeat table loads. |
| Mod loading | 227 core, 126 manifest, 242 plan | Discovery, manifest validation, and edge ordering have separate responsibilities. Mount planning stays out of stat queries and steady-state VFS resolution. |

| Direct dependency | Purpose |
| --- | --- |
| `cap-std` | Capability-relative resource and package filesystem access. |
| `cap-fs-ext` | No-follow directory and file opens for package paths. The separate API usage warrants keeping both capability crates with the current mount safety guarantees. |
| `flate2` | DAT zlib decoding with the existing Rust backend. The harness also reuses its encoder. |
| `serde` | Typed manifest and mount deserialization. |
| `toml` | Bounded manifest parsing with the selected parsing, Serde, and standard-library features. |
| `semver` | Package versions and dependency requirements. |

The host-target Cargo tree listed 34 distinct dependency package versions besides Arcanum-RS under normal edges. None of the direct dependencies was found redundant. No dependency or build profile was added for benchmarking. Loading and asset validation remain separate from the asset-free runtime.

## Follow-up and regression testing

- **Milestone 25** should prototype actor-local activation iteration behind the existing runtime API. Measure the 100- and 1,000-actor cases against this baseline and quantify any extra memory. Compare replacement and removal behavior with the existing regressions for independent sources, signed cancellation, atomic overflow, and addition before floors. Treat the 5,000-actor case as a stress diagnostic.
- Rerun the same workloads in release mode for changes to stat queries or lifecycle paths. Preserve workload dimensions and report medians and spread for several runs on the same host. Keep portable correctness tests as the required gate. Timing and RSS comparisons on shared CI can flag large changes for review without imposing a fixed cross-machine threshold.
- Profile real content consumers before adding resource caches, index sharing, or parser reuse. The narrow evidence today is that warmed index opening, decompression and MES work are measurable, while single-resource lookup is relatively small. Measure cold I/O and an actual mod loadout separately if either becomes a priority.

## Verification

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo build`, `cargo build --release` and `git diff --check` passed. An offline sandbox without access to CE, TIG, game assets, or external mods passed all 98 portable tests, ran all five headless demos, and ran the release benchmarks. All 12 optional installed-data tests passed, including `vfs-smoke`. Both release schematic audits reported **119/119**.

## Milestone 25 actor-local activation iteration

### Design and invariants

Each actor now owns a `Vec<ActivationId>` in increasing ID order. The
existing global `BTreeMap` owns the full records and serves direct ID lookup.
AC, resistance queries, and checked totals resolve only IDs in the relevant
actor's vector. With `k` grants on that actor and `A` grants in the runtime,
the traversal is over `k` IDs with logarithmic global lookups. Electrical
resistance still traverses the local list twice to calculate additions and
then floors. There are no remaining global activation traversals in these
runtime paths.

Validation precedes mutation. Activation inserts the record and appends its
ID. Single removal locates the sorted ID, shifts later IDs in the vector,
and deletes the record. Unequip scans only the wearer's vector, removes that
source's records, and retains surviving IDs in their original order. It
clears equipment ownership after those removals. Overflow, an unsupported
operation, or an invalid handle leaves both collections and equipment
associations intact. The queries still use wide signed sums, check before
applying floors, and clamp only the final ordinary resistance result.
[Runtime implementation](../src/runtime.rs) · [Ownership invariants](ARCHITECTURE.md#headless-effect-activation-ownership)

### Paired benchmark method

The Milestone 24 tables above are historical. This comparison reruns the
unmodified runtime at `b6a07a7` and the actor-local runtime using the same
updated harness. Both executables ran consecutively on the same i5-6300U,
pinned to logical CPU 2, using Rust 1.100.0 and the default release bench
profile. The governor was `powersave`. Other host activity was present,
particularly in the stress batches. Host timing results are descriptive.
The offline sandbox run is a separate verification.

The first four cases retain four grants and two items per actor. The dense
case has four actors and 256 grants per actor. The dense case uses 2,000
operations per timed batch and 20,000 for direct lookups. Setup occurs
outside timing. The harness now also times each resistance channel.
Isolated activation, removal and unequip timings bracket just that
operation, with the inverse or setup operation outside its timed interval.
The clock-read overhead is included in those isolated timings. The batch
pair and equipment cycle are directly comparable to the original harness.

Use a disk-backed benchmark directory with enough space for separate builds.
The resource fixture honors `TMPDIR` through `std::env::temp_dir` and removes
its scratch directory on normal exit. The runtime-only workloads create no
fixture files. For example, from the Milestone 25 worktree:

```sh
root=$(mktemp -d "${ARCANUM_BENCH_TMPDIR:-$PWD/target}/arcanum-m25.XXXXXX")
trap 'find "$root" -depth -delete' EXIT
mkdir -p "$root/before" "$root/tmp"
git archive b6a07a7 | tar -x -C "$root/before"
cp benches/baseline.rs "$root/before/benches/baseline.rs"
export TMPDIR="$root/tmp"
taskset -c 2 cargo bench --offline --locked --bench baseline \
  --manifest-path "$root/before/Cargo.toml" -- runtime
taskset -c 2 cargo bench --offline --locked --bench baseline -- runtime
```

Create the chosen parent directory first. Use the same two commands with
`-- runtime-memory 1000` in place of `-- runtime` for fresh-process memory
observations.

### Timings

Each cell shows the before and after medians in µs per operation. Each
workload used one warm-up batch and seven samples. The 1, 100, 1,000 and
5,000 actor cases used 100,000, 10,000, 2,000 and 400 operations per sample,
respectively, with ten times those counts for direct lookup. Query results
are consumed with `black_box`.

| Actors × grants per actor | Effective AC | AC speedup | Three resistance queries | Resistance speedup |
|---|---:|---:|---:|---:|
| 1 × 4 | 0.0226 → 0.0233 | 0.97× | 0.086 → 0.084 | 1.02× |
| 100 × 4 | 1.591 → 0.126 | 12.6× | 6.738 → 0.919 | 7.3× |
| 1,000 × 4 | 21.541 → 0.284 | 75.8× | 88.442 → 1.198 | 73.8× |
| 5,000 × 4 | 321.244 → 0.323 | 996× | 1,456.048 → 1.187 | 1,227× |
| 4 × 256 | 5.303 → 10.711 | 0.50× | 31.280 → 54.888 | 0.57× |

| Actors × grants per actor | Fire | Electrical | Poison | Direct activation lookup |
|---|---:|---:|---:|---:|
| 1 × 4 | 0.023 → 0.023 | 0.042 → 0.042 | 0.023 → 0.023 | 0.010 → 0.011 |
| 100 × 4 | 1.646 → 0.155 | 3.383 → 0.281 | 1.788 → 0.122 | 0.023 → 0.036 |
| 1,000 × 4 | 20.451 → 0.292 | 44.697 → 0.541 | 35.217 → 0.278 | 0.077 → 0.090 |
| 5,000 × 4 | 274.137 → 0.899 | 570.842 → 0.716 | 328.800 → 0.381 | 0.163 → 0.091 |
| 4 × 256 | 5.312 → 11.670 | 15.272 → 26.757 | 6.810 → 10.730 | 0.038 → 0.027 |

At 1,000 actors, the seven AC samples ranged from 20.41–22.21 µs before
and 0.24–0.76 µs after. The three-query batch ranged from 85.58–94.18 µs
before and 0.94–1.56 µs after. At 5,000 actors those ranges were
286.40–447.93 µs and 0.31–0.42 µs for AC, and 1,398.16–1,896.08 µs and
1.14–1.31 µs for the three queries. Direct ID lookup uses the same map
lookup in both revisions. Its variable measurements include changes in
cache conditions and host noise.

| Actors × grants per actor | Activate | Remove activation | Unequip | Activate + remove | Equip + grant + unequip |
|---|---:|---:|---:|---:|---:|
| 1 × 4 | 0.114 → 0.138 | 0.105 → 0.156 | 0.133 → 0.178 | 0.168 → 0.212 | 0.210 → 0.279 |
| 100 × 4 | 3.216 → 0.286 | 2.854 → 0.275 | 4.522 → 0.437 | 5.824 → 0.483 | 7.732 → 0.547 |
| 1,000 × 4 | 74.657 → 0.396 | 71.230 → 0.354 | 66.161 → 0.453 | 94.021 → 0.527 | 136.257 → 0.693 |
| 5,000 × 4 | 710.458 → 0.297 | 609.978 → 0.305 | 974.985 → 0.536 | 1,369.805 → 0.521 | 1,399.479 → 0.720 |
| 4 × 256 | 13.614 → 19.914 | 18.809 → 19.769 | 16.476 → 34.422 | 23.420 → 39.700 | 40.814 → 51.863 |

Mutation timings target the first actor in an already-populated runtime.
Each timed unequip removes one grant from the extra source. The runtime
tests exercise unequip with several grants from one source. The isolated
times and batch-cycle totals come from separate measurement loops.

Fixture setup took approximately 88.8 → 4.1 ms at 1,000 actors and
9,763 → 21.2 ms at 5,000 actors. These are single observations for
constructing the synthetic runtime and its grants, separate from the
seven-sample query and mutation measurements.

### Memory and scaling

Linux `/proc/self/status` provides coarse process RSS. Each cell below
is the median of three fresh processes. The setup increase subtracts
each process's pre-setup RSS before taking the median. That figure
includes the benchmark fixture, allocator and page-residency effects.

| Actors × grants per actor | Retained RSS before → after, KiB | Setup increase before → after, KiB |
|---|---:|---:|
| 1 × 4 | 2,580 → 2,632 | 132 → 132 |
| 100 × 4 | 2,704 → 2,720 | 208 → 216 |
| 1,000 × 4 | 3,400 → 3,488 | 888 → 980 |
| 5,000 × 4 | 6,380 → 6,836 | 3,868 → 4,388 |

On this 64-bit host the vector header is 24 bytes per actor and each ID
is 8 bytes. An empty vector has no heap allocation. Four IDs at capacity
four account for 56 bytes of header and element storage per populated
actor, about 273 KiB for 5,000 actors. The larger process-level difference
includes allocator and tree node overhead and is subject to RSS variation.
The runtime, item instance and activation records remained 80, 32 and
64 bytes respectively.

With *k* local activations and *A* total activations, each local pass
does *k* ordered ID reads and *k* authoritative tree lookups, with
`O(k log A)` lookup work after locating the actor. Electrical queries
currently make two local passes, one for additions and one for floors.
Validation before mutations also makes local passes. Individual removal
uses a binary search and shifts the remaining IDs. Unequip filters only
the owner's list and deletes matching records from the global tree.
Production runtime queries and mutations have no full activation-map scans.

The many-actor, few-grant workloads benefit enough to justify one
actor-local vector and its update invariant. Single-actor query timings
are roughly unchanged, while single-actor mutations take tens of additional
nanoseconds. With 256 grants on each of only four actors, repeated tree
lookups cost more than walking the prior global tree. Dense AC queries
took about twice as long, and unequip took about twice as long as well.
Treat this as a known stress-case regression. Measure grant counts from
the next runtime consumer before tuning that shape. If repeated Electrical
queries still dominate, measure a single local pass that accumulates the
sum and strongest floor, preserving the overflow check before applying
the floor. Keep both workloads in future comparisons.

### Verification

Formatting, Clippy with warnings denied, 99 portable tests, debug and
release builds, and `git diff --check` passed. A network-isolated
sandbox with the project, Rust toolchain and cached crates ran all 99
portable tests, all five demos and the complete release benchmark.
The sandbox had no CE, TIG, original assets or external mod directories.
All 12 optional installed-data tests passed, including `vfs-smoke`.
Reference validation and supported-content readiness each passed 119/119
learned and found schematics.

## Milestone 50 consolidation

### Matched workloads

Measurements use two offline optimized `--features windowed` binaries from
immediately before and after the three stabilization changes. The same
ThinkPad X270 ran both builds with its i5-6300U, Intel HD Graphics 520,
16 GiB RAM, kernel 7.2.15-1-omarchy, Rust 1.100.0 and Mesa 26.2.5 over
native Wayland. The Vulkan device was the Intel integrated GPU. The frame
timings below are independent of the offscreen pixel-readback tests.

- **Cold preparation.** Run `art world-inspect` in a fresh process per
  sample, seven times per scene with the OS file cache left enabled.
  Bates Mansion uses sector (1,1), camera (91,79) and hour 12.
  K’na Tha's brazier court uses sector (12,12), camera (798,786) and
  hour 0. Both use 1280×720. The reported load timer covers sector
  preparation. Object import and ART timings can overlap within that
  timer and should not be added to it.
- **Streaming.** Replay five runs along the original K’na Tha sector
  strip from (5,14) toward (18,14) in 2,560-by-1,280-pixel isometric
  steps and return to the first view. Use a 1280×720 viewport, wait on
  worker completion and use zero direction for a reproducible
  demand-only cache test. Run 250,000 unchanged ready-view calls per
  replay to measure scheduling in isolation.
- **Interactive rendering.** Run `art world` with the same scene
  positions, sizes and lighting and collect `--trace` output. For Bates,
  use `--animation-ms 90 --light-probe 90 79`, warm both light positions,
  then collect 60 alternating one-tile light moves. For the court, use
  live animation, warm the visible flame frames and sample 4.5 seconds
  of flame-driven redraws. Use the same input spacing for both backends
  and both builds. Vulkan completion is the traced wait through GPU
  submission completion. It includes host work and differs from the
  timestamped sprite pass and from the host return from `present`.
  Physical display scanout is outside these timers.

### Regression scenes

| Case | Primary check |
| --- | --- |
| Bates Mansion (91,79), lit and unlit | 268-wall audit, portals, furniture, dynamic-light move and exclusion, fixed animation time |
| Bates kitchen mobile (80,81) | Original shadow mask, overlap and clipping, CPU/GPU equality during light updates |
| K’na Tha wilderness and populated seam around (383,928) | Real adjacent sectors, global ordering, resize, eviction and repeatability |
| K’na Tha Forest Passage and brazier court around (798,786) | Original surfaces, static and object lighting, saturating flame blend, live deadline |
| K’na Tha rabbit at (420,814) | Finite fidget, direction and pivots, fixed-time comparison |
| K’na Tha boundary at (575,928) | Explicit missing sector and stable viewer background |

Run the headless regression suites with `cargo test --offline --locked`
and `cargo test --offline --locked --all-features`. Use
`ARCANUM_GAME_DIR` and `ARCANUM_MODS_DIR` with `cargo test --offline
--locked -- --ignored` for installed-data checks. On a hardware Wayland
host, run `cargo test --offline --locked --release --features windowed --lib
gpu::tests -- --ignored --test-threads=1` with `ARCANUM_GAME_DIR` and
the prototype’s historical backend selector. Those parity tests reported the
fixture, animation time, coordinate and colors of the first wrong pixel.
Native captures and per-stage timing traces belong under
`target/visual-checks/` and stay local.

### Consolidation results

| Fresh-process CPU stage | Before median | After median |
| --- | ---: | ---: |
| Bates sector preparation | 72.46 ms | 47.51 ms |
| Bates object import | 41.36 ms | 20.52 ms |
| Court sector preparation | 55.16 ms | 37.26 ms |
| Court object import | 36.40 ms | 16.03 ms |

Bates ART read/decode medians were 27.16/14.50 ms before and
25.84/13.71 ms after. Court ART read/decode medians were
19.03/6.95 ms before and 20.66/7.20 ms after. The largest
improvement was in object import, where indexed DAT prefix matches
replace repeated archive scans. The consolidated build's cold
sector-preparation maxima were 48.65 ms for Bates and 38.41 ms for
the court in the paired repeat.

| Streaming or scheduling stage | Before median | After median |
| --- | ---: | ---: |
| Unchanged ready-view scheduling, isolated | 1.893 µs | 0.065 µs |
| Outbound sector traversal, including worker readiness | 114.77 ms | 48.01 ms |
| Back to initial view after eviction | 19.04 ms | 7.11 ms |
| Bates Vulkan redraw sector scheduling | 6.56 µs | 0.14 µs |
| Court Vulkan redraw sector scheduling | 6.92 µs | 0.31 µs |

The traversal read or attempted 15 sectors, evicted three entries from
the 12-slot cache and decoded zero ART frames on the return in both
builds. Waiting for worker readiness in the replay measures elapsed wall
time. The Wayland event thread continued reporting zero synchronous
loading wait. A required sector can still delay publication of a new
view while the last complete frame remains visible.

| Warm 1280×720 workload | Before median / p95 / max | After median / p95 / max |
| --- | ---: | ---: |
| Bates CPU compose | 13.52 / 13.89 / 18.10 ms | 13.94 / 14.82 / 21.10 ms |
| Bates CPU compose, pack and submit | 15.16 / 15.54 / 19.82 ms | 15.59 / 16.46 / 22.80 ms |
| Bates Vulkan completion | 3.52 / 4.21 / 4.77 ms | 3.47 / 4.28 / 5.09 ms |
| Bates Vulkan timestamped sprite pass | 1.73 / 2.34 / 2.92 ms | 1.74 / 2.04 / 2.52 ms |
| Court CPU compose | 9.76 / 10.93 / 22.23 ms | 9.91 / 11.27 / 11.36 ms |
| Court CPU compose, pack and submit | 11.43 / 12.61 / 24.04 ms | 11.59 / 12.94 / 13.12 ms |
| Court Vulkan completion | 3.04 / 3.76 / 4.53 ms | 3.00 / 3.49 / 3.76 ms |
| Court Vulkan timestamped sprite pass | 1.18 / 1.50 / 1.90 ms | 1.17 / 1.55 / 1.60 ms |

Vulkan host submit and presentation-call medians were 0.127/0.165 ms
before and 0.127/0.162 ms after in Bates and 0.139/0.166 ms before
and 0.133/0.156 ms after in the court. Vulkan shadow selection during
the Bates probe moves took 4.54 → 4.76 µs median. The whole light
update took 0.164 → 0.163 ms median. There were no warm texture
uploads in either sampled GPU workload and no sector reads or ART
decodes during the 60 light moves. The court presented 50 traced frames
in each 4.5-second sample. A separate stationary Bates capture submitted
zero additional Wayland buffers across the two three-second idle
intervals per backend.

After resize and Home the i915 resident graphics counter was unchanged
at 64,676 KiB for Bates and 64,608 KiB for the court. Actual texture
payloads are smaller than this driver counter. At the matched initial
1,536×864 compositor-selected surface, both builds uploaded 157 Bates
textures (3,223,064 payload bytes), with 11.18 → 11.28 ms observed
upload time in the paired run. The paired warm measurements use only
1280×720 frames. CPU composition medians were slightly slower in the
repeat, with mixed tail results across runs. The selected changes do
not alter the CPU compositing inner loop. The measurements support
faster preparation and less scheduler work. They do not establish a
composition speedup or a sustained frame-rate claim.

Real Wayland PNGs matched exactly between the before and after builds
for fixed-time Bates, and between CPU and Vulkan for Bates, the brazier
court, the rabbit, the populated seam and the missing-sector boundary.
Pan, resize and Home restored the fixed-time images. OpenGL matched the
CPU captures for the seam and rabbit, including the resized view.
Synthetic fractional-alpha edges retain the existing one-byte tolerance
for two known fixture pixels. Original scene comparisons require exact
agreement.
