//! Native-resolution pause UI over a separately scaled 3D render target.
use crate::difficulty::Difficulty;
use crate::custom_difficulty::{Tuning, OPTIONS};
use bevy::ui::RelativeCursorPosition;
use bevy::{
    camera::RenderTarget,
    image::ImageSampler,
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureFormat},
    },
    window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode},
};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const RESOLUTIONS: &[(u32, u32)] = &[
    (1280, 720),
    (1280, 800),
    (1600, 900),
    (1920, 1080),
    (1920, 1200),
    (2560, 1440),
    (2560, 1600),
    (3840, 2160),
];
const SCALES: &[u32] = &[25, 50, 67, 75, 85, 100];
const DAY_SPEEDS: &[u32] = &[0, 1, 10, 30, 60, 120, 360, 720];
const LIMITS: &[u32] = &[0, 30, 60, 90, 120, 144, 165, 240];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct GraphicsSettings {
    width: u32,
    height: u32,
    scale: u32,
    fps: u32,
    hour: f32,
    day_speed: u32,
    ambient_level: Option<u32>,
    /// On-screen frame-time counter (`frame_timing`); off by default.
    frame_stats: bool,
    /// With the counter on: the small readout (fps, frame time, 1 % low, worst and a tiny spike
    /// graph) instead of the verbose one. Older settings files lack it and stay verbose.
    frame_stats_simple: bool,
}
impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 800,
            scale: 100,
            fps: 0,
            hour: 12.,
            day_speed: 60,
            ambient_level: None,
            frame_stats: false,
            frame_stats_simple: false,
        }
    }
}
impl GraphicsSettings {
    fn validated(mut self) -> Self {
        self.ambient_level = self.ambient_level.map(|level| level.min(100));
        self.hour = if self.hour.is_finite() { self.hour.rem_euclid(24.) } else { 12. };
        if !DAY_SPEEDS.contains(&self.day_speed) { self.day_speed = 60; }
        if !RESOLUTIONS.contains(&(self.width, self.height)) {
            (self.width, self.height) = (1280, 800);
        }
        if !SCALES.contains(&self.scale) {
            self.scale = 100;
        }
        if !LIMITS.contains(&self.fps) {
            self.fps = 0;
        }
        self
    }
    fn internal_size(&self, window: UVec2) -> UVec2 {
        (window * self.scale / 100).max(UVec2::ONE)
    }
}
#[derive(Resource)]
pub(crate) struct Menu {
    pub(crate) open: bool,
    pub(crate) selected: usize,
    settings: GraphicsSettings,
    path: PathBuf,
    difficulty: Difficulty,
    custom: Tuning,
    custom_defaults: Tuning,
    custom_apply: bool,
    custom_dirty: bool,
    status: String,
    maps: Vec<crate::map_library::Entry>,
    selected_map: usize,
    multiplayer: bool,
    browser: bool,
    network_page: u8,
    browser_count: usize,
    daylight: bool,
    pub(crate) section: usize,
    custom_sections: Vec<(String, Vec<(String,String,String)>)>,
    map_detail: bool,
    destinations: Vec<crate::teleport_menu::Destination>,
    pending_travel: Option<(Option<PathBuf>, [[f32; 4]; 4])>,
    pub(crate) split_player_count: usize,
}
impl Menu {
    #[cfg(test)]
    pub(crate) fn advance_day(&mut self, seconds: f32) -> f32 {
        if !self.open && self.settings.day_speed > 0 {
            self.settings.hour = (self.settings.hour + seconds * self.settings.day_speed as f32 / 3600.).rem_euclid(24.);
        }
        self.settings.hour
    }
    /// Whether the frame-time counter is shown (graphics menu row, saved).
    pub(crate) fn frame_stats_visible(&self) -> bool {
        self.settings.frame_stats
    }
    /// The counter is on in its simplified form (graphics menu row, saved).
    pub(crate) fn frame_stats_simple(&self) -> bool {
        self.settings.frame_stats && self.settings.frame_stats_simple
    }
    pub(crate) fn diagnostic_settings(&self) -> String {
        format!("{:?}", self.settings)
    }
    pub(crate) fn transition_finished(&mut self, status: String, resume: bool) {
        self.status = status;
        self.open = !resume;
    }
}
pub(crate) fn gameplay_active(menu: Option<Res<Menu>>) -> bool {
    menu.is_none_or(|m| !m.open)
}

/// Retail "Camera Angle" (Game Settings > Control Settings), in the SKATER section.
const CAMERA_ANGLE_ROW: usize = 5;
const SECTIONS: &[(&str, &str)] = &[
    ("PISTAS", "Escolhe o pico e dropa direto no asfalto."),
    ("SKATISTA", "Ajuste fino de física, truck, lixa e manobras."),
    ("VÍDEO", "Resolução de render, trava de FPS, som e iluminação."),
    ("MULTIPLAYER", "Sessão com amigos na rede ou tela dividida no sofá."),
    ("EXTRAS", "Mods da comunidade, atualizações e modelos externos."),
];
#[derive(Component)] struct MenuTitle;
#[derive(Component)] struct MenuSubtitle;
#[derive(Component)] struct MenuScroll;
impl Menu {
    fn rows(&self) -> Vec<usize> {
        if self.daylight { return (0..4).collect(); }
        if self.multiplayer {
            return if self.browser { std::iter::once(0).chain(1..=self.browser_count.min(5)).chain([6,7,8,10]).collect() } else { match self.network_page {
                1 => vec![3,4,10],
                2 => vec![5,7,10],
                3 => vec![0,1,10],
                4 => (20..27).chain([10]).collect(),
                5 => {
                    let mut r = vec![40];
                    if self.split_player_count >= 2 { r.push(41); }
                    for i in 0..self.split_player_count { r.push(42 + i); }
                    r.push(10);
                    r
                }
                _ => vec![2,6,13,14,15,16],
            }};
        }
        match self.section {
            0 if self.map_detail => {
                let mut rows = vec![50, 51];
                if let Some(path) = self.maps.get(self.selected_map).and_then(|m| m.path.as_deref()) {
                    rows.extend(self.destinations.iter().enumerate().filter(|(_,d)| d.matrix.is_some() && crate::teleport_menu::same_map(path, &d.map)).map(|(i,_)| 1_000_000 + i));
                }
                rows
            }
            0 => (1000..1000 + self.maps.len()).collect(),
            1 if self.difficulty == Difficulty::Custom => std::iter::once(3).chain(300..337).chain([CAMERA_ANGLE_ROW,8,10]).collect(),
            1 => vec![3, CAMERA_ANGLE_ROW, 8, 10],
            2 => vec![0, 1, 2, 13, 16, 17, 18, FRAME_STATS_ROW],
            4 => vec![7, 11, 14, 19],
            i if i >= SECTIONS.len() => self.custom_sections.get(i-SECTIONS.len()).map_or(Vec::new(), |(_,entries)| (200..200+entries.len()).collect()),
            _ => Vec::new(),
        }
    }
    fn select_section(&mut self, section: usize) {
        self.section = section;
        self.map_detail = false;
        self.multiplayer = section == 3;
        self.browser = false;
        self.network_page = 0;
        self.daylight = false;
        self.selected = self.rows().first().copied().unwrap_or(100 + section);
        self.status.clear();
    }
}

#[derive(Resource)]
pub(crate) struct SceneTarget(pub(crate) Handle<Image>);
#[derive(Resource)]
struct FramePacer(Instant);
#[derive(Component)]
struct MenuRoot;
#[derive(Component)]
pub(crate) struct MenuLayoutRoot;
#[derive(Component)]
pub(crate) struct MenuRow(usize);
#[derive(Component)]
struct MenuLabel(usize);
#[derive(Component)]
struct StatusLabel;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct MenuInput;

/// The presentation camera must exist before overlays select their UI target.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PresentationSetup;

