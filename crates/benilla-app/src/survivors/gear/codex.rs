//! Permanent discovery, temporary powers. A necklace binds to exactly one learned spell.
use super::*;
use Boon::*;
#[derive(Clone, Copy)]
enum Boon {
    Repeat,
    Haste,
    Crit,
    CritDamage,
    Might,
    Elite,
    Area,
    Targets,
    MaxHp,
    Armor,
    Regen,
    Speed,
    Growth,
    Magnet,
    Luck,
}
use Mutation::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Mutation {
    Fork,
    Echo,
    Storm,
    Ice,
    Rapid,
    Hex,
    Reap,
    Brand,
    Guard,
    Wave,
    Leech,
    Fire,
    Grace,
    Radiance,
    Blizzard,
}

struct Sigil(&'static str, Name, Mutation);
#[rustfmt::skip]
static SIGILS:[Sigil;104]=[
    Sigil("cleave", ("Twin Edges", "双刃"), Fork),
    Sigil("whirlwind", ("Eye of the Storm", "风暴之眼"), Storm),
    Sigil("thunder_clap", ("Earthshaker", "裂地"), Ice),
    Sigil("demoralizing_shout", ("Broken Will", "意志崩解"), Hex),
    Sigil("execute", ("Headsman", "刽子手"), Reap),
    Sigil("mortal_strike", ("Blood Oath", "血誓"), Brand),
    Sigil("battle_shout", ("War Cry", "战吼之印"), Rapid),
    Sigil("rend", ("Deep Gash", "撕裂之痕"), Brand),
    Sigil("bloodrage", ("Blood Fury", "血性狂怒"), Wave),
    Sigil("shield_slam", ("Siegebreaker", "破城者"), Wave),
    Sigil("bloodthirst", ("Scarlet Hunger", "猩红饥渴"), Leech),
    Sigil("hammer_of_wrath", ("Falling Stars", "坠星"), Fork),
    Sigil("consecration", ("Sanctuary", "圣域"), Leech),
    Sigil("holy_shock", ("Forked Light", "圣光分流"), Echo),
    Sigil("exorcism", ("Last Rites", "临终祷言"), Reap),
    Sigil("holy_wrath", ("Radiant Sky", "炽烈天穹"), Fire),
    Sigil("hammer_of_justice", ("Judicial Seal", "裁决之印"), Wave),
    Sigil("divine_shield", ("Uther's Vow", "乌瑟尔之誓"), Guard),
    Sigil("judgement", ("Final Verdict", "终末审判"), Brand),
    Sigil("holy_light", ("Daybreak", "破晓"), Grace),
    Sigil("holy_shield", ("Bulwark of Dawn", "晨曦壁垒"), Radiance),
    Sigil("redemption", ("Martyr's Light", "救赎之光"), Fire),
    Sigil("auto_shot", ("Steady Aim", "稳固射击"), Echo),
    Sigil("arcane_shot", ("Moonlit Arrows", "月光箭矢"), Echo),
    Sigil("multi_shot", ("Arrow Storm", "箭雨"), Fork),
    Sigil("serpent_sting", ("Viper's Kiss", "蝮蛇之吻"), Brand),
    Sigil("volley", ("Sky Hunter", "天穹猎手"), Storm),
    Sigil("kill_command", ("Apex Command", "野兽号令"), Reap),
    Sigil("concussive_shot", ("Permafrost", "永冻"), Ice),
    Sigil("aimed_shot", ("Deadeye", "致命瞄准"), Reap),
    Sigil("frost_trap", ("Whiteout", "白霜"), Blizzard),
    Sigil("immolation_trap", ("Infernal Snare", "炼狱陷阱"), Wave),
    Sigil("hunters_mark", ("Marked Prey", "猎手印记"), Hex),
    Sigil("sinister_strike", ("Shadow Twin", "暗影双生"), Echo),
    Sigil("eviscerate", ("Merciless", "冷酷无情"), Reap),
    Sigil("blade_flurry", ("Dance of Knives", "飞刀之舞"), Rapid),
    Sigil("rupture", ("Open Veins", "伤口撕裂"), Brand),
    Sigil("gouge", ("Blackout", "暗幕降临"), Ice),
    Sigil("kidney_shot", ("Silent Bell", "无声丧钟"), Wave),
    Sigil("backstab", ("Hidden Daggers", "藏锋"), Fork),
    Sigil("ghostly_strike", ("Phantom Edge", "鬼魅之刃"), Leech),
    Sigil("adrenaline_rush", ("Overdrive", "肾上腺激涌"), Rapid),
    Sigil("slice_and_dice", ("Relentless Tempo", "疾风切割"), Rapid),
    Sigil("seal_fate", ("Fated Strike", "命运封印"), Reap),
    Sigil("smite", ("Dawn Chorus", "晨祷"), Echo),
    Sigil("shadow_word_pain", ("Agony's End", "痛苦终结"), Brand),
    Sigil("holy_fire", ("Cleansing Flame", "净化烈焰"), Fire),
    Sigil("mind_blast", ("Fracture", "心智破碎"), Fork),
    Sigil("holy_nova", ("Dawnstar", "晨星"), Leech),
    Sigil("psychic_scream", ("Nightmare", "噩梦"), Hex),
    Sigil("power_word_shield", ("Spirit Shell", "灵魂之壳"), Guard),
    Sigil("mind_flay", ("Chilling Thought", "寒意侵心"), Ice),
    Sigil("renew", ("Benediction", "福佑"), Grace),
    Sigil("lightwell", ("Beacon of Hope", "光束圣泉"), Radiance),
    Sigil("devouring_plague", ("Black Death", "黑死病"), Reap),
    Sigil("lightning_bolt", ("Stormcaller", "唤雷者"), Echo),
    Sigil("chain_lightning", ("Living Current", "奔流"), Fork),
    Sigil("earth_shock", ("Seismic Core", "地震之核"), Wave),
    Sigil("flame_shock", ("Molten Heart", "熔岩之心"), Fire),
    Sigil("frost_shock", ("Northern Wind", "北风"), Blizzard),
    Sigil("searing_totem", ("Smoldering Ember", "余烬"), Brand),
    Sigil("magma_totem", ("Volcanic Heart", "火山之心"), Rapid),
    Sigil("lightning_shield", ("Ball Lightning", "球状闪电"), Storm),
    Sigil("stormstrike", ("Thunder Lord", "雷霆领主"), Ice),
    Sigil("rockbiter_weapon", ("Earthen Might", "石化之力"), Fork),
    Sigil("healing_wave", ("Ancestral Tide", "先祖潮汐"), Grace),
    Sigil("fire_nova_totem", ("Phoenix Heart", "凤凰之心"), Leech),
    Sigil("frostbolt", ("Splintered Ice", "碎冰"), Fork),
    Sigil("fireball", ("Living Flame", "活焰"), Brand),
    Sigil("arcane_missiles", ("Mirrored Prism", "镜面棱镜"), Echo),
    Sigil("frost_nova", ("Frozen Crown", "冰封王冠"), Blizzard),
    Sigil("arcane_explosion", ("Mana Cyclone", "法力旋风"), Storm),
    Sigil("blizzard", ("Frozen Sky", "冰封天际"), Ice),
    Sigil("flamestrike", ("Cataclysm", "大灾变"), Fire),
    Sigil("fire_blast", ("Flashpoint", "燃点"), Wave),
    Sigil("cone_of_cold", ("Polar Night", "极夜"), Rapid),
    Sigil("blast_wave", ("Searing Wave", "灼热波涛"), Leech),
    Sigil("pyroblast", ("Falling Sun", "落日"), Reap),
    Sigil("ice_barrier", ("Glacial Ward", "冰川守护"), Guard),
    Sigil("polymorph", ("Arcane Flock", "奥术变羊"), Hex),
    Sigil("shadow_bolt", ("Dark Reflection", "暗影倒映"), Echo),
    Sigil("corruption", ("Spreading Rot", "蔓延腐蚀"), Brand),
    Sigil("curse_of_agony", ("Endless Torment", "无尽折磨"), Hex),
    Sigil("immolate", ("Cinderstorm", "灰烬风暴"), Fire),
    Sigil("rain_of_fire", ("Inverted Sky", "天火倒悬"), Storm),
    Sigil("hellfire", ("Fel Furnace", "邪能熔炉"), Rapid),
    Sigil("death_coil", ("Soul Thief", "窃魂者"), Leech),
    Sigil("searing_pain", ("Twin Torches", "双炬"), Fork),
    Sigil("soul_fire", ("Soul Conflagration", "灵魂烈焰"), Reap),
    Sigil("demonic_empowerment", ("Demonic Surge", "恶魔增幅"), Rapid),
    Sigil("drain_life", ("Life Tap", "生命汲取"), Wave),
    Sigil("fear", ("Frozen Dread", "恐惧寒霜"), Ice),
    Sigil("wrath", ("Emerald Echo", "翡翠回声"), Echo),
    Sigil("moonfire", ("Lunar Eclipse", "月蚀"), Fork),
    Sigil("starfire", ("Heaven's Fall", "星陨"), Wave),
    Sigil("hurricane", ("Storm's Fury", "风暴之怒"), Storm),
    Sigil("insect_swarm", ("Hive Queen", "虫群女王"), Brand),
    Sigil("entangling_roots", ("Winter Vines", "冬藤"), Ice),
    Sigil("thorns", ("Briarheart", "荆棘之心"), Guard),
    Sigil("rejuvenation", ("Spring Dew", "春露"), Grace),
    Sigil("faerie_fire", ("Starlight Mark", "星光印记"), Fork),
    Sigil("swipe", ("Raging Claws", "怒爪"), Rapid),
    Sigil("shred", ("Savage Fang", "凶残撕碎"), Reap),
    Sigil("regrowth", ("Life Bloom", "生命绽放"), Radiance),
];

struct Charm(u32, Name, (Boon, u8), (Boon, u8));
#[rustfmt::skip]
static CHARMS:[Charm;39]=[
    // 9 Classic WoW Rings (1:1 Azeroth Survivors)
    Charm(33537, ("Heavy Dark Iron Ring", "重型黑铁戒指"), (Armor, 2), (MaxHp, 8)),
    Charm(31908, ("Band of Accuria", "埃古雷亚指环"), (CritDamage, 25), (Crit, 6)),
    Charm(31906, ("Band of the Blooddrinker", "饮血指环"), (Regen, 2), (Speed, 5)),
    Charm(31905, ("Quick Strike Ring", "迅击指环"), (Repeat, 10), (Speed, 6)),
    Charm(33534, ("Royal Seal of Eldre'Thalas", "埃雷萨拉斯皇家徽记"), (Growth, 20), (Magnet, 20)),
    Charm(32335, ("Master Dragonslayer's Ring", "屠龙大师之戒"), (Elite, 20), (Area, 12)),
    Charm(32657, ("Archimtiros' Ring of Reckoning", "阿基迪罗斯的清算之戒"), (Crit, 8), (CritDamage, 24)),
    Charm(33728, ("Ring of the Devoured", "吞噬者之戒"), (MaxHp, 20), (Regen, 1)),
    Charm(32323, ("Ring of Spell Power", "法术能量之戒"), (Haste, 6), (Area, 16)),
    // 14 Classic WoW Trinkets (1:1 Azeroth Survivors)
    Charm(35429, ("Seal of the Damned", "诅咒徽记"), (Might, 18), (Armor, 1)),
    Charm(35400, ("Major Soulstone", "特效灵魂石"), (MaxHp, 15), (Haste, 6)),
    Charm(35442, ("Earthstrike", "大地之击"), (Area, 22), (Targets, 1)),
    Charm(35361, ("Carrot on a Stick", "棍子上的胡萝卜"), (Speed, 12), (Armor, 2)),
    Charm(35439, ("Hand of Justice", "正义之手"), (Repeat, 9), (Haste, 6)),
    Charm(35445, ("Warchief's War Horn", "酋长战角"), (Magnet, 40), (Might, 10)),
    Charm(32745, ("Blackhand's Breadth", "黑手饰物"), (Crit, 10), (CritDamage, 18)),
    Charm(19658, ("Gnomish Universal Remote", "侏儒万能遥控器"), (Haste, 10), (Speed, 5)),
    Charm(22911, ("Talisman of Ephemeral Power", "瞬逝能量护符"), (Haste, 14), (Speed, 6)),
    Charm(33018, ("Onyxia Blood Talisman", "奥妮克希亚鲜血护符"), (Area, 20), (MaxHp, 10)),
    Charm(28493, ("Insignia of the Horde", "部落徽记"), (Luck, 20), (Magnet, 18)),
    Charm(31953, ("Star of Mystaria", "密斯塔利亚之星"), (Luck, 25), (Growth, 18)),
    Charm(33547, ("Lifegiving Gem", "生命宝石"), (Armor, 4), (Regen, 1)),
    Charm(36471, ("Mark of the Chosen", "天选者印记"), (Repeat, 12), (Haste, 5)),
    // 16 Classic WoW General Amulets (1:1 Azeroth Survivors)
    Charm(31604, ("Onyxia Tooth Pendant", "奥妮克希亚龙牙坠饰"), (Elite, 25), (MaxHp, 10)),
    Charm(33207, ("Prestor's Talisman of Connivery", "普瑞斯托的阴谋饰物"), (Speed, 14), (Area, 16)),
    Charm(31899, ("Eye of Hakkar", "哈卡之眼"), (Crit, 9), (Haste, 5)),
    Charm(32173, ("Mark of Fordring", "弗丁印记"), (Regen, 2), (Growth, 20)),
    Charm(32333, ("Amulet of the Darkmoon", "暗月护符"), (Magnet, 45), (Luck, 15)),
    Charm(34318, ("Animated Chain Necklace", "活化链条项链"), (Armor, 3), (Speed, 8)),
    Charm(34510, ("Choker of the Fire Lord", "火焰之王的项圈"), (Might, 21), (Crit, 4)),
    Charm(34034, ("Medallion of Steadfast Might", "坚定力量勋章"), (MaxHp, 24), (Armor, 2)),
    Charm(32713, ("Choker of Enlightenment", "启迪项圈"), (Haste, 8), (Magnet, 28)),
    Charm(32714, ("Amulet of Vek'nilash", "维克尼拉斯的护符"), (Haste, 7), (Repeat, 12)),
    Charm(32715, ("Jeklik's Opaline Talisman", "耶克里克的蛋白石护符"), (MaxHp, 20), (Growth, 14)),
    Charm(32716, ("Talvash's Enhancing Necklace", "塔瓦什的强化项链"), (Targets, 1), (Area, 24)),
    Charm(34869, ("Pristine Enchanted South Seas Kelp", "原始附魔南海海藻"), (Speed, 16), (Magnet, 24)),
    Charm(34871, ("Malice Stone Pendant", "恶意石坠饰"), (CritDamage, 30), (Armor, 2)),
    Charm(34870, ("Woven Ivy Necklace", "编织常春藤项链"), (Elite, 22), (Regen, 2)),
    Charm(34868, ("Pendant of the Fallen Dragon", "堕落巨龙坠饰"), (Armor, 3), (Area, 18)),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) struct Relic(pub(super) usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::survivors) enum RelicSlot {
    Amulet,
    Ring,
    Trinket,
}

pub(in crate::survivors) const MAX_RINGS: usize = 2;
pub(in crate::survivors) const MAX_TRINKETS: usize = 2;
pub(in crate::survivors) const MAX_AMULETS: usize = 1;

pub(super) const TOTAL: usize = SIGILS.len() + CHARMS.len();
pub(super) const CATEGORIES: [Name; 4] = [
    ("Class necks", "职业项链"),
    ("Rings", "戒指"),
    ("Trinkets", "饰品"),
    ("Necks", "通用项链"),
];

pub(super) fn category(group: usize, class: usize) -> Vec<Relic> {
    let n = SIGILS.len();
    match group {
        0 => data::CLASSES[class]
            .pool
            .iter()
            .filter_map(|k| sigil(k))
            .collect(),
        1 => (n..n + 9).map(Relic).collect(),
        2 => (n + 9..n + 23).map(Relic).collect(),
        _ => (n + 23..TOTAL).map(Relic).collect(),
    }
}

fn sigil(key: &str) -> Option<Relic> {
    SIGILS.iter().position(|s| s.0 == key).map(Relic)
}

fn add(b: &mut RunBonuses, (stat, v): (Boon, u8)) {
    add_scaled(b, (stat, v), 1.0);
}

fn add_scaled(b: &mut RunBonuses, (stat, v): (Boon, u8), factor: f32) {
    let scaled = f32::from(v) * factor;
    let pct = scaled / 100.;
    match stat {
        Repeat => b.combat.repeat += pct,
        CritDamage => b.combat.crit_bonus += pct,
        Elite => b.combat.elite_damage += pct,
        Targets => b.combat.extra_targets += scaled.round().max(1.) as usize,
        Luck => b.luck += pct,
        Might => b.combat.independent += pct,
        MaxHp => b.max_hp += pct,
        Speed => b.speed += pct,
        Regen => b.regen += scaled,
        Haste => b.haste += pct,
        Area => b.area += pct,
        Magnet => b.magnet += pct,
        Growth => b.growth += pct,
        Armor => b.armor += scaled,
        Crit => b.crit += pct,
    }
}

fn sub_scaled(b: &mut RunBonuses, (stat, v): (Boon, u8), factor: f32, targets_delta: usize) {
    let scaled = f32::from(v) * factor;
    let pct = scaled / 100.;
    match stat {
        Repeat => b.combat.repeat = (b.combat.repeat - pct).max(0.),
        CritDamage => b.combat.crit_bonus = (b.combat.crit_bonus - pct).max(0.),
        Elite => b.combat.elite_damage = (b.combat.elite_damage - pct).max(0.),
        Targets => b.combat.extra_targets = b.combat.extra_targets.saturating_sub(targets_delta),
        Luck => b.luck = (b.luck - pct).max(0.),
        Might => b.combat.independent = (b.combat.independent - pct).max(0.),
        MaxHp => b.max_hp = (b.max_hp - pct).max(0.),
        Speed => b.speed = (b.speed - pct).max(0.),
        Regen => b.regen = (b.regen - scaled).max(0.),
        Haste => b.haste = (b.haste - pct).max(0.),
        Area => b.area = (b.area - pct).max(0.),
        Magnet => b.magnet = (b.magnet - pct).max(0.),
        Growth => b.growth = (b.growth - pct).max(0.),
        Armor => b.armor = (b.armor - scaled).max(0.),
        Crit => b.crit = (b.crit - pct).max(0.),
    }
}

fn label_scaled(lang: Locale, (s, v): (Boon, u8), factor: f32) -> String {
    let shown = (f32::from(v) * factor).round().max(1.) as u32;
    let name = match s {
        Repeat => ("Double cast", "二次释放"),
        CritDamage => ("Critical damage", "暴击伤害"),
        Elite => ("Elite & boss damage", "精英与首领伤害"),
        Targets => ("Extra targets", "目标数"),
        Luck => ("Card luck", "选卡幸运"),
        Might => ("Damage", "伤害"),
        MaxHp => ("Max HP", "最大生命值"),
        Speed => ("Speed", "移动速度"),
        Regen => ("HP/s", "每秒恢复生命"),
        Haste => ("Cooldown speed", "冷却恢复"),
        Area => ("Area", "效果范围"),
        Magnet => ("Pickup range", "拾取范围"),
        Growth => ("Experience", "经验获取"),
        Armor => ("Armor", "护甲"),
        Crit => ("Crit chance", "暴击几率"),
    };
    format!(
        "+{}{} {}",
        shown,
        if matches!(s, Regen | Armor | Targets) {
            ""
        } else {
            "%"
        },
        text(lang, name),
    )
}

fn label(lang: Locale, (s, v): (Boon, u8)) -> String {
    let name = match s {
        Repeat => ("Double cast", "二次释放"),
        CritDamage => ("Critical damage", "暴击伤害"),
        Elite => ("Elite & boss damage", "精英与首领伤害"),
        Targets => ("Extra targets", "目标数"),
        Luck => ("Card luck", "选卡幸运"),
        Might => ("Independent damage", "独立总伤"),
        MaxHp => ("Max HP", "生命上限"),
        Speed => ("Speed", "移速"),
        Regen => ("HP/s", "每秒回血"),
        Haste => ("Haste", "急速"),
        Area => ("Radius", "范围半径"),
        Magnet => ("Pickup range", "拾取范围"),
        Growth => ("Experience", "经验"),
        Armor => ("Armor", "护甲"),
        Crit => ("Critical chance", "暴击率"),
    };
    format!(
        "{} +{}{}",
        text(lang, name),
        v,
        if matches!(s, Regen | Armor | Targets) {
            ""
        } else {
            "%"
        }
    )
}

impl Relic {
    fn charm(self) -> Option<&'static Charm> {
        CHARMS.get(self.0.checked_sub(SIGILS.len())?)
    }
    pub(in crate::survivors) fn slot(self) -> RelicSlot {
        let n = SIGILS.len();
        if self.0 < n {
            RelicSlot::Amulet
        } else if self.0 < n + 9 {
            RelicSlot::Ring
        } else if self.0 < n + 23 {
            RelicSlot::Trinket
        } else {
            RelicSlot::Amulet
        }
    }
    pub(in crate::survivors) fn slot_name(self, lang: Locale) -> &'static str {
        match self.slot() {
            RelicSlot::Ring => lang.text("Ring", "戒指"),
            RelicSlot::Trinket => lang.text("Trinket", "饰品"),
            RelicSlot::Amulet if self.skill().is_some() => {
                lang.text("Legendary Amulet", "传说项链")
            }
            RelicSlot::Amulet => lang.text("Amulet", "项链"),
        }
    }
    pub(in crate::survivors) fn display(self) -> Option<u32> {
        self.charm().map(|c| c.0)
    }
    pub(in crate::survivors) fn skill(self) -> Option<&'static AbilityDef> {
        SIGILS.get(self.0).map(|s| data::ability(s.0))
    }
    pub(super) fn key(self) -> String {
        if let Some(s) = self.skill() {
            format!("sigil.{}", s.key)
        } else {
            format!("charm.{}", self.display().unwrap_or_default())
        }
    }
    pub(in crate::survivors) fn name(self, lang: Locale) -> &'static str {
        let name = self.charm().map_or_else(|| SIGILS[self.0].1, |c| c.1);
        text(lang, name)
    }
    pub(in crate::survivors) fn effect(self, lang: Locale) -> String {
        if let Some(c) = self.charm() {
            return format!("{}\n{}", label(lang, c.2), label(lang, c.3));
        }
        let desc = match SIGILS[self.0].2 {
            Fork => (
                "Forks to 2 extra targets and splashes within 3 yd.",
                "额外命中 2 个目标，并在 3 码内溅射。",
            ),
            Echo => (
                "Hits again after 0.32s for 80% damage.",
                "0.32 秒后以 80% 伤害再次命中。",
            ),
            Storm => (
                "Creates a second hurricane around the caster for 3s.",
                "同时在脚下引发持续 3 秒的飓风。",
            ),
            Ice => (
                "Roots victims for 1.5s and spreads the hit to nearby targets.",
                "定身 1.5 秒并将攻击扩散至周围目标。",
            ),
            Rapid => (
                "Pulses twice as fast and covers 40% more radius.",
                "施法间隔减半，范围半径扩大 40%。",
            ),
            Hex => (
                "Opens a rift that terrifies and exposes nearby foes for 3s.",
                "撕开裂隙，恐惧周围敌人并使其易伤 3 秒。",
            ),
            Reap => (
                "Double damage below half HP. Executes lesser enemies below 40%.",
                "对半血以下目标造成双倍伤害，斩杀生命不足 40% 的非首领。",
            ),
            Brand => (
                "Hits burn for 4s and spread to enemies within 4 yd.",
                "伤害点燃目标 4 秒，扩散到 4 码内敌人。",
            ),
            Guard => (
                "Releases a stunning wave and adds a shield for 15% max HP.",
                "释放眩晕冲击波并获得生命上限 15% 的护盾。",
            ),
            Wave => (
                "Sends out a second 9 yd shockwave, hitting every foe around you.",
                "同时震击自身 9 码内所有敌人。",
            ),
            Leech => (
                "Area and target count grow. Hits heal for 12% of damage.",
                "范围和目标数增加，命中回复伤害量 12% 的生命。",
            ),
            Fire => (
                "Also calls down a 3s rain of fire at the nearest enemy.",
                "同时在最近敌人脚下召唤持续 3 秒的火焰之雨。",
            ),
            Grace => (
                "Purifies all nearby enemies with a holy nova and grants 1s immunity.",
                "治疗时释放神圣新星净化周围敌人，并免疫伤害 1 秒。",
            ),
            Radiance => (
                "Also grants a ward for 20% max HP and resets your first skill.",
                "额外获得生命上限 20% 的护盾，重置初始技能冷却。",
            ),
            Blizzard => (
                "Also summons a blizzard on top of the nearest enemy for 4s.",
                "同时在最近敌人脚下召唤持续 4 秒的暴风雪。",
            ),
        };
        text(lang, desc).into()
    }

    pub(in crate::survivors) fn scaled_effect(self, factor: f32, lang: Locale) -> String {
        if let Some(c) = self.charm() {
            return format!(
                "{}\n{}",
                label_scaled(lang, c.2, factor),
                label_scaled(lang, c.3, factor)
            );
        }
        let base = self.effect(lang);
        let bonus = (12. * factor).round() as u32;
        if lang.zh() {
            format!("+{bonus}% 对应法术伤害\n{base}\n等级 8 时额外 +1 目标")
        } else {
            format!("+{bonus}% spell damage\n{base}\n+1 extra target at Lv 8")
        }
    }

    pub(in crate::survivors) fn apply(self, run: &mut Run) -> bool {
        if !run.bonuses.gear.relics.insert(self) {
            return false;
        }
        run.bonuses.gear.relic_ranks.entry(self).or_insert(1);
        *run.bonuses.gear.relic_factors.entry(self).or_insert(0.) += 1.0;
        let max = run.stats().max_hp;
        if let Some(c) = self.charm() {
            add(&mut run.bonuses, c.2);
            add(&mut run.bonuses, c.3);
            if matches!(c.2 .0, Targets) {
                *run.bonuses.gear.relic_targets.entry(self).or_insert(0) +=
                    usize::from(c.2 .1).max(1);
            }
            if matches!(c.3 .0, Targets) {
                *run.bonuses.gear.relic_targets.entry(self).or_insert(0) +=
                    usize::from(c.3 .1).max(1);
            }
        } else if let Some(d) = self.skill() {
            run.bonuses.gear.mutations.insert(d.spell, SIGILS[self.0].2);
        }
        if self.slot() == RelicSlot::Amulet {
            run.bonuses.gear.worn_amulet = Some(self);
        }
        run.hp += run.stats().max_hp - max;
        run.version += 1;
        true
    }

    fn unequip(self, run: &mut Run) {
        if !run.bonuses.gear.relics.remove(&self) {
            return;
        }
        let rank = run.bonuses.gear.relic_ranks.remove(&self).unwrap_or(1);
        let total_factor = run
            .bonuses
            .gear
            .relic_factors
            .remove(&self)
            .unwrap_or_else(|| f32::from(rank));
        let targets_delta = run.bonuses.gear.relic_targets.remove(&self).unwrap_or(0);
        if let Some(c) = self.charm() {
            sub_scaled(&mut run.bonuses, c.2, total_factor, targets_delta);
            sub_scaled(&mut run.bonuses, c.3, total_factor, targets_delta);
        } else if let Some(d) = self.skill() {
            run.bonuses.gear.mutations.remove(&d.spell);
            let spell_bonus = run.bonuses.gear.sigil_bonus.remove(&self).unwrap_or(0.);
            if let Some(entry) = run.bonuses.enhancements.get_mut(d.key) {
                *entry = (*entry - spell_bonus).max(0.);
            }
            if rank >= 8 {
                if let Some(extra) = run.bonuses.talents.spell_targets.get_mut(d.key) {
                    *extra = extra.saturating_sub(1);
                }
            }
        }
        if run.bonuses.gear.worn_amulet == Some(self) {
            run.bonuses.gear.worn_amulet = None;
        }
        let cap = run.stats().max_hp.max(1.);
        run.hp = run.hp.min(cap).max(1.);
    }

    /// Acquire, upgrade, or (for a different Amulet) replace an in-run jewelry piece (1:1 Azeroth Survivors).
    /// Returns `(new_rank, replaced_old_amulet)`.
    pub(in crate::survivors) fn upgrade(self, run: &mut Run, factor: f32) -> (u8, Option<Relic>) {
        let mut replaced = None;
        if self.slot() == RelicSlot::Amulet {
            if let Some(old) = run.bonuses.gear.worn_amulet() {
                if old != self {
                    old.unequip(run);
                    replaced = Some(old);
                }
            }
        }
        let first = run.bonuses.gear.relics.insert(self);
        let rank = {
            let entry = run.bonuses.gear.relic_ranks.entry(self).or_insert(0);
            *entry = entry.saturating_add(1);
            *entry
        };
        *run.bonuses.gear.relic_factors.entry(self).or_insert(0.) += factor;
        let max = run.stats().max_hp;
        if let Some(c) = self.charm() {
            add_scaled(&mut run.bonuses, c.2, factor);
            add_scaled(&mut run.bonuses, c.3, factor);
            if matches!(c.2 .0, Targets) {
                let inc = (f32::from(c.2 .1) * factor).round().max(1.) as usize;
                *run.bonuses.gear.relic_targets.entry(self).or_insert(0) += inc;
            }
            if matches!(c.3 .0, Targets) {
                let inc = (f32::from(c.3 .1) * factor).round().max(1.) as usize;
                *run.bonuses.gear.relic_targets.entry(self).or_insert(0) += inc;
            }
        } else if let Some(d) = self.skill() {
            run.bonuses.gear.mutations.insert(d.spell, SIGILS[self.0].2);
            let add_bonus = if first { 0.12 } else { 0.14 } * factor;
            *run.bonuses
                .enhancements
                .entry(d.key.to_owned())
                .or_default() += add_bonus;
            *run.bonuses.gear.sigil_bonus.entry(self).or_insert(0.) += add_bonus;
            if rank == 8 {
                *run.bonuses
                    .talents
                    .spell_targets
                    .entry(d.key.to_owned())
                    .or_default() += 1;
            }
        }
        if self.slot() == RelicSlot::Amulet {
            run.bonuses.gear.worn_amulet = Some(self);
        }
        run.hp += (run.stats().max_hp - max).max(0.);
        run.version += 1;
        (rank, replaced)
    }
    pub(in crate::survivors) fn valid(self) -> bool {
        self.0 < TOTAL
    }
    pub(in crate::survivors) fn collect(self, run: &mut Run, account: &mut AccountSave) -> bool {
        if !self.valid() || !self.apply(run) {
            return false;
        }
        account.codex_discovered.insert(self.key());
        true
    }
    pub(super) fn gain(self, run: &mut Run, account: &mut AccountSave) {
        if self.collect(run, account) {
            run.announce(Notice::Relic(self), 2.0);
        }
    }
}

