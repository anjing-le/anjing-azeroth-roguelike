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
    Batch(usize, usize),
    Save(usize),
    Load(usize),
    Name(usize),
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
    let class = a.active_class;
    (0..TIERS)
        .flat_map(|tier| (0..SLOTS).map(move |slot| Piece { class, tier, slot }))
        .chain(weapons::pieces(class))
        .filter(|p| {
            !p.owned(a.hero())
                && a.unlocked_zones
                    .iter()
                    .any(|s| s == ZONES[p.source().0].key)
        })
        .collect()
}

fn preset(a: &mut AccountSave, n: usize, save: bool) {
    use crate::survivors::profile::Preset;
    let class = a.active_class;
    let h = a.hero_mut();
    if save {
        h.presets[n] = Preset {
            name: h.presets[n].name.clone(),
            saved: true,
            book: h.talent_loadouts[h.active_loadout].clone(),
            choices: h.choices[h.active_loadout],
            gear: h.equipped_gear.clone(),
            looks: h.transmog_gear.clone(),
            helm: h.cosmetic_helm.clone(),
            cloak: h.cosmetic_cloak.clone(),
        };
    } else if h.presets[n].saved {
        let p = &h.presets[n];
        h.active_loadout = n;
        h.talent_loadouts[n] = p.book.clone();
        h.choices[n] = p.choices;
        h.equipped_gear = p.gear.clone();
        h.transmog_gear = p.looks.clone();
        h.cosmetic_helm = p.helm.clone();
        h.cosmetic_cloak = p.cloak.clone();
        sets::normalize(class, h);
    }
}

fn batch(a: &mut AccountSave, tier: usize, kind: usize) {
    let class = a.active_class;
    if tier >= TIERS {
        return;
    }
    let h = a.hero_mut();
    let slots = match kind {
        0 => &solver::ARMOR[..4],
        1 => &solver::ARMOR[4..],
        2 => &solver::ARMOR[..],
        _ => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9][..],
    };
    for &slot in slots {
        let part = Piece { class, tier, slot };
        if !part.owned(h) {
            continue;
        }
        if kind == 3 {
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
        Action::Outfit(look) => batch(a, v.tier, if look { 3 } else { 2 }),
        Action::Batch(t, kind) => {
            v.tier = t;
            batch(a, t, kind);
        }
        Action::Save(n) => preset(a, n, true),
        Action::Load(n) => preset(a, n, false),
        Action::Name(_) => {}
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

#[allow(clippy::too_many_arguments)]
fn click(
    mut focus: ResMut<UiFocus>,
    clicks: Res<GlueClicks>,
    mut v: ResMut<View>,
    mut a: ResMut<AccountSave>,
    buttons: Query<(Entity, &Action, &Interaction)>,
    mouse: Res<ButtonInput<MouseButton>>,
    touch: Res<crate::survivors::touch::TouchUi>,
    time: Res<Time<Real>>,
    mut room: ResMut<crate::survivors::menu::Room>,
    mut last: Local<Option<(usize, f32)>>,
) {
    if focus.modal || focus.typing {
        return;
    }
    if !touch.0 && mouse.just_pressed(MouseButton::Right) {
        for (_, action, interaction) in &buttons {
            if *interaction == Interaction::None {
                continue;
            }
            if let Action::Piece(tier, slot) = *action {
                let piece = Piece {
                    class: a.active_class,
                    tier,
                    slot,
                };
                if piece.owned(a.hero()) {
                    a.hero_mut().equipped_gear[slot] = Some(piece.key());
                }
                apply(&mut v, &mut a, *action);
                return;
            }
        }
    }
    if let Some((_, action, _)) = buttons.iter().find(|(e, _, _)| clicks.hit(*e)) {
        if let Action::Name(n) = *action {
            let now = time.elapsed_secs();
            if last.is_some_and(|(i, t)| i == n && now - t <= 0.45) {
                room.begin_preset(n, &a.hero().presets[n].name, &mut focus);
                *last = None;
            } else {
                *last = Some((n, now));
            }
        } else {
            apply(&mut v, &mut a, *action);
        }
    }
}

pub(in crate::survivors) struct Icons<'a> {
    pub(in crate::survivors) items: &'a benilla_formats::ItemDisplayCatalog,
    pub(in crate::survivors) assets: &'a mut benilla_assets::WorldAssets,
    pub(in crate::survivors) images: &'a mut Assets<Image>,
}
impl Icons<'_> {
    pub(in crate::survivors) fn item(
        &mut self,
        p: &mut ChildSpawnerCommands,
        node: Node,
        id: u32,
        bright: bool,
    ) {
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
    touch: Res<crate::survivors::touch::TouchUi>,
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
    room: Res<crate::survivors::menu::Room>,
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
        && !room.is_changed()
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
            ArmoryTab::Collection => collection(p, t, &a, &v, w, &mut icons, &room, &font, touch.0),
            ArmoryTab::Drops => drops(p, t, &a, &v, w, &mut icons, &difficulty.0),
            ArmoryTab::Codex => codex_page(p, t, &a, &v, w, &mut icons, spells.as_deref()),
            _ => {}
        })
        .id();
    cmd.entity(parent).add_child(child);
}

