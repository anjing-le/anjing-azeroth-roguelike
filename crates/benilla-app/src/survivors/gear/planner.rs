//! One rule per style. Solve on open, show the exact patch, then apply that patch once.
use super::{
    loot_table::ZONES,
    sets::{SLOT_NAMES, TIERS, TIER_NAMES},
    solver::{ARMOR, EMPTY},
    *,
};
use crate::{
    glue::GlueClicks,
    survivors::{
        draft,
        i18n::HudFont,
        panel::*,
        settings::UiFocus,
        styles::{self, STYLES},
        talents::{self, Choices},
        touch,
    },
    ui_talent::Talents,
};
use benilla_formats::TalentCatalog;
use bevy::ui::FocusPolicy;

struct Rule {
    affinity: [u8; 7],
    weapon: usize,
    utility: [bool; 4],
    single: [bool; 3],
}
const fn rule(affinity: [u8; 7], weapon: usize, choices: u8, single: u8) -> Rule {
    Rule {
        affinity,
        weapon,
        utility: [
            choices & 1 != 0,
            choices & 2 != 0,
            choices & 4 != 0,
            choices & 8 != 0,
        ],
        single: [single & 1 != 0, single & 2 != 0, single & 4 != 0],
    }
}
// Columns match TIER_NAMES, row order matches STYLES. Weapon is class-local.
#[rustfmt::skip]
const RULES:[Rule;28]=[
    rule([9,6,4,7,1,2,8],0,0b0111,1), // Mage
    rule([6,5,9,7,1,8,4],1,0b0001,2),
    rule([7,8,4,9,2,3,6],2,0b0111,4),
    rule([5,3,8,6,7,4,9],0,0b1000,1), // Warrior
    rule([8,6,5,9,3,2,7],1,0b0100,2),
    rule([4,1,8,3,9,2,7],2,0b1010,4),
    rule([9,5,8,6,3,2,7],0,0b0010,1), // Paladin
    rule([7,3,8,4,9,5,6],1,0b1010,2),
    rule([6,8,5,7,4,2,9],2,0b0100,4),
    rule([9,7,4,6,2,3,8],0,0b0011,1), // Hunter
    rule([7,6,3,9,2,4,8],1,0b0101,2),
    rule([5,9,8,6,4,7,3],2,0b0011,4),
    rule([7,4,8,6,3,9,5],0,0b0001,1), // Rogue
    rule([9,8,5,7,3,2,6],1,0b0101,2),
    rule([7,6,4,9,3,2,8],2,0b0111,4),
    rule([9,4,6,5,8,2,7],0,0b0010,1), // Priest
    rule([8,6,9,5,4,3,7],1,0b0011,2),
    rule([7,4,6,8,3,9,5],2,0b0101,4),
    rule([8,9,4,7,3,2,6],0,0b0101,1), // Shaman
    rule([6,5,4,8,9,3,7],1,0b1100,2),
    rule([9,5,8,4,7,3,6],2,0b0010,4),
    rule([6,7,8,3,4,9,5],0,0b0001,1), // Warlock
    rule([8,4,6,5,9,3,7],1,0b1010,2),
    rule([7,4,6,9,3,5,8],2,0b0111,4),
    rule([6,7,9,5,3,8,4],0,0b0001,1), // Druid
    rule([7,5,6,8,9,3,4],1,0b1100,2),
    rule([8,5,7,4,3,9,6],2,0b0010,4),
    rule([6,5,8,9,3,7,4],1,0b0101,6), // Frostfire
];

struct Proposal {
    class: usize,
    style: usize,
    gear: [Option<Piece>; 10],
    book: HashMap<String, u8>,
    points: [u8; 3],
    choices: Choices,
    missing: Vec<Piece>,
}