/// The first discovery is the guarantee. No separate "first run" flag can
/// strand a new account that died, suspended or changed class before its chest.
/// Prefer the opening attack so a new player can see the upgrade immediately.
fn guaranteed_sigil(run: &Run, a: &AccountSave) -> Option<Relic> {
    if run.training || a.codex_discovered.iter().any(|id| id.starts_with("sigil.")) {
        return None;
    }
    run.abilities
        .iter()
        .filter(|o| o.level > 0 && run.class.pool.contains(&o.def.key))
        .filter_map(|o| sigil(o.def.key))
        .find(|s| !run.bonuses.gear.relics.contains(s))
}

/// Both instant and manual caches reserve the pair before applying anything.
/// Only a successful pickup records the discovery; an old partial save can
/// never reserve the same fallback trinket twice.
pub(in crate::survivors) fn boss_relics(
    run: &Run,
    a: &AccountSave,
    rng: &mut Rng,
) -> [Option<Relic>; 2] {
    let first = guaranteed_sigil(run, a).or_else(|| choose(run, a, rng, true, None));
    [first, choose(run, a, rng, false, first)]
}

/// Pick 3 distinct jewelry cards obeying 1:1 Azeroth Survivors slot rules:
/// - Rings: up to 2 slots (once full, only worn rings can roll to upgrade)
/// - Trinkets: up to 2 slots (once full, only worn trinkets can roll to upgrade)
/// - Amulet: 1 slot (worn amulet can empower, or a new general / Legendary class amulet can replace it)
/// Aims to offer a balanced Ring + Trinket + Amulet spread in every cache.
pub(in crate::survivors) fn chest_relic_choices(run: &Run, rng: &mut Rng) -> Vec<Relic> {
    let n = SIGILS.len();
    let gear = &run.bonuses.gear;

    let mut rings: Vec<Relic> = gear
        .relic_list()
        .into_iter()
        .filter(|r| r.slot() == RelicSlot::Ring)
        .collect();
    if gear.ring_count() < MAX_RINGS {
        for i in n..n + 9 {
            let r = Relic(i);
            if !rings.contains(&r) {
                rings.push(r);
            }
        }
    }

    let mut trinkets: Vec<Relic> = gear
        .relic_list()
        .into_iter()
        .filter(|r| r.slot() == RelicSlot::Trinket)
        .collect();
    if gear.trinket_count() < MAX_TRINKETS {
        for i in n + 9..n + 23 {
            let r = Relic(i);
            if !trinkets.contains(&r) {
                trinkets.push(r);
            }
        }
    }

    let mut amulets: Vec<Relic> = Vec::new();
    // Legendary class amulets matching learned spells.
    for o in &run.abilities {
        if let Some(s) = sigil(o.def.key) {
            if !amulets.contains(&s) {
                amulets.push(s);
            }
        }
    }
    // General WoW amulets (including currently worn amulet so it can be empowered).
    for i in n + 23..TOTAL {
        let r = Relic(i);
        if !amulets.contains(&r) {
            amulets.push(r);
        }
    }
    if let Some(worn) = gear.worn_amulet() {
        if !amulets.contains(&worn) {
            amulets.push(worn);
        }
    }

    let mut out = Vec::new();
    // Offer one Ring, one Trinket, and one Amulet first (1:1 "Choose a ring, a trinket or an amulet").
    if !rings.is_empty() {
        out.push(rings.swap_remove(rng.index(rings.len())));
    }
    if !trinkets.is_empty() {
        out.push(trinkets.swap_remove(rng.index(trinkets.len())));
    }
    if !amulets.is_empty() {
        // Slight preference for a Legendary Class Amulet (~45%) when the player knows spells.
        let class_amulets: Vec<usize> = amulets
            .iter()
            .enumerate()
            .filter(|(_, r)| r.skill().is_some())
            .map(|(i, _)| i)
            .collect();
        let pick = if !class_amulets.is_empty() && rng.f32() < 0.45 {
            let ci = class_amulets[rng.index(class_amulets.len())];
            amulets.swap_remove(ci)
        } else {
            amulets.swap_remove(rng.index(amulets.len()))
        };
        out.push(pick);
    }
    // Top up to 3 if any bucket was empty.
    let mut rest = Vec::new();
    rest.extend(rings);
    rest.extend(trinkets);
    rest.extend(amulets);
    while out.len() < 3 && !rest.is_empty() {
        let r = rest.swap_remove(rng.index(rest.len()));
        if !out.contains(&r) {
            out.push(r);
        }
    }
    // Shuffle the 3 slots so Ring/Trinket/Amulet order varies naturally.
    for i in (1..out.len()).rev() {
        let j = rng.index(i + 1);
        out.swap(i, j);
    }
    out
}

