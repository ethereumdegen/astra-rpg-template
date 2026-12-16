# Astra RPG Template

A small, playable third-person RPG in **Rust + Bevy**. Start with a quest you can finish in a few minutes, then change the world in the built-in map editor. You can play by hand or give a coding agent the same map, simulation and camera to work with.

[Quick start](#quick-start) · [Map editor](#map-editor) · [Astra + omp](#build-with-astra-and-omp) · [Game data](#make-it-yours) · [Automation](#automation-and-screenshots)

![The Wanderer at Bellweather Pass, with the Courier on the left, a shrine on the right and the north arch ahead](docs/screenshots/panorama.jpg)

## Quick start

Install [Rust](https://rustup.rs/) **1.97.1 or newer**. On Linux, install [Bevy 0.20.1's native dependencies](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md) for your distribution before the first build. Playing and editing in a window require a graphics driver and display. **No AI account or API key is required to run the game.**

```sh
git clone https://github.com/ethereumdegen/astra-rpg-template.git
cd astra-rpg-template
cargo run --locked
```

Run commands from the repository root so the game can find `assets/`. The first build compiles Bevy. For a quick content check without opening a window, run `cargo run --locked -- --check`.

### Your first quest

Press **E** beside the Courier. Follow the path north, face the stone keeper and cast **Pulse** with **1**. When the red circle fills, dodge with **Alt**. Recover the brass bell, return to the Courier and press **E** again. Open **I** to inspect the reward. The sash equips automatically if your waist slot is empty.

| Dodge the keeper's attack | Inspect the quest reward |
|:---:|:---:|
| ![The Wanderer dodges across the keeper's red attack ring](docs/screenshots/dodge.jpg) | ![The Courier sash equipped in the character and inventory screen](docs/screenshots/reward.jpg) |

Resting at a shrine sets your checkpoint, restores health and stamina, refills tea and respawns enemies. If you fall, press **E** to return. Character progress lasts for one run; the editor saves **maps**, not player saves.

<details>
<summary><strong>All game controls</strong></summary>

| Action | Input |
|---|---|
| Turn and look | Mouse; left/right arrows also turn |
| Move and strafe | W A S D |
| Zoom through to first person | Mouse wheel |
| Look around without turning / focus | Hold middle / right mouse |
| Sprint / crouch / jump | Shift / Ctrl / Space |
| Dodge or backstep from standing | Alt |
| Strike / cast | Left mouse or J / 1 or K |
| Drink tea / interact | R / E |
| Character and inventory | C or I; click a stack or select with arrows, then click its action or press Enter |
| Pause and release the mouse / resume | Esc |

</details>

## Map editor

**Make a copy first.** The editor opens an existing RON file. Without `--map`, saving writes to the bundled [Bellweather Pass](assets/maps/pass.ron). The examples below use a POSIX shell; on Windows you can copy the file in Explorer.

```sh
cp -n assets/maps/pass.ron assets/maps/my-pass.ron
cargo run --locked -- --editor --map assets/maps/my-pass.ron
```

![Overhead editor focused on the north arch, with the selected gate highlighted and collision rings around nearby rocks, pillars and trees](docs/screenshots/gate.jpg)

### Try a change at the north arch

1. Pan north with **W**. Click the **base** of the arch, then press **F**. The selection panel should say `gate`. The editor picks the object nearest the cursor on the ground, not the top of the mesh.
2. Toggle collision with **C**. Pines, rocks and pillars block movement. The arch itself is passable. Keep a clear lane down the middle.
3. Choose **Pine** with `[` or `]`, point beside the arch and press **P**. The new tree becomes the selection. Right-click to move it, or nudge it with the arrows.
4. Try **Ctrl+Z**, **Ctrl+Y**, then **Ctrl+S**. Wait for **Map saved** and exit with **Esc**. Launch your copy in play mode:

```sh
cargo run --locked -- --check --map assets/maps/my-pass.ron
cargo run --locked -- --map assets/maps/my-pass.ron
```

| Editor task | Input |
|---|---|
| Pan / fast pan / zoom | W A S D / hold Shift / wheel |
| Select / center / clear | Left-click at ground level / F / Tab |
| Cycle brush / place at cursor | `[` and `]` / P |
| Move / nudge | Right-click / arrows in 0.25 m steps, or 1 m with Shift |
| Rotate / scale / delete | Q or E in 15° steps / `-` or `=` / Delete |
| Show collision / undo / redo | C / Ctrl+Z / Ctrl+Y |
| Save / exit | Ctrl+S / Esc; press Esc again to discard unsaved work |

Keep exactly **one `Start`**. Move the existing `trailhead` instead of deleting it. Object IDs must be unique. The editor rejects blocked spawn and interaction points, but it doesn't prove there's a path between them. Walk the route after editing.

> The editor saves the whole map, including edits made by an agent in the same session. Don't edit that file externally while the editor has unsaved work. Restart the game to load saved changes.

## Build with Astra and omp

**Astra** is the model in this workflow. [Oh My Pi (omp)](https://github.com/can1357/oh-my-pi#install) is the terminal agent that can edit the project, run Cargo and inspect screenshots. The game itself reads ordinary files and JSON lines. There is no model SDK or service to configure in the game.

Install omp, open a terminal **in this checkout**, then run:

```sh
omp login openai-codex
omp models find astra
omp --model openai-codex/gpt-6.3-astra
```

Skip login if already signed in. Use a model ID available to your account; the last command is an example. A model with image input can review the PNGs. You can also start `omp` with your configured default.

### Give the agent a small, testable task

Paste this into omp. It exercises both the editor and the game without changing the original level:

```text
Read this README and examples/survey.jsonl. Copy assets/maps/pass.ron to
assets/maps/grove.ron; stop if that destination already exists. Work only on
the copy. Use the JSONL editor to find the north gate, then place two pines
on opposite sides in one batch. Probe the center of the gate and both tree
positions. If the gate is blocked, undo and try again. Save the copy and run
--check on it. Replay examples/play.jsonl on the new map and verify that
journal.delivery is Done. If a display is available, capture the gate with
collision enabled, inspect the PNG and show me the result. Don't commit.
```

For a second task, ask Astra to change **one rule**: “Give the starting wrap a larger strike bonus. Show the damage before and after equipping it, and check that changing gear replaces the bonus rather than stacking it.” Review the RON diff and try it in the inventory before keeping the change.

## Make it yours

Content lives in [assets/data](assets/data). The filename supplies the ID: `pulse.spell.ron` is referenced as `"pulse"`. Restart after edits. Use `cargo run --locked -- --check` to catch bad values and broken references.

| To change… | Start here |
|---|---|
| Starting stats, spell, tea charges and supplies | [player.ron](assets/data/player.ron) |
| Healing, wearable bonuses, quest items and icons | [items/](assets/data/items) and [ui/](assets/ui) |
| Spell damage, range, stamina cost and cooldown | [pulse.spell.ron](assets/data/spells/pulse.spell.ron) |
| Enemy detection, windup, recovery and loot | [keeper.enemy.ron](assets/data/enemies/keeper.enemy.ron) |
| Quest dialogue, required item and reward | [delivery.quest.ron](assets/data/quests/delivery.quest.ron) |
| World size, placements and stable object IDs | [pass.ron](assets/maps/pass.ron) |

**First content edit:** create `assets/data/spells/spark.spell.ron` with the following contents, then change `spell: "pulse"` to `spell: "spark"` in `player.ron`.

```ron
(name: "Spark", damage: 18.0, range: 12.0, cost: 18.0, cooldown: 0.6)
```

This gives the starting cast a different name and tuning. A new behavior, such as a projectile instead of the existing beam, needs Rust code in [game.rs](src/game.rs) and corresponding visuals in [view.rs](src/view.rs).

**To add a quest**, give a `Guide` the quest ID as its `key`. Give an `Enemy` an enemy ID whose `loot` matches the quest's `required` item. Both that item and the `reward` must exist. The editor brushes use the first registered quest or enemy alphabetically; set `key` explicitly in RON or a JSONL `place` command to choose another.

## Automation and screenshots

The same executable can read **one JSON value per line** from stdin. Use `--headless` for logic without a display, or `--live DIR` to render and capture PNGs. Add `--editor` to operate on a map instead of a running character.

```sh
cargo run --locked -- --headless < examples/play.jsonl
cargo run --locked -- --headless --editor < examples/survey.jsonl
```

- [play.jsonl](examples/play.jsonl) accepts and completes the quest. In the last game state before `"quit"`, look for `"journal":{"delivery":"Done"}` and `"sash":1` in the inventory.
- [survey.jsonl](examples/survey.jsonl) finds the gate, places a tree, tests its footprint and undoes the edit. The last probe should report `"walkable":true`. It never saves.

### Capture a map review

```sh
cargo run --locked -- --live captures --editor --hidden <<'JSON'
{"editor":{"focus":"gate"}}
{"editor":{"view":{"center":[0,-5],"zoom":15}}}
{"editor":{"collision":true}}
{"wait":40}
{"shot":"north-gate"}
"quit"
JSON
```

Open `captures/north-gate.png`. `--hidden` hides the window but **still needs a display**. Omit it to watch the editor or make local edits alongside the agent. `captures/` is ignored by Git.

<details>
<summary><strong>JSONL command reference</strong></summary>

An interactive driver should read one reply per command. Success looks like `{"ok":true,"data":...}`; failures have `"ok":false` and an `error` string. Check each reply, not just the process exit status. `"state"` inspects the current session. `"quit"` or EOF exits without saving.

**Gameplay** advances only on `step` in either pipe mode. A tick is 1/60 second. `movement` and `aim` are world-space `[x,z]` vectors; north is negative Z. Supply 1–3600 ticks. `attack`, `cast`, `sprint` and `crouch` hold; `jump`, `dodge`, `heal` and `interact` trigger once per command.

```jsonl
{"step":{"ticks":1,"input":{"interact":true}}}
{"step":{"ticks":60,"input":{"movement":[0,-1],"aim":[0,-1]}}}
"state"
```

**Live gameplay** also accepts `{"look":{"motion":[120,-30],"wheel":1}}` and `{"menu":"inventory"}`. Select a zero-based stack with `{"menu":{"select":1}}`, then send `{"menu":"use"}`. Resume with `{"menu":"resume"}` before stepping or moving the camera. `wait` counts rendered frames, not game ticks.

**Editor** coordinates are `[x,z]` in metres. `place` selects the new object. `move` and `scale` are absolute; `rotate` adds radians. A failed `batch` rolls back the entire edit. A successful map-changing batch takes one undo slot. Send `save`, `undo` and `redo` separately.

```jsonl
{"editor":{"batch":[{"place":{"id":"trial","kind":"Pine","pos":[2.5,-10]}},{"scale":1.2},{"rotate":0.3}]}}
{"editor":{"probe":[2.5,-10]}}
{"editor":"undo"}
```

Use `{"editor":"save"}` only when you mean to write the open file. Run `cargo run --locked -- --help` for the full command list.

</details>

## Where the code lives

- [Simulation](src/game.rs) owns combat, movement, inventory and quest progress. [Data loading](src/data.rs) validates the RON registries.
- [Map rules](src/map.rs) define solid footprints. [Editor operations](src/editor.rs) are shared by [desktop input](src/input.rs) and the [JSONL harness](src/harness.rs).
- [Camera](src/camera.rs), [HUD](src/hud.rs) and [menus](src/hud/panels.rs) present the game state.
- [Procedural models](src/view/models.rs) build the placeholder art. The [eight-joint animation sampler](src/view/motion.rs) blends upper-body actions over a distance-driven stride. Add a masked action there to keep the legs walking during a cast.

Before sharing a change, run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. Replay the sample quest after changing combat or the default map.

## License

[MIT](LICENSE). Use the starter for personal or commercial games. Keep the copyright and license notice with copies or substantial portions of the template.
