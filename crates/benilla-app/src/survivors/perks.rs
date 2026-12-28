//! Account rewards and armory purchases.
use super::{
    companion::PETS,
    hero, hud,
    i18n::{HudFont, Locale},
    menu::{ArmoryTab, ArmoryTabBody},
    panel::*,
    profile::{AccountSave, HeroProfile},
    settings::UiFocus,
    units::{GearCatalog, GearVisual},
    Notice, Phase, Run, RunSetup,
};
use crate::glue::GlueClicks;
use bevy::{prelude::*, ui::FocusPolicy};
type Name = (&'static str, &'static str);
fn tr(l: Locale, n: Name) -> &'static str {
    l.text(n.0, n.1)
}

struct Goal {
    name: (&'static str, &'static str),
    key: &'static str,
    hint: (&'static str, &'static str),
    unlocked: fn(&Run, &AccountSave) -> bool,
}
#[rustfmt::skip]
const GOALS:&[Goal]=&[
    Goal{key:"first_blood",name:("First blood","初试锋芒"),hint:("Defeat 10 enemies in one run","单局击杀 10 个敌人"),unlocked:|r,_|r.kills>=10},
    Goal{key:"slaughter",name:("No quarter","势如破竹"),hint:("Call in an elite pack","触发一次屠戮精英小队"),unlocked:|r,_|r.journey.packs>=1},
    Goal{key:"hunter",name:("Boss hunter","首领猎手"),hint:("Defeat a boss","击败一位首领"),unlocked:|r,_|r.boss_kills>=1},
    Goal{key:"companions",name:("Fetch!","寻宝搭档"),hint:("Have pets fetch 25 pickups in one run","单局伙伴拾取 25 个掉落物"),unlocked:|r,_|r.journey.pet_pickups>=25},
    Goal{key:"specialist",name:("Specialist","专精之路"),hint:("Earn 10 talent points","获得 10 点天赋"),unlocked:|_,a|a.shared_talent_points>=10},
    Goal{key:"wardrobe",name:("Dressed for battle","整装待发"),hint:("Find 5 new pieces for one class","同一职业获得 5 件新装备"),unlocked:|_,a|a.heroes.iter().any(|h|h.collected_gear.len()>=5)},
    Goal{key:"elwynn",name:("Westfall bound","森林卫士"),hint:("Clear Elwynn Forest","通关艾尔文森林"),unlocked:|_,a|a.max_heroic_by_zone.contains_key("elwynn_forest")},
    Goal{key:"march",name:("On the march","远征先锋"),hint:("Clear two regions in one expedition","一次远征连过两区"),unlocked:|r,_|r.journey.regions>=2},
    Goal{key:"hero",name:("Hero of Azeroth","艾泽拉斯的英雄"),hint:("Clear any Heroic region","通关任意英雄区域"),unlocked:|_,a|a.max_heroic_by_zone.values().any(|v|*v>=1)},
    Goal{key:"naxxramas",name:("Fall of the citadel","浮空城的陨落"),hint:("Clear Naxxramas","通关纳克萨玛斯"),unlocked:|_,a|a.max_heroic_by_zone.contains_key("naxxramas")},
    Goal{key:"endless",name:("Two against one","以一敌二"),hint:("Reach Endless floor 3","到达无尽第 3 层"),unlocked:|_,a|a.endless_best_floor>=3},
    Goal{key:"veteran",name:("Against the tide","逆流而上"),hint:("Reach Endless floor 5","到达无尽第 5 层"),unlocked:|_,a|a.endless_best_floor>=5},
    Goal{key:"turbo",name:("Timewalker","穿越时空"),hint:("Clear Naxxramas on Heroic V","通关纳克萨玛斯英雄 V"),unlocked:|_,a|a.max_heroic_by_zone.get("naxxramas")==Some(&5)},
    Goal{key:"codex",name:("Archivist","遗物收藏家"),hint:("Discover every relic","发现全部 141 件遗物"),unlocked:|_,a|a.codex_discovered.len()>=141},
];
pub(super) fn achievement_name(i: usize, l: Locale) -> &'static str {
    let n = GOALS[i].name;
    l.text(n.0, n.1)
}

