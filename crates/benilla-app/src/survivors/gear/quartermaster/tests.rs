use super::*;
use crate::survivors::{difficulty::Difficulty, profile::save_code, zones};

fn order(a: &AccountSave, group: Group) -> Order {
    Order {
        class: a.active_class,
        product: stock(a, group, 0)[0],
    }
}
fn no_write(_: &AccountSave) -> io::Result<()> {
    panic!("unexpected save")
}

#[test]
fn tome_price_is_cubic_and_failed_or_replayed_orders_never_debit() {
    let mut a = AccountSave {
        gold: 500_000,
        ..default()
    };
    assert_eq!([0, 1, 2, 3].map(Tome::price), [5000, 40000, 135000, 320000]);
    assert!(Tome::price(u16::MAX) > Tome::price(u16::MAX - 1));
    let items = stock(&a, Group::Tomes, 0);
    assert_eq!(items.len(), 5);
    for product in items {
        let o = Order { class: 0, product };
        let before = a.clone();
        assert_eq!(
            o.buy(&mut a, |_| Err(io::Error::other("full"))),
            Err(Failure::Save)
        );
        assert_eq!(before, a);
        o.buy(&mut a, |_| Ok(())).unwrap();
        assert_eq!(o.buy(&mut a, no_write), Err(Failure::Unavailable));
        assert_eq!(a.gold, before.gold - 5000);
    }
    let code = save_code::encode_account(&a).unwrap();
    let mut a = save_code::decode_account(&code).unwrap();
    a.active_class = 6;
    assert_eq!(a.tomes, [1; 5]);
    let o = order(&a, Group::Tomes);
    assert_eq!(o.product.price(), 40_000);
    a.gold = 39_999;
    assert_eq!(o.buy(&mut a, no_write), Err(Failure::Short(1)));
    assert_eq!(a.tomes, [1; 5]);
    assert_eq!(a.gold, 39_999);
    a.tomes = [u16::MAX; 5];
    assert!(stock(&a, Group::Tomes, 0).is_empty());
}

#[test]
fn stock_matches_class_sources_and_ownership_including_mount_restrictions() {
    let mut a = AccountSave::default();
    assert!(ARMOR_GOLD.windows(2).all(|p| p[0] < p[1]));
    assert!(ARMOR_GOLD[TIERS - 1] < WEAPON_GOLD);
    for (class, c) in data::CLASSES.iter().enumerate() {
        a.active_class = class;
        for (tier, price) in ARMOR_GOLD.into_iter().enumerate() {
            let group = stock(&a, Group::Armor, tier);
            assert_eq!(group.len(), 9);
            for (slot, item) in group.into_iter().enumerate() {
                assert_eq!(item, Product::Gear(Piece { class, tier, slot }));
                assert_eq!(item.price(), price);
                assert!(!item.source(Locale::Zh).is_empty());
            }
        }
        let weapons = stock(&a, Group::Weapons, 0);
        assert_eq!(weapons.len(), 3);
        assert!(weapons.iter().all(
            |p| matches!(p,Product::Gear(g) if g.class==class && g.signature())
                && p.source(Locale::En).ends_with("10:00")
        ));
        let mounts = stock(&a, Group::Mounts, 0);
        assert_eq!(mounts.len(), 6 + usize::from(matches!(c.id, 2 | 9)));
        assert_eq!(mounts.contains(&Product::Mount(6)), c.id == 2);
        assert_eq!(mounts.contains(&Product::Mount(7)), c.id == 9);
        assert_eq!(stock(&a, Group::Looks, 0).len(), 6);
        for item in stock(&a, Group::Armor, 0) {
            let Product::Gear(piece) = item else {
                unreachable!()
            };
            piece.collect(&mut a, 2);
        }
        assert!(stock(&a, Group::Armor, 0).is_empty());
        assert_eq!(Shop::open(&a).tier, 1);
        assert!(!Product::Gear(Piece {
            class,
            tier: 0,
            slot: 9
        })
        .available(&a));
    }
}