pub(crate) struct GraphicsMenuPlugin;
impl Plugin for GraphicsMenuPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(FramePacer(Instant::now()))
            .add_systems(PostStartup, setup.in_set(PresentationSetup))
            .add_systems(PreUpdate, (refresh_sections, interact, apply_custom_difficulty).chain().in_set(MenuInput).after(bevy::input::InputSystems))
            .add_systems(PreUpdate, finish_menu_travel.after(crate::map_transition::MapTransitionSet).before(crate::input::poll_controllers))
            .add_systems(PreUpdate, toggle_fullscreen.after(bevy::input::InputSystems))
            .add_systems(Update, preview_menu.before(labels))
            .add_systems(Update, custom_sliders.before(labels))
            .add_systems(Update, (crate::map_render::advance_day, apply, labels, scroll_menu, resize_menu).chain())
            .add_systems(PostUpdate, crate::map_render::position_celestial_bodies.before(bevy::transform::TransformSystems::Propagate))
            .add_systems(Last, pace);
    }
}
fn setup(
    mut commands: Commands,
    config: Res<crate::config::Config>,
    mut images: ResMut<Assets<Image>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    cameras: Query<Entity, With<Camera3d>>,
    mut time: ResMut<Time<Virtual>>,
) {
    let path = config
        .asset_root
        .parent()
        .unwrap_or(&config.asset_root)
        .join("settings/graphics.json");
    let settings = match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice::<GraphicsSettings>(&bytes).unwrap_or_else(|e| {
            warn!("Graphics settings: {e}");
            GraphicsSettings::default()
        }),
        Err(_) => GraphicsSettings::default(),
    }
    .validated();
    window
        .resolution
        .set_physical_resolution(settings.width, settings.height);
    window.present_mode = PresentMode::AutoNoVsync;
    let size = settings.internal_size(window.physical_size());
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    image.sampler = ImageSampler::linear();
    let target = images.add(image);
    for camera in &cameras {
        commands.entity(camera).insert((
            RenderTarget::Image(target.clone().into()),
            // Fixed policy, not a setting: see `render_capacity`.
            Msaa::Off,
        ));
        // Render the world before the presentation camera consumes its image.
        commands.entity(camera).insert(Camera {
            order: -1,
            ..default()
        });
    }
    let output = commands
        .spawn((Camera2d, Msaa::Off, IsDefaultUiCamera))
        .id();
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            position_type: PositionType::Absolute,
            ..default()
        },
        ImageNode::new(target.clone()),
        UiTargetCamera(output),
    ));
    let data = skate_data::collections::Collections::load(&config.asset_root).expect("validated startup collections");
    let custom_defaults = Tuning::defaults(&data).expect("validated Easy difficulty");
    let custom = Tuning::load(&config.asset_root, &data).expect("validated Custom difficulty");
    let maps = crate::map_library::discover(&config.asset_root);
    let destinations = crate::teleport_menu::load(&config.asset_root).unwrap_or_else(|e| { warn!("Map destinations: {e}"); Vec::new() });
    commands.spawn((MenuRoot, MenuLayoutRoot, UiTargetCamera(output), GlobalZIndex(10), Node {
        display: Display::None, width:percent(100), height:percent(100), align_items:AlignItems::Center,
        justify_content:JustifyContent::Center, position_type:PositionType::Absolute, ..default()
    }, BackgroundColor(Color::srgba(0.012,0.016,0.022,0.85)))).with_children(|root| {
        root.spawn((Node { width:px(1180), height:px(700), flex_shrink:0., padding:UiRect::all(px(24)), column_gap:px(28), border:UiRect::all(px(2)), border_radius:BorderRadius::all(px(8)), ..default() },
            BackgroundColor(Color::srgba(0.024,0.034,0.046,0.95)),
            BorderColor::all(Color::srgba(0.0,0.92,1.0,0.35)))).with_children(|panel| {
            panel.spawn(Node { width:px(220), flex_shrink:0., flex_direction:FlexDirection::Column, row_gap:px(8), overflow:Overflow::scroll_y(), ..default() }).with_children(|rail| {
                rail.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(3),
                        padding: UiRect::all(px(10)),
                        margin: UiRect::bottom(px(6)),
                        border_radius: BorderRadius::all(px(6)),
                        border: UiRect::all(px(1)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.03,0.07,0.10,0.92)),
                    BorderColor::all(Color::srgba(0.78,0.96,0.3,0.5)),
                )).with_children(|brand| {
                    brand.spawn((Text::new("Junio's Skate"),TextFont {font_size:24.,..default()},TextColor(Color::srgb(0.78,0.96,0.3))));
                    brand.spawn((Text::new("// ARCADE SESSION MOD //"),TextFont {font_size:9.5,..default()},TextColor(Color::srgb(0.0,0.88,1.0))));
                });
                rail.spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: px(6),
                        margin: UiRect::bottom(px(8)),
                        padding: UiRect::axes(px(8), px(3)),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.0,0.88,1.0,0.08)),
                )).with_children(|tag| {
                    tag.spawn((
                        Node { width: px(6), height: px(6), border_radius: BorderRadius::all(px(3)), ..default() },
                        BackgroundColor(Color::srgb(0.78,0.96,0.3)),
                    ));
                    tag.spawn((
                        Text::new("SESSAO PRONTA"),
                        TextFont { font_size: 10., ..default() },
                        TextColor(Color::srgb(0.75,0.92,0.96)),
                    ));
                });
                for i in 0..SECTIONS.len()+8 {
                    rail.spawn((Button,MenuRow(100+i),Node {width:percent(100),min_height:px(42),padding:UiRect::axes(px(10),px(8)),align_items:AlignItems::Center,border_radius:BorderRadius::all(px(4)),..default()},BackgroundColor(Color::NONE)))
                        .with_child((MenuLabel(100+i),Text::new(""),TextFont {font_size:15.,..default()},TextColor(Color::WHITE)));
                }
                rail.spawn((Text::new("ESC / START: VOLTAR"),TextFont {font_size:12.,..default()},TextColor(Color::srgb(0.65,0.72,0.72)),Node {margin:UiRect::top(px(16)),..default()}));
            });
            // Electric cyan energy beam divider
            panel.spawn((Node {width:px(2),height:percent(100),flex_shrink:0.,..default()},BackgroundColor(Color::srgba(0.0,0.92,1.0,0.45))));
            panel.spawn(Node {flex_grow:1.,min_width:px(0),flex_direction:FlexDirection::Column,row_gap:px(12),..default()}).with_children(|body| {
                body.spawn((Text::new("PISTAS"),MenuTitle,TextFont {font_size:34.,..default()},TextColor(Color::WHITE)));
                body.spawn((Text::new(""),MenuSubtitle,TextFont {font_size:15.,..default()},TextColor(Color::srgb(0.0,0.88,1.0))));
                body.spawn((Node {height:px(3),width:px(100),margin:UiRect::bottom(px(8)),..default()},BackgroundColor(Color::srgb(0.78,0.96,0.3))));
                body.spawn((MenuScroll,ScrollPosition::default(),Node {flex_grow:1.,min_height:px(0),overflow:Overflow::scroll_y(),flex_direction:FlexDirection::Column,row_gap:px(8),..default()})).with_children(|list| {
                    for i in (0..4).chain(300..337).chain(4..10).chain(11..20).chain(20..27).chain(40..47).chain([10, FRAME_STATS_ROW]).chain(200..264).chain([50,51]).chain(1000..1000+maps.len()).chain(1_000_000..1_000_000+destinations.len()) {
                        list.spawn((Button,MenuRow(i),Node {flex_direction:if (300..335).contains(&i) {FlexDirection::Column} else {FlexDirection::Row},width:percent(100),min_height:px(56),flex_shrink:0.,padding:UiRect::axes(px(18),px(12)),align_items:AlignItems::Center,border_radius:BorderRadius::all(px(4)),..default()},BackgroundColor(Color::srgba(0.05,0.065,0.075,0.75))))
                            .with_children(|row| {
                                row.spawn((MenuLabel(i),Text::new(""),TextFont {font_size:18.,..default()},TextColor(Color::WHITE)));
                                if (300..335).contains(&i) && !OPTIONS[i-300].boolean {
                                    row.spawn((CustomTrack(i-300),RelativeCursorPosition::default(),Node {width:percent(100),height:px(14),margin:UiRect::top(px(8)),..default()},BackgroundColor(Color::srgb(0.12,0.16,0.18))))
                                        .with_child((CustomFill(i-300),Node {width:percent(0),height:percent(100),..default()},BackgroundColor(Color::srgb(0.0,0.92,1.0))));
                                }
                            });
                    }
                });
                body.spawn((StatusLabel,Text::new(""),TextFont {font_size:13.,..default()},TextColor(Color::srgb(0.78,0.96,0.3))));
                body.spawn((Text::new("Navegar: Cima/Baixo ou W/S  |  Ajustar: Esq/Dir ou A/D  |  Confirmar: Enter ou Botao A  |  Abas: Tab  |  Sair: ESC\nAjustes manuais pedem 'Salvar'. O resto grava direto no arquivo."),TextFont {font_size:11.5,..default()},TextColor(Color::srgb(0.55,0.65,0.68))));
            });
        });
    });
    commands.insert_resource(SceneTarget(target));
    let selected_map = maps.iter().position(|m| m.path.as_ref() == config.map_path.as_ref()).unwrap_or(0);
    if config.start_paused { time.pause(); }
    commands.insert_resource(Menu {
        open: config.start_paused,
        selected: 1000,
        settings,
        path,
        difficulty: config.difficulty,
        custom, custom_defaults, custom_apply:false, custom_dirty:false,
        status: String::new(),
        maps,
        selected_map,
        multiplayer: false,
        browser: false, network_page: 0, browser_count: 0,
        daylight: false, section: 0, custom_sections: Vec::new(), map_detail: false, destinations, pending_travel: None,
        split_player_count: 1,
    });
}
/// GRAPHICS-section rows for the game_audio volume settings.
const FRAME_STATS_ROW: usize = 28;
const AUDIO_ROWS: std::ops::Range<usize> = 16..19;
fn audio_row(row: usize) -> crate::game_audio::AudioRow {
    use crate::game_audio::AudioRow;
    match row { 16 => AudioRow::Master, 17 => AudioRow::Ambience, _ => AudioRow::Effects }
}
fn cycle<T: PartialEq + Copy>(values: &[T], value: T, direction: i32) -> T {
    let index = values.iter().position(|x| *x == value).unwrap_or(0) as i32;
    values[(index + direction).rem_euclid(values.len() as i32) as usize]
}
fn refresh_sections(mods: Res<crate::modding::Mods>, mut menu: ResMut<Menu>) {
    let mut groups = std::collections::BTreeMap::<String,Vec<(String,String,String)>>::new();
    for ((owner,key),definition) in &mods.custom_menus {
        if let Some(section)=&definition.section {
            groups.entry(section.clone()).or_default().push((owner.clone(),key.clone(),definition.title.clone()));
        }
    }
    let selected=menu.custom_sections.get(menu.section.saturating_sub(SECTIONS.len())).filter(|_|menu.section>=SECTIONS.len()).map(|(name,_)|name.clone());
    menu.custom_sections=groups.into_iter().collect();
    if let Some(name)=selected {
        if let Some(i)=menu.custom_sections.iter().position(|(n,_)|n==&name) {menu.section=SECTIONS.len()+i;} else {menu.select_section(0);}
    }
}

