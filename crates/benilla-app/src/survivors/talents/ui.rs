//! The three seven-row grids share the same rank rules for mouse and touch.
use super::*;
use crate::{
    glue::GlueClicks,
    survivors::{
        hud::{self, SpellIcon},
        i18n::HudFont,
        menu::{ArmoryTab, ArmoryTabBody},
        panel::*,
        settings::UiFocus,
        touch::{self, TouchUi},
    },
};
use bevy::ui::FocusPolicy;

#[derive(Component)]
struct Page;
#[derive(Component, Copy, Clone, PartialEq, Eq, Debug)]
enum Action {
    Node(u32, u32),
    Adjust(bool),
    Mile(u32, usize),
    Plan(usize),
    Utility(usize, bool),
    Aim(Spec, bool),
    Guide(Spec),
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
    guide: Option<Spec>,
    redraw: bool,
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
    touch: Res<TouchUi>,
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
        let undo = !touch.0 && hover && mouse.just_pressed(MouseButton::Right);
        let inspect = if touch.0 { click } else { hover };
        if inspect
            && matches!(
                a,
                Action::Mile(..) | Action::Node(..) | Action::Utility(..) | Action::Aim(..)
            )
            && (view.selected != Some(*a) || touch.is_changed())
        {
            view.selected = Some(*a);
            view.redraw |= touch.0;
            view.error = None;
        }
        if !click && !undo {
            continue;
        }
        // Selecting a talent never spends a point on a touch screen.
        let (action, undo) = match *a {
            Action::Node(..) | Action::Mile(..) if touch.0 => break,
            Action::Adjust(add) if touch.0 && click => {
                let Some(node @ Action::Node(..)) = view.selected else {
                    break;
                };
                (node, !add)
            }
            _ => (*a, undo),
        };
        view.error = None;
        let budget = account.shared_talent_points;
        let class = data::CLASSES[account.active_class].id;
        let h = account.hero_mut();
        let book = &mut h.talent_loadouts[h.active_loadout];
        match action {
            Action::Plan(n) if click => {
                h.active_loadout = n;
                view.selected = None;
            }
            Action::Utility(row, right) if click => {
                h.choices[h.active_loadout].utility[row] = right
            }
            Action::Aim(spec, single) if click => {
                h.choices[h.active_loadout].single[spec as usize % 3] = single
            }
            Action::Guide(spec) if click => {
                view.guide = Some(spec);
                view.redraw = true;
            }
            Action::Reset if click => {
                book.clear();
                h.choices[h.active_loadout] = default();
                view.guide = None;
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
/// Intersection of a square and its 45-degree rotation is a regular octagon.
fn octagon(
    p: &mut ChildSpawnerCommands,
    x: f32,
    y: f32,
    size: f32,
    icon: u32,
    action: Action,
    active: bool,
) {
    let clip = |n: Node| Node {
        overflow: Overflow::clip(),
        ..n
    };
    p.spawn((Button, action, clip(at(x, y, size, size))))
        .with_children(|c| {
            for (inset, col) in [(0., if active { GOLD } else { EDGE }), (2., DARK)] {
                let w = size - inset * 2.;
                c.spawn((clip(at(inset, inset, w, w)), FocusPolicy::Pass))
                    .with_children(|s| {
                        s.spawn((
                            at(0., 0., w, w),
                            UiTransform::from_rotation(Rot2::degrees(45.)),
                            BackgroundColor(col),
                            FocusPolicy::Pass,
                        ));
                    });
            }
            let edge = size * 0.18;
            c.spawn((
                at(edge, edge, size - edge * 2., size - edge * 2.),
                ImageNode::default(),
                SpellIcon(icon),
                FocusPolicy::Pass,
            ));
            if !active {
                line(
                    c,
                    at(edge, edge, size - edge * 2., size - edge * 2.),
                    Color::srgba(0., 0., 0., 0.58),
                );
            }
        });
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
    touch: Res<TouchUi>,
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
    if !pages.is_empty()
        && !view.redraw
        && !account.is_changed()
        && !lang.is_changed()
        && !ts.is_added()
    {
        return;
    }
    for page in &pages {
        cmds.entity(page).despawn();
    }
    if pages.is_empty() && !view.redraw {
        *view = Focus::default();
    }
    let hero = account.hero();
    let class = &data::CLASSES[account.active_class];
    let book = &hero.talent_loadouts[hero.active_loadout];
    let t = Theme::new(*lang, &fonts);
    let w = width(n);
    if view.redraw {
        view.redraw = false;
    }
    let side = if touch.0 { 248. } else { 205. };
    let common = 198.;
    let cw = (w - common - side - 32.) / 3.;
    let choices = hero.choices[hero.active_loadout];
    let specs = crate::survivors::draft::branches(class.id);
    let guide = view.guide.filter(|s| specs.contains(s)).unwrap_or_else(|| {
        specs
            .into_iter()
            .max_by_key(|s| {
                let info = &TREES[*s as usize];
                (
                    branch_points(ts.catalog.talents_in_tab(info.tab), book),
                    crate::survivors::draft::pool(*s)[0] == class.start,
                )
            })
            .unwrap_or(specs[0])
    });
    let suggested = &crate::survivors::styles::STYLES[guide as usize];
    let best = route(&ts.catalog, suggested.main, suggested.off, LIMIT);
    let budget = account.shared_talent_points;
    let left = budget.saturating_sub(spent(book));
    let page=cmds.spawn((Page,at(0.,0.,w,H))).with_children(|p|{
        p.spawn(frame(at(0.,0.,common,H),EDGE,DARK)).with_children(|b|{
            t.center(b,at(0.,5.,common,30.),t.t("Class passives","通用天赋"),19.,GOLD);
            t.center(b,at(0.,36.,common,20.),t.t("Choose one per row","每层二选一 · 自动生效"),13.,MUTE);
            for row in 0..4 {
                let y=70.+row as f32*119.;
                line(b,at(26.,y+26.,common-52.,2.),EDGE);
                if row<3 {line(b,at(98.,y+50.,2.,93.),EDGE);}
                for j in 0..2 {
                    let right=j==1;
                    let chosen=choices.utility[row]==right;
                    let x=4.+j as f32*94.;
                    let opt=forks::OPTIONS[row][j];
                    octagon(b,x+18.,y,54.,opt.icon,Action::Utility(row,right),chosen);
                    t.center(b,at(x,y+59.,90.,36.),t.t(opt.name.0,opt.name.1),14.,if chosen {GOLD}else{MUTE});
                }
            }
            t.center(b,at(8.,534.,common-16.,40.),t.t("Free · Saved per preset","免费切换 · 随方案保存"),13.,GREEN);
        });
        for (i,tab) in ts.catalog.tabs_for_class(hero.race,class.id).into_iter().take(3).enumerate(){
            let Some(info)=branch(tab.id)else{continue};
            let nodes=ts.catalog.talents_in_tab(tab.id);
            let total=branch_points(nodes,book);
            let x=common+8.+i as f32*(cw+8.);
            let guiding=info.spec==guide;
            p.spawn(frame(at(x,0.,cw,H),if guiding{GOLD}else{EDGE},DARK)).with_children(|b|{
                let name=t.t(&tab.name,info.zh);
                t.button(b,at(3.,2.,cw-8.,32.),Action::Guide(info.spec),format!("{name}   ·   {total}"),guiding);
                let inner=cw-6.;
                // The four quadrants cover the 300 × 331 TalentFrame background.
                for (q,suffix) in ["TopLeft","TopRight","BottomLeft","BottomRight"].iter().enumerate(){
                    let path=format!(r"Interface\TalentFrame\{}-{suffix}.blp",tab.background);
                    let Some(img)=assets.sprite_texture(&path,&mut images)else{continue};
                    let x=if q%2==0{0.}else{256.};
                    let y=if q<2{0.}else{256.};
                    let sw=if x==0.{256.}else{44.};let sh=if y==0.{256.}else{75.};
                    b.spawn((at(2.+inner*x/300.,37.+350.*y/331.,inner*sw/300.+0.5,350.*sh/331.+0.5),
                        ImageNode{image:img,rect:Some(Rect::new(0.,0.,sw,sh)),color:Color::srgba(0.72,0.72,0.72,0.73),..default()},FocusPolicy::Pass));
                }
                line(b,at(2.,37.,22.,350.),Color::srgba(0.,0.,0.,0.62));
                let cx=|col:u32|24.+(cw-30.)*(col as f32+0.5)/4.;
                let cy=|row:u32|60.+50.*row as f32;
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
                    let suggested=rank(&best,n.id);
                    if suggested>r {
                        line(b,at(cx(n.col)-23.,cy(n.row)-24.,47.,47.),if unlocked{hud::rgb(0x5cc8ef)}else{hud::rgb(0x32637e)});
                    }
                    if touch.0 && view.selected==Some(Action::Node(tab.id,n.id)) {
                        line(b,at(cx(n.col)-24.,cy(n.row)-25.,49.,49.),GOLD);
                    }
                    b.spawn((Button,Action::Node(tab.id,n.id),frame(at(cx(n.col)-21.,cy(n.row)-22.,43.,43.),col,DARK)))
                    .with_children(|cell|{
                        cell.spawn((at(1.,1.,39.,39.),ImageNode::default(),SpellIcon(n.ranks[usize::from(r.saturating_sub(1))]),FocusPolicy::Pass));
                        if !unlocked {line(cell,at(1.,1.,39.,39.),Color::srgba(0.,0.,0.,0.67));}
                        line(cell,at(15.,29.,32.,17.),Color::BLACK);
                        t.center(cell,at(15.,29.,32.,17.),format!("{r}/{max}"),13.,col);
                    });
                }
                for j in 0..2 {
                    let opt=forks::OPTIONS[4][j];
                    let x=6.+j as f32*cw*0.5;
                    let active=choices.single[info.spec as usize%3]==(j==1);
                    octagon(b,x,397.,38.,opt.icon,Action::Aim(info.spec,j==1),active);
                    t.center(b,at(x+38.,393.,cw*0.5-46.,45.),t.t(opt.name.0,opt.name.1),13.,if active&&total>=10{GREEN}else{MUTE});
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
            crate::survivors::gear::recommend_button(b,t,9.,3.,side-18.);
            for i in 0..3 {t.button(b,at(8.+63.*i as f32,44.,58.,34.),Action::Plan(i),["I","II","III"][i],hero.active_loadout==i);}
            t.label(b,at(14.,89.,side-28.,24.),format!("{}   {left} / {budget}",t.t("Available","可用点数")),16.,GREEN);
            t.label(b,at(14.,117.,side-28.,22.),format!("{}   {budget} / 51",t.t("Account","账号点数")),15.,PALE);
            let xp=if budget==LIMIT{COST}else{account.talent_xp.min(COST)};
            line(b,at(14.,148.,side-28.,21.),DIM);
            line(b,at(14.,148.,(side-28.)*xp as f32/COST as f32,21.),hud::rgb(0x67449c));
            t.center(b,at(12.,148.,side-24.,21.),format!("{}   {xp} / 100",t.t("Talent XP","天赋经验")),13.,PALE);
            t.button(b,at(13.,181.,side-26.,34.),Action::Reset,t.t("Reset for free","免费重置本方案"),false);
            t.center(b,at(4.,216.,side-8.,25.),t.t(suggested.name.0,suggested.name.1),15.,GOLD);
            line(b,at(13.,242.,side-26.,1.),EDGE);
            for (part,y,h,size,col) in [(Detail::Title,244.,50.,18.,GOLD),(Detail::Body,298.,176.,15.,PALE)]{
                b.spawn((at(15.,y,side-30.,h),FocusPolicy::Pass)).with_children(|c|{
                    c.spawn((part,hud::text_bundle(t.font,"",size,col),FocusPolicy::Pass));
                });
            }
            line(b,at(13.,480.,side-26.,1.),EDGE);
            if touch.0 {
                if matches!(view.selected, Some(Action::Node(..))) {
                    for (x, add, label) in [(6., true, t.t("+1 pt", "+1 点")), (126., false, t.t("-1 pt", "-1 点"))] {
                        touch::large_button(b,t,at(x,486.,114.,92.),Action::Adjust(add),label,add);
                    }
                } else {
                    t.label(b,at(13.,486.,side-26.,90.),t.t("Tap a talent, then use +1 or -1. Five points unlock a row.","点选天赋后，点下方按钮加点或退点。每 5 点解锁一层。"),16.,GOLD);
                }
                return;
            }
            t.label(b,at(13.,486.,side-26.,90.),t.t("Click a tree header for its blue route. Left: learn. Right: refund. Five points per row.","点树名切换推荐流派。蓝框标出路线。左键加点，右键退点，每 5 点解锁一层。"),14.,hud::rgb(0x89cbe8));
        });
    }).id();
    cmds.entity(parent).add_child(page);
}

fn describe(
    touch: Res<TouchUi>,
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
    if touch.0 {
        body = lang.text("Tap a talent or milestone to see its effects. The account budget is shared. Each preset spends it independently.", "点按天赋或里程碑查看效果。九个职业共享点数，每套方案可独立分配。").to_owned();
    }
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
        Some(a @ (Action::Utility(..) | Action::Aim(..))) => {
            let (row, right) = match a {
                Action::Utility(x, r) => (x, r),
                Action::Aim(_, r) => (4, r),
                _ => unreachable!(),
            };
            let opt = forks::OPTIONS[row][usize::from(right)];
            title = lang.text(opt.name.0, opt.name.1).into();
            body = lang.text(opt.effect.0, opt.effect.1).into();
        }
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
            .init_resource::<TouchUi>()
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
        app.world_mut().resource_mut::<TouchUi>().0 = true;
        click(&mut app, Action::Node(41, 26));
        assert_eq!(plans(&app), [1, 0, 0]);
        click(&mut app, Action::Adjust(true));
        assert_eq!(plans(&app), [2, 0, 0]);
        click(&mut app, Action::Adjust(false));
        assert_eq!(plans(&app), [1, 0, 0]);
        app.world_mut().resource_mut::<TouchUi>().0 = false;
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
