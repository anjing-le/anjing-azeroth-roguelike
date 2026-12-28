//! Account-wide unlocks, one preferred mount per class. The real mount field
//! delegates the seat, gait, bone attachment and dismount to the unit renderer.
use super::{
    data,
    enemies::Enemy,
    gear::loot_table::ZONES,
    hero::{self, Hero},
    hud,
    i18n::{HudFont, Locale},
    menu::{ArmoryTab, ArmoryTabBody, DragPreview},
    panel::*,
    profile::AccountSave,
    settings::UiFocus,
    Phase, Run,
};
use crate::{
    creature_anim::MovementState,
    glue::GlueClicks,
    net::{FieldChanged, Guid, ObjectStore},
};
use benilla_protocol::{
    field::FIELD_UNIT_MOUNTDISPLAYID,
    messages::{ObjectFields, ObjectType},
};
use bevy::{prelude::*, ui::FocusPolicy};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Copy, Clone)]
enum Source {
    Zone(usize),
    Class(u8),
}
use Source::*;
struct Mount {
    spell: u32,
    display: u32,
    name: (&'static str, &'static str),
    from: Source,
}
#[rustfmt::skip]
const RIDES:[Mount;8]=[
    Mount{spell:17481,display:10718,name:("Rivendare's Deathcharger","瑞文戴尔的死亡战马"),from:Zone(10)},
    Mount{spell:24252,display:15290,name:("Swift Zulian Tiger","迅捷祖利安猛虎"),from:Zone(6)},
    Mount{spell:26656,display:15677,name:("Black Qiraji Battle Tank","黑色其拉作战坦克"),from:Zone(11)},
    Mount{spell:17229,display:10426,name:("Winterspring Frostsaber","冬泉霜刃豹"),from:Zone(8)},
    Mount{spell:23228,display:14338,name:("Swift White Steed","迅捷白马（千金马）"),from:Zone(0)},
    Mount{spell:23250,display:14573,name:("Swift Brown Wolf","迅捷棕狼"),from:Zone(2)},
    Mount{spell:23214,display:14584,name:("Charger","圣骑士战马"),from:Class(2)},
    Mount{spell:23161,display:14554,name:("Dreadsteed","恐惧战马"),from:Class(9)},
];
pub(super) fn name(i: usize, l: Locale) -> &'static str {
    let n = RIDES[i].name;
    l.text(n.0, n.1)
}
#[cfg(test)]
pub(super) fn displays() -> impl Iterator<Item = u32> {
    RIDES.iter().map(|m| m.display)
}
impl Mount {
    fn allows(&self, class: u8) -> bool {
        !matches!(self.from,Class(id) if id!=class)
    }
    fn awarded(&self, zone: usize, class: u8) -> bool {
        match self.from {
            Zone(z) => z == zone,
            Class(id) => id == class,
        }
    }
    fn source(&self, l: Locale) -> String {
        match self.from {
            Zone(z) => {
                let n = ZONES[z].name;
                format!(
                    "{}   ·   {}",
                    l.text(n.0, n.1),
                    l.text("Final chest", "关底宝箱")
                )
            }
            Class(id) => {
                let c = data::CLASSES
                    .iter()
                    .find(|c| c.id == id)
                    .expect("playable class");
                format!(
                    "{}   ·   {}",
                    l.class(c),
                    l.text("Clear a zone", "通关任意区域")
                )
            }
        }
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Stable {
    owned: HashSet<u32>,
    preferred: [Option<u32>; 9],
    dismissed: [bool; 9],
}
impl Stable {
    fn active(&self, class: usize) -> Option<usize> {
        let spell = self.preferred.get(class).copied().flatten()?;
        RIDES.iter().position(|m| {
            m.spell == spell && m.allows(data::CLASSES[class].id) && self.owned.contains(&spell)
        })
    }
    pub fn normalize(&mut self) {
        self.owned.retain(|id| RIDES.iter().any(|m| m.spell == *id));
        for c in 0..self.preferred.len() {
            if self.dismissed[c] || self.active(c).is_none() {
                self.preferred[c] = None;
            }
        }
    }
    pub(super) fn owns(&self, i: usize) -> bool {
        RIDES.get(i).is_some_and(|m| self.owned.contains(&m.spell))
    }
    pub(super) fn grant(&mut self, i: usize) -> bool {
        let m = &RIDES[i];
        if !self.owned.insert(m.spell) {
            return false;
        }
        for (c, def) in data::CLASSES.iter().enumerate() {
            if !self.dismissed[c] && self.preferred[c].is_none() && m.allows(def.id) {
                self.preferred[c] = Some(m.spell);
            }
        }
        true
    }
    fn toggle(&mut self, class: usize, i: usize) {
        let m = &RIDES[i];
        if !self.owned.contains(&m.spell) || !m.allows(data::CLASSES[class].id) {
            return;
        }
        let dismiss = self.active(class) == Some(i);
        self.dismissed[class] = dismiss;
        self.preferred[class] = (!dismiss).then_some(m.spell);
    }
}

pub(super) fn spell(i: usize) -> u32 {
    RIDES[i].spell
}

pub(super) fn available(class: u8) -> impl Iterator<Item = usize> {
    (0..RIDES.len()).filter(move |&i| RIDES[i].allows(class))
}
pub(super) fn source(i: usize, l: Locale) -> String {
    RIDES[i].source(l)
}
pub(super) fn for_boss(zone: usize, class: u8) -> impl Iterator<Item = usize> {
    (0..RIDES.len()).filter(move |&i| RIDES[i].awarded(zone, class))
}
pub(super) fn eligible(i: usize, r: &Run) -> bool {
    !r.training
        && r.daily.is_none()
        && r.journey.hall.is_none()
        && r.journey.floor == 0
        && RIDES
            .get(i)
            .is_some_and(|m| m.awarded(r.journey.zone, r.class.id))
}

pub(super) fn rewards<'a>(r: &'a Run, a: &'a AccountSave) -> impl Iterator<Item = usize> + 'a {
    (0..RIDES.len()).filter(move |&i| eligible(i, r) && !a.mounts.owns(i))
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Ride {
    mounted: bool,
    blocked_until: f32,
    moving: f32,
    idle: f32,
    blend: f32,
}
impl Ride {
    pub fn interrupt(&mut self, now: f32) {
        self.blocked_until = now + 3.;
        self.mounted = false;
        self.moving = 0.;
    }
    fn tick(&mut self, dt: f32, now: f32, moving: bool, close: bool, enabled: bool) {
        if close || !enabled {
            self.interrupt(now);
        } else if moving {
            self.moving += dt;
            self.idle = 0.;
            if now >= self.blocked_until && self.moving >= 1.25 {
                self.mounted = true;
            }
        } else {
            self.moving = 0.;
            self.idle += dt;
            if self.idle >= 2. {
                self.mounted = false;
            }
        }
        let target = if self.mounted { 1. } else { 0. };
        self.blend += (target - self.blend) * (1. - (-9. * dt).exp());
    }
    pub fn lift(&self) -> f32 {
        self.blend * 1.22
    }
    pub fn multiplier(&self) -> f32 {
        1. + self.blend * 0.45
    }
}
pub(super) fn travel(
    phase: Res<State<Phase>>,
    time: Res<Time>,
    mut r: ResMut<Run>,
    a: Res<AccountSave>,
    hero: Query<(&Transform, &MovementState), With<Hero>>,
    enemies: Query<(&Transform, &Enemy)>,
    loading: Res<crate::loading_screen::LoadingScreen>,
) {
    if !matches!(phase.get(), Phase::Playing | Phase::Portal) || r.training || loading.covering() {
        return;
    }
    let Ok((h, mv)) = hero.single() else {
        return;
    };
    let active = a.mounts.active(a.active_class).is_some()
        && !r.opening_chest()
        && r.dead_t.is_none()
        && r.hp > 0.;
    // Slight hysteresis around melee range prevents flickering at the edge.
    let range = if r.ride.mounted { 3.6 } else { 5.2 };
    let close = active
        && enemies.iter().any(|(t, e)| {
            !e.dead
                && !e.orb()
                && e.damage > 0.
                && hero::reach(h.translation, t.translation) < range + e.radius
        });
    let now = r.elapsed;
    r.ride
        .tick(time.delta_secs(), now, mv.speed > 0.1, close, active);
}

#[derive(Component)]
struct Page;
#[derive(Component, Clone, Copy)]
enum Action {
    Preview(usize),
    Choose(usize),
}
#[derive(Resource, Default)]
struct View(Option<usize>);
impl View {
    fn index(&self, a: &AccountSave) -> usize {
        self.0
            .or_else(|| a.mounts.active(a.active_class))
            .unwrap_or_default()
    }
}
pub(super) fn plugin(app: &mut App) {
    app.init_resource::<View>()
        .add_systems(
            Update,
            click
                .before(hud::menu_preview)
                .run_if(in_state(Phase::Menu)),
        )
        .add_systems(
            Update,
            draw.after(hud::fill_icons).run_if(in_state(Phase::Menu)),
        )
        .add_systems(
            Update,
            display
                .after(draw)
                .after(hero::hero_vitals)
                .after(hud::menu_preview),
        );
}
fn display(
    a: Res<AccountSave>,
    r: Res<Run>,
    v: Res<View>,
    phase: Res<State<Phase>>,
    tabs: Query<&ArmoryTabBody>,
    mut actors: Query<(Entity, &Guid, &mut ObjectStore), With<Hero>>,
    mut fields: MessageWriter<FieldChanged>,
) {
    let Ok((entity, guid, mut store)) = actors.single_mut() else {
        return;
    };
    let lobby = *phase.get() == Phase::Menu;
    let index = if lobby {
        tabs.iter()
            .any(|tab| tab.0 == ArmoryTab::Mounts)
            .then(|| v.index(&a))
    } else if r.ride.mounted && !r.training && r.hp > 0. && *phase.get() != Phase::GameOver {
        a.mounts.active(a.active_class)
    } else {
        None
    };
    let old = store.0.unit_mount_display_id();
    let new = index.map_or(0, |i| RIDES[i].display);
    if old == new {
        return;
    }
    store.0.merge(ObjectFields::from_pairs(&[(
        FIELD_UNIT_MOUNTDISPLAYID,
        new,
    )]));
    if !lobby {
        fields.write(FieldChanged {
            entity,
            guid: guid.0,
            kind: ObjectType::Player,
            index: FIELD_UNIT_MOUNTDISPLAYID,
            old,
            new,
        });
    }
}
fn click(
    clicks: Res<GlueClicks>,
    focus: Res<UiFocus>,
    mut view: ResMut<View>,
    buttons: Query<(Entity, &Action)>,
    mut a: ResMut<AccountSave>,
) {
    if focus.modal {
        return;
    }
    let Some(action) = buttons
        .iter()
        .find_map(|(e, x)| clicks.hit(e).then_some(*x))
    else {
        return;
    };
    let class = a.active_class;
    match action {
        Action::Preview(i) => view.0 = Some(i),
        Action::Choose(i) => a.mounts.toggle(class, i),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut cmd: Commands,
    a: Res<AccountSave>,
    v: Res<View>,
    lang: Res<Locale>,
    font: Res<HudFont>,
    tabs: Query<(Entity, &Node, &ArmoryTabBody)>,
    pages: Query<Entity, With<Page>>,
) {
    let Some((root, node, _)) = tabs.iter().find(|(_, _, b)| b.0 == ArmoryTab::Mounts) else {
        return;
    };
    if !pages.is_empty() && !a.is_changed() && !v.is_changed() && !lang.is_changed() {
        return;
    }
    for id in &pages {
        cmd.entity(id).try_despawn();
    }
    let t = Theme::new(*lang, &font);
    let w = width(node);
    let active = a.mounts.active(a.active_class);
    let selected = v.index(&a);
    let side = (w * 0.289).min(342.);
    let mid = w - 2. * side - 24.;
    let x = side + 12.;
    let anchor = |i| if i < 4 { 0. } else { w - side };
    cmd.entity(root).with_children(|body| {
        body.spawn((Page, at(0., 0., w, H))).with_children(|p| {
            for (i, m) in RIDES.iter().enumerate() {
                let owned = a.mounts.owned.contains(&m.spell);
                let on = active == Some(i);
                let highlight = selected == i;
                p.spawn((
                    Button,
                    Action::Preview(i),
                    frame(
                        at(anchor(i), i.rem_euclid(4) as f32 * 123., side, 114.),
                        if highlight { GOLD } else { EDGE },
                        if highlight { SELECT } else { DARK },
                    ),
                ))
                .with_children(|row| {
                    row.spawn((
                        at(14., 17., 48., 48.),
                        hud::SpellIcon(m.spell),
                        ImageNode {
                            color: Color::NONE,
                            ..default()
                        },
                        FocusPolicy::Pass,
                    ));
                    t.label(
                        row,
                        at(76., 12., side - 83., 24.),
                        name(i, *lang),
                        if lang.zh() { 17. } else { 15. },
                        if owned { PALE } else { MUTE },
                    );
                    let status = if on {
                        t.t("Selected", "当前使用")
                    } else if owned {
                        t.t("Collected", "已收藏")
                    } else {
                        t.t("Not collected", "未收集")
                    };
                    t.label(
                        row,
                        at(76., 42., side - 83., 24.),
                        status,
                        14.,
                        if on {
                            GREEN
                        } else if owned {
                            GOLD
                        } else {
                            MUTE
                        },
                    );
                    line(row, at(13., 74., side - 26., 1.), EDGE);
                    t.label(
                        row,
                        at(14., 79., side - 23., 29.),
                        m.source(*lang),
                        13.,
                        PALE,
                    );
                });
            }
            p.spawn(frame(at(x, 0., mid, 52.), EDGE, DARK))
                .with_children(|title| {
                    t.center(
                        title,
                        at(0., 0., mid, 50.),
                        format!(
                            "{}    {} / {}",
                            t.t("Mount collection", "坐骑收藏"),
                            a.mounts.owned.len(),
                            RIDES.len()
                        ),
                        21.,
                        GOLD,
                    );
                });
            p.spawn((at(x, 55., mid, 373.), DragPreview, Interaction::default()));
            p.spawn(frame(at(x, 431., mid, 52.), EDGE, DIM))
                .with_children(|bar| {
                    t.center(
                        bar,
                        at(5., 1., mid - 10., 26.),
                        name(selected, *lang),
                        18.,
                        GOLD,
                    );
                    t.center(
                        bar,
                        at(5., 26., mid - 10., 23.),
                        t.t("Drag to rotate the preview", "拖动角色旋转预览"),
                        13.,
                        PALE,
                    );
                });
            let unlocked = a.mounts.owned.contains(&RIDES[selected].spell);
            let available = RIDES[selected].allows(data::CLASSES[a.active_class].id);
            if available && unlocked {
                let stop = active == Some(selected);
                t.button(
                    p,
                    at(x, 504., mid, 48.),
                    Action::Choose(selected),
                    if stop {
                        t.t("Disable automatic riding", "关闭自动骑乘")
                    } else {
                        t.t("Use on this class", "设为当前职业坐骑")
                    },
                    !stop,
                );
            } else {
                p.spawn(frame(at(x, 504., mid, 48.), EDGE, DIM))
                    .with_children(|bar| {
                        t.center(
                            bar,
                            at(0., 0., mid, 46.),
                            if !unlocked {
                                RIDES[selected].source(*lang)
                            } else {
                                t.t("Class mount", "职业限定坐骑").into()
                            },
                            15.,
                            MUTE,
                        );
                    });
            }
            t.center(
                p,
                at(x, 555., mid, 25.),
                t.t(
                    "Auto-ride on the road   ·   +45% speed",
                    "赶路自动骑乘   ·   移速 +45%",
                ),
                14.,
                PALE,
            );
            for (i, k) in [
                (0, t.t("Collection shared by all classes", "全账号共享收藏")),
                (
                    4,
                    t.t("Earn mounts from final chests", "开启关底宝箱获得坐骑"),
                ),
            ] {
                p.spawn(frame(at(anchor(i), 504., side, 48.), EDGE, DARK))
                    .with_children(|bar| {
                        t.center(bar, at(0., 0., side, 46.), k, 15., MUTE);
                    });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mounts_resolve_their_spell_icons_and_expected_creature_skins() {
        let path = benilla_formats::wow_data_or_skip!();
        let mut c = benilla_formats::open_chain(&path).unwrap();
        let spells = benilla_formats::load_spell_catalog(&mut c).unwrap();
        let creatures = benilla_formats::load_creature_catalog(&mut c).unwrap();
        let mut displays = HashSet::new();
        for (m, skin) in RIDES.iter().zip([
            "MountedDeathKnightBlack_01",
            "PVPRidingTigerSkinOrange",
            "RidingSilithidTankSkinArmoredBlack",
            "RidingTigerSkinLavender",
            "PvPRidingHorseSkinWhite",
            "Tier2RidingDireWolfSkinBrown",
            "PVPWarHorse",
            "HorseSkinEvilRed",
        ]) {
            assert!(displays.insert(m.display));
            let spell = spells.get(m.spell).unwrap();
            let icon = spell.icon.as_deref().unwrap();
            benilla_formats::blp_to_rgba(&c.read(&format!("{icon}.blp")).unwrap()).unwrap();
            let model = creatures.model(m.display).unwrap();
            assert_eq!(model.textures[0].as_deref(), Some(skin), "{}", m.name.0);
        }
        assert_eq!(displays.len(), 8);
    }

    #[test]
    fn final_caches_unlock_the_right_mount_and_ride_changes_the_character_field() {
        use crate::survivors::abilities::tests::battle;
        for (zone, slot) in [(10, 0), (6, 1), (11, 2), (8, 3), (0, 4), (2, 5)] {
            let mut a = AccountSave::default();
            let mut r = Run::default();
            r.journey.zone = zone;
            r.training = true;
            assert_eq!(rewards(&r, &a).count(), 0);
            assert!(a.mounts.owned.is_empty());
            r.training = false;
            r.journey.floor = 1;
            assert_eq!(rewards(&r, &a).count(), 0);
            assert!(a.mounts.owned.is_empty());
            r.journey.floor = 0;
            assert_eq!(rewards(&r, &a).collect::<Vec<_>>(), vec![slot]);
            assert!(a.mounts.grant(slot));
            assert_eq!(rewards(&r, &a).count(), 0);
            assert_eq!(a.mounts.active(0), Some(slot));
            let mut app = battle(r);
            app.insert_resource(a)
                .insert_resource(State::new(Phase::Playing))
                .init_resource::<View>()
                .add_systems(Update, display);
            let w = app.world_mut();
            let hero = w.query_filtered::<Entity, With<Hero>>().single(w).unwrap();
            w.entity_mut(hero).insert(Guid(42));
            let mut run = w.resource_mut::<Run>();
            run.ride.tick(1.25, 1.25, true, false, true);
            assert!((run.ride.multiplier() - 1.45).abs() < 0.001);
            app.update();
            assert_eq!(
                app.world()
                    .get::<ObjectStore>(hero)
                    .unwrap()
                    .0
                    .unit_mount_display_id(),
                RIDES[slot].display
            );
            app.world_mut().resource_mut::<Run>().ride.interrupt(2.);
            app.update();
            assert_eq!(
                app.world()
                    .get::<ObjectStore>(hero)
                    .unwrap()
                    .0
                    .unit_mount_display_id(),
                0
            );
        }
    }

    #[test]
    fn class_restrictions_and_dismissal_survive_later_drops() {
        let mut s = Stable::default();
        assert!(s.grant(6));
        let paladin = data::CLASSES.iter().position(|c| c.id == 2).unwrap();
        assert_eq!(s.active(paladin), Some(6));
        assert_eq!(s.active(0), None);
        assert!(s.grant(0));
        assert_eq!(s.active(0), Some(0));
        s.toggle(0, 0);
        assert!(s.grant(2));
        let mut restored: Stable =
            serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        restored.normalize();
        assert_eq!(restored.active(0), None);
        assert_eq!(restored.active(paladin), Some(6));
        assert!(!restored.grant(6));
    }
    #[test]
    fn melee_resets_the_safe_interval() {
        let mut r = Ride::default();
        r.tick(1.3, 1.3, true, false, true);
        assert!(r.mounted);
        r.tick(0.1, 1.4, true, true, true);
        assert!(!r.mounted);
        r.tick(2., 3.4, true, false, true);
        assert!(!r.mounted);
        r.tick(1.1, 4.5, true, false, true);
        assert!(r.mounted);
    }
}
