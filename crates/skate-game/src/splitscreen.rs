//! Local split-screen multiplayer support for up to 4 players.
use bevy::{
    camera::{RenderTarget, Viewport},
    mesh::skinning::SkinnedMesh,
    prelude::*,
};
use skate_core::input::gameplay_map::GameplayActions;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ControllerSlot {
    Gamepad(usize), // 0..=3
    Keyboard,
}

impl ControllerSlot {
    pub fn available_slots(input: Option<&crate::input::ControllerInput>) -> Vec<ControllerSlot> {
        let mut list = Vec::new();
        if let Some(input) = input {
            for slot in 0..skate_core::input::history::DEVICE_SLOTS {
                if input.status[slot] == crate::input::ControllerStatus::Ready {
                    list.push(ControllerSlot::Gamepad(slot));
                }
            }
        }
        if list.is_empty() {
            list.push(ControllerSlot::Gamepad(0));
        }
        list.push(ControllerSlot::Keyboard);
        list
    }

    pub fn label_with_input(&self, input: Option<&crate::input::ControllerInput>) -> String {
        match self {
            ControllerSlot::Gamepad(slot) => {
                let connected = input.map_or(false, |inp| {
                    *slot < inp.status.len() && inp.status[*slot] == crate::input::ControllerStatus::Ready
                });
                let num = slot + 1;
                if connected {
                    format!("Controle {} (Conectado)", num)
                } else {
                    format!("Controle {} (Desconectado)", num)
                }
            }
            ControllerSlot::Keyboard => "Teclado (WASD / Setas)".to_string(),
        }
    }

    pub fn cycle_available(&self, direction: i32, input: Option<&crate::input::ControllerInput>) -> Self {
        let available = Self::available_slots(input);
        let current_pos = available.iter().position(|s| s == self).unwrap_or(0) as i32;
        let next_pos = (current_pos + direction).rem_euclid(available.len() as i32) as usize;
        available[next_pos]
    }
}

#[derive(Resource, Clone, Debug)]
pub struct SplitScreen {
    pub player_count: usize, // 1..=4
    pub horizontal_split_2p: bool,
    pub controllers: [ControllerSlot; 4],
}

impl Default for SplitScreen {
    fn default() -> Self {
        Self {
            player_count: 1,
            horizontal_split_2p: false,
            controllers: [
                ControllerSlot::Gamepad(0),
                ControllerSlot::Gamepad(1),
                ControllerSlot::Gamepad(2),
                ControllerSlot::Gamepad(3),
            ],
        }
    }
}

impl SplitScreen {
    pub fn is_split(&self) -> bool {
        self.player_count > 1
    }