struct Perk {
    key: &'static str,
    icon: u32,
    name: Name,
    effect: Name,
    cap: u8,
    price: u64,
}
#[rustfmt::skip]
const PERKS:[Perk;9]=[
    Perk{key:"reroll",icon:12051,name:("Second Thoughts","三思"),effect:("Reroll one more hand per run.","每局多一次重抽机会。"),cap:3,price:40},
    Perk{key:"banish",icon:710,name:("Banish","放逐"),effect:("Remove one card from this run's pool.","每局可额外移除一张卡，本局不再出现。"),cap:3,price:50},
    Perk{key:"skip",icon:1856,name:("Skip","跳过"),effect:("Trade one more level-up hand for 20 gold.","每局可额外跳过一次升级选牌，获得 20 金币。"),cap:3,price:40},
    Perk{key:"first_four",icon:1008,name:("Opening Hand","开局手牌"),effect:("Choose from four cards on your first level-up.","首次升级从四张卡牌中选一张。"),cap:1,price:110},
    Perk{key:"sharp_eye",icon:13165,name:("Keen Eye","锐眼"),effect:("+2 points to gear drop rates and +5% card luck per rank.","每级套装掉率提高 2 个百分点，选卡幸运提高 5%。"),cap:5,price:95},
    Perk{key:"long_leash",icon:5118,name:("Long Leash","长绳"),effect:("Pets prioritize loot 4 yards farther per rank.","每级扩大伙伴优先拾取范围 4 码。"),cap:3,price:55},
    Perk{key:"swift_paws",icon:1850,name:("Swift Paws","快爪"),effect:("Pet speed increases by 2 yards per second.","每级提高伙伴移速 2 码 / 秒。"),cap:3,price:50},
    Perk{key:"gold_finder",icon:2580,name:("Gold Finder","寻金者"),effect:("Pets fetch 1 extra gold per pile per rank.","伙伴捡起的每堆金币每级额外增加 1 枚。"),cap:3,price:75},
    Perk{key:"orb_shepherd",icon:5675,name:("Treasure Sweep","寻宝能手"),effect:("Pets attract loot from 1.25 yards farther away.","每级扩大伙伴吸取金币、回血和遗物的半径 1.25 码。"),cap:3,price:60},
];

