//! Raid warnings share the existing localized notice queue. Their timer runs
//! on active game time, so reading a draft cannot eat the whole warning.
use super::{
    hud, i18n::Locale, panel::at, privacy, profile::AccountSave, settings::SurvivorsSettings,
    touch::TouchUi, Notice, Phase, Run,
};
use bevy::{
    prelude::*,
    ui::FocusPolicy,
    window::{AppLifecycle, WindowFocused},
};

const DURATION:f32=2.5;
const BANDS:usize=8;
const WIDTH:f32=404.;
const HEIGHT:f32=48.;

impl Notice {
    fn raid(self)->bool {
        matches!(self, Self::Approaching(_) | Self::Frenzy | Self::Rare(_) | Self::FinalCache)
    }
}
impl Run {
    pub(super) fn alert(&mut self,n:Notice){
        debug_assert!(n.raid());
        self.banners.push_front((n,DURATION));
        self.push_chat(n);
        // Multiple simultaneous bosses produce only one warning sound.
        self.sounds.raid=true;
    }
}

#[derive(Component)]
pub(super) struct Band(usize);
#[derive(Component)]
pub(super) struct Edge(usize);

pub(super) fn banner(root:&mut ChildSpawnerCommands,font:&Handle<Font>){
    // Each clip shows a band of the same shaped string. This keeps kerning
    // intact and works with either the native Latin face or the CJK face.
    root.spawn((at(0.,190.,WIDTH,HEIGHT),FocusPolicy::Pass)).with_children(|p|{
        for i in 0..BANDS {
            let h=HEIGHT/BANDS as f32;
            let y=i as f32*h;
            p.spawn((Node{overflow:Overflow::clip(),..at(0.,y,WIDTH,h)},FocusPolicy::Pass)).with_children(|clip|{
                clip.spawn((Node{align_items:AlignItems::Center,justify_content:JustifyContent::Center,..at(0.,-y,WIDTH,HEIGHT)},FocusPolicy::Pass))
                    .with_child((Band(i),hud::centered_bundle(font,"",28.,Color::WHITE),FocusPolicy::Pass));
            });
        }
    });
}
fn alpha(left:f32)->f32 {
    let t=(left/0.72).clamp(0.,1.);
    t*t*(3.-2.*t)
}
fn text_size(text:&str,raid:bool)->f32 {
    let em:f32=text.chars().map(|c| if c.is_ascii(){0.62}else{1.}).sum();
    (WIDTH*0.973/em.max(1.)).min(if raid{33.}else{24.})
}

pub(super) fn show(
    mut r:ResMut<Run>, phase:Res<State<Phase>>,time:Res<Time>,
    prefs:Res<SurvivorsSettings>,lang:Res<Locale>,a:Res<AccountSave>,
    mut text:Query<(&Band,&mut Text,&mut TextFont,&mut TextColor,&mut TextShadow)>,
){
    let mut label=String::new();
    let mut tint=super::panel::GOLD;
    let mut fade=1.;
    let mut raid=false;
    if *phase.get()==Phase::Playing {
        if let Some((notice,left))=r.banners.front_mut(){
            raid=notice.raid();
            label=lang.notice(*notice,prefs.click_to_open_chest);
            tint=match *notice{
                Notice::Gear(p,_)=>p.tint(&a),
                Notice::Relic(item)=>super::gear::quality(if item.skill().is_some(){6}else{3}),
                _=>tint,
            };
            fade=alpha(*left);
            *left-=time.delta_secs();
            if *left<=0. {r.banners.pop_front();}
        }
    }
    let size=text_size(&label,raid);
    for (band,mut t,mut font,mut color,mut shadow) in &mut text {
        if t.0!=label {t.0.clone_from(&label);}
        if font.font_size!=size {font.font_size=size;}
        let v=band.0 as f32/(BANDS-1) as f32;
        let c=if raid {Color::srgb(1.,0.93-0.54*v,0.35-0.34*v)} else {tint};
        color.set_if_neq(TextColor(c.with_alpha(fade)));
        if shadow.color.alpha()!=fade {shadow.color.set_alpha(fade);}
    }
}

