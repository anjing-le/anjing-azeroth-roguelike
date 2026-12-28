//! Display IDs only. Classic ItemSet lists item IDs, not their displays. The raid and
//! dungeon textures come from the matching class families in ItemDisplayInfo. Cloaks,
//! weapons and slots missing in the original sets are curated Survivors additions.
use super::*;
use crate::survivors::{
    profile::HeroProfile,
    units::{GearCatalog, GearVisual},
};

pub(super) const TIERS: usize = 7;
pub(super) const SLOTS: usize = 10;
pub(super) const PVP: usize = 4;

#[rustfmt::skip]
static LOOKS: [[[u32; SLOTS]; TIERS]; 9] = [
    // Warrior
    [
        [1128, 26164, 23023, 3413, 4448, 25831, 3418, 3414, 25828, 7483],
        [31284, 29964, 26228, 29958, 29961, 29962, 29959, 29963, 29960, 25053],
        [31259, 31024, 15222, 31021, 31020, 31022, 31019, 31023, 31025, 32581],
        [33981, 33988, 28251, 33983, 33982, 33984, 33990, 33986, 33989, 31866],
        [30316, 31085, 26665, 30315, 30320, 30321, 30322, 31084, 31082, 31966],
        [34614, 34616, 26228, 34617, 34612, 34613, 34610, 34615, 34611, 33839],
        [35060, 35176, 35408, 35049, 35044, 35050, 35058, 35051, 35052, 30606],
    ],
    // Paladin
    [
        [4415, 4890, 15079, 4151, 10402, 6859, 3254, 16092, 16112, 7477],
        [31089, 29971, 23111, 29969, 29968, 29970, 29966, 29972, 29967, 32533],
        [31506, 31510, 15079, 31505, 31509, 31507, 31353, 31352, 31354, 32597],
        [33682, 33680, 15222, 33635, 33634, 33636, 33633, 33637, 33638, 31881],
        [30316, 31085, 26665, 30315, 30320, 30321, 30322, 31084, 31082, 31955],
        [34524, 34526, 23056, 34519, 34522, 34523, 34520, 34525, 34521, 33739],
        [35612, 35617, 35444, 35618, 35619, 35615, 35614, 35616, 35613, 35097],
    ],
    // Hunter
    [
        [1200, 4109, 23023, 1199, 3622, 1407, 12298, 685, 2229, 6235],
        [31410, 31409, 23056, 31402, 31405, 31406, 31404, 31403, 31407, 30926],
        [32017, 32030, 26228, 32022, 32021, 32024, 32019, 32023, 32020, 32571],
        [34085, 34091, 23056, 33667, 33666, 33668, 33665, 33672, 33669, 32080],
        [30895, 30314, 26665, 30311, 30324, 30326, 30325, 30313, 30323, 31759],
        [34649, 34651, 25232, 34645, 34647, 34650, 34646, 34652, 34648, 34223],
        [35601, 35611, 35446, 35415, 35416, 35411, 35410, 35413, 35409, 31338],
    ],
    // Rogue
    [
        [34966, 28037, 28251, 34717, 3598, 34969, 34970, 25101, 22973, 7492],
        [23407, 28179, 25232, 28160, 28274, 28163, 34699, 28161, 28162, 27089],
        [31501, 31343, 28251, 31105, 31106, 31107, 31339, 31340, 31109, 32580],
        [33743, 33653, 15222, 33650, 31127, 33651, 31110, 31115, 31111, 31865],
        [31077, 31076, 27087, 31072, 30804, 31069, 30332, 31073, 31068, 31379],
        [34690, 34688, 28251, 34689, 34685, 34686, 34699, 34687, 34684, 33734],
        [35061, 35064, 35365, 35054, 35053, 35055, 36349, 35065, 36350, 30606],
    ],
    // Priest
    [
        [3639, 4892, 15079, 12678, 19915, 4309, 9552, 3268, 16853, 1926],
        [31104, 30428, 16533, 30422, 30426, 30427, 30425, 30423, 30429, 31250],
        [31206, 30623, 23111, 30612, 30617, 30615, 30621, 4619, 30622, 32586],
        [34054, 34048, 15079, 34047, 34052, 34051, 34053, 34049, 34055, 31959],
        [32980, 32983, 15079, 32984, 30806, 32990, 27163, 36016, 32992, 31763],
        [34630, 34632, 15079, 12700, 34629, 34631, 34628, 34635, 34634, 33809],
        [35155, 35149, 35312, 35142, 35144, 35145, 35143, 35153, 35148, 31347],
    ],
    // Shaman
    [
        [9418, 4884, 13983, 1511, 3622, 976, 8295, 2217, 2218, 7477],
        [31117, 30925, 23056, 31416, 31411, 31414, 31413, 31415, 31412, 32588],
        [31835, 31833, 16533, 31832, 31831, 31834, 31829, 31836, 31830, 32600],
        [34092, 34067, 26228, 34080, 34079, 34082, 34078, 34084, 34083, 31935],
        [31045, 31046, 29718, 31048, 30362, 31182, 30364, 30367, 31041, 31751],
        [34693, 34697, 23111, 34698, 34691, 34695, 34694, 34696, 34692, 33838],
        [35749, 35751, 35408, 35752, 35753, 35748, 35747, 35750, 35746, 29698],
    ],
    // Mage
    [
        [4626, 4892, 13983, 12647, 3897, 2193, 3392, 1882, 16808, 1927],
        [31087, 30211, 15222, 29591, 29595, 29593, 29596, 34619, 29594, 30516],
        [31512, 30586, 16533, 30581, 30584, 30585, 30583, 30582, 30587, 32587],
        [34057, 34058, 23056, 34038, 34045, 34041, 34046, 34039, 34043, 31963],
        [32978, 32982, 16533, 32981, 30806, 32988, 27163, 36016, 32987, 31764],
        [34602, 34597, 16533, 34596, 35008, 34600, 34599, 34598, 34782, 34134],
        [35331, 35326, 35430, 35523, 35520, 35521, 35519, 35522, 35524, 35631],
    ],
    // Warlock
    [
        [4084, 4488, 15222, 12645, 11501, 2202, 3585, 2201, 16576, 5542],
        [31261, 29798, 16533, 29792, 29795, 29800, 29793, 29797, 29799, 30971],
        [31987, 31974, 15222, 31973, 31970, 31971, 31969, 31972, 31975, 32610],
        [34369, 34022, 28251, 34014, 34012, 34013, 34011, 4304, 34015, 31960],
        [32979, 32985, 15222, 32986, 30338, 32995, 30340, 36016, 32993, 31763],
        [34624, 34623, 13983, 34625, 34621, 34627, 34620, 34622, 34626, 34135],
        [35182, 35187, 35444, 35185, 35180, 35183, 35179, 35184, 35186, 35632],
    ],
    // Druid
    [
        [1494, 4869, 23023, 1995, 3603, 14536, 3335, 10450, 10451, 22391],
        [31228, 30412, 23056, 29974, 29977, 29978, 29976, 29975, 29980, 30517],
        [31728, 32016, 23023, 31797, 31725, 31726, 31722, 31729, 31724, 32613],
        [33655, 30546, 23023, 30551, 30548, 33656, 30541, 30540, 30549, 31964],
        [27234, 27236, 27087, 31074, 30805, 31071, 27209, 27235, 31070, 31764],
        [34639, 34643, 23023, 34644, 34641, 34640, 34637, 34642, 34638, 33567],
        [35162, 35160, 35365, 35159, 35158, 35163, 35164, 35161, 35165, 35633],
    ],
];
#[rustfmt::skip]
static HORDE: [[u32; SLOTS]; 9] = [
    [30374, 30928, 34239, 30373, 30369, 30371, 30372, 30375, 30370, 31997],
    [30374, 30928, 34239, 30373, 30369, 30371, 30372, 30375, 30370, 31751],
    [32135, 32121, 29718, 32122, 30362, 32119, 30364, 32120, 32118, 31748],
    [32116, 32117, 27088, 32115, 30353, 32113, 30354, 32112, 32114, 31381],
    [32829, 33083, 32339, 33079, 30345, 33077, 30346, 30349, 33076, 32332],
    [32104, 32105, 29718, 32103, 30362, 32100, 30364, 32101, 32099, 31751],
    [32999, 33083, 32339, 33085, 30345, 32997, 30346, 30349, 32996, 32332],
    [33082, 33083, 32339, 33084, 30345, 33081, 30346, 30349, 33080, 32332],
    [32111, 32109, 27088, 32110, 30353, 32107, 30354, 32108, 32106, 32332],
];

