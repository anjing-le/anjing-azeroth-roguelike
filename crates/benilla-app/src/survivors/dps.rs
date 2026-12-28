//! Effective damage by spell, measured against the run clock (no time spent paused or drafting).
use super::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        meter.after(hud::refresh_results).before(hud::fill_icons),
    );
}

#[derive(Clone, Copy, Debug)]
struct Row {
    spell: u32,
    total: f64,
    dps: f64,
    crits: u32,
    hits: u32,
    share: f64,
}
impl Row {
    fn crit_rate(&self) -> f64 {
        100. * f64::from(self.crits) / f64::from(self.hits.max(1))
    }
}
fn per_second(total: f64, seconds: f32) -> f64 {
    if seconds > 0. {
        total / f64::from(seconds)
    } else {
        0.
    }
}
fn rows(run: &Run) -> Vec<Row> {
    let mut totals = run.by_spell.clone();
    for skill in &run.abilities {
        totals.entry(skill.def.spell).or_default();
    }
    let mut list: Vec<_> = totals
        .into_iter()
        .map(|(spell, stat)| Row {
            spell,
            total: stat.total,
            dps: per_second(stat.total, run.elapsed - run.meter_began),
            crits: stat.crits,
            hits: stat.hits,
            share: if run.damage_done > 0. {
                stat.total / run.damage_done
            } else {
                0.
            },
        })
        .collect();
    list.sort_unstable_by(|a, b| b.total.total_cmp(&a.total).then(a.spell.cmp(&b.spell)));
    list
}

fn spell_label(spell: u32, spells: Option<&crate::ui_action::Spells>, lang: Locale) -> String {
    data::ABILITIES
        .iter()
        .find(|d| d.spell == spell)
        .map(|d| hud::ability_name(d, spells, lang))
        .unwrap_or_else(|| {
            match spell {
                15473 => lang.text("Shadowy Apparition", "暗影幻灵"),
                crate::survivors::styles::TOUCH => lang.text("Vampiric Touch", "吸血鬼之触"),
                2818 => lang.text("Deadly Poison", "致命毒药"),
                28158 => lang.text("Venom Pool", "剧毒之池"),
                12654 => lang.text("Ignite", "点燃"),
                23056 => lang.text("Infernal", "地狱火"),
                _ => lang.text("Other", "其他"),
            }
            .into()
        })
}

pub(in crate::survivors) fn top_skill(
    r: &Run,
    spells: Option<&crate::ui_action::Spells>,
    l: Locale,
) -> Option<(u32, String, f64)> {
    let row = rows(r).into_iter().find(|r| r.total > 0.)?;
    Some((row.spell, spell_label(row.spell, spells, l), row.dps))
}

fn number(value: f64) -> String {
    if value >= 1e6 {
        format!("{:.2}M", value / 1e6)
    } else if value >= 10000. {
        format!("{:.1}k", value / 1e3)
    } else {
        format!("{value:.0}")
    }
}

#[derive(Component)]
struct Meter;
#[derive(Component)]
struct Fill(usize);
#[derive(Component, Clone, Copy)]
enum Cell {
    Summary,
    Live(usize),
    Total(usize),
    Dps(usize),
    Crit(usize),
    Share(usize),
}
impl Cell {
    fn value(self, run: &Run, rows: &[Row], lang: Locale) -> String {
        match self {
            Cell::Summary => format!(
                "{}   ·   {} DPS",
                number(run.damage_done),
                number(per_second(run.damage_done, run.elapsed - run.meter_began))
            ),
            Cell::Live(i) => {
                let r = rows[i];
                format!(
                    "{}   {} DPS   {:.0}% {}   {:.1}%",
                    number(r.total),
                    number(r.dps),
                    r.crit_rate(),
                    lang.text("crit", "暴击"),
                    r.share * 100.
                )
            }
            Cell::Total(i) => format!("{:.0}", rows[i].total),
            Cell::Dps(i) => format!("{:.1}", rows[i].dps),
            Cell::Crit(i) => format!("{:.1}%", rows[i].crit_rate()),
            Cell::Share(i) => format!("{:.1}%", rows[i].share * 100.),
        }
    }
}

