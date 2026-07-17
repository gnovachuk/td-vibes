# Tower Defense — Design Guide

Minimalist tower defense built with Bevy 0.19. This file defines the visual identity; keep all new features consistent with it.

## Design feel

Calm, flat, and muted-pastel — desaturated and easy on the eyes, not playful or saturated. Think quiet board game, not arcade.

- Flat colors only. No gradients, textures, shadows, or glows.
- No outlines, except the pale sage hint on empty build spots.
- Generous whitespace; the grid should feel airy, never busy.
- One accent color per element role — never mix roles.
- Simple geometric shapes (squares, circles) rendered as sprites.

## Color palette

| Role | Color | Hex |
| --- | --- | --- |
| Background | Warm off-white | `#F2F0E9` |
| Grid lines | Barely-there warm gray | `#E3E0D6` |
| Path | Soft taupe | `#D8CEBF` |
| Build spot (outline) | Pale sage | `#B8C4B2` |
| Tower | Muted slate teal | `#6E9E93` |
| Projectile | Deep warm charcoal | `#3F3D38` |
| Enemy | Dusty coral | `#C97B63` |
| UI text | Charcoal | `#3F3D38` |
| Money accent | Muted gold | `#B39A66` |
| UI panel | Slightly darker off-white | `#ECE8DE` |
| Button hover | Darkened slate teal | `#5E8A80` |
| Nexus | Muted dusty blue | `#8B95A5` |
| Tree (decoration) | Muted sage green | `#A7B9A0` |
| Grass (decoration) | Pale moss | `#D5DCC6` |
| Rock (decoration) | Soft warm stone | `#CFC9BC` |

All palette colors live in `src/palette.rs` as `Color` constants — always reference those constants, never hardcode hex values elsewhere.

## Code conventions

- One module per gameplay concern (`grid`, `level`, `economy`, `tower`, `enemy`, `projectile`), each exposing a Bevy plugin.
- Grid-based world: convert between grid cells (`IVec2`) and world positions via helpers in `src/grid.rs`.
- We build incrementally: prefer the simplest implementation that works over speculative generality.
