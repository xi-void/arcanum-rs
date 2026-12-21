# Vulkan renderer

The `windowed` build presents through wgpu's Vulkan backend on a compatible
hardware adapter. The headless build provides data inspection and asset-free tests.

```sh
cargo run --locked --release --features windowed -- \
  play "$HOME/Work/arcanum-ce-test"
```

The world, diagnostics, atlas inset and HUD use the same Vulkan compositor.
The atlas inset is rendered into a small resident texture and sampled in the
UI pass. Asset decoding, UI layout, sector preparation and gameplay run on
the host. The selected hardware adapter and presentation format are logged.
An incompatible graphics driver produces a Vulkan initialization diagnostic.

## Rendering contract

The world cache produces one ordered sequence of visible sprite draws and
their prepared light multipliers. CPU and GPU consume the same anchors,
decoded frame allocations, mirrored or rotated sprite pixels and
modulation. The compositor uploads decoded RGBA8 ART directly. The HUD
and 1×–3× world retain integer nearest-neighbor lookup. The live overview
uses alpha-weighted bilinear sampling at 0.75× and 2×2 or 4×4 boxes at
0.5× and 0.25×. Transparent RGB cannot bleed into a filtered edge.
Interlocking 78×40 ground diamonds keep their sample-centre mask so
adjacent partial alphas cannot expose the background. The shader multiplies
palette RGB by the original byte-domain uniform, floor or wall-column
values before source-over blending. It computes the same floor weights
and integer truncation as the CPU. Transparent texels discard. The
tested GPU target must offer a non-sRGB RGBA8 or BGRA8 UNORM surface so
the blend stays in the reference renderer's byte-domain color space.

The GPU encodes ordered six-vertex sprite quads. Consecutive draws with
the same texture and blend mode batch into one instanced call. Below 1×,
up to 1,536 live 78×40 frames can share one lazily allocated texture.
Two transparent texels around each slot isolate the filter samples.
Each instance retains its original position, lighting and draw order.
The sheet counts against the GPU budget. Dead frames free their slots,
and overflow uses ordinary sprite bindings. The bounded
GPU texture cache tracks decoded allocation identity, using a weak reference
so reloads cannot alias an old texture. It evicts inactive textures
under a 192 MiB or 8,192-texture limit. The reusable buffers hold up
to 65,536 instances and 1,048,576 wall-column values. A 7680×4320
logical view uses the same 1920×1080 target as the other scales.
The renderer uses no CPU-composed frame
as input. It neither duplicates nor changes world loading, light preparation
or sprite order.

The [live view budget](SECTOR_PREFETCH.md#live-camera-coverage) also
estimates two ground diamonds per 80×40 cell, including partial cells
at the edges. At 2560×1440 and 0.25× the 10240×5760 logical view budgets
37,410 terrain instances. At least 40% of the instance buffer remains
available for other draws. The compositor still checks actual instance,
column and texture use and reports resource errors. The physical framebuffer
stays at display resolution. A zero-sized window, an area over 16,777,216
pixels, dimensions beyond the device limit or an unstreamable 1× baseline
defer live redraw until a usable size returns.

The offscreen additive fixture verifies original indexed-color behavior
from TIG's `tig_color_add` and additive blits. Each nontransparent RGB
channel adds to the destination with saturation. Transparent texels leave
the destination unchanged. The fixture deliberately includes nonzero RGB
in a transparent texel, destination saturation and two overlapping draws.
World objects retain their existing source-over mode. Animated fire and
dynamic emitters remain outside this milestone.

The dependency APIs are from [wgpu 26.0.1](https://docs.rs/wgpu/26.0.1/wgpu/)
and [winit 0.30](https://docs.rs/winit/0.30.13/winit/).

## Validation

```sh
cargo test --locked --features windowed
ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test" \
  cargo test --locked --features windowed --lib gpu::tests -- --ignored --test-threads=1
```

The opt-in Vulkan suite covers palette colors, fixed lighting and blending,
animation, cache lifetime, clipping, world navigation, and the render-to-texture
map inset. [Earlier hardware measurements](GPU_WORLD_INTEGRATION.md) record the
pre-consolidation baseline.

The M167 resize control uses the [isolated Tarant daytime slot](SAVEGAMES.md#m167-live-world-overview)
and a fixed 0.25× request. It resizes the offscreen target, pans from a
sector centre to a junction and returns to 1080p.

```sh
play="$HOME/.local/share/arcanum-rs/regression-fixtures/m167-playtest"
XDG_DATA_HOME="$play" XDG_CONFIG_HOME="$play/readable-classic" \
  ARCANUM_GAME_DIR="$HOME/Work/arcanum-ce-test" \
  cargo test --locked -j2 --features windowed --bin arcanum-rs \
  installed_m167_resize_and_pan -- --ignored --nocapture --test-threads=1
```

On Intel HD 520 Vulkan with Classic at 175%, the 1920×1200 pan went
from 25 to 36 active sectors. The 2560×1440 view peaked at 40,329
instances and 4,380 draw calls. Both 3440×1440 and 3840×2160 rendered
at 0.5× and the return to 1920×1080 restored 0.25×. Across the sequence,
sampled peaks were 42 cached sectors, 74.4 MiB of raster descriptors,
72.2 MiB of cached ART pixels and 61.3 MiB of GPU textures. These
individual counters exclude other process allocations. This debug run
checked capacity and rendering, with no frame-rate target.
