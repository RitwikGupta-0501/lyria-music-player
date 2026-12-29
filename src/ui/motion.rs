//! Material 3 Expressive physics-based spring motion system for `egui`.
//!
//! Replaces fixed-duration linear/cubic animations with analytical damped harmonic
//! oscillators that are:
//! - **Unconditionally stable** for any frame delta `dt` (no Euler blowups).
//! - **Velocity-preserving** on rapid target changes (smooth mid-flight interrupts).
//! - **Zero-idle**: requests repaints only while a spring is actively settling.
//!
//! Tokens follow the Material 3 Expressive motion scheme:
//! - **Spatial** springs (position, size, scale, rotation) are underdamped (`damping < 1.0`)
//!   for a lively, tactile overshoot.
//! - **Effects** springs (opacity, color, tint) are critically damped (`damping == 1.0`)
//!   so fades and colors never overshoot.

use egui::{Context, Id};

/// Physical parameters for a unit-mass damped harmonic oscillator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringSpec {
    /// Damping ratio (ζ). `1.0` = critically damped (no bounce), `< 1.0` = underdamped (bouncy).
    pub damping: f32,
    /// Spring stiffness (k). Higher values resolve faster.
    pub stiffness: f32,
}

impl SpringSpec {
    pub const fn new(damping: f32, stiffness: f32) -> Self {
        Self { damping, stiffness }
    }
}

// ── Material 3 Expressive Motion Tokens ───────────────────────────────────────

/// Small interactive components (switches, buttons, chips, pills, icon rotations).
pub const FAST_SPATIAL: SpringSpec = SpringSpec::new(0.6, 800.0);

/// Partial-screen / medium components (sidebar, right drawer, player capsule, cards, toasts).
pub const DEFAULT_SPATIAL: SpringSpec = SpringSpec::new(0.8, 380.0);

/// Large / full-screen transitions (fullscreen overlays, modals).
#[allow(dead_code)]
pub const SLOW_SPATIAL: SpringSpec = SpringSpec::new(0.8, 200.0);

/// Fast non-spatial properties (hover opacity, micro-tints, active states). Never overshoots.
pub const FAST_EFFECTS: SpringSpec = SpringSpec::new(1.0, 3800.0);

/// Standard non-spatial properties (card overlay fades, drawer/pill opacity, color lerps). Never overshoots.
pub const DEFAULT_EFFECTS: SpringSpec = SpringSpec::new(1.0, 1600.0);

/// Slow non-spatial properties (backdrop dimmers, full-screen fades). Never overshoots.
#[allow(dead_code)]
pub const SLOW_EFFECTS: SpringSpec = SpringSpec::new(1.0, 800.0);

// ── Sidebar Navigation Rail Presets ───────────────────────────────────────────

/// Leading edge spring for the Liquid Capsule sidebar pill.
pub const CAPSULE_LEAD: SpringSpec = SpringSpec::new(0.78, 760.0);
/// Trailing edge spring for the Liquid Capsule sidebar pill (lags for droplet stretch).
pub const CAPSULE_TRAIL: SpringSpec = SpringSpec::new(0.90, 280.0);
/// Ambient Spotlight beam vertical travel spring.
pub const BEAM_SPRING: SpringSpec = SpringSpec::new(0.82, 260.0);
/// Neighbor Breathe vertical parting spring.
pub const BREATHE_SPRING: SpringSpec = SpringSpec::new(0.68, 460.0);

const POS_EPSILON: f32 = 0.001;
const VEL_EPSILON: f32 = 0.01;
const MAX_DT_SECS: f32 = 0.033;

#[derive(Debug, Clone, Copy)]
struct SpringState {
    value: f32,
    velocity: f32,
    last_time: f64,
}

