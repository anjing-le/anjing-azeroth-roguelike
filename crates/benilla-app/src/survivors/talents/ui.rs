//! Three real seven-row grids. Only compute the right-hand description on hover.
use super::*;
use crate::{
    glue::GlueClicks,
    survivors::{
        hud::{self, SpellIcon},
        i18n::HudFont,
        menu::{ArmoryTab, ArmoryTabBody},
        panel::*,
        settings::UiFocus,
    },
};
use bevy::ui::FocusPolicy;

#[derive(Component)]
struct Page;
#[derive(Component, Copy, Clone, PartialEq, Eq, Debug)]
enum Action {
    Node(u32, u32),
    Mile(u32, usize),
    Plan(usize),
    Reset,
}
#[derive(Component)]
enum Detail {
    Title,
    Body,
}
#[derive(Resource, Default)]
struct Focus {
    selected: Option<Action>,
    error: Option<Rejected>,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Focus>()
        .add_systems(Update, interact.before(hud::menu_preview))
        .add_systems(
            Update,
            (draw, describe)
                .chain()
                .after(hud::fill_icons)
                .run_if(in_state(Phase::Menu)),
        );
}
fn interact(
    mut account: ResMut<AccountSave>,
    talents: Option<Res<Talents>>,
    focus: Res<UiFocus>,
    buttons: Query<(Entity, &Interaction, &Action)>,
    clicks: Res<GlueClicks>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut view: ResMut<Focus>,
    phase: Res<State<Phase>>,
) {
    if *phase.get() != Phase::Menu || focus.modal {
        return;
    }
    let Some(ts) = talents else { return };
    for (e, i, a) in &buttons {
        let hover = *i != Interaction::None;
        let click = clicks.hit(e);
        let undo = hover && mouse.just_pressed(MouseButton::Right);
        if hover && matches!(a, Action::Mile(..) | Action::Node(..)) && view.selected != Some(*a) {
            view.selected = Some(*a);
            view.error = None;
        }
        if !click && !undo {
            continue;
        }
        view.error = None;
        let budget = account.shared_talent_points;
        let class = data::CLASSES[account.active_class].id;
        let h = account.hero_mut();
        let book = &mut h.talent_loadouts[h.active_loadout];
        match *a {
            Action::Plan(n) if click => {
                h.active_loadout = n;
                view.selected = None;
            }
            Action::Reset if click => {
                book.clear();
                view.selected = None;
            }
            Action::Node(tab, id) => {
                view.error = change(&ts.catalog, class, budget, book, tab, id, !undo).err()
            }
            _ => {}
        }
        break;
    }
}
fn tint(lit: bool, deep: bool) -> Color {
    if lit {
        if deep {
            GOLD
        } else {
            GREEN
        }
    } else {
        MUTE
    }
}
fn branch_points(tree: &[Talent], book: &Ranks) -> u32 {
    tree.iter().map(|n| u32::from(rank(book, n.id))).sum()
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut cmds: Commands,
    tabs: Query<(Entity, &ArmoryTabBody, &Node)>,
    pages: Query<Entity, With<Page>>,
    account: Res<AccountSave>,
    talents: Option<Res<Talents>>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
    mut view: ResMut<Focus>,
) {
    let Some((parent, _, n)) = tabs
        .iter()
        .find(|(_, body, _)| body.0 == ArmoryTab::Talents)
    else {
        return;
    };
    let (Some(ts), Some(mut assets)) = (talents, assets) else {
        return;
    };
    if !pages.is_empty() && !account.is_changed() && !lang.is_changed() && !ts.is_added() {
        return;
    }
    for page in &pages {
        cmds.entity(page).despawn();
    }
    if pages.is_empty() {
        *view = Focus::default();
    }
    let hero = account.hero();
    let class = &data::CLASSES[account.active_class];
    let book = &hero.talent_loadouts[hero.active_loadout];
    let t = Theme::new(*lang, &fonts);
    let w = width(n);
    let side = 248.;
    let cw = (w - side - 24.) / 3.;
    let budget = account.shared_talent_points;
    let left = budget.saturating_sub(spent(book));
    let page=cmds.spawn((Page,at(0.,0.,w,H))).with_children(|p|{
        for (i,tab) in ts.catalog.tabs_for_class(hero.race,class.id).into_iter().take(3).enumerate(){
            let Some(info)=branch(tab.id)else{continue};
            let nodes=ts.catalog.talents_in_tab(tab.id);
            let total=branch_points(nodes,book);
            let x=i as f32*(cw+8.);
            p.spawn(frame(at(x,0.,cw,H),EDGE,DARK)).with_children(|b|{
                let name=t.t(&tab.name,info.zh);
                t.center(b,at(0.,3.,cw,32.),format!("{name}   ·   {total}"),19.,GOLD);
                let inner=cw-6.;
                // The four quadrants cover the 300 × 331 TalentFrame background.
                for (q,suffix) in ["TopLeft","TopRight","BottomLeft","BottomRight"].iter().enumerate(){
                    let path=format!(r"Interface\TalentFrame\{}-{suffix}.blp",tab.background);
                    let Some(img)=assets.sprite_texture(&path,&mut images)else{continue};
                    let x=if q%2==0{0.}else{256.};
                    let y=if q<2{0.}else{256.};
                    let sw=if x==0.{256.}else{44.};let sh=if y==0.{256.}else{75.};
                    b.spawn((at(2.+inner*x/300.,37.+404.*y/331.,inner*sw/300.+0.5,404.*sh/331.+0.5),
                        ImageNode{image:img,rect:Some(Rect::new(0.,0.,sw,sh)),color:Color::srgba(0.72,0.72,0.72,0.73),..default()},FocusPolicy::Pass));
                }
                line(b,at(2.,37.,22.,404.),Color::srgba(0.,0.,0.,0.62));
                let cx=|col:u32|24.+(cw-30.)*(col as f32+0.5)/4.;
                let cy=|row:u32|66.+57.5*row as f32;
                for j in 0..7 {
                    t.center(b,at(1.,cy(j)-11.,24.,22.),format!("{}",j*5),12.,tint(total>=j*5,false));
                }
                for n in nodes {
                    if let Some(src)=nodes.iter().find(|p|p.id==n.prereq_talent){
                        let col=if u32::from(rank(book,src.id))>n.prereq_rank{GOLD}else{MUTE};
                        let x=cx(src.col);let y=cy(src.row);
                        line(b,at(x-1.,y,2.,cy(n.row)-y),col);
                        if src.col!=n.col{line(b,at(x.min(cx(n.col)),cy(n.row), (x-cx(n.col)).abs(),2.),col);}
                    }
                }
                for n in nodes {
                    let r=rank(book,n.id);
                    let max=n.max_rank();
                    let full=u32::from(r)==max;
                    let unlocked=eligible(nodes,n,book);
                    let col=if full{GOLD}else if r>0 || unlocked&&left>0 {GREEN}else if !unlocked && n.prereq_talent!=0 {RED}else{MUTE};
                    b.spawn((Button,Action::Node(tab.id,n.id),frame(at(cx(n.col)-21.,cy(n.row)-22.,43.,43.),col,DARK)))
                    .with_children(|cell|{
                        cell.spawn((at(1.,1.,39.,39.),ImageNode::default(),SpellIcon(n.ranks[usize::from(r.saturating_sub(1))]),FocusPolicy::Pass));
                        if !unlocked {line(cell,at(1.,1.,39.,39.),Color::srgba(0.,0.,0.,0.67));}
                        line(cell,at(15.,29.,32.,17.),Color::BLACK);
                        t.center(cell,at(15.,29.,32.,17.),format!("{r}/{max}"),13.,col);
                    });
                }
                for (i,m) in info.milestones.iter().enumerate(){
                    let need=(i+1) as u32*10;
                    let earned=total>=need;
                    let c=if i==2{GOLD}else{VIOLET};
                    b.spawn((Button,Action::Mile(tab.id,i),frame(at(8.,452.+i as f32*42.,cw-18.,36.),if earned{c}else{EDGE},if earned{SELECT}else{DIM})))
                    .with_children(|row|{
                        t.center(row,at(0.,0.,38.,34.),need.to_string(),15.,c);
                        t.label(row,at(41.,0.,cw-66.,34.),t.t(m.name.0,m.name.1),14.,if earned{GOLD}else{PALE});
                    });
                }
            });
        }
        p.spawn(frame(at(w-side,0.,side,H),EDGE,DARK)).with_children(|b|{
            t.center(b,at(0.,7.,side,30.),t.t("Talent loadout","天赋方案"),20.,GOLD);
            for i in 0..3 {t.button(b,at(12.+75.*i as f32,44.,70.,34.),Action::Plan(i),["I","II","III"][i],hero.active_loadout==i);}
            t.label(b,at(14.,89.,side-28.,24.),format!("{}   {left} / {budget}",t.t("Available","可用点数")),16.,GREEN);
            t.label(b,at(14.,117.,side-28.,22.),format!("{}   {budget} / 51",t.t("Account","账号点数")),15.,PALE);
            let xp=if budget==LIMIT{COST}else{account.talent_xp.min(COST)};
            line(b,at(14.,148.,side-28.,21.),DIM);
            line(b,at(14.,148.,(side-28.)*xp as f32/COST as f32,21.),hud::rgb(0x67449c));
            t.center(b,at(12.,148.,side-24.,21.),format!("{}   {xp} / 100",t.t("Talent XP","天赋经验")),13.,PALE);
            t.button(b,at(13.,181.,side-26.,34.),Action::Reset,t.t("Reset for free","免费重置本方案"),false);
            line(b,at(13.,231.,side-26.,1.),EDGE);
            for (part,y,h,size,col) in [(Detail::Title,244.,50.,18.,GOLD),(Detail::Body,298.,176.,15.,PALE)]{
                b.spawn((at(15.,y,side-30.,h),FocusPolicy::Pass)).with_children(|c|{
                    c.spawn((part,hud::text_bundle(t.font,"",size,col),FocusPolicy::Pass));
                });
            }
            line(b,at(13.,480.,side-26.,1.),EDGE);
            t.label(b,at(15.,486.,side-30.,90.),t.t("Left click to learn. Right click to refund. Invest 5 points per row. Your leading tree draws more often.","左键加点，右键退点。每投入 5 点解锁下一层。投入最多的专精提高对应技能抽取权重。"),14.,MUTE);
        });
    }).id();
    cmds.entity(parent).add_child(page);
}