fn propose(a: &AccountSave, ts: &TalentCatalog, style: usize) -> Proposal {
    let class = a.active_class;
    let h = a.hero();
    let build = &STYLES[style];
    let r = &RULES[style];
    let mut gear = [None; 10];
    let stock: solver::Stock = std::array::from_fn(|tier| {
        ARMOR.map(|slot| {
            let p = Piece { class, tier, slot };
            p.owned(h).then(|| p.rank(a))
        })
    });
    let plan = solver::best(&stock, r.affinity);
    // For a tie in the ideal plan, minimize the number of missing pieces.
    let full = stock.map(|row| row.map(|piece| Some(if piece.is_some() { 5 } else { 0 })));
    let ideal = solver::best(&full, r.affinity);
    let mut missing = Vec::new();
    for (i, slot) in ARMOR.into_iter().enumerate() {
        if plan.slots[i] != EMPTY {
            gear[slot] = Some(Piece {
                class,
                tier: plan.slots[i] as usize,
                slot,
            });
        }
        let p = Piece {
            class,
            tier: ideal.slots[i] as usize,
            slot,
        };
        if !p.owned(h) {
            missing.push(p);
        }
    }
    let preferred = Piece {
        class,
        tier: TIERS + r.weapon,
        slot: 9,
    };
    if !preferred.owned(h) {
        missing.push(preferred);
    }
    for slot in [2, 9] {
        gear[slot] = (0..if slot == 9 { TIERS + 3 } else { TIERS })
            .map(|tier| Piece { class, tier, slot })
            .filter(|p| p.owned(h))
            .max_by_key(|p| (*p == preferred, p.weapon().is_some(), p.rank(a)));
    }
    let book = talents::route(ts, build.main, build.off, a.shared_talent_points);
    let allocation = talents::allocation(ts, data::CLASSES[class].id, &book);
    let points = draft::branches(data::CLASSES[class].id).map(|s| allocation[s as usize]);
    Proposal {
        class,
        style,
        gear,
        book,
        points,
        missing,
        choices: Choices {
            utility: r.utility,
            single: r.single,
        },
    }
}

impl Proposal {
    fn commit(self, a: &mut AccountSave) {
        if a.active_class != self.class {
            return;
        }
        let h = a.hero_mut();
        h.equipped_gear = self.gear.map(|p| p.filter(|p| p.owned(h)).map(Piece::key));
        h.talent_loadouts[h.active_loadout] = self.book;
        h.choices[h.active_loadout] = self.choices;
    }
}

#[derive(Component, Copy, Clone)]
enum Action {
    Open,
    Back,
    Forward,
    Accept,
    Cancel,
}
#[derive(Component)]
struct Popup;
#[derive(Resource, Default)]
struct Preview(Option<Proposal>);

pub(in crate::survivors) fn recommend_button(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    x: f32,
    y: f32,
    w: f32,
) {
    p.spawn((
        crate::survivors::menu::button_frame(at(x, y, w, 36.), true),
        Action::Open,
        hud::ScreenPart::Recommend,
    ))
    .with_children(|b| {
        b.spawn((
            at(5., 4., 26., 26.),
            ImageNode::default(),
            hud::SpellIcon(6671),
            FocusPolicy::Pass,
        ));
        b.spawn((
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..at(32., 0., w - 35., 36.)
            },
            FocusPolicy::Pass,
        ))
        .with_child((
            hud::PhoneText(16., 20.),
            hud::centered_bundle(t.font, t.t("Recommend", "推荐配装"), 16., GOLD),
            FocusPolicy::Pass,
        ));
    });
}

pub(in crate::survivors) fn active_sets(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    a: &AccountSave,
    cx: f32,
    y: f32,
) {
    let counts = sets::counts(a.active_class, a.hero());
    p.spawn((
        frame(at(cx - 194., y, 388., 68.), EDGE, DIM),
        FocusPolicy::Pass,
    ))
    .with_children(|b| {
        for (i, (tier, n)) in counts
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, n)| *n > 0)
            .enumerate()
        {
            let x = 7. + (i % 2) as f32 * 190.;
            let top = 1. + (i / 2) as f32 * 16.;
            t.label(
                b,
                at(x, top, 81., 16.),
                format!("{} {n}", text(t.lang, TIER_NAMES[tier])),
                12.,
                GOLD,
            );
            for (k, need) in [2, 4].into_iter().enumerate() {
                t.center(
                    b,
                    at(x + 81. + k as f32 * 49., top, 45., 16.),
                    format!("({}/{need})", n.min(need)),
                    13.,
                    if n >= need { GREEN } else { MUTE },
                );
            }
        }
        if counts.iter().sum::<usize>() == 0 {
            t.center(
                b,
                at(0., 0., 384., 66.),
                t.t("No armor equipped", "尚未穿戴套装防具"),
                15.,
                MUTE,
            );
        }
    });
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Preview>()
        .add_systems(
            Update,
            (click, draw)
                .chain()
                .after(hud::keys)
                .run_if(in_state(Phase::Menu)),
        )
        .add_systems(OnExit(Phase::Menu), close);
}