/// Analytical solution for a unit-mass damped harmonic oscillator moving from
/// `(value, velocity)` toward `target` over elapsed time `dt` (seconds).
///
/// Returns `(next_value, next_velocity, settled)`.
pub fn step_spring(
    value: f32,
    velocity: f32,
    target: f32,
    spec: SpringSpec,
    dt: f32,
    pos_eps: f32,
) -> (f32, f32, bool) {
    let dt = dt.clamp(0.0, MAX_DT_SECS);
    let displacement = value - target;
    let vel_eps = VEL_EPSILON * (pos_eps / POS_EPSILON).max(1.0);

    if displacement.abs() <= pos_eps && velocity.abs() <= vel_eps {
        return (target, 0.0, true);
    }

    if dt <= 0.0 {
        return (value, velocity, false);
    }

    let omega0 = spec.stiffness.max(1e-4).sqrt();
    let zeta = spec.damping.max(0.01);

    let (next_disp, next_vel) = if zeta < 1.0 {
        // Underdamped (M3 Spatial springs — overshoots naturally)
        let omega_d = omega0 * (1.0 - zeta * zeta).sqrt();
        let decay = (-zeta * omega0 * dt).exp();
        let cos_t = (omega_d * dt).cos();
        let sin_t = (omega_d * dt).sin();

        let c1 = displacement;
        let c2 = (velocity + zeta * omega0 * displacement) / omega_d;

        let d = decay * (c1 * cos_t + c2 * sin_t);
        let v = decay
            * ((c2 * omega_d - c1 * zeta * omega0) * cos_t
                - (c1 * omega_d + c2 * zeta * omega0) * sin_t);
        (d, v)
    } else if (zeta - 1.0).abs() < 1e-4 {
        // Critically damped (M3 Effects springs — fastest settle with zero bounce)
        let decay = (-omega0 * dt).exp();
        let c1 = displacement;
        let c2 = velocity + omega0 * displacement;

        let d = decay * (c1 + c2 * dt);
        let v = decay * (c2 - omega0 * (c1 + c2 * dt));
        (d, v)
    } else {
        // Overdamped
        let s = (zeta * zeta - 1.0).sqrt();
        let r1 = -omega0 * (zeta - s);
        let r2 = -omega0 * (zeta + s);
        let c2 = (velocity - r1 * displacement) / (r2 - r1);
        let c1 = displacement - c2;

        let e1 = (r1 * dt).exp();
        let e2 = (r2 * dt).exp();
        let d = c1 * e1 + c2 * e2;
        let v = c1 * r1 * e1 + c2 * r2 * e2;
        (d, v)
    };

    let next_val = target + next_disp;
    let settled = next_disp.abs() <= pos_eps && next_vel.abs() <= vel_eps;
    if settled {
        (target, 0.0, true)
    } else {
        (next_val, next_vel, false)
    }
}

/// Animates an arbitrary `f32` toward `target` using an M3 spring.
///
/// Use this for positions, widths, angles, or scales (e.g. `0.0..=400.0`).
/// Scales the settling epsilon proportionally for larger magnitudes so pixel
/// springs settle cleanly without invisible sub-pixel repaint tails.
pub fn spring_f32(ctx: &Context, id: Id, target: f32, spec: SpringSpec) -> f32 {
    let now = ctx.input(|i| i.time);
    let pos_eps = if target.abs() > 10.0 { 0.05 } else { POS_EPSILON };

    let prev: Option<SpringState> = ctx.data(|d| d.get_temp(id));
    let state = match prev {
        Some(s) => s,
        None => {
            let init = SpringState {
                value: target,
                velocity: 0.0,
                last_time: now,
            };
            ctx.data_mut(|d| d.insert_temp(id, init));
            return target;
        }
    };

    let dt = (now - state.last_time).max(0.0) as f32;
    // If a widget hasn't been rendered for a while (>250ms), clamp dt to avoid a stale jump
    // while still preserving momentum on normal frames.
    let (next_val, next_vel, settled) = step_spring(state.value, state.velocity, target, spec, dt, pos_eps);

    let next_state = SpringState {
        value: next_val,
        velocity: next_vel,
        last_time: now,
    };
    ctx.data_mut(|d| d.insert_temp(id, next_state));

    if !settled {
        ctx.request_repaint();
    }

    next_val
}