pub(crate) fn interact(
    mut config: ResMut<crate::config::Config>,
    mut transition: ResMut<crate::map_transition::MapTransition>,
    (mut customiser, mut custom_models, nav): (
        ResMut<crate::customiser::Customiser>,
        ResMut<crate::custom_models::CustomModels>,
        Res<crate::customiser::Navigation>,
    ),
    mut physics: ResMut<crate::physics::GamePhysics>,
    keys: Res<ButtonInput<KeyCode>>,
    mut menu: ResMut<Menu>,
    mut time: ResMut<Time<Virtual>>,
    buttons: Query<(&Interaction, &MenuRow), Changed<Interaction>>,
    mut exit: MessageWriter<AppExit>,
    mut net: ResMut<crate::multiplayer::Multiplayer>,
    mut typing: MessageReader<bevy::input::keyboard::KeyboardInput>,
    (mut updater, mut audio, mut camera_angle): (ResMut<crate::updater::Updater>, ResMut<crate::game_audio::AudioSettings>, ResMut<crate::camera::CameraAngleSettings>),
    travel: Res<crate::teleport_menu::Travel>,
    mut mods: ResMut<crate::modding::ModMenu>,
    (mut split, controller_input): (ResMut<crate::splitscreen::SplitScreen>, Option<Res<crate::input::ControllerInput>>),
) {
    if transition.busy() {
        menu.open = true;
        time.pause();
        return;
    }
    if travel.open || travel.closed_this_frame || customiser.open || custom_models.open || mods.open {
        return;
    }
    let pause_toggle = keys.just_pressed(KeyCode::Escape)
        || nav.pressed & 0x20 != 0
        || (!split.is_split() && nav.pressed & 0x10 != 0)
        || (menu.open && nav.pressed & 0x10 != 0)
        || (menu.open && nav.pressed & 0x2000 != 0);
    if pause_toggle {
        if menu.open && menu.multiplayer && (menu.browser || menu.network_page != 0) {
            menu.browser = false;
            if menu.network_page==1 {menu.browser=true;menu.network_page=0;menu.selected=8;}
            else if menu.network_page==5 {menu.network_page = 0; menu.selected = 16;}
            else {let from_debug=menu.network_page==4;menu.network_page = 0; menu.selected = if from_debug {15} else {2};}
        } else if menu.open && menu.map_detail {
            menu.map_detail = false;
            menu.selected = 1000 + menu.selected_map;
        } else { menu.open = !menu.open; }
    }
    let mut action = None;
    for event in typing.read() {
        if !menu.open
            || !menu.multiplayer
            || menu.browser
            || !matches!(menu.selected, 3 | 7)
            || !event.state.is_pressed()
        {
            continue;
        }
        if menu.selected == 7 {
            let mut name = net.player_name.clone();
            if event.key_code == KeyCode::Backspace { name.pop(); }
            if let Some(text) = &event.text {
                for ch in text.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_')) {
                    if name.chars().count() < 16 { name.push(ch); }
                }
            }
            if name != net.player_name { net.set_player_name(name); }
            continue;
        }
        if event.key_code == KeyCode::Backspace {
            net.join_code.pop();
        }
        if let Some(text) = &event.text {
            for ch in text.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_')) {
                if net.join_code.len() < 40 {
                    net.join_code.push(ch);
                }
            }
        }
    }
    if menu.open {
        menu.browser_count = net.browser_rows.len();
        if keys.just_pressed(KeyCode::Tab) {
            let direction = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) { SECTIONS.len()+menu.custom_sections.len()-1 } else { 1 };
            let section = (menu.section + direction) % (SECTIONS.len()+menu.custom_sections.len());
            menu.select_section(section);
        }
        let mut visible = menu.rows();
        visible.extend(100..100 + SECTIONS.len()+menu.custom_sections.len());
        let index = visible.iter().position(|r| *r == menu.selected).unwrap_or(0);
        let rows = visible.len();
        let is_typing = menu.multiplayer && !menu.browser && matches!(menu.selected, 3 | 7);
        let up = keys.just_pressed(KeyCode::ArrowUp) || (!is_typing && keys.just_pressed(KeyCode::KeyW)) || nav.pressed & 1 != 0;
        let down = keys.just_pressed(KeyCode::ArrowDown) || (!is_typing && keys.just_pressed(KeyCode::KeyS)) || nav.pressed & 2 != 0;
        if up {
            menu.selected = visible[(index + rows - 1) % rows];
        }
        if down {
            menu.selected = visible[(index + 1) % rows];
        }
        let adjustable = (menu.section == 1 && menu.difficulty == Difficulty::Custom && (300..335).contains(&menu.selected))
            || (menu.daylight && menu.selected < 3)
            || (!menu.multiplayer && !menu.daylight && (menu.selected < 4 || AUDIO_ROWS.contains(&menu.selected) || menu.selected == FRAME_STATS_ROW))
            || (!menu.multiplayer && !menu.daylight && menu.section == 1 && menu.selected == CAMERA_ANGLE_ROW)
            || (menu.multiplayer && menu.network_page == 5 && (40..46).contains(&menu.selected));
        let left = keys.just_pressed(KeyCode::ArrowLeft) || (!is_typing && keys.just_pressed(KeyCode::KeyA)) || nav.pressed & 4 != 0;
        let right = keys.just_pressed(KeyCode::ArrowRight) || (!is_typing && keys.just_pressed(KeyCode::KeyD)) || nav.pressed & 8 != 0;
        if adjustable && left {
            action = Some((menu.selected, -1));
        }
        if (adjustable && right)
            || (keys.just_pressed(KeyCode::Enter)
                && !keys.pressed(KeyCode::AltLeft)
                && !keys.pressed(KeyCode::AltRight))
            || nav.pressed & 0x1000 != 0
        {
            action = Some((menu.selected, 1));
        }
        for (interaction, row) in &buttons {
            if *interaction == Interaction::Pressed && visible.contains(&row.0) {
                menu.selected = row.0;
                action = Some((row.0, 1));
            }
        }
    }
    if let Some((row, _)) = action {
        if (100..100 + SECTIONS.len()+menu.custom_sections.len()).contains(&row) {
            menu.select_section(row - 100);
            action = None;
        } else if (200..264).contains(&row) {
            if let Some((_,entries))=menu.custom_sections.get(menu.section.saturating_sub(SECTIONS.len())) {
                if let Some((owner,key,_))=entries.get(row-200) {mods.open_registered(owner.clone(),key.clone());}
            }
            action=None;
        } else if row == 50 {
            menu.map_detail = false;
            menu.selected = 1000 + menu.selected_map;
            menu.status.clear();
            action = None;
        } else if row == 51 || row >= 1_000_000 {
            if let Some(entry) = menu.maps.get(menu.selected_map).cloned() {
                let matrix = row.checked_sub(1_000_000).and_then(|i| menu.destinations.get(i)).and_then(|d| d.matrix);
                if net.active() && entry.path != config.map_path {
                    menu.status = "Sai do multiplayer antes de trocar de pista.".into();
                } else if let Some(matrix) = matrix {
                    menu.pending_travel = Some((entry.path.clone(), matrix));
                    if entry.path != config.map_path { transition.request(entry); }
                    menu.status = "Teleportando pro spot...".into();
                } else if row == 51 {
                    if net.active() { menu.status = "Sai do multiplayer antes de recarregar a pista.".into(); }
                    else { transition.request(entry); menu.status = "Carregando pista...".into(); }
                }
            }
            action = None;
        } else if row >= 1000 {
            menu.selected_map = row - 1000;
            menu.map_detail = true;
            menu.selected = 51;
            menu.status.clear();
            action = None;
        }
    }

    if let Some((row, direction)) = action {
        let day_action = menu.daylight;
        if menu.daylight {
            match row {
                0 => menu.settings.hour = ((menu.settings.hour * 4.).round() + direction as f32).rem_euclid(96.) / 4.,
                1 => menu.settings.day_speed = cycle(DAY_SPEEDS, menu.settings.day_speed, direction),
                2 => {
                    // Auto, 0%, 5%, ... 100%, then Auto again.
                    let index = menu.settings.ambient_level.map_or(0, |level| level as i32 / 5 + 1);
                    let next = (index + direction).rem_euclid(22);
                    menu.settings.ambient_level = if next == 0 { None } else { Some((next as u32 - 1) * 5) };
                }
                _ => { menu.daylight = false; menu.selected = 13; }
            }
        } else if menu.browser {
            match row {
                0 => net.browse(0),
                1..=5 => net.join_row(row - 1),
                6 => {
                    let page = net.browser_page.saturating_sub(1);
                    net.browse(page);
                }
                7 => {
                    let page = net.browser_page + 1;
                    if page * 5 < net.browser_total {
                        net.browse(page);
                    }
                }
                8 => { menu.browser=false;menu.network_page=1;menu.selected=3; },
                9 => {
                    exit.write(AppExit::Success);
                }
                10 => {
                    menu.browser = false;
                    menu.selected = 6;
                }
                _ => {}
            }
        } else if menu.multiplayer {
            match row {
                0 => net.local(true),
                1 => net.local(false),
                2 => net.steam(true),
                3 => {}
                4 => net.steam(false),
                5 => net.leave(),
                6 => {
                    net.browse(0);
                    menu.browser = true;
                    menu.selected = 0;
                }
                12 => { menu.browser=false;menu.network_page=1;menu.selected=3; },
                8 => menu.open = false,
                9 => {
                    exit.write(AppExit::Success);
                }
                10 => {
                    if menu.network_page==1 {menu.browser=true;menu.network_page=0;menu.selected=8;}
                    else if menu.network_page==5 {menu.network_page = 0; menu.selected = 16;}
                    else {let from_debug=menu.network_page==4;menu.network_page = 0; menu.selected = if from_debug {15} else {2};}
                }
                13 => { menu.network_page = 2; menu.selected = 7; }
                14 => { menu.network_page = 3; menu.selected = 0; }
                15 => { menu.network_page = 4; menu.selected = 20; }
                16 => { menu.network_page = 5; menu.selected = 40; }
                40 => {
                    let next = if direction == 0 {
                        if split.player_count >= 4 { 1 } else { split.player_count + 1 }
                    } else {
                        (split.player_count as i32 + direction).clamp(1, 4) as usize
                    };
                    split.player_count = next;
                    menu.split_player_count = next;
                }
                41 => {
                    split.horizontal_split_2p = !split.horizontal_split_2p;
                }
                42 => {
                    split.controllers[0] = split.controllers[0].cycle_available(direction, controller_input.as_deref());
                }
                43 => {
                    split.controllers[1] = split.controllers[1].cycle_available(direction, controller_input.as_deref());
                }
                44 => {
                    split.controllers[2] = split.controllers[2].cycle_available(direction, controller_input.as_deref());
                }
                45 => {
                    split.controllers[3] = split.controllers[3].cycle_available(direction, controller_input.as_deref());
                }
                _ => {}
            }
        } else {
            match row {
                300..=334 => { menu.custom.adjust(row-300,direction); menu.custom_dirty=true; },
                335 => menu.custom_apply=true,
                336 => { menu.custom=menu.custom_defaults.clone(); menu.custom_dirty=true; menu.status="Valores padrao restaurados. Clica em 'Salvar e aplicar' para gravar.".into(); },
                0 => {
                    let size = cycle(
                        RESOLUTIONS,
                        (menu.settings.width, menu.settings.height),
                        direction,
                    );
                    (menu.settings.width, menu.settings.height) = size;
                }
                1 => menu.settings.scale = cycle(SCALES, menu.settings.scale, direction),
                2 => menu.settings.fps = cycle(LIMITS, menu.settings.fps, direction),
                3 => {
                    menu.difficulty = cycle(&Difficulty::ALL, menu.difficulty, direction);
                    physics.set_difficulty(menu.difficulty);
                    config.difficulty = menu.difficulty;
                    menu.status = match menu.difficulty.save(&config.asset_root) {
                        Ok(()) => "Dificuldade salva no disco.".into(),
                        Err(e) => format!("Aplicado, mas nao conseguiu salvar: {e}"),
                    };
                }
                CAMERA_ANGLE_ROW => {
                    camera_angle.selected = cycle(&crate::camera::CameraAngle::ALL, camera_angle.selected, direction);
                    menu.status = match camera_angle.save() {
                        Ok(()) if camera_angle.forced_by().is_some() => format!(
                            "Camera angle saved. Mod {} is forcing the camera right now.",
                            camera_angle.forced_by().unwrap_or_default()),
                        Ok(()) => "Camera angle saved".into(),
                        Err(e) => format!("Applied, but could not save: {e}"),
                    };
                }
                6 => menu.open = false,
                7 => {
                    exit.write(AppExit::Success);
                }
                8 => { custom_models.request_stock(); customiser.begin(); },
                9 => {
                    menu.multiplayer = true;
                    menu.selected = 0;
                }
                10 => custom_models.begin(),
                11 => menu.status = updater.open(false),
                12 => {
                    menu.select_section(0);
                    menu.selected_map = menu.maps.iter().position(|m| m.path == config.map_path).unwrap_or(0);
                    menu.map_detail = true;
                    menu.selected = 51;
                },
                13 => { menu.daylight = true; menu.selected = 0; menu.status = "Ajusta horario, velocidade do dia e luz ambiente para pistas customizadas.".into(); },
                14 => mods.begin(),
                16..=18 => menu.status = audio.adjust(audio_row(row), direction),
                FRAME_STATS_ROW => {
                    // Off, Simple, Verbose (the original readout).
                    let modes = [(false, false), (true, true), (true, false)];
                    let s = &mut menu.settings;
                    let now = if s.frame_stats { (true, s.frame_stats_simple) } else { (false, false) };
                    (s.frame_stats, s.frame_stats_simple) = cycle(&modes, now, direction);
                }
                _ => {}
            }
        }
        if ((row < 3 || row == FRAME_STATS_ROW) && !menu.multiplayer && !menu.daylight && !day_action) || (day_action && row < 3) {
            let save = (|| -> Result<(), String> {
                std::fs::create_dir_all(menu.path.parent().unwrap()).map_err(|e| e.to_string())?;
                std::fs::write(
                    &menu.path,
                    serde_json::to_vec_pretty(&menu.settings).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())
            })();
            menu.status = match save {
                Ok(()) => "Configuracao salva.".into(),
                Err(e) => format!("Nao deu pra salvar: {e}"),
            };
        }
    }
    if menu.open && !net.active() {
        time.pause();
    } else {
        time.unpause();
    }
}
/// Read-only troubleshooting row: who is in each controller slot.
fn controller_label(input: &crate::input::ControllerInput) -> String {
    let rows: Vec<String> = input.kinds.iter().enumerate()
        .filter_map(|(slot, kind)| kind.as_deref().map(|kind| format!("{slot}: {}", kind.summary())))
        .collect();
    if rows.is_empty() {
        "Controller            none connected".into()
    } else {
        format!("Controller            {}", rows.join("\n                      "))
    }
}