    pub fn viewports(&self, total_size: UVec2) -> Vec<Viewport> {
        let w = total_size.x;
        let h = total_size.y;
        match self.player_count {
            1 => vec![Viewport {
                physical_position: UVec2::ZERO,
                physical_size: total_size,
                depth: 0.0..1.0,
            }],
            2 => {
                if self.horizontal_split_2p {
                    let half_h = h / 2;
                    vec![
                        Viewport {
                            physical_position: UVec2::new(0, 0),
                            physical_size: UVec2::new(w, half_h),
                            depth: 0.0..1.0,
                        },
                        Viewport {
                            physical_position: UVec2::new(0, half_h),
                            physical_size: UVec2::new(w, h - half_h),
                            depth: 0.0..1.0,
                        },
                    ]
                } else {
                    let half_w = w / 2;
                    vec![
                        Viewport {
                            physical_position: UVec2::new(0, 0),
                            physical_size: UVec2::new(half_w, h),
                            depth: 0.0..1.0,
                        },
                        Viewport {
                            physical_position: UVec2::new(half_w, 0),
                            physical_size: UVec2::new(w - half_w, h),
                            depth: 0.0..1.0,
                        },
                    ]
                }
            }
            3 => {
                let half_w = w / 2;
                let half_h = h / 2;
                vec![
                    Viewport {
                        physical_position: UVec2::new(0, 0),
                        physical_size: UVec2::new(half_w, half_h),
                        depth: 0.0..1.0,
                    },
                    Viewport {
                        physical_position: UVec2::new(half_w, 0),
                        physical_size: UVec2::new(w - half_w, half_h),
                        depth: 0.0..1.0,
                    },
                    Viewport {
                        physical_position: UVec2::new(0, half_h),
                        physical_size: UVec2::new(w, h - half_h),
                        depth: 0.0..1.0,
                    },
                ]
            }
            _ => {
                let half_w = w / 2;
                let half_h = h / 2;
                vec![
                    Viewport {
                        physical_position: UVec2::new(0, 0),
                        physical_size: UVec2::new(half_w, half_h),
                        depth: 0.0..1.0,
                    },
                    Viewport {
                        physical_position: UVec2::new(half_w, 0),
                        physical_size: UVec2::new(w - half_w, half_h),
                        depth: 0.0..1.0,
                    },
                    Viewport {
                        physical_position: UVec2::new(0, half_h),
                        physical_size: UVec2::new(half_w, h - half_h),
                        depth: 0.0..1.0,
                    },
                    Viewport {
                        physical_position: UVec2::new(half_w, half_h),
                        physical_size: UVec2::new(w - half_w, h - half_h),
                        depth: 0.0..1.0,
                    },
                ]
            }
        }
    }
}

pub fn keyboard_actions(keys: Option<&ButtonInput<KeyCode>>) -> GameplayActions {
    let Some(keys) = keys else {
        return GameplayActions::from_values([0.0; 18]);
    };
    let mut v = [0.0f32; 18];

    // Left Stick X (Steer / Lean Left/Right)
    let left = if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) { 1.0 } else { 0.0 };
    let right = if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) { 1.0 } else { 0.0 };
    v[0] = right - left;

    // Left Stick Y (Crouch / Lean Forward/Backward)
    let up = if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) { 1.0 } else { 0.0 };
    let down = if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) { 1.0 } else { 0.0 };
    v[1] = up - down;

    // Right Stick X (Flick horizontal)
    let r_left = if keys.pressed(KeyCode::KeyJ) || keys.pressed(KeyCode::Numpad4) { 1.0 } else { 0.0 };
    let r_right = if keys.pressed(KeyCode::KeyL) || keys.pressed(KeyCode::Numpad6) { 1.0 } else { 0.0 };
    v[3] = r_right - r_left;

    // Right Stick Y (Flick vertical: K / Numpad 2 = prep ollie; I / Numpad 8 = flick up to pop!)
    let r_down = if keys.pressed(KeyCode::KeyK) || keys.pressed(KeyCode::Numpad2) { 1.0 } else { 0.0 };
    let r_up = if keys.pressed(KeyCode::KeyI) || keys.pressed(KeyCode::Numpad8) { 1.0 } else { 0.0 };
    v[4] = r_up - r_down;

    // Buttons:
    // Index 16: A Button (Push regular / right foot)
    if keys.pressed(KeyCode::Space) || keys.pressed(KeyCode::Numpad0) || keys.pressed(KeyCode::KeyM) {
        v[16] = 1.0;
    }
    // Index 14: X Button (Push goofy / left foot)
    if keys.pressed(KeyCode::KeyZ) || keys.pressed(KeyCode::KeyN) {
        v[14] = 1.0;
    }
    // Index 15: Y Button (Get on/off board)
    if keys.pressed(KeyCode::KeyE) || keys.pressed(KeyCode::KeyY) {
        v[15] = 1.0;
    }
    // Index 17: B Button (Brake)
    if keys.pressed(KeyCode::KeyB) || keys.pressed(KeyCode::KeyX) {
        v[17] = 1.0;
    }
    // Index 6: Left Trigger (Grab left)
    if keys.pressed(KeyCode::KeyQ) || keys.pressed(KeyCode::KeyU) {
        v[6] = 1.0;
    }
    // Index 7: Right Trigger (Grab right)
    if keys.pressed(KeyCode::KeyR) || keys.pressed(KeyCode::KeyO) {
        v[7] = 1.0;
    }

    GameplayActions::from_values(v)
}

