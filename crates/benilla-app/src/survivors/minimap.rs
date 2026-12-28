//! The minimap, laid out as `Minimap.xml` lays out `MinimapCluster` at the top right: the zone line
//! on the border's top strip, the 140-unit map in its ring with the zoom buttons, the minimize
//! button, and `GameTime.xml`'s day clock.
//!
//! Bevy UI clips only to rectangles, so the round map is composited here each frame: the ADT tiles
//! through `md5translate.trs` (north up, 533.33 yd per 256-px tile), masked by `MinimapMask.blp`,
//! then the player arrow, then the red `ObjectIcons` cell per live enemy, the dot the reference
//! draws for a tracked creature. Sizes are the engine minimap's ([`crate::minimap`]), measured
//! against its 140.8-px blip basis.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use benilla_assets::{LockRecover, MapCatalogRes, WorldAssets};
use benilla_formats::{tile_to_world, world_to_tile, MinimapTranslate};
use benilla_world::world_map::CurrentMap;
use benilla_world::world_point::WorldPoint;

use super::enemies::Enemy;
use super::hero::Hero;
use super::hud::UiArt;
use super::Run;

#[derive(Component)]
pub(super) struct SunMoon;
use crate::area::AreaTableRes;

/// The composite's edge in texels; the 140-unit widget is ~200 px at 1080p.
const SIDE: usize = 192;
const TILE_YARDS: f32 = 533.333_3;
const TILE_PX: usize = 256;
const CHUNK_YARDS: f32 = TILE_YARDS / 16.0;
/// The outdoor zoom table (`0x8116d0`): view diameter in chunks per `Minimap:SetZoom` index.
const ZOOM_CHUNKS: [f32; 6] = [14.0, 12.0, 10.0, 8.0, 6.0, 4.0];
/// Fully in: the packs that matter close in from ~30 yd, which the wider zooms crowd to the middle.
const START_ZOOM: usize = 5;

/// The engine minimap's blip basis: the stock widget at 140.8 px on the 1024×768 screen.
const BLIP_BASIS_PX: f32 = 140.8;
const DOT_PX: f32 = 8.0;
/// `ObjectIcons.blp` cell 1 (left, right, top, bottom): a unit passing creature tracking.
const TRACKED_UNIT_CELL: [f32; 4] = [0.25, 0.5, 0.0, 0.25];
const ARROW_PX: f32 = 33.6;
const ARROW_OFFSET_PX: Vec2 = Vec2::new(0.51, -1.73);

/// `GAMETIME_DAWN` and `GAMETIME_DUSK`, minutes into the day.
const DAWN: u32 = 5 * 60 + 30;
const DUSK: u32 = 21 * 60;

/// `FactionGroup.dbc` masks.
const GROUP_ALLIANCE: u32 = 2;
const GROUP_HORDE: u32 = 4;

#[derive(Component)]
pub(super) struct ZoneText;

/// The map body: hidden by the minimize button with everything in its ring.
#[derive(Component)]
pub(super) struct MapBody;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum MapButton {
    ZoomIn,
    ZoomOut,
    Toggle,
}

/// Decoded RGBA8 art the composite samples.
struct Rgba {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Rgba {
    fn decode(assets: &mut WorldAssets, path: &str) -> Option<Self> {
        let (w, h, px) = assets.decode_rgba(path)?;
        Some(Self {
            w: w as usize,
            h: h as usize,
            px,
        })
    }

