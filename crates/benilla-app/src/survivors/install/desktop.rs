//! Pre-install UI. Its brass rules, inset frames and button are Bevy primitives.
//! No MPQ, web page, network service or game font is needed to draw this screen.
use super::super::{remember, verify, Issue, Locale};
use crate::survivors::{hud, i18n, panel::*};
use bevy::{
    ecs::system::NonSendMarker,
    prelude::*,
    tasks::IoTaskPool,
    ui::FocusPolicy,
    window::{FileDragAndDrop, PrimaryWindow, WindowResolution},
    winit::{UpdateMode, WinitSettings, WINIT_WINDOWS},
};
use std::{path::PathBuf, time::Duration};

const W: f32 = 818.;
const H: f32 = 524.;
const RUBY: Color = Color::srgb(0.35, 0.043, 0.018);
const HOVER: Color = Color::srgb(0.53, 0.082, 0.029);

#[derive(Component)]
struct Choose;
#[derive(Component)]
struct Status;
#[derive(Resource, Default)]
struct Check {
    work: Option<crossbeam_channel::Receiver<Result<PathBuf, Issue>>>,
    done: Option<f64>,
}

pub(in crate::survivors::install) fn open() -> AppExit {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Azeroth Survivors".into(),
                resolution: WindowResolution::new(W as u32, H as u32),
                position: WindowPosition::Centered(MonitorSelection::Primary),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::reactive(Duration::from_millis(50)),
            unfocused_mode: UpdateMode::reactive_low_power(Duration::from_millis(200)),
        })
        .insert_resource(ClearColor(Color::srgb(0.023, 0.012, 0.008)))
        .init_resource::<Check>()
        .add_systems(Startup, draw)
        .add_systems(Update, (fit, choose))
        .run()
}
fn fit(q: Query<&Window, With<PrimaryWindow>>, mut ui: ResMut<UiScale>) {
    if let Ok(w) = q.single() {
        let scale = (w.width() / W).min(w.height() / H);
        if scale > 0. && (ui.0 - scale).abs() > 0.0001 {
            ui.0 = scale;
        }
    }
}

fn draw(mut cmd: Commands, mut fonts: ResMut<Assets<Font>>) {
    let (l, f) = match (Locale::load(), i18n::cjk_font()) {
        (Locale::Zh, Some(zh)) => (Locale::Zh, fonts.add(zh)),
        _ => (Locale::En, Handle::default()),
    };
    let t = Theme { lang: l, font: &f };
    cmd.insert_resource(l);
    cmd.spawn(Camera2d);
    cmd.spawn((
        Node{width:percent(100.),height:percent(100.),align_items:AlignItems::Center,justify_content:JustifyContent::Center,..default()},
        BackgroundGradient::from(LinearGradient::to_bottom(vec![
            ColorStop::percent(Color::srgb(0.19,0.075,0.029),0.),
            ColorStop::percent(Color::srgb(0.039,0.025,0.019),60.),
            ColorStop::percent(Color::srgb(0.081,0.038,0.012),100.),
        ])),
    )).with_children(|root|{
        root.spawn(Node{width:px(W),height:px(H),..default()}).with_children(|p|{
            p.spawn(frame(at(20.,20.,778.,484.),EDGE,Color::srgba(0.025,0.017,0.01,0.62)));
            p.spawn(frame(at(26.,26.,766.,472.),Color::srgb(0.39,0.25,0.11),Color::NONE));
            for x in [18.,786.]{
                for y in [18.,492.]{
                    p.spawn((frame(at(x,y,14.,14.),GOLD,RUBY),UiTransform::from_rotation(Rot2::degrees(45.))));
                }
            }
            t.center(p,at(56.,53.,706.,35.),"A Z E R O T H    ·    S U R V I V O R S",19.,GOLD);
            for x in [175.,427.] {line(p,at(x,105.,216.,1.),EDGE);}
            p.spawn((at(404.,101.,10.,10.),BackgroundColor(GOLD),UiTransform::from_rotation(Rot2::degrees(45.))));
            t.center(p,at(54.,124.,710.,50.),t.t("Locate your game files","选择本机游戏目录"),32.,PALE);
            t.center(p,at(53.,187.,712.,27.),t.t(
                "This open-source engine comes without Blizzard game assets.",
                "本程序为开源引擎，安装包不含任何暴雪游戏素材。"),18.,PALE);
            t.center(p,at(53.,222.,712.,26.),t.t(
                "Choose your WoW 1.12.1 (build 5875) client or its Data folder.",
                "请选择 WoW 1.12.1（版本 5875）客户端根目录或其中的 Data 文件夹。"),16.,MUTE);
            p.spawn((
                Button,Choose,
                frame(Node{justify_content:JustifyContent::Center,align_items:AlignItems::Center,..at(157.,279.,504.,62.)},GOLD,RUBY),
                BoxShadow::new(Color::srgba(0.78,0.36,0.074,0.28),px(0.),px(3.),px(0.),px(18.))
            )).with_children(|b|{
                b.spawn((frame(at(4.,4.,494.,52.),Color::srgba(0.90,0.51,0.19,0.75),Color::NONE),FocusPolicy::Pass));
                b.spawn((hud::centered_bundle(&f,t.t(
                    "Choose client or Data folder","选择本机 WoW 1.12.1 客户端 / Data 目录"),20.,GOLD),FocusPolicy::Pass));
            });
            p.spawn(Node{align_items:AlignItems::Center,justify_content:JustifyContent::Center,..at(54.,353.,710.,57.)}).with_children(|b|{
                b.spawn((Status,hud::centered_bundle(&f,t.t(
                    "You can also drop a folder here. Only its path is saved.",
                    "也可以将文件夹拖入窗口。只记录路径，不复制或上传素材。"),16.,MUTE)));
            });
            line(p,at(84.,426.,650.,1.),EDGE);
            t.center(p,at(56.,442.,706.,28.),t.t(
                "Enter   Browse         ·         Esc   Exit         ·         Opens after verification",
                "回车   选择目录       ·       Esc   退出       ·       校验通过后自动进入游戏"),14.,MUTE);
        });
    });
}

