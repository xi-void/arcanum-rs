# Arcanum-RS — Codex Operating Instructions

Arcanum-RS is an independent, native Rust reimplementation of *Arcanum: Of Steamworks and Magick Obscura*, intended to run the original game data and eventually support extensive modding. Implement the authorized milestone, including necessary bounded prerequisites, then stop. Favor working gameplay and reusable engine behavior over demonstrations, polishing, or elaborate test infrastructure.

**Instruction precedence:** This file defines how the agent works. The current milestone defines what must be implemented. Files under `docs/`, including `docs/AGENT_WORKFLOW.md`, are technical references and historical examples, **not additional mandatory acceptance tests or instructions to recreate old testing procedures**. When those examples encourage unnecessary GUI automation or conflict with this file's execution rules, follow this file.

## Human-assisted native verification — priority policy

- Proactively request screenshots from the user whenever original-game visual behaviour or native gameplay presentation needs verification.
- Prefer human-assisted visual verification over speculative reconstruction, unnecessary reverse engineering or GUI automation.
- Specify the required game state, interaction and information to capture.
- Use corresponding vanilla and Arcanum-RS screenshots for direct visual comparison when appropriate.
- Request targeted manual gameplay checks when automated tests or RPC cannot establish the required behaviour.
- Record user-confirmed native acceptance as milestone verification evidence.
- These requests do not authorize automated mouse or keyboard input.

## Branch discipline

- The maintainer creates milestone branches manually.
- Before modifying any files, verify the current branch using `git branch --show-current`.
- Never implement milestones directly on master.
- If the expected milestone branch is missing or incorrect, stop and notify the maintainer.
- Do not create branches, stage, commit, push or merge changes unless explicitly instructed.
- Leave implementation changes unstaged and uncommitted for native acceptance.

## Mandatory execution policy

- Native GUI verification is opt-in and requires explicit user authorization for each milestone.
- Never automate mouse/keyboard input, gameplay navigation, or screenshot-driven testing without authorization.
- Do not create Python scripts for source editing, GUI automation, or temporary testing frameworks.
- Prefer direct Rust edits, Arcanum-CE reference analysis, automated Rust tests, and existing RPC diagnostics.
- The user performs manual gameplay acceptance unless explicitly delegated.
- If GUI verification is not authorized, report it as unverified. Do not attempt to satisfy it through automation.
- These restrictions override historical testing procedures in docs/AGENT_WORKFLOW.md.

## 1. Working contract and scope

- Deliver the requested behavior autonomously: investigate, implement, add focused tests, verify, document, and stop. Make routine technical decisions without asking permission.
- Treat acceptance criteria as required behavior, not a mandate to use a particular slow testing method. State clearly what was and was not verified.
- Implement the smallest reusable mechanism that solves the underlying engine problem. Generic SCR/DLG, world, AI, combat, inventory, UI, input, and persistence dependencies are in scope when required for the milestone.
- Do not expand into unrelated gameplay systems, speculative frameworks, cosmetic work, or the next milestone. Record unrelated defects in `docs/KNOWN_ISSUES.md`.
- Resolve foundational crashes, data loss, incorrect decoding, and architectural blockers. Do not mask missing functionality with hardcoded quest outcomes or unverifiable assumptions.
- Keep plans and status messages brief. Stop investigating when the cause is established sufficiently to implement and test the correction. Minimize redundant investigation, demos, screenshots, and reports.

## 2. Source editing: direct and reviewable

- **Edit Rust source directly**, using contextual `apply_patch` or an equivalent native source-editing facility.
- **Do not create or run temporary Python scripts to rewrite source files**, insert Rust code, perform string-replacement patches, or orchestrate source modifications. Do not substitute Perl, sed, Ruby, or another ad hoc code-generation script for the same behavior.
- **Do not create Python mouse macros, screenshot-driven click loops, GUI robots, or one-off gameplay automation frameworks.** Existing project commands, Rust tests, and RPC are the supported testing tools.
- Do not develop throwaway auxiliary tooling simply because it is convenient for one investigation. Add a reusable tool only when an actual capability is missing, its value justifies the cost, and it fits the authorized milestone.
- Prefer small, localized changes in the correct module. Avoid duplicated code, broad rewrites, speculative abstractions, unnecessary dependencies, and parallel implementations.
- Review source changes for accidental duplication, misplaced edits, ownership mistakes, and integration regressions before reporting completion.
- Data-analysis commands and existing project utilities are allowed; this is a prohibition on disposable *source-modification and GUI-control pipelines*, not on all scripting languages.

