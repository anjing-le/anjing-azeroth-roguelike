//! The result card owns its render bounds. Controls, the cursor and status
//! line sit outside those bounds, and exporting never changes the window.
mod export;

use super::{
    daily, data, gear,
    hero::Hero,
    hud,
    i18n::{HudFont, Locale},
    menu,
    panel::*,
    units::GearDisplays,
    Phase, Run, Selection,
};
use crate::{
    glue::{
        art::{class_tc, race_tc, tc_rect, GlueArt},
        GlueClicks,
    },
    portrait::{
        BoothPanes, DressUpBake, DressUpLook, DressUpPreview, PortraitImages, PortraitSource,
    },
};
use bevy::{prelude::*, ui::FocusPolicy};

const SLOT: &str = "dressup";
const WIDTH: f32 = 908.;
const HEIGHT: f32 = 594.;

#[derive(Resource, Default)]
pub(super) struct Album {
    pub open: bool,
    look: Option<DressUpLook>,
    saving: Option<export::Pending>,
}
#[derive(Component)]
struct Overlay;
#[derive(Component)]
struct Card;
#[derive(Component)]
struct Subject;
#[derive(Component)]
struct Hint;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Action {
    Save,
    Close,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Album>()
        .add_systems(OnEnter(Phase::GameOver), (portrait, layout))
        .add_systems(OnExit(Phase::GameOver), clear)
        .add_systems(
            Update,
            feed_portrait
                .after(crate::ui_script::UiFeed)
                .before(crate::entities::DisplayBuildSet)
                .run_if(in_state(Phase::GameOver)),
        )
        .add_systems(
            Update,
            (input.after(hud::keys), render_subject)
                .run_if(in_state(Phase::GameOver))
                .run_if(super::privacy::visible),
        );
}

// The offline hero is intentionally not a network SelfPlayer. Feed the existing
// dressing-room renderer with its exact skin and visible items instead.
fn portrait(
    r: Res<Run>,
    hero: Query<&GearDisplays, With<Hero>>,
    items: Res<crate::items::Items>,
    mut album: ResMut<Album>,
) {
    let (Some(avatar), Ok(gear)) = (&r.avatar, hero.single()) else {
        return;
    };
    let h = &avatar.profile;
    let [skin, face, hair_style, hair_color, facial_hair] = h.appearance.indices();
    let equipment = gear.entries.map(|id| {
        items
            .template_cached(id)
            .map(|t| benilla_protocol::CharEnumItem {
                display_id: t.display_info_id,
                inventory_type: t.inventory_type as u8,
            })
            .unwrap_or_default()
    });
    album.look = Some(DressUpLook {
        display_id: gear.body,
        race: h.race,
        sex: h.sex,
        skin,
        face,
        hair_style,
        hair_color,
        facial_hair,
        equipment,
        emblem: None,
    });
}

// The stock dressing room clears its closed preview in UiFeed every frame.
// Keep a separate snapshot of the offline hero, and publish it between that
// feed and the entity renderer. Warming it on the result screen also makes
// a first-click PNG use the same body and equipment as the visible card.
fn feed_portrait(
    album: Res<Album>,
    mut preview: ResMut<DressUpPreview>,
    mut panes: ResMut<BoothPanes>,
) {
    if let Some(look) = album.look {
        preview.look = Some(look);
        preview.yaw = 0.34;
        if album.open && !panes.0.contains_key(SLOT) {
            panes.0.insert(SLOT.to_owned(), 1.);
        }
    }
}

fn render_subject(
    album: Res<Album>,
    bake: Res<DressUpBake>,
    images: Res<PortraitImages>,
    mut targets: Query<(&mut Node, &mut ImageNode), With<Subject>>,
    mut armed: Local<(u64, u8)>,
) {
    if album.look.is_none() || bake.look != album.look || bake.parts.is_empty() {
        return;
    }
    // Keep the correct race and sex icon until the booth has submitted its first frames.
    if bake.revision != armed.0 {
        *armed = (bake.revision, 0);
    }
    if armed.1 < 5 {
        armed.1 += 1;
        return;
    }
    let Some(PortraitSource::Live(image)) = images.0.get(SLOT) else {
        return;
    };
    for (mut n, mut target) in &mut targets {
        if target.image != *image {
            *n = at(13., 145., 286., 286.);
            *target = ImageNode::new(image.clone());
        }
    }
}
fn clear(
    mut commands: Commands,
    q: Query<Entity, With<Overlay>>,
    mut album: ResMut<Album>,
    mut preview: ResMut<DressUpPreview>,
    mut panes: ResMut<BoothPanes>,
) {
    for e in &q {
        commands.entity(e).try_despawn();
    }
    *album = default();
    preview.look = None;
    panes.0.remove(SLOT);
}