pub(super) struct Look {
    pub key: &'static str,
    pub name: Name,
    pub display: u32,
    pub slot: usize,
    pub marks: u64,
}
#[rustfmt::skip]
pub(super) const LOOKS:[Look;6]=[
    Look{key:"look.winter",name:("Winter Veil Hat","冬幕节红帽"),display:33998,slot:0,marks:6},
    Look{key:"look.goggles",name:("Ruby Goggles","红宝石护目镜"),display:35042,slot:0,marks:12},
    Look{key:"look.summer",name:("Midsummer Crown","仲夏之冠"),display:35976,slot:0,marks:20},
    Look{key:"look.forest",name:("Forest Mantle","翠林披风"),display:34576,slot:2,marks:6},
    Look{key:"look.scarlet",name:("Crimson Cape","赤红披风"),display:35115,slot:2,marks:12},
    Look{key:"look.violet",name:("Violet Mantle","紫罗兰斗篷"),display:34808,slot:2,marks:20},
];
impl Look {
    fn active(&self, h: &HeroProfile) -> bool {
        (if self.slot == 0 {
            &h.cosmetic_helm
        } else {
            &h.cosmetic_cloak
        })
        .as_deref()
            == Some(self.key)
    }
    fn slot<'a>(&self, h: &'a mut HeroProfile) -> &'a mut Option<String> {
        if self.slot == 0 {
            &mut h.cosmetic_helm
        } else {
            &mut h.cosmetic_cloak
        }
    }
}
pub(super) fn rank(a: &AccountSave, key: &str) -> u8 {
    a.perks
        .get(key)
        .copied()
        .unwrap_or(0)
        .min(PERKS.iter().find(|p| p.key == key).map_or(0, |p| p.cap))
}
pub(super) fn normalize(a: &mut AccountSave) {
    for p in &PERKS {
        if let Some(n) = a.perks.get_mut(p.key) {
            *n = (*n).min(p.cap);
        }
    }
    for hero in &mut a.heroes {
        for (slot, look) in [(0, &mut hero.cosmetic_helm), (2, &mut hero.cosmetic_cloak)] {
            if let Some(k) = look.as_deref() {
                if !a.unlocked_cosmetics.contains(k)
                    || !LOOKS.iter().any(|x| x.slot == slot && x.key == k)
                {
                    *look = None;
                }
            }
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    let mut catalog = app.world_mut().resource_mut::<GearCatalog>();
    for item in &LOOKS {
        catalog.0.insert(
            item.key.into(),
            GearVisual {
                display: item.display,
                inventory_type: if item.slot == 0 { 1 } else { 16 },
                class: 4,
                subclass: 1,
                ..default()
            },
        );
    }
    app.init_resource::<View>()
        .add_systems(OnEnter(Phase::Playing), setup.in_set(RunSetup))
        .add_systems(
            Update,
            observe
                .after(hero::hero_vitals)
                .before(hud::refresh_results)
                .run_if(not(in_state(Phase::Menu))),
        )
        .add_systems(
            Update,
            click
                .before(hud::menu_preview)
                .run_if(in_state(Phase::Menu)),
        )
        .add_systems(
            Update,
            draw.after(hud::fill_icons).run_if(in_state(Phase::Menu)),
        );
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tome {
    Might,
    Stamina,
    Haste,
    Luck,
    Crit,
}
impl Tome {
    pub const ALL: [Self; 5] = [
        Self::Might,
        Self::Stamina,
        Self::Haste,
        Self::Luck,
        Self::Crit,
    ];
    pub fn rank(self, a: &AccountSave) -> u16 {
        a.tomes[self as usize]
    }
    pub fn icon(self) -> u32 {
        [6673, 1243, 12042, 13165, 1459][self as usize]
    }
    pub fn name(self, l: Locale) -> &'static str {
        match self {
            Self::Might => l.text("Tome of Might", "力量秘典"),
            Self::Stamina => l.text("Tome of Stamina", "耐力秘典"),
            Self::Haste => l.text("Tome of Haste", "迅捷秘典"),
            Self::Luck => l.text("Tome of Fortune", "幸运秘典"),
            Self::Crit => l.text("Tome of Precision", "暴击秘典"),
        }
    }
    pub fn effect(self, l: Locale) -> &'static str {
        match self {
            Self::Might => l.text("Damage +1%", "伤害 +1%"),
            Self::Stamina => l.text("Health +1.5%", "生命 +1.5%"),
            Self::Haste => l.text("Haste +0.8%", "急速 +0.8%"),
            Self::Luck => l.text("Luck +1%", "幸运 +1%"),
            Self::Crit => l.text("Critical chance +0.5%", "暴击 +0.5%"),
        }
    }
    // 5,000 / 40,000 / 135,000 ... The largest u16 rank still fits u64.
    pub fn price(rank: u16) -> u64 {
        5_000 * (1 + u64::from(rank)).pow(3)
    }
    fn apply(self, run: &mut Run, a: &AccountSave) {
        let n = f32::from(self.rank(a));
        let b = &mut run.bonuses;
        match self {
            Self::Might => b.might += 0.01 * n,
            Self::Stamina => b.max_hp += 0.015 * n,
            Self::Haste => b.haste += 0.008 * n,
            Self::Luck => b.luck += 0.01 * n,
            Self::Crit => b.crit += 0.005 * n,
        }
    }
}

fn setup(mut run: ResMut<Run>, a: Res<AccountSave>) {
    for tome in Tome::ALL {
        tome.apply(&mut run, &a);
    }
    run.bonuses.luck += 0.05 * f32::from(rank(&a, "sharp_eye"));
    run.bonuses.rerolls += u32::from(rank(&a, "reroll"));
    run.bonuses.banishes += u32::from(rank(&a, "banish"));
    run.bonuses.skips += u32::from(rank(&a, "skip"));
    run.bonuses.first_four |= rank(&a, "first_four") > 0;
}
fn observe(mut run: ResMut<Run>, mut a: ResMut<AccountSave>) {
    if run.training || run.settlement.is_some() {
        return;
    }
    for (i, g) in GOALS.iter().enumerate() {
        if a.achievements.contains(g.key) || !(g.unlocked)(&run, &a) {
            continue;
        }
        a.achievements.insert(g.key.into());
        a.achievement_points = a.achievement_points.saturating_add(10);
        a.marks = a.marks.saturating_add(3);
        run.journey.marks = run.journey.marks.saturating_add(3);
        run.coins(45);
        run.announce(Notice::Achievement(i), 2.1);
    }
}
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum View {
    #[default]
    Perks,
    Pets,
    Looks,
}
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Page(View),
    Learn(usize),
    Pet(usize),
    Wear(usize),
}
impl Perk {
    fn cost(&self, a: &AccountSave) -> u64 {
        self.price * (1 + u64::from(rank(a, self.key)))
    }
}
fn apply(a: &mut AccountSave, action: Action) {
    match action {
        Action::Page(_) => {}
        Action::Learn(i) => {
            let Some(p) = PERKS.get(i) else { return };
            let n = rank(a, p.key);
            let price = p.cost(a);
            if n >= p.cap || a.gold < price {
                return;
            }
            a.gold -= price;
            a.perks.insert(p.key.into(), n + 1);
        }
        Action::Pet(i) => {
            let Some(p) = PETS.get(i) else { return };
            if !a.companions.owned.contains(p.key) {
                if a.marks < p.marks {
                    return;
                }
                a.marks -= p.marks;
                a.companions.owned.insert(p.key.into());
            }
            let active = &mut a.companions.active;
            if let Some(idx) = active.iter().position(|s| s == p.key) {
                active.remove(idx);
            } else if active.len() < 2 {
                active.push(p.key.into());
            }
        }
        Action::Wear(i) => {
            let Some(x) = LOOKS.get(i) else { return };
            if !a.unlocked_cosmetics.contains(x.key) {
                if a.marks < x.marks {
                    return;
                }
                a.marks -= x.marks;
                a.unlocked_cosmetics.insert(x.key.into());
            }
            let on = x.active(a.hero());
            *x.slot(a.hero_mut()) = (!on).then(|| x.key.into());
        }
    }
}
fn click(
    focus: Res<UiFocus>,
    clicks: Res<GlueClicks>,
    buttons: Query<(Entity, &Action)>,
    mut view: ResMut<View>,
    mut a: ResMut<AccountSave>,
) {
    if focus.modal {
        return;
    }
    if let Some(action) = buttons
        .iter()
        .find_map(|(id, x)| clicks.hit(id).then_some(*x))
    {
        if let Action::Page(section) = action {
            *view = section;
        } else {
            apply(&mut a, action);
        }
    }
}