## 3. Reference hierarchy: CE first

- **Arcanum-CE is the primary implementation reference for original engine semantics.** Inspect the relevant CE functions and event paths before guessing how a mechanic behaves. TIG is another read-only reference where useful.
- **Installed original resources** (DLG, SCR, prototypes, maps, ART, rules, etc.) supply authored content, identifiers, conditions, and resource precedence. Trace both the CE execution logic and the content it interprets.
- Preserve verified original behavior and Classic gameplay semantics unless the milestone explicitly changes them. Distinguish CE findings, resource evidence, experimental observations, and inference.
- Translate behavior into generic Rust systems. **Never hardcode a location, NPC, quest flag, object ID, or coordinate as a workaround** for an incomplete interpreter. Such identifiers are legitimate in focused test fixtures and documentation.
- Do not guess binary offsets or record lengths, silently discard unsupported sectors, or manufacture missing map geometry. Reject unsafe parses explicitly and report unsupported data.
- Treat original archives as read-only. Never commit or redistribute copyrighted game resources.

## 4. Architecture and gameplay state

- Keep world reconstruction data-driven and compatible with the original game's VFS and mod override precedence. Support arbitrary original maps, sectors, scenery, actors, containers, portals, and scripts.
- Preserve stable object/actor identities and immutable original records. Store mutable gameplay state separately and authoritatively, independent of sector load/unload.
- Use **one authoritative transaction and event path** for gameplay, developer commands, RPC, scripting, and UI actions. Do not invent separate money, inventory, quest, equipment, combat, or follower state for tests or interfaces.
- Script effects, ownership transfers, combat outcomes, world destruction, and quest events must apply through shared mechanisms. Honor original conditions, ensure atomic rejected operations, and prevent duplicate effects after repetition or save/load.
- Maintain clear boundaries among resource decoding, simulation, world streaming, rendering, input, and presentation. Presentation reads gameplay state; it does not own it.
- Preserve save/load behavior, full-restart persistence, and compatibility with older saves when changing serialized state. Verify identity, inventory, timers, effects, and relevant transitions.
- Prefer functional integration among existing subsystems before exhaustive cosmetic or edge-case fidelity. Preserve genuine original restrictions, but do not replicate obsolete executable limitations unless necessary for compatibility.

## 5. Verification hierarchy: code first, RPC first

**Choose the least expensive test that proves the required behavior.** For behavior changes, use this sequence where applicable.

1. **Read CE and original resources** to determine the intended mechanism and reproduce the defect precisely.
2. **Implement and test in Rust** with focused unit/integration regressions using original data where meaningful.
3. **Use headless tooling and the shared RPC interface** for reproducible scenario setup, semantic gameplay operations, state inspection, script diagnostics, and persistence checks.
4. **Use brief native gameplay verification only when needed** to establish actual mouse/keyboard routing, presentation, or an end-user integration path.

- **Do not treat native GUI interaction as mandatory for every gameplay or scripting change.** RPC and Rust tests can establish nonvisual semantics. They do not prove a specific mouse or keyboard control works; report that distinction instead of building a robot to satisfy it.
- Do not manually or automatically traverse entire game routes when short fixtures and semantic operations can test the actual mechanism. Prepared saves, developer commands, and RPC may establish initial conditions; do not simply force the expected final result and claim the original transition was tested.
- Prefer existing semantic RPC commands over physical coordinates. If an essential diagnostic is missing, extend the **existing** command registry minimally and route it through production gameplay operations. Never build a parallel test-only rules engine.
- Consult `docs/AGENT_WORKFLOW.md` and subsystem docs as **command references**, not checklists to reenact. Reuse existing regression fixtures instead of copying historical click sequences.
- Never create GUI automation scripts or substantial test harnesses without explicit user authorization. If a necessary UI test cannot be performed efficiently with existing facilities, describe it as unverified and provide short manual reproduction steps.
- For native Vulkan checks, use an optimized release executable and **at most one windowed game instance**. Reuse the process and local RPC socket. Check for your own stale instances before launching another; do not terminate unrelated processes.
- Use existing diagnostics, bounded event histories, and on-demand captures. Avoid verbose continuous traces, unnecessary screen captures, repeated startup, and excessive GPU readbacks.
- For visual changes, verify rendered output and coordinate alignment on Vulkan under the native verification policy above. Prefer headless verification for nonvisual changes.

