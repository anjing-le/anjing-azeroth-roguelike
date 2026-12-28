//! Geometry in the HUD root's logical coordinates. The phone root itself is
//! inset once, so child transforms never double-count the notch or home bar.
use super::{action_bar, touch};
use bevy::{prelude::*, window::PrimaryWindow};

#[derive(Component, Clone, Copy, Debug)]
pub(super) enum Dock {
    Player,
    Encounter,
    Map,
    Campaign,
    Meter(usize),
    Mobility,
}
pub(super) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, arrange.before(bevy::ui::UiSystems::Prepare));
}

pub(super) const PLAYER: Vec2 = Vec2::new(222., 256.);
const MAP: Vec2 = Vec2::new(196., 212.);
const CAMPAIGN: Vec2 = Vec2::new(284., 56.);
pub(super) const MOVE: f32 = 44.;
pub(super) const SIDE: f32 = 0.22;
pub(super) fn meter_width(phone: bool) -> f32 {
    if phone {
        318.
    } else {
        274.
    }
}
pub(super) fn header(phone: bool) -> f32 {
    if phone {
        100.
    } else {
        38.
    }
}
fn meter_size(phone: bool, rows: usize) -> Vec2 {
    Vec2::new(
        meter_width(phone),
        header(phone) + if rows > 0 { 41. * rows as f32 + 6. } else { 0. },
    )
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Placement {
    pub rect: Rect,
    base: Vec2,
    scale: f32,
}
impl Placement {
    fn new(at: Vec2, base: Vec2, scale: f32) -> Self {
        Self {
            rect: Rect {
                min: at,
                max: at + base * scale,
            },
            base,
            scale,
        }
    }
    fn apply(self, node: &mut Node, tf: &mut UiTransform) {
        // Bevy UI scales around the centre by default. Centre the unscaled
        // box on the target centre so its actual hit rectangle stays anchored.
        let tl = self.rect.center() - self.base * 0.5;
        node.position_type = PositionType::Absolute;
        node.left = px(tl.x);
        node.top = px(tl.y);
        node.right = Val::Auto;
        node.bottom = Val::Auto;
        node.margin = UiRect::ZERO;
        node.width = px(self.base.x);
        node.height = px(self.base.y);
        *tf = UiTransform::from_scale(Vec2::splat(self.scale));
    }
}

pub(super) struct Plan {
    pub player: Placement,
    pub encounter: Placement,
    pub map: Placement,
    pub campaign: Placement,
    pub meter: Placement,
    pub mobility: Placement,
    #[cfg(test)]
    pub bar: Rect,
}
impl Plan {
    pub fn new(view: Vec2, scale: f32, phone: bool, rows: usize) -> Self {
        let available = if phone {
            touch::safe_area(view).size()
        } else {
            view
        };
        let canvas = available / scale;
        let (w, h) = (canvas.x, canvas.y);
        let bar = action_bar::geometry(view, canvas, phone);
        let side = (w * SIDE - 4.).max(1.);
        let player_scale = (h * 0.39 / PLAYER.y)
            .min((w * 0.25 - 6.) / PLAYER.x)
            .min(1.23);
        let player = Placement::new(Vec2::splat(2.), PLAYER, player_scale);
        let map_scale = (h * 0.39 / MAP.y).min(1.);
        let map = Placement::new(Vec2::new(w - MAP.x * map_scale - 4., 0.), MAP, map_scale);
        let left_edge = if phone {
            (touch::shortcut_rect(view,0).min.x - touch::safe_area(view).min.x) / scale
        } else {
            map.rect.min.x
        };
        let header=Vec2::new(404.,240.);
        let margin=player.rect.max.x.max(w-left_edge)+6.;
        let hs=((w-2.*margin)/header.x).min(h*0.445/header.y).clamp(0.1,1.);
        let encounter=Placement::new(Vec2::new((w-header.x*hs)*0.5,1.),header,hs);
        let cs = (side / CAMPAIGN.x).min(1.);
        let campaign = Placement::new(Vec2::new(3., h - CAMPAIGN.y * cs - 3.), CAMPAIGN, cs);
        let min_y = if phone {
            let last = touch::shortcut_rect(view, 2);
            map.rect
                .max
                .y
                .max((last.max.y - touch::safe_area(view).min.y) / scale)
        } else {
            map.rect.max.y
        };
        let base = meter_size(phone, rows);
        let move_edge = if phone {
            (view.y * 0.123).clamp(42., 64.) / scale
        } else {
            MOVE * bar.scale
        };
        let reserved = if phone { move_edge + 12. / scale } else { 12. };
        let ms = (side / base.x)
            .min((h - min_y - reserved - 4.) / meter_size(phone, 7).y)
            .clamp(0.05, if phone { 1.22 } else { 1. });
        let meter = Placement::new(canvas - base * ms - Vec2::splat(2.), base, ms);
        let at = if phone {
            Vec2::new(
                w - move_edge - 5.,
                meter.rect.min.y - move_edge - 6. / scale,
            )
        } else {
            Vec2::new(
                w * 0.5 + (bar.width / 2. - MOVE - 4.) * bar.scale,
                h - (MOVE + 21.) * bar.scale,
            )
        };
        let mobility = Placement::new(at, Vec2::splat(MOVE), move_edge / MOVE);
        Self {
            player,
            encounter,
            map,
            campaign,
            meter,
            mobility,
            #[cfg(test)]
            bar: bar.bounds,
        }
    }
}

fn arrange(
    windows: Query<&Window, With<PrimaryWindow>>,
    ui: Res<UiScale>,
    touch: Res<touch::TouchUi>,
    mut nodes: Query<(&Dock, &mut Node, &mut UiTransform)>,
) {
    let Ok(win) = windows.single() else { return };
    let rows = nodes
        .iter()
        .find_map(|(dock, ..)| {
            if let Dock::Meter(n) = dock {
                Some(*n)
            } else {
                None
            }
        })
        .unwrap_or(0);
    let plan = Plan::new(win.size(), ui.0, touch.mobile_layout(), rows);
    for (dock, mut node, mut tf) in &mut nodes {
        let target = match dock {
            Dock::Player => plan.player,
            Dock::Encounter => plan.encounter,
            Dock::Map => plan.map,
            Dock::Campaign => plan.campaign,
            Dock::Meter(_) => plan.meter,
            Dock::Mobility => plan.mobility,
        };
        let (mut n, mut t) = (node.clone(), *tf);
        target.apply(&mut n, &mut t);
        node.set_if_neq(n);
        tf.set_if_neq(t);
    }
}

#[test]
fn six_zones_never_overlap_across_window_phone_and_meter_states() {
    let disjoint = |a: Rect, b: Rect| {
        a.max.x <= b.min.x + 0.01
            || b.max.x <= a.min.x + 0.01
            || a.max.y <= b.min.y + 0.01
            || b.max.y <= a.min.y + 0.01
    };
    for (w, h) in [(640., 400.), (932., 430.), (1280., 720.)] {
        let size = Vec2::new(w, h);
        for phone in [false, true] {
            for rows in [0, 7] {
                for pref in [0.7, 1., 1.4] {
                    let scale = if phone {
                        touch::hud_scale(size, pref)
                    } else {
                        (h / 768. * pref).min(w / 800.)
                    };
                    let available = if phone {
                        touch::safe_area(size).size()
                    } else {
                        size
                    };
                    let canvas = available / scale;
                    let p = Plan::new(size, scale, phone, rows);

                    // Core six zones: top-left player, top-center encounter, top-right map,
                    // bottom-left campaign, bottom-center action bar, bottom-right DPS meter.
                    let mut zones = vec![
                        ("player", p.player.rect),
                        ("encounter", p.encounter.rect),
                        ("map", p.map.rect),
                        ("campaign", p.campaign.rect),
                        ("bar", p.bar),
                        ("meter", p.meter.rect),
                    ];
                    if phone {
                        zones.push(("mobility", p.mobility.rect));
                        let safe = touch::safe_area(size);
                        let stick = touch::stick_rect(size, default());
                        let stick_in_canvas = Rect {
                            min: (stick.min - safe.min) / scale,
                            max: (stick.max - safe.min) / scale,
                        };
                        zones.push(("stick", stick_in_canvas));
                        for idx in 0..3 {
                            let sr = touch::shortcut_rect(size, idx);
                            zones.push((
                                "shortcut",
                                Rect {
                                    min: (sr.min - safe.min) / scale,
                                    max: (sr.max - safe.min) / scale,
                                },
                            ));
                        }
                    } else {
                        assert!(p.bar.contains(p.mobility.rect.center()));
                    }

                    // Every zone stays inside the usable canvas.
                    for &(name, r) in &zones {
                        assert!(
                            r.min.x >= -0.5
                                && r.min.y >= -0.5
                                && r.max.x <= canvas.x + 0.5
                                && r.max.y <= canvas.y + 0.5,
                            "{name} out of canvas {canvas:?} at ({w}x{h}, phone={phone}, rows={rows}, pref={pref}): {r:?}"
                        );
                    }
                    // Every pair of distinct zones is strictly disjoint.
                    for i in 0..zones.len() {
                        for j in (i + 1)..zones.len() {
                            let (na, a) = zones[i];
                            let (nb, b) = zones[j];
                            assert!(
                                disjoint(a, b),
                                "{na} {a:?} overlaps {nb} {b:?} at ({w}x{h}, phone={phone}, rows={rows}, pref={pref})"
                            );
                        }
                    }
                }
            }
        }
    }
}