fn close(
    mut cmd: Commands,
    roots: Query<Entity, With<Popup>>,
    mut preview: ResMut<Preview>,
    mut focus: ResMut<UiFocus>,
) {
    for root in &roots {
        cmd.entity(root).despawn();
    }
    if focus.planning {
        focus.planning = false;
        focus.modal = false;
        preview.0 = None;
    }
}

fn click(
    mut focus: ResMut<UiFocus>,
    clicks: Res<GlueClicks>,
    buttons: Query<(Entity, &Action)>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut preview: ResMut<Preview>,
    mut a: ResMut<AccountSave>,
    ts: Option<Res<Talents>>,
) {
    if focus.typing || (focus.modal && !focus.planning) {
        return;
    }
    let action = if focus.planning && keys.clear_just_pressed(KeyCode::Escape) {
        Action::Cancel
    } else if let Some((_, act)) = buttons.iter().find(|(e, _)| clicks.hit(*e)) {
        *act
    } else {
        return;
    };
    if matches!(action, Action::Cancel | Action::Accept) {
        if let Some(plan) = preview
            .0
            .take()
            .filter(|_| matches!(action, Action::Accept))
        {
            plan.commit(&mut a);
        }
        focus.planning = false;
        focus.modal = false;
        return;
    }
    let Some(ts) = ts else {
        return;
    };
    let h = a.hero();
    let class = &data::CLASSES[a.active_class];
    let options = draft::branches(class.id);
    let mut choices = options.map(|s| s as usize).to_vec();
    if class.id == 8 {
        choices.push(27);
    }
    let index = if let Some(plan) = preview.0.as_ref() {
        let current = choices.iter().position(|s| *s == plan.style).unwrap_or(0);
        let step = if matches!(action, Action::Back) {
            choices.len() - 1
        } else {
            1
        };
        choices[(current + step) % choices.len()]
    } else {
        let points =
            talents::allocation(&ts.catalog, class.id, &h.talent_loadouts[h.active_loadout]);
        if styles::frostfire(&points) {
            27
        } else {
            draft::main_spec(class.id, class.start, &points) as usize
        }
    };
    preview.0 = Some(propose(&a, &ts.catalog, index));
    focus.planning = true;
    focus.modal = true;
}

