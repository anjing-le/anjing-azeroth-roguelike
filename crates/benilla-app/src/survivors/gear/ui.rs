//! The three gear pages are children of the existing armory tab. No extra camera or UI root.
use super::{
    codex::{self, Relic, CATEGORIES},
    loot_table::{self, Entry, TIMES, ZONES},
    sets::{self, SLOTS, SLOT_NAMES, TIERS, TIER_NAMES},
    *,
};
use crate::{
    glue::GlueClicks,
    survivors::{
        i18n::HudFont,
        menu::{ArmoryTab, ArmoryTabBody, DifficultyPick},
        panel::*,
        settings::UiFocus,
    },
};
use bevy::ui::FocusPolicy;

#[derive(Component)]
struct Page;

#[derive(Resource, Default)]
struct View {
    tier: usize,
    slot: usize,
    preview: bool,
    zone: usize,
    group: usize,
    choice: usize,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::survivors) enum Action {
    Piece(usize, usize),
    Wear,
    Look,
    Outfit(bool),
    Clear,
    Preview,
    Zone(usize),
    Group(usize),
    Select(usize),
    Track,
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
        );
}

fn missing(a: &AccountSave) -> Vec<Piece> {
    let mut items = Vec::new();
    for tier in 1..TIERS {
        for slot in 0..SLOTS {
            let p = Piece {
                class: a.active_class,
                tier,
                slot,
            };
            if !p.owned(a.hero())
                && loot_table::sources(tier, slot)
                    .any(|(z, _)| a.unlocked_zones.iter().any(|s| s == ZONES[z].key))
            {
                items.push(p);
            }
        }
    }
    items
}

fn apply(v: &mut View, a: &mut AccountSave, action: Action) {
    let p = Piece {
        class: a.active_class,
        tier: v.tier,
        slot: v.slot,
    };
    match action {
        Action::Piece(t, s) => {
            v.tier = t;
            v.slot = s;
        }
        Action::Wear | Action::Look => p.equip(a.hero_mut(), action == Action::Look),
        Action::Preview => v.preview = !v.preview,
        Action::Outfit(look) => {
            for slot in 0..SLOTS {
                let part = Piece { slot, ..p };
                if !part.owned(a.hero()) {
                    continue;
                }
                let h = a.hero_mut();
                if look {
                    h.transmog_gear[slot] = Some(part.key());
                    if slot == 0 {
                        h.cosmetic_helm = None;
                    }
                    if slot == 2 {
                        h.cosmetic_cloak = None;
                    }
                } else {
                    h.equipped_gear[slot] = Some(part.key());
                }
            }
        }
        Action::Clear => {
            let h = a.hero_mut();
            h.transmog_gear = default();
            h.cosmetic_helm = None;
            h.cosmetic_cloak = None;
        }
        Action::Zone(z) => v.zone = z,
        Action::Group(g) => {
            v.group = g;
            v.choice = 0;
        }
        Action::Select(i) => v.choice = i,
        Action::Track => {
            let list = missing(a);
            if !list.is_empty() {
                let i = list
                    .iter()
                    .position(|x| *x == p)
                    .map_or(0, |i| (i + 1) % list.len());
                v.tier = list[i].tier;
                v.slot = list[i].slot;
            }
        }
    }
}

fn click(
    focus: Res<UiFocus>,
    clicks: Res<GlueClicks>,
    mut v: ResMut<View>,
    mut a: ResMut<AccountSave>,
    buttons: Query<(Entity, &Action)>,
) {
    if focus.modal {
        return;
    }
    if let Some((_, action)) = buttons.iter().find(|(e, _)| clicks.hit(*e)) {
        apply(&mut v, &mut a, *action);
    }
}

