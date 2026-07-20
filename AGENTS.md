# Tower Defense — Design Guide

Minimalist tower defense built with Bevy 0.19. This file defines the visual identity; keep all new features consistent with it.

## Design feel

Calm, flat, and muted-pastel — desaturated and easy on the eyes, not playful or saturated. Think quiet board game, not arcade.

- Flat colors only. No gradients, textures, shadows, or glows.
- No outlines, except the pale sage hint on empty build spots.
- Generous whitespace; the grid should feel airy, never busy.
- One accent color per element role — never mix roles. Each role may use a
  flat light/dark tone of its accent for two-tone detailing (see below).
- Simple geometric shapes (squares, circles) rendered as sprites; units are
  composed of a few flat layers (body + bottom shade strip + role silhouette),
  never more than ~5 shapes.

## Color palette

The game ships two palettes — light (default) and a hand-tuned dark twin —
switchable at runtime from the pause menu. Same hue families in both; the
dark theme sits on a deep warm charcoal board with slightly lifted accents.

| Role | Light | Dark |
| --- | --- | --- |
| Background | `#F2F0E9` | `#262521` |
| Grid lines | `#E3E0D6` | `#32302B` |
| Path | `#D8CEBF` | `#4A443B` |
| Path edge (road rim) | `#C6B9A5` | `#3C372F` |
| Build spot (outline) | `#B8C4B2` | `#687A61` |
| Tower | `#6E9E93` | `#79A99D` |
| Tower light / dark tones | `#84AFA5` / `#587F76` | `#8FBBAF` / `#55847A` |
| Tesla tower (violet body) | `#8B7BA5` | `#9587B3` |
| Tesla light / dark tones | `#A192B9` / `#6F6188` | `#ACA0C6` / `#746794` |
| Frost Spire (steel-blue ice tower) | `#6D93B8` | `#7BA6C9` |
| Frost Spire light / dark tones | `#8FAECB` / `#54779A` | `#97BCD9` / `#5F87A8` |
| Projectile | `#3F3D38` | `#D8D5CC` |
| Enemy | `#C97B63` | `#D08468` |
| Enemy light / dark tones | `#D9967E` / `#A96350` | `#E09F85` / `#9E5D4A` |
| Frost enemy (Shardling/Shard) | `#7CA6BF` | `#86B2CD` |
| Frost light / dark tones | `#9EC2D6` / `#5C7F98` | `#A3C9DE` / `#64879F` |
| Drone enemy (Mote/Phase) | `#B26F9F` | `#C17FAE` |
| Drone light / dark tones | `#C791B8` / `#8A5279` | `#D69EC7` / `#96587F` |
| UI text | `#3F3D38` | `#D8D5CC` |
| Money accent | `#B39A66` | `#C9AF77` |
| UI panel | `#ECE8DE` | `#2E2C27` |
| Button hover | `#5E8A80` | `#8AB5A9` |
| Nexus | `#8B95A5` | `#96A0B0` |
| Nexus light / dark tones | `#A3ACBB` / `#737D8F` | `#ABB4C2` / `#7B8496` |
| Water (scenery) | `#B7CBD1` | `#4A5D66` |
| Water light / dark tones | `#CEDDE1` / `#A0B6BE` | `#64787F` / `#3A4A52` |
| Bush (decoration) | `#A7B9A0` | `#55654F` |
| Grass (decoration) | `#D5DCC6` | `#3E4636` |
| Rock (decoration) | `#CFC9BC` | `#4F4B42` |
| Bolt (Tesla lightning) | `#7C5FA0` | `#B9A3E0` |
| Snow (winter scenery) | `#FBFAF6` | `#A9B0B8` |
| Pine (winter scenery) | `#7D9181` | `#4A5B50` |
| Trunk (tree bark) | `#8A7460` | `#5C5044` |
| Ice (frozen lake) | `#DCE7EA` | `#566B74` |
| Ice light / dark tones | `#EFF5F6` / `#BFD2D8` | `#70858E` / `#42525A` |
| Neon cyan (Neon District accent) | `#7AB8B3` | `#6FC7C0` |
| Neon magenta (Neon District accent) | `#C08FAE` | `#C77FB0` |

There is also a third, level-owned palette: `NEON`, the Neon District's
blue-black night city. Loading a `Flora::Neon` level forces it regardless of
the player's theme (`palette::set_neon`, flipped by `gameplay::run`); leaving
the level restores the chosen theme. Its accents (`#63E0D8` cyan, `#D678B4`
magenta, coolant canal water `#174B52`/`#5FD9D2`) are still desaturated
glass tones — the "neon" reads from the stretched value range against the
near-black board, never from full saturation.

All palettes live in `src/core/palette.rs`. Always read colors through the
theme-aware accessor functions (`palette::tower()`, `palette::background()`,
…), never hardcode hex values or reference `LIGHT`/`DARK` directly — spawned
entities pick up the active theme automatically, and `src/core/theme.rs`
remaps everything already on screen when the theme flips. Projectile and UI
text intentionally share one value per palette (the remap matches by value).

## Code layout

Four top-level layers, each a folder with a same-named module root file
(`src/core.rs` + `src/core/`, never `mod.rs`):

- `core/` — engine-side infrastructure with no game rules: palette, theme,
  grid math, textures, audio bus, camera shake, cursor tracking, `GameState`.
- `gameplay/` — the simulation, one module per concern (`tower`, `enemy`,
  `waves`, `level`, …), each exposing a Bevy plugin. No UI: gameplay renders
  world sprites (health bars, range overlay) but never `Node` trees.
- `meta/` — progression that outlives a run: skills, level progress, save.
- `ui/` — everything the player clicks: `screens/` (full-screen overlays),
  `hud/` (in-run chrome), `radial_menu`, `upgrade_panel`, shared `widgets`
  and `icons`.

Conventions that keep the layers honest:

- Dependencies point one way: `ui` may read anything; `gameplay` and `meta`
  never import from `ui`. Where UI must affect the simulation it writes a
  command message (`StartLevel`, `RestartRun`, `ExitRun` in
  `src/gameplay/run.rs`) or a plain resource (`PointerOverUi`,
  `HoverPreview`) that gameplay owns and reads.
- Big features split into focused submodules: pure data in `catalog.rs`
  (tower/enemy specs, levels, skill constellations), behavior in
  `systems.rs`/`combat.rs`/`upgrades.rs`, sprite construction in `art.rs`.
  Start a new feature as one file; split only when it grows past ~200 lines.
- Grid-based world: convert between grid cells (`IVec2`) and world positions
  via helpers in `src/core/grid.rs`. Board dimensions are per level
  (`LevelDef::grid`) and live in atomics inside `grid.rs`; the camera
  (`src/core/camera.rs`) auto-fits the current board and supports wheel zoom
  with WASD panning.
- Plugins are registered as a flat, grouped list in `main.rs` — no umbrella
  plugins.
- We build incrementally: prefer the simplest implementation that works over
  speculative generality.

## Meta progression

Skill points earned by clearing levels are spent on permanent perks in the
skill screen (`src/ui/screens/skill_screen.rs`), the hub between runs:
victories land there, Play/Space continues to the level select. Perk data
lives in `src/meta/skills/catalog.rs` with fold-style stat queries in
`src/meta/skills.rs`; everything persists per save slot in `save_1.ron` …
`save_3.ron` via `src/meta/save.rs` (delete a file to reset that slot).
Pressing Play opens the slot picker (`ui::screens::save_select`); nothing is
written to disk until a slot is chosen. Meta perks adjust the *base* stats a
tower is built with; in-match upgrade paths stack on top.