#[derive(Component)]
pub struct SplitPlayerRoot(pub usize); // 1, 2, 3

#[derive(Component)]
pub struct SplitCamera(pub usize); // 1, 2, 3

#[derive(Clone, Copy, Debug)]
pub struct ExtraMarker {
    pub transform: skate_core::physics::skeleton_animation_record::AnimationPartTransform,
    pub on_board: bool,
    pub foot_forward: bool,
}

#[derive(Default, Debug)]
pub struct ExtraPlayerMarkerState {
    pub marker: Option<ExtraMarker>,
    pub hold_elapsed: f32,
    pub hold_fired: bool,
    pub last_batch: u64,
}

pub struct ExtraPlayerSim {
    pub player_index: usize, // 1, 2, 3
    pub physics: crate::physics::GamePhysics,
    pub skater: crate::physics::SkaterRuntime,
    pub controls: crate::physics::PlayerControls,
    pub camera: crate::camera::CameraRuntime,
    pub root_entity: Entity,
    pub character_entity: Option<Entity>,
    pub camera_entity: Entity,
    pub animation: crate::animation::AnimationStatus,
    pub marker: ExtraPlayerMarkerState,
    pub model_index: usize,
    pub model_name: String,
}

#[derive(Resource, Default)]
pub struct SplitScreenSims {
    pub players: Vec<ExtraPlayerSim>,
    pub current_map: Option<PathBuf>,
    pub p1_model_index: usize,
    pub p1_model_name: String,
}