/// Animates a boolean state between `0.0` (`false`) and `1.0` (`true`) using an M3 spring.
///
/// Note: Underdamped spatial springs can briefly exceed `1.0` or dip below `0.0`.
/// For opacity or color interpolation, use `DEFAULT_EFFECTS`/`FAST_EFFECTS` (critically damped)
/// or clamp the result with `.clamp(0.0, 1.0)`.
pub fn spring_bool(ctx: &Context, id: Id, target: bool, spec: SpringSpec) -> f32 {
    spring_f32(ctx, id, if target { 1.0 } else { 0.0 }, spec)
}

/// Immediately sets a spring's value and velocity (useful for tactile click kicks).
pub fn kick_spring(ctx: &Context, id: Id, value: f32, velocity: f32) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        d.insert_temp(
            id,
            SpringState {
                value,
                velocity,
                last_time: now,
            },
        );
    });
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spatial_spring_overshoots_and_settles() {
        let mut x = 0.0_f32;
        let mut v = 0.0_f32;
        let mut max_x = 0.0_f32;
        let mut settled = false;

        for _ in 0..120 {
            let (nx, nv, s) = step_spring(x, v, 1.0, FAST_SPATIAL, 1.0 / 60.0, POS_EPSILON);
            x = nx;
            v = nv;
            max_x = max_x.max(x);
            if s {
                settled = true;
                break;
            }
        }

        assert!(max_x > 1.03, "expected M3 expressive fast spatial spring to overshoot, got {max_x}");
        assert!(settled, "expected spring to settle within 2s");
        assert!((x - 1.0).abs() < 1e-4);
        assert_eq!(v, 0.0);
    }

    #[test]
    fn test_effects_spring_never_overshoots() {
        let mut x = 0.0_f32;
        let mut v = 0.0_f32;
        let mut max_x = 0.0_f32;

        for _ in 0..120 {
            let (nx, nv, s) = step_spring(x, v, 1.0, DEFAULT_EFFECTS, 1.0 / 60.0, POS_EPSILON);
            x = nx;
            v = nv;
            max_x = max_x.max(x);
            if s {
                break;
            }
        }

        assert!(max_x <= 1.0001, "critically damped effects spring must not overshoot, got {max_x}");
        assert!((x - 1.0).abs() < 1e-4);
    }

    #[test]
    fn test_spring_stable_under_large_dt() {
        let (x, v, _s) = step_spring(0.0, 12.0, 1.0, FAST_SPATIAL, 5.0, POS_EPSILON);
        assert!(x.is_finite());
        assert!(v.is_finite());
    }

    #[test]
    fn test_spring_f32_egui_integration_and_interrupt() {
        let ctx = egui::Context::default();
        let id = Id::unique("test_spring_ctrl");

        // Initial frame initializes directly at target
        let mut val = 0.0;
        let raw0 = egui::RawInput {
            time: Some(0.0),
            ..Default::default()
        };
        let mut output = ctx.run_ui(raw0, |ui| {
            val = spring_f32(ui.ctx(), id, 0.0, FAST_SPATIAL);
        });
        output.textures_delta.clear();
        assert_eq!(val, 0.0);

        // Next frame changes target to 1.0
        let raw1 = egui::RawInput {
            time: Some(0.016),
            ..Default::default()
        };
        let mut output = ctx.run_ui(raw1, |ui| {
            val = spring_f32(ui.ctx(), id, 1.0, FAST_SPATIAL);
        });
        output.textures_delta.clear();
        assert!(val > 0.0, "expected spring to advance toward 1.0, got {val}");
    }
}