#[rustfmt::skip]
const SETS: [[Name; 7];9] = [
    [("Recruit","新兵"),("Valor","勇气"),("Might","力量"),("Wrath","愤怒"),("Battlegear","战甲"),("Heroism","英勇"),("Dreadnaught","无畏")],
    [("Squire","侍从"),("Lightforge","光铸"),("Lawbringer","秩序之源"),("Judgement","审判"),("Aegis","庇护"),("Soulforge","魂铸"),("Redemption","救赎")],
    [("Tracker","追踪者"),("Beaststalker","野兽追猎者"),("Giantstalker","巨人追猎者"),("Dragonstalker","巨龙追猎者"),("Pursuit","猎装"),("Beastmaster","兽王"),("Cryptstalker","地穴追猎者")],
    [("Footpad","潜伏者"),("Shadowcraft","迅影"),("Nightslayer","夜幕杀手"),("Bloodfang","血牙"),("Vestments","制服"),("Darkmantle","暗幕"),("Bonescythe","骨镰")],
    [("Neophyte","新信徒"),("Devout","虔诚"),("Prophecy","预言"),("Transcendence","卓越"),("Raiment","法衣"),("Virtuous","坚贞"),("Faith","信仰")],
    [("Initiate","见习者"),("The Elements","元素"),("Earthfury","大地之怒"),("Ten Storms","无尽风暴"),("Earthshaker","震地者"),("Five Thunders","五雷"),("Earthshatter","碎地者")],
    [("Apprentice","学徒"),("Magister","博学者"),("Arcanist","奥术师"),("Netherwind","灵风"),("Regalia","法装"),("Sorcerer","巫术师"),("Frostfire","霜火")],
    [("Acolyte","侍僧"),("Dreadmist","鬼雾"),("Felheart","恶魔之心"),("Nemesis","复仇"),("Threads","魔装"),("Deathmist","死雾"),("Plagueheart","瘟疫之心")],
    [("Novice","新手"),("Wildheart","野性之心"),("Cenarion","塞纳里奥"),("Stormrage","怒风"),("Sanctuary","圣装"),("Feralheart","狂野之心"),("Dreamwalker","梦游者")],
];
#[rustfmt::skip]
pub(super) const SLOT_NAMES:[Name;10]=[("Head","头部"),("Shoulder","肩部"),("Back","背部"),("Chest","胸部"),("Wrist","手腕"),("Hands","手部"),("Waist","腰部"),("Legs","腿部"),("Feet","脚部"),("Weapon","武器")];
#[rustfmt::skip]
pub(super) const TIER_NAMES:[Name;7]=[("Journey","启程"),("Wilds","荒野"),("Molten","熔火 T1"),("Blackwing","黑翼 T2"),("Warlord","督军 PvP"),("Dusk","幽暗 T0.5"),("Naxx","纳克 T3")];