fn sync_split_players(
    mut commands: Commands,
    split: Res<SplitScreen>,
    mut sims: ResMut<SplitScreenSims>,
    config: Res<crate::config::Config>,
    graphs: Res<crate::graph_runtime::StockGraphs>,
    manifest: Res<crate::assets::AssetManifest>,
    server: Res<AssetServer>,
    target: Option<Res<crate::graphics_menu::SceneTarget>>,
    retail: Res<crate::retail_render::RetailScene>,
    p1_physics: Option<Res<crate::physics::GamePhysics>>,
    custom_models: Option<Res<crate::custom_models::CustomModels>>,
) {
    if sims.current_map != config.map_path {
        for sim in sims.players.drain(..) {
            commands.entity(sim.root_entity).despawn();
            commands.entity(sim.camera_entity).despawn();
        }
        sims.current_map = config.map_path.clone();
    }

    if !split.is_split() {
        return;
    }

    let Some(target) = target.as_ref() else { return; };
    let Some(p1_phys) = p1_physics.as_ref() else { return; };
    let p1_transform = p1_phys.board.part_transforms()[skate_core::physics::board::BodyId::Deck.index()];

    for i in 1..split.player_count {
        if sims.players.iter().any(|p| p.player_index == i) {
            continue;
        }

        // Nasce na posicao do Jogador 1, um pouco mais alto (+0.7m) e ao lado para descer suavemente sem bugar no chão
        let mut spawn = p1_transform;
        spawn.translation.y += 0.7;

        let lateral_offset = match i {
            1 => 1.2,
            2 => -1.2,
            3 => 2.4,
            _ => 0.0,
        };
        let right_col = spawn.basis.columns[0];
        spawn.translation.x += right_col[0] * lateral_offset;
        spawn.translation.z += right_col[2] * lateral_offset;

        let physics = match p1_phys.clone_for_player(&config.asset_root, spawn) {
            Ok(p) => p,
            Err(e) => {
                error!("SplitScreen P{i} physics failed: {e}");
                continue;
            }
        };

        let skater = match crate::physics::SkaterRuntime::load(&config.asset_root, &graphs, &physics, config.difficulty.profile_key()) {
            Ok(s) => s,
            Err(e) => {
                error!("SplitScreen P{i} skater failed: {e}");
                continue;
            }
        };

        let controls = match crate::physics::PlayerControls::load(&config.asset_root) {
            Ok(c) => c,
            Err(e) => {
                error!("SplitScreen P{i} controls failed: {e}");
                continue;
            }
        };

        let camera = match crate::camera::CameraRuntime::load(&config.asset_root) {
            Ok(c) => c,
            Err(e) => {
                error!("SplitScreen P{i} camera failed: {e}");
                continue;
            }
        };

        let entries = custom_models.as_ref().map(|m| m.entries()).unwrap_or(&[]);
        let initial_model_idx = if entries.is_empty() { 0 } else { i % (entries.len() + 1) };
        let (initial_scene, initial_name) = if initial_model_idx == 0 || entries.is_empty() {
            (
                server.load(GltfAssetLabel::Scene(0).from_asset(manifest.0.character_scene.clone())),
                "Skatista Padrão".to_string(),
            )
        } else {
            let entry = &entries[initial_model_idx - 1];
            (
                server.load(GltfAssetLabel::Scene(0).from_asset(entry.asset_path("character.glb"))),
                entry.name.clone(),
            )
        };

        let mut char_ent = None;
        let root_entity = commands.spawn((
            SplitPlayerRoot(i),
            Transform::from_translation(Vec3::new(spawn.translation.x, spawn.translation.y, spawn.translation.z)),
            Visibility::Inherited,
            Name::new(format!("Player {}", i + 1)),
        )).with_children(|parent| {
            char_ent = Some(parent.spawn(SceneRoot(initial_scene)).id());
        }).id();

        let fallback_cam_pos = Vec3::new(spawn.translation.x, spawn.translation.y, spawn.translation.z) + Vec3::new(0.0, 1.8, 3.5);
        let mut camera_cmd = commands.spawn((
            SplitCamera(i),
            Camera3d::default(),
            Camera {
                order: -10 + (i as isize),
                clear_color: ClearColorConfig::Default,
                is_active: true,
                ..default()
            },
            RenderTarget::Image(target.0.clone().into()),
            Msaa::Off,
            Transform::from_translation(fallback_cam_pos).looking_at(Vec3::new(spawn.translation.x, spawn.translation.y, spawn.translation.z), Vec3::Y),
        ));
        if retail.0 {
            camera_cmd.insert((
                bevy::render::view::Hdr,
                bevy::core_pipeline::tonemapping::Tonemapping::None,
                crate::retail_render::RetailTone::default(),
            ));
        }
        let camera_entity = camera_cmd.id();

        let mut initial_transform = [[0.0f32; 4]; 4];
        for row in 0..3 {
            initial_transform[row][..3].copy_from_slice(&spawn.basis.columns[row]);
        }
        initial_transform[3] = [
            spawn.translation.x,
            spawn.translation.y,
            spawn.translation.z,
            0.0,
        ];
        let initial_marker = ExtraMarker {
            transform: initial_transform,
            on_board: true,
            foot_forward: true,
        };

        sims.players.push(ExtraPlayerSim {
            player_index: i,
            physics,
            skater,
            controls,
            camera,
            root_entity,
            character_entity: char_ent,
            camera_entity,
            animation: crate::animation::AnimationStatus::default(),
            marker: ExtraPlayerMarkerState {
                marker: Some(initial_marker),
                ..default()
            },
            model_index: initial_model_idx,
            model_name: initial_name,
        });
        info!("SplitScreen: initialized Player {}", i + 1);
    }
}

