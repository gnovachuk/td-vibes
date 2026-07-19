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
| Build spot (outline) | `#B8C4B2` | `#687A61` |
| Tower | `#6E9E93` | `#79A99D` |
| Tower light / dark tones | `#84AFA5` / `#587F76` | `#8FBBAF` / `#55847A` |
| Projectile | `#3F3D38` | `#D8D5CC` |
| Enemy | `#C97B63` | `#D08468` |
| Enemy light / dark tones | `#D9967E` / `#A96350` | `#E09F85` / `#9E5D4A` |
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

Both palettes live in `src/palette.rs`. Always read colors through the
theme-aware accessor functions (`palette::tower()`, `palette::background()`,
…), never hardcode hex values or reference `LIGHT`/`DARK` directly — spawned
entities pick up the active theme automatically, and `src/theme.rs` remaps
everything already on screen when the theme flips. Projectile and UI text
intentionally share one value per palette (the remap matches by value).

## Code conventions

- One module per gameplay concern (`grid`, `level`, `economy`, `tower`, `enemy`, `projectile`), each exposing a Bevy plugin.
- Grid-based world: convert between grid cells (`IVec2`) and world positions via helpers in `src/grid.rs`.
- We build incrementally: prefer the simplest implementation that works over speculative generality.

## Meta progression

Skill points earned by clearing levels are spent on permanent perks in the
skill screen (`src/skill_screen.rs`), the hub between runs: victories land
there, Play/Space continues to the level select. Perk data and fold-style
stat queries live in `src/skills.rs`; everything persists in `save.ron`
via `src/save.rs` (delete the file to reset a save). Meta perks adjust the
*base* stats a tower is built with; in-match upgrade paths stack on top.
