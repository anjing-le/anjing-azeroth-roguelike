//! One source of truth for the drop browser, wave timetable and chest rolls.
use super::*;
pub(in crate::survivors) struct Zone {
    pub key: &'static str,
    pub name: Name,
    pub tier: usize,
    pub bosses: [Name; 5],
}
pub(in crate::survivors) const TIMES: [u32; 5] = [90, 210, 330, 450, 600];
#[rustfmt::skip]
pub(in crate::survivors) static ZONES:[Zone;13]=[
    Zone {key:"elwynn_forest",name:("Elwynn Forest","艾尔文森林"),tier:0,bosses:[
        ("Hogger","霍格"), ("Mother Fang","毒牙之母"), ("Rhahk'Zor","拉克佐"), ("Mr. Smite","斯迈特先生"), ("Edwin VanCleef","艾德温·范克里夫"),
    ]},
    Zone {key:"duskwood",name:("Duskwood","暮色森林"),tier:0,bosses:[
        ("Naraxis","纳拉克西斯"), ("Mor'Ladim","莫拉迪姆"), ("Stitches","缝合怪"), ("Lupos","卢普斯"), ("Morbent Fel","莫本特·费尔"),
    ]},
    Zone {key:"warsong_gulch",name:("Warsong Gulch","战歌峡谷"),tier:1,bosses:[
        ("Doomguard Commander","末日守卫指挥官"), ("Mannoroth's Herald","玛诺洛斯的使者"), ("Varimathras","瓦里玛萨斯"), ("Lord Hel'nurath","赫尔努拉斯"), ("Lord Kazzak","卡扎克领主"),
    ]},
    Zone {key:"ungoro_crater",name:("Un'Goro Crater","安戈洛环形山"),tier:1,bosses:[
        ("Ravasaur Matriarch","暴掠龙族母"), ("Uhk'loc","乌克洛克"), ("Lar'korwi","拉克维"), ("Tyrant Devilsaur","暴君魔暴龙"), ("King Mosh","暴龙之王摩什"),
    ]},
    Zone {key:"arathi_basin",name:("Arathi Basin","阿拉希盆地"),tier:2,bosses:[
        ("Kovork","科沃克"), ("Nimar the Slayer","屠夫尼玛尔"), ("Marez Cowl","玛雷兹·考尔"), ("Lord Falconcrest","鹰巢领主"), ("Lord Aliden Perenolde","阿莱登·匹瑞诺德领主"),
    ]},
    Zone {key:"feralas",name:("Feralas","菲拉斯"),tier:2,bosses:[
        ("Zevrim Thornhoof","瑟雷姆·刺蹄"), ("Alzzin the Wildshaper","奥兹恩"), ("Tendris Warpwood","特迪斯·扭木"), ("Immol'thar","伊莫塔尔"), ("King Gordok","戈多克大王"),
    ]},
    Zone {key:"gurubashi_arena",name:("Gurubashi Arena","古拉巴什竞技场"),tier:3,bosses:[
        ("High Priestess Jeklik","高阶祭司耶克里克"), ("High Priest Venoxis","高阶祭司温诺希斯"), ("Bloodlord Mandokir","血领主曼多基尔"), ("Jin'do the Hexxer","妖术师金度"), ("Hakkar the Soulflayer","夺灵者哈卡"),
    ]},
    Zone {key:"scarlet_monastery",name:("Scarlet Monastery","血色修道院"),tier:3,bosses:[
        ("Houndmaster Loksey","驯犬者洛克希"), ("Arcanist Doan","奥法师杜安"), ("Herod","赫洛德"), ("Scarlet Commander Mograine","血色指挥官莫格莱尼"), ("High Inquisitor Whitemane","大检察官怀特迈恩"),
    ]},
    Zone {key:"alterac_valley",name:("Alterac Valley","奥特兰克山谷"),tier:4,bosses:[
        ("Korrak the Bloodrager","血怒者科尔拉克"), ("Ivus the Forest Lord","森林之王伊弗斯"), ("Lokholar the Ice Lord","冰雪之王洛克霍拉"), ("Glacius the Frozen Titan","冰冻泰坦格拉希尔斯"), ("Azuregos","艾索雷苟斯"),
    ]},
    Zone {key:"blackrock_mountain",name:("Blackrock Mountain","黑石山"),tier:4,bosses:[
        ("General Angerforge","安格弗将军"), ("Warchief Rend Blackhand","大酋长雷德·黑手"), ("Emperor Dagran Thaurissan","达格兰·索瑞森大帝"), ("Majordomo Executus","管理者埃克索图斯"), ("Nefarian","奈法利安"),
    ]},
    Zone {key:"scholomance",name:("Scholomance","通灵学院"),tier:5,bosses:[
        ("Kirtonos the Herald","传令官基尔图诺斯"), ("Ras Frostwhisper","莱斯·霜语"), ("Doctor Theolen Krastinov","卡斯迪诺夫教授"), ("Lord Alexei Barov","阿雷克斯·巴罗夫领主"), ("Darkmaster Gandling","黑暗院长加丁"),
    ]},
    Zone {key:"ahnqiraj",name:("Gates of Ahn'Qiraj","安其拉之门"),tier:6,bosses:[
        ("Kurinnaxx","库林纳克斯"), ("General Rajaxx","拉贾克斯将军"), ("Princess Huhuran","哈霍兰公主"), ("Ossirian the Unscarred","无疤者奥斯里安"), ("C'Thun","克苏恩"),
    ]},
    Zone {key:"naxxramas",name:("Naxxramas","纳克萨玛斯"),tier:6,bosses:[
        ("Anub'Rekhan","阿努布雷坎"), ("Noth the Plaguebringer","瘟疫使者诺斯"), ("Patchwerk","帕奇维克"), ("Sapphiron","萨菲隆"), ("Kel'Thuzad","克尔苏加德"),
    ]},
];