#[derive(Component)]
struct Page;

fn spell(p: &mut ChildSpawnerCommands, n: Node, id: u32) {
    p.spawn((
        n,
        ImageNode {
            color: Color::NONE,
            ..default()
        },
        hud::SpellIcon(id),
        FocusPolicy::Pass,
    ));
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut cmd: Commands,
    tabs: Query<(Entity, &ArmoryTabBody, &Node)>,
    pages: Query<Entity, With<Page>>,
    lang: Res<Locale>,
    font: Res<HudFont>,
    a: Res<AccountSave>,
    v: Res<View>,
    mut images: ResMut<Assets<Image>>,
    mut assets: Option<ResMut<benilla_assets::WorldAssets>>,
    items: Option<Res<crate::entities::ItemDisplays>>,
) {
    let Some((parent, tab, node)) = tabs
        .iter()
        .find(|(_, t, _)| matches!(t.0, ArmoryTab::Achievements | ArmoryTab::Rewards))
    else {
        return;
    };
    if !pages.is_empty()
        && !a.is_changed()
        && !v.is_changed()
        && !lang.is_changed()
        && !items.as_ref().is_some_and(|s| s.is_added())
    {
        return;
    }
    for page in &pages {
        cmd.entity(page).try_despawn();
    }
    let t = Theme::new(*lang, &font);
    let w = width(node);
    cmd.entity(parent).with_children(|r| {
        r.spawn((Page, at(0., 0., w, H))).with_children(|p| {
            if tab.0 == ArmoryTab::Achievements {
                achievements(p, t, &a, w);
                return;
            }
            p.spawn(frame(at(0., 0., w, 66.), EDGE, DARK))
                .with_children(|b| {
                    for (i, (section, title)) in [
                        (View::Perks, t.t("Perks", "特权")),
                        (View::Pets, t.t("Companions", "伙伴")),
                        (View::Looks, t.t("Cosmetics", "外观")),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        t.button(
                            b,
                            at(10. + i as f32 * 110., 13., 105., 38.),
                            Action::Page(section),
                            title,
                            *v == section,
                        );
                    }
                    super::gear::tomes_button(b, t, 340., 13., 114.);
                    t.center(
                        b,
                        at(458., 6., w - 468., 52.),
                        format!(
                            "{} {}    ·    {} {}    ·    {} {}",
                            a.gold,
                            t.t("expedition coins", "远征币"),
                            a.marks,
                            t.t("marks", "印记"),
                            a.achievement_points,
                            t.t("achievement points", "成就点数")
                        ),
                        17.,
                        GOLD,
                    );
                });
            match *v {
                View::Perks => store(p, t, &a, w),
                View::Pets => pets(p, t, &a, w),
                View::Looks => {
                    let mut icon = |id: u32| {
                        let path = items.as_ref()?.catalog.get(id)?.icon.as_ref()?;
                        assets
                            .as_mut()?
                            .sprite_texture(&format!("{path}.blp"), &mut images)
                    };
                    looks(p, t, &a, w, &mut icon);
                }
            }
        });
    });
}