pub(in crate::survivors) fn color(tier: usize) -> Color {
    let [r, g, b] = [
        [255, 255, 255],
        [50, 255, 64],
        [67, 163, 255],
        [198, 115, 255],
        [255, 84, 80],
        [255, 203, 71],
        [255, 136, 27],
    ][tier];
    Color::srgb_u8(r, g, b)
}
pub(super) fn horde(race: u8) -> bool {
    matches!(race, 2 | 5 | 6 | 8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Piece {
    pub class: usize,
    pub tier: usize,
    pub slot: usize,
}
impl Piece {
    pub(super) fn key(self) -> String {
        format!(
            "set.{}.{}.{}",
            data::CLASSES[self.class].id,
            self.tier,
            self.slot
        )
    }
    pub(super) fn decode(class: usize, key: &str) -> Option<Self> {
        let mut fields = key.split('.');
        if fields.next()? != "set"
            || fields.next()?.parse::<u8>().ok()? != data::CLASSES.get(class)?.id
        {
            return None;
        }
        let tier = fields.next()?.parse().ok()?;
        let slot = fields.next()?.parse().ok()?;
        ((tier < TIERS && slot < SLOTS || tier < TIERS + 3 && slot == 9) && fields.next().is_none())
            .then_some(Self { class, tier, slot })
    }
    pub(super) fn set_name(self, lang: Locale, race: u8) -> &'static str {
        if let Some(w) = self.weapon() {
            return text(lang, w.name);
        }
        if self.tier == PVP {
            if horde(race) {
                lang.text("High Warlord", "高阶督军")
            } else {
                lang.text("Grand Marshal", "大元帅")
            }
        } else {
            text(lang, SETS[self.class][self.tier])
        }
    }
    pub(in crate::survivors) fn label(self, lang: Locale, race: u8) -> String {
        if let Some(w) = self.weapon() {
            return text(lang, w.name).into();
        }
        let set = self.set_name(lang, race);
        let slot = text(lang, SLOT_NAMES[self.slot]);
        if lang.zh() {
            format!("{set} · {slot}")
        } else {
            format!("{set} {slot}")
        }
    }
    pub(in crate::survivors) fn visual(self, race: u8) -> GearVisual {
        if let Some(w) = self.weapon() {
            return w.visual();
        }
        let c = self.class;
        let display = if self.tier == PVP && horde(race) {
            HORDE[c][self.slot]
        } else {
            LOOKS[c][self.tier][self.slot]
        };
        if self.slot == 9 {
            let (subclass, inventory_type, sheath, material) = match c {
                2 => (2, 15, 0, 2),
                4 | 6..=8 => (10, 17, 2, 2),
                1 if self.tier == 6 => (8, 17, 1, 1),
                5 if self.tier == 6 => (5, 17, 1, 1),
                1 | 5 => (4, 13, 3, 1),
                3 if matches!(self.tier, 3..=5) => (15, 13, 3, 1),
                _ => (7, 13, 3, 1),
            };
            GearVisual {
                display,
                inventory_type,
                class: 2,
                subclass,
                sheath,
                material,
            }
        } else {
            let robe = matches!(c, 4 | 6 | 7)
                || (c == 5 && self.tier == 2)
                || (c == 8 && matches!(self.tier, 2 | 3));
            let inv = [1, 3, 16, if robe { 20 } else { 5 }, 9, 10, 6, 7, 8][self.slot];
            GearVisual {
                display,
                inventory_type: inv,
                class: 4,
                subclass: if self.slot == 2 {
                    1
                } else {
                    [4, 4, 3, 2, 1, 3, 1, 1, 2][c]
                },
                ..default()
            }
        }
    }
    pub(in crate::survivors) fn owned(self, h: &HeroProfile) -> bool {
        h.collected_gear.contains(&self.key())
    }
    /// A look can be pinned even when no item is worn. A second press clears the pin.
    pub(super) fn equip(self, h: &mut HeroProfile, look: bool) {
        if !self.owned(h) {
            return;
        }
        let s = self.slot;
        if look {
            match s {
                0 => h.cosmetic_helm = None,
                2 => h.cosmetic_cloak = None,
                _ => {}
            }
        }
        let dst = if look {
            &mut h.transmog_gear[s]
        } else {
            &mut h.equipped_gear[s]
        };
        let key = self.key();
        *dst = (dst.as_ref() != Some(&key)).then_some(key);
    }
}

pub(super) fn catalog() -> GearCatalog {
    let mut cat = GearCatalog::default();
    for class in 0..data::CLASSES.len() {
        for p in weapons::pieces(class) {
            cat.0.insert(p.key(), p.visual(1));
        }
        for tier in 0..TIERS {
            for slot in 0..SLOTS {
                let p = Piece { class, tier, slot };
                cat.0.insert(p.key(), p.visual(1));
                if tier == PVP {
                    cat.0.insert(format!("{}.h", p.key()), p.visual(2));
                }
            }
        }
    }
    cat
}

pub(in crate::survivors) fn normalize(class: usize, h: &mut HeroProfile) {
    h.collected_gear.retain(|key| {
        !key.starts_with("set.") || Piece::decode(class, key).is_some_and(|p| p.key() == *key)
    });
    for slot in 0..SLOTS {
        for key in [&mut h.equipped_gear[slot], &mut h.transmog_gear[slot]] {
            if key.as_ref().is_some_and(|k| {
                k.starts_with("set.")
                    && (!h.collected_gear.contains(k)
                        || Piece::decode(class, k).is_none_or(|p| p.slot != slot))
            }) {
                *key = None;
            }
        }
    }
}

pub(super) fn counts(class: usize, h: &HeroProfile) -> [usize; TIERS] {
    let mut out = [0; TIERS];
    for (slot, k) in h.equipped_gear.iter().enumerate() {
        if let Some(p) = k
            .as_deref()
            .and_then(|s| Piece::decode(class, s))
            .filter(|p| p.slot == slot && p.owned(h))
        {
            if solver::ARMOR.contains(&slot) {
                out[p.tier] += 1;
            }
        }
    }
    out
}

#[rustfmt::skip]
pub(super) const BONUSES:[[Name;2];TIERS]=[
    [("Cooldown −10%","冷却时间 −10%"),("12–25% chance to cast again","12%–25% 几率再次施放")],
    [("Speed +15%, luck +8%","移速 +15%，幸运 +8%"),("+1–2 targets, spare shots focus a lone boss for 45%","+1 至 2 目标，单首领多余弹道 45% 集火")],
    [("Radius +20%","范围 +20%"),("+5–12% damage per second hit, 10 stacks","每秒叠加 5%–12% 易伤，最多 10 层")],
    [("Crit +10%","暴击 +10%"),("Critical damage +35–80%","暴击伤害 +35%–80%")],
    [("Health +25%","最大生命 +25%"),("15–30% mitigation, reflect and HP/armor to damage","15%–30% 减伤、反伤及血甲转基础伤")],
    [("Periodic speed and duration +20%","持续时间和跳速 +20%"),("Periodic damage +30–70% with leech","持续伤害 +30%–70% 并吸血")],
    [("Damage +15%","总伤 +15%"),("Elite and boss damage +25–60%","精英和首领独立增伤 +25%–60%")],
];

/// Stable save tiers use 0, 1, 2, 3 and 5, matching the first heroic clear
/// that yields that colour. Heroic IV has no separate item grade.
pub(in crate::survivors) const EPIC: u8 = 3;
pub(in crate::survivors) const LEGENDARY: u8 = 5;

pub(in crate::survivors) fn rarity(rank: u8) -> usize {
    match rank {
        0..=2 => usize::from(rank),
        LEGENDARY => 6,
        _ => 3,
    }
}
pub(in crate::survivors) fn rank_name(rank: u8) -> Name {
    match rank {
        0 => ("Common", "普通"),
        1 => ("Uncommon", "优秀"),
        2 => ("Rare", "精良"),
        LEGENDARY => ("Legendary", "传说"),
        _ => ("Epic", "史诗"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::survivors) enum Acquisition {
    New,
    Upgrade(u8),
    Duplicate(u64),
}

impl Piece {
    pub(super) fn source(self) -> (usize, usize) {
        if let Some(w) = self.weapon() {
            (w.origin, 4)
        } else {
            loot_table::sources(self.tier, self.slot)
                .next()
                .expect("piece in drop table")
        }
    }
    pub(in crate::survivors) fn grade(self, heroic: u8) -> u8 {
        if heroic >= LEGENDARY && self.signature() {
            LEGENDARY
        } else {
            heroic.min(EPIC)
        }
    }
    fn legacy_rank(self, a: &AccountSave) -> u8 {
        let zone = &loot_table::ZONES[self.source().0];
        self.grade(
            a.max_heroic_by_zone
                .get(zone.key)
                .copied()
                .unwrap_or_default(),
        )
    }
    pub(in crate::survivors) fn rank(self, a: &AccountSave) -> u8 {
        let hero = &a.heroes[self.class];
        let key = self.key();
        if !hero.collected_gear.contains(&key) {
            return 0;
        }
        // An explicit 0 is a purchase, even in a region already cleared on V.
        hero.gear_quality
            .get(&key)
            .map_or_else(|| self.legacy_rank(a), |v| self.grade(*v))
    }
    pub(in crate::survivors) fn tint(self, a: &AccountSave) -> Color {
        color(rarity(self.rank(a)))
    }
    pub(in crate::survivors) fn preview(self, a: &AccountSave, heroic: u8) -> Acquisition {
        if !self.owned(&a.heroes[self.class]) {
            return Acquisition::New;
        }
        let before = self.rank(a);
        if before < self.grade(heroic) {
            Acquisition::Upgrade(before)
        } else {
            Acquisition::Duplicate(self.duplicate_gold())
        }
    }
    /// A successful roll occupies one collection slot forever. Only real
    /// duplicates pay gold. Clearing a zone calls promote(), never collect().
    pub(in crate::survivors) fn collect(self, a: &mut AccountSave, heroic: u8) -> Acquisition {
        let result = self.preview(a, heroic);
        if let Acquisition::Duplicate(coins) = result {
            a.gold = a.gold.saturating_add(coins);
        } else {
            let h = &mut a.heroes[self.class];
            let key = self.key();
            h.collected_gear.insert(key.clone());
            h.gear_quality.insert(key, self.grade(heroic));
        }
        result
    }
}

/// Backfill old saves once, after the profile's old zone IDs are canonical.
pub(in crate::survivors) fn migrate_qualities(a: &mut AccountSave) {
    for c in 0..a.heroes.len() {
        let grades = a.heroes[c]
            .collected_gear
            .iter()
            .filter_map(|key| {
                let piece = Piece::decode(c, key)?;
                Some((key.clone(), piece.rank(a)))
            })
            .collect();
        a.heroes[c].gear_quality = grades;
    }
}

/// A replay on a lower difficulty must not reuse the historical map record
/// for a newly purchased white item.
pub(in crate::survivors) fn promote(a: &mut AccountSave, zone: usize, heroic: u8) {
    for class in 0..a.heroes.len() {
        for boss in 0..5 {
            for p in loot_table::drops(class, zone, boss) {
                let key = p.key();
                if !a.heroes[class].collected_gear.contains(&key) {
                    continue;
                }
                let best = p.rank(a).max(p.grade(heroic));
                a.heroes[class].gear_quality.insert(key, best);
            }
        }
    }
}
pub(super) fn stats(rank: u8, slot: usize) -> (f32, f32) {
    // Keep the former endgame armor budget at purple. Weapons retain the
    // step to 4.0 at legendary so the signature breakthrough has real weight.
    let value = if slot == 9 {
        1. + f32::from(rank) * 0.6
    } else {
        1. + f32::from(rank.min(EPIC))
    };
    if slot == 9 {
        (value * 2., 0.)
    } else if matches!(slot, 0 | 3 | 7) {
        (value * 0.5, value * 1.5)
    } else {
        (value, value)
    }
}

pub(super) fn apply(b: &mut RunBonuses, a: &AccountSave) {
    let h = a.hero();
    let mut rank_sum = [0u32; TIERS];
    let count = counts(a.active_class, h);
    for (slot, k) in h.equipped_gear.iter().enumerate() {
        let Some(p) = k
            .as_ref()
            .and_then(|k| Piece::decode(a.active_class, k))
            .filter(|p| p.slot == slot && p.owned(h))
        else {
            continue;
        };
        let rank = p.rank(a);
        let (attack, hp) = stats(rank, slot);
        b.might += attack * 0.01;
        b.max_hp += hp * 0.01;
        if let Some(w) = p.weapon() {
            w.apply(b, rank);
        }
        if solver::ARMOR.contains(&slot) {
            rank_sum[p.tier] += u32::from(rank);
            match p.visual(h.race).subclass {
                4 => b.armor += 0.35,
                3 => b.max_hp += 0.012,
                2 => b.speed += 0.008,
                _ => b.haste += 0.008,
            }
        }
    }
    for (i, n) in count.into_iter().enumerate() {
        if n < 2 {
            continue;
        }
        let m = &mut b.combat;
        match i {
            0 => m.cooldown_cut += 0.1,
            1 => {
                b.speed += 0.15;
                b.luck += 0.08;
            }
            2 => b.area += 0.2,
            3 => b.crit += 0.1,
            4 => b.max_hp += 0.25,
            5 => {
                m.periodic_speed += 0.2;
                m.duration += 0.2;
            }
            _ => b.might += 0.15,
        }
        if n < 4 {
            continue;
        }
        let scale = rank_sum[i] as f32 / (n * usize::from(EPIC)) as f32;
        match i {
            0 => m.repeat += 0.12 + 0.13 * scale,
            1 => {
                m.extra_targets += if scale >= 0.8 { 2 } else { 1 };
                m.focus = true;
            }
            2 => m.vulnerability = 0.05 + 0.07 * scale,
            3 => m.crit_bonus += 0.35 + 0.45 * scale,
            4 => {
                let rate = 0.15 + 0.15 * scale;
                m.reduction += rate;
                m.reflect += rate;
                m.vital_power += rate;
            }
            5 => {
                m.periodic_damage += 0.30 + 0.40 * scale;
                m.leech += 0.006 + 0.006 * scale;
            }
            _ => m.elite_damage += 0.25 + 0.35 * scale,
        }
    }
}