#[allow(clippy::too_many_arguments)]
fn collection(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    a: &AccountSave,
    v: &View,
    w: f32,
    icons: &mut Icons,
    room: &crate::survivors::menu::Room,
    fonts: &HudFont,
    touch: bool,
) {
    let class = a.active_class;
    let h = a.hero();
    let side = 294.;
    let left = if v.preview { side } else { w - side - 10. };
    let selected = Piece {
        class,
        tier: v.tier,
        slot: v.slot,
    };
    let counts = sets::counts(class, h);
    let unowned = missing(a).len();
    if v.preview {
        p.spawn((
            at(side, 0., w - 2. * side, H),
            crate::survivors::menu::DragPreview,
            Interaction::default(),
        ));
    }
    p.spawn(frame(at(0.,0.,left,H),EDGE,DARK)).with_children(|l|{
        recommend_button(l,t,9.,5.,155.);
        t.button(l,at(left-119.,6.,109.,34.),Action::Preview,if v.preview{t.t("All items","返回总表")}else{t.t("3D view","试衣间")},v.preview);
        if v.preview{
            for (tier,n) in counts.into_iter().enumerate(){
                let piece=Piece{class,tier,slot:v.slot};
                t.button(l,at(10.,51.+48.*tier as f32,left-22.,42.),Action::Piece(tier,v.slot),
                    format!("{}   {}   {n}/8",text(t.lang,TIER_NAMES[tier]),piece.set_name(t.lang,h.race)),tier==v.tier);
            }
            for (i,part) in weapons::pieces(class).enumerate(){
                t.button(l,at(10.,395.+43.*i as f32,left-22.,39.),Action::Piece(part.tier,9),part.label(t.lang,h.race),part==selected);
            }
            t.center(l,at(8.,533.,left-16.,42.),t.t("Drag the character to rotate.","拖动角色旋转模型"),14.,MUTE);
            return;
        }
        quartermaster::open_button(l,t,171.,5.,154.);
        if left>=744. {
            t.center(l,at(328.,6.,left-578.,35.),if touch {t.t("Tap for details","点按查看详情")}else{t.t("Right-click to equip","右键直接穿戴")},14.,MUTE);
        }
        t.button(l,at(left-248.,6.,122.,34.),Action::Track,format!("{} {unowned}",t.t("Missing","追踪缺件")),false);
        for (i,label) in SLOT_NAMES.into_iter().enumerate(){
            t.center(l,at(90.+i as f32*46.,44.,46.,24.),text(t.lang,label),12.,GOLD);
        }
        let bx=554.;
        let bw=(left-bx-12.)*0.5;
        for (tier,n) in counts.into_iter().enumerate() {
            let y=71.+tier as f32*49.;
            let part=Piece{class,tier,slot:0};
            t.center(l,at(4.,y,84.,21.),text(t.lang,TIER_NAMES[tier]),14.,if n>=2{GREEN}else{GOLD});
            t.center(l,at(4.,y+21.,84.,22.),format!("{n}/8"),14.,if n>=4{GREEN}else{MUTE});
            for slot in 0..SLOTS{
                let piece=Piece{slot,..part};
                cell_button(l,t,a,piece,piece==selected,91.+slot as f32*46.,y,icons);
            }
            for (k,caption) in [t.t("Upper 4","穿上半4件"),t.t("Lower 4","穿下半4件"),t.t("Full set","穿整套"),t.t("Set look","整套幻化")].into_iter().enumerate(){
                t.button(l,at(bx+(k%2) as f32*bw,y+(k/2) as f32*23.,bw-3.,21.),Action::Batch(tier,k),caption,false);
            }
        }
        line(l,at(8.,417.,left-16.,1.),EDGE);
        let col=(left-18.)/3.;
        for (i,part) in weapons::pieces(class).enumerate(){
            let x=9.+i as f32*col;
            cell_button(l,t,a,part,part==selected,x,425.,icons);
            t.label(l,at(x+50.,425.,col-56.,43.),part.label(t.lang,h.race),15.,if part.owned(h){part.tint(a)}else{MUTE});
        }
        line(l,at(8.,477.,left-16.,1.),EDGE);
        t.center(l,at(7.,482.,left-14.,26.),t.t("Loadouts   ·   Talents, armor, weapon and looks   ·   Double-click a name, then Enter","流派预设    ·    天赋、防具、武器与幻化    ·    双击名称编辑，回车确认"),14.,GOLD);
        for (n,plan) in h.presets.iter().enumerate(){
            let x=9.+n as f32*col;
            let draft=room.draft_for(n);
            let title=draft.clone().unwrap_or_else(||if plan.name.is_empty(){format!("{} {}",t.t("Preset","方案"),n+1)}else{plan.name.clone()});
            let caption=if !title.is_ascii() && fonts.has_zh{Theme{font:&fonts.zh,..t}}else{t};
            caption.button(l,at(x,515.,col-116.,51.),Action::Name(n),title,draft.is_some());
            t.button(l,at(x+col-113.,515.,51.,51.),Action::Save(n),t.t("Save","保存"),false);
            t.button(l,at(x+col-59.,515.,51.,51.),Action::Load(n),t.t("Load","载入"),plan.saved);
        }
    });
    p.spawn(frame(at(w - side, 0., side, H), EDGE, DARK))
        .with_children(|r| {
            let owned = selected.owned(h);
            let rank = selected.rank(a);
            let tint = selected.tint(a);
            let visual = selected.visual(h.race);
            icons.item(r, at(12., 14., 46., 46.), visual.display, owned);
            t.label(
                r,
                at(66., 6., side - 76., 46.),
                selected.label(t.lang, h.race),
                17.,
                tint,
            );
            t.label(
                r,
                at(66., 49., side - 76., 22.),
                format!(
                    "{}  ·  {}",
                    text(t.lang, sets::rank_name(rank)),
                    if owned {
                        t.t("Collected", "已收藏")
                    } else {
                        t.t("Missing", "未获得")
                    }
                ),
                14.,
                if owned { GREEN } else { MUTE },
            );
            let (attack, hp) = sets::stats(rank, v.slot);
            t.label(
                r,
                at(13., 76., side - 26., 26.),
                format!(
                    "{} +{attack:.1}%    {} +{hp:.1}%",
                    t.t("Damage", "伤害"),
                    t.t("Health", "生命")
                ),
                15.,
                PALE,
            );
            line(r, at(11., 109., side - 23., 1.), EDGE);
            if let Some(weapon) = selected.weapon() {
                let stage = 1 + u8::from(rank >= 2) + u8::from(rank == 5);
                t.label(
                    r,
                    at(13., 117., side - 27., 30.),
                    format!("{}   {stage}/3", t.t("Artifact", "神兵机制")),
                    18.,
                    GOLD,
                );
                t.label(
                    r,
                    at(13., 151., side - 27., 50.),
                    text(t.lang, weapon.description()),
                    15.,
                    GREEN,
                );
                t.label(
                    r,
                    at(13., 204., side - 27., 52.),
                    t.t(
                        "Ranks at Normal, Heroic II and V. Only these weapons turn orange at V.",
                        "普通、英雄 II、英雄 V 解锁三阶机制。仅神兵于英雄 V 获得传说附魔流光。",
                    ),
                    14.,
                    MUTE,
                );
            } else {
                let n = counts[v.tier];
                t.label(
                    r,
                    at(13., 117., side - 27., 30.),
                    format!("{}   {n}/8", text(t.lang, TIER_NAMES[v.tier])),
                    17.,
                    GOLD,
                );
                for (i, bonus) in sets::BONUSES[v.tier].iter().enumerate() {
                    let need = 2 + i * 2;
                    t.label(
                        r,
                        at(13., 143. + i as f32 * 46., side - 26., 48.),
                        format!("({}/{need})  {}", n.min(need), text(t.lang, *bonus)),
                        14.,
                        if n >= need { GREEN } else { MUTE },
                    );
                }
                t.label(
                    r,
                    at(13., 242., side - 27., 25.),
                    t.t("Only the eight armor slots count.", "仅八件防具计入套装。"),
                    13.,
                    MUTE,
                );
            }
            line(r, at(11., 273., side - 23., 1.), EDGE);
            let (zone, boss) = selected.source();
            let z = &ZONES[zone];
            let time = TIMES[boss];
            t.label(
                r,
                at(13., 282., side - 28., 27.),
                text(t.lang, z.name),
                16.,
                GOLD,
            );
            t.label(
                r,
                at(13., 310., side - 28., 39.),
                format!(
                    "{}:{:02}   {}",
                    time / 60,
                    time % 60,
                    text(t.lang, z.bosses[boss])
                ),
                15.,
                PALE,
            );
            t.label(
                r,
                at(13., 349., side - 28., 43.),
                if selected.signature() {
                    t.t(
                        "Loot or clear here. Epic at III–IV, legendary at V.",
                        "本区掉落或通关升品。英雄 III–IV 史诗紫，英雄 V 传说橙。",
                    )
                } else {
                    t.t(
                        "Loot or clear here. White, green at I, blue at II, epic cap at III.",
                        "本区掉落或通关升品。普通白、英雄 I 绿、II 蓝、III 起史诗紫封顶。",
                    )
                },
                14.,
                MUTE,
            );
            let key = selected.key();
            let worn = h.equipped_gear[v.slot].as_ref() == Some(&key);
            let pinned = h.transmog_gear[v.slot].as_ref() == Some(&key);
            if owned && touch {
                for (x, action, active, label) in [
                    (
                        10.,
                        Action::Wear,
                        worn,
                        if worn {
                            t.t("Unequip", "卸下")
                        } else {
                            t.t("Equip", "穿戴")
                        },
                    ),
                    (
                        149.,
                        Action::Look,
                        pinned,
                        if pinned {
                            t.t("Unpin", "取消幻化")
                        } else {
                            t.t("Transmog", "幻化")
                        },
                    ),
                ] {
                    crate::survivors::touch::large_button(
                        r,
                        t,
                        at(x, 395., 133., 94.),
                        action,
                        label,
                        active,
                    );
                }
            } else if owned {
                t.button(
                    r,
                    at(10., 402., 133., 37.),
                    Action::Wear,
                    if worn {
                        t.t("Unequip", "脱下")
                    } else {
                        t.t("Equip", "穿戴")
                    },
                    worn,
                );
                t.button(
                    r,
                    at(149., 402., 133., 37.),
                    Action::Look,
                    if pinned {
                        t.t("Unpin", "解除幻化")
                    } else {
                        t.t("Use look", "单件幻化")
                    },
                    pinned,
                );
            } else {
                t.center(
                    r,
                    at(10., 402., side - 20., 37.),
                    t.t("Open this boss's chest", "开启对应首领宝箱获取"),
                    15.,
                    GOLD,
                );
            }
            let y = if touch { 496. } else { 448. };
            if v.tier < TIERS {
                t.button(
                    r,
                    at(10., y, 133., 36.),
                    Action::Outfit(false),
                    t.t("Equip set", "穿整套"),
                    false,
                );
                t.button(
                    r,
                    at(149., y, 133., 36.),
                    Action::Outfit(true),
                    t.t("Set look", "整套幻化"),
                    false,
                );
            }
            t.button(
                r,
                at(10., y + 46., side - 22., 34.),
                Action::Clear,
                t.t("Clear all looks", "清除全部幻化"),
                false,
            );
            if touch {
                return;
            }
            t.center(
                r,
                at(10., 532., side - 22., 42.),
                t.t("W = equipped   L = appearance", "穿为属性，观为独立外观"),
                13.,
                MUTE,
            );
        });
}