#[test]
fn confirm_revalidates_class_ownership_and_gold_and_rolls_back_save_errors() {
    let mut a = AccountSave {
        gold: WEAPON_GOLD,
        ..default()
    };
    let mut shop = Shop::open(&a);
    let buy = order(&a, Group::Weapons);
    let other = order(&a, Group::Armor);
    let before = a.clone();
    shop.handle(&mut a, Action::Confirm(buy), no_write);
    shop.handle(&mut a, Action::Select(buy), no_write);
    shop.handle(&mut a, Action::Confirm(other), no_write);
    assert_eq!(shop.pending, Some(buy));
    assert!(shop.handle(&mut a, Action::Back, no_write));
    assert!(shop.pending.is_none());
    assert_eq!(a, before);

    shop.handle(&mut a, Action::Select(buy), no_write);
    a.active_class = 1;
    shop.handle(&mut a, Action::Confirm(buy), no_write);
    assert_eq!(shop.result, Some(Err(Failure::Unavailable)));
    a.active_class = 0;
    shop.handle(&mut a, Action::Select(buy), no_write);
    a.gold -= 1;
    shop.handle(&mut a, Action::Confirm(buy), no_write);
    assert_eq!(shop.result, Some(Err(Failure::Short(1))));
    shop.handle(&mut a, Action::Select(buy), no_write);
    assert_eq!(shop.pending, None);
    a.gold += 1;
    shop.handle(&mut a, Action::Select(buy), no_write);
    shop.handle(&mut a, Action::Confirm(buy), |_| {
        Err(io::Error::other("disk full"))
    });
    assert_eq!(shop.result, Some(Err(Failure::Save)));
    assert_eq!(a, before);

    shop.handle(&mut a, Action::Select(buy), no_write);
    let Product::Gear(piece) = buy.product else {
        unreachable!()
    };
    piece.collect(&mut a, 5);
    shop.handle(&mut a, Action::Confirm(buy), no_write);
    assert_eq!(shop.result, Some(Err(Failure::Unavailable)));
    assert_eq!(piece.rank(&a), 5);
    assert_eq!(a.gold, WEAPON_GOLD);
}