fn toggle_fullscreen(
    keys: Res<ButtonInput<KeyCode>>,
    menu: Res<Menu>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if !alt || !keys.just_pressed(KeyCode::Enter) {
        return;
    }
    match window.mode {
        WindowMode::Windowed => {
            window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Primary);
        }
        WindowMode::BorderlessFullscreen(_) | WindowMode::Fullscreen(_, _) => {
            window.mode = WindowMode::Windowed;
            window
                .resolution
                .set_physical_resolution(menu.settings.width, menu.settings.height);
        }
    }
}
fn apply(
    menu: Res<Menu>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    target: Res<SceneTarget>,
    mut images: ResMut<Assets<Image>>,
    mut previous: Local<Option<GraphicsSettings>>,
) {
    if window.mode == WindowMode::Windowed
        && previous
            .as_ref()
            .is_none_or(|p| p.width != menu.settings.width || p.height != menu.settings.height)
    {
        window
            .resolution
            .set_physical_resolution(menu.settings.width, menu.settings.height);
    }
    let size = menu.settings.internal_size(window.physical_size());
    if let Some(image) = images.get(&target.0) {
        if image.size() != size {
            images.get_mut(&target.0).unwrap().resize(Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            });
        }
    }
    *previous = Some(menu.settings.clone());
}
fn labels(
    menu: Res<Menu>,
    transition: Res<crate::map_transition::MapTransition>,
    time: Res<Time<Real>>,
    customiser: Res<crate::customiser::Customiser>,
    custom_models: Res<crate::custom_models::CustomModels>,
    travel: Res<crate::teleport_menu::Travel>,
    mods: Res<crate::modding::ModMenu>,
    net: Res<crate::multiplayer::Multiplayer>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut root: Single<&mut Node, With<MenuRoot>>,
    mut labels: Query<(&MenuLabel, &mut Text), (Without<StatusLabel>, Without<MenuTitle>, Without<MenuSubtitle>)>,
    mut headings: Query<(&mut Text, Has<MenuTitle>), (Or<(With<MenuTitle>, With<MenuSubtitle>)>, Without<StatusLabel>)>,
    mut status: Single<&mut Text, With<StatusLabel>>,
    debug: (Res<crate::modding::Mods>, Res<crate::physics::GamePhysics>, Res<crate::multiplayer::appearance::Appearances>, Res<crate::input::ControllerInput>),
    (audio, camera_angle, split): (Option<Res<crate::game_audio::AudioSettings>>, Res<crate::camera::CameraAngleSettings>, Res<crate::splitscreen::SplitScreen>),
    mut buttons: Query<(&MenuRow, &Interaction, &mut BackgroundColor, &mut Node), Without<MenuRoot>>,
) {
    root.display = if menu.open && !travel.open && !customiser.open && !custom_models.open && !mods.open {
        Display::Flex
    } else {
        Display::None
    };
    if !menu.open {
        return;
    }
    for (mut text, title) in &mut headings {
        **text = if menu.map_detail {
            if title { menu.maps.get(menu.selected_map).map_or("PISTA", |m| m.label.as_str()) }
            else { "Escolhe um spot de teleporte ou cai direto do spawn padrao." }
        } else if menu.daylight {
            if title { "HORARIO E LUZ AMBIENTE" } else { "Ajuste do sol e iluminacao nas pistas customizadas." }
        } else if menu.browser {
            if title { "BUSCAR SESSAO" } else { "Salas ativas na rede. Clica para entrar no pico." }
        } else if menu.multiplayer && menu.network_page != 0 {
            match (menu.network_page, title) {
                (1,true) => "ENTRAR POR CODIGO", (1,false) => "Digita o IP:PORTA ou codigo da sala e clica em Conectar.",
                (2,true) => "PERFIL DO SKATISTA", (2,false) => "Muda seu apelido na rede ou desconecta da sala atual.",
                (4,true) => "DIAGNOSTICO DE REDE", (4,false) => "Ping, pacotes e conexoes em tempo real.",
                (3,true) => "CONEXAO DIRETA // LAN", (3,false) => "Abre ou conecta em uma sala local via IP direto.",
                (5,true) => "TELA DIVIDIDA // SPLITSCREEN", (5,false) => "Ate 4 jogadores no mesmo PC com fisica e camera independentes.",
                _ => "MULTIPLAYER",
            }
        } else if title { SECTIONS.get(menu.section).map_or_else(||menu.custom_sections.get(menu.section-SECTIONS.len()).map_or("",|(n,_)|n.as_str()),|s|s.0) } else { SECTIONS.get(menu.section).map_or("Escolhe uma opcao no menu.",|s|s.1) }.into();
    }
    let mut debug_rows = Vec::new();
    if menu.multiplayer && menu.network_page == 4 {
        debug_rows.extend(net.debug_sections());
        debug_rows.push(format!("PERSONAGENS E COLISOES\n{} {}\nContatos de players: {} | Rede ativa: {}",
            debug.2.progress, debug.2.status, debug.1.network_contacts, debug.1.network_active));
        debug_rows.extend(debug.0.multiplayer_debug_sections());
    }
    let s = &menu.settings;
    let size = s.internal_size(window.physical_size());
    for (label, mut text) in &mut labels {
        **text = if (100..113).contains(&label.0) {
            let i=label.0-100;
            let name=SECTIONS.get(i).map(|s|s.0).or_else(||menu.custom_sections.get(i.saturating_sub(SECTIONS.len())).map(|(n,_)|n.as_str())).unwrap_or("");
            let marker = if i == menu.section { ">> " } else { "   " };
            format!("{}{:02}   {}", marker, i+1, name)
        } else if (200..264).contains(&label.0) {
            menu.custom_sections.get(menu.section.saturating_sub(SECTIONS.len())).and_then(|(_,e)|e.get(label.0-200)).map(|(_,_,t)|t.clone()).unwrap_or_default()
        } else if label.0 >= 1_000_000 {
            menu.destinations.get(label.0 - 1_000_000).map(|d| d.name.clone()).unwrap_or_default()
        } else if label.0 == 50 { "<  Voltar para todas as pistas".into()
        } else if label.0 == 51 { "Drop padrao da pista".into()
        } else if label.0 >= 1000 {
            menu.maps.get(label.0 - 1000).map(|entry| format!("{}    //    DROPAR", entry.label)).unwrap_or_default()
        } else if menu.multiplayer && menu.network_page == 4 && (20..27).contains(&label.0) {
            debug_rows.get(label.0 - 20).cloned().unwrap_or_default()
        } else if menu.daylight {
            match label.0 {
                0 => { let minutes = (s.hour * 60.).floor() as u32 % 1440; format!("Horario do dia            {:02}:{:02}", minutes / 60, minutes % 60) },
                1 => if s.day_speed == 0 { "Velocidade do ciclo       Parado".into() } else { format!("Velocidade do ciclo       {}x ({} min/dia)", s.day_speed, 1440 / s.day_speed) },
                2 => match s.ambient_level {
                    Some(level) => format!("Luz ambiente              {level}%"),
                    None => "Luz ambiente              Automatica (sol/noite)".into(),
                },
                3 => "<  Voltar para Video".into(),
                _ => String::new(),
            }
        } else if menu.browser {
            match label.0 {
                0 => "Atualizar lista de salas".into(),
                1..=5 => net
                    .browser_rows
                    .get(label.0 - 1)
                    .map(|r| {
                        format!(
                            "{} | {}/{} jog. | #{}{}",
                            r.map,
                            r.players,
                            r.capacity,
                            r.id % 100000,
                            if r.compatible {
                                ""
                            } else {
                                " | Versao incompativel"
                            }
                        )
                    })
                    .unwrap_or_else(|| "--".into()),
                6 => "< Pagina anterior".into(),
                7 => "Proxima pagina >".into(),
                8 => "Conectar com codigo".into(),
                9 => "Fechar o jogo".into(),
                _ => "<  Voltar para Multiplayer".into(),
            }
        } else if menu.multiplayer {
            match label.0 {
                0 => "Hospedar sala local (Porta 31030)".into(),
                1 => "Entrar em sala local (127.0.0.1)".into(),
                2 => "Criar sessao online".into(),
                3 => format!(
                    "Codigo ou IP da sala: {}{}",
                    net.join_code,
                    if menu.selected == 3 { "_" } else { "" }
                ),
                4 => "Conectar na sessao".into(),
                5 => "Desconectar do multiplayer".into(),
                6 => "Procurar salas publicas".into(),
                7 => format!("Seu apelido: {}{}", net.player_name, if menu.selected == 7 { "_" } else { "" }),
                12 => "Conectar com codigo".into(),
                8 => "Continuar jogando".into(),
                9 => "Fechar o jogo".into(),
                13 => "Perfil do jogador & sessao".into(),
                14 => "Conexao direta / Rede local".into(),
                15 => "Diagnostico de rede".into(),
                16 => format!("Tela dividida (Splitscreen local)        [{}]", match split.player_count {
                    1 => "Desativado",
                    2 => "2 Jogadores",
                    3 => "3 Jogadores",
                    4 => "4 Jogadores",
                    _ => "Ativo",
                }),
                40 => format!("Jogadores ativos na tela        {}", match split.player_count {
                    1 => "1 (Solo / Desativado)".to_string(),
                    n => format!("{n} Jogadores"),
                }),
                41 => format!("Divisao 2 Jogadores             {}", if split.horizontal_split_2p { "Horizontal (Cima / Baixo)" } else { "Vertical (Lado a Lado)" }),
                42 => format!("Controle Jogador 1 (Tela 1)     {}", split.controllers[0].label_with_input(Some(&*debug.3))),
                43 => format!("Controle Jogador 2 (Tela 2)     {}", split.controllers[1].label_with_input(Some(&*debug.3))),
                44 => format!("Controle Jogador 3 (Tela 3)     {}", split.controllers[2].label_with_input(Some(&*debug.3))),
                45 => format!("Controle Jogador 4 (Tela 4)     {}", split.controllers[3].label_with_input(Some(&*debug.3))),
                _ => "<  Voltar para Multiplayer".into(),
            }
        } else {
            match label.0 {
                0 => format!("Resolucao da tela         {} x {}", s.width, s.height),
                1 => format!(
                    "Escala interna de render  {}%  ({} x {})",
                    s.scale, size.x, size.y
                ),
                2 => format!(
                    "Limite de FPS             {}",
                    if s.fps == 0 {
                        "Ilimitado".into()
                    } else {
                        s.fps.to_string()
                    }
                ),
                3 => format!("Fisica / Dificuldade      {}", match menu.difficulty {
                    Difficulty::Easy => "Facil (Arcade / Solto)",
                    Difficulty::Normal => "Normal (Skate classico)",
                    Difficulty::Hardcore => "Hardcore (Pesado / Tecnico)",
                    Difficulty::Motorized => "Motorizado (Aceleracao continua)",
                    Difficulty::Custom => "Customizado (Ajuste livre)",
                }),
                CAMERA_ANGLE_ROW => format!("Camera angle          {}", camera_angle.selected.label()),
                300..=334 => menu.custom.label(label.0-300),
                335 => if menu.custom_dirty {"Salvar e aplicar ajustes *".into()} else {"Salvar e aplicar ajustes".into()},
                336 => "Restaurar fisica padrao (Facil)".into(),
                6 => "Continuar jogando".into(),
                7 => "Fechar o jogo".into(),
                8 => "Customizar skatista (Roupas & Skate)".into(),
                10 => "Modelos customizados (Skins externas)".into(),
                11 => "Checar atualizacoes".into(),
                12 => "Spots de teleporte".into(),
                13 => "Horario & Iluminacao".into(),
                14 => "Gerenciador de Mods".into(),
                16..=18 => audio.as_ref().map(|a| a.label(audio_row(label.0))).unwrap_or_default(),
                19 => controller_label(&debug.3),
                FRAME_STATS_ROW => format!("Contador de frame-time {}", if !s.frame_stats { "Off" } else if s.frame_stats_simple { "Simple" } else { "Verbose" }),
                _ => "Multiplayer".into(),
            }
        };
    }
    ***status = if transition.busy() {
        format!("{} {}\nCarregando pista. Segura ai.", ["|", "/", "-", "\\"][(time.elapsed_secs() * 4.) as usize % 4], transition.label())
    } else if menu.multiplayer && menu.network_page == 4 {
        "Diagnostico ativo. No drop aparecem apenas apelidos e ping.".into()
    } else if menu.multiplayer && menu.network_page == 5 {
        format!(
            "Conecte os controles ou teclado. Cada tela roda com fisica e camera independentes.\nAperte START no jogo para trocar o visual do skatista (ou Enter/P/F4 no teclado).\nTotal ativo: {} jogador(es). ESC ou Back para voltar ao drop.",
            split.player_count
        )
    } else if menu.browser {
        net.browser_status.clone()
    } else if menu.multiplayer {
        format!(
            "{}{}",
            net.status,
            if net.host_code.is_empty() {
                String::new()
            } else {
                format!("\nCodigo da sua sala: {}", net.host_code)
            }
        )
    } else if menu.section == 1 && menu.difficulty == Difficulty::Custom && (300..335).contains(&menu.selected) {
        format!("{}\n{}", OPTIONS[menu.selected-300].description,
            if menu.custom_dirty {"Modificacoes pendentes: clica em 'Salvar e aplicar ajustes' para gravar."} else {"Esq/Dir para ajustar ou arrasta a barra com o mouse. Baseado no Facil."})
    } else {
        menu.status.clone()
    };
    let visible = menu.rows();
    for (row, interaction, mut color, mut node) in &mut buttons {
        node.display = if visible.contains(&row.0) || (100..100+SECTIONS.len()+menu.custom_sections.len()).contains(&row.0) { Display::Flex } else { Display::None };
        color.0 = if row.0 == menu.selected {
            Color::srgba(0.0, 0.52, 0.60, 0.98)
        } else if row.0 == 100 + menu.section {
            Color::srgba(0.0, 0.38, 0.44, 0.90)
        } else if *interaction == Interaction::Hovered {
            Color::srgba(0.06, 0.22, 0.26, 0.85)
        } else {
            Color::srgba(0.045, 0.06, 0.07, 0.72)
        };
    }
}
// Opt-in screenshot coverage for overlays; never changes an ordinary session.
fn preview_menu(config: Res<crate::config::Config>, mut menu: ResMut<Menu>, mut mods: ResMut<crate::modding::ModMenu>, mut done: Local<bool>) {
    if *done || config.verification_capture.is_none() { return; }
    *done = true;
    match std::env::var("SKATE_VERIFY_MENU").as_deref() {
        Ok("custom") => { menu.open = true; menu.select_section(1); menu.selected=300; },
        Ok("mods") => { menu.open = true; mods.begin(); }
        Ok("multiplayer") => { menu.open = true; menu.select_section(3); }
        _ => {}
    }
}
fn finish_menu_travel(
    mut menu: ResMut<Menu>, transition: Res<crate::map_transition::MapTransition>,
    current: Res<crate::map_transition::CurrentMap>, mut skater: ResMut<crate::physics::SkaterRuntime>,
    mut time: ResMut<Time<Virtual>>,
) {
    if transition.busy() { return; }
    let Some((path, matrix)) = menu.pending_travel.take() else { return; };
    // A failed map transaction retains the previous world: never apply another map's coordinates there.
    if current.path != path { return; }
    match skater.travel_to(matrix) {
        Ok(()) => { menu.open = false; time.unpause(); }
        Err(e) => { menu.open = true; menu.status = format!("Nao conseguiu teleportar: {e}"); }
    }
}
fn resize_menu(
    window: Single<&Window, With<PrimaryWindow>>, roots: Query<Entity, With<MenuLayoutRoot>>,
    children: Query<&Children>, mut nodes: Query<(&mut Node, Option<&mut TextFont>)>,
    mut previous: Local<Option<f32>>,
) {
    let scale = (window.width() / 1280.).min(window.height() / 800.).max(0.25);
    let factor = scale / previous.unwrap_or(1.);
    if (factor - 1.).abs() < 0.0001 { return; }
    fn resize(value: &mut Val, factor: f32) { if let Val::Px(px) = value { *px *= factor; } }
    for root in &roots {
        for entity in children.iter_descendants(root) {
            if let Ok((mut node, font)) = nodes.get_mut(entity) {
                let node = &mut *node;
                for value in [&mut node.width, &mut node.height, &mut node.min_width, &mut node.min_height,
                    &mut node.max_width, &mut node.max_height, &mut node.row_gap, &mut node.column_gap,
                    &mut node.padding.left, &mut node.padding.right, &mut node.padding.top, &mut node.padding.bottom,
                    &mut node.margin.left, &mut node.margin.right, &mut node.margin.top, &mut node.margin.bottom] {
                    resize(value, factor);
                }
                if let Some(mut font) = font { font.font_size *= factor; }
            }
        }
    }
    *previous = Some(scale);
}
fn scroll_menu(
    menu: Res<Menu>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut scroll: Query<(&mut ScrollPosition, &ComputedNode, &Node), With<MenuScroll>>,
    rows: Query<(&MenuRow, &ComputedNode)>,
    mut previous: Local<Option<(usize, bool, bool, usize, bool, u8)>>,
) {
    let delta: f32 = wheel.read().map(|e| e.y * if e.unit == bevy::input::mouse::MouseScrollUnit::Line { 40. } else { 1. }).sum();
    if !menu.open { return; }
    let state = (menu.section, menu.daylight, menu.browser, menu.selected, menu.map_detail, menu.network_page);
    let visible = menu.rows();
    for (mut pos, node, layout) in &mut scroll {
        let scale = node.inverse_scale_factor();
        let height = node.size().y * scale;
        let max = (node.content_size().y * scale - height).max(0.);
        if previous.as_ref().is_none_or(|p| (p.0,p.1,p.2,p.4,p.5) != (state.0,state.1,state.2,state.4,state.5)) { pos.y = 0.; }
        else if previous.as_ref() != Some(&state) {
            let mut top = 0.;
            for id in &visible {
                let row_height = rows.iter().find(|(r,_)| r.0 == *id).map_or(56., |(_,n)| n.size().y * scale);
                if *id == menu.selected {
                    if top < pos.y { pos.y = top; }
                    else if top + row_height > pos.y + height { pos.y = top + row_height - height; }
                    break;
                }
                top += row_height + if let Val::Px(gap) = layout.row_gap { gap } else { 0. };
            }
        }
        pos.y = (pos.y - delta).clamp(0., max);
    }
    *previous = Some(state);
}
fn pace(menu: Option<Res<Menu>>, mut pacer: ResMut<FramePacer>) {
    let Some(menu) = menu else {
        return;
    };
    if menu.settings.fps > 0 {
        let period = Duration::from_secs_f64(1. / f64::from(menu.settings.fps));
        if let Some(wait) = period.checked_sub(pacer.0.elapsed()) {
            std::thread::sleep(wait);
        }
    }
    pacer.0 = Instant::now();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn culling_can_toggle_with_msaa_and_render_scale_changes() {
        let mut app = App::new();
        let mut images = Assets::<Image>::default();
        let target = images.add(Image::new_target_texture(
            1280,
            800,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
        app.insert_resource(SceneTarget(target.clone()))
            .insert_resource(images)
            .insert_resource(Menu {
                open: false, selected: 0, settings: GraphicsSettings::default(),
                difficulty: Difficulty::Easy, custom:Tuning::default(), custom_defaults:Tuning::default(), custom_apply:false, custom_dirty:false, path: PathBuf::new(), status: String::new(),
                multiplayer: false, browser: false, network_page: 0, browser_count: 0, daylight: false, section: 0, custom_sections: Vec::new(), map_detail: false, destinations: Vec::new(), pending_travel: None,
                maps: vec![crate::map_library::Entry { label: "Test world".into(), path: None }], selected_map: 0,
                split_player_count: 1,
            })
            .add_systems(Update, apply);
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.settings.hour = 23.5;
            menu.settings.day_speed = 60;
            assert!((menu.advance_day(60.) - 0.5).abs() < 0.0001);
            menu.open = true;
            assert_eq!(menu.advance_day(60.), 0.5);
            menu.open = false;
            menu.settings.day_speed = 0;
            assert_eq!(menu.advance_day(60.), 0.5);
        }
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let camera = app.world_mut().spawn((Camera3d::default(), Msaa::Off)).id();
        app.update();
        // MSAA and occlusion culling are no longer settings, so the only thing
        // `apply` still adapts is the internal render target size.
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.settings.scale = 67;
        }
        app.update();
        assert_eq!(*app.world().get::<Msaa>(camera).unwrap(), Msaa::Off);
        assert_eq!(
            app.world()
                .resource::<Assets<Image>>()
                .get(&target)
                .unwrap()
                .size(),
            UVec2::new(857, 536)
        );
    }
    #[test]
    fn sections_expose_only_real_rows_and_all_maps() {
        let mut menu = Menu {
            open: true, selected: 1000, settings: GraphicsSettings::default(),
            path: PathBuf::new(), difficulty: Difficulty::Easy, custom:Tuning::default(), custom_defaults:Tuning::default(), custom_apply:false, custom_dirty:false, status: String::new(),
            maps: (0..40).map(|i| crate::map_library::Entry { label: format!("Map {i}"), path: None }).collect(),
            selected_map: 0, multiplayer: false, browser: false, network_page: 0, browser_count: 0, daylight: false, section: 0, custom_sections: Vec::new(), map_detail: false, destinations: Vec::new(), pending_travel: None,
            split_player_count: 1,
        };
        for section in 0..SECTIONS.len() {
            menu.select_section(section);
            let rows = menu.rows();
            assert!(rows.contains(&menu.selected));
            assert!(rows.windows(2).all(|pair| pair[0] < pair[1]));
            // Audio, controller identity, and frame-time rows are spawned.
            assert!(rows.iter().all(|id| *id < 20 || *id == FRAME_STATS_ROW || *id >= 1000));
        }
        menu.select_section(1);
        assert_eq!(menu.rows(),vec![3,CAMERA_ANGLE_ROW,8,10]);
        menu.custom_sections=vec![("Challenges".into(),vec![("test.mod".into(),"race".into(),"Race".into())])];
        menu.select_section(SECTIONS.len());
        assert_eq!(menu.rows(),vec![200]);
        menu.select_section(0);
        assert_eq!(menu.rows(), (1000..1040).collect::<Vec<_>>());
        menu.maps[0].path = Some(PathBuf::from("University.skate"));
        menu.destinations = vec![
            crate::teleport_menu::Destination { id: "uni".into(), name: "Campus".into(), map: "University".into(), matrix: Some([[0.;4];4]) },
            crate::teleport_menu::Destination { id: "dt".into(), name: "Downtown".into(), map: "DownTown".into(), matrix: Some([[0.;4];4]) },
        ];
        menu.map_detail = true;
        assert_eq!(menu.rows(), vec![50,51,1_000_000]);
        menu.select_section(0);
        menu.maps.clear();
        menu.select_section(0);
        assert_eq!(menu.selected, 100);
        assert!(menu.rows().is_empty());
        menu.select_section(3);
        assert!(menu.multiplayer);
        assert_eq!(menu.rows(), vec![2,6,13,14,15,16]);
        menu.network_page = 5;
        assert_eq!(menu.rows(), vec![40,42,10]);
        menu.network_page = 4;
        assert_eq!(menu.rows(), (20..27).chain([10]).collect::<Vec<_>>());
        menu.network_page = 1;
        assert_eq!(menu.rows(), vec![3,4,10]);
        menu.network_page = 3;
        assert_eq!(menu.rows(), vec![0,1,10]);
        menu.browser = true;
        assert!(menu.rows().contains(&8));
        assert!(!SECTIONS.iter().any(|(name,_)| matches!(*name,"SESSION"|"WORLD")));
        menu.select_section(2);
        assert!(!menu.multiplayer && !menu.browser);
        assert_eq!(menu.rows(), vec![0,1,2,13,16,17,18,FRAME_STATS_ROW]);
        menu.daylight = true;
        assert_eq!(menu.rows(), vec![0,1,2,3]);
    }
    #[test]
    fn frame_counter_setting_defaults_off_and_round_trips() {
        assert!(!GraphicsSettings::default().frame_stats);
        // Settings files written before the row existed keep working.
        let old: GraphicsSettings = serde_json::from_str(r#"{"width":1920,"height":1080,"scale":100,"fps":0}"#).unwrap();
        assert!(!old.validated().frame_stats);
        let on = GraphicsSettings { frame_stats: true, ..default() };
        let saved: GraphicsSettings = serde_json::from_slice(&serde_json::to_vec(&on).unwrap()).unwrap();
        assert!(saved.validated().frame_stats);
        // A counter saved as on before Simple existed opens as Verbose.
        let old_on: GraphicsSettings = serde_json::from_str(r#"{"frame_stats":true}"#).unwrap();
        assert!(old_on.frame_stats && !old_on.frame_stats_simple);
        let simple = GraphicsSettings { frame_stats: true, frame_stats_simple: true, ..default() };
        let saved: GraphicsSettings = serde_json::from_slice(&serde_json::to_vec(&simple).unwrap()).unwrap();
        assert!(saved.frame_stats && saved.frame_stats_simple);
    }
    #[test]
    fn invalid_saved_values_fall_back() {
        let settings: GraphicsSettings =
            serde_json::from_str(r#"{"width":0,"height":999999,"scale":0,"fps":1}"#)
                .unwrap();
        assert_eq!(settings.validated(), GraphicsSettings::default());
    }
    #[test]
    fn scaled_target_and_cycle_boundaries() {
        let s = GraphicsSettings {
            scale: 50,
            ..default()
        };
        assert_eq!(
            s.internal_size(UVec2::new(1920, 1080)),
            UVec2::new(960, 540)
        );
        assert_eq!(s.internal_size(UVec2::ZERO), UVec2::ONE);
        assert_eq!(cycle(LIMITS, 0, -1), 240);
        assert_eq!(cycle(LIMITS, 240, 1), 0);
    }
}

#[derive(Component)] struct CustomTrack(usize);
#[derive(Component)] struct CustomFill(usize);
fn custom_sliders(mut menu: ResMut<Menu>, mouse: Res<ButtonInput<MouseButton>>,
    tracks: Query<(&CustomTrack,&RelativeCursorPosition)>, mut fills: Query<(&CustomFill,&mut Node)>,
    mut dragging: Local<Option<usize>>) {
    if !menu.open || menu.section != 1 || menu.difficulty != Difficulty::Custom { *dragging=None; return; }
    if mouse.just_pressed(MouseButton::Left) {
        *dragging=tracks.iter().find(|(_,p)|p.cursor_over()).map(|(t,_)|t.0);
    }
    if !mouse.pressed(MouseButton::Left) { *dragging=None; }
    if let Some(index)=*dragging {
        if let Some((_,position))=tracks.iter().find(|(t,_)|t.0==index) {
            if let Some(pos)=position.normalized {
                menu.custom.set_fraction(index,pos.x); menu.custom_dirty=true; menu.selected=300+index;
            }
        }
    }
    for (fill,mut node) in &mut fills {node.width=percent(menu.custom.value(fill.0)/OPTIONS[fill.0].max*100.);}
}
fn apply_custom_difficulty(mut menu: ResMut<Menu>, config: Res<crate::config::Config>,
    mut skater: ResMut<crate::physics::SkaterRuntime>) {
    if !std::mem::take(&mut menu.custom_apply) {return;}
    let result=(|| -> Result<(),String> {
        let mut data=skate_data::collections::Collections::load(&config.asset_root)?;
        menu.custom.overlay(&mut data)?;
        skater.reload_difficulty(&data)?;
        menu.custom.save(&config.asset_root)?;
        Ok(())
    })();
    menu.status=match result {
        Ok(())=> {menu.custom_dirty=false;"Ajustes personalizados aplicados e salvos.".into()},
        Err(e)=>format!("Erro nos ajustes de fisica: {e}"),
    };
}
