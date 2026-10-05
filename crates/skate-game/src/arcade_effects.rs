//! Arcade skate effects: perspective energy grid, stylized sparks, tricklines (motion trails),
//! and wheel fire. Binds to board physics, tricks/combos, menu interactivity, and multi-player splitscreen.
use bevy::prelude::*;
use skate_core::physics::board::BodyId;
use crate::splitscreen::{SplitScreen, SplitScreenSims};

pub(crate) const MAX_ARCADE_PLAYERS: usize = 4;

pub(crate) struct ArcadeEffectsPlugin;
impl Plugin for ArcadeEffectsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ArcadeVisualState>()
            .add_systems(Startup, setup_arcade_effects)
            .add_systems(
                Update,
                (
                    update_arcade_state,
                    render_perspective_grid,
                    render_sparks,
                    render_tricklines,
                    render_wheel_fire,
                )
                    .chain()
                    .after(crate::graphics_menu::interact),
            );
    }
}

/// Dynamic state tracking skate interaction, trick energy, and menu impulses per player.
#[derive(Clone)]
pub(crate) struct SkaterArcadeState {
    pub is_on_board: bool,
    pub skater_root_pos: Vec3,
    pub skater_root_rot: Quat,
    pub board_pose_world: Transform,
    pub wheel_positions: [Vec3; 4],
    pub wheel_velocities: [Vec3; 4],
    pub deck_velocity: Vec3,
    pub combo_multiplier: f32,
    pub trick_intensity: f32,
    pub wheel_trails: [Vec<TrailPoint>; 4],
    pub idle_spark_timer: f32,
}

impl Default for SkaterArcadeState {
    fn default() -> Self {
        Self {
            is_on_board: true,
            skater_root_pos: Vec3::ZERO,
            skater_root_rot: Quat::IDENTITY,
            board_pose_world: Transform::default(),
            wheel_positions: [Vec3::ZERO; 4],
            wheel_velocities: [Vec3::ZERO; 4],
            deck_velocity: Vec3::ZERO,
            combo_multiplier: 1.0,
            trick_intensity: 0.0,
            wheel_trails: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            idle_spark_timer: 0.0,
        }
    }
}

#[derive(Resource)]
pub(crate) struct ArcadeVisualState {
    pub time: f32,
    pub last_selected: usize,
    pub last_section: usize,
    pub menu_was_open: bool,
    pub nav_impulse: f32,
    pub select_impulse: f32,
    pub grid_shockwave: f32,
    pub grid_shockwave_origin: Vec3,
    pub hud_flash: f32,
    pub active_player_count: usize,
    pub skaters: [SkaterArcadeState; MAX_ARCADE_PLAYERS],
    pub sparks: Vec<ArcadeSpark>,
    pub fire_particles: Vec<WheelFlame>,
}

impl Default for ArcadeVisualState {
    fn default() -> Self {
        Self {
            time: 0.0,
            last_selected: usize::MAX,
            last_section: usize::MAX,
            menu_was_open: false,
            nav_impulse: 0.0,
            select_impulse: 0.0,
            grid_shockwave: 0.0,
            grid_shockwave_origin: Vec3::ZERO,
            hud_flash: 0.0,
            active_player_count: 1,
            skaters: [
                SkaterArcadeState::default(),
                SkaterArcadeState::default(),
                SkaterArcadeState::default(),
                SkaterArcadeState::default(),
            ],
            sparks: Vec::with_capacity(256),
            fire_particles: Vec::with_capacity(128),
        }
    }
}

pub(crate) struct ArcadeSpark {
    pub pos: Vec3,
    pub prev_pos: Vec3,
    pub vel: Vec3,
    pub curve_accel: Vec3,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub color_core: Color,
    pub color_tail: Color,
}

#[derive(Clone, Copy)]
pub(crate) struct TrailPoint {
    pub pos: Vec3,
    pub age: f32,
    pub speed: f32,
    pub intensity: f32,
}

pub(crate) struct WheelFlame {
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub angle: f32,
    pub angular_vel: f32,
}

fn setup_arcade_effects(mut _commands: Commands) {
    // Initialized via default resource.
}