#[allow(clippy::too_many_arguments)]
fn layout(
    mut commands: Commands,
    run: Res<Run>,
    sel: Res<Selection>,
    l: Res<Locale>,
    fonts: Res<HudFont>,
    art: Res<GlueArt>,
    spells: Option<Res<crate::ui_action::Spells>>,
) {
    let t = Theme::new(*l, &fonts);
    commands
        .spawn((
            Overlay,
            GlobalZIndex(980),
            Interaction::default(),
            FocusPolicy::Block,
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.005, 0.003, 0.003, 0.96)),
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: px(WIDTH),
                height: px(HEIGHT + 94.),
                ..default()
            })
            .with_children(|p| {
                p.spawn((
                    Card,
                    frame(
                        at(0., 0., WIDTH, HEIGHT),
                        GOLD,
                        Color::srgb(0.045, 0.033, 0.025),
                    ),
                    BackgroundGradient::from(LinearGradient::to_bottom(vec![
                        ColorStop::percent(Color::srgb(0.147, 0.088, 0.034), 0.),
                        ColorStop::percent(Color::srgb(0.047, 0.034, 0.022), 30.),
                        ColorStop::percent(Color::srgb(0.023, 0.019, 0.018), 100.),
                    ])),
                ))
                .with_children(|b| {
                    b.spawn(frame(
                        at(7., 7., WIDTH - 16., HEIGHT - 16.),
                        EDGE,
                        Color::NONE,
                    ));
                    line(b, at(311., 29., 1., 529.), EDGE);
                    render_hero(b, t, &fonts, &art, &run);
                    record(b, t, &run, sel.map_def(), spells.as_deref());
                });
                t.button(
                    p,
                    at(210., HEIGHT + 15., 188., 43.),
                    Action::Close,
                    t.t("Back    Esc", "返回    Esc"),
                    false,
                );
                t.button(
                    p,
                    at(413., HEIGHT + 15., 284., 43.),
                    Action::Save,
                    t.t("Save PNG", "保存战绩卡 PNG"),
                    true,
                );
                p.spawn(Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..at(0., HEIGHT + 65., WIDTH, 26.)
                })
                .with_children(|q| {
                    q.spawn((Hint, hud::centered_bundle(t.font, "", 14., PALE)));
                });
            });
        });
}

fn render_hero(p: &mut ChildSpawnerCommands, t: Theme, fonts: &HudFont, art: &GlueArt, r: &Run) {
    let l = t.lang;
    let avatar = r.avatar.as_ref().map(|a| &a.profile);
    let sex = avatar.map_or(0, |a| a.sex);
    let name = avatar
        .map(|a| a.name.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| l.class(r.class));
    let font = if fonts.has_zh && name.chars().any(|c| c >= '\u{2e80}') {
        &fonts.zh
    } else {
        t.font
    };
    let style = r.style().name;
    t.center(
        p,
        at(17., 29., 279., 29.),
        "WARCRAFT   SURVIVORS",
        16.,
        GOLD,
    );
    line(p, at(52., 71., 208., 1.), EDGE);
    t.center(
        p,
        at(18., 85., 278., 51.),
        if r.won {
            t.t("Victory", "胜利")
        } else {
            t.t("Fallen", "阵亡")
        },
        34.,
        if r.won { GOLD } else { RED },
    );
    let icon = if let (Some((image, size)), Some(tc)) = (&art.races, race_tc(r.race, sex)) {
        ImageNode {
            image: image.clone(),
            rect: Some(tc_rect(*size, tc)),
            ..default()
        }
    } else {
        ImageNode {
            color: Color::NONE,
            ..default()
        }
    };
    p.spawn((Subject, at(78., 210., 155., 155.), icon, FocusPolicy::Pass));
    p.spawn(frame(at(238., 375., 48., 48.), GOLD, DARK))
        .with_children(|b| {
            menu::atlas(b, at(1., 1., 44., 44.), &art.classes, class_tc(r.class.id));
        });
    let title = Theme { font, lang: l };
    title.center(
        p,
        at(16., 437., 280., 43.),
        name,
        if name.chars().count() > 9 { 20. } else { 26. },
        GOLD,
    );
    t.center(
        p,
        at(15., 484., 283., 27.),
        format!(
            "{} {}   ·   {} {}",
            l.race(r.race),
            l.class(r.class),
            t.t("Lv.", "等级"),
            r.level
        ),
        16.,
        PALE,
    );
    t.center(
        p,
        at(15., 518., 283., 30.),
        t.t(style.0, style.1),
        19.,
        GREEN,
    );
}