/// Prefer learned spells. When all of those have a necklace, grant a usable
/// general item instead of a sigil that may be banned or outside the deck.
pub(in crate::survivors) fn draw(
    run: &mut Run,
    a: &mut AccountSave,
    rng: &mut Rng,
    necklace: bool,
) -> Option<Relic> {
    let relic = choose(run, a, rng, necklace, None)?;
    relic.gain(run, a);
    Some(relic)
}

/// Roll a pending row without applying its buff or recording a discovery.
fn choose(
    run: &Run,
    a: &AccountSave,
    rng: &mut Rng,
    necklace: bool,
    exclude: Option<Relic>,
) -> Option<Relic> {
    let free = |r: &Relic| Some(*r) != exclude && !run.bonuses.gear.relics.contains(r);
    let mut pool = Vec::new();
    if necklace {
        pool = run
            .abilities
            .iter()
            .filter(|o| o.level > 0 && run.class.pool.contains(&o.def.key))
            .filter_map(|o| sigil(o.def.key))
            .filter(free)
            .collect();
    }
    if pool.is_empty() {
        pool = (SIGILS.len()..TOTAL).map(Relic).filter(free).collect();
    }
    if pool.is_empty() {
        return None;
    }
    if rng.f32() < 0.60 {
        let unseen: Vec<_> = pool
            .iter()
            .copied()
            .filter(|r| !a.codex_discovered.contains(&r.key()))
            .collect();
        if !unseen.is_empty() {
            pool = unseen;
        }
    }
    Some(pool[rng.index(pool.len())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::{draft, Owned};

    #[test]
    fn first_boss_guarantees_one_learned_class_sigil_in_every_specialization() {
        for (c, class) in data::CLASSES.iter().enumerate() {
            for spec in draft::branches(class.id) {
                let mut a = AccountSave {
                    active_class: c,
                    ..default()
                };
                a.codex_discovered.insert("charm.34034".into());
                let mut r = Run { class, ..default() };
                let learned = data::ability(draft::pool(spec)[0]);
                let foreign = data::ability(data::CLASSES[(c + 1) % 9].start);
                for def in [foreign, learned] {
                    r.abilities.push(Owned {
                        affixes: Default::default(),
                        def,
                        level: 1,
                        cd: 0.,
                    });
                }
                let guaranteed = guaranteed_sigil(&r, &a).unwrap();
                assert_eq!(guaranteed.skill().unwrap().key, learned.key);
                for seed in 1..=32 {
                    let pair = boss_relics(&r, &a, &mut Rng(seed));
                    assert_eq!(pair[0], Some(guaranteed));
                    assert!(pair[1].unwrap().skill().is_none());
                    assert_eq!(a.codex_discovered.len(), 1);
                }
                assert!(guaranteed.collect(&mut r, &mut a));
                assert!(a
                    .codex_discovered
                    .contains(&format!("sigil.{}", learned.key)));
                assert!(r.bonuses.gear.mutations.contains_key(&learned.spell));
                r.bonuses.gear = default();
                assert!(guaranteed_sigil(&r, &a).is_none());
                a.active_class = (c + 1) % 9;
                r.class = &data::CLASSES[a.active_class];
                assert!(guaranteed_sigil(&r, &a).is_none());
            }
        }
    }
}