fn step_split_players(
    mut sims: ResMut<SplitScreenSims>,
    split: Res<SplitScreen>,
    menu: Option<Res<crate::graphics_menu::Menu>>,
    input: Res<crate::input::ControllerInput>,
    graphs: Res<crate::graph_runtime::StockGraphs>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
) {
    if !crate::graphics_menu::gameplay_active(menu) || !split.is_split() {
        return;
    }
    for sim in &mut sims.players {
        if sim.player_index >= split.player_count {
            continue;
        }
        let (mut actions, available) = match split.controllers[sim.player_index] {
            ControllerSlot::Gamepad(slot) => input.pad_actions(slot),
            ControllerSlot::Keyboard => (keyboard_actions(keys.as_deref()), true),
        };

        // Amostra e atualiza os gestos/intenções do controle para o jogador adicional
        let _ = sim.controls.update_for_physics(
            &mut actions,
            &sim.physics,
            &sim.skater,
            &sim.camera,
        );
        sim.controls.publish_gestures(
            sim.physics.animation_profile.physics_mode,
            sim.skater.player_input.physical.state.state_16,
        );
        // Gerenciamento de Session Marker / Checkpoint individual para o jogador
        let (sm_mod, sm_set, sm_held) = input.session_marker_actions_for_slot(
            split.controllers[sim.player_index],
            keys.as_deref(),
        );

        if sm_mod {
            if sm_set && sim.marker.last_batch != input.consumed_batches {
                let p = &sim.skater.player_input.physical;
                let processed = &sim.skater.player_input.processed;
                let on_board = p.state.category_12 != 500;
                let deck = sim.physics.board.part_transforms()[skate_core::physics::board::BodyId::Deck.index()];
                let mut transform = sim.skater.animated_skeleton.roots.animation_to_world;
                if on_board {
                    for row in 0..3 {
                        transform[row][..3].copy_from_slice(&deck.basis.columns[row]);
                    }
                    transform[3] = [
                        deck.translation.x,
                        deck.translation.y + 0.2,
                        deck.translation.z,
                        0.0,
                    ];
                }
                transform = crate::physics::facing_from_visual(
                    transform,
                    processed.flags_2468,
                    processed.flags_2476,
                    on_board,
                );
                let foot_forward = sim.skater.animation.foot_forward();
                sim.marker.marker = Some(ExtraMarker {
                    transform,
                    on_board,
                    foot_forward,
                });
            }

            if sm_held {
                sim.marker.hold_elapsed += 1.0 / 60.0;
                if !sim.marker.hold_fired && sim.marker.hold_elapsed >= 0.15 {
                    sim.marker.hold_fired = true;
                    if let Some(target) = sim.marker.marker {
                        let _ = sim.skater.player_input.request_teleport(target.transform);
                        sim.skater.animation.restore_foot_forward(target.foot_forward);
                        sim.skater.teleport_state.request_manual(target.transform, target.on_board);
                    }
                }
            } else {
                sim.marker.hold_elapsed = 0.0;
                sim.marker.hold_fired = false;
            }
        } else {
            sim.marker.hold_elapsed = 0.0;
            sim.marker.hold_fired = false;
        }
        sim.marker.last_batch = input.consumed_batches;

        let _ = crate::physics::advance_skater_frame(
            &mut sim.physics,
            &mut sim.skater,
            &mut sim.controls,
            &graphs,
            &mut actions,
            available,
            &mut sim.camera,
        );
    }
}