fn value(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    node: Node,
    cell: Cell,
    text: String,
    size: f32,
    col: Color,
) {
    ui.spawn((
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexEnd,
            ..node
        },
        FocusPolicy::Pass,
    ))
    .with_children(|c| {
        c.spawn((
            cell,
            hud::text_bundle(t.f(), text, size, col),
            FocusPolicy::Pass,
        ));
    });
}

fn meter_width(result: bool, phone: bool) -> f32 {
    if result {
        688.
    } else if phone {
        318.
    } else {
        274.
    }
}

fn paint(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    run: &Run,
    list: &[Row],
    spells: Option<&crate::ui_action::Spells>,
    result: bool,
    phone: bool,
) {
    // Spell.dbc has a school index, not a school mask.
    const COLORS: [u32; 7] = [
        0x95683b, 0xffc942, 0xf46718, 0x37a753, 0x42abec, 0x9550cf, 0xf482be,
    ];
    let width = meter_width(result, phone);
    let pitch = if result { 29. } else { 41. };
    // The native strip stores top and bottom rotated. GlueArt has already
    // split and oriented the eight tiles for the shared backdrop renderer.
    if let Some(edges) = &t.art.tooltip_border {
        backdrop_border(ui, edges, 12., Color::WHITE);
    }
    label(
        ui,
        t,
        rect(11., 3., 122., 26.),
        t.t("Damage", "伤害统计"),
        if phone { 18. } else { 15. },
        GOLD,
    );
    value(
        ui,
        t,
        rect(
            if phone { 105. } else { width - 180. },
            3.,
            if phone { 200. } else { 167. },
            26.,
        ),
        Cell::Summary,
        Cell::Summary.value(run, list, t.lang),
        if phone { 16. } else { 14. },
        GOLD,
    );
    if result {
        for (x, name) in [
            (260., t.t("Damage", "总伤害")),
            (365., "DPS"),
            (470., t.t("Crit", "暴击率")),
            (575., t.t("Share", "占比")),
        ] {
            label(
                ui,
                t,
                Node {
                    justify_content: JustifyContent::FlexEnd,
                    ..rect(x, 28., 92., 22.)
                },
                name,
                13.,
                MUTE,
            );
        }
        label(
            ui,
            t,
            rect(14., 28., 178., 22.),
            t.t("Spell", "技能"),
            13.,
            MUTE,
        );
    }
    for (i, row) in list.iter().enumerate() {
        let y = if result { 53. } else { 31. } + i as f32 * pitch;
        let name = spell_label(row.spell, spells, t.lang);
        let school = spells
            .and_then(|s| s.catalog.get(row.spell))
            .map_or(0, |s| s.school as usize);
        let col = hud::rgb(*COLORS.get(school).unwrap_or(&COLORS[0])).with_alpha(0.84);
        ui.spawn((
            rect(8., y, width - 18., pitch - 3.),
            BackgroundColor(Color::srgba(0., 0., 0., 0.43)),
            FocusPolicy::Pass,
        ))
        .with_children(|b| {
            b.spawn((
                Fill(i),
                Node {
                    width: percent(row.share as f32 * 100.),
                    height: percent(100.),
                    ..default()
                },
                ImageNode::default(),
                UiArt::tinted(r"Interface\TargetingFrame\UI-StatusBar", col),
                FocusPolicy::Pass,
            ));
        });
        let d = if result { 22. } else { 30. };
        if row.spell != 0 {
            ui.spawn((
                rect(11., y + (pitch - 3. - d) / 2., d, d),
                ImageNode::default(),
                SpellIcon(row.spell),
                FocusPolicy::Pass,
            ));
        }
        if result {
            label(
                ui,
                t,
                rect(42., y, 211., pitch - 3.),
                name,
                14.,
                Color::WHITE,
            );
            for (x, cell) in [
                (260., Cell::Total(i)),
                (365., Cell::Dps(i)),
                (470., Cell::Crit(i)),
                (575., Cell::Share(i)),
            ] {
                value(
                    ui,
                    t,
                    rect(x, y, 92., pitch - 3.),
                    cell,
                    cell.value(run, list, t.lang),
                    14.,
                    Color::WHITE,
                );
            }
        } else {
            label(
                ui,
                t,
                rect(48., y + 1., width - 64., 18.),
                name,
                if phone { 17. } else { 14. },
                Color::WHITE,
            );
            let cell = Cell::Live(i);
            value(
                ui,
                t,
                rect(42., y + 18., width - 58., 18.),
                cell,
                cell.value(run, list, t.lang),
                if phone { 15. } else { 12. },
                PALE,
            );
        }
    }
}