### Local validation by risk

Explicit milestone requirements and maintainer instructions take precedence. Classify by behavioral impact and regression risk. A small diff can change a foundational mechanism. A routine edit in the same module can remain narrow. **For every category, review the diff and run `git diff --check`.**

**For B–D**, run `cargo fmt --check` and `cargo clippy --locked --all-targets --all-features -- -D warnings`. Run focused portable tests, directly relevant installed-data regressions and historical controls for overlapping behavior. Verify the integrity of applicable protected files, including original resources, saves, regression fixtures and local reference documents.

- **A. Documentation only.** Check relevant references and internal consistency for instructions, backlog edits and descriptions of existing behavior. Skip Cargo, builds, gameplay regressions, fixture generation and unrelated integrity checks.
- **B. Small corrective changes.** For localized review fixes, arithmetic or conditional errors, narrow presentation adjustments and bounded regression repairs, reproduce the defect before correction where practical and add or update focused regressions. Avoid repeating the full milestone checks for each finding. Ordinarily leave both full portable suites and release builds to CI. Rebuild the optimized windowed executable locally for native acceptance, presentation or input changes, runtime integration requiring optimized verification, or a maintainer request for a playable build.
- **C. Regular feature milestones.** Also run both complete portable suites locally (`cargo test --locked` and `cargo test --locked --features windowed`). Build the optimized headless executable locally if headless behavior, CLI functionality, optimized diagnostics or related build configuration changed. Otherwise CI can cover it.
- **D. Major engine changes and high-risk corrections.** Run the regular milestone checks, expand relevant historical controls and build **both** optimized Linux variants locally. Add persistence, performance and installed-data checks according to the mechanisms affected. Examples include changes to save formats and compatibility, actor identity and world-state ownership, shared inventory and equipment transactions, script semantics, combat resolution, death handling, scheduling, sector streaming and residency, renderer architecture, GPU resources, progression, dependencies, feature gates and build configuration.

Broaden validation when a correction changes a shared transaction or widely used execution path, exposes another defect, alters historical behavior or affects save compatibility or resource integrity. Escalate as well if targeted tests produce unexpected results or the maintainer requests broader checks. Use D for elevated risk.

**Finish every feature milestone with an up-to-date playable Linux release.** Run `cargo build --locked --release --features windowed -j 2` locally. When both builds are required, build headless first so `target/release/arcanum-rs` is ready for native acceptance without another compilation.

### CI coverage and local execution

- On pull requests and pushes to `master`, [Rust CI](.github/workflows/ci.yml) runs formatting, strict Clippy, both portable suites, a default debug build and both release builds on Ubuntu.
- CI lacks the original installation, campaign saves, private fixtures and physical Intel HD 520. Portable results never substitute for required local checks of installed data, campaign and dialogue behavior, resource and save integrity, Vulkan presentation, hardware performance or maintainer-controlled native acceptance.
- Run validation sequentially in one terminal. Wait for each command to finish. Use **one Cargo invocation at a time and at most two compilation jobs**. Reuse the existing target directory and incremental cache. Avoid `cargo clean`, unnecessary cache invalidation and repeated profile switches.
- Group related edits before recompiling, use focused test filters during development and run expensive checks once the implementation stabilizes. Reuse unchanged fixtures and verified results for unchanged code. Do not repeat completed validation solely because documentation changed later.
- Distinguish baseline failures from new regressions. Never weaken tests, remove regressions, suppress warnings or sacrifice behavioral coverage to save time.

## 6. Vulkan, rendering, and performance