#[allow(clippy::too_many_arguments)]
fn cell_button(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    a: &AccountSave,
    part: Piece,
    selected: bool,
    x: f32,
    y: f32,
    icons: &mut Icons,
) {
    let h = a.hero();
    let key = part.key();
    let worn = h.equipped_gear[part.slot].as_ref() == Some(&key);
    let pinned = h.transmog_gear[part.slot].as_ref() == Some(&key);
    let owned = part.owned(h);
    let edge = if selected {
        GOLD
    } else if owned {
        part.tint(a)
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
        for p in loot_table::drops(a.active_class, zone, b) {
            total += 1;
            found += usize::from(p.owned(a.hero()));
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
    let challenge = crate::survivors::difficulty::Difficulty::from_key(difficulty);
    let color = GOLD;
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
                        if owned { GOLD } else { MUTE },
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
    p.spawn(frame(at(w - rw, 0., rw, H), EDGE, DARK))
        .with_children(|r| {
            let set = Piece {
                class,
                tier,
                slot: 0,
            }
            .set_name(t.lang, h.race);
            t.label(
                r,
                at(20., 10., rw - 150., 33.),
                format!("{}  ·  {}", text(t.lang, z.name), set),
                21.,
                color,
            );
            let open = a.unlocked_zones.iter().any(|s| s == z.key);
            t.center(
                r,
                at(rw - 145., 12., 130., 29.),
                if open {
                    t.t("Open", "已解锁")
                } else {
                    t.t("Locked", "尚未解锁")
                },
                15.,
                if open { GREEN } else { MUTE },
            );
            let x = rw * 0.376;
            for (left, width, label) in [
                (18., x - 18., t.t("Time   /   Boss", "时间   /   首领")),
                (x, rw * 0.236, t.t("Drop · quality", "掉落 · 本档品质")),
                (rw * 0.615, rw * 0.138, t.t("Target", "长期掉率")),
                (rw * 0.75, rw * 0.13, t.t("Next", "下一箱")),
                (rw * 0.875, rw * 0.112, t.t("Owned", "收藏品质")),
            ] {
                t.label(r, at(left, 50., width, 23.), label, 14., MUTE);
            }
            for (b, time) in TIMES.iter().enumerate() {
                let y = 80. + b as f32 * 81.;
                r.spawn(frame(
                    at(10., y, rw - 20., 77.),
                    if b == 4 {
                        EDGE
                    } else {
                        Color::srgb(0.21, 0.16, 0.10)
                    },
                    DIM,
                ))
                .with_children(|row| {
                    t.label(
                        row,
                        at(8., 2., 49., 70.),
                        format!("{}:{:02}", time / 60, time % 60),
                        15.,
                        GOLD,
                    );
                    t.label(
                        row,
                        at(61., 2., x - 77., 70.),
                        text(t.lang, z.bosses[b]),
                        15.,
                        if b == 4 { GOLD } else { PALE },
                    );
                    let items = loot_table::drops(class, v.zone, b).collect::<Vec<_>>();
                    let height = (71. / items.len().max(1) as f32).min(34.);
                    let start = (74. - height * items.len() as f32) * 0.5;
                    for (j, piece) in items.into_iter().enumerate() {
                        let top = start + j as f32 * height;
                        let entry = Entry {
                            piece,
                            zone: v.zone,
                            boss: b,
                        };
                        let got = piece.owned(h);
                        let grade = piece.grade(challenge.rank());
                        let tint = sets::color(sets::rarity(grade));
                        icons.item(
                            row,
                            at(x - 10., top + 1., height - 2., height - 2.),
                            piece.visual(h.race).display,
                            true,
                        );
                        t.label(
                            row,
                            at(x + 26., top, rw * 0.23 - 30., height),
                            piece
                                .weapon()
                                .map_or(text(t.lang, SLOT_NAMES[piece.slot]), |w| {
                                    text(t.lang, w.name)
                                }),
                            if piece.signature() { 12. } else { 14. },
                            tint,
                        );
                        t.label(
                            row,
                            at(rw * 0.615 - 9., top, 82., height),
                            format!("{:.1}%", 100. * entry.target(a, mult)),
                            15.,
                            PALE,
                        );
                        t.label(
                            row,
                            at(rw * 0.75 - 10., top, 82., height),
                            format!("{:.1}%", 100. * entry.next(a, mult)),
                            15.,
                            GOLD,
                        );
                        t.label(
                            row,
                            at(rw * 0.875 - 10., top, 74., height),
                            if got {
                                text(t.lang, sets::rank_name(piece.rank(a)))
                            } else {
                                t.t("No", "未获得")
                            },
                            14.,
                            if got { piece.tint(a) } else { MUTE },
                        );
                    }
                });
            }
            line(r, at(15., 493., rw - 30., 1.), EDGE);
            let rides = crate::survivors::mounts::for_boss(v.zone, data::CLASSES[class].id)
                .map(|i| crate::survivors::mounts::name(i, t.lang))
                .collect::<Vec<_>>();
            let special = if rides.is_empty() {
                t.t(
                    "Final boss · signature weapons by region",
                    "关底首领 · 神兵按原产地掉落",
                )
                .to_owned()
            } else {
                format!(
                    "{}  {}",
                    t.t("Final boss mounts", "关底首领坐骑"),
                    rides.join("  /  ")
                )
            };
            t.label(r, at(18., 497., rw - 36., 25.), special, 14., GOLD);
            t.label(
                r,
                at(18., 524., rw - 36., 25.),
                format!(
                    "{} ×{mult:.1}   ·   {} +{}%   ·   {}",
                    challenge.label(t.lang),
                    t.t("Keen Eye", "锐眼"),
                    2 * a.perks.get("sharp_eye").copied().unwrap_or(0).min(5),
                    t.t(
                        "Epic at III. Signature weapons turn orange at V.",
                        "英雄 III 紫满阶，毕业神兵英雄 V 升橙。"
                    )
                ),
                14.,
                PALE,
            );
            t.label(
                r,
                at(18., 550., rw - 36., 30.),
                t.t(
                    "Each miss raises the next roll. Equal or lower grades convert to run gold.",
                    "每件独立保底，未出则下次概率提高。只向上升品，同阶或更低品质折为局内金币。",
                ),
                14.,
                MUTE,
            );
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::menu::Room;

    #[test]
    fn collection_right_click_batches_and_presets_keep_outfits_separate() {
        let mut a = AccountSave::default();
        let key = |tier, slot| {
            Piece {
                class: 0,
                tier,
                slot,
            }
            .key()
        };
        for tier in 0..3 {
            for slot in 0..SLOTS {
                a.hero_mut().collected_gear.insert(key(tier, slot));
            }
        }
        let mut app = App::new();
        app.insert_resource(a)
            .init_resource::<GlueClicks>()
            .init_resource::<UiFocus>()
            .init_resource::<View>()
            .init_resource::<crate::survivors::touch::TouchUi>()
            .init_resource::<Room>()
            .init_resource::<Time<Real>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, (crate::glue::glue_clicks, click).chain());
        let id = app
            .world_mut()
            .spawn((Action::Piece(2, 1), Interaction::Hovered))
            .id();
        let hit = |app: &mut App, action| {
            app.world_mut()
                .entity_mut(id)
                .insert((action, Interaction::Pressed));
            app.update();
            app.world_mut().entity_mut(id).insert(Interaction::Hovered);
            app.update();
        };
        for _ in 0..2 {
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Right);
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .reset_all();
            assert_eq!(
                app.world().resource::<AccountSave>().hero().equipped_gear[1],
                Some(key(2, 1))
            );
        }
        app.world_mut()
            .resource_mut::<crate::survivors::touch::TouchUi>()
            .0 = true;
        hit(&mut app, Action::Piece(1, 1));
        let hero = |a: &App| a.world().resource::<AccountSave>().hero().equipped_gear[1].clone();
        assert_eq!(hero(&app), Some(key(2, 1)));
        hit(&mut app, Action::Look);
        assert_eq!(hero(&app), Some(key(2, 1)));
        hit(&mut app, Action::Wear);
        assert_eq!(hero(&app), Some(key(1, 1)));
        hit(&mut app, Action::Wear);
        assert_eq!(hero(&app), None);
        hit(&mut app, Action::Look);
        assert_eq!(
            app.world().resource::<AccountSave>().hero().transmog_gear[1],
            None
        );
        hit(&mut app, Action::Batch(0, 0));
        hit(&mut app, Action::Batch(1, 1));
        let mixed = app
            .world()
            .resource::<AccountSave>()
            .hero()
            .equipped_gear
            .clone();
        for (tier, slots) in [(0, [0, 1, 3, 6]), (1, [7, 8, 4, 5])] {
            for slot in slots {
                assert_eq!(mixed[slot], Some(key(tier, slot)));
            }
        }
        hit(&mut app, Action::Batch(2, 3));
        hit(&mut app, Action::Save(1));
        hit(&mut app, Action::Batch(2, 2));
        hit(&mut app, Action::Clear);
        assert_eq!(
            sets::counts(0, app.world().resource::<AccountSave>().hero())[2],
            8
        );
        hit(&mut app, Action::Load(1));
        let h = app.world().resource::<AccountSave>().hero();
        assert_eq!(h.equipped_gear, mixed);
        assert_eq!(h.transmog_gear, std::array::from_fn(|i| Some(key(2, i))));
        hit(&mut app, Action::Name(1));
        assert!(!app.world().resource::<UiFocus>().typing);
        hit(&mut app, Action::Name(1));
        assert!(app.world().resource::<UiFocus>().typing);
        assert!(app.world().resource::<Room>().draft_for(1).is_some());
    }
}
