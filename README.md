# Arcanum-RS

**An open-source Rust reimplementation of the engine behind *Arcanum: Of Steamworks and Magick Obscura*.**

Arcanum-RS aims to run the original game data in an independent, modern engine while preserving Arcanum's mechanics, atmosphere, and freedom of choice. The long-term goal is an extensible, moddable engine in the spirit of OpenMW: faithful to the original game, but no longer constrained by its original executable.

> **Status: early playable alpha.** Arcanum-RS has a native Vulkan frontend and substantial working gameplay systems. It is **not yet a complete replacement for the original game**. Some dialogue, quests, scripts, AI behavior, and visual details remain unsupported or imperfect. See [Known Issues](docs/KNOWN_ISSUES.md) before treating it as a full campaign playthrough.

Arcanum-RS is independent of Arcanum Community Edition and the original rights holders. **No original game assets are included.** You need your own installed copy of Arcanum.

## What works today

| Area | Implemented capabilities |
| --- | --- |
| **Native engine** | Rust game runtime, Vulkan rendering via `wgpu`, original ART resources, world and interior loading, lighting, roofs, animation, audio, and Bink cinematics. |
| **Character creation** | Original-style New Game flow, races, backgrounds, portraits, starting character points, equipment, and starting merchant. |
| **Exploration** | Click-to-move navigation, running, doors, interiors, local and world maps, travel, camera controls, and save/load. |
| **Role-playing systems** | Attributes, skills, training, experience, levels, alignment, magickal aptitude, the 16 colleges and 80 spells, and 56 technological degrees and schematics. |
| **Interactions** | Original-data dialogue and SCR script execution, quest journal, inventory, equipment, looting, merchants, locks, consumables, resting, and game time. |
| **Combat** | Real-time, turn-based, and fast turn-based combat; weapons, ammunition, spellcasting, hostility, followers, and selected original AI rules. |
| **Party** | Recruitment and dismissal, follower orders, equipment and inventory, travel, combat participation, and progression. |
| **Destructible objects** | Forced attacks, damage and durability, destructible scenery and containers, explosives, destruction scripts, and persistent world changes. |
| **Modding foundations** | Original-data VFS, archive and loose-file overrides, dependency-aware mod manifests, replaceable UI packages, and data-driven content loading. |
| **Developer tools** | Console, local semantic RPC, original-resource inspection, diagnostic snapshots, and headless world-compatibility scanning. |

These are implemented systems, **not claims of complete original-game compatibility**. For example, all original spell and technology entries can be learned, but some interactions and script dependencies are still incomplete.

## Build and play

### Requirements

- A **Linux** system with a Vulkan-capable GPU and working Vulkan drivers. Linux is the primary tested platform; the project has been exercised on Intel HD 520 graphics.
- A recent Rust toolchain supporting **Rust edition 2024**, including Cargo.
- A legally obtained, installed copy of **Arcanum: Of Steamworks and Magick Obscura** and its original data files.

### Quick start

```sh
git clone https://github.com/xi-void/arcanum-rs.git
cd arcanum-rs
cargo build --locked --release --features windowed

config_dir="${XDG_CONFIG_HOME:-$HOME/.config}/arcanum-rs"
mkdir -p "$config_dir"
cp -n docs/config.example.toml "$config_dir/config.toml"
```

Edit `~/.config/arcanum-rs/config.toml` (or its `$XDG_CONFIG_HOME` equivalent) and set the path to **your** installed Arcanum directory:

```toml
game_data = "/path/to/your/Arcanum"
```

Then launch:

```sh
target/release/arcanum-rs
```

Choose **Single Player → New Game** to create a character, allocate the five starting points, visit the starting merchant, and enter the original Crash Site. Original cinematics can be skipped with **Escape**.

See the [configuration reference](docs/APPLICATION_CONFIG.md) for graphics, audio, controls, UI packages, mod selection, and developer settings. The game data is loaded from your installation and is not copied into the repository.

### Controls at a glance

| Input | Action |
| --- | --- |
| Left-click / Shift + left-click | Move / run; interact with a nearby object or NPC |
| WASD, arrow keys, or screen edge | Pan the camera |
| Home / F5 | Center camera / toggle player follow |
| Mouse wheel / 0 | World zoom / reset zoom |
| R | Enter or leave combat stance |
| Space / E | Switch combat mode / end turn |
| Ctrl + left-click in combat | Force an attack on an eligible world object |
| Middle-click over overlapping actors or corpses | Highlight the next body under the pointer. Left-click to act on it. |
| I / C / L | Inventory / character sheet / quest journal |
| M / Z / Shift+Z | In-game map / world overview / detailed world map |
| [ / ] | Adjust interface scale |
| F7 / F8 | Quick save / load |
| Escape | Close a panel or open the game menu |
| F10 | Developer console, when developer mode is enabled |

