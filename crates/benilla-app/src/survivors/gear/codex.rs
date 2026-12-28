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
    Charm(33537, ("Granite Band", "花岗岩指环"), (Armor, 2), (MaxHp, 8)),
    Charm(31908, ("Ruby Coil", "红玉指环"), (CritDamage, 25), (Crit, 6)),
    Charm(31906, ("Band of Tides", "潮汐指环"), (Regen, 2), (Speed, 5)),
    Charm(31905, ("Swift Current", "急流指环"), (Repeat, 10), (Speed, 6)),
    Charm(33534, ("Harvest Seal", "收获徽戒"), (Growth, 20), (Magnet, 20)),
    Charm(32335, ("Sunfire Loop", "日炎之环"), (Elite, 20), (Area, 12)),
    Charm(32657, ("Hunter's Eye", "猎手之眼"), (Crit, 8), (CritDamage, 24)),
    Charm(33728, ("Oakheart", "橡树之心"), (MaxHp, 20), (Regen, 1)),
    Charm(32323, ("Spellweaver", "织法者之戒"), (Haste, 6), (Area, 16)),
    Charm(35429, ("Plague Stone", "瘟疫之石"), (Might, 18), (Armor, 1)),
    Charm(35400, ("Phylactery", "巫妖护符"), (MaxHp, 15), (Haste, 6)),
    Charm(35442, ("Crypt Seal", "地穴封印"), (Area, 22), (Targets, 1)),
    Charm(35361, ("Spider Idol", "蜘蛛神像"), (Speed, 12), (Armor, 2)),
    Charm(35439, ("Frozen Tear", "冰冻之泪"), (Repeat, 9), (Haste, 6)),
    Charm(35445, ("Soul Cage", "灵魂牢笼"), (Magnet, 40), (Might, 10)),
    Charm(32745, ("Blood God Charm", "血神护符"), (Crit, 10), (CritDamage, 18)),
    Charm(19658, ("Gnomish Watch", "侏儒怀表"), (Haste, 10), (Speed, 5)),
    Charm(22911, ("Timekeeper", "时光守望者"), (Haste, 14), (Speed, 6)),
    Charm(33018, ("Azure Globe", "碧蓝宝珠"), (Area, 20), (MaxHp, 10)),
    Charm(28493, ("Orb of Plenty", "丰饶宝珠"), (Luck, 20), (Magnet, 18)),
    Charm(31953, ("Orb of Foresight", "预见宝珠"), (Luck, 25), (Growth, 18)),
    Charm(33547, ("Stone Idol", "岩石神像"), (Armor, 4), (Regen, 1)),
    Charm(36471, ("Sun Idol", "太阳神像"), (Repeat, 12), (Haste, 5)),
    Charm(31604, ("Lion's Pride", "狮王之傲"), (Elite, 25), (MaxHp, 10)),
    Charm(33207, ("Sea Breeze", "海风"), (Speed, 14), (Area, 16)),
    Charm(31899, ("Starry Night", "星夜"), (Crit, 9), (Haste, 5)),
    Charm(32173, ("Dawn Pendant", "黎明坠饰"), (Regen, 2), (Growth, 20)),
    Charm(32333, ("Sunken Treasure", "沉没的宝藏"), (Magnet, 45), (Luck, 15)),
    Charm(34318, ("Winter's Grace", "寒冬恩典"), (Armor, 3), (Speed, 8)),
    Charm(34510, ("Cinder Chain", "烬火之链"), (Might, 21), (Crit, 4)),
    Charm(34034, ("Giant's Heart", "巨人之心"), (MaxHp, 24), (Armor, 2)),
    Charm(32713, ("Jade Charm", "翡翠护符"), (Haste, 8), (Magnet, 28)),
    Charm(32714, ("Storm Choker", "风暴颈环"), (Haste, 7), (Repeat, 12)),
    Charm(32715, ("Redemption", "救赎坠饰"), (MaxHp, 20), (Growth, 14)),
    Charm(32716, ("Wild Wisdom", "荒野智慧"), (Targets, 1), (Area, 24)),
    Charm(34869, ("Mist Walker", "踏雾者"), (Speed, 16), (Magnet, 24)),
    Charm(34871, ("Black Pearl", "黑珍珠"), (CritDamage, 30), (Armor, 2)),
    Charm(34870, ("Ember Spirit", "火灵"), (Elite, 22), (Regen, 2)),
    Charm(34868, ("Dragon's Scale", "龙鳞"), (Armor, 3), (Area, 18)),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) struct Relic(pub(super) usize);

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
        let max = run.stats().max_hp;
        if let Some(c) = self.charm() {
            add(&mut run.bonuses, c.2);
            add(&mut run.bonuses, c.3);
        } else if let Some(d) = self.skill() {
            run.bonuses.gear.mutations.insert(d.spell, SIGILS[self.0].2);
        }
        run.hp += run.stats().max_hp - max;
        run.version += 1;
        true
    }

    /// Acquire or infinitely upgrade a relic from a world chest 3-pick draft (1:1 Azeroth Survivors).
    pub(in crate::survivors) fn upgrade(self, run: &mut Run, factor: f32) -> u8 {
        let first = run.bonuses.gear.relics.insert(self);
        let rank = {
            let entry = run.bonuses.gear.relic_ranks.entry(self).or_insert(0);
            *entry = entry.saturating_add(1);
            *entry
        };
        let max = run.stats().max_hp;
        if let Some(c) = self.charm() {
            add_scaled(&mut run.bonuses, c.2, factor);
            add_scaled(&mut run.bonuses, c.3, factor);
        } else if let Some(d) = self.skill() {
            run.bonuses.gear.mutations.insert(d.spell, SIGILS[self.0].2);
            *run.bonuses
                .enhancements
                .entry(d.key.to_owned())
                .or_default() += if first { 0.12 } else { 0.14 } * factor;
            if rank == 8 {
                *run.bonuses
                    .talents
                    .spell_targets
                    .entry(d.key.to_owned())
                    .or_default() += 1;
            }
        }
        run.hp += (run.stats().max_hp - max).max(0.);
        run.version += 1;
        rank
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

/// Pick 3 distinct relics (class necklaces for learned spells, owned relics to infinitely upgrade,
/// or new rings/trinkets) for a world chest 3-pick draft.
pub(in crate::survivors) fn chest_relic_choices(run: &Run, rng: &mut Rng) -> Vec<Relic> {
    let mut pool: Vec<Relic> = Vec::new();
    // Class sigils matching currently learned spells (can upgrade infinitely).
    for o in &run.abilities {
        if let Some(s) = sigil(o.def.key) {
            if !pool.contains(&s) {
                pool.push(s);
            }
        }
    }
    // Existing owned charms (can upgrade infinitely).
    for r in run.bonuses.gear.relic_list() {
        if r.charm().is_some() && !pool.contains(&r) {
            pool.push(r);
        }
    }
    // New charms (rings, trinkets, general necks) so early chests always offer fresh choices.
    let owned_charms = run
        .bonuses
        .gear
        .relic_list()
        .into_iter()
        .filter(|r| r.charm().is_some())
        .count();
    if owned_charms < 6 || pool.len() < 3 {
        for i in SIGILS.len()..TOTAL {
            let r = Relic(i);
            if !pool.contains(&r) {
                pool.push(r);
            }
        }
    }
    let mut out = Vec::new();
    while out.len() < 3 && !pool.is_empty() {
        out.push(pool.swap_remove(rng.index(pool.len())));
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