struct Icons<'a> {
    items: &'a benilla_formats::ItemDisplayCatalog,
    assets: &'a mut benilla_assets::WorldAssets,
    images: &'a mut Assets<Image>,
}
impl Icons<'_> {
    fn item(&mut self, p: &mut ChildSpawnerCommands, node: Node, id: u32, bright: bool) {
        if let Some(image) = self
            .items
            .get(id)
            .and_then(|row| row.icon.as_ref())
            .and_then(|icon| {
                self.assets
                    .sprite_texture(&format!("{icon}.blp"), self.images)
            })
        {
            p.spawn((
                node,
                ImageNode {
                    image,
                    color: if bright {
                        Color::WHITE
                    } else {
                        Color::srgb(0.38, 0.38, 0.38)
                    },
                    ..default()
                },
                FocusPolicy::Pass,
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut cmd: Commands,
    tab: Query<(Entity, &ArmoryTabBody, &Node)>,
    pages: Query<Entity, With<Page>>,
    lang: Res<Locale>,
    font: Res<HudFont>,
    v: Res<View>,
    a: Res<AccountSave>,
    mut images: ResMut<Assets<Image>>,
    assets: Option<ResMut<benilla_assets::WorldAssets>>,
    items: Option<Res<crate::entities::ItemDisplays>>,
    spells: Option<Res<crate::ui_action::Spells>>,
    difficulty: Res<DifficultyPick>,
) {
    let Some((parent, tab, node)) = tab.iter().find(|(_, t, _)| {
        matches!(
            t.0,
            ArmoryTab::Collection | ArmoryTab::Drops | ArmoryTab::Codex
        )
    }) else {
        return;
    };
    if !pages.is_empty()
        && !v.is_changed()
        && !a.is_changed()
        && !lang.is_changed()
        && !difficulty.is_changed()
        && !spells.as_ref().is_some_and(|s| s.is_added())
    {
        return;
    }
    let (Some(mut assets), Some(items)) = (assets, items) else {
        return;
    };
    let mut icons = Icons {
        items: &items.catalog,
        assets: &mut assets,
        images: &mut images,
    };
    for page in &pages {
        cmd.entity(page).despawn();
    }
    let t = Theme::new(*lang, &font);
    let w = width(node);
    let child = cmd
        .spawn((Page, at(0., 0., w, H)))
        .with_children(|p| match tab.0 {
            ArmoryTab::Collection => collection(p, t, &a, &v, w, &mut icons),
            ArmoryTab::Drops => drops(p, t, &a, &v, w, &mut icons, &difficulty.0),
            ArmoryTab::Codex => codex_page(p, t, &a, &v, w, &mut icons, spells.as_deref()),
            _ => {}
        })
        .id();
    cmd.entity(parent).add_child(child);
}

fn collection(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    a: &AccountSave,
    v: &View,
    w: f32,
    icons: &mut Icons,
) {
    let c = a.active_class;
    let h = a.hero();
    let side = 322.;
    let left = if v.preview { side } else { w - side - 14. };
    let selected = Piece {
        class: c,
        tier: v.tier,
        slot: v.slot,
    };
    let counts = sets::counts(c, h);
    if v.preview {
        p.spawn((
            at(side, 0., w - 2. * side, H),
            crate::survivors::menu::DragPreview,
            Interaction::default(),
        ));
    }
    let name = t.lang.class(&data::CLASSES[c]);
    let missing = missing(a);
    p.spawn(frame(at(0., 0., left, H), EDGE, DARK))
        .with_children(|l| {
            t.label(
                l,
                at(18., 10., left - 132., 30.),
                format!(
                    "{}  ·  {}   {}/70",
                    name,
                    t.t("Sets", "收藏"),
                    h.collected_gear.len()
                ),
                20.,
                GOLD,
            );
            t.button(
                l,
                at(left - 120., 9., 104., 33.),
                Action::Preview,
                if v.preview {
                    t.t("Matrix", "完整矩阵")
                } else {
                    t.t("3D view", "试衣间")
                },
                v.preview,
            );
            if v.preview {
                let cell = (left - 30.) / 5.;
                for (tier, n) in counts.into_iter().enumerate() {
                    let piece = Piece { tier, ..selected };
                    let name = format!(
                        "{}    {}    {}/10",
                        text(t.lang, TIER_NAMES[tier]),
                        piece.set_name(t.lang, h.race),
                        n
                    );
                    t.button(
                        l,
                        at(16., 56. + tier as f32 * 39., left - 32., 34.),
                        Action::Piece(tier, v.slot),
                        name,
                        v.tier == tier,
                    );
                }
                for (s, slot_name) in SLOT_NAMES.iter().enumerate() {
                    let (x, y) = (16. + (s % 5) as f32 * cell, 340. + (s / 5) as f32 * 74.);
                    let part = Piece {
                        slot: s,
                        ..selected
                    };
                    t.center(l, at(x, y, cell, 18.), text(t.lang, *slot_name), 12., MUTE);
                    cell_button(l, t, h, part, part == selected, x + 6., y + 22., icons);
                }
            } else {
                let cell = (left - 134.) / 10.;
                for (i, n) in SLOT_NAMES.iter().enumerate() {
                    t.center(
                        l,
                        at(116. + i as f32 * cell, 53., cell, 20.),
                        text(t.lang, *n),
                        13.,
                        MUTE,
                    );
                }
                for tier in 0..TIERS {
                    let y = 81. + tier as f32 * 55.;
                    let piece = Piece { tier, ..selected };
                    let col = sets::color(tier);
                    t.label(
                        l,
                        at(14., y, 102., 21.),
                        piece.set_name(t.lang, h.race),
                        14.,
                        col,
                    );
                    t.label(
                        l,
                        at(14., y + 22., 102., 20.),
                        format!("{}  {}/10", text(t.lang, TIER_NAMES[tier]), counts[tier]),
                        12.,
                        MUTE,
                    );
                    for s in 0..SLOTS {
                        let part = Piece { slot: s, ..piece };
                        cell_button(
                            l,
                            t,
                            h,
                            part,
                            part == selected,
                            116. + s as f32 * cell + (cell - 44.) / 2.,
                            y,
                            icons,
                        );
                    }
                }
                t.label(
                    l,
                    at(15., 466., left - 30., 20.),
                    t.t(
                        "W  Equipped     L  Pinned look     Dim  Undiscovered",
                        "穿  已穿戴       观  已固定外观       暗色  未收藏",
                    ),
                    14.,
                    MUTE,
                );
            }
            line(l, at(15., 498., left - 30., 1.), EDGE);
            t.label(
                l,
                at(15., 508., left - 30., 20.),
                format!(
                    "{}   {}",
                    t.t("Missing in open regions", "已开放区域尚缺"),
                    missing.len()
                ),
                15.,
                GOLD,
            );
            t.button(
                l,
                at(15., 538., left - 30., 32.),
                Action::Track,
                if missing.is_empty() {
                    t.t("All collected", "已全部收集")
                } else {
                    t.t("Track next missing piece", "追踪下一件缺失装备")
                },
                false,
            );
        });
    p.spawn(frame(at(w - side, 0., side, H), EDGE, DARK))
        .with_children(|b| {
            let x = 16.;
            let sw = side - 2. * x;
            let col = sets::color(v.tier);
            let key = selected.key();
            let owned = selected.owned(h);
            icons.item(
                b,
                at(x, 16., 52., 52.),
                selected.visual(h.race).display,
                true,
            );
            t.label(
                b,
                at(80., 10., sw - 62., 46.),
                selected.label(t.lang, h.race),
                17.,
                col,
            );
            t.label(
                b,
                at(80., 50., sw - 62., 20.),
                if owned {
                    t.t("Collected", "已收藏")
                } else {
                    t.t("Not found", "尚未获得")
                },
                14.,
                if owned { GREEN } else { MUTE },
            );
            let (attack, hp) = sets::stats(v.tier, v.slot);
            t.label(
                b,
                at(x, 80., sw, 24.),
                format!(
                    "{} +{}%      {} +{}%",
                    t.t("Damage", "伤害"),
                    attack,
                    t.t("Max HP", "生命上限"),
                    hp
                ),
                16.,
                PALE,
            );
            line(b, at(x, 114., sw, 1.), EDGE);
            t.label(
                b,
                at(x, 123., sw, 25.),
                format!(
                    "{}   ·   {}/10",
                    selected.set_name(t.lang, h.race),
                    counts[v.tier]
                ),
                18.,
                col,
            );
            for (i, bonus) in sets::BONUSES[v.tier].iter().enumerate() {
                let n = 2 * (i + 1);
                t.label(
                    b,
                    at(x, 151. + i as f32 * 41., sw, 39.),
                    format!("({n})  {}", text(t.lang, *bonus)),
                    15.,
                    if counts[v.tier] >= n { GREEN } else { MUTE },
                );
            }
            line(b, at(x, 282., sw, 1.), EDGE);
            t.label(
                b,
                at(x, 292., sw, 22.),
                t.t("Sources", "获取途径"),
                16.,
                GOLD,
            );
            if v.tier == 0 {
                t.label(
                    b,
                    at(x, 318., sw, 28.),
                    t.t("Starter collection", "创建角色时获得"),
                    15.,
                    PALE,
                );
            }
            for (n, (zone, boss)) in loot_table::sources(v.tier, v.slot).enumerate() {
                let z = &ZONES[zone];
                t.label(
                    b,
                    at(x, 315. + n as f32 * 37., sw, 37.),
                    format!(
                        "{} · {}",
                        text(t.lang, z.name),
                        text(t.lang, z.bosses[boss])
                    ),
                    14.,
                    PALE,
                );
            }
            let ww = (sw - 10.) / 2.;
            if owned {
                let worn = h.equipped_gear[v.slot].as_ref() == Some(&key);
                let pinned = h.transmog_gear[v.slot].as_ref() == Some(&key);
                t.button(
                    b,
                    at(x, 399., ww, 36.),
                    Action::Wear,
                    if worn {
                        t.t("Unequip", "脱下")
                    } else {
                        t.t("Equip", "穿 · 装备")
                    },
                    worn,
                );
                t.button(
                    b,
                    at(x + ww + 10., 399., ww, 36.),
                    Action::Look,
                    if pinned {
                        t.t("Unpin", "解除幻化")
                    } else {
                        t.t("Use look", "观 · 幻化")
                    },
                    pinned,
                );
            } else {
                t.center(
                    b,
                    at(x, 399., sw, 36.),
                    t.t("Open the boss chest to collect", "开启对应首领宝箱获取"),
                    15.,
                    MUTE,
                );
            }
            t.button(
                b,
                at(x, 447., ww, 34.),
                Action::Outfit(false),
                t.t("Equip set", "穿戴已收集套装"),
                false,
            );
            t.button(
                b,
                at(x + ww + 10., 447., ww, 34.),
                Action::Outfit(true),
                t.t("Use set look", "幻化已收集套装"),
                false,
            );
            t.button(
                b,
                at(x, 491., sw, 34.),
                Action::Clear,
                t.t("Clear all looks", "清空所有幻化"),
                false,
            );
            t.center(
                b,
                at(x, 531., sw, 43.),
                t.t(
                    "Only worn pieces grant stats.\nPinned looks stay when gear changes.",
                    "只有穿戴才获得属性和套装效果。\n固定的外观不随装备更换。",
                ),
                13.,
                MUTE,
            );
        });
}

#[allow(clippy::too_many_arguments)]
fn cell_button(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    h: &crate::survivors::profile::HeroProfile,
    part: Piece,
    selected: bool,
    x: f32,
    y: f32,
    icons: &mut Icons,
) {
    let key = part.key();
    let worn = h.equipped_gear[part.slot].as_ref() == Some(&key);
    let pinned = h.transmog_gear[part.slot].as_ref() == Some(&key);
    let owned = part.owned(h);
    let edge = if selected {
        GOLD
    } else if owned {
        sets::color(part.tier)
    } else {
        Color::srgb(0.3, 0.27, 0.26)
    };
    p.spawn((
        Button,
        Action::Piece(part.tier, part.slot),
        frame(
            at(x, y, 44., 44.),
            edge,
            if selected { SELECT } else { DIM },
        ),
    ))
    .with_children(|b| {
        icons.item(b, at(3., 3., 36., 36.), part.visual(h.race).display, owned);
        if pinned || worn {
            b.spawn((
                at(0., 27., 42., 15.),
                BackgroundColor(DARK),
                FocusPolicy::Pass,
            ));
            let s = match (worn, pinned) {
                (true, true) => t.t("W L", "穿 观"),
                (true, _) => t.t("W", "穿"),
                _ => t.t("L", "观"),
            };
            t.center(
                b,
                at(0., 27., 42., 15.),
                s,
                12.,
                if pinned { GOLD } else { GREEN },
            );
        }
    });
}

fn count(a: &AccountSave, zone: usize) -> (usize, usize) {
    let mut total = 0;
    let mut found = 0;
    for b in 0..5 {
        for slot in loot_table::slots(zone, b) {
            total += 1;
            found += usize::from(
                Piece {
                    class: a.active_class,
                    tier: ZONES[zone].tier,
                    slot,
                }
                .owned(a.hero()),
            );
        }
    }
    (found, total)
}

fn drops(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    a: &AccountSave,
    v: &View,
    w: f32,
    icons: &mut Icons,
    difficulty: &str,
) {
    let side = 323.;
    let class = a.active_class;
    let h = a.hero();
    let z = &ZONES[v.zone];
    let mult = loot_table::multiplier(difficulty);
    let tier = z.tier;
    let color = sets::color(tier);
    p.spawn(frame(at(0., 0., side, H), EDGE, DARK))
        .with_children(|l| {
            t.label(
                l,
                at(16., 8., side - 32., 31.),
                t.t("Regions  ·  Set progress", "区域  ·  套装收集进度"),
                19.,
                GOLD,
            );
            for (i, zone) in ZONES.iter().enumerate() {
                let owned = a.unlocked_zones.iter().any(|s| s == zone.key);
                let (n, d) = count(a, i);
                l.spawn((
                    Button,
                    Action::Zone(i),
                    frame(
                        at(12., 45. + i as f32 * 41., side - 24., 36.),
                        if v.zone == i { GOLD } else { EDGE },
                        if v.zone == i { SELECT } else { DIM },
                    ),
                ))
                .with_children(|row| {
                    t.label(
                        row,
                        at(9., 1., 177., 32.),
                        format!("{:02}   {}", i + 1, text(t.lang, zone.name)),
                        14.,
                        if owned { PALE } else { MUTE },
                    );
                    t.center(
                        row,
                        at(186., 1., 68., 32.),
                        text(t.lang, TIER_NAMES[zone.tier]),
                        12.,
                        sets::color(zone.tier),
                    );
                    t.center(
                        row,
                        at(251., 1., 43., 32.),
                        format!("{n}/{d}"),
                        13.,
                        if n == d { GREEN } else { PALE },
                    );
                });
            }
        });
    let rw = w - side - 14.;
    p.spawn(frame(at(w-rw,0.,rw,H),EDGE,DARK)).with_children(|r|{
        let set=Piece{class,tier,slot:0}.set_name(t.lang,h.race);
        t.label(r,at(20.,10.,rw-150.,33.),format!("{}  ·  {}",text(t.lang,z.name),set),21.,color);
        let open=a.unlocked_zones.iter().any(|s|s==z.key);
        t.center(r,at(rw-145.,12.,130.,29.),if open{t.t("Open","已解锁")}else{t.t("Locked","尚未解锁")},15.,if open{GREEN}else{MUTE});
        let x=rw*0.376;
        for (left,width,label) in [
            (18.,x-18.,t.t("Time   /   Boss","时间   /   首领")),
            (x,rw*0.236,t.t("Item","掉落部位")),
            (rw*0.615,rw*0.138,t.t("Target","长期掉率")),
            (rw*0.75,rw*0.13,t.t("Next","下一箱")),
            (rw*0.875,rw*0.112,t.t("Owned","已获得")),
        ]{t.label(r,at(left,50.,width,23.),label,14.,MUTE);}
        for (b,time) in TIMES.iter().enumerate(){
            let y=80.+b as f32*81.;
            r.spawn(frame(at(10.,y,rw-20.,77.),if b==4{EDGE}else{Color::srgb(0.21,0.16,0.10)},DIM)).with_children(|row|{
                t.label(row,at(8.,2.,49.,70.),format!("{}:{:02}",time/60,time%60),15.,GOLD);
                t.label(row,at(61.,2.,x-77.,70.),text(t.lang,z.bosses[b]),15.,if b==4{GOLD}else{PALE});
                for (j,slot) in loot_table::slots(v.zone,b).enumerate(){
                    let top=if v.zone==10{3.+j as f32*36.}else{21.};
                    let piece=Piece{class,tier,slot};
                    let entry=Entry{piece,zone:v.zone,boss:b};
                    let got=piece.owned(h);
                    icons.item(row,at(x-10.,top+1.,31.,31.),piece.visual(h.race).display,true);
                    t.label(row,at(x+28.,top,rw*0.21-34.,32.),text(t.lang,SLOT_NAMES[slot]),15.,color);
                    t.label(row,at(rw*0.615-9.,top,82.,32.),format!("{:.1}%",100.*entry.target(a,mult)),15.,PALE);
                    t.label(row,at(rw*0.75-10.,top,82.,32.),format!("{:.1}%",100.*entry.next(a,mult)),15.,GOLD);
                    t.label(row,at(rw*0.875-10.,top,74.,32.),if got{t.t("Yes","已收藏")}else{t.t("No","未获得")},14.,if got{GREEN}else{MUTE});
                }
            });
        }
        line(r,at(15.,493.,rw-30.,1.),EDGE);
        t.label(r,at(20.,501.,rw-40.,32.),format!("{}  ·  {} ×{mult:.1}   ·   {} +{}%",t.t("PRD protection","伪随机掉落保护"),t.t("Difficulty","难度"),t.t("Keen Eye","锐眼"),2*a.perks.get("sharp_eye").copied().unwrap_or(0).min(5)),16.,GOLD);
        t.label(r,at(20.,530.,rw-40.,43.),t.t("Each miss raises the next chance for that item and boss across runs. A drop resets it. Duplicates yield gold.","单个首领、单件装备独立累积。未掉落时下一箱概率提高，跨局保留，掉落后重置。重复装备自动折为金币。"),14.,MUTE);
    });
}

#[allow(clippy::too_many_arguments)]
fn codex_page(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    a: &AccountSave,
    v: &View,
    w: f32,
    icons: &mut Icons,
    spells: Option<&crate::ui_action::Spells>,
) {
    let class = a.active_class;
    let all = codex::TOTAL;
    let discovered = |r: Relic| a.codex_discovered.contains(&r.key());
    let unlocked = (0..all).filter(|i| discovered(Relic(*i))).count();
    let group = codex::category(v.group, class);
    let chosen = group.get(v.choice).copied().unwrap_or(group[0]);
    let left = w - 344.;
    p.spawn(frame(at(0., 0., left, H), EDGE, DARK))
        .with_children(|l| {
            t.label(
                l,
                at(19., 12., left - 38., 31.),
                format!(
                    "{}    {unlocked} / {all}    ·    {}",
                    t.t("Relic codex", "遗物图鉴"),
                    t.lang.class(&data::CLASSES[class])
                ),
                21.,
                GOLD,
            );
            let bw = (left - 34.) / 4.;
            for (i, tab) in CATEGORIES.iter().enumerate() {
                let list = codex::category(i, class);
                let n = list.iter().filter(|r| discovered(**r)).count();
                let title = format!("{}  {}/{}", text(t.lang, *tab), n, list.len());
                t.button(
                    l,
                    at(17. + i as f32 * bw, 57., bw - 5., 36.),
                    Action::Group(i),
                    title,
                    i == v.group,
                );
            }
            let cw = (left - 36.) / 4.;
            for (i, r) in group.iter().copied().enumerate() {
                let lit = discovered(r);
                let y = 107. + (i / 4) as f32 * 108.;
                let x = 17. + (i % 4) as f32 * cw;
                let selected = chosen == r;
                let border = if selected {
                    GOLD
                } else if lit {
                    VIOLET
                } else {
                    EDGE
                };
                l.spawn((
                    Button,
                    Action::Select(i),
                    frame(
                        at(x, y, cw - 5., 102.),
                        border,
                        if selected { SELECT } else { DIM },
                    ),
                ))
                .with_children(|cell| {
                    let tile = at((cw - 49.) / 2., 8., 42., 42.);
                    if let Some(d) = r.skill() {
                        cell.spawn((
                            tile,
                            hud::SpellIcon(d.spell),
                            ImageNode::default(),
                            FocusPolicy::Pass,
                        ));
                    } else if let Some(id) = r.display() {
                        icons.item(cell, tile, id, lit);
                    }
                    t.center(
                        cell,
                        at(3., 54., cw - 13., 23.),
                        r.name(t.lang),
                        14.,
                        if lit { GOLD } else { PALE },
                    );
                    t.center(
                        cell,
                        at(3., 76., cw - 13., 19.),
                        if lit {
                            t.t("Discovered", "已点亮")
                        } else {
                            t.t("Undiscovered", "未发现")
                        },
                        12.,
                        if lit { GREEN } else { MUTE },
                    );
                });
            }
            t.center(
                l,
                at(10., 544., left - 20., 28.),
                t.t(
                    "Click a relic for its effect. Switch heroes to browse other class necks.",
                    "点击查看效果。切换职业可查阅其他职业的专属传说项链。",
                ),
                14.,
                MUTE,
            );
        });
    p.spawn(frame(at(w-330.,0.,330.,H),EDGE,DARK)).with_children(|r|{
        let tile=at(132.,34.,64.,64.);
        let skill=chosen.skill();
        if let Some(d)=skill{
            r.spawn((tile,hud::SpellIcon(d.spell),ImageNode::default(),FocusPolicy::Pass));
        }else if let Some(id)=chosen.display(){icons.item(r,tile,id,true);}
        t.center(r,at(16.,113.,296.,34.),chosen.name(t.lang),23.,if skill.is_some(){sets::color(6)}else{VIOLET});
        let title=skill.map_or_else(||text(t.lang,CATEGORIES[v.group]).to_owned(),|d|format!("{}  ·  {}",t.t("Legendary","传说项链"),hud::ability_name(d,spells,t.lang)));
        t.center(r,at(12.,159.,304.,52.),title,17.,PALE);
        line(r,at(16.,222.,296.,1.),EDGE);
        t.center(r,at(23.,230.,282.,117.),chosen.effect(t.lang),17.,GOLD);
        line(r,at(16.,356.,296.,1.),EDGE);
        t.center(r,at(17.,374.,294.,40.),t.t("Boss chests  ·  Elite drops","领主宝箱  ·  精英掉落"),16.,PALE);
        t.center(r,at(24.,420.,280.,95.),t.t("Relics activate on pickup for this run. Discoveries remain in the account codex after the run ends.","拾取即生效，持续至本局结束。发现记录永久保存在账号图鉴中。"),15.,MUTE);
        t.center(r,at(12.,522.,304.,33.),if discovered(chosen){t.t("Discovered","已点亮")}else{t.t("Awaiting discovery","未发现")},17.,if discovered(chosen){GREEN}else{MUTE});
    });
}