#[test]
fn one_shared_debit_per_item_persists_white_even_after_a_previous_heroic_v() {
    let dir =
        std::env::temp_dir().join(format!("survivors-quartermaster-{}", rand::random::<u64>()));
    std::fs::create_dir(&dir).unwrap();
    let mut a = AccountSave {
        gold: 10000,
        marks: 123,
        ..default()
    };
    let main = a.hero().clone();
    let heroic = Difficulty::from_key("heroic_5");
    for z in 0..ZONES.len() {
        zones::clear(&mut a, z, heroic);
    }
    a.active_class = 3;
    let mut shop = Shop::open(&a);
    let mut equipment = Vec::new();
    a.store(&dir).unwrap();
    for group in [Group::Armor, Group::Weapons, Group::Mounts, Group::Looks] {
        let target = order(&a, group);
        let before = a.gold;
        shop.handle(&mut a, Action::Select(target), no_write);
        assert_eq!(shop.pending, Some(target));
        assert_eq!(a.gold, before);
        shop.handle(&mut a, Action::Confirm(target), |a| a.store(&dir));
        assert_eq!(shop.result, Some(Ok(target.product)));
        assert_eq!(a.gold, before - target.product.price());
        assert_eq!(a.marks, 123);
        assert!(!stock(&a, group, 0).contains(&target.product));
        let saved = AccountSave::read(&dir).unwrap();
        assert_eq!(saved, a);
        shop.handle(&mut a, Action::Confirm(target), no_write);
        assert_eq!(target.buy(&mut a, no_write), Err(Failure::Unavailable));
        assert_eq!(a, saved);
        if let Product::Gear(p) = target.product {
            equipment.push(p);
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    let code = save_code::encode_account(&a).unwrap();
    let mut restored = save_code::decode_account(&code).unwrap();
    assert_eq!(restored, a);
    assert_eq!(restored.heroes[0], main);
    assert_eq!(restored.hero().collected_gear.len(), 2);
    for p in &equipment {
        assert_eq!(p.rank(&restored), 0);
        assert_eq!(restored.hero().gear_quality.get(&p.key()), Some(&0));
    }
    for p in &equipment {
        zones::clear(
            &mut restored,
            p.source().0,
            Difficulty::from_key("heroic_1"),
        );
        assert_eq!(p.rank(&restored), 1);
    }
    restored.active_class = 0;
    for p in &equipment {
        zones::clear(&mut restored, p.source().0, heroic);
        assert_eq!(p.rank(&restored), if p.signature() { 5 } else { 3 });
    }
    assert_eq!(restored.gold, a.gold);
}

#[test]
fn pages_fit_the_safe_area_and_keep_52_point_rows_after_resizes() {
    let mut shop = Shop {
        page: 99,
        ..default()
    };
    for (w, h, scale, phone) in [
        (568., 320., 0.43, true),
        (667., 375., 0.5, true),
        (874., 402., 0.54, true),
        (932., 430., 0.56, true),
        (1024., 768., 1.3, true),
        (1280., 720., 0.75, false),
        (1920., 1080., 1.4, false),
    ] {
        let size = Vec2::new(w, h);
        let safe = if phone {
            touch::safe_area(size)
        } else {
            Rect::from_corners(Vec2::ZERO, size)
        };
        for group in [Group::Armor, Group::Weapons, Group::Mounts, Group::Looks] {
            shop.group = group;
            for n in 0..=9 {
                let layout = Layout::new(size, scale, phone, &shop, n);
                let min = layout.origin * scale;
                let max = min + Vec2::new(layout.width, layout.height) * layout.unit * scale;
                assert!(
                    min.cmpge(safe.min - 0.01).all() && max.cmple(safe.max + 0.01).all(),
                    "{size} {layout:?} {safe:?}"
                );
                assert!(52. * layout.unit * scale >= 51.99);
                assert!(layout.capacity * layout.pages >= n);
                assert_eq!(layout.page + 1, layout.pages);
            }
        }
    }
}

#[test]
fn popup_uses_release_inside_and_escape_cancels_then_closes_without_writing() {
    let mut app = privacy::tests::app();
    let original = AccountSave {
        gold: WEAPON_GOLD,
        ..default()
    };
    let choose = order(&original, Group::Weapons);
    app.insert_resource(original.clone())
        .init_resource::<GlueClicks>()
        .init_resource::<Locale>()
        .init_resource::<UiScale>()
        .init_resource::<touch::TouchUi>()
        .init_resource::<Assets<Image>>()
        .insert_resource(HudFont {
            en: default(),
            zh: default(),
            has_zh: true,
        })
        .insert_resource(State::new(Phase::Menu))
        .add_systems(PreUpdate, crate::glue::glue_clicks)
        .add_plugins(plugin);
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.world_mut().spawn((Action::Open, Interaction::None));
    app.update();
    let press = |app: &mut App, action: Action, release: Interaction| {
        let w = app.world_mut();
        let e = w
            .query::<(Entity, &Action)>()
            .iter(w)
            .find_map(|(e, act)| (*act == action).then_some(e))
            .unwrap();
        *w.get_mut::<Interaction>(e).unwrap() = Interaction::Pressed;
        app.update();
        *app.world_mut().get_mut::<Interaction>(e).unwrap() = release;
        app.update();
    };
    press(&mut app, Action::Open, Interaction::Hovered);
    assert!(app.world().resource::<UiFocus>().armory_popup());
    press(&mut app, Action::Tab(Group::Weapons), Interaction::Hovered);
    press(&mut app, Action::Select(choose), Interaction::None);
    assert_eq!(app.world().resource::<Shop>().pending, None);
    press(&mut app, Action::Select(choose), Interaction::Hovered);
    assert_eq!(app.world().resource::<Shop>().pending, Some(choose));
    press(&mut app, Action::Confirm(choose), Interaction::None);
    for stays in [true, false] {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Escape);
        let w = app.world_mut();
        assert_eq!(w.resource::<Shop>().pending, None);
        assert_eq!(w.resource::<UiFocus>().shopping, stays);
        assert_eq!(w.resource::<UiFocus>().modal, stays);
        assert_eq!(w.query::<&Popup>().iter(w).count(), usize::from(stays));
        assert_eq!(w.resource::<AccountSave>(), &original);
    }
}