    /// Bilinear RGBA at texel-space `(x, y)`, clamped to the edge.
    fn sample(&self, x: f32, y: f32) -> [f32; 4] {
        let x = (x - 0.5).clamp(0.0, (self.w - 1) as f32);
        let y = (y - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let at = |x: usize, y: usize| {
            let i = (y * self.w + x) * 4;
            [0, 1, 2, 3].map(|c| f32::from(self.px[i + c]))
        };
        let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        [0, 1, 2, 3].map(|k| {
            let top = a[k] + (b[k] - a[k]) * fx;
            let bottom = c[k] + (d[k] - c[k]) * fx;
            top + (bottom - top) * fy
        })
    }
}

struct Art {
    translate: MinimapTranslate,
    mask: Option<Rgba>,
    arrow: Option<Rgba>,
    icons: Option<Rgba>,
    poi: Option<Rgba>,
    targets: Option<Rgba>,
}

#[derive(Resource)]
pub(super) struct MiniMap {
    zoom: usize,
    shown: bool,
    pub(super) big: bool,
    image: Handle<Image>,
    art: Option<Art>,
    /// Decoded 256² tiles by ADT index, `None` where no art was authored, for the map `dir` names.
    tiles: HashMap<(u32, u32), Option<Vec<u8>>>,
    dir: String,
    buf: Vec<u8>,
}

impl MiniMap {
    pub(super) fn new(images: &mut Assets<Image>) -> Self {
        let image = Image::new(
            Extent3d {
                width: SIDE as u32,
                height: SIDE as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![0; SIDE * SIDE * 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        Self {
            zoom: START_ZOOM,
            shown: true,
            big: false,
            image: images.add(image),
            art: None,
            tiles: HashMap::new(),
            dir: String::new(),
            buf: vec![0; SIDE * SIDE * 4],
        }
    }

    fn view_radius(&self) -> f32 {
        ZOOM_CHUNKS[self.zoom] * 0.5 * CHUNK_YARDS
    }
}

/// `MinimapCluster` and its children, in cluster-local units (top-left origin) from `Minimap.xml`.
pub(super) fn spawn_cluster(root: &mut ChildSpawnerCommands, font: &Handle<Font>, map: &MiniMap) {
    let at = |left: f32, top: f32, w: f32, h: f32| Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(top),
        width: Val::Px(w),
        height: Val::Px(h),
        ..default()
    };
    let art = |path: &'static str, coords: [f32; 4]| {
        (
            ImageNode {
                color: Color::NONE,
                ..default()
            },
            UiArt::crop(path, coords),
        )
    };
    root.spawn((
        FullMap,
        ZIndex(23),
        Node {
            position_type: PositionType::Absolute,
            top: percent(50),
            left: percent(50),
            width: px(508),
            height: px(508),
            margin: UiRect {
                left: px(-254),
                top: px(-254),
                ..default()
            },
            display: Display::None,
            ..default()
        },
        ImageNode {
            color: Color::srgba(1., 1., 1., 0.83),
            ..ImageNode::new(map.image.clone())
        },
        bevy::ui::FocusPolicy::Pass,
    ))
    .with_children(|panel| {
        panel
            .spawn((
                Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..at(0., 475., 508., 33.)
                },
                BackgroundColor(Color::srgba(0., 0., 0., 0.72)),
                bevy::ui::FocusPolicy::Pass,
            ))
            .with_child((
                super::i18n::Words(
                    "M Map   C Character   P Spells   N Talents   V Camera",
                    "M 地图   C 人物   P 构筑   N 天赋   V 视角",
                ),
                super::hud::centered_bundle(font, "", 16., super::panel::GOLD),
                bevy::ui::FocusPolicy::Pass,
            ));
    });
    root.spawn(Node {
        position_type: PositionType::Absolute,
        right: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Px(192.0),
        height: Val::Px(192.0),
        ..default()
    })
    .insert(super::hud_layout::Dock::Map)
    .with_children(|cluster| {
        cluster.spawn((
            at(0.0, 0.0, 192.0, 32.0),
            art(
                "Interface\\Minimap\\UI-Minimap-Border",
                [0.25, 1.0, 0.0, 0.125],
            ),
        ));
        cluster
            .spawn(at(29.0, 7.0, 128.0, 12.0))
            .with_children(|zone| {
                zone.spawn((
                    ZoneText,
                    super::hud::PhoneText(12., 15.),
                    Text::new(""),
                    TextFont {
                        font: font.clone(),
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(1.0, 0.82, 0.0)),
                    TextShadow {
                        offset: Vec2::new(1.0, 1.0),
                        color: Color::BLACK,
                    },
                    TextLayout::new(Justify::Center, LineBreak::NoWrap),
                    Node {
                        width: Val::Percent(100.0),
                        ..default()
                    },
                ));
            });
        cluster
            .spawn((MapBody, at(35.0, 22.0, 140.0, 140.0)))
            .with_children(|body| {
                body.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    ImageNode::new(map.image.clone()),
                ));
                // `MinimapBackdrop`: the ring, 192² at the cluster's (0, 20).
                body.spawn((
                    at(-35.0, -2.0, 192.0, 192.0),
                    art(
                        "Interface\\Minimap\\UI-Minimap-Border",
                        [0.25, 1.0, 0.125, 0.875],
                    ),
                ));
                body.spawn((
                    MapButton::ZoomIn,
                    Button,
                    at(122.0, 91.0, 32.0, 32.0),
                    ImageNode::default(),
                ));
                body.spawn((
                    MapButton::ZoomOut,
                    Button,
                    at(96.0, 119.0, 32.0, 32.0),
                    ImageNode::default(),
                ));
            });
        // `GameTimeFrame`, 50² at the cluster's top right, offset (4, -19).
        let tod = 0.;
        cluster.spawn((
            SunMoon,
            at(146.0, 19.0, 50.0, 50.0),
            art(
                "Interface\\Minimap\\UI-TOD-Indicator",
                [tod, tod + 50.0 / 128.0, 0.0, 50.0 / 64.0],
            ),
        ));
        cluster.spawn((
            MapButton::Toggle,
            Button,
            at(158.0, 1.0, 32.0, 32.0),
            ImageNode::default(),
        ));
    });
}