fn achievements(p: &mut ChildSpawnerCommands, t: Theme, a: &AccountSave, w: f32) {
    let total = GOALS
        .iter()
        .filter(|g| a.achievements.contains(g.key))
        .count();
    p.spawn(frame(at(0., 0., w, H), EDGE, DARK))
        .with_children(|b| {
            t.label(
                b,
                at(22., 13., w * 0.49, 36.),
                format!(
                    "{}    {total} / {}     ·     {} {}",
                    t.t("Achievements", "成就"),
                    GOALS.len(),
                    a.achievement_points,
                    t.t("points", "成就点")
                ),
                21.,
                GOLD,
            );
            t.center(
                b,
                at(w * 0.5, 12., w * 0.5 - 17., 38.),
                t.t(
                    "Each awards 10 points, 45 run gold and 3 marks.",
                    "每项首次达成自动获得 10 成就点、45 局内金币、3 印记。",
                ),
                15.,
                PALE,
            );
            let cw = (w - 53.) * 0.5;
            for (i, g) in GOALS.iter().enumerate() {
                let got = a.achievements.contains(g.key);
                let x = 18. + (i % 2) as f32 * (cw + 14.);
                let y = 62. + (i / 2) as f32 * 72.;
                b.spawn(frame(
                    at(x, y, cw, 64.),
                    if got { EDGE } else { DIM },
                    if got { SELECT } else { DIM },
                ))
                .with_children(|r| {
                    t.label(
                        r,
                        at(15., 3., cw - 126., 27.),
                        tr(t.lang, g.name),
                        17.,
                        if got { GOLD } else { PALE },
                    );
                    t.label(
                        r,
                        at(15., 28., cw - 125., 29.),
                        tr(t.lang, g.hint),
                        14.,
                        MUTE,
                    );
                    t.center(
                        r,
                        at(cw - 106., 9., 99., 44.),
                        if got {
                            t.t("Earned", "已达成")
                        } else {
                            t.t("In progress", "未完成")
                        },
                        14.,
                        if got { GREEN } else { MUTE },
                    );
                });
            }
        });
}