fn record(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    r: &Run,
    map: &data::MapDef,
    spells: Option<&crate::ui_action::Spells>,
) {
    let l = t.lang;
    let date = r
        .daily
        .as_ref()
        .map_or_else(daily::today, |d| d.day.clone());
    let mode = r
        .daily
        .as_ref()
        .map(|d| d.title(l))
        .unwrap_or_else(|| r.difficulty.label(l).to_owned());
    t.label(
        p,
        at(341., 25., 370., 28.),
        t.t("BATTLE RECORD", "战绩总览"),
        16.,
        GOLD,
    );
    t.center(p, at(721., 25., 158., 28.), date, 16., MUTE);
    t.label(
        p,
        at(340., 58., 535., 40.),
        format!("{}   ·   {mode}", l.map(map)),
        if r.daily.is_some() { 19. } else { 25. },
        PALE,
    );
    line(p, at(341., 110., 530., 1.), EDGE);
    let secs = r.elapsed as u32;
    for (i, (title, stat)) in [
        (
            t.t("Survived", "存活时间"),
            format!("{:02}:{:02}", secs / 60, secs % 60),
        ),
        (t.t("Kills", "击杀"), r.kills.to_string()),
        (t.t("Bosses", "首领"), r.boss_kills.to_string()),
        (t.t("Best floor", "最高层数"), r.journey.floor.to_string()),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 336. + i as f32 * 134.;
        t.center(p, at(x, 123., 134., 24.), title, 14., MUTE);
        t.center(p, at(x, 147., 134., 36.), stat, 24., PALE);
    }
    p.spawn(frame(at(340., 197., 531., 80.), EDGE, DIM))
        .with_children(|b| {
            t.label(
                b,
                at(16., 9., 197., 22.),
                t.t("Total damage", "总伤害"),
                14.,
                MUTE,
            );
            t.label(
                b,
                at(16., 32., 205., 34.),
                format!("{:.0}", r.damage_done),
                22.,
                GOLD,
            );
            line(b, at(219., 13., 1., 51.), EDGE);
            t.label(
                b,
                at(236., 9., 278., 22.),
                t.t("Top skill by DPS", "最高 DPS 技能"),
                14.,
                MUTE,
            );
            let text = menu::top_skill(r, spells, l)
                .map(|(_, name, dps)| format!("{name}   ·   {} DPS", hud::compact(dps)))
                .unwrap_or_else(|| "—".into());
            t.label(
                b,
                at(236., 32., 282., 37.),
                &text,
                if text.chars().count() > 25 { 14. } else { 17. },
                GOLD,
            );
        });
    for i in 0..data::MAX_ABILITIES {
        let (x, y) = (341. + (i % 2) as f32 * 270., 296. + (i / 2) as f32 * 49.);
        let Some(o) = r.abilities.get(i) else {
            p.spawn(frame(at(x, y, 38., 38.), EDGE, DIM));
            t.label(
                p,
                at(x + 48., y, 190., 38.),
                t.t("Empty", "空槽"),
                14.,
                MUTE,
            );
            continue;
        };
        p.spawn(frame(at(x, y, 38., 38.), GOLD, DARK))
            .with_children(|b| {
                b.spawn((
                    at(1., 1., 34., 34.),
                    ImageNode::default(),
                    hud::SpellIcon(o.def.spell),
                ));
            });
        let label = hud::ability_name(o.def, spells, l);
        t.label(
            p,
            at(x + 48., y, 178., 38.),
            &label,
            if label.chars().count() > 17 { 13. } else { 15. },
            PALE,
        );
        t.center(p, at(x + 228., y, 26., 38.), o.level.to_string(), 17., GOLD);
    }
    line(p, at(341., 450., 529., 1.), EDGE);
    let (armor, weapon) = gear::battle_gear(r, l);
    for (i, (tag, desc)) in [
        (t.t("Armor", "防具"), armor),
        (t.t("Weapon", "武器"), weapon),
    ]
    .into_iter()
    .enumerate()
    {
        let top = 461. + i as f32 * 51.;
        t.label(p, at(341., top, 86., 46.), tag, 14., MUTE);
        t.label(
            p,
            at(423., top, 449., 46.),
            &desc,
            if desc.chars().count() > 40 { 13. } else { 17. },
            if i == 0 { GREEN } else { GOLD },
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn input(
    mut commands: Commands,
    l: Res<Locale>,
    keys: Res<ButtonInput<KeyCode>>,
    clicks: Res<GlueClicks>,
    mut album: ResMut<Album>,
    show: Query<(Entity, &hud::UiAction)>,
    actions: Query<(Entity, &Action)>,
    mut root: Query<&mut Node, With<Overlay>>,
    mut hint: Query<&mut Text, With<Hint>>,
    card: Query<(&ComputedNode, &UiGlobalTransform), With<Card>>,
    win: Query<&Window, With<bevy::window::PrimaryWindow>>,
    time: Res<Time<Real>>,
) {
    let (Ok(mut root), Ok(mut hint)) = (root.single_mut(), hint.single_mut()) else {
        return;
    };
    if !album.open {
        if show
            .iter()
            .any(|(e, a)| *a == hud::UiAction::Poster && clicks.hit(e))
        {
            album.open = true;
            root.display = Display::Flex;
        }
        return;
    }
    let action = actions
        .iter()
        .find_map(|(e, a)| clicks.hit(e).then_some(*a));
    if keys.just_pressed(KeyCode::Escape) || action == Some(Action::Close) {
        album.open = false;
        root.display = Display::None;
        return;
    }
    if let Some(pending) = &album.saving {
        if let Some(result) = pending.outcome(time.elapsed_secs_f64()) {
            hint.0 = match result {
                Ok(name) => format!("{}   {name}", l.text("Saved", "已保存")),
                Err(why) => {
                    warn!("survivors: could not export battle card: {why}");
                    l.text(
                        "Could not save. Check the window and folder permissions.",
                        "未能保存，请检查窗口大小和目录写入权限。",
                    )
                    .into()
                }
            };
            album.saving = None;
        }
        return;
    }
    if action == Some(Action::Save) {
        if let (Ok((size, tf)), Ok(w)) = (card.single(), win.single()) {
            album.saving = export::capture(
                &mut commands,
                size.size(),
                tf.translation,
                w.physical_size(),
                time.elapsed_secs_f64(),
            );
        }
        hint.0 = if album.saving.is_some() {
            l.text("Saving…", "正在保存…")
        } else {
            l.text(
                "Wait for the window to finish resizing.",
                "请等窗口尺寸稳定后重试。",
            )
        }
        .into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_stock_dressing_room_cannot_erase_the_results_hero() {
        let look = DressUpLook {
            display_id: 49,
            race: 1,
            sex: 0,
            skin: 1,
            face: 2,
            hair_style: 3,
            hair_color: 4,
            facial_hair: 5,
            equipment: default(),
            emblem: None,
        };
        let mut app = App::new();
        app.init_resource::<DressUpPreview>()
            .init_resource::<BoothPanes>()
            .insert_resource(Album {
                open: true,
                look: Some(look),
                ..default()
            })
            .add_systems(Update, feed_portrait);
        for _ in 0..3 {
            app.world_mut().resource_mut::<DressUpPreview>().look = None;
            app.world_mut().resource_mut::<BoothPanes>().0.clear();
            app.update();
            assert_eq!(app.world().resource::<DressUpPreview>().look, Some(look));
            assert_eq!(app.world().resource::<BoothPanes>().0.get(SLOT), Some(&1.));
        }
        app.add_systems(Last, clear);
        app.update();
        assert!(app.world().resource::<Album>().look.is_none());
        assert!(app.world().resource::<DressUpPreview>().look.is_none());
        assert!(!app.world().resource::<BoothPanes>().0.contains_key(SLOT));
    }
}