pub(in crate::survivors) fn multiplier(key: &str) -> f32 {
    match key {
        "heroic_1" => 1.3,
        "heroic_2" => 1.4,
        "heroic_3" => 1.5,
        "heroic_4" => 1.6,
        "heroic_5" | "turbo" => 1.7,
        _ => 1.,
    }
}
pub(in crate::survivors) fn zone(name: &str) -> Option<usize> {
    ZONES.iter().position(|z| z.name.0 == name)
}

pub(in crate::survivors) fn translation(name: &str) -> Option<&'static str> {
    ZONES
        .iter()
        .flat_map(|z| z.bosses)
        .find(|pair| pair.0 == name)
        .map(|pair| pair.1)
}

// Keep the historical PRD keys. The first four columns are exclusively armor,
// the last column is the region's shoulder or set weapon. Stratholme supplies
// both halves of the dungeon upgrade set with independent rolls.
pub(super) fn slots(zone: usize, boss: usize) -> impl Iterator<Item = usize> {
    let a = [4, 8, 6, 7, 1][boss];
    let b = [5, 2, 3, 0, 9][boss];
    let first = matches!(zone, 0 | 2 | 4 | 6 | 8 | 10 | 11);
    [first.then_some(a), (!first || zone == 10).then_some(b)]
        .into_iter()
        .flatten()
}