fn describe(
    view: Res<Focus>,
    mut labels: Query<(&Detail, &mut Text)>,
    account: Res<AccountSave>,
    talents: Option<Res<Talents>>,
    spells: Option<Res<crate::ui_action::Spells>>,
    lang: Res<Locale>,
    new_pages: Query<(), Added<Page>>,
) {
    if labels.is_empty()
        || (new_pages.is_empty()
            && !view.is_changed()
            && !account.is_changed()
            && !lang.is_changed())
    {
        return;
    }
    let Some(ts) = talents else { return };
    let hero = account.hero();
    let book = &hero.talent_loadouts[hero.active_loadout];
    let mut title = lang.text("Account progression", "全账号继承").to_string();
    let mut body=lang.text("Earn points by killing enemies and bosses. All nine classes share your budget. Each preset spends it independently. Hover over a talent or milestone.","击杀小怪、首领和通关都能获得天赋经验。九个职业共享点数，每套方案可独立分配。悬停查看天赋或里程碑详情。").to_string();
    let node_name = |n: &Talent| -> String {
        if lang.zh() {
            nodes::node(n.id).map_or("天赋", |e| e.0).to_owned()
        } else {
            spells
                .as_ref()
                .and_then(|sp| sp.catalog.get(n.ranks[0]))
                .map_or("Talent", |s| &s.name)
                .to_string()
        }
    };
    match view.selected {
        Some(Action::Mile(tab, i)) => {
            let Some(tree) = branch(tab) else { return };
            let m = &tree.milestones[i];
            title = lang.text(m.name.0, m.name.1).to_string();
            let pts = branch_points(ts.catalog.talents_in_tab(tab), book);
            body = format!(
                "{}   {pts} / {}\n\n{}",
                lang.text("Tree points", "本系点数"),
                (i + 1) * 10,
                lang.text(m.effect.0, m.effect.1)
            );
        }
        Some(Action::Node(tab, id)) => {
            let Some(n) = ts.catalog.talent(tab, id) else {
                return;
            };
            let Some((_, boost)) = nodes::node(id) else {
                return;
            };
            title = node_name(n);
            let level = rank(book, id);
            body = format!(
                "{} {level} / {}    ·    {} {}\n{}",
                lang.text("Rank", "等级"),
                n.max_rank(),
                lang.text("Needs", "本系需要"),
                n.row * 5,
                boost.description(*lang, level)
            );
            if u32::from(level) < n.max_rank() {
                body += &format!(
                    "\n{}  {}",
                    lang.text("Next", "下一级"),
                    boost.description(*lang, level + 1)
                );
            }
            if let Some(pre) = ts.catalog.talent(tab, n.prereq_talent) {
                body += &format!(
                    "\n{} {} {}",
                    lang.text("Requires", "前置"),
                    node_name(pre),
                    n.prereq_rank + 1
                );
            }
            if let Some(err) = view.error {
                body += "\n\n";
                body += match err {
                    Rejected::Budget => lang.text("No points left.", "没有剩余天赋点。"),
                    Rejected::Locked => lang.text(
                        "Check the row and prerequisite.",
                        "请先满足层数和前置要求。",
                    ),
                    Rejected::Full => lang.text("Maximum rank reached.", "已达到最高等级。"),
                    Rejected::Dependency => lang.text(
                        "Refund dependent talents first.",
                        "请先退掉依赖此点的天赋。",
                    ),
                    Rejected::Empty => lang.text("Nothing to refund.", "此处没有可退的点数。"),
                };
            }
        }
        _ => {}
    }
    for (slot, mut label) in &mut labels {
        label.0 = match slot {
            Detail::Title => title.clone(),
            Detail::Body => body.clone(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn left_release_right_press_free_reset_and_plan_switch_are_separate() {
        let path = benilla_formats::wow_data_or_skip!();
        let mut chain = benilla_formats::open_chain(&path).unwrap();
        let mut app = App::new();
        app.insert_resource(State::new(Phase::Menu))
            .insert_resource(AccountSave {
                active_class: 6,
                shared_talent_points: 10,
                ..default()
            })
            .insert_resource(Talents {
                catalog: benilla_formats::load_talent_catalog(&mut chain).unwrap(),
            })
            .init_resource::<GlueClicks>()
            .init_resource::<UiFocus>()
            .init_resource::<Focus>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, (crate::glue::glue_clicks, interact).chain());
        let e = app
            .world_mut()
            .spawn((Action::Node(41, 26), Interaction::None))
            .id();
        let click = |app: &mut App, action| {
            app.world_mut()
                .entity_mut(e)
                .insert((action, Interaction::Pressed));
            app.update();
            app.world_mut().entity_mut(e).insert(Interaction::Hovered);
            app.update();
        };
        let plans = |app: &App| {
            app.world()
                .resource::<AccountSave>()
                .hero()
                .talent_loadouts
                .each_ref()
                .map(spent)
        };
        click(&mut app, Action::Node(41, 26));
        click(&mut app, Action::Node(41, 26));
        assert_eq!(plans(&app), [2, 0, 0]);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        assert_eq!(plans(&app), [1, 0, 0]);
        click(&mut app, Action::Plan(2));
        click(&mut app, Action::Node(61, 37));
        assert_eq!(plans(&app), [1, 0, 1]);
        click(&mut app, Action::Reset);
        assert_eq!(plans(&app), [1, 0, 0]);
        assert_eq!(
            app.world().resource::<AccountSave>().shared_talent_points,
            10
        );
    }
}