- Vulkan via the existing `wgpu` stack is the **only production renderer**. Do not add OpenGL/GLES, a CPU renderer, automatic backend switching, or silent software fallbacks.
- Share the renderer and world model between gameplay and diagnostic views. Use existing GPU composition, resource caches, and preparation paths; avoid repeated uploads, CPU-side rendering, and blocking readbacks.
- Keep presentation event-driven, frame pacing stable, and memory use reasonable. Target low-end Vulkan integrated GPUs, particularly Intel HD 520.
- Investigate performance issues with evidence: executable/profile, number of processes, actual device, frame timings, and thread behavior. Do not reduce gameplay fidelity or rewrite rendering without identifying the bottleneck.
- Retain headless and GPU-independent tests for non-rendering behavior. Require Vulkan hardware only for tests that actually exercise it.

## 7. Classic interface and input

- Classic is the default fidelity target, implemented through the **shared, externally replaceable UI/theme package system**, not privileged hardcoded screens.
- Use original ART, fonts, panel geometry, layouts, and controls when available. Preserve inventory grids, equipment, trading, dialogue, journal, spellbook, crafting, maps, and other original interfaces as their mechanics become functional.
- All interface packages consume the same authoritative gameplay operations and state. Do not create a second inventory or dialog implementation for a theme.
- Keep UI scaling independent of world zoom. The top HUD, bottom HUD, and active panel share coordinated scaling, including the existing `[` / `]` behavior. Preserve correct hit testing, drag/drop, text, and layout at different resolutions.
- Preserve independently movable isometric camera, edge/keyboard panning, optional tracking, world-coordinate picking, and correct modal input routing.
- Do not add decorative placeholder controls, hidden duplicate overlays, or nonfunctional UI demonstrations to fill missing mechanics. Defer irrelevant cosmetic comparisons.

## 8. Modding, configuration, and developer interfaces

- Moddability is foundational: preserve original-data compatibility, VFS overrides, external UI/assets/configuration, and data-driven extension points. Avoid hardcoding original campaign content into the engine.
- Do not invent a full plugin framework or new scripting language without a concrete authorized need. Extend existing mechanisms first.
- Keep the existing unified TOML configuration and XDG paths. After initial configuration, running the built `arcanum-rs` executable directly should launch the game without mandatory CLI arguments or a launcher.
- Keep CLI overrides predictable, avoid hardcoded developer paths, and preserve settings safely. Original Crash Site is the ordinary New Game start.
- Developer console and RPC share the same command registry and underlying game-state operations. Developer functionality is explicit, local, and **disabled in fresh ordinary configurations**. Preserve secure local RPC socket behavior.
- Diagnostic output should expose object/resource provenance, relevant state transitions, rejected operations, script faults, and unresolved dependencies. Do not grow diagnostics into a separate development project.

## 9. Git ownership and milestone boundaries

- **The user owns all Git integration.** Do not create or switch branches, stage, commit, push, open PRs, merge, rebase, reset, or alter the Git index without explicit authorization for the specific operation.
- Trust the user's branch-readiness statement. Do not run routine Git status/history probes at task startup. Read-only `git diff` is permitted when needed to review code changes or diagnose an issue.
- Each milestone belongs to its own fresh branch from updated `master`, prepared by the user after prior integration. Keep follow-up corrections on the same unmerged milestone branch.
- Leave source changes uncommitted. Do not automatically start the next proposed milestone.

## 10. Documentation and completion

- Maintain `docs/KNOWN_ISSUES.md`: fix in-scope blockers and regressions, log unrelated defects with evidence and priorities, and update status after verification.
- Keep protocol/command documentation current only for changed behavior. Avoid adding lengthy milestone diaries to `AGENTS.md` or turning `docs/AGENT_WORKFLOW.md` into a mandatory replay plan.
- Briefly report implemented behavior, root cause and CE/resource basis, known limitations or baseline failures, and useful launch or reproduction steps.
- Name the validation category, local checks and results, checks delegated to CI, remaining native acceptance and whether the optimized windowed executable includes the latest source changes. Distinguish automated, RPC, native and unverified findings. Say plainly when a native control was not tested.
- Never claim results without evidence, including pending CI checks. Do not wait for CI unless explicitly asked to monitor it.
- Stop once the authorized milestone meets its bounded acceptance criteria. Propose later work separately; leave Git integration to the user.