pub(super) fn sources(tier: usize, slot: usize) -> impl Iterator<Item = (usize, usize)> {
    ZONES
        .iter()
        .enumerate()
        .filter(move |(_, z)| z.tier == tier)
        .flat_map(move |(zone, _)| {
            (0..5)
                .filter(move |&boss| slots(zone, boss).any(|s| s == slot))
                .map(move |boss| (zone, boss))
        })
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Entry {
    pub piece: Piece,
    pub zone: usize,
    pub boss: usize,
}

impl Entry {
    fn key(self) -> String {
        format!(
            "{}:{}:{}",
            ZONES[self.zone].key,
            self.boss,
            self.piece.key()
        )
    }

    pub(super) fn target(self, a: &AccountSave, mult: f32) -> f64 {
        let rate = if self.piece.weapon().is_some() {
            0.20
        } else {
            [0.60, 0.55, 0.50, 0.40, 0.30, 0.25, 0.20][self.piece.tier]
        };
        let sharp = f64::from(a.perks.get("sharp_eye").copied().unwrap_or_default().min(5));
        (rate * f64::from(mult) + 0.02 * sharp).clamp(0., 1.)
    }

    pub(super) fn next(self, a: &AccountSave, mult: f32) -> f64 {
        let misses = a.gear_misses.get(&self.key()).copied().unwrap_or(0);
        chance(coefficient(self.target(a, mult)), misses)
    }

    /// The counter belongs to one boss, class and item. No progress is lost to a
    /// different boss, an unopened chest, a class change or an intervening defeat.
    pub(super) fn success(self, a: &mut AccountSave, mult: f32, draw: f64) -> bool {
        let key = self.key();
        if draw < self.next(a, mult) {
            a.gear_misses.remove(&key);
            true
        } else {
            let misses = a.gear_misses.entry(key).or_default();
            *misses = misses.saturating_add(1);
            false
        }
    }
}
pub(super) fn chance(c: f64, misses: u32) -> f64 {
    (c * (f64::from(misses) + 1.)).min(1.)
}

/// E[tries] = sum of survival probabilities, including the guaranteed first attempt.
/// Invert the stationary rate, not the probability on any single attempt.
pub(super) fn stationary_rate(c: f64) -> f64 {
    if c <= 0. {
        return 0.;
    }
    let (mut expected, mut alive, mut n) = (0., 1., 1.);
    while alive > 1e-15 {
        expected += alive;
        alive *= (1.0_f64 - c * n).max(0.);
        n += 1.;
    }
    1. / expected
}
pub(super) fn coefficient(rate: f64) -> f64 {
    if rate <= 0. || rate >= 1. {
        return rate.clamp(0., 1.);
    }
    let (mut lo, mut hi) = (0., rate);
    for _ in 0..48 {
        let mid = (lo + hi) / 2.;
        if stationary_rate(mid) < rate {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (hi + lo) / 2.
}

impl Piece {
    pub(in crate::survivors) fn duplicate_gold(self) -> u64 {
        if self.signature() {
            300
        } else {
            5 * (self.tier as u64).max(1)
        }
    }
}

pub(in crate::survivors) fn roll_items(
    run: &Run,
    a: &mut AccountSave,
    rng: &mut Rng,
    zone: usize,
    boss: usize,
) -> Vec<Piece> {
    // Only the active encounter can advance its own PRD counters.
    if zone != run.journey.zone
        || zone >= ZONES.len()
        || boss >= TIMES.len()
        || run.journey.hall.is_some()
    {
        return Vec::new();
    }
    let Some(class) = data::CLASSES.iter().position(|c| c.id == run.class.id) else {
        return Vec::new();
    };
    let mult = run.bonuses.nums.get("gear_drop").copied().unwrap_or(1.);
    drops(class, zone, boss)
        .filter(|&piece| {
            let entry = Entry { piece, zone, boss };
            let draw = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
            entry.success(a, mult, draw)
        })
        .collect()
}

pub(super) fn open(
    run: &mut Run,
    a: &mut AccountSave,
    rng: &mut Rng,
    event: &chest::BossChestOpened,
    found: &mut Vec<Piece>,
) {
    let Some(map) = data::MAPS.get(event.map) else {
        return;
    };
    let Some(zi) = zone(map.name) else { return };
    let Some(boss) = ZONES[zi].bosses[..4].iter().position(|p| p.0 == event.boss) else {
        return;
    };
    for piece in roll_items(run, a, rng, zi, boss) {
        if let Acquisition::Duplicate(n) = piece.collect(a, run.difficulty.rank()) {
            run.coins(n);
        } else {
            found.push(piece);
            run.announce(Notice::Gear(piece, run.race), 2.8);
        }
    }
}

pub(in crate::survivors) fn drops(
    class: usize,
    zone: usize,
    boss: usize,
) -> impl Iterator<Item = Piece> {
    slots(zone, boss)
        .map(move |slot| Piece {
            class,
            tier: ZONES[zone].tier,
            slot,
        })
        .chain(
            weapons::pieces(class)
                .filter(move |p| boss == 4 && p.weapon().is_some_and(|w| w.origin == zone)),
        )
}