#[derive(Component)]
pub(super) struct FullMap;
#[derive(Component)]
pub(super) struct RareStar;
/// The zoom and minimize buttons: their `Up`/`Down`/`Disabled` art, and a press acts.
pub(super) fn map_buttons(
    mut map: ResMut<MiniMap>,
    touch: Res<super::touch::TouchUi>,
    mut buttons: Query<(
        Ref<Interaction>,
        &MapButton,
        &mut ImageNode,
        &mut UiTransform,
    )>,
    mut bodies: Query<&mut Node, (With<MapBody>, Without<FullMap>)>,
    mut full: Query<&mut Node, With<FullMap>>,
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<super::Phase>>,
    run: Res<Run>,
    assets: Option<ResMut<WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut assets) = assets else { return };
    for (interaction, button, mut img, mut transform) in &mut buttons {
        // Grow the art and hit area together, leaving a gap between +/-.
        let layout = if touch.mobile_layout() {
            let (dx, dy) = match button {
                MapButton::ZoomIn => (-2., -6.),
                MapButton::ZoomOut => (-20., 6.),
                MapButton::Toggle => (-5., 5.),
            };
            UiTransform {
                translation: Val2::px(dx, dy),
                scale: Vec2::splat(1.3),
                ..default()
            }
        } else {
            default()
        };
        transform.set_if_neq(layout);
        let pressed = *interaction == Interaction::Pressed;
        if pressed && interaction.is_changed() {
            match button {
                MapButton::ZoomIn => map.zoom = (map.zoom + 1).min(ZOOM_CHUNKS.len() - 1),
                MapButton::ZoomOut => map.zoom = map.zoom.saturating_sub(1),
                MapButton::Toggle => map.shown = !map.shown,
            }
        }
        let disabled = match button {
            MapButton::ZoomIn => map.zoom == ZOOM_CHUNKS.len() - 1,
            MapButton::ZoomOut => map.zoom == 0,
            MapButton::Toggle => false,
        };
        let stem = match button {
            MapButton::ZoomIn => "Interface\\Minimap\\UI-Minimap-ZoomInButton",
            MapButton::ZoomOut => "Interface\\Minimap\\UI-Minimap-ZoomOutButton",
            MapButton::Toggle => "Interface\\Buttons\\UI-Panel-MinimizeButton",
        };
        let state = match (disabled, pressed) {
            (true, _) => "Disabled",
            (false, true) => "Down",
            (false, false) => "Up",
        };
        if let Some(h) = assets.sprite_texture(&format!("{stem}-{state}"), &mut images) {
            if img.image != h {
                img.image = h;
            }
        }
    }
    if *phase.get() != super::Phase::Playing || run.training_panel {
        map.big = false;
    } else if keys.just_pressed(KeyCode::KeyM) {
        map.big = !map.big;
    }
    for mut node in &mut full {
        let mode = if map.big {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != mode {
            node.display = mode;
        }
    }
    let display = if map.shown && !map.big {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut bodies {
        if node.display != display {
            node.display = display;
        }
    }
}

/// `Minimap_Update`: `GetMinimapZoneText` (the subzone, else the zone) in `GetZonePVPInfo`'s
/// colour, the zone's owner against the hero's faction.
pub(super) fn zone_text(
    world: WorldPoint,
    areas: Option<Res<AreaTableRes>>,
    run: Res<Run>,
    lang: Res<super::i18n::Locale>,
    selection: Res<super::Selection>,
    mut texts: Query<(&mut Text, &mut TextColor), With<ZoneText>>,
    mut icon: Query<&mut ImageNode, (With<SunMoon>, With<super::hud::ArtDone>)>,
) {
    let left = if (DAWN..DUSK).contains(&super::zones::minute(selection.stage)) {
        0.
    } else {
        64.
    };
    for mut im in &mut icon {
        if im.rect.is_some_and(|r| r.min.x != left) {
            im.rect = Some(Rect::new(left, 0., left + 50., 50.));
        }
    }
    let Some(areas) = areas else { return };
    let Some(leaf) = world.area() else { return };
    let Some(row) = areas.0.get(leaf) else { return };
    let zone = if row.zone_id == 0 { leaf } else { row.zone_id };
    let name = if lang.zh() {
        lang.map(selection.stage_def()).to_owned()
    } else if leaf == zone {
        areas.0.name(zone).unwrap_or_default().to_string()
    } else {
        row.name.clone()
    };
    let (friend, enemy) = match run.race {
        1 | 3 | 4 | 7 => (GROUP_ALLIANCE, GROUP_HORDE),
        _ => (GROUP_HORDE, GROUP_ALLIANCE),
    };
    let owner = areas.0.get(zone).map_or(0, |r| r.faction_group_mask);
    let color = if row.flags & 0x80 != 0 || owner & enemy != 0 {
        Color::srgb(1.0, 0.1, 0.1)
    } else if owner & friend != 0 {
        Color::srgb(0.1, 1.0, 0.1)
    } else {
        Color::srgb(1.0, 0.7, 0.0)
    };
    for (mut text, mut tc) in &mut texts {
        if text.0 != name {
            text.0 = name.clone();
        }
        if tc.0 != color {
            tc.0 = color;
        }
    }
}

// Leave the arrowhead inside the circular mask in every direction. Returning
// the direction once also avoids a length/sqrt for each pixel in the blit.
const TIP: f32 = 0.61;
fn marker_offset(offset: Vec2, size: f32) -> (Vec2, Option<Vec2>) {
    let rim = SIDE as f32 * 0.5 - size * TIP - 1.;
    if offset.length_squared() <= rim * rim {
        (offset, None)
    } else {
        let dir = offset.normalize_or_zero();
        (dir * rim, Some(dir))
    }
}

/// Draw mobs, objectives, rares and bosses in that order, then the player.
#[allow(clippy::too_many_arguments)]
pub(super) fn compose(
    mut map: ResMut<MiniMap>,
    assets: Option<ResMut<WorldAssets>>,
    catalog: Option<Res<MapCatalogRes>>,
    current: Option<Res<CurrentMap>>,
    phase: Res<State<super::Phase>>,
    hero: Query<&Transform, With<Hero>>,
    enemies: Query<(&Transform, &Enemy, Has<RareStar>)>,
    pickups: Query<(&Transform, &super::events::Pickup)>,
    sel: Res<super::Selection>,
    chests: Query<(&Transform, &super::chest::BossChest)>,
    mut images: ResMut<Assets<Image>>,
    time: Res<Time<Real>>,
    mut next_at: Local<f32>,
) {
    if *phase.get() == super::Phase::Menu || (!map.shown && !map.big) {
        return;
    }
    // A CPU composite plus a texture upload: on the browser's one thread it was the single
    // costliest survivors system per frame (~5 %), and the blips read the same at 12 Hz.
    let now = time.elapsed_secs();
    if now < *next_at {
        return;
    }
    *next_at = now + 1.0 / 12.0;
    let (Some(mut assets), Some(catalog), Some(current)) = (assets, catalog, current) else {
        return;
    };
    let Ok(hero) = hero.single() else { return };
    let Some(dir) = catalog.0.directory(current.0).map(str::to_string) else {
        return;
    };
    let map = &mut *map;
    if map.dir != dir {
        map.tiles.clear();
        map.dir.clone_from(&dir);
    }
    if map.art.is_none() {
        let translate = {
            let mut chain = assets.chain.lock_recover();
            benilla_formats::load_minimap_translate(&mut chain)
        };
        let Ok(translate) = translate else {
            warn!("survivors: md5translate.trs failed, no minimap");
            map.shown = false;
            return;
        };
        map.art = Some(Art {
            translate,
            mask: Rgba::decode(&mut assets, "Textures\\MinimapMask"),
            arrow: Rgba::decode(&mut assets, crate::minimap::blips::PLAYER_ARROW_TEXTURE),
            icons: Rgba::decode(&mut assets, "Interface\\Minimap\\ObjectIcons"),
            poi: Rgba::decode(&mut assets, r"Interface\Minimap\POIIcons"),
            targets: Rgba::decode(
                &mut assets,
                r"Interface\TargetingFrame\UI-RaidTargetingIcons",
            ),
        });
    }
    let art = map.art.as_ref().expect("art loaded above");

    // The hero in WoW coordinates; screen right is east (-y), screen down south (-x).
    let p = if map.big {
        super::hero::arena(sel.map_def())
    } else {
        hero.translation
    };
    let (wx, wy) = (-p.z, -p.x);
    let radius = if map.big {
        sel.map_def().leash * 1.17
    } else {
        map.view_radius()
    };
    let yd_per_px = 2.0 * radius / SIDE as f32;

    // The 2×2 tile window under the view: its diameter (at most 14 chunks) is under one tile.
    let (tx0, ty0) = world_to_tile(wx + radius + 1.0, wy + radius + 1.0);
    for ty in ty0..=ty0 + 1 {
        for tx in tx0..=tx0 + 1 {
            map.tiles.entry((tx, ty)).or_insert_with(|| {
                let hash = art.translate.tile(&dir, tx, ty)?;
                let tile = Rgba::decode(&mut assets, &format!("textures\\Minimap\\{hash}"))?;
                (tile.w == TILE_PX && tile.h == TILE_PX).then_some(tile.px)
            });
        }
    }
    let window: [[Option<&[u8]>; 2]; 2] = [0, 1].map(|j| {
        [0, 1].map(|i| {
            map.tiles
                .get(&(tx0 + i, ty0 + j))
                .and_then(|t| t.as_deref())
        })
    });
    // Window-local tile texels: x grows east from the window's west edge, y south from its north.
    let (north, west) = tile_to_world(tx0, ty0);
    let tex_per_yd = TILE_PX as f32 / TILE_YARDS;
    let origin = Vec2::new((west - wy) * tex_per_yd, (north - wx) * tex_per_yd);
    let tex_per_px = yd_per_px * tex_per_yd;
    let texel = |x: i32, y: i32| -> [f32; 3] {
        let (cx, cy) = (x.div_euclid(TILE_PX as i32), y.div_euclid(TILE_PX as i32));
        if !(0..2).contains(&cx) || !(0..2).contains(&cy) {
            return [0.0; 3];
        }
        match window[cy as usize][cx as usize] {
            Some(px) => {
                let (lx, ly) = (x.rem_euclid(TILE_PX as i32), y.rem_euclid(TILE_PX as i32));
                let i = (ly as usize * TILE_PX + lx as usize) * 4;
                [f32::from(px[i]), f32::from(px[i + 1]), f32::from(px[i + 2])]
            }
            None => [0.0; 3],
        }
    };

    let half = SIDE as f32 / 2.0;
    let buf = &mut map.buf;
    for v in 0..SIDE {
        for u in 0..SIDE {
            let o = (v * SIDE + u) * 4;
            let mask = match &art.mask {
                Some(m) => {
                    let (mx, my) = (u * m.w / SIDE, v * m.h / SIDE);
                    let i = (my * m.w + mx) * 4;
                    m.px[i].min(m.px[i + 3])
                }
                None => {
                    let d = Vec2::new(u as f32 + 0.5 - half, v as f32 + 0.5 - half).length();
                    ((half - d).clamp(0.0, 1.0) * 255.0) as u8
                }
            };
            if mask == 0 {
                buf[o..o + 4].copy_from_slice(&[0; 4]);
                continue;
            }
            let g = origin + (Vec2::new(u as f32, v as f32) + 0.5 - half) * tex_per_px - 0.5;
            let (x0, y0) = (g.x.floor() as i32, g.y.floor() as i32);
            let (fx, fy) = (g.x - x0 as f32, g.y - y0 as f32);
            let (a, b, c, d) = (
                texel(x0, y0),
                texel(x0 + 1, y0),
                texel(x0, y0 + 1),
                texel(x0 + 1, y0 + 1),
            );
            for k in 0..3 {
                let top = a[k] + (b[k] - a[k]) * fx;
                let bottom = c[k] + (d[k] - c[k]) * fx;
                buf[o + k] = (top + (bottom - top) * fy) as u8;
            }
            buf[o + 3] = mask;
        }
    }

    let scale = SIDE as f32 / BLIP_BASIS_PX;
    let center = Vec2::splat(half);
    // Ordinary mobs first, then gold pickups, silver rares, red/gold skulls, and the hero.
    if let Some(icons) = &art.icons {
        let size = if map.big { 5. } else { DOT_PX * scale * 0.72 };
        let [l, r, t, b] = TRACKED_UNIT_CELL;
        for (tf, enemy, rare) in &enemies {
            if enemy.dead || enemy.boss || rare || enemy.def.name == super::events::THIEF.name {
                continue;
            }
            let off = Vec2::new(tf.translation.x - p.x, tf.translation.z - p.z);
            if off.length_squared() > radius * radius {
                continue;
            }
            blit(buf, center + off / yd_per_px, size, |q| {
                let f = q / size + 0.5;
                Some(icons.sample(
                    (l + (r - l) * f.x) * icons.w as f32,
                    (t + (b - t) * f.y) * icons.h as f32,
                ))
            });
        }
    }
    let mut mark = |pos: Vec3, token: u8| {
        let off = Vec2::new(pos.x - p.x, pos.z - p.z) / yd_per_px;
        let size = match token {
            0 => 25.,
            1 => 22.,
            7 => 32.,
            _ => 18.,
        } * if map.big { 0.68 } else { 1. };
        let (offset, arrow) = marker_offset(off, size);
        let at = center + offset;
        let (back, front) = match token {
            0 => ([174., 13., 8., 255.], [255., 213., 59., 255.]),
            1 => ([33., 57., 85., 255.], [236., 249., 255., 255.]),
            _ => ([120., 66., 3., 255.], [255., 209., 42., 255.]),
        };
        let (image, cell) = match token {
            0 => (&art.targets, 7),
            1 => (&art.targets, 0),
            7 => (&art.poi, 0),
            _ => (&art.poi, usize::from(token - 2)),
        };
        blit(
            buf,
            at,
            if arrow.is_some() {
                size * TIP * 2.
            } else {
                size
            },
            |q| {
                let d = q.length();
                if arrow.is_some_and(|dir| {
                    q.dot(dir) > size * 0.3 && q.dot(dir) + q.perp_dot(dir).abs() < size * TIP
                }) {
                    return Some(front);
                }
                if d > size * 0.5 {
                    return None;
                }
                if d > size * 0.427 {
                    return Some(front);
                }
                let Some(im) = image else {
                    return Some(back);
                };
                let tex = q / size + 0.5;
                let color = im.sample(
                    (tex.x + (cell % 4) as f32) * im.w as f32 / 4.,
                    (tex.y + (cell / 4) as f32) * im.h as f32 / 4.,
                );
                let light = ((color[0] + color[1] + color[2]) / 495.).clamp(0., 1.);
                let strength = (0.3 + 0.7 * light) * color[3] / 255.;
                Some(std::array::from_fn(|i| {
                    back[i] + (front[i] - back[i]) * strength
                }))
            },
        );
    };
    for (tf, kind) in &pickups {
        use super::events::Pickup::*;
        mark(
            tf.translation,
            match kind {
                Magnet => 3,
                Rage => 4,
                Haste => 5,
            },
        );
    }
    for (tf, chest) in &chests {
        mark(tf.translation, if chest.lord { 7 } else { 2 });
    }
    for (tf, en, _) in &enemies {
        if !en.dead && en.def.name == super::events::THIEF.name {
            mark(tf.translation, 6);
        }
    }
    for (tf, en, rare) in &enemies {
        if rare && !en.dead {
            mark(tf.translation, 1);
        }
    }
    for (tf, en, _) in &enemies {
        if en.boss && !en.dead {
            mark(tf.translation, 0);
        }
    }
    // The arrow turns with the hero's facing: counter-clockwise from north, as the yaw runs.
    if let Some(arrow) = &art.arrow {
        let yaw = hero.rotation.to_euler(EulerRot::YXZ).0;
        let (s, c) = yaw.sin_cos();
        let to_screen = |t: Vec2| Vec2::new(c * t.x + s * t.y, -s * t.x + c * t.y);
        let to_tex = |q: Vec2| Vec2::new(c * q.x - s * q.y, s * q.x + c * q.y);
        let size = if map.big {
            20.
        } else {
            ARROW_PX * scale * 0.80
        };
        blit(
            buf,
            center
                + Vec2::new(hero.translation.x - p.x, hero.translation.z - p.z) / yd_per_px
                + to_screen(ARROW_OFFSET_PX * scale),
            size,
            |q| {
                let t = to_tex(q) / size + 0.5;
                (0.0..1.0).contains(&t.x).then_some(())?;
                (0.0..1.0).contains(&t.y).then_some(())?;
                Some(arrow.sample(t.x * arrow.w as f32, t.y * arrow.h as f32))
            },
        );
    }
    if let Some(image) = images.get_mut(&map.image) {
        if let Some(data) = image.data.as_mut() {
            data.copy_from_slice(&map.buf);
        }
    }
}

/// Alpha-blend a `size`-px square centred at `at`; `shade` maps a pixel's offset from the centre
/// to its RGBA. The map's own alpha (the mask) is kept.
fn blit(buf: &mut [u8], at: Vec2, size: f32, shade: impl Fn(Vec2) -> Option<[f32; 4]>) {
    let half = size / 2.0;
    let x_lo = (at.x - half).floor().max(0.0) as usize;
    let y_lo = (at.y - half).floor().max(0.0) as usize;
    let x_hi = ((at.x + half).ceil() as usize).min(SIDE);
    let y_hi = ((at.y + half).ceil() as usize).min(SIDE);
    for y in y_lo..y_hi {
        for x in x_lo..x_hi {
            let o = (y * SIDE + x) * 4;
            if buf[o + 3] == 0 {
                continue;
            }
            let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - at;
            let Some(src) = shade(q) else { continue };
            let a = src[3] / 255.0;
            for k in 0..3 {
                let dst = f32::from(buf[o + k]);
                buf[o + k] = (dst + (src[k] - dst) * a) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offscreen_markers_keep_their_bearing_and_the_entire_tip_inside_the_mask() {
        for size in [25., 22., 18., 25. * 0.68, 22. * 0.68, 18. * 0.68] {
            for i in 0..64 {
                let dir = Vec2::from_angle(std::f32::consts::TAU * i as f32 / 64.);
                let near = dir * 12.;
                assert_eq!(marker_offset(near, size), (near, None));
                let (at, arrow) = marker_offset(dir * 1024., size);
                assert!(arrow.unwrap().abs_diff_eq(dir, 0.0001));
                assert!(at.normalize().abs_diff_eq(dir, 0.0001));
                assert!(at.length() + TIP * size < SIDE as f32 * 0.5);
            }
        }
    }
}