fn store(p: &mut ChildSpawnerCommands, t: Theme, a: &AccountSave, w: f32) {
    let cw = (w - 24.) / 3.;
    for (i, x) in PERKS.iter().enumerate() {
        let current = rank(a, x.key);
        let price = x.cost(a);
        let max = current >= x.cap;
        let cost = if max {
            t.t("Max rank", "已满级").into()
        } else {
            format!("{}  {}", price, t.t("expedition coins", "远征币"))
        };
        let left = (i % 3) as f32 * (cw + 12.);
        let top = 78. + (i / 3) as f32 * 158.;
        p.spawn(frame(
            at(left, top, cw, 148.),
            if max { GOLD } else { EDGE },
            DARK,
        ))
        .with_children(|b| {
            spell(b, at(14., 13., 37., 37.), x.icon);
            t.label(
                b,
                at(63., 9., cw - 156., 44.),
                tr(t.lang, x.name),
                19.,
                GOLD,
            );
            t.center(
                b,
                at(cw - 84., 10., 72., 40.),
                format!("{current} / {}", x.cap),
                17.,
                if max { GREEN } else { PALE },
            );
            t.label(
                b,
                at(15., 54., cw - 27., 42.),
                tr(t.lang, x.effect),
                15.,
                PALE,
            );
            t.button(
                b,
                at(15., 102., cw - 32., 33.),
                Action::Learn(i),
                cost,
                !max && a.gold >= price,
            );
        });
    }
    p.spawn(frame(at(0., 551., w, 35.), EDGE, DARK))
        .with_children(|b| {
            t.center(
                b,
                at(15., 1., w - 32., 30.),
                t.t(
                    "Account-wide. Card perks refresh each run and only affect level-up hands.",
                    "特权全账号共享。开局补满次数，选牌特权仅限升级使用。",
                ),
                14.,
                MUTE,
            );
        });
}
fn pets(p: &mut ChildSpawnerCommands, t: Theme, a: &AccountSave, w: f32) {
    let fetch = |key| u32::from(rank(a, key));
    for (i, x) in PETS.iter().enumerate() {
        let got = a.companions.owned.contains(x.key);
        let active = a.companions.active.iter().any(|id| id == x.key);
        let n = if !got {
            format!(
                "{}   ·   {} {}",
                t.t("Adopt", "领养并出战"),
                x.marks,
                t.t("marks", "印记")
            )
        } else if active {
            t.t("Dismiss", "收回").to_owned()
        } else {
            t.t("Summon", "出战").to_owned()
        };
        let cw = (w - 16.) / 2.;
        p.spawn(frame(
            at((cw + 16.) * i as f32, 80., cw, 306.),
            if active { GOLD } else { EDGE },
            DARK,
        ))
        .with_children(|b| {
            spell(b, at(cw * 0.5 - 40., 26., 80., 80.), [4055, 10696][i]);
            t.center(
                b,
                at(15., 127., cw - 30., 37.),
                tr(t.lang, x.name),
                23.,
                GOLD,
            );
            t.center(
                b,
                at(15., 166., cw - 30., 31.),
                if active {
                    t.t("Following", "出战中")
                } else if got {
                    t.t("Resting", "休息中")
                } else {
                    t.t("Not owned", "未拥有")
                },
                16.,
                if active { GREEN } else { MUTE },
            );
            t.button(
                b,
                at(45., 228., cw - 90., 48.),
                Action::Pet(i),
                n,
                active || (!got && a.marks >= x.marks),
            );
        });
    }
    p.spawn(frame(at(0.,400.,w,H-400.),EDGE,DARK)).with_children(|b|{
        t.center(b,at(20.,15.,w-40.,37.),format!("{}    {} / 2",t.t("Following","已出战"),a.companions.active.len()),22.,GOLD);
        t.center(b,at(20.,64.,w-40.,32.),t.t("Pets fetch coins, healing and relics across the arena. Open chests yourself.","伙伴会搜寻全场金币、回血和遗物。宝箱仍需亲自开启。"),17.,PALE);
        let range=16+fetch("long_leash")*4;
        let speed=11+fetch("swift_paws")*2;
        let bonus=fetch("gold_finder");
        let radius=1.1+fetch("orb_shepherd")as f32*1.25;
        t.center(b,at(20.,111.,w-40.,38.),if t.lang.zh(){
            format!("优先 {range} 码    ·    移速 {speed} 码 / 秒    ·    每堆金币 +{bonus}    ·    吸取半径 {radius:.2} 码")
        }else{format!("Priority {range} yd    ·    Speed {speed} yd/s    ·    +{bonus} gold per pile    ·    Pickup {radius:.2} yd")},16.,GREEN);
    });
}

