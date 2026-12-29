# Collapsed Sidebar Motion — Saved Favorites

Reference snapshot of the three approved collapsed sidebar (`80px` rail) motion designs, powered by the analytical damped harmonic oscillator in [`src/ui/motion.rs`](../src/ui/motion.rs).

Target layout constants used in the demos:
- `ITEM_H = 42.0..=44.0` px (real app uses `48.0` px)
- `GAP = 6.0` px (`STRIDE = ITEM_H + GAP`)
- `TOP_PAD = 12.0` px
- Icon kick on activation: `scale.v = 0.80`, `scale.vel = 4.2`, settled with `FAST_SPATIAL`

---

## A. Liquid Bar (`LIQUID_LEAD` + `LIQUID_TRAIL` edge bar)

- **Visual:** A crisp `3.5px` wide vertical rounded-full pill on the left edge (`left: 5px..6px`), paired with a soft in-place background tint (`primary` at `12%` opacity) behind the active icon.
- **Physics:**
  - `LIQUID_LEAD`: `SpringSpec { damping: 0.72, stiffness: 920.0 }`
  - `LIQUID_TRAIL`: `SpringSpec { damping: 0.88, stiffness: 300.0 }`
  - Moving **down**: top edge uses `LIQUID_TRAIL`, bottom edge uses `LIQUID_LEAD`.
  - Moving **up**: top edge uses `LIQUID_LEAD`, bottom edge uses `LIQUID_TRAIL`.
  - Rest height: `22..24px` centered on the active row.
  - Spot background opacity: `FAST_EFFECTS` (`damping: 1.0, stiffness: 3800.0`).
- **Rendering:**
  - `top = min(edge_top, edge_bottom)`
  - `height = max(16.0, abs(edge_bottom - edge_top))`

---

## B. Liquid Capsule (Full-pill stretch + volume squish)

- **Visual:** A borderless rounded pill (`48..50px` wide, `primary` at `20%` opacity, `CornerRadius` ~16px) spanning behind the active icon that stretches vertically like a liquid droplet as it shoots between tabs.
- **Physics:**
  - `CAPSULE_LEAD`: `SpringSpec { damping: 0.78, stiffness: 760.0 }`
  - `CAPSULE_TRAIL`: `SpringSpec { damping: 0.90, stiffness: 280.0 }`
  - Moving **down**: top edge uses `CAPSULE_TRAIL`, bottom edge uses `CAPSULE_LEAD`.
  - Moving **up**: top edge uses `CAPSULE_LEAD`, bottom edge uses `CAPSULE_TRAIL`.
- **Volume-preserving horizontal squish:**
  - `h = max(ITEM_H * 0.85, abs(cap_bottom - cap_top))`
  - `stretch_ratio = min(2.2, h / ITEM_H)`
  - `scale_x = 1.0 / sqrt(max(1.0, stretch_ratio * 0.92))`
- **Icon:** Same spring kick (`0.80` → `1.0`, `vel = 4.2`, `FAST_SPATIAL`).

---

## C. Dock Lift (Icon hop + micro-underline)

- **Visual:** No traveling container. The active icon physically hops upward and settles slightly enlarged (`scale = 1.08`), while a minimal `16×2.5px` rounded-full amber underline expands from the center directly beneath it.
- **Physics:**
  - Icon lift (`translate_y`): target `-2.8px` (active) / `0.0px` (inactive), kick `v = 1.5, vel = -42.0`, spring `FAST_SPATIAL` (`damping: 0.6, stiffness: 800.0`).
  - Icon scale: target `1.08` (active) / `1.0` (inactive), kick `v = 0.88, vel = 3.5`, spring `FAST_SPATIAL`.
  - Underline width: target `16.0px` (active, `FAST_SPATIAL`) / `0.0px` (inactive, `FAST_EFFECTS`).
  - Underline opacity: `clamp(width / 10.0, 0.0, 1.0)`.

---

## D. Spotlight (Ambient Wash Beam)

- **Visual:** Zero borders, pills, or bars. A tall (`~120px`) soft radial gradient wash spans the full rail width and glides smoothly behind the active icon like a stage spotlight moving down a dark wall, gently kissing neighboring icons as it passes.
- **Physics:**
  - `BEAM_SPRING`: `SpringSpec { damping: 0.82, stiffness: 260.0 }` (smooth, calm travel with a subtle settle)
  - `beam_y`: targets the vertical center of the active row (`TOP_PAD + active_idx * STRIDE + ITEM_H / 2.0`).
  - Icon scale kick: `v = 0.92`, `vel = 2.5`, target `1.04` (active) / `1.0` (inactive) via `FAST_SPATIAL`.
- **Rendering:**
  - Radial ellipse (`100% × 50%`) centered at `(rail_center_x, beam_y)` fading from `primary` at `26%` opacity to transparent at `72%` radius.
  - Note for `egui`: approximate cleanly with 2–3 concentric soft-alpha rounded rects or a small vertex-colored radial fan mesh so it stays GPU-cheap and theme-aware (`PaperLight` + dark themes).

---

## E. Detent Well (Recessed Aluminum Slot)

- **Visual:** Inverse of a raised keycap. The active icon depresses slightly (`+0.8px` Y, `0.94×` scale) into a darker matte recessed slot with a subtle top inner shadow and a faint warm bottom rim highlight (`primary` at `22%` opacity).
- **Physics:**
  - `WELL_SPRING`: `SpringSpec { damping: 0.80, stiffness: 520.0 }` (controls well opacity `0.0 → 1.0`)
  - Icon scale: target `0.94` (active) / `1.0` (inactive), kick `v = 0.90, vel = 1.6` via `FAST_SPATIAL`.
  - Icon press offset: `translate_y = clamp(well_t, 0.0, 1.0) * 0.8`.
- **Rendering:**
  - Inner rect inset by `3px`, filled darker than sidebar base (`mix(black 24%, sidebar)`), top edge dark shadow stroke + bottom hairline `primary` rim.

---

## F. Breathe (Neighbor Repel / Space Claim)

- **Visual:** Pure spatial choreography with zero extra chrome. The active icon scales up proudly (`1.18×`) while adjacent icons gently part upward/downward away from it (`±3.5px` for immediate neighbors, `±1.5px` for farther slots), creating calm breathing room around the active page.
- **Physics:**
  - `BREATHE_SPRING`: `SpringSpec { damping: 0.68, stiffness: 460.0 }` (controls each item's `translate_y`)
  - Offset target per item `i`:
    - `diff == 0`: `0.0` px
    - `|diff| == 1`: `sign(diff) * 3.5` px
    - `|diff| >= 2`: `sign(diff) * 1.5` px
  - Icon scale: target `1.18` (active) / `0.92` (inactive), kick `v = 0.90, vel = 4.2` via `FAST_SPATIAL`.

---

## Current Live Solver Reference (`src/ui/motion.rs`)

- `FAST_SPATIAL = SpringSpec::new(0.6, 800.0)`
- `DEFAULT_SPATIAL = SpringSpec::new(0.8, 380.0)`
- `FAST_EFFECTS = SpringSpec::new(1.0, 3800.0)`
- Analytical `step_spring(value, velocity, target, spec, dt, pos_eps)` handles underdamped, critically damped, and overdamped cases unconditionally stably for any frame delta.