fn draw(
    mut cmd: Commands,
    roots: Query<Entity, With<Popup>>,
    preview: Res<Preview>,
    ui: Res<touch::TouchUi>,
    a: Res<AccountSave>,
    fonts: Res<HudFont>,
    lang: Res<Locale>,
) {
    if !preview.is_changed() && !lang.is_changed() && !ui.is_changed() {
        return;
    }
    for root in &roots {
        cmd.entity(root).despawn();
    }
    let Some(plan) = &preview.0 else {
        return;
    };
    let t = Theme::new(*lang, &fonts);
    let phone = ui.mobile_layout();
    let h = a.hero();
    cmd.spawn((
        Popup,
        hud::ScreenPart::Popup,
        GlobalZIndex(730),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        Interaction::default(),
        FocusPolicy::Block,
        BackgroundColor(Color::srgba(0., 0., 0., 0.79)),
    ))
    .with_children(|screen| {
        screen
            .spawn(frame(
                Node {
                    width: px(982),
                    height: px(590),
                    ..default()
                },
                GOLD,
                DARK,
            ))
            // The lobby canvas reserves at least 1230 x 768 within its insets.
            .insert(UiTransform::from_scale(Vec2::splat(if phone {
                1.2
            } else {
                1.
            })))
            .with_children(|p| {
                let button =
                    |p: &mut ChildSpawnerCommands, node, large, action, label: &str, active| {
                        if phone {
                            touch::large_button(p, t, large, action, label, active);
                        } else {
                            t.button(p, node, action, label, active);
                        }
                    };
                button(
                    p,
                    at(20., 14., 50., 39.),
                    at(10., 5., 80., 68.),
                    Action::Back,
                    "<",
                    false,
                );
                button(
                    p,
                    at(909., 14., 50., 39.),
                    at(890., 5., 80., 68.),
                    Action::Forward,
                    ">",
                    false,
                );
                t.center(
                    p,
                    at(76., 12., 828., 41.),
                    format!(
                        "{}    ·    {}",
                        t.t("Suggested loadout", "推荐配装"),
                        text(*lang, STYLES[plan.style].name)
                    ),
                    25.,
                    GOLD,
                );
                let points = plan.points;
                let choices = plan
                    .choices
                    .utility
                    .iter()
                    .enumerate()
                    .map(|(i, v)| text(*lang, talents::option_name(i, *v)))
                    .collect::<Vec<_>>()
                    .join("   /   ");
                t.center(
                    p,
                    if phone {
                        at(95., 59., 790., 25.)
                    } else {
                        at(12., 59., 955., 25.)
                    },
                    format!(
                        "{} {}    ·    {} / {} / {}      {choices}",
                        t.t("Plan", "方案"),
                        h.active_loadout + 1,
                        points[0],
                        points[1],
                        points[2]
                    ),
                    if phone { 17. } else { 15. },
                    PALE,
                );
                let forks = plan.choices.single.map(|v| {
                    if v {
                        t.t("Boss", "首领")
                    } else {
                        t.t("Cleave", "清杂")
                    }
                });
                t.center(
                    p,
                    at(12., 87., 955., 23.),
                    format!(
                        "{}    {}    ·    {}",
                        t.t("Specializations", "专精抉择"),
                        forks.join(" / "),
                        t.t("Appearance is preserved", "保留独立幻化")
                    ),
                    14.,
                    MUTE,
                );
                line(p, at(18., 116., 944., 1.), EDGE);
                line(p, at(485., 127., 1., 364.), EDGE);
                for (x, w, title) in [
                    (19., 76., t.t("Slot", "部位")),
                    (94., 174., t.t("Now", "当前")),
                    (272., 210., t.t("Proposed", "确认后")),
                    (
                        495.,
                        470.,
                        t.t(
                            "Missing for the ideal build   ·   Region / Boss",
                            "毕业缺件    ·    对应区域 / 首领",
                        ),
                    ),
                ] {
                    t.label(p, at(x, 126., w, 28.), title, 16., GOLD);
                }
                for (slot, piece) in plan.gear.iter().copied().enumerate() {
                    let y = 158. + slot as f32 * 33.;
                    let old = h.equipped_gear[slot]
                        .as_deref()
                        .and_then(|s| Piece::decode(plan.class, s));
                    t.label(
                        p,
                        at(19., y, 75., 33.),
                        text(*lang, SLOT_NAMES[slot]),
                        14.,
                        MUTE,
                    );
                    for (x, w, item, col) in [
                        (94., 174., old, PALE),
                        (272., 206., piece, if old != piece { GREEN } else { MUTE }),
                    ] {
                        let caption = item.map_or_else(
                            || "–".to_owned(),
                            |p| p.set_name(*lang, h.race).to_owned(),
                        );
                        t.label(
                            p,
                            at(x, y, w, 33.),
                            caption,
                            if phone { 16. } else { 14. },
                            col,
                        );
                    }
                }
                if plan.missing.is_empty() {
                    t.center(
                        p,
                        at(495., 204., 463., 70.),
                        t.t("All recommended items collected", "已集齐推荐装备"),
                        19.,
                        GREEN,
                    );
                }
                for (i, piece) in plan.missing.iter().enumerate() {
                    let y = 155. + i as f32 * 39.;
                    let (zone, boss) = piece.source();
                    t.label(
                        p,
                        at(495., y, 460., 18.),
                        piece.label(*lang, h.race),
                        if phone { 16. } else { 14. },
                        GOLD,
                    );
                    t.label(
                        p,
                        at(495., y + 17., 460., 19.),
                        format!(
                            "{}   /   {}",
                            text(*lang, ZONES[zone].name),
                            text(*lang, ZONES[zone].bosses[boss])
                        ),
                        13.,
                        PALE,
                    );
                }
                line(p, at(18., 507., 944., 1.), EDGE);
                t.label(
                    p,
                    at(19., 522., 510., 46.),
                    t.t(
                        "Replace current gear and talents? Saved presets remain unchanged.",
                        "确认替换当前天赋与穿戴？已保存的三套预设不变。",
                    ),
                    if phone { 17. } else { 15. },
                    PALE,
                );
                button(
                    p,
                    at(566., 527., 174., 40.),
                    at(550., 515., 185., 65.),
                    Action::Cancel,
                    t.t("Cancel", "取消"),
                    false,
                );
                button(
                    p,
                    at(756., 527., 202., 40.),
                    at(753., 515., 210., 65.),
                    Action::Accept,
                    t.t("Apply changes", "确认应用"),
                    true,
                );
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::zones;
    use web_time::{Duration, Instant};

    fn stock(class: usize, kind: &str) -> AccountSave {
        let mut a = AccountSave {
            active_class: class,
            ..default()
        };
        let h = a.hero_mut();
        match kind {
            "empty" => {}
            "3+3+2" => {
                for (i, slot) in ARMOR.into_iter().enumerate() {
                    h.collected_gear.insert(
                        Piece {
                            class,
                            tier: i / 3,
                            slot,
                        }
                        .key(),
                    );
                }
            }
            "full" => {
                for tier in 0..TIERS {
                    for slot in 0..10 {
                        h.collected_gear.insert(Piece { class, tier, slot }.key());
                    }
                }
                h.collected_gear
                    .extend(weapons::pieces(class).map(Piece::key));
                for (i, z) in ZONES.iter().enumerate() {
                    a.max_heroic_by_zone.insert(z.key.into(), (i % 6) as u8);
                }
            }
            _ => unreachable!(),
        }
        a
    }

    #[test]
    fn recommend_all_styles_budgets_and_inventories() {
        let data = benilla_formats::wow_data_or_skip!();
        let mut chain = benilla_formats::open_chain(&data).unwrap();
        let ts = benilla_formats::load_talent_catalog(&mut chain).unwrap();
        for (kind, expected) in [
            ("empty", &[0; 7]),
            ("3+3+2", &[0, 0, 0, 0, 2, 2, 2]),
            ("full", &[0, 0, 0, 0, 0, 4, 4]),
        ] {
            let mut times = Vec::new();
            for (style, build) in STYLES.iter().enumerate() {
                let class = data::CLASSES
                    .iter()
                    .position(|c| draft::branches(c.id).contains(&build.main))
                    .unwrap();
                let mut a = stock(class, kind);
                let branches = draft::branches(data::CLASSES[class].id);
                let mut priority = [0, 1, 2, 3, 4, 5, 6];
                priority.sort_by_key(|&t| std::cmp::Reverse(RULES[style].affinity[t]));
                for budget in 0..=51 {
                    a.shared_talent_points = budget;
                    let start = Instant::now();
                    let plan = propose(&a, &ts, style);
                    times.push(start.elapsed());
                    assert_eq!(plan.points.iter().copied().sum::<u8>(), budget as u8);
                    let off = if style == 27 {
                        budget.saturating_sub(20).min(20)
                    } else {
                        budget.saturating_sub(31)
                    };
                    assert_eq!(
                        plan.points,
                        branches
                            .map(|s| {
                                if s == build.main {
                                    budget - off
                                } else if s == build.off {
                                    off
                                } else {
                                    0
                                }
                            })
                            .map(|p| p as u8)
                    );
                    let mut counts = [0; TIERS];
                    for (slot, p) in plan.gear.iter().enumerate() {
                        let Some(p) = p else { continue };
                        assert!(p.owned(a.hero()) && p.class == class && p.slot == slot);
                        if ARMOR.contains(&slot) {
                            counts[p.tier] += 1;
                        }
                    }
                    if kind == "full" {
                        assert_eq!(counts[priority[0]], 4);
                        assert_eq!(counts[priority[1]], 4);
                        assert_eq!(plan.gear[9].unwrap().tier, TIERS + RULES[style].weapon);
                        assert!(plan.missing.is_empty());
                    } else {
                        let available = ARMOR
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| kind == "3+3+2" && priority[..2].contains(&(i / 3)))
                            .count();
                        assert_eq!(plan.missing.len(), 9 - available);
                    }
                    counts.sort_unstable();
                    assert_eq!(&counts, expected);
                    let mut missing = HashSet::new();
                    for &p in &plan.missing {
                        assert!(missing.insert(p.slot) && !p.owned(a.hero()));
                        assert!(
                            priority[..2].contains(&p.tier)
                                || p.tier == TIERS + RULES[style].weapon
                        );
                        let (zone, boss) = p.source();
                        assert_eq!(zones::index(zones::map(zone)), Some(zone));
                        assert_eq!(zones::bosses(zone)[boss].name, ZONES[zone].bosses[boss].0);
                        assert!(loot_table::drops(class, zone, boss).any(|item| item == p));
                    }
                }
            }
            // Measure the complete proposal, including talents and missing items. Scheduler
            // preemption is visible in the report, not a reason to fail concurrent CI.
            times.sort_unstable();
            assert_eq!(times.len(), 28 * 52);
            eprintln!(
                "{kind}: n={} p50={:?} p99={:?} max={:?} >=1ms={}",
                times.len(),
                times[times.len() / 2],
                times[times.len() * 99 / 100],
                times.last().unwrap(),
                times
                    .iter()
                    .filter(|&&t| t >= Duration::from_millis(1))
                    .count()
            );
        }
    }

    #[test]
    fn preview_is_read_only_until_confirmation_preserves_looks_and_presets() {
        #[derive(Resource, Default)]
        struct AccountChanges(u32);
        let data = benilla_formats::wow_data_or_skip!();
        let mut chain = benilla_formats::open_chain(&data).unwrap();
        let catalog = benilla_formats::load_talent_catalog(&mut chain).unwrap();
        let mut original = stock(0, "full");
        original.shared_talent_points = 51;
        original.hero_mut().active_loadout = 1;
        original.hero_mut().presets[1].name = "Saved build".into();
        original.hero_mut().presets[1].saved = true;
        Piece {
            class: 0,
            tier: 3,
            slot: 0,
        }
        .equip(original.hero_mut(), true);
        let mut app = App::new();
        app.init_resource::<GlueClicks>()
            .init_resource::<UiFocus>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Preview>()
            .init_resource::<AccountChanges>()
            .insert_resource(Talents { catalog })
            .insert_resource(original.clone())
            .add_systems(
                Update,
                (
                    crate::glue::glue_clicks,
                    click,
                    |a: Res<AccountSave>, mut n: ResMut<AccountChanges>| {
                        n.0 += u32::from(a.is_changed());
                    },
                )
                    .chain(),
            );
        app.update();
        let initial = app.world().resource::<AccountChanges>().0;
        let press = |app: &mut App, action| {
            let e = app.world_mut().spawn((action, Interaction::Pressed)).id();
            app.update();
            app.world_mut().entity_mut(e).insert(Interaction::Hovered);
            app.update();
            app.world_mut().despawn(e);
        };
        for action in [
            Action::Open,
            Action::Forward,
            Action::Back,
            Action::Cancel,
            Action::Open,
        ] {
            press(&mut app, action);
            assert_eq!(app.world().resource::<AccountSave>(), &original);
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert!(app.world().resource::<Preview>().0.is_none());
        assert_eq!(app.world().resource::<AccountSave>(), &original);
        press(&mut app, Action::Open);
        assert_eq!(app.world().resource::<AccountChanges>().0, initial);
        let proposed = app.world().resource::<Preview>().0.as_ref().unwrap();
        let mut expected = original;
        let hero = expected.hero_mut();
        hero.equipped_gear = proposed.gear.map(|p| p.map(Piece::key));
        hero.talent_loadouts[1] = proposed.book.clone();
        hero.choices[1] = proposed.choices;
        press(&mut app, Action::Accept);
        assert_eq!(app.world().resource::<AccountChanges>().0, initial + 1);
        assert!(app.world().resource::<Preview>().0.is_none());
        assert_eq!(app.world().resource::<AccountSave>(), &expected);
    }
}