#[derive(Default)]
struct Snapshot {
    layout: Option<(bool, bool, Locale, Vec<u32>)>,
    next: f32,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn meter(
    mut cmds: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    prefs: Res<SurvivorsSettings>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    art: Res<GlueArt>,
    spells: Option<Res<crate::ui_action::Spells>>,
    hud: Query<Entity, With<hud::HudRoot>>,
    over: Query<Entity, With<hud::OverRoot>>,
    meters: Query<Entity, With<Meter>>,
    mut labels: Query<(&Cell, &mut Text)>,
    mut fills: Query<(&Fill, &mut Node)>,
    mut snap: Local<Snapshot>,
    touch: Res<super::super::touch::TouchUi>,
) {
    let result = *phase.get() == Phase::GameOver;
    if !result && (*phase.get() != Phase::Playing || (!prefs.pin_dps_meter && !run.training)) {
        for e in &meters {
            cmds.entity(e).despawn();
        }
        snap.layout = None;
        return;
    }
    let Ok(parent) = (if result { over.single() } else { hud.single() }) else {
        return;
    };
    let loaded = spells.as_ref().is_some_and(|s| s.is_added());
    if snap.layout.is_some()
        && !touch.is_changed()
        && !phase.is_changed()
        && !lang.is_changed()
        && !loaded
        && (result || run.elapsed < snap.next)
    {
        return;
    }
    snap.next = run.elapsed + 0.25;
    let mut list = rows(&run);
    list.truncate(if result { 8 } else { 7 });
    let phone = !result && touch.mobile_layout();
    let layout = (
        result,
        phone,
        *lang,
        list.iter().map(|r| r.spell).collect::<Vec<_>>(),
    );
    if snap.layout.as_ref() == Some(&layout) && !loaded && !meters.is_empty() {
        for (cell, mut text) in &mut labels {
            let s = cell.value(&run, &list, *lang);
            if text.0 != s {
                text.0 = s;
            }
        }
        for (Fill(i), mut n) in &mut fills {
            n.width = percent(list[*i].share as f32 * 100.);
        }
        return;
    }
    snap.layout = Some(layout);
    for e in &meters {
        cmds.entity(e).despawn();
    }
    let node = if result {
        Node {
            width: px(688.),
            height: px(62. + 29. * list.len() as f32),
            flex_shrink: 0.,
            ..default()
        }
    } else {
        Node {
            position_type: PositionType::Absolute,
            top: px(196.),
            right: px(12.),
            width: px(meter_width(result, phone)),
            height: px(39. + 41. * list.len() as f32),
            ..default()
        }
    };
    let t = Theme {
        lang: *lang,
        fonts: &fonts,
        art: &art,
    };
    let id = cmds
        .spawn((Meter, frame(node), FocusPolicy::Pass))
        .with_children(|ui| paint(ui, t, &run, &list, spells.as_deref(), result, phone))
        .id();
    if result {
        cmds.entity(parent).insert_children(4, &[id]);
    } else {
        cmds.entity(parent).add_child(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shares_use_effective_damage_and_game_time() {
        let mut r = Run {
            elapsed: 10.,
            ..default()
        };
        r.record_damage(7, 90., true);
        r.record_damage(4, 30., false);
        r.record_damage(4, 0., true);
        let list = rows(&r);
        assert_eq!(list.len(), 2);
        assert_eq!(
            (list[0].spell, list[0].share, list[0].crits, list[0].dps),
            (7, 0.75, 1, 9.)
        );
        assert_eq!((list[1].share, list[1].crits), (0.25, 0));
        assert_eq!(per_second(1., 0.), 0.);
    }
}