fn update_split_cameras(
    split: Res<SplitScreen>,
    mut sims: ResMut<SplitScreenSims>,
    windows: Query<&Window>,
    mut gameplay_camera: Query<(&mut Camera, &mut Transform, &mut Projection), (With<crate::camera::GameplayCamera>, Without<SplitCamera>)>,
    mut split_cameras: Query<(&SplitCamera, &mut Camera, &mut Transform, &mut Projection), Without<crate::camera::GameplayCamera>>,
    mut gameplay_runtime: ResMut<crate::camera::CameraRuntime>,
    target: Option<Res<crate::graphics_menu::SceneTarget>>,
    images: Res<Assets<Image>>,
) {
    let Ok(window) = windows.single() else { return; };
    let size = target
        .as_ref()
        .and_then(|t| images.get(&t.0))
        .map(|img| UVec2::new(img.texture_descriptor.size.width, img.texture_descriptor.size.height))
        .unwrap_or_else(|| window.physical_size());
    if size.x == 0 || size.y == 0 { return; }
    let viewports = split.viewports(size);

    if let Ok((mut cam, _, mut proj)) = gameplay_camera.single_mut() {
        if split.is_split() {
            let vp = &viewports[0];
            cam.viewport = Some(vp.clone());
            cam.order = -10;
            let ratio = vp.physical_size.x as f32 / vp.physical_size.y as f32;
            if ratio.is_finite() && ratio > 0. {
                gameplay_runtime.set_aspect_ratio(ratio);
                if let Projection::Perspective(p) = &mut *proj {
                    p.aspect_ratio = ratio;
                }
            }
        } else {
            cam.viewport = None;
            cam.order = -1;
            let ratio = size.x as f32 / size.y as f32;
            if ratio.is_finite() && ratio > 0. {
                gameplay_runtime.set_aspect_ratio(ratio);
                if let Projection::Perspective(p) = &mut *proj {
                    p.aspect_ratio = ratio;
                }
            }
        }
    }

    for (split_cam, mut cam, mut tf, mut proj) in &mut split_cameras {
        let idx = split_cam.0;
        if idx < split.player_count && idx < viewports.len() {
            cam.is_active = true;
            let vp = &viewports[idx];
            cam.viewport = Some(vp.clone());
            cam.order = -10 + (idx as isize);
            cam.clear_color = ClearColorConfig::Default;
            let ratio = vp.physical_size.x as f32 / vp.physical_size.y as f32;
            if let Some(sim) = sims.players.iter_mut().find(|p| p.player_index == idx) {
                if ratio.is_finite() && ratio > 0. {
                    sim.camera.set_aspect_ratio(ratio);
                }
                let root_mat = crate::animation::native_matrix(sim.skater.animated_skeleton.roots.animation_to_world);
                let skater_tf = Transform::from_matrix(root_mat);
                let fallback_cam = Transform::from_translation(skater_tf.translation - skater_tf.forward() * 3.5 + Vec3::Y * 1.5)
                    .looking_at(skater_tf.translation + Vec3::Y * 0.8, Vec3::Y);

                if let Some(frame) = sim.camera.presentation_frame() {
                    *tf = crate::presentation::camera_transform(frame);
                    if let Projection::Perspective(p) = &mut *proj {
                        p.fov = frame.field_of_view_degrees.to_radians();
                        p.aspect_ratio = ratio;
                    }
                } else {
                    *tf = fallback_cam;
                    if let Projection::Perspective(p) = &mut *proj {
                        p.fov = 65_f32.to_radians();
                        p.aspect_ratio = ratio;
                    }
                }
            }
        } else {
            cam.is_active = false;
        }
    }
}

fn bind_split_characters(
    split: Res<SplitScreen>,
    mut sims: ResMut<SplitScreenSims>,
    skins: Query<(Entity, &SkinnedMesh)>,
    nodes: Query<(&Name, &Transform)>,
    parents: Query<&ChildOf>,
) {
    if !split.is_split() {
        return;
    }
    for sim in &mut sims.players {
        if sim.player_index >= split.player_count || sim.animation.ready {
            continue;
        }
        let names = &sim.skater.animation.evaluator.frames.bone_names;
        if let Ok(anim) = crate::animation::AnimationStatus::for_scene(
            sim.root_entity,
            names,
            &skins,
            &nodes,
            &parents,
        ) {
            sim.animation = anim;
        }
    }
}