fn looks(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    a: &AccountSave,
    w: f32,
    icon: &mut dyn FnMut(u32) -> Option<Handle<Image>>,
) {
    // Keep the centre of the lobby transparent so the outfit is visible while browsing.
    let cw = (w * 0.31).clamp(326., 398.);
    for (i, x) in LOOKS.iter().enumerate() {
        let owned = a.unlocked_cosmetics.contains(x.key);
        let active = x.active(a.hero());
        let label = if !owned {
            format!(
                "{}   ·   {} {}",
                t.t("Unlock & wear", "解锁并穿戴"),
                x.marks,
                t.t("marks", "印记")
            )
        } else if active {
            t.t("Remove", "移除").into()
        } else {
            t.t("Wear", "穿戴").into()
        };
        let left = if x.slot == 0 { 0. } else { w - cw };
        let top = 79. + (i % 3) as f32 * 171.;
        p.spawn(frame(
            at(left, top, cw, 159.),
            if active { GOLD } else { EDGE },
            DARK,
        ))
        .with_children(|b| {
            if let Some(handle) = icon(x.display) {
                b.spawn((
                    at(17., 19., 54., 54.),
                    ImageNode::new(handle),
                    FocusPolicy::Pass,
                ));
            }
            t.label(
                b,
                at(85., 15., cw - 98., 31.),
                tr(t.lang, x.name),
                18.,
                GOLD,
            );
            t.label(
                b,
                at(85., 46., cw - 98., 29.),
                if active {
                    t.t("Worn", "已穿戴")
                } else if x.slot == 0 {
                    t.t("Head", "头部")
                } else {
                    t.t("Back", "背部")
                },
                15.,
                if active { GREEN } else { PALE },
            );
            t.button(
                b,
                at(18., 98., cw - 36., 42.),
                Action::Wear(i),
                label,
                active || (!owned && a.marks >= x.marks),
            );
        });
    }
    let mid = w - 2. * cw - 24.;
    p.spawn(frame(at(cw + 12., 508., mid, 72.), EDGE, DARK))
        .with_children(|b| {
            t.center(
                b,
                at(12., 4., mid - 26., 60.),
                t.t(
                    "Account-wide appearances. Wear per hero without changing stats.",
                    "账号共享外观，每个职业独立穿戴，不改变属性。",
                ),
                15.,
                PALE,
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awards_and_purchases_are_one_time_and_bounded() {
        let mut app = App::new();
        app.insert_resource(Run {
            kills: 10,
            ..default()
        })
        .init_resource::<AccountSave>()
        .add_systems(Update, observe);
        app.update();
        app.update();
        let mut a = app.world().resource::<AccountSave>().clone();
        assert_eq!((a.achievement_points, a.gold, a.marks), (10, 0, 3));
        assert_eq!(app.world().resource::<Run>().run_gold, 45);
        apply(&mut a, Action::Learn(0));
        assert_eq!(rank(&a, "reroll"), 0);
        a.gold = 45;
        apply(&mut a, Action::Learn(0));
        apply(&mut a, Action::Learn(0));
        assert_eq!((a.gold, rank(&a, "reroll")), (5, 1));
        apply(&mut a, Action::Pet(1));
        assert_eq!(a.companions.active, ["squirrel"]);
        a.marks = 32;
        apply(&mut a, Action::Pet(1));
        apply(&mut a, Action::Wear(1));
        assert_eq!(a.marks, 0);
        assert_eq!(a.companions.active, ["squirrel", "whelp"]);
        assert!(LOOKS[1].active(a.hero()));
        assert!(a.hero().equipped_gear.iter().all(Option::is_none));
        let mut b = AccountSave::from_json(&a.to_json().unwrap()).unwrap();
        assert_eq!(a, b);
        b.active_class = 7;
        assert!(!LOOKS[1].active(b.hero()));
        apply(&mut b, Action::Wear(1));
        assert!(LOOKS[1].active(b.hero()));
        apply(&mut b, Action::Wear(1));
        assert!(!LOOKS[1].active(b.hero()));
        b.gold = 50_000;
        for (i, p) in PERKS.iter().enumerate() {
            for _ in 0..p.cap {
                apply(&mut b, Action::Learn(i));
            }
            assert_eq!(rank(&b, p.key), p.cap);
            let left = b.gold;
            apply(&mut b, Action::Learn(i));
            assert_eq!(b.gold, left);
        }
        app.insert_resource(b)
            .init_resource::<Run>()
            .add_systems(Update, setup);
        app.update();
        let r = &app.world().resource::<Run>().bonuses;
        assert!(r.first_four);
        assert_eq!((r.rerolls, r.banishes, r.skips), (3, 3, 3));
    }

    #[test]
    fn tomes_are_shared_by_every_class_and_stack_with_keen_eye() {
        let mut a = AccountSave {
            tomes: [1, 2, 3, 4, 5],
            ..default()
        };
        a.perks.insert("sharp_eye".into(), 2);
        for class in super::super::data::CLASSES {
            let mut app = App::new();
            app.insert_resource(a.clone())
                .insert_resource(Run { class, ..default() })
                .add_systems(Update, setup);
            app.update();
            let b = &app.world().resource::<Run>().bonuses;
            for (actual, want) in [
                (b.might, 0.01),
                (b.max_hp, 0.03),
                (b.haste, 0.024),
                (b.crit, 0.025),
                (b.luck, 0.14),
            ] {
                assert!((actual - want).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn spell_icons_can_be_read_from_the_archive() {
        let path = benilla_formats::wow_data_or_skip!();
        let mut c = benilla_formats::open_chain(&path).unwrap();
        let spells = benilla_formats::load_spell_catalog(&mut c).unwrap();
        for id in PERKS
            .iter()
            .map(|p| p.icon)
            .chain(Tome::ALL.map(Tome::icon))
        {
            let icon = spells.get(id).unwrap().icon.as_ref().unwrap();
            assert!(c.read(&format!("{icon}.blp")).is_ok(), "{icon}");
        }
    }
}