fn gradient(i:usize,alpha:f32)->BackgroundGradient {
    let edge=Color::srgba(0.56,0.,0.,alpha);
    let stops=vec![ColorStop::percent(edge,0.),ColorStop::percent(edge.with_alpha(0.),100.)];
    let g=match i{
        0=>LinearGradient::to_bottom(stops),1=>LinearGradient::to_top(stops),
        2=>LinearGradient::to_right(stops),_=>LinearGradient::to_left(stops),
    };
    BackgroundGradient::from(g)
}

pub(super) fn edges(cmd:&mut Commands){
    // A viewport overlay, behind all HUD panels, extending beyond the phone's
    // safe area. Pass-through nodes leave both movement and aiming available.
    for i in 0..4 {
        cmd.spawn((Edge(i),Node{
            position_type:PositionType::Absolute,
            top:if i==1 {Val::Auto}else{px(0.)},
            left:if i==3{Val::Auto}else{px(0.)},
            right:if i==3{px(0.)}else{Val::Auto},
            bottom:if i==1{px(0.)}else{Val::Auto},
            width:if i<2 {percent(100)}else{percent(7)},
            height:if i<2 {percent(11)}else{percent(100)},
            display:Display::None,..default()
        },gradient(i,0.),GlobalZIndex(90),FocusPolicy::Pass));
    }
}
fn critical(hp:f32,max:f32,shield:f32,remaining:f32)->bool{
    let effective=hp+if remaining>0. {shield.max(0.)} else {0.};
    hp>0. && effective*10. < 3.*max
}
fn pulse(low:bool,elapsed:f32,dt:f32,last:f32)->f32{
    let target=if low {0.42+0.16*(elapsed*5.4).sin()}else{0.};
    last+(target-last)*(1.-(-dt*16.).exp())
}
pub(super) fn vignette(
    run:Res<Run>,phase:Res<State<Phase>>,time:Res<Time>,
    mut last:Local<f32>, mut edges:Query<(&Edge,&mut Node,&mut BackgroundGradient)>,
){
    let a=if *phase.get()==Phase::Playing {
        let low=critical(run.hp,run.stats().max_hp,run.shield,run.shield_t);
        pulse(low,run.elapsed,time.delta_secs(),*last)
    }else{0.};
    let a=if a<0.004{0.}else{a};
    if *last==a {return;}
    *last=a;
    for (edge,mut node,mut g) in &mut edges {
        let display=if a==0.{Display::None}else{Display::Flex};
        if node.display!=display {node.display=display;}
        if a!=0. {*g=gradient(edge.0,a);}
    }
}

fn should_auto_pause(
    playing: bool,
    visible: bool,
    mobile: bool,
    pref: bool,
    unfocused: bool,
    suspended: bool,
) -> bool {
    playing && visible && (unfocused || suspended) && (mobile || pref)
}