fn pick(win: Entity, l: Locale) -> Option<PathBuf> {
    let title = l.text(
        "Choose WoW 1.12.1 or Data",
        "选择本机 WoW 1.12.1 客户端或 Data 目录",
    );
    let dialog = rfd::FileDialog::new()
        .set_title(title)
        .set_can_create_directories(false);
    // Release the winit borrow before opening the OS modal event loop.
    let dialog = WINIT_WINDOWS.with_borrow(|windows| match windows.get_window(win) {
        Some(window) => dialog.set_parent(&**window),
        None => dialog,
    });
    dialog.pick_folder()
}

#[allow(clippy::too_many_arguments)]
fn choose(
    _main: NonSendMarker,
    keys: Res<ButtonInput<KeyCode>>,
    l: Res<Locale>,
    time: Res<Time<Real>>,
    mut check: ResMut<Check>,
    window: Query<Entity, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
    mut drops: MessageReader<FileDragAndDrop>,
    mut button: Query<(&Interaction, &mut BackgroundColor), With<Choose>>,
    mut hint: Query<(&mut Text, &mut TextColor), With<Status>>,
    mut pressed: Local<bool>,
) {
    if let Some(deadline) = check.done {
        if time.elapsed_secs_f64() >= deadline {
            exit.write(AppExit::Success);
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
        return;
    }
    let (Ok(win), Ok((interaction, mut bg)), Ok((mut msg, mut color))) =
        (window.single(), button.single_mut(), hint.single_mut())
    else {
        return;
    };
    let drop = drops.read().find_map(|e| {
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = e {
            Some(path_buf.clone())
        } else {
            None
        }
    });
    if let Some(rx) = &check.work {
        let outcome = match rx.try_recv() {
            Ok(result) => result.and_then(|data| remember(&data)),
            Err(crossbeam_channel::TryRecvError::Empty) => return,
            Err(_) => Err(Issue::Corrupt),
        };
        check.work = None;
        match outcome {
            Ok(()) => {
                color.0 = GREEN;
                msg.0 = l
                    .text(
                        "Files verified. Opening Azeroth Survivors…",
                        "校验通过，正在进入艾泽拉斯…",
                    )
                    .into();
                check.done = Some(time.elapsed_secs_f64() + 0.65);
            }
            Err(why) => {
                color.0 = RED;
                msg.0 = why.text(*l);
            }
        }
        return;
    }
    let clicked = *pressed && *interaction == Interaction::Hovered;
    *pressed = *interaction == Interaction::Pressed;
    bg.0 = match interaction {
        Interaction::None => RUBY,
        Interaction::Hovered => HOVER,
        Interaction::Pressed => SELECT,
    };
    let path = if let Some(path) = drop {
        path
    } else if clicked || keys.just_pressed(KeyCode::Enter) {
        let Some(path) = pick(win, *l) else {
            return;
        };
        path
    } else {
        return;
    };
    *pressed = false;
    color.0 = GOLD;
    bg.0 = SELECT;
    msg.0 = l
        .text(
            "Checking the local archives and data tables…",
            "正在校验本机 MPQ 和数据表…",
        )
        .into();
    let (tx, rx) = crossbeam_channel::bounded(1);
    check.work = Some(rx);
    IoTaskPool::get()
        .spawn(async move {
            let _ = tx.send(verify(&path));
        })
        .detach();
}