fn pose_split_characters(
    split: Res<SplitScreen>,
    mut sims: ResMut<SplitScreenSims>,
    mut roots: Query<(&SplitPlayerRoot, &mut Visibility)>,
    mut transforms: Query<&mut Transform>,
) {
    for (player_root, mut vis) in &mut roots {
        let idx = player_root.0;
        if idx < split.player_count {
            *vis = Visibility::Inherited;
            if let Some(sim) = sims.players.iter_mut().find(|p| p.player_index == idx) {
                let root_mat = crate::animation::native_matrix(sim.skater.animated_skeleton.roots.animation_to_world);
                if let Ok(mut root_tf) = transforms.get_mut(sim.root_entity) {
                    *root_tf = Transform::from_matrix(root_mat);
                }

                if sim.animation.ready {
                    let pose: Vec<_> = sim.skater.render_pose.iter().copied().map(crate::animation::native_matrix).collect();
                    for (joint_entity, local_tf) in sim.animation.pose_transforms(&pose) {
                        if let Ok(mut node) = transforms.get_mut(joint_entity) {
                            *node = local_tf;
                        }
                    }
                }
            }
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn handle_character_swap(
    mut commands: Commands,
    split: Res<SplitScreen>,
    mut sims: ResMut<SplitScreenSims>,
    custom_models: Option<ResMut<crate::custom_models::CustomModels>>,
    manifest: Res<crate::assets::AssetManifest>,
    server: Res<AssetServer>,
    input: Option<Res<crate::input::ControllerInput>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    menu: Option<Res<crate::graphics_menu::Menu>>,
) {
    if !crate::graphics_menu::gameplay_active(menu) || !split.is_split() {
        return;
    }
    let Some(input) = input.as_ref() else { return; };
    let Some(mut custom_models) = custom_models else { return; };
    let entries = custom_models.entries().to_vec();
    let total_options = entries.len() + 1;
    if total_options == 0 {
        return;
    }

    // --- Jogador 1 (Slot P1) ---
    let p1_slot = split.controllers[0];
    let p1_pressed = input.start_button_just_pressed(p1_slot, keys.as_deref());
    if p1_pressed {
        sims.p1_model_index = (sims.p1_model_index + 1) % total_options;
        if sims.p1_model_index == 0 {
            custom_models.request_model(None);
            sims.p1_model_name = "Skatista Padrão".to_string();
            info!("SplitScreen P1 selecionou modelo: Skatista Padrão");
        } else {
            let entry = &entries[sims.p1_model_index - 1];
            custom_models.request_model(Some(entry.id.clone()));
            sims.p1_model_name = entry.name.clone();
            info!("SplitScreen P1 selecionou modelo: {}", entry.name);
        }
    }

    // --- Jogadores Extras (P2, P3, P4) ---
    for sim in &mut sims.players {
        if sim.player_index >= split.player_count {
            continue;
        }
        let slot = split.controllers.get(sim.player_index).copied().unwrap_or(ControllerSlot::Keyboard);
        let pressed = input.start_button_just_pressed(slot, keys.as_deref());
        if pressed {
            sim.model_index = (sim.model_index + 1) % total_options;
            if let Some(old_ent) = sim.character_entity.take() {
                commands.entity(old_ent).despawn();
            }
            let new_scene = if sim.model_index == 0 {
                sim.model_name = "Skatista Padrão".to_string();
                server.load(GltfAssetLabel::Scene(0).from_asset(manifest.0.character_scene.clone()))
            } else {
                let entry = &entries[sim.model_index - 1];
                sim.model_name = entry.name.clone();
                server.load(GltfAssetLabel::Scene(0).from_asset(entry.asset_path("character.glb")))
            };
            let new_ent = commands.spawn(SceneRoot(new_scene)).id();
            commands.entity(sim.root_entity).add_child(new_ent);
            sim.character_entity = Some(new_ent);
            sim.animation = crate::animation::AnimationStatus::default();
            info!("SplitScreen P{} selecionou modelo: {}", sim.player_index + 1, sim.model_name);
        }
    }
}

pub struct SplitScreenPlugin;

impl Plugin for SplitScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SplitScreen>()
            .init_resource::<SplitScreenSims>()
            .add_systems(
                FixedUpdate,
                (sync_split_players, step_split_players)
                    .chain()
                    .in_set(crate::app::SimulationSet::Physics)
                    .after(crate::physics::advance),
            )
            .add_systems(
                Update,
                (handle_character_swap, update_split_cameras, bind_split_characters, pose_split_characters)
                    .chain()
                    .after(crate::camera::present),
            );
    }
}