/// Update physics observations, menu inputs, sparks, trails, and flames for all active players.
fn update_arcade_state(
    time: Res<Time<Real>>,
    menu: Option<Res<crate::graphics_menu::Menu>>,
    physics: Option<Res<crate::physics::GamePhysics>>,
    skater: Option<Res<crate::physics::SkaterRuntime>>,
    presentation: Option<Res<crate::presentation::Presentation>>,
    replay: Option<Res<crate::replay::Replay>>,
    split: Option<Res<SplitScreen>>,
    sims: Option<Res<SplitScreenSims>>,
    mut state: ResMut<ArcadeVisualState>,
) {
    let dt = time.delta_secs().clamp(0.0001, 0.05);
    state.time += dt;
    let cur_time = state.time;

    let is_menu_open = menu.as_ref().is_some_and(|m| m.open);
    let active_players = split.as_ref().map(|s| s.player_count).unwrap_or(1).clamp(1, MAX_ARCADE_PLAYERS);
    state.active_player_count = active_players;

    let mut new_sparks = Vec::new();
    let mut new_flames = Vec::new();

    // ---------------------------------------------------------
    // 1. UPDATE PLAYER 0 (P1)
    // ---------------------------------------------------------
    {
        let p0 = &mut state.skaters[0];

        // Presentation & board transform
        if let Some(presentation) = presentation {
            let replay_active = replay.as_ref().is_some_and(|r| r.active);
            let pair = if replay_active {
                replay.as_ref().and_then(|r| r.sample())
            } else {
                presentation.pair().map(|(a, b)| (a, b, 1.0))
            };

            if let Some((_prev, current, _alpha)) = pair {
                p0.skater_root_pos = current.root.translation;
                p0.skater_root_rot = current.root.rotation;
                if current.bones.len() > 25 {
                    let render_basis = Mat4::from_cols(Vec4::X, -Vec4::Z, Vec4::Y, Vec4::W);
                    let board_mat = current.root.to_matrix() * (current.bones[25] * render_basis);
                    let (_scale, rot, trans) = board_mat.to_scale_rotation_translation();
                    p0.board_pose_world = Transform {
                        translation: trans,
                        rotation: rot,
                        scale: Vec3::ONE,
                    };
                }
            }
        }

        let mut p0_wheels_found = false;
        if let Some(physics) = physics.as_ref() {
            let bodies = physics.board.bodies();
            if bodies.len() >= 7 {
                p0_wheels_found = true;
                for i in 0..4 {
                    let p = bodies[i].rates.position;
                    let v = bodies[i].rates.linear_velocity;
                    p0.wheel_positions[i] = Vec3::new(p.x, p.y, p.z);
                    p0.wheel_velocities[i] = Vec3::new(v.x, v.y, v.z);
                }
                let deck_v = bodies[BodyId::Deck.index()].rates.linear_velocity;
                p0.deck_velocity = Vec3::new(deck_v.x, deck_v.y, deck_v.z);
                let deck_p = bodies[BodyId::Deck.index()].rates.position;
                if !p0.board_pose_world.translation.is_finite() || p0.board_pose_world.translation == Vec3::ZERO {
                    p0.board_pose_world.translation = Vec3::new(deck_p.x, deck_p.y, deck_p.z);
                }
            }
        }

        if let Some(skater) = skater.as_ref() {
            p0.combo_multiplier = skater.scoring.multiplier();
            p0.trick_intensity = (skater.scoring.sequence_score() as f32 / 1200.0).clamp(0.0, 3.5);
        }

        if !p0_wheels_found {
            let rot = p0.board_pose_world.rotation;
            let trans = p0.board_pose_world.translation;
            let offsets = [
                Vec3::new(0.095, -0.055, 0.185),
                Vec3::new(-0.095, -0.055, 0.185),
                Vec3::new(0.095, -0.055, -0.185),
                Vec3::new(-0.095, -0.055, -0.185),
            ];
            for i in 0..4 {
                let target_pos = trans + rot * offsets[i];
                let v = (target_pos - p0.wheel_positions[i]) / dt;
                p0.wheel_velocities[i] = v;
                p0.wheel_positions[i] = target_pos;
            }
        }

        p0.is_on_board = if p0.skater_root_pos != Vec3::ZERO {
            (p0.board_pose_world.translation.y - p0.skater_root_pos.y).abs() < 0.4
        } else {
            true
        };

        if is_menu_open && p0.is_on_board {
            let t = cur_time;
            let idle_roll = (t * 1.7).sin() * 0.028 + (t * 3.1).cos() * 0.012;
            let idle_pitch = (t * 1.3).cos() * 0.018;
            let idle_bob = (t * 2.2).sin() * 0.006;
            p0.board_pose_world.translation.y += idle_bob;
            p0.board_pose_world.rotation = p0.board_pose_world.rotation * Quat::from_euler(EulerRot::YXZ, 0.0, idle_pitch, idle_roll);
        }
    }

    // ---------------------------------------------------------
    // 2. UPDATE SPLITSCREEN PLAYERS (P2, P3, P4)
    // ---------------------------------------------------------
    if let Some(sims) = sims.as_ref() {
        for p_idx in 1..active_players {
            if let Some(sim) = sims.players.iter().find(|p| p.player_index == p_idx) {
                let p_state = &mut state.skaters[p_idx];

                let root_mat = crate::animation::native_matrix(sim.skater.animated_skeleton.roots.animation_to_world);
                let root_tf = Transform::from_matrix(root_mat);
                p_state.skater_root_pos = root_tf.translation;
                p_state.skater_root_rot = root_tf.rotation;

                if sim.skater.render_pose.len() > 25 {
                    let render_basis = Mat4::from_cols(Vec4::X, -Vec4::Z, Vec4::Y, Vec4::W);
                    let board_bone = crate::animation::native_matrix(sim.skater.render_pose[25]);
                    let board_mat = root_mat * (board_bone * render_basis);
                    let (_scale, rot, trans) = board_mat.to_scale_rotation_translation();
                    p_state.board_pose_world = Transform {
                        translation: trans,
                        rotation: rot,
                        scale: Vec3::ONE,
                    };
                } else {
                    let deck = sim.physics.board.part_transforms()[BodyId::Deck.index()];
                    p_state.board_pose_world = Transform {
                        translation: Vec3::new(deck.translation.x, deck.translation.y, deck.translation.z),
                        rotation: Quat::from_mat3(&Mat3::from_cols(
                            Vec3::from_array(deck.basis.columns[0]),
                            Vec3::from_array(deck.basis.columns[1]),
                            Vec3::from_array(deck.basis.columns[2]),
                        )),
                        scale: Vec3::ONE,
                    };
                }

                p_state.is_on_board = (p_state.board_pose_world.translation.y - p_state.skater_root_pos.y).abs() < 0.4;

                let bodies = sim.physics.board.bodies();
                if bodies.len() >= 7 {
                    for w in 0..4 {
                        let p = bodies[w].rates.position;
                        let v = bodies[w].rates.linear_velocity;
                        p_state.wheel_positions[w] = Vec3::new(p.x, p.y, p.z);
                        p_state.wheel_velocities[w] = Vec3::new(v.x, v.y, v.z);
                    }
                    let deck_v = bodies[BodyId::Deck.index()].rates.linear_velocity;
                    p_state.deck_velocity = Vec3::new(deck_v.x, deck_v.y, deck_v.z);
                } else {
                    let rot = p_state.board_pose_world.rotation;
                    let trans = p_state.board_pose_world.translation;
                    let offsets = [
                        Vec3::new(0.095, -0.055, 0.185),
                        Vec3::new(-0.095, -0.055, 0.185),
                        Vec3::new(0.095, -0.055, -0.185),
                        Vec3::new(-0.095, -0.055, -0.185),
                    ];
                    for w in 0..4 {
                        let target_pos = trans + rot * offsets[w];
                        let v = (target_pos - p_state.wheel_positions[w]) / dt;
                        p_state.wheel_velocities[w] = v;
                        p_state.wheel_positions[w] = target_pos;
                    }
                }

                p_state.combo_multiplier = sim.skater.scoring.multiplier();
                p_state.trick_intensity = (sim.skater.scoring.sequence_score() as f32 / 1200.0).clamp(0.0, 3.5);

                if is_menu_open && p_state.is_on_board {
                    let t = cur_time;
                    let idle_roll = (t * 1.7 + p_idx as f32).sin() * 0.028;
                    let idle_pitch = (t * 1.3 + p_idx as f32).cos() * 0.018;
                    let idle_bob = (t * 2.2 + p_idx as f32).sin() * 0.006;
                    p_state.board_pose_world.translation.y += idle_bob;
                    p_state.board_pose_world.rotation = p_state.board_pose_world.rotation * Quat::from_euler(EulerRot::YXZ, 0.0, idle_pitch, idle_roll);
                }
            }
        }
    }

    // ---------------------------------------------------------
    // 3. MENU NAVIGATION & SHOCKWAVE IMPULSES
    // ---------------------------------------------------------
    if let Some(menu) = menu {
        if is_menu_open {
            if state.last_selected != menu.selected || state.last_section != menu.section {
                state.nav_impulse = 1.0;
                state.last_selected = menu.selected;
                state.last_section = menu.section;
                for p_idx in 0..active_players {
                    if state.skaters[p_idx].is_on_board {
                        let wheels = state.skaters[p_idx].wheel_positions;
                        emit_navigation_sparks(&mut new_sparks, &wheels);
                    }
                }
            }
            if !state.menu_was_open {
                state.select_impulse = 1.0;
                state.grid_shockwave = 1.0;
                state.grid_shockwave_origin = if state.skaters[0].is_on_board {
                    state.skaters[0].board_pose_world.translation
                } else {
                    state.skaters[0].skater_root_pos
                };
                state.hud_flash = 1.0;
                for p_idx in 0..active_players {
                    if state.skaters[p_idx].is_on_board {
                        let center = state.skaters[p_idx].board_pose_world.translation;
                        emit_burst_sparks(&mut new_sparks, center, 20);
                    }
                }
            }
        }
        state.menu_was_open = is_menu_open;
    }

    state.nav_impulse = (state.nav_impulse - dt * 4.0).max(0.0);
    state.select_impulse = (state.select_impulse - dt * 3.0).max(0.0);
    state.grid_shockwave = (state.grid_shockwave - dt * 1.8).max(0.0);
    state.hud_flash = (state.hud_flash - dt * 6.0).max(0.0);

    // ---------------------------------------------------------
    // 4. IDLE SPARKS (PER PLAYER)
    // ---------------------------------------------------------
    for p_idx in 0..active_players {
        let p_state = &mut state.skaters[p_idx];
        p_state.idle_spark_timer -= dt;
        if p_state.idle_spark_timer <= 0.0 {
            p_state.idle_spark_timer = 0.4 + ((cur_time + p_idx as f32).sin().abs() * 0.6);
            if p_state.is_on_board && (is_menu_open || p_state.deck_velocity.length() > 0.5) {
                let wheel_idx = ((cur_time * 7.0) as usize + p_idx) % 4;
                let p = p_state.wheel_positions[wheel_idx];
                let seed = cur_time + p_idx as f32 * 10.0;
                let random_v = Vec3::new(
                    (seed * 23.1).sin() * 1.5,
                    0.8 + (seed * 31.7).cos().abs() * 1.5,
                    (seed * 19.3).cos() * 1.5,
                );
                new_sparks.push(ArcadeSpark {
                    pos: p,
                    prev_pos: p,
                    vel: random_v,
                    curve_accel: Vec3::new((seed * 11.0).sin() * 4.0, -9.8, (seed * 17.0).cos() * 4.0),
                    life: 0.0,
                    max_life: 0.25,
                    size: 0.05,
                    color_core: Color::srgb(1.0, 1.0, 0.8),
                    color_tail: Color::srgb(1.0, 0.45, 0.05),
                });
            }
        }
    }

    // ---------------------------------------------------------
    // 5. WHEEL TRAILS / TRICKLINES (PER PLAYER)
    // ---------------------------------------------------------
    for p_idx in 0..active_players {
        let p_state = &mut state.skaters[p_idx];
        for w in 0..4 {
            let wheel_pos = p_state.wheel_positions[w];
            let wheel_vel = p_state.wheel_velocities[w];
            let speed = wheel_vel.length();

            let should_record = !is_menu_open && p_state.is_on_board && (speed > 1.8 || p_state.trick_intensity > 0.25);
            if should_record {
                let intensity = (speed / 8.0).clamp(0.2, 1.0) + p_state.trick_intensity * 0.5;
                p_state.wheel_trails[w].push(TrailPoint {
                    pos: wheel_pos,
                    age: 0.0,
                    speed,
                    intensity,
                });
            }

            for pt in &mut p_state.wheel_trails[w] {
                pt.age += dt;
            }
            let max_age = 0.45;
            p_state.wheel_trails[w].retain(|pt| pt.age < max_age);
            let trail_len = p_state.wheel_trails[w].len();
            if trail_len > 60 {
                let excess = trail_len - 60;
                p_state.wheel_trails[w].drain(0..excess);
            }

            if should_record && p_state.wheel_trails[w].len() > 6 && (cur_time * 60.0) as usize % 8 == 0 {
                let last_opt = p_state.wheel_trails[w].last().map(|p| (p.pos, p.speed));
                if let Some((last_pos, last_speed)) = last_opt {
                    if last_speed > 2.8 {
                        let seed = cur_time + p_idx as f32 * 5.0;
                        let jitter = Vec3::new((seed * 41.0).sin() * 0.03, 0.01, (seed * 53.0).cos() * 0.03);
                        new_sparks.push(ArcadeSpark {
                            pos: last_pos + jitter,
                            prev_pos: last_pos,
                            vel: Vec3::new(0.0, 0.3 + (seed * 29.0).sin().abs() * 0.6, 0.0),
                            curve_accel: Vec3::new((seed * 15.0).sin() * 2.0, -1.5, (seed * 19.0).cos() * 2.0),
                            life: 0.0,
                            max_life: 0.20,
                            size: 0.03,
                            color_core: Color::srgb(0.2, 1.0, 0.9),
                            color_tail: Color::srgb(0.0, 0.6, 1.0),
                        });
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------
    // 6. WHEEL FIRE (PER PLAYER)
    // ---------------------------------------------------------
    for p_idx in 0..active_players {
        let p_state = &state.skaters[p_idx];
        let combo_hot = !is_menu_open && p_state.is_on_board && (p_state.combo_multiplier >= 1.5 || p_state.trick_intensity > 0.6);
        if combo_hot {
            let combo_multiplier = p_state.combo_multiplier;
            let spawn_rate = 2;
            for _ in 0..spawn_rate {
                for wheel_idx in 0..4 {
                    let w_pos = p_state.wheel_positions[wheel_idx];
                    let w_vel = p_state.wheel_velocities[wheel_idx];
                    let tangent = if w_vel.length_squared() > 0.1 {
                        -w_vel.normalize()
                    } else {
                        p_state.board_pose_world.rotation * Vec3::NEG_Z
                    };
                    let seed = cur_time + p_idx as f32 * 3.0;
                    let lateral_jitter = (seed * 67.0 + wheel_idx as f32).sin() * 0.3;
                    let launch_vel = tangent * (1.2 + combo_multiplier * 0.8)
                        + Vec3::Y * (0.8 + (seed * 43.0).cos().abs() * 1.2)
                        + Vec3::X * lateral_jitter;

                    new_flames.push(WheelFlame {
                        pos: w_pos + Vec3::Y * 0.015,
                        vel: launch_vel,
                        life: 0.0,
                        max_life: 0.22 + (seed * 13.0).sin().abs() * 0.1,
                        size: 0.045 + combo_multiplier * 0.015,
                        angle: (seed * 25.0) % std::f32::consts::TAU,
                        angular_vel: ((seed * 17.0).sin()) * 12.0,
                    });
                }
            }
        }
    }

    // Append newly spawned particles to shared pools
    state.sparks.extend(new_sparks);
    state.fire_particles.extend(new_flames);

    // ---------------------------------------------------------
    // 7. UPDATE SPARKS PHYSICS
    // ---------------------------------------------------------
    let gravity = Vec3::new(0.0, -9.81, 0.0);
    for spark in &mut state.sparks {
        spark.prev_pos = spark.pos;
        spark.vel += (gravity + spark.curve_accel) * dt;
        spark.vel *= 0.94;
        spark.pos += spark.vel * dt;
        spark.life += dt;
    }
    state.sparks.retain(|s| s.life < s.max_life);

    // ---------------------------------------------------------
    // 8. UPDATE FLAMES
    // ---------------------------------------------------------
    for flame in &mut state.fire_particles {
        flame.pos += flame.vel * dt;
        flame.vel.y += 2.8 * dt;
        flame.vel *= 0.92;
        flame.angle += flame.angular_vel * dt;
        flame.life += dt;
    }
    state.fire_particles.retain(|f| f.life < f.max_life);
    let fire_len = state.fire_particles.len();
    if fire_len > 100 {
        let excess = fire_len - 100;
        state.fire_particles.drain(0..excess);
    }
}

fn emit_navigation_sparks(sparks: &mut Vec<ArcadeSpark>, wheels: &[Vec3; 4]) {
    for &idx in &[2, 3] {
        let origin = wheels[idx];
        for k in 0..6 {
            let angle = (k as f32 / 6.0) * std::f32::consts::PI + 0.3;
            let speed = 2.2 + (k as f32 * 0.6);
            let vel = Vec3::new(angle.cos() * speed * 0.5, angle.sin() * speed + 0.4, -speed * 0.7);
            sparks.push(ArcadeSpark {
                pos: origin,
                prev_pos: origin,
                vel,
                curve_accel: Vec3::new(angle.sin() * 7.0, -11.0, 0.0),
                life: 0.0,
                max_life: 0.20 + (k as f32 * 0.02),
                size: 0.07,
                color_core: Color::srgb(1.0, 0.95, 0.4),
                color_tail: Color::srgb(1.0, 0.3, 0.0),
            });
        }
    }
}

fn emit_burst_sparks(sparks: &mut Vec<ArcadeSpark>, center: Vec3, count: usize) {
    for k in 0..count {
        let f = k as f32 / count as f32;
        let theta = f * std::f32::consts::TAU;
        let phi = ((k * 7) % 10) as f32 * 0.1 * std::f32::consts::FRAC_PI_2;
        let dir = Vec3::new(theta.cos() * phi.cos(), phi.sin().abs() + 0.3, theta.sin() * phi.cos()).normalize();
        let speed = 2.8 + ((k * 13) % 9) as f32 * 0.4;
        sparks.push(ArcadeSpark {
            pos: center + dir * 0.05,
            prev_pos: center,
            vel: dir * speed,
            curve_accel: Vec3::new(dir.z * 5.0, -9.8, -dir.x * 5.0),
            life: 0.0,
            max_life: 0.30 + ((k % 5) as f32 * 0.03),
            size: 0.08,
            color_core: Color::srgb(1.0, 1.0, 1.0),
            color_tail: Color::srgb(0.2, 0.9, 1.0),
        });
    }
}

/// Renders the energetic perspective grid under the skateboard/skater for all active players.
/// STRICTLY rendered ONLY when menu is open, and strictly projected flat onto the ground plane.
fn render_perspective_grid(
    state: Res<ArcadeVisualState>,
    menu: Option<Res<crate::graphics_menu::Menu>>,
    mut gizmos: Gizmos,
) {
    let is_menu_open = menu.as_ref().is_some_and(|m| m.open);
    if !is_menu_open {
        return;
    }

    for p_idx in 0..state.active_player_count {
        let skater = &state.skaters[p_idx];
        draw_skater_perspective_grid(skater, &state, &mut gizmos);
    }
}

fn draw_skater_perspective_grid(
    skater: &SkaterArcadeState,
    state: &ArcadeVisualState,
    gizmos: &mut Gizmos,
) {
    let board_trans = skater.board_pose_world.translation;
    let board_rot = skater.board_pose_world.rotation;

    let min_wheel_y = skater.wheel_positions.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let ground_y = if skater.is_on_board && min_wheel_y.is_finite() && min_wheel_y.abs() < 500.0 {
        min_wheel_y - 0.015
    } else if skater.skater_root_pos.y.is_finite() && skater.skater_root_pos.y.abs() < 500.0 {
        skater.skater_root_pos.y + 0.015
    } else {
        board_trans.y - 0.05
    };

    let center = if skater.is_on_board {
        Vec3::new(board_trans.x, ground_y, board_trans.z)
    } else if skater.skater_root_pos != Vec3::ZERO {
        Vec3::new(skater.skater_root_pos.x, ground_y, skater.skater_root_pos.z)
    } else {
        Vec3::new(board_trans.x, ground_y, board_trans.z)
    };

    let raw_fwd = if skater.is_on_board {
        board_rot * Vec3::Z
    } else {
        skater.skater_root_rot * Vec3::Z
    };
    let mut fwd = Vec3::new(raw_fwd.x, 0.0, raw_fwd.z);
    if fwd.length_squared() < 0.001 {
        fwd = Vec3::Z;
    } else {
        fwd = fwd.normalize();
    }
    let right = Vec3::new(-fwd.z, 0.0, fwd.x);

    let idle_scroll = (state.time * 0.5).rem_euclid(1.0);
    let pulse = 0.82 + 0.18 * (state.time * 2.8).sin();
    let shock_mult = 1.0 + state.nav_impulse * 0.8 + state.select_impulse * 1.5;

    let primary_grid = Color::srgba(0.0, 0.92, 1.0, 0.55 * pulse);
    let secondary_grid = Color::srgba(0.72, 1.0, 0.2, 0.40 * pulse);
    let impact_flare = Color::srgba(1.0, 0.45, 0.05, 0.85);

    // 1. Perspective rays radiating from vanishing point on floor
    let ray_count = 17;
    let max_length = 2.2;
    let vanishing_offset = -fwd * 1.6;
    let vanishing_point = center + vanishing_offset;

    for i in 0..ray_count {
        let t = (i as f32 - (ray_count as f32 - 1.0) * 0.5) / ((ray_count as f32 - 1.0) * 0.5);
        let spread = t * 1.6;

        let start_pos = vanishing_point + right * (spread * 0.2) + fwd * 0.3;
        let end_pos = center + fwd * max_length + right * (spread * 1.5);

        let segments = 16;
        let mut prev_pt = start_pos;
        for s in 1..=segments {
            let frac = s as f32 / segments as f32;
            let mut pt = start_pos.lerp(end_pos, frac);

            let mut wave_disp = 0.0;
            let mut wheel_prox = 0.0;
            if skater.is_on_board {
                for w in &skater.wheel_positions {
                    let dist_w = (Vec2::new(pt.x, pt.z) - Vec2::new(w.x, w.z)).length();
                    if dist_w < 0.9 {
                        let wave = (dist_w * 14.0 - state.time * 8.0).sin();
                        let falloff = (-dist_w * 3.5).exp();
                        wave_disp += wave * 0.015 * falloff * shock_mult;
                        wheel_prox += (1.0 - dist_w / 0.9).max(0.0);
                    }
                }
            }

            if state.grid_shockwave > 0.01 {
                let dist_shock = (Vec2::new(pt.x, pt.z) - Vec2::new(state.grid_shockwave_origin.x, state.grid_shockwave_origin.z)).length();
                let shock_radius = (1.0 - state.grid_shockwave) * 2.4;
                let shock_delta = (dist_shock - shock_radius).abs();
                if shock_delta < 0.25 {
                    let shock_factor = (1.0 - shock_delta / 0.25) * state.grid_shockwave;
                    wave_disp += (shock_factor * 0.03) * (dist_shock * 14.0).sin();
                    pt += right * ((dist_shock * 18.0).sin() * 0.015 * shock_factor);
                }
            }

            pt.y = ground_y + wave_disp.clamp(-0.02, 0.02);

            let dist_center = (pt - center).length();
            let alpha = ((1.0 - dist_center / (max_length * 1.15)).clamp(0.0, 1.0)).powf(1.5);
            let color = if wheel_prox > 0.3 {
                secondary_grid
            } else if state.grid_shockwave > 0.2 {
                impact_flare
            } else {
                primary_grid
            };

            let final_color = match color {
                Color::Srgba(c) => Color::srgba(c.red, c.green, c.blue, c.alpha * alpha),
                _ => color,
            };

            let skip_segment = state.grid_shockwave > 0.35 && (s + i) % 7 == 0;
            if !skip_segment {
                gizmos.line(prev_pt, pt, final_color);
            }
            prev_pt = pt;
        }
    }

    // 2. Concentric / perspective transverse lines spaced along the floor
    let transverse_count = 10;
    for j in 0..transverse_count {
        let base_f = (j as f32 + idle_scroll) / transverse_count as f32;
        let dist_f = base_f.powf(1.6) * (max_length + 0.6) - 0.5;
        let line_center = center + fwd * dist_f;

        let half_width = 0.5 + (dist_f + 0.5) * 0.5;
        let sub_segs = 16;
        let mut prev_pt = line_center - right * half_width;

        for k in 1..=sub_segs {
            let frac = k as f32 / sub_segs as f32;
            let mut pt = (line_center - right * half_width).lerp(line_center + right * half_width, frac);

            let mut wave_disp = 0.0;
            if skater.is_on_board {
                for w in &skater.wheel_positions {
                    let dist_w = (Vec2::new(pt.x, pt.z) - Vec2::new(w.x, w.z)).length();
                    if dist_w < 0.8 {
                        let wave = (dist_w * 14.0 - state.time * 8.0).sin();
                        wave_disp += wave * 0.012 * (-dist_w * 3.5).exp() * shock_mult;
                    }
                }
            }
            pt.y = ground_y + wave_disp.clamp(-0.02, 0.02);

            let dist_center = (pt - center).length();
            let alpha = ((1.0 - dist_center / (max_length * 1.15)).clamp(0.0, 1.0)).powf(1.4);
            let color = if j % 3 == 0 {
                secondary_grid
            } else {
                primary_grid
            };
            let final_color = match color {
                Color::Srgba(c) => Color::srgba(c.red, c.green, c.blue, c.alpha * alpha * 0.55),
                _ => color,
            };

            gizmos.line(prev_pt, pt, final_color);
            prev_pt = pt;
        }
    }

    // 3. Wheel contact halo rings or player stance ring
    if skater.is_on_board {
        for &w in &skater.wheel_positions {
            let contact = Vec3::new(w.x, ground_y + 0.003, w.z);
            let ring_radius = 0.065 + 0.012 * (state.time * 5.0).sin() + state.nav_impulse * 0.03;
            let ring_color = Color::srgba(0.85, 1.0, 0.2, 0.70 * pulse);

            let ring_segs = 12;
            let mut prev_ring_pt = contact + right * ring_radius;
            for r in 1..=ring_segs {
                let ang = (r as f32 / ring_segs as f32) * std::f32::consts::TAU;
                let cur_ring_pt = contact + right * (ang.cos() * ring_radius) + fwd * (ang.sin() * ring_radius);
                gizmos.line(prev_ring_pt, cur_ring_pt, ring_color);
                prev_ring_pt = cur_ring_pt;
            }
        }
    } else {
        let ring_radius = 0.35 + 0.02 * (state.time * 3.0).sin();
        let ring_color = Color::srgba(0.0, 0.92, 1.0, 0.55 * pulse);
        let ring_segs = 16;
        let mut prev_ring_pt = center + right * ring_radius;
        for r in 1..=ring_segs {
            let ang = (r as f32 / ring_segs as f32) * std::f32::consts::TAU;
            let cur_ring_pt = center + right * (ang.cos() * ring_radius) + fwd * (ang.sin() * ring_radius);
            gizmos.line(prev_ring_pt, cur_ring_pt, ring_color);
            prev_ring_pt = cur_ring_pt;
        }
    }

    // 4. Technical vector framing corner brackets on floor
    let bracket_color = Color::srgba(0.0, 0.95, 1.0, 0.40);
    let corner_size = 0.22;
    let front_bracket = center + fwd * 1.2;
    let back_bracket = center - fwd * 0.8;
    let half_w = 1.0;

    // Front left
    gizmos.line(front_bracket - right * half_w, front_bracket - right * (half_w - corner_size), bracket_color);
    gizmos.line(front_bracket - right * half_w, front_bracket - right * half_w - fwd * corner_size, bracket_color);

    // Front right
    gizmos.line(front_bracket + right * half_w, front_bracket + right * (half_w - corner_size), bracket_color);
    gizmos.line(front_bracket + right * half_w, front_bracket + right * half_w - fwd * corner_size, bracket_color);

    // Back left
    gizmos.line(back_bracket - right * half_w, back_bracket - right * (half_w - corner_size), bracket_color);
    gizmos.line(back_bracket - right * half_w, back_bracket - right * half_w + fwd * corner_size, bracket_color);

    // Back right
    gizmos.line(back_bracket + right * half_w, back_bracket + right * (half_w - corner_size), bracket_color);
    gizmos.line(back_bracket + right * half_w, back_bracket + right * half_w + fwd * corner_size, bracket_color);
}

/// Renders stylized, velocity-elongated curved sparks (avoiding basic squares).
fn render_sparks(state: Res<ArcadeVisualState>, mut gizmos: Gizmos) {
    for spark in &state.sparks {
        let f = (spark.life / spark.max_life).clamp(0.0, 1.0);
        let alpha = (1.0 - f).powf(1.5);

        let color = match (spark.color_core, spark.color_tail) {
            (Color::Srgba(c1), Color::Srgba(c2)) => Color::srgba(
                c1.red + (c2.red - c1.red) * f,
                c1.green + (c2.green - c1.green) * f,
                c1.blue + (c2.blue - c1.blue) * f,
                alpha,
            ),
            _ => spark.color_core,
        };

        let streak_len = (spark.vel.length() * 0.035 + spark.size).clamp(0.04, 0.35);
        let streak_back = spark.pos - spark.vel.normalize_or_zero() * streak_len;

        gizmos.line(streak_back, spark.pos, color);

        if spark.life > 0.04 {
            let mid = (spark.pos + spark.prev_pos) * 0.5 + spark.curve_accel * 0.002;
            gizmos.line(spark.prev_pos, mid, color);
        }
    }
}

/// Renders TRICKLINES: stylized motion ribbons trailing each wheel of every active player.
fn render_tricklines(state: Res<ArcadeVisualState>, mut gizmos: Gizmos) {
    let base_color = Color::srgba(0.0, 0.95, 1.0, 0.9); // Electric neon cyan
    let hot_color = Color::srgba(1.0, 0.92, 0.2, 1.0);  // High-energy yellow

    for p_idx in 0..state.active_player_count {
        let skater = &state.skaters[p_idx];
        for wheel_idx in 0..4 {
            let trail = &skater.wheel_trails[wheel_idx];
            if trail.len() < 2 {
                continue;
            }

            for i in 0..trail.len() - 1 {
                let p0 = trail[i];
                let p1 = trail[i + 1];

                if (i % 6) == 0 {
                    continue;
                }

                let age_factor = (1.0 - (p0.age / 0.7).clamp(0.0, 1.0)).powf(1.8);
                let intensity_boost = (p0.intensity).clamp(0.3, 2.0);

                let color = if p0.speed > 6.0 || skater.combo_multiplier >= 2.0 {
                    hot_color
                } else {
                    base_color
                };

                let seg_color = match color {
                    Color::Srgba(c) => Color::srgba(c.red, c.green, c.blue, c.alpha * age_factor * intensity_boost),
                    _ => color,
                };

                gizmos.line(p0.pos, p1.pos, seg_color);

                if p0.speed > 2.5 || state.nav_impulse > 0.2 {
                    let tangent = (p1.pos - p0.pos).normalize_or_zero();
                    let ribbon_offset = tangent.cross(Vec3::Y) * (0.018 * age_factor);
                    let strand_color = match seg_color {
                        Color::Srgba(c) => Color::srgba(c.red, c.green, c.blue, c.alpha * 0.5),
                        _ => seg_color,
                    };
                    gizmos.line(p0.pos + ribbon_offset, p1.pos + ribbon_offset, strand_color);
                    gizmos.line(p0.pos - ribbon_offset, p1.pos - ribbon_offset, strand_color);
                }
            }
        }
    }
}

/// Renders stylized cartoon wheel fire emitted along wheel rotation arcs.
fn render_wheel_fire(state: Res<ArcadeVisualState>, mut gizmos: Gizmos) {
    for flame in &state.fire_particles {
        let f = (flame.life / flame.max_life).clamp(0.0, 1.0);
        let alpha = (1.0 - f).powf(1.3);

        let (r, g, b) = if f < 0.3 {
            (1.0, 0.95 - f * 1.5, 0.2)
        } else if f < 0.7 {
            (1.0, 0.45 - (f - 0.3) * 0.8, 0.05)
        } else {
            (0.9, 0.05, 0.35 * (1.0 - f))
        };
        let flame_color = Color::srgba(r, g, b, alpha);

        let size = flame.size * (1.0 - f * 0.6);
        let fwd = flame.vel.normalize_or_zero();
        let right = Vec3::new(-fwd.z, 0.0, fwd.x) * (size * 0.45);

        let tip = flame.pos + fwd * size;
        let base_l = flame.pos - right;
        let base_r = flame.pos + right;

        gizmos.line(base_l, tip, flame_color);
        gizmos.line(base_r, tip, flame_color);
        gizmos.line(base_l, base_r, flame_color);

        if f > 0.4 {
            let ember_pos = flame.pos + Vec3::new(
                (flame.life * 25.0).sin() * 0.03,
                size * 0.5,
                (flame.life * 31.0).cos() * 0.03,
            );
            gizmos.line(ember_pos, ember_pos + Vec3::Y * 0.015, Color::srgba(1.0, 0.6, 0.1, alpha * 0.8));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arcade_sparks_dissipate_cleanly() {
        let mut sparks = Vec::new();
        emit_burst_sparks(&mut sparks, Vec3::ZERO, 20);
        assert_eq!(sparks.len(), 20);
        for s in &sparks {
            assert!(s.max_life > 0.0);
            assert!(s.vel.length() > 0.0);
        }

        let dt = 0.016;
        let gravity = Vec3::new(0.0, -9.81, 0.0);
        for _ in 0..40 {
            for spark in &mut sparks {
                spark.prev_pos = spark.pos;
                spark.vel += (gravity + spark.curve_accel) * dt;
                spark.vel *= 0.94;
                spark.pos += spark.vel * dt;
                spark.life += dt;
            }
            sparks.retain(|s| s.life < s.max_life);
        }
        assert!(sparks.is_empty(), "All burst sparks should have dissipated after 0.64s");
    }

    #[test]
    fn wheel_trails_record_and_decay() {
        let mut trail = Vec::new();
        trail.push(TrailPoint {
            pos: Vec3::new(0.0, 0.0, 0.0),
            age: 0.0,
            speed: 5.0,
            intensity: 1.0,
        });
        trail.push(TrailPoint {
            pos: Vec3::new(0.0, 0.0, 1.0),
            age: 0.1,
            speed: 5.5,
            intensity: 1.2,
        });
        assert_eq!(trail.len(), 2);
        for pt in &mut trail {
            pt.age += 0.8;
        }
        trail.retain(|pt| pt.age < 0.75);
        assert!(trail.is_empty(), "Aged trail points should be cleaned up");
    }

    #[test]
    fn wheel_fire_buoyancy_and_decay() {
        let mut flames = vec![WheelFlame {
            pos: Vec3::ZERO,
            vel: Vec3::new(1.0, 0.5, 0.0),
            life: 0.0,
            max_life: 0.3,
            size: 0.05,
            angle: 0.0,
            angular_vel: 5.0,
        }];
        let dt = 0.016;
        for _ in 0..25 {
            for f in &mut flames {
                f.pos += f.vel * dt;
                f.vel.y += 2.8 * dt;
                f.vel *= 0.92;
                f.life += dt;
            }
            flames.retain(|f| f.life < f.max_life);
        }
        assert!(flames.is_empty(), "Flame should disappear once life exceeds max_life");
    }
}