The Classic interface uses the original game's artwork. An alternative **Field Notes** HUD demonstrates the externally configurable UI system. See [UI Themes](docs/UI_THEMES.md).

## Compatibility and current limitations

The aim is to interpret the **original campaign resources** through reusable engine systems, rather than manually recreating individual towns or hardcoding quest outcomes. Arcanum Community Edition (CE) and TIG are used as **read-only implementation references** for understanding the original engine; Arcanum-RS is an independent Rust runtime.

Original content is extensive, and support is still developing. In particular:

- Not every original DLG/SCR instruction, quest dependency, NPC reaction, or conversation path is fully supported.
- Combat AI, equipment scripts, magic effects, follower behavior, and some visual details still have compatibility gaps.
- A complete, uninterrupted playthrough of the original campaign is **not yet guaranteed**.
- Mod manifests and UI overrides work, but a general-purpose gameplay scripting API and expanded character-system definitions are **future work**.

Problems are tracked in [Known Issues](docs/KNOWN_ISSUES.md). Technical details and coverage research are documented separately under [`docs/`](docs/); the README intentionally does not serve as a historical test log.

## Modding philosophy

The original game editor permits new locations, NPCs, dialogue, and other content, but many engine rules and interfaces are difficult to extend. Arcanum-RS is being designed to make those boundaries more accessible.

Available foundations include:

- An original-data virtual filesystem with predictable resource precedence and overrides.
- Declarative mod manifests with dependency and load-order handling.
- Replaceable HUDs and interface assets without rebuilding the engine.
- Developer inspection tools to identify original objects, scripts, and resource sources.

**Long-term direction:** deeper gameplay scripting, easier content extension, and flexibility beyond hardcoded original engine limits. These are goals, not features already delivered. See [Architecture](docs/ARCHITECTURE.md) and [UI Themes](docs/UI_THEMES.md).

## Developing and contributing

Bug reports, compatibility findings, Rust contributions, and modding ideas are welcome. Particularly useful reports include the **original location or object**, steps to reproduce, what happens in Arcanum-RS, what happens in the original game or CE, and relevant diagnostic output.

Please open a [GitHub issue](https://github.com/xi-void/arcanum-rs/issues) for a reproducible defect or propose focused changes through a [pull request](https://github.com/xi-void/arcanum-rs/pulls). Prefer reusable fixes to original engine behavior over location-specific patches. Do not include proprietary Arcanum assets in contributions.

For developers:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --features windowed
```

Use the existing CLI and RPC interfaces for targeted diagnostics. The console is available with **F10** after enabling developer mode. It provides testing operations such as `player addgold`, `player additem`, and `tgm`; ordinary gameplay starts with those tools disabled.

Documentation:

- [Architecture and CE compatibility](docs/ARCHITECTURE.md)
- [Application configuration](docs/APPLICATION_CONFIG.md)
- [Developer console](docs/DEVELOPER_CONSOLE.md)
- [Machine-readable RPC diagnostics](docs/MACHINE_DIAGNOSTICS.md)
- [Agent diagnostic workflow](docs/AGENT_WORKFLOW.md)
- [Original world compatibility research](docs/WORLD_COMPATIBILITY_RESEARCH.md)
- [Known issues](docs/KNOWN_ISSUES.md)

## Roadmap

- [x] Original archive decoding, resource resolution, and mod-aware VFS
- [x] Native Vulkan renderer and playable game frontend
- [x] Character creation, progression, inventories, combat, followers, and native saves
- [x] Core world interactions, travel, destructible objects, and a substantial original-data script interpreter
- [ ] Broader original campaign, dialogue, scripting, and AI compatibility
- [ ] Comprehensive original-content and presentation fidelity
- [ ] Expanded public modding and scripting interfaces
- [ ] Cross-platform validation and release packaging

The focus is **playable compatibility first, extensibility throughout, and systematic fidelity work as the connected engine matures**.

## License, assets, and acknowledgements

Arcanum-RS is distributed under the **GNU General Public License, version 3**. See [LICENSE](LICENSE). Third-party dependencies retain their respective licenses and notices.

The native cinematic player uses [`infinitier_bik_decoder`](https://crates.io/crates/infinitier_bik_decoder), a Rust Bink decoder based on FFmpeg codec implementations. The decoder and its dependencies carry separate licensing obligations; distributors of compiled builds must comply with those terms and provide the required corresponding source and notices.

**Arcanum game data, artwork, movies, music, and other proprietary assets are not provided.** Users must supply their own installation. Arcanum and its associated intellectual property belong to their respective rights holders. This project is not affiliated with or endorsed by those rights holders.

### Related projects

- [Arcanum Community Edition](https://github.com/alexbatalov/arcanum-ce), an important reference for original behavior.
- [Arcanum CE Vanilla Restoration](https://github.com/xi-void/arcanum-ce), a related restoration effort.
- [OpenMW](https://openmw.org/), an inspiration for the long-term replacement-engine and modding approach.