/// Mobile apps always pause when backgrounded or interrupted; desktop honors `auto_pause_unfocus`.
pub(super) fn auto_pause(
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    prefs: Res<SurvivorsSettings>,
    touch: Option<Res<TouchUi>>,
    shield: Option<Res<privacy::Shield>>,
    mut focus: MessageReader<WindowFocused>,
    mut lifecycle: MessageReader<AppLifecycle>,
) {
    let unfocused = focus.read().any(|e| !e.focused);
    let suspended = lifecycle
        .read()
        .any(|e| matches!(e, AppLifecycle::WillSuspend | AppLifecycle::Suspended));
    let mobile = cfg!(any(target_os = "ios", target_os = "android"))
        || touch.is_some_and(|t| t.mobile_layout());
    if should_auto_pause(
        *phase.get() == Phase::Playing,
        privacy::visible(shield),
        mobile,
        prefs.auto_pause_unfocus,
        unfocused,
        suspended,
    ) {
        next.set(Phase::Paused);
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn shielding_and_recovery_remove_red_edges_below_the_exact_threshold(){
        assert!(!critical(30.,100.,0.,0.));
        assert!(critical(29.99,100.,0.,0.));
        assert!(!critical(10.,100.,20.,1.));
        assert!(critical(10.,100.,200.,0.));
        assert!(!critical(0.,100.,0.,0.));
        let first=pulse(true,0.3,0.07,0.);
        let next=pulse(false,0.4,0.07,first);
        assert!(first>next && next>0. && pulse(false,0.9,0.5,next)<0.004);
        assert!(pulse(true,0.29,1.,0.)>pulse(true,0.87,1.,0.));
    }
    #[test]
    fn warnings_preempt_ordinary_notices_and_fade_on_active_time(){
        let mut r=Run::default();
        r.announce(Notice::Slaughter,1.);
        for n in [Notice::Approaching("Hakkar"),Notice::Frenzy,Notice::Rare(0),Notice::FinalCache]{
            r.sounds.raid=false;
            r.alert(n);
            assert!(r.sounds.raid);
            assert_eq!(r.banners.front(),Some(&(n,2.5)));
            for l in [Locale::Zh,Locale::En] {
                let label=l.notice(n,false);
                assert!(!label.is_empty());
                assert!(text_size(&label,true)>12.);
            }
        }
        assert!(!Notice::Slaughter.raid());
        assert_eq!((alpha(2.5),alpha(0.36),alpha(0.)),(1.,0.5,0.));
        let mut app=App::new();
        app.insert_resource(r)
            .init_resource::<SurvivorsSettings>()
            .init_resource::<AccountSave>()
            .init_resource::<Time>()
            .insert_resource(State::new(Phase::Paused))
            .insert_resource(Locale::Zh)
            .add_systems(Update,(show,vignette));
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(500));
        app.update();
        assert_eq!(app.world().resource::<Run>().banners.len(),5);
        app.insert_resource(State::new(Phase::Playing));
        for _ in 0..5 {app.update();}
        assert_eq!(app.world().resource::<Run>().banners.len(),4);
    }
    #[test]
    fn backgrounding_and_unfocus_pause_playing_runs_without_touching_other_phases() {
        assert!(should_auto_pause(true, true, true, false, false, true));
        assert!(should_auto_pause(true, true, true, false, true, false));
        assert!(should_auto_pause(true, true, false, true, true, false));
        assert!(!should_auto_pause(true, true, false, false, true, false));
        assert!(!should_auto_pause(true, false, true, true, true, true));
        assert!(!should_auto_pause(false, true, true, true, true, true));

        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .insert_state(Phase::Playing)
            .init_resource::<SurvivorsSettings>()
            .init_resource::<TouchUi>()
            .init_resource::<Messages<WindowFocused>>()
            .init_resource::<Messages<AppLifecycle>>()
            .add_systems(Update, auto_pause);
        // Desktop preference disabled: unfocus leaves Playing intact.
        app.world_mut()
            .resource_mut::<SurvivorsSettings>()
            .auto_pause_unfocus = false;
        app.world_mut().write_message(WindowFocused {
            window: Entity::PLACEHOLDER,
            focused: false,
        });
        app.update();
        assert_eq!(*app.world().resource::<State<Phase>>().get(), Phase::Playing);

        // Desktop preference enabled: unfocus transitions cleanly to Paused.
        app.world_mut()
            .resource_mut::<SurvivorsSettings>()
            .auto_pause_unfocus = true;
        app.world_mut().write_message(WindowFocused {
            window: Entity::PLACEHOLDER,
            focused: false,
        });
        app.update();
        app.update();
        assert_eq!(*app.world().resource::<State<Phase>>().get(), Phase::Paused);

        // Regaining focus never auto-unpauses a paused run.
        app.world_mut().write_message(WindowFocused {
            window: Entity::PLACEHOLDER,
            focused: true,
        });
        app.update();
        assert_eq!(*app.world().resource::<State<Phase>>().get(), Phase::Paused);

        // Mobile forces pause on AppLifecycle::Suspended even when desktop pref is off.
        app.world_mut()
            .resource_mut::<NextState<Phase>>()
            .set(Phase::Playing);
        app.update();
        app.world_mut()
            .resource_mut::<SurvivorsSettings>()
            .auto_pause_unfocus = false;
        app.world_mut().resource_mut::<TouchUi>().0 = true;
        app.world_mut().write_message(AppLifecycle::Suspended);
        app.update();
        app.update();
        assert_eq!(*app.world().resource::<State<Phase>>().get(), Phase::Paused);
    }
}
