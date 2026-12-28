//! Complete 9-class, 27-tree (7x3 custom grid, 350 nodes) talent catalog matching Azeroth Survivors.
//! Every icon is a verified 1.12.1 Spell.dbc id present in local `wow-data/Data/`.
use super::{Build, Spec};
use crate::survivors::RunBonuses;
use Spec::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum NodeEffect {
    AllDamage(f32),
    SchoolDamage(Spec, f32),
    SpellDamage(&'static [&'static str], f32),
    SpellCooldown(&'static [&'static str], f32),
    SpellArea(&'static [&'static str], f32),
    SpellExtraTargets(&'static [&'static str], u8),
    SpellHpDamage(&'static [&'static str], f32),
    CritChance(f32),
    CritDamage(f32),
    Haste(f32),
    MaxHp(f32),
    DamageReduction(f32),
    RegenFlat(f32),
    RegenPct(f32),
    Leech(f32),
    MoveSpeed(f32),
    Luck(f32),
    DoubleStrike(f32),
    DotDamage(f32),
    DotDuration(f32),
    EliteDamage(f32),
    ExecuteDamage(f32),
    CcDamage(f32),
    PetDamage(f32),
    HealPower(f32),
    ShieldPower(f32),
    Reflect(f32),
    HpBonusDamage(f32),
    DamageAndCrit(f32),
    /// Milestone or special reactive node handled by `effects.rs` via node id.
    Special,
}

#[derive(Clone, Copy)]
pub(super) struct TalentNode {
    pub id: &'static str,
    pub spec: Spec,
    pub row: u8,
    pub col: u8,
    pub max_rank: u8,
    pub prereq: Option<(&'static str, u8)>,
    pub prereq_alt: Option<(&'static str, u8)>,
    pub mutex: Option<&'static str>,
    pub icon: u32,
    pub milestone: bool,
    pub name: (&'static str, &'static str),
    pub desc: (&'static str, &'static str),
    pub effect: NodeEffect,
}

impl TalentNode {
    pub(super) fn apply(&self, b: &mut RunBonuses, ranks: u8) {
        use NodeEffect::*;
        let r = f32::from(ranks);
        match self.effect {
            AllDamage(v) => b.might += v * r,
            SchoolDamage(s, v) => b.talents.empower(s, v * r),
            SpellDamage(keys, v) => {
                for &k in keys {
                    *b.talents.spell_dmg.entry(k.into()).or_default() += v * r;
                }
            }
            SpellCooldown(keys, v) => {
                for &k in keys {
                    *b.talents.spell_cd.entry(k.into()).or_default() += v * r;
                }
            }
            SpellArea(keys, v) => {
                for &k in keys {
                    *b.talents.spell_area.entry(k.into()).or_default() += v * r;
                }
            }
            SpellExtraTargets(keys, n) => {
                for &k in keys {
                    *b.talents.spell_targets.entry(k.into()).or_default() += usize::from(n) * usize::from(ranks);
                }
            }
            SpellHpDamage(keys, v) => {
                for &k in keys {
                    *b.talents.spell_hp_dmg.entry(k.into()).or_default() += v * r;
                }
            }
            CritChance(v) => b.crit += v * r,
            CritDamage(v) => b.combat.crit_bonus += v * r,
            Haste(v) => b.haste += v * r,
            MaxHp(v) => b.max_hp += v * r,
            DamageReduction(v) => b.combat.reduction += v * r,
            RegenFlat(v) => b.regen += v * r,
            RegenPct(v) => b.talents.regen_pct += v * r,
            Leech(v) => b.combat.leech += v * r,
            MoveSpeed(v) => b.speed += v * r,
            Luck(v) => b.luck += v * r,
            DoubleStrike(v) => b.combat.repeat += v * r,
            DotDamage(v) => b.combat.periodic_damage += v * r,
            DotDuration(v) => b.combat.duration += v * r,
            EliteDamage(v) => b.combat.elite_damage += v * r,
            ExecuteDamage(v) => b.talents.execute_bonus += v * r,
            CcDamage(v) => b.talents.cc_bonus += v * r,
            PetDamage(v) => b.combat.summon += v * r,
            HealPower(v) => b.talents.heal_bonus += v * r,
            ShieldPower(v) => b.talents.shield_bonus += v * r,
            Reflect(v) => b.combat.reflect += v * r,
            HpBonusDamage(v) => b.talents.hp_dmg_pct += v * r,
            DamageAndCrit(v) => {
                b.might += v * r;
                b.crit += v * r;
            }
            Special => {}
        }
    }
}

macro_rules! n {
    ($id:literal, $spec:ident, $row:literal, $col:literal, $max:literal, $icon:literal, $en:literal, $zh:literal, $den:literal, $dzh:literal, $eff:expr) => {
        TalentNode {
            id: $id, spec: $spec, row: $row, col: $col, max_rank: $max,
            prereq: None, prereq_alt: None, mutex: None, icon: $icon, milestone: false,
            name: ($en, $zh), desc: ($den, $dzh), effect: $eff,
        }
    };
}
macro_rules! m {
    ($id:literal, $spec:ident, $row:literal, $col:literal, $max:literal, $pre:expr, $icon:literal, $en:literal, $zh:literal, $den:literal, $dzh:literal, $eff:expr) => {
        TalentNode {
            id: $id, spec: $spec, row: $row, col: $col, max_rank: $max,
            prereq: $pre, prereq_alt: None, mutex: None, icon: $icon, milestone: true,
            name: ($en, $zh), desc: ($den, $dzh), effect: $eff,
        }
    };
}
macro_rules! mx {
    ($id:literal, $spec:ident, $row:literal, $col:literal, $max:literal, $pre:expr, $pre_alt:expr, $mutex:expr, $icon:literal, $en:literal, $zh:literal, $den:literal, $dzh:literal, $eff:expr) => {
        TalentNode {
            id: $id, spec: $spec, row: $row, col: $col, max_rank: $max,
            prereq: $pre, prereq_alt: $pre_alt, mutex: $mutex, icon: $icon, milestone: true,
            name: ($en, $zh), desc: ($den, $dzh), effect: $eff,
        }
    };
}

use NodeEffect::*;

#[rustfmt::skip]
pub(super) const ALL: &[TalentNode] = &[
    // ==================== WARRIOR: ARMS (13) ====================
    n!("war_arm_01", Arms, 0, 0, 5, 772, "Trauma", "创伤", "+3% damage per rank to bleeding targets.", "每级对受你持续伤害影响的敌人伤害提高 3%。", DotDamage(0.03)),
    n!("war_arm_02", Arms, 0, 1, 5, 871, "Deflection", "偏斜", "-1% damage taken per rank.", "每级受到的所有伤害降低 1%。", DamageReduction(0.01)),
    n!("war_arm_03", Arms, 1, 0, 3, 772, "Improved Rend", "强化撕裂", "+15% Rend damage per rank.", "每级撕裂造成的伤害提高 15%。", SpellDamage(&["rend"], 0.15)),
    n!("war_arm_04", Arms, 1, 2, 5, 17181, "Tactical Mastery", "战术掌握", "+2% cooldown recovery per rank.", "每级冷却时间恢复速度加快 2%。", Haste(0.02)),
    m!("war_arm_10", Arms, 2, 1, 1, None, 772, "Deep Wounds", "重伤", "Crits bleed targets for 80% of the hit's damage over 6s.", "里程碑。你的暴击使目标流血，在 6 秒内受到相当于该次攻击 80% 的伤害。", Special),
    n!("war_arm_06", Arms, 2, 2, 3, 16890, "Anger Management", "愤怒掌控", "+0.6 HP/s regen per rank.", "每级每秒额外恢复 0.6 点生命值。", RegenFlat(0.6)),
    n!("war_arm_07", Arms, 3, 0, 3, 8532, "Impale", "穿刺", "+10% critical damage per rank.", "每级暴击伤害提高 10%。", CritDamage(0.10)),
    n!("war_arm_08", Arms, 3, 2, 5, 16666, "Two-Handed Spec", "双手武器专精", "+2.5% all damage per rank.", "每级所有伤害提高 2.5%。", AllDamage(0.025)),
    m!("war_arm_20", Arms, 4, 1, 1, Some(("war_arm_10", 1)), 845, "Sweeping Strikes", "横扫攻击", "Cleave, Mortal Strike and Execute cleave 2 nearby foes for 70% damage.", "里程碑。顺劈斩、致死打击和斩杀命中时横扫附近 2 个敌人，造成 70% 伤害。", Special),
    n!("war_arm_11", Arms, 4, 2, 3, 5308, "Improved Execute", "强化斩杀", "+12% Execute & Mortal Strike damage per rank.", "每级斩杀和致死打击造成的伤害提高 12%。", SpellDamage(&["execute", "mortal_strike"], 0.12)),
    n!("war_arm_12", Arms, 5, 0, 5, 12294, "Sword Specialization", "剑专精", "+1.5% double-cast chance per rank.", "每级任何法术有 1.5% 的几率打击两次。", DoubleStrike(0.015)),
    n!("war_arm_13", Arms, 5, 2, 3, 5308, "Weapon Mastery", "武器掌握", "+10% damage per rank to foes below 30% HP.", "每级对生命值低于 30% 的敌人伤害提高 10%。", ExecuteDamage(0.10)),
    m!("war_arm_30", Arms, 6, 1, 1, Some(("war_arm_20", 1)), 12294, "Mortal Wounds", "致死创伤", "Start with Mortal Strike; Mortal Strike/Execute crits reset their CD (max 1/s).", "终极天赋。开局即拥有致死打击；致死打击或斩杀暴击立即刷新冷却（每秒最多 1 次）。", Special),

    // ==================== WARRIOR: FURY (13) ====================
    n!("war_fur_01", Fury, 0, 1, 5, 8532, "Cruelty", "残忍", "+1% critical chance per rank.", "每级暴击几率提高 1%。", CritChance(0.01)),
    n!("war_fur_02", Fury, 0, 2, 5, 6673, "Booming Voice", "震耳嗓音", "+10% Shout area and duration per rank.", "每级怒吼范围扩大 10%，持续时间更长。", SpellArea(&["battle_shout", "demoralizing_shout"], 0.10)),
    n!("war_fur_03", Fury, 1, 0, 5, 2687, "Blood Craze", "嗜血术", "+6% buff/shield effectiveness per rank.", "每级战斗怒吼与增益效果增强 6%。", AllDamage(0.015)),
    n!("war_fur_04", Fury, 1, 2, 3, 6673, "Imp. Battle Shout", "强化战斗怒吼", "-10% Battle Shout cooldown per rank.", "每级战斗怒吼冷却时间缩短 10%。", SpellCooldown(&["battle_shout"], 0.10)),
    m!("war_fur_10", Fury, 2, 1, 1, None, 2687, "Enrage", "暴怒", "Every 7 kills unleashes a free Whirlwind.", "里程碑。每击杀 7 个敌人，就会释放一次免费的旋风斩。", Special),
    n!("war_fur_06", Fury, 2, 2, 3, 845, "Improved Cleave", "强化顺劈斩", "+10% Cleave damage per rank.", "每级顺劈斩造成的伤害提高 10%。", SpellDamage(&["cleave"], 0.10)),
    n!("war_fur_07", Fury, 3, 0, 5, 16666, "Dual Wield Spec", "双武器专精", "+2% all damage per rank.", "每级所有伤害提高 2%。", AllDamage(0.02)),
    n!("war_fur_08", Fury, 3, 2, 3, 1680, "Imp. Whirlwind", "强化旋风斩", "+6% Whirlwind area per rank.", "每级旋风斩的范围扩大 6%。", SpellArea(&["whirlwind"], 0.06)),
    m!("war_fur_20", Fury, 4, 1, 1, Some(("war_fur_10", 1)), 23881, "Flurry", "乱舞", "Whirlwind and Bloodthirst strike twice for +40% immediate damage.", "里程碑。旋风斩和嗜血打击两次：所有被命中的目标立即再受 40% 伤害。", Special),
    n!("war_fur_11", Fury, 4, 2, 3, 23881, "Death Wish", "死亡之愿", "+6% Bloodthirst & Whirlwind damage per rank.", "每级嗜血和旋风斩造成的伤害提高 6%。", SpellDamage(&["bloodthirst", "whirlwind"], 0.06)),
    n!("war_fur_12", Fury, 5, 0, 3, 23881, "Bloodthirst Leech", "血之狂热", "+0.2% leech per rank.", "每级你造成的所有伤害的 0.2% 会治疗你。", Leech(0.002)),
    n!("war_fur_13", Fury, 5, 2, 5, 8532, "Imp. Berserker", "强化狂暴姿态", "+5% critical damage per rank.", "每级暴击伤害提高 5%。", CritDamage(0.05)),
    m!("war_fur_30", Fury, 6, 1, 1, Some(("war_fur_20", 1)), 1680, "Bladestorm", "剑刃风暴", "Start with Whirlwind and cast a free Whirlwind every 3s.", "终极天赋。开局拥有旋风斩，且每 3 秒自动释放一次免费旋风斩。", Special),

    // ==================== WARRIOR: PROTECTION (14) ====================
    n!("war_prt_01", Guard, 0, 0, 5, 871, "Shield Spec", "盾牌专精", "-1.5% damage taken per rank.", "每级受到的所有伤害降低 1.5%。", DamageReduction(0.015)),
    n!("war_prt_02", Guard, 0, 2, 5, 28773, "Anticipation", "预知", "+3% max health per rank.", "每级最大生命值提高 3%。", MaxHp(0.03)),
    n!("war_prt_03", Guard, 1, 0, 3, 6343, "Imp. Thunder Clap", "强化雷霆一击", "Thunder Clap adds +1.5% of your max HP damage per rank.", "每级雷霆一击额外造成相当于你最大生命值 1.5% 的伤害。", SpellHpDamage(&["thunder_clap"], 0.015)),
    n!("war_prt_04", Guard, 1, 2, 5, 16890, "Toughness", "坚韧", "Regenerate 0.2% max HP/s per rank.", "每级每秒恢复最大生命值的 0.2%。", RegenPct(0.002)),
    n!("war_prt_05", Guard, 2, 0, 3, 23922, "Heavy Shield", "厚重之盾", "Shield Slam adds +3.5% of your max HP damage per rank.", "每级盾牌猛击额外造成相当于你最大生命值 3.5% 的伤害。", SpellHpDamage(&["shield_slam"], 0.035)),
    m!("war_prt_10", Guard, 2, 1, 1, None, 6343, "Shockwave", "震荡波", "Shield Slam sends an 8 yd shockwave for 40% damage and stuns.", "里程碑。盾牌猛击发出震荡波：8 码内敌人受到 40% 伤害并昏迷。", Special),
    n!("war_prt_07", Guard, 2, 2, 3, 1160, "Imp. Demo Shout", "强化挫志怒吼", "Demo Shout exposes foes for +5% damage taken per rank.", "每级被挫志怒吼击中的敌人受到的伤害提高 5%。", SpellDamage(&["demoralizing_shout"], 0.15)),
    n!("war_prt_08", Guard, 3, 0, 3, 16320, "Defiance", "挑衅", "+1% damage per 10% damage reduction per rank.", "每级你每拥有 10% 伤害减免，造成的伤害提高 1%。", AllDamage(0.02)),
    n!("war_prt_09", Guard, 3, 2, 3, 23922, "Imp. Shield Slam", "强化盾牌猛击", "+15% Shield Slam damage & faster cooldown per rank.", "每级盾牌猛击伤害提高 15%，冷却加快。", SpellDamage(&["shield_slam"], 0.15)),
    n!("war_prt_11", Guard, 4, 0, 3, 871, "Shield Mastery", "盾牌掌握", "Shield Slam's shield absorbs +4% max HP per rank.", "每级盾牌猛击护盾额外吸收最大生命值的 4%。", ShieldPower(0.04)),
    m!("war_prt_20", Guard, 4, 1, 1, Some(("war_prt_10", 1)), 871, "Fortification", "坚固", "Shield Slam grants a 10% max HP shield (max 30%). +20% damage while shielded.", "里程碑。盾牌猛击生成 10% 最大生命护盾（最高 30%）；护盾存在时伤害提高 20%。", Special),
    n!("war_prt_12", Guard, 5, 0, 1, 871, "Last Stand", "破釜沉舟", "Fatal hit leaves 40% HP + free Shield Slam & 10% shield (90s CD).", "致命一击保留 40% 生命，以免费盾牌猛击和 10% 护盾回击（90 秒冷却）。", Special),
    n!("war_prt_13", Guard, 5, 2, 3, 16320, "Indomitable", "坚不可摧", "Excess DR converts to damage (+1% per 1%).", "超过上限的伤害减免转化为等量伤害加成。", AllDamage(0.02)),
    m!("war_prt_30", Guard, 6, 1, 1, Some(("war_prt_20", 1)), 23922, "Titan", "泰坦", "Start with Shield Slam. Spells add +1.5% max HP; Shield Slam adds 2% target max HP.", "终极天赋。开局拥有盾牌猛击，每个法术附加 1.5% 最大生命伤害，盾牌猛击附加目标 2% 最大生命伤害。", HpBonusDamage(0.015)),

    // ==================== PALADIN: HOLY (13) ====================
    n!("pal_hol_01", Light, 0, 1, 5, 16666, "Divine Strength", "神圣之力", "+1.5% all damage per rank.", "每级所有伤害提高 1.5%。", AllDamage(0.015)),
    n!("pal_hol_02", Light, 0, 2, 5, 16890, "Divine Intellect", "神圣智慧", "+0.4 HP/s regen per rank.", "每级每秒额外恢复 0.4 点生命值。", RegenFlat(0.4)),
    n!("pal_hol_03", Light, 1, 0, 3, 635, "Healing Light", "治疗之光", "+20% Holy Light healing per rank.", "每级圣光术的治疗量提高 20%。", HealPower(0.15)),
    n!("pal_hol_04", Light, 1, 2, 5, 20271, "Imp. Seal of Righteousness", "强化正义圣印", "+6% Judgement & Exorcism damage per rank.", "每级审判和驱邪术造成的伤害提高 6%。", SpellDamage(&["judgement", "exorcism"], 0.06)),
    m!("pal_hol_10", Light, 2, 1, 1, None, 25912, "Divine Favor", "神恩术", "Start with Holy Shock; each bolt chains to 2 more foes for 40% effect.", "里程碑。开局拥有神圣震击，每道光束跳向另外 2 个敌人造成 40% 效果。", Special),
    n!("pal_hol_06", Light, 2, 2, 3, 16320, "Unyielding Faith", "不屈信仰", "-1.2% damage taken per rank.", "每级受到的所有伤害降低 1.2%。", DamageReduction(0.012)),
    n!("pal_hol_07", Light, 3, 0, 5, 8532, "Holy Power", "神圣强化", "+1% critical chance per rank.", "每级暴击几率提高 1%。", CritChance(0.01)),
    n!("pal_hol_08", Light, 3, 2, 3, 25912, "Lasting Judgement", "持久审判", "-8% Holy Shock cooldown per rank.", "每级神圣震击冷却时间缩短 8%。", SpellCooldown(&["holy_shock"], 0.08)),
    m!("pal_hol_20", Light, 4, 1, 1, Some(("pal_hol_10", 1)), 2812, "Daybreak", "破晓", "Holy Shock crits trigger a free Holy Wrath (max once per 3s).", "里程碑。神圣震击暴击在你周围降下免费神圣愤怒（每 3 秒最多 1 次）。", Special),
    n!("pal_hol_11", Light, 4, 2, 5, 2812, "Sanctified Light", "圣洁之光", "+2% Holy spell damage per rank.", "每级神圣法术造成的伤害提高 2%。", SchoolDamage(Light, 0.02)),
    n!("pal_hol_12", Light, 5, 0, 3, 28773, "Holy Guidance", "神圣指引", "+3% max health per rank.", "每级最大生命值提高 3%。", MaxHp(0.03)),
    n!("pal_hol_13", Light, 5, 2, 3, 5395, "Purifying Power", "净化之力", "+8% Holy Wrath & Consecration area per rank.", "每级神圣愤怒和奉献范围扩大 8%。", SpellArea(&["holy_wrath", "consecration"], 0.08)),
    m!("pal_hol_30", Light, 6, 1, 1, Some(("pal_hol_20", 1)), 635, "Gift of Light", "圣光之赐", "Automatically unleash a free Holy Wrath every 14s.", "终极天赋。每 14 秒自动释放一次免费神圣愤怒。", Special),

    // ==================== PALADIN: PROTECTION (14) ====================
    n!("pal_prt_01", Bulwark, 0, 0, 5, 16320, "Imp. Devotion Aura", "强化虔诚光环", "-1% damage taken per rank.", "每级受到的所有伤害降低 1%。", DamageReduction(0.01)),
    n!("pal_prt_02", Bulwark, 0, 2, 5, 28773, "Redoubt", "盾牌壁垒", "+4% max health per rank.", "每级最大生命值提高 4%。", MaxHp(0.04)),
    n!("pal_prt_03", Bulwark, 1, 0, 3, 26573, "Imp. Consecration", "强化奉献", "Consecration ticks add +0.25% max HP damage per rank.", "每级奉献每跳额外造成最大生命值 0.25% 的伤害。", SpellHpDamage(&["consecration"], 0.0025)),
    n!("pal_prt_04", Bulwark, 1, 2, 3, 16890, "Spiritual Attunement", "精神协调", "+0.25% leech per rank.", "每级造成的所有伤害的 0.25% 会治疗你。", Leech(0.0025)),
    n!("pal_prt_05", Bulwark, 2, 0, 3, 853, "Heavy Hammer", "重锤", "Hammer of Justice adds +3% max HP damage per rank.", "每级制裁之锤额外造成最大生命值 3% 的伤害。", SpellHpDamage(&["hammer_of_justice"], 0.03)),
    m!("pal_prt_10", Bulwark, 2, 1, 1, None, 26573, "Hallowed Ground", "神圣之地", "Hammer of Justice drops a free Consecration (max once per 4s).", "里程碑。制裁之锤命中时在脚下免费铺设奉献（每 4 秒最多 1 次）。", Special),
    n!("pal_prt_07", Bulwark, 2, 2, 3, 20271, "Crusader's Judgement", "十字军审判", "Foes in Consecration take +4% damage per rank.", "每级在奉献中燃烧的敌人受到你的伤害提高 4%。", SpellDamage(&["consecration"], 0.10)),
    n!("pal_prt_08", Bulwark, 3, 0, 3, 20925, "Righteous Fury", "正义之怒", "Spells add +0.4% max HP damage per rank.", "每级每个法术额外造成最大生命值 0.4% 的伤害。", HpBonusDamage(0.004)),
    n!("pal_prt_09", Bulwark, 3, 2, 3, 853, "Imp. Hammer of Justice", "强化制裁之锤", "+15% Hammer of Justice damage & faster CD per rank.", "每级制裁之锤伤害提高 15%，冷却加快。", SpellDamage(&["hammer_of_justice"], 0.15)),
    n!("pal_prt_11", Bulwark, 4, 0, 3, 642, "Blessed Body", "神佑之身", "Consecration shield absorbs +3% max HP per rank.", "每级奉献护盾额外吸收最大生命值的 3%。", ShieldPower(0.03)),
    m!("pal_prt_20", Bulwark, 4, 1, 1, Some(("pal_prt_10", 1)), 853, "Ardent Defender", "炽热防御者", "Start with Hammer of Justice. Consecration grants 8% max HP shield (max 30%). +20% damage while shielded.", "里程碑。开局拥有制裁之锤。每次奉献生成 8% 最大生命护盾（最高 30%）；护盾存在时伤害提高 20%。", Special),
    n!("pal_prt_12", Bulwark, 5, 0, 1, 642, "Divine Intervention", "神圣干涉", "Fatal hit leaves 30% HP + free Divine Shield & Consecration (90s CD).", "致命一击保留 30% 生命，并获得免费圣盾术和奉献（90 秒冷却）。", Special),
    n!("pal_prt_13", Bulwark, 5, 2, 3, 20925, "Sacred Duty", "神圣使命", "+5% damage while shielded per rank.", "每级护盾存在时造成的伤害提高 5%。", AllDamage(0.02)),
    m!("pal_prt_30", Bulwark, 6, 1, 1, Some(("pal_prt_20", 1)), 20925, "Hammer of the Righteous", "正义之锤", "+15% HP, +1% max HP spell damage, HoJ +1.5% target max HP, broken shields burst 10 yd.", "终极天赋。最大生命 +15%，法术附加 1% 最大生命伤害，制裁之锤附加目标 1.5% 最大生命，护盾破碎爆发 10 码圣光。", MaxHp(0.15)),

    // ==================== PALADIN: RETRIBUTION (13) ====================
    n!("pal_ret_01", Retribution, 0, 1, 5, 16666, "Imp. Blessing of Might", "强化力量祝福", "+1% all damage per rank.", "每级所有伤害提高 1%。", AllDamage(0.01)),
    n!("pal_ret_02", Retribution, 0, 2, 5, 17181, "Benediction", "祈福", "+1.5% cooldown recovery per rank.", "每级冷却恢复速度加快 1.5%。", Haste(0.015)),
    n!("pal_ret_03", Retribution, 1, 0, 3, 20271, "Imp. Judgement", "强化审判", "-12% Judgement cooldown per rank.", "每级审判冷却时间缩短 12%。", SpellCooldown(&["judgement"], 0.12)),
    n!("pal_ret_04", Retribution, 1, 2, 5, 16320, "Deflection", "偏斜", "-1% damage taken per rank.", "每级受到的所有伤害降低 1%。", DamageReduction(0.01)),
    m!("pal_ret_10", Retribution, 2, 1, 1, None, 20271, "Seal of Command", "命令圣印", "Start with Judgement; Judgement splashes to 2 nearby foes for 60% damage.", "里程碑。开局拥有审判，每次审判溅射附近 2 个敌人造成 60% 效果。", Special),
    n!("pal_ret_06", Retribution, 2, 2, 2, 1044, "Pursuit of Justice", "正义追击", "+4% move speed per rank.", "每级移动速度提高 4%。", MoveSpeed(0.04)),
    n!("pal_ret_07", Retribution, 3, 0, 5, 8532, "Conviction", "定罪", "+1.5% critical chance per rank.", "每级暴击几率提高 1.5%。", CritChance(0.015)),
    n!("pal_ret_08", Retribution, 3, 2, 3, 24275, "Hammer of Justice", "公正之锤", "+10% chance per rank for Hammer of Wrath to strike twice.", "每级愤怒之锤有 10% 几率再次打击目标。", DoubleStrike(0.02)),
    m!("pal_ret_20", Retribution, 4, 1, 1, Some(("pal_ret_10", 1)), 879, "Art of War", "战争艺术", "Crits have a 15% chance to cast a free Exorcism (max 1/s).", "里程碑。暴击有 15% 几率掷出免费驱邪术（每秒最多 1 次）。", Special),
    n!("pal_ret_11", Retribution, 4, 2, 3, 24275, "Sanctity Aura", "圣洁光环", "+3% Holy spell damage per rank.", "每级神圣法术造成的伤害提高 3%。", SchoolDamage(Retribution, 0.03)),
    n!("pal_ret_12", Retribution, 5, 0, 3, 20925, "Eye for an Eye", "以眼还眼", "Reflect 10% melee damage taken per rank.", "每级将敌人近战伤害的 10% 反弹给他们。", Reflect(0.10)),
    n!("pal_ret_13", Retribution, 5, 2, 3, 8532, "Vindication", "辩护", "+4% critical damage per rank.", "每级暴击伤害提高 4%。", CritDamage(0.04)),
    m!("pal_ret_30", Retribution, 6, 1, 1, Some(("pal_ret_20", 1)), 24275, "Divine Storm", "神圣风暴", "Start with Exorcism; Exorcism explodes within 5 yd for 20% damage.", "终极天赋。开局拥有驱邪术，每次驱邪术在目标 5 码内爆发 20% 效果。", Special),

    // ==================== HUNTER: BEAST MASTERY (13) ====================
    n!("hun_bm_01", Beast, 0, 1, 5, 17181, "Imp. Aspect of Hawk", "强化雄鹰守护", "+1.5% cooldown recovery per rank.", "每级冷却恢复速度加快 1.5%。", Haste(0.015)),
    n!("hun_bm_02", Beast, 0, 2, 5, 28773, "Endurance Training", "耐久训练", "+3% max health per rank.", "每级最大生命值提高 3%。", MaxHp(0.03)),
    n!("hun_bm_03", Beast, 1, 0, 5, 16320, "Imp. Aspect of Monkey", "强化灵猴守护", "-1% damage taken per rank.", "每级受到的所有伤害降低 1%。", DamageReduction(0.01)),
    n!("hun_bm_04", Beast, 1, 2, 2, 5118, "Pathfinding", "寻路", "+4% move speed per rank.", "每级移动速度提高 4%。", MoveSpeed(0.04)),
    m!("hun_bm_10", Beast, 2, 1, 1, None, 19577, "Tame Beast", "驯服野兽", "A wolf fights beside you and bites your targets.", "里程碑。一只狼在你身边作战，撕咬你射击的目标。", Special),
    n!("hun_bm_06", Beast, 2, 2, 5, 19577, "Unleashed Fury", "狂怒释放", "+20% pet damage per rank.", "每级宠物造成的伤害提高 20%。", PetDamage(0.20)),
    n!("hun_bm_07", Beast, 3, 0, 5, 8532, "Ferocity", "凶暴", "+1% crit chance for you & pets per rank.", "每级你和宠物的暴击几率提高 1%。", CritChance(0.01)),
    n!("hun_bm_08", Beast, 3, 2, 2, 16890, "Spirit Bond", "灵魂联结", "+0.8 HP/s regen per rank.", "每级每秒额外恢复 0.8 点生命值。", RegenFlat(0.8)),
    m!("hun_bm_20", Beast, 4, 1, 1, Some(("hun_bm_10", 1)), 2643, "Frenzy", "狂乱", "Pet bites have a 75% chance to trigger a free Multi-Shot.", "里程碑。宠物撕咬有 75% 几率触发一次免费的多重射击。", Special),
    n!("hun_bm_11", Beast, 4, 2, 3, 19577, "Beast Training", "野兽训练", "+20% pet damage per rank.", "每级宠物造成的伤害提高 20%。", PetDamage(0.20)),
    n!("hun_bm_12", Beast, 5, 0, 3, 75, "Intimidation", "胁迫", "+6% Auto Shot & Multi-Shot damage per rank.", "每级自动射击和多重射击伤害提高 6%。", SpellDamage(&["auto_shot", "multi_shot"], 0.06)),
    n!("hun_bm_13", Beast, 5, 2, 3, 16666, "Ferocious Inspiration", "凶猛灵感", "+3% all damage per rank.", "每级所有伤害提高 3%。", AllDamage(0.03)),
    m!("hun_bm_30", Beast, 6, 1, 1, Some(("hun_bm_20", 1)), 5118, "Bestial Wrath", "狂野怒火", "A raptor joins your wolf; pet bites cleave 2 nearby foes for 100% damage.", "终极天赋。迅猛龙加入你的狼，宠物撕咬撕裂附近 2 个敌人造成 100% 伤害。", Special),

    // ==================== HUNTER: MARKSMANSHIP (13) ====================
    n!("hun_mm_01", Marksman, 0, 1, 5, 8532, "Lethal Shots", "致命射击", "+1% critical chance per rank.", "每级暴击几率提高 1%。", CritChance(0.01)),
    n!("hun_mm_02", Marksman, 0, 2, 5, 17181, "Efficiency", "效率", "+1.5% cooldown recovery per rank.", "每级冷却恢复速度加快 1.5%。", Haste(0.015)),
    n!("hun_mm_03", Marksman, 1, 0, 5, 3044, "Imp. Arcane Shot", "强化奥术射击", "-6% Arcane Shot cooldown per rank.", "每级奥术射击冷却缩短 6%。", SpellCooldown(&["arcane_shot"], 0.06)),
    n!("hun_mm_04", Marksman, 1, 2, 5, 1978, "Imp. Serpent Sting", "强化毒蛇钉刺", "+8% Serpent Sting damage per rank.", "每级毒蛇钉刺伤害提高 8%。", SpellDamage(&["serpent_sting"], 0.08)),
    m!("hun_mm_10", Marksman, 2, 1, 1, None, 75, "Piercing Shots", "穿刺射击", "Auto Shot pierces to strike 1 enemy behind the target for 80% damage.", "里程碑。自动射击穿透打击目标后方 1 个敌人，造成 80% 效果。", Special),
    n!("hun_mm_06", Marksman, 2, 2, 5, 8532, "Mortal Shots", "致死射击", "+6% critical damage per rank.", "每级暴击伤害提高 6%。", CritDamage(0.06)),
    n!("hun_mm_07", Marksman, 3, 0, 5, 16666, "Ranged Weapon Spec", "远程武器专精", "+1.5% all damage per rank.", "每级所有伤害提高 1.5%。", AllDamage(0.015)),
    n!("hun_mm_08", Marksman, 3, 2, 2, 2643, "Imp. Multi-Shot", "强化多重射击", "+1 Multi-Shot target per rank.", "每级多重射击额外射击 1 个目标。", SpellExtraTargets(&["multi_shot"], 1)),
    m!("hun_mm_20", Marksman, 4, 1, 1, Some(("hun_mm_10", 1)), 3044, "Rapid Fire", "急速射击", "Every 6 shots triggers a free Aimed Shot (max 2/s).", "里程碑。每射击 6 次触发一次免费瞄准射击（每秒最多 2 次）。", Special),
    n!("hun_mm_11", Marksman, 4, 2, 3, 1510, "Barrage", "弹幕", "+8% Multi-Shot & Volley damage per rank.", "每级多重射击和乱射伤害提高 8%。", SpellDamage(&["multi_shot", "volley"], 0.08)),
    n!("hun_mm_12", Marksman, 5, 0, 3, 1130, "Hawk Eye", "鹰眼", "+5% damage to elites & bosses per rank.", "每级对精英和首领造成的伤害提高 5%。", EliteDamage(0.05)),
    n!("hun_mm_13", Marksman, 5, 2, 3, 5116, "Scatter Shot", "驱散射击", "-7% Concussive & Aimed Shot CD per rank.", "每级震荡射击和瞄准射击冷却缩短 7%。", SpellCooldown(&["concussive_shot", "aimed_shot"], 0.07)),
    m!("hun_mm_30", Marksman, 6, 1, 1, Some(("hun_mm_20", 1)), 19434, "Kill Shot", "杀戮射击", "Start with Aimed Shot (-15% CD); crits reset its CD (max once per 2s).", "终极天赋。开局拥有瞄准射击（冷却缩短 15%），暴击立即刷新冷却（每 2 秒最多 1 次）。", SpellCooldown(&["aimed_shot"], 0.15)),

    // ==================== HUNTER: SURVIVAL (13) ====================
    n!("hun_sv_01", Survival, 0, 1, 5, 1130, "Monster Slaying", "怪物杀手", "+3% damage to elites & bosses per rank.", "每级对精英和首领造成的伤害提高 3%。", EliteDamage(0.03)),
    n!("hun_sv_02", Survival, 0, 2, 5, 16320, "Deflection", "偏斜", "-1% damage taken per rank.", "每级受到的所有伤害降低 1%。", DamageReduction(0.01)),
    n!("hun_sv_03", Survival, 1, 0, 3, 13809, "Clever Traps", "陷阱专精", "+10% trap radius per rank.", "每级陷阱覆盖范围扩大 10%。", SpellArea(&["frost_trap", "immolation_trap"], 0.10)),
    n!("hun_sv_04", Survival, 1, 2, 5, 28773, "Survivalist", "生存专家", "+2% max health per rank.", "每级最大生命值提高 2%。", MaxHp(0.02)),
    m!("hun_sv_10", Survival, 2, 1, 1, None, 13809, "Entrapment", "诱捕", "Trap hits have a 50% chance to root enemies for 2s.", "里程碑。陷阱每次命中有 50% 几率使敌人定身 2 秒。", Special),
    n!("hun_sv_06", Survival, 2, 2, 3, 8532, "Savage Strikes", "野蛮打击", "+1.2% critical chance per rank.", "每级暴击几率提高 1.2%。", CritChance(0.012)),
    n!("hun_sv_07", Survival, 3, 0, 3, 13795, "Trap Mastery", "陷阱掌握", "-8% trap cooldown per rank.", "每级陷阱冷却时间缩短 8%。", SpellCooldown(&["frost_trap", "immolation_trap"], 0.08)),
    n!("hun_sv_08", Survival, 3, 2, 3, 31255, "Surefooted", "稳固", "+3% move speed per rank.", "每级移动速度提高 3%。", MoveSpeed(0.03)),
    m!("hun_sv_20", Survival, 4, 1, 1, Some(("hun_sv_10", 1)), 13795, "Explosive Ammo", "爆炸弹药", "Foes killed by Auto/Multi-Shot explode within 6 yd for 20% max HP.", "里程碑。被自动射击或多重射击击杀的敌人爆炸，对 6 码内造成 20% 最大生命伤害。", Special),
    n!("hun_sv_11", Survival, 4, 2, 3, 13795, "Killer Instinct", "杀戮本能", "+8% Fire trap damage per rank.", "每级火焰法术造成的伤害提高 8%。", SpellDamage(&["immolation_trap"], 0.08)),
    n!("hun_sv_12", Survival, 5, 0, 5, 16666, "Lightning Reflexes", "闪电反射", "+2% all damage per rank.", "每级所有伤害提高 2%。", AllDamage(0.02)),
    n!("hun_sv_13", Survival, 5, 2, 2, 13795, "Counterattack", "反击", "15% chance per rank on melee hit taken to drop a free Immolation Trap.", "每级受近战攻击时有 15% 几率触发免费献祭陷阱。", Special),
    m!("hun_sv_30", Survival, 6, 1, 1, Some(("hun_sv_20", 1)), 1978, "Wyvern Sting", "翼龙钉刺", "Start with Frost Trap and auto-drop an Immolation Trap every 5s.", "终极天赋。开局拥有冰霜陷阱，每 5 秒自动在脚下布置献祭陷阱。", Special),

    // ==================== ROGUE: ASSASSINATION (13) ====================
    n!("rog_ass_01", Assassin, 0, 1, 5, 2098, "Imp. Eviscerate", "强化剔骨", "+8% Eviscerate damage per rank.", "每级剔骨造成的伤害提高 8%。", SpellDamage(&["eviscerate"], 0.08)),
    n!("rog_ass_02", Assassin, 0, 2, 5, 8532, "Malice", "恶意", "+1% critical chance per rank.", "每级暴击几率提高 1%。", CritChance(0.01)),
    n!("rog_ass_03", Assassin, 1, 0, 3, 2098, "Ruthlessness", "无情", "+10% damage per rank to foes below 30% HP.", "每级对生命值低于 30% 的敌人伤害提高 10%。", ExecuteDamage(0.10)),
    n!("rog_ass_04", Assassin, 1, 2, 5, 14177, "Murder", "谋杀", "+4% damage to elites & bosses per rank.", "每级对精英和首领伤害提高 4%。", EliteDamage(0.04)),
    m!("rog_ass_10", Assassin, 2, 1, 1, None, 2818, "Deadly Poison", "致命毒药", "Every strike poisons targets for 40% damage over 6s.", "里程碑。每次挥砍和打击附加致命毒药，6 秒内造成 40% 伤害。", Special),
    n!("rog_ass_06", Assassin, 2, 2, 5, 8532, "Lethality", "致命偷袭", "+8% critical damage per rank.", "每级暴击伤害提高 8%。", CritDamage(0.08)),
    n!("rog_ass_07", Assassin, 3, 0, 5, 1943, "Imp. Poisons", "强化毒药", "+10% Rupture damage per rank.", "每级割裂造成的伤害提高 10%。", SpellDamage(&["rupture"], 0.10)),
    n!("rog_ass_08", Assassin, 3, 2, 5, 2818, "Vile Poisons", "恶性毒药", "+10% DoT damage per rank.", "每级持续伤害效果造成的伤害提高 10%。", DotDamage(0.10)),
    m!("rog_ass_20", Assassin, 4, 1, 1, Some(("rog_ass_10", 1)), 2098, "Mutilate", "毁伤", "Sinister Strike & Backstab strike with both blades for +50% damage.", "里程碑。邪恶攻击和背刺双刃打击，目标立即再受 50% 伤害。", Special),
    n!("rog_ass_11", Assassin, 4, 2, 3, 14177, "Seal Fate", "封印命运", "+3% double-cast chance per rank.", "每级任何法术有 3% 几率打击两次。", DoubleStrike(0.03)),
    n!("rog_ass_12", Assassin, 5, 0, 3, 16890, "Vigor", "精力", "+0.6 HP/s regen per rank.", "每级每秒额外恢复 0.6 点生命值。", RegenFlat(0.6)),
    n!("rog_ass_13", Assassin, 5, 2, 3, 16666, "Cold Blood", "冷酷攻击", "+4% all damage per rank.", "每级所有伤害提高 4%。", AllDamage(0.04)),
    m!("rog_ass_30", Assassin, 6, 1, 1, Some(("rog_ass_20", 1)), 1943, "Venom Bloom", "剧毒绽放", "Poisoned or bleeding foes explode on death within 7 yd for 15% max HP.", "终极天赋。中毒或流血而死的敌人化作毒云爆发，对 7 码内造成 15% 最大生命伤害。", Special),

    // ==================== ROGUE: COMBAT (13) ====================
    n!("rog_cmb_01", Combat, 0, 1, 5, 8532, "Precision", "精确", "+1% critical chance per rank.", "每级暴击几率提高 1%。", CritChance(0.01)),
    n!("rog_cmb_02", Combat, 0, 2, 5, 16320, "Lightning Reflexes", "闪电反射", "-1% damage taken per rank.", "每级受到的所有伤害降低 1%。", DamageReduction(0.01)),
    n!("rog_cmb_03", Combat, 1, 0, 3, 1752, "Imp. Sinister Strike", "强化邪恶攻击", "+10% Sinister Strike damage per rank.", "每级邪恶攻击伤害提高 10%。", SpellDamage(&["sinister_strike"], 0.10)),
    n!("rog_cmb_04", Combat, 1, 2, 5, 17181, "Endurance", "耐久", "+1.5% cooldown recovery per rank.", "每级冷却恢复速度加快 1.5%。", Haste(0.015)),
    m!("rog_cmb_10", Combat, 2, 1, 1, None, 13877, "Blade Flurry", "剑刃乱舞", "Sinister Strike & Eviscerate cleave 2 nearby foes for 25% damage.", "里程碑。邪恶攻击和剔骨命中时溅射附近 2 个敌人 25% 伤害。", Special),
    n!("rog_cmb_06", Combat, 2, 2, 5, 16666, "Dual Wield Spec", "双武器专精", "+2% all damage per rank.", "每级所有伤害提高 2%。", AllDamage(0.02)),
    n!("rog_cmb_07", Combat, 3, 0, 5, 13877, "Sword Spec", "剑专精", "+1.2% double-cast chance per rank.", "每级任何法术有 1.2% 几率打击两次。", DoubleStrike(0.012)),
    n!("rog_cmb_08", Combat, 3, 2, 3, 16666, "Weapon Expertise", "武器专家", "+3% all damage per rank.", "每级所有伤害提高 3%。", AllDamage(0.03)),
    m!("rog_cmb_20", Combat, 4, 1, 1, Some(("rog_cmb_10", 1)), 13750, "Adrenaline Rush", "冲动", "Every 20 kills triggers free Adrenaline Rush (+60% haste for 11s).", "里程碑。每击杀 20 个敌人触发免费冲动，11 秒内冷却恢复速度加快 60%。", Special),
    n!("rog_cmb_11", Combat, 4, 2, 3, 1752, "Aggression", "侵略", "+4% Sinister Strike & Eviscerate damage per rank.", "每级邪恶攻击和剔骨伤害提高 4%。", SpellDamage(&["sinister_strike", "eviscerate"], 0.04)),
    n!("rog_cmb_12", Combat, 5, 0, 3, 5171, "Imp. Slice and Dice", "强化切割", "+15% Slice & Adrenaline duration per rank.", "每级切割和冲动的持续时间延长 15%。", DotDuration(0.08)),
    n!("rog_cmb_13", Combat, 5, 2, 2, 14278, "Riposte", "还击", "12% chance per rank on melee hit taken to strike back with Ghostly Strike.", "每级受近战攻击时有 12% 几率以免费鬼魅攻击回击。", Special),
    m!("rog_cmb_30", Combat, 6, 1, 1, Some(("rog_cmb_20", 1)), 1752, "Killing Spree", "杀戮盛筵", "Sinister Strike hits +1 target and casts for free every 3s.", "终极天赋。邪恶攻击额外命中 1 个敌人，且每 3 秒免费释放一次邪恶攻击。", SpellExtraTargets(&["sinister_strike"], 1)),

    // ==================== ROGUE: SUBTLETY (13) ====================
    n!("rog_sub_01", Subtlety, 0, 1, 5, 2983, "Master of Deception", "欺诈高手", "+1.5% move speed per rank.", "每级移动速度提高 1.5%。", MoveSpeed(0.015)),
    n!("rog_sub_02", Subtlety, 0, 2, 5, 53, "Opportunity", "伺机而动", "+5% Backstab damage per rank.", "每级背刺造成的伤害提高 5%。", SpellDamage(&["backstab"], 0.05)),
    n!("rog_sub_03", Subtlety, 1, 0, 3, 16320, "Elusiveness", "飘忽不定", "-1.2% damage taken per rank.", "每级受到的所有伤害降低 1.2%。", DamageReduction(0.012)),
    n!("rog_sub_04", Subtlety, 1, 2, 5, 15231, "Initiative", "先发制人", "+6% luck per rank.", "每级幸运提高 6%。", Luck(0.06)),
    m!("rog_sub_10", Subtlety, 2, 1, 1, None, 1856, "Cheat Death", "欺诈死亡", "Fatal hit leaves 25% HP + 3s immunity (150s CD).", "里程碑。致命一击保留 25% 生命并免疫 3 秒（2.5 分钟冷却）。", Special),
    n!("rog_sub_06", Subtlety, 2, 2, 3, 8532, "Imp. Ambush", "强化伏击", "+8% critical damage per rank.", "每级暴击伤害提高 8%。", CritDamage(0.08)),
    n!("rog_sub_07", Subtlety, 3, 0, 3, 1943, "Serrated Blades", "锯齿利刃", "+6% DoT damage per rank.", "每级持续伤害效果伤害提高 6%。", DotDamage(0.06)),
    n!("rog_sub_08", Subtlety, 3, 2, 3, 408, "Dirty Deeds", "伏击", "-8% Kidney Shot & Gouge cooldown per rank.", "每级肾击和凿击冷却缩短 8%。", SpellCooldown(&["kidney_shot", "gouge"], 0.08)),
    m!("rog_sub_20", Subtlety, 4, 1, 1, Some(("rog_sub_10", 1)), 1776, "Preparation", "伺机待发", "Cast a free Gouge every 6s stunning nearby foes.", "里程碑。每 6 秒一次免费凿击，击晕周围敌人。", Special),
    n!("rog_sub_11", Subtlety, 4, 2, 3, 1776, "Dirty Tricks", "卑劣手段", "+8% damage per rank to stunned/rooted/slowed/feared foes.", "每级对受控敌人伤害提高 8%。", CcDamage(0.08)),
    n!("rog_sub_12", Subtlety, 5, 0, 5, 16666, "Deadliness", "致命", "+2% all damage per rank.", "每级所有伤害提高 2%。", AllDamage(0.02)),
    n!("rog_sub_13", Subtlety, 5, 2, 2, 28773, "Heightened Senses", "敏锐感官", "+4% max health per rank.", "每级最大生命值提高 4%。", MaxHp(0.04)),
    m!("rog_sub_30", Subtlety, 6, 1, 1, Some(("rog_sub_20", 1)), 53, "Shadow Dance", "暗影之舞", "Start with Backstab; Backstab & Eviscerate splash 20% within 5 yd.", "终极天赋。开局拥有背刺；背刺和剔骨溅射 5 码内敌人 20% 伤害。", Special),

    // ==================== PRIEST: DISCIPLINE (13) ====================
    n!("pri_dis_01", Discipline, 0, 1, 5, 16320, "Unbreakable Will", "坚定意志", "-0.8% damage taken per rank.", "每级受到的所有伤害降低 0.8%。", DamageReduction(0.008)),
    n!("pri_dis_02", Discipline, 0, 2, 5, 585, "Wand Specialization", "魔杖专精", "+4% Smite damage per rank.", "每级惩击造成的伤害提高 4%。", SpellDamage(&["smite"], 0.04)),
    n!("pri_dis_03", Discipline, 1, 0, 3, 17, "Imp. PW: Shield", "强化真言术：盾", "+20% Power Word: Shield absorb per rank.", "每级真言术：盾吸收量提高 20%。", ShieldPower(0.20)),
    n!("pri_dis_04", Discipline, 1, 2, 5, 28773, "Martyrdom", "殉难", "+1.5% max health per rank.", "每级最大生命值提高 1.5%。", MaxHp(0.015)),
    m!("pri_dis_10", Discipline, 2, 1, 1, None, 17, "Divine Aegis", "神圣庇护", "Start with PW: Shield; broken shield bursts 10% absorb within 10 yd.", "里程碑。开局拥有真言术：盾；护盾破碎爆发吸收量 10% 打击 10 码内敌人。", Special),
    n!("pri_dis_06", Discipline, 2, 2, 5, 17181, "Mental Agility", "精神敏锐", "+1.5% cooldown recovery per rank.", "每级冷却恢复速度加快 1.5%。", Haste(0.015)),
    n!("pri_dis_07", Discipline, 3, 0, 3, 16890, "Meditation", "冥想", "+0.4 HP/s regen per rank.", "每级每秒额外恢复 0.4 点生命值。", RegenFlat(0.4)),
    n!("pri_dis_08", Discipline, 3, 2, 5, 16666, "Force of Will", "心灵之力", "+2% all damage per rank.", "每级所有伤害提高 2%。", AllDamage(0.02)),
    m!("pri_dis_20", Discipline, 4, 1, 1, Some(("pri_dis_10", 1)), 586, "Rapture", "全神贯注", "Broken PW: Shield immediately re-applies (max once per 15s).", "里程碑。破碎的真言术：盾立即重新施加（每 15 秒最多 1 次）。", Special),
    n!("pri_dis_11", Discipline, 4, 2, 5, 8532, "Power of Will", "意志之力", "+0.8% critical chance per rank.", "每级暴击几率提高 0.8%。", CritChance(0.008)),
    n!("pri_dis_12", Discipline, 5, 0, 3, 15231, "Silent Resolve", "无声消退", "+8% luck per rank.", "每级幸运提高 8%。", Luck(0.08)),
    n!("pri_dis_13", Discipline, 5, 2, 3, 17, "Imp. Inner Fire", "强化心灵之火", "-10% PW: Shield cooldown per rank.", "每级真言术：盾冷却缩短 10%。", SpellCooldown(&["power_word_shield"], 0.10)),
    m!("pri_dis_30", Discipline, 6, 1, 1, Some(("pri_dis_20", 1)), 585, "Penance", "苦修", "Fire a free 3-bolt Penance every 3s at the nearest enemy.", "终极天赋。约每 3 秒免费释放苦修，向最近敌人射出三道圣光。", Special),

    // ==================== PRIEST: HOLY (13) ====================
    n!("pri_hol_01", Holy, 0, 1, 5, 8532, "Holy Specialization", "神圣专精", "+0.8% critical chance per rank.", "每级暴击几率提高 0.8%。", CritChance(0.008)),
    n!("pri_hol_02", Holy, 0, 2, 5, 139, "Imp. Renew", "强化恢复", "+10% Renew healing per rank.", "每级恢复治疗量提高 10%。", HealPower(0.08)),
    n!("pri_hol_03", Holy, 1, 0, 5, 585, "Divine Fury", "神圣之怒", "-3% Smite & Holy Fire cooldown per rank.", "每级惩击和神圣之火冷却缩短 3%。", SpellCooldown(&["smite", "holy_fire"], 0.03)),
    n!("pri_hol_04", Holy, 1, 2, 3, 15237, "Holy Reach", "神圣延伸", "+10% Holy Nova area per rank.", "每级神圣新星范围扩大 10%。", SpellArea(&["holy_nova"], 0.10)),
    m!("pri_hol_10", Holy, 2, 1, 1, None, 15237, "Radiance", "光辉", "Automatically cast a free Holy Nova every 24s.", "里程碑。每 24 秒自动释放一次免费神圣新星。", Special),
    n!("pri_hol_06", Holy, 2, 2, 3, 139, "Inspiration", "启发", "Holy crits heal 0.2% max HP per rank (max 1/s).", "每级神圣暴击为你恢复 0.2% 最大生命（每秒最多 1 次）。", Leech(0.002)),
    n!("pri_hol_07", Holy, 3, 0, 3, 14914, "Searing Light", "灼热之光", "+5% Smite & Holy Fire damage per rank.", "每级惩击和神圣之火伤害提高 5%。", SpellDamage(&["smite", "holy_fire"], 0.05)),
    n!("pri_hol_08", Holy, 3, 2, 5, 16666, "Spiritual Guidance", "精神指引", "+1.5% all damage per rank.", "每级所有伤害提高 1.5%。", AllDamage(0.015)),
    m!("pri_hol_20", Holy, 4, 1, 1, Some(("pri_hol_10", 1)), 14914, "Purifying Fire", "净化之焰", "Smite & Holy Fire crits burn targets for 30% damage over 6s.", "里程碑。惩击和神圣之火暴击点燃目标，6 秒内造成 30% 伤害。", Special),
    n!("pri_hol_11", Holy, 4, 2, 3, 139, "Spiritual Healing", "精神治疗", "+12% healing & shield power per rank.", "每级治疗和护盾效果提高 12%。", HealPower(0.12)),
    n!("pri_hol_12", Holy, 5, 0, 3, 28773, "Blessed Recovery", "神佑复苏", "+2% max health per rank.", "每级最大生命值提高 2%。", MaxHp(0.02)),
    n!("pri_hol_13", Holy, 5, 2, 3, 585, "Holy Focus", "神圣专注", "+2% Holy spell damage per rank.", "每级神圣法术伤害提高 2%。", SchoolDamage(Holy, 0.02)),
    m!("pri_hol_30", Holy, 6, 1, 1, Some(("pri_hol_20", 1)), 724, "Chastise", "惩戒", "Smite hits +1 enemy and Smite crits trigger a free Holy Nova.", "终极天赋。惩击额外命中 1 个敌人，每次惩击暴击触发免费神圣新星。", SpellExtraTargets(&["smite"], 1)),

    // ==================== PRIEST: SHADOW (13) ====================
    n!("pri_sha_01", Shadow, 0, 1, 5, 16890, "Spirit Tap", "精神分流", "Heal 0.5 HP on kill per rank.", "每级每次击杀为你恢复 0.5 点生命值。", RegenFlat(0.4)),
    n!("pri_sha_02", Shadow, 0, 2, 5, 8122, "Blackout", "昏阙", "+2% chance per rank for Shadow spells to stun 1.5s.", "每级暗影法术有 2% 几率使目标昏迷 1.5 秒。", Special),
    n!("pri_sha_03", Shadow, 1, 0, 2, 589, "Imp. SW: Pain", "强化暗言术：痛", "+15% SW: Pain duration per rank.", "每级暗言术：痛持续时间延长 15%。", DotDuration(0.10)),
    n!("pri_sha_04", Shadow, 1, 2, 5, 8532, "Shadow Focus", "暗影集中", "+1% critical chance per rank.", "每级暴击几率提高 1%。", CritChance(0.01)),
    m!("pri_sha_10", Shadow, 2, 1, 1, None, 8092, "Shadow Weaving", "暗影之波", "Shadow spells deal bonus 0.5% target max HP damage.", "里程碑。暗影法术对目标额外造成其最大生命值 0.5% 的伤害。", Special),
    n!("pri_sha_06", Shadow, 2, 2, 5, 8092, "Imp. Mind Blast", "强化心灵震爆", "-6% Mind Blast CD & +6% damage per rank.", "每级心灵震爆冷却缩短 6%，伤害提高 6%。", SpellDamage(&["mind_blast"], 0.06)),
    n!("pri_sha_07", Shadow, 3, 0, 5, 15473, "Darkness", "黑暗", "+2% Shadow spell damage per rank.", "每级暗影法术伤害提高 2%。", SchoolDamage(Shadow, 0.02)),
    n!("pri_sha_08", Shadow, 3, 2, 2, 8122, "Imp. Psychic Scream", "强化心灵尖啸", "-12% Psychic Scream CD per rank.", "每级心灵尖啸冷却缩短 12%。", SpellCooldown(&["psychic_scream"], 0.12)),
    m!("pri_sha_20", Shadow, 4, 1, 1, Some(("pri_sha_10", 1)), 589, "Shadowy Apparitions", "暗影幻灵", "Start with SW: Pain; each tick has 4% chance to launch free Mind Blast (max 2/s).", "里程碑。开局拥有暗言术：痛，每跳有 4% 几率发射免费心灵震爆（每秒最多 2 次）。", Special),
    n!("pri_sha_11", Shadow, 4, 2, 3, 15407, "Shadow Reach", "暗影延伸", "+10% Mind Flay area per rank.", "每级精神鞭笞范围扩大 10%。", SpellArea(&["mind_flay"], 0.10)),
    n!("pri_sha_12", Shadow, 5, 0, 3, 2944, "Shadow Power", "暗影能量", "+6% DoT damage per rank.", "每级持续伤害效果伤害提高 6%。", DotDamage(0.06)),
    n!("pri_sha_13", Shadow, 5, 2, 3, 15286, "Imp. Vampiric Embrace", "强化吸血鬼的拥抱", "+0.5% leech per rank.", "每级你造成的所有伤害的 0.5% 会治疗你。", Leech(0.005)),
    m!("pri_sha_30", Shadow, 6, 1, 1, Some(("pri_sha_20", 1)), 15473, "Shadowform", "暗影形态", "Permanent Shadowform; Pain victims explode on death (6 yd, 4% max HP) and spread Pain.", "终极天赋。常驻暗影形态，带痛敌人死亡爆炸 6 码造成 4% 最大生命伤害并传染痛。", Special),

    // ==================== SHAMAN: ELEMENTAL (13) ====================
    n!("sha_ele_01", Elemental, 0, 1, 5, 17181, "Convection", "对流", "+1.5% cooldown recovery per rank.", "每级冷却恢复速度加快 1.5%。", Haste(0.015)),
    n!("sha_ele_02", Elemental, 0, 2, 5, 16666, "Concussion", "震荡", "+4% all damage per rank.", "每级所有伤害提高 4%。", AllDamage(0.04)),
    n!("sha_ele_03", Elemental, 1, 0, 3, 16320, "Elemental Warding", "元素防护", "-2% damage taken per rank.", "每级受到的所有伤害降低 2%。", DamageReduction(0.02)),
    n!("sha_ele_04", Elemental, 1, 2, 3, 8050, "Call of Flame", "火焰召唤", "+10% Fire Nova/Magma/Flame Shock damage per rank.", "每级火焰新星、熔岩图腾和烈焰震击伤害提高 10%。", SpellDamage(&["fire_nova_totem", "magma_totem", "flame_shock"], 0.10)),
    m!("sha_ele_10", Elemental, 2, 1, 1, None, 403, "Lightning Overload", "闪电超载", "Lightning Bolt & Chain Lightning have 40% chance to strike again.", "里程碑。闪电箭和闪电链有 40% 几率免费再打击一次。", Special),
    n!("sha_ele_06", Elemental, 2, 2, 5, 8042, "Reverberation", "回响", "-6% Shock cooldown per rank.", "每级震击冷却时间缩短 6%。", SpellCooldown(&["earth_shock", "flame_shock", "frost_shock"], 0.06)),
    n!("sha_ele_07", Elemental, 3, 0, 5, 8532, "Call of Thunder", "雷霆召唤", "+2% critical chance per rank.", "每级暴击几率提高 2%。", CritChance(0.02)),
    n!("sha_ele_08", Elemental, 3, 2, 2, 8190, "Imp. Fire Totems", "强化火焰图腾", "-10% Searing & Magma Totem CD per rank.", "每级灼热图腾和熔岩图腾冷却缩短 10%。", SpellCooldown(&["searing_totem", "magma_totem"], 0.10)),
    m!("sha_ele_20", Elemental, 4, 1, 1, Some(("sha_ele_10", 1)), 421, "Elemental Fury", "元素之怒", "Chain Lightning jumps to 3 more foes with no decay.", "里程碑。闪电链额外跳跃 3 个敌人，且每次跳跃不衰减。", SpellExtraTargets(&["chain_lightning"], 3)),
    n!("sha_ele_11", Elemental, 4, 2, 5, 403, "Lightning Mastery", "闪电掌握", "+7% Nature spell damage per rank.", "每级自然法术伤害提高 7%。", SchoolDamage(Elemental, 0.07)),
    n!("sha_ele_12", Elemental, 5, 0, 2, 5395, "Storm Reach", "风暴延伸", "+20% Chain Lightning jump radius per rank.", "每级闪电链跳跃距离增加 20%。", SpellArea(&["chain_lightning"], 0.20)),
    n!("sha_ele_13", Elemental, 5, 2, 3, 8532, "Elemental Devastation", "元素毁灭", "+12% critical damage per rank.", "每级暴击伤害提高 12%。", CritDamage(0.12)),
    m!("sha_ele_30", Elemental, 6, 1, 1, Some(("sha_ele_20", 1)), 1535, "Elemental Mastery", "元素掌握", "Start with Chain Lightning and auto-cast a second one every 3s.", "终极天赋。开局拥有闪电链，每 3 秒自动施放第二道闪电链。", Special),

    // ==================== SHAMAN: ENHANCEMENT (13) ====================
    n!("sha_enh_01", Enhance, 0, 1, 5, 8532, "Thundering Strikes", "雷鸣猛击", "+1.5% crit chance for Rockbiter & Stormstrike per rank.", "每级石化武器和风暴打击暴击几率提高 1.5%。", CritChance(0.015)),
    n!("sha_enh_02", Enhance, 0, 2, 5, 324, "Storm Ward", "风暴守卫", "-3% damage taken while Lightning Shield is active per rank.", "每级闪电之盾生效时受到伤害降低 3%。", DamageReduction(0.02)),
    n!("sha_enh_03", Enhance, 1, 0, 3, 8042, "Resonant Shocks", "共鸣震击", "Shocks hit +1 nearby foe per rank.", "每级震击额外击中附近 1 个敌人。", SpellExtraTargets(&["earth_shock", "flame_shock", "frost_shock"], 1)),
    n!("sha_enh_04", Enhance, 1, 2, 3, 8056, "Shattering Elements", "粉碎元素", "+4% Shock damage per rank.", "每级震击额外造成 4% 伤害。", SpellDamage(&["earth_shock", "flame_shock", "frost_shock"], 0.04)),
    m!("sha_enh_10", Enhance, 2, 1, 1, None, 8017, "Rockbiter Initiation", "石化入门", "Start runs with Rockbiter Weapon instead of Lightning Bolt.", "里程碑。每次冒险开始时使用石化武器而非闪电箭。", Special),
    n!("sha_enh_06", Enhance, 2, 2, 3, 17364, "Windfury Weapon", "风怒武器", "+10% double-strike chance for Rockbiter & Stormstrike per rank.", "每级石化武器和风暴打击有 10% 几率额外攻击两次。", DoubleStrike(0.05)),
    n!("sha_enh_07", Enhance, 3, 0, 3, 1535, "Flametongue Weapon", "火舌武器", "Rockbiter has +5% chance/rank to trigger free Fire Nova.", "每级石化武器有 5% 几率免费施放火焰新星。", SpellDamage(&["fire_nova_totem"], 0.10)),
    n!("sha_enh_08", Enhance, 3, 2, 3, 8056, "Frostbrand Weapon", "冰封武器", "Stormstrike has +10% chance/rank to cast Frost Shock on 3 foes.", "每级风暴打击有 10% 几率对 3 敌免费施放冰霜震击。", SpellDamage(&["frost_shock"], 0.10)),
    m!("sha_enh_20", Enhance, 4, 1, 1, Some(("sha_enh_10", 1)), 8042, "Elemental Rend", "元素破甲", "Rockbiter & Stormstrike expose foes to +10% Fire/Nature damage for 4s.", "里程碑。石化武器和风暴打击使敌人 4 秒内受到的火焰和自然伤害提高 10%。", Special),
    n!("sha_enh_11", Enhance, 4, 2, 3, 331, "Ancestral Fortitude", "先祖坚韧", "Every 8 Stormstrikes casts a free Healing Wave.", "每 8 次风暴打击免费施放一次治疗波。", RegenFlat(0.6)),
    n!("sha_enh_12", Enhance, 5, 0, 3, 17181, "Flurry", "乱舞", "Melee crits grant +6% cooldown speed for 4s per rank.", "每级近战暴击使石化武器和风暴打击冷却加快 6%。", Haste(0.03)),
    n!("sha_enh_13", Enhance, 5, 2, 3, 17364, "Sweeping Storm", "横扫风暴", "+1 Stormstrike target per rank.", "每级风暴打击额外命中附近 1 个敌人。", SpellExtraTargets(&["stormstrike"], 1)),
    m!("sha_enh_30", Enhance, 6, 1, 1, Some(("sha_enh_20", 1)), 17364, "Storm Echo", "风暴回响", "Start with Stormstrike. +1% leech and 5% chance for Enhancement procs to re-proc.", "终极天赋。开局拥有风暴打击，全伤害吸血 1%，增强触发有 5% 几率再触发。", Leech(0.01)),

    // ==================== SHAMAN: RESTORATION (13) ====================
    n!("sha_res_01", Tides, 0, 1, 5, 331, "Imp. Healing Wave", "强化治疗波", "-6% Healing Wave cooldown per rank.", "每级治疗波冷却缩短 6%。", SpellCooldown(&["healing_wave"], 0.06)),
    n!("sha_res_02", Tides, 0, 2, 5, 16890, "Tidal Focus", "潮汐集中", "+0.4 HP/s regen per rank.", "每级每秒额外恢复 0.4 点生命值。", RegenFlat(0.4)),
    n!("sha_res_03", Tides, 1, 0, 5, 3599, "Totemic Focus", "图腾集中", "-3% totem cooldown per rank.", "每级图腾冷却缩短 3%。", SpellCooldown(&["searing_totem", "magma_totem"], 0.03)),
    n!("sha_res_04", Tides, 1, 2, 3, 8532, "Nature's Guidance", "自然指引", "+1.2% critical chance per rank.", "每级暴击几率提高 1.2%。", CritChance(0.012)),
    m!("sha_res_10", Tides, 2, 1, 1, None, 3599, "Call of Elements", "元素召唤", "Start with Searing Totem; every totem spawns a twin.", "里程碑。开局拥有灼热图腾，每个图腾在旁边再放下一个。", Special),
    n!("sha_res_06", Tides, 2, 2, 3, 8190, "Restorative Totems", "恢复图腾", "+6% totem damage per rank.", "每级图腾伤害提高 6%。", SpellDamage(&["searing_totem", "magma_totem"], 0.06)),
    n!("sha_res_07", Tides, 3, 0, 5, 16666, "Tidal Mastery", "潮汐掌握", "+2% all damage per rank.", "每级所有伤害提高 2%。", AllDamage(0.02)),
    n!("sha_res_08", Tides, 3, 2, 3, 331, "Healing Way", "治疗之道", "+15% Healing Wave healing per rank.", "每级治疗波治疗量提高 15%。", HealPower(0.15)),
    m!("sha_res_20", Tides, 4, 1, 1, Some(("sha_res_10", 1)), 331, "Reincarnation", "复生", "Fatal damage leaves 50% HP once per 2 minutes.", "里程碑。致命一击保留 50% 生命值，每 2 分钟一次。", Special),
    n!("sha_res_11", Tides, 4, 2, 5, 28773, "Purification", "净化", "+2% max health per rank.", "每级最大生命值提高 2%。", MaxHp(0.02)),
    n!("sha_res_12", Tides, 5, 0, 3, 8190, "Totemic Mastery", "图腾掌握", "+10% Magma Totem area & Searing targets per rank.", "每级熔岩图腾范围扩大 10%，灼热图腾多打目标。", SpellArea(&["magma_totem"], 0.10)),
    n!("sha_res_13", Tides, 5, 2, 3, 16320, "Ancestral Healing", "先祖治疗", "-1.2% damage taken per rank.", "每级受到的所有伤害降低 1.2%。", DamageReduction(0.012)),
    m!("sha_res_30", Tides, 6, 1, 1, Some(("sha_res_20", 1)), 8190, "Totemic Wrath", "图腾之怒", "Start with Magma Totem and auto-drop a free Searing Totem every 14s.", "终极天赋。开局拥有熔岩图腾，每 14 秒自动放下第二个灼热图腾。", Special),

    // ==================== MAGE: ARCANE (13) ====================
    n!("mag_arc_01", Arcane, 0, 1, 5, 7268, "Arcane Focus", "奥术集中", "+5% Arcane spell damage per rank.", "每级奥术法术造成的伤害提高 5%。", SchoolDamage(Arcane, 0.05)),
    n!("mag_arc_02", Arcane, 0, 2, 5, 15231, "Arcane Subtlety", "奥术精妙", "+8% luck per rank.", "每级幸运提高 8%。", Luck(0.08)),
    n!("mag_arc_03", Arcane, 1, 0, 3, 1449, "Imp. Arcane Explosion", "强化魔爆术", "+12% Arcane Explosion area per rank.", "每级魔爆术范围扩大 12%。", SpellArea(&["arcane_explosion"], 0.12)),
    n!("mag_arc_04", Arcane, 1, 2, 5, 28773, "Magic Absorption", "魔法吸收", "+4% max health per rank.", "每级最大生命值提高 4%。", MaxHp(0.04)),
    m!("mag_arc_10", Arcane, 2, 1, 1, None, 1449, "Arcane Concentration", "奥术专注", "Clearcasting: every cast has 30% chance to trigger free Arcane Explosion.", "里程碑。节能施法：每次施法有 30% 几率触发免费魔爆术。", Special),
    n!("mag_arc_06", Arcane, 2, 2, 3, 16890, "Arcane Meditation", "奥术冥想", "+0.6 HP/s regen per rank.", "每级每秒额外恢复 0.6 点生命值。", RegenFlat(0.6)),
    n!("mag_arc_07", Arcane, 3, 0, 5, 17181, "Arcane Mind", "奥术心智", "+2.5% cooldown recovery per rank.", "每级冷却恢复速度加快 2.5%。", Haste(0.025)),
    n!("mag_arc_08", Arcane, 3, 2, 3, 1953, "Imp. Blink", "强化闪现术", "+3% move speed per rank.", "每级移动速度提高 3%。", MoveSpeed(0.03)),
    m!("mag_arc_20", Arcane, 4, 1, 1, Some(("mag_arc_10", 1)), 7268, "Presence of Mind", "气定神闲", "Arcane Missiles fires +2 missiles, each bouncing to another foe for full damage.", "里程碑。奥术飞弹额外发射 2 枚飞弹，每枚全额跳向另一敌人。", SpellExtraTargets(&["arcane_missiles"], 2)),
    n!("mag_arc_11", Arcane, 4, 2, 3, 8532, "Arcane Instability", "奥术不稳定", "+2% all damage & crit chance per rank.", "每级所有伤害和暴击几率提高 2%。", DamageAndCrit(0.02)),
    n!("mag_arc_12", Arcane, 5, 0, 3, 1463, "Arcane Fortitude", "奥术坚韧", "-2.5% damage taken per rank.", "每级受到的所有伤害降低 2.5%。", DamageReduction(0.025)),
    n!("mag_arc_13", Arcane, 5, 2, 3, 12042, "Arcane Reach", "奥术延伸", "+2.5% double-cast chance per rank.", "每级任何法术有 2.5% 几率打击两次。", DoubleStrike(0.025)),
    m!("mag_arc_30", Arcane, 6, 1, 1, Some(("mag_arc_20", 1)), 12042, "Arcane Power", "奥术强化", "Start with Arcane Missiles; +20% double-cast and echoes chain up to 3x.", "终极天赋。开局拥有奥术飞弹，打击两次几率 +20%，回响最多连续额外 3 次。", DoubleStrike(0.20)),

    // ==================== MAGE: FIRE (13) ====================
    n!("mag_fir_01", Fire, 0, 1, 5, 133, "Imp. Fireball", "强化火球术", "-4% Fireball cooldown per rank.", "每级火球术冷却缩短 4%。", SpellCooldown(&["fireball"], 0.04)),
    n!("mag_fir_02", Fire, 0, 2, 5, 2136, "Impact", "冲击", "+2% chance per rank for Fire spells to stun 1s.", "每级火焰法术有 2% 几率使目标昏迷 1 秒。", Special),
    n!("mag_fir_03", Fire, 1, 0, 2, 5395, "Flame Throwing", "烈焰投掷", "+6% Fire spell area per rank.", "每级火焰法术范围扩大 6%。", SpellArea(&["fireball", "flamestrike", "blast_wave", "pyroblast"], 0.06)),
    n!("mag_fir_04", Fire, 1, 2, 5, 2120, "Imp. Flamestrike", "强化烈焰风暴", "+6% Flamestrike & Blast Wave damage per rank.", "每级烈焰风暴和冲击波伤害提高 6%。", SpellDamage(&["flamestrike", "blast_wave"], 0.06)),
    m!("mag_fir_10", Fire, 2, 1, 1, None, 12654, "Ignite", "点燃", "Fire crits ignite targets for 80% damage over 4s.", "里程碑。火焰暴击点燃目标，4 秒内造成 80% 伤害。", Special),
    n!("mag_fir_06", Fire, 2, 2, 3, 2136, "Incinerate", "焚烧", "+12% Fire Blast damage per rank.", "每级火焰冲击伤害提高 12%。", SpellDamage(&["fire_blast"], 0.12)),
    n!("mag_fir_07", Fire, 3, 0, 3, 8532, "Master of Elements", "元素大师", "+8% critical damage per rank.", "每级暴击伤害提高 8%。", CritDamage(0.08)),
    n!("mag_fir_08", Fire, 3, 2, 3, 8532, "Critical Mass", "火焰重击", "+1.5% critical chance per rank.", "每级暴击几率提高 1.5%。", CritChance(0.015)),
    m!("mag_fir_20", Fire, 4, 1, 1, Some(("mag_fir_10", 1)), 11366, "Hot Streak", "法术连击", "Every 4th Fire crit casts a free Pyroblast (max 2/s).", "里程碑。每第 4 次火焰暴击免费施放炎爆术（每秒最多 2 次）。", Special),
    n!("mag_fir_11", Fire, 4, 2, 5, 133, "Fire Power", "火焰强化", "+4% Fire spell damage per rank.", "每级火焰法术伤害提高 4%。", SchoolDamage(Fire, 0.04)),
    n!("mag_fir_12", Fire, 5, 0, 3, 28773, "Burning Soul", "燃烧之魂", "+3% max health per rank.", "每级最大生命值提高 3%。", MaxHp(0.03)),
    n!("mag_fir_13", Fire, 5, 2, 3, 11113, "Imp. Blast Wave", "强化冲击波", "-8% Blast Wave & Pyroblast CD per rank.", "每级冲击波和炎爆术冷却缩短 8%。", SpellCooldown(&["blast_wave", "pyroblast"], 0.08)),
    m!("mag_fir_30", Fire, 6, 1, 1, Some(("mag_fir_20", 1)), 2120, "Fire Impact", "火焰冲撞", "Start with Pyroblast; Fire kills explode 6 yd for 25% max HP (max 3/s).", "终极天赋。开局拥有炎爆术，火焰击杀引发 6 码爆炸造成 25% 最大生命伤害（每秒最多 3 次）。", Special),

    // ==================== MAGE: FROST (13) ====================
    n!("mag_frs_01", Frost, 0, 1, 5, 16320, "Frost Warding", "冰霜防护", "-1% damage taken per rank.", "每级受到的所有伤害降低 1%。", DamageReduction(0.01)),
    n!("mag_frs_02", Frost, 0, 2, 5, 116, "Imp. Frostbolt", "强化寒冰箭", "-4% Frostbolt cooldown per rank.", "每级寒冰箭冷却缩短 4%。", SpellCooldown(&["frostbolt"], 0.04)),
    n!("mag_frs_03", Frost, 1, 0, 3, 16666, "Elemental Precision", "元素精准", "+2% all damage per rank.", "每级所有伤害提高 2%。", AllDamage(0.02)),
    n!("mag_frs_04", Frost, 1, 2, 5, 8532, "Ice Shards", "寒冰碎片", "+6% critical damage per rank.", "每级暴击伤害提高 6%。", CritDamage(0.06)),
    m!("mag_frs_10", Frost, 2, 1, 1, None, 122, "Frostbite", "霜寒刺骨", "Frost spells have 40% chance to freeze targets for 1.5s.", "里程碑。冰霜法术有 40% 几率冻结目标 1.5 秒。", Special),
    n!("mag_frs_06", Frost, 2, 2, 3, 116, "Piercing Ice", "刺骨寒冰", "+5% Frost spell damage per rank.", "每级冰霜法术伤害提高 5%。", SchoolDamage(Frost, 0.05)),
    n!("mag_frs_07", Frost, 3, 0, 5, 122, "Shatter", "碎冰", "+5% damage per rank to frozen/stunned/slowed/feared foes.", "每级对受控/减速敌人伤害提高 5%。", CcDamage(0.05)),
    n!("mag_frs_08", Frost, 3, 2, 2, 10, "Arctic Reach", "极寒延伸", "+10% Frost Nova/Cone/Blizzard area per rank.", "每级冰霜新星、冰锥术和暴风雪范围扩大 10%。", SpellArea(&["frost_nova", "cone_of_cold", "blizzard"], 0.10)),
    m!("mag_frs_20", Frost, 4, 1, 1, Some(("mag_frs_10", 1)), 116, "Splitting Ice", "分裂寒冰", "Frostbolt shatters on impact for 100% damage within 5 yd.", "里程碑。寒冰箭命中时碎裂，对 5 码内所有敌人造成 100% 伤害。", Special),
    n!("mag_frs_11", Frost, 4, 2, 3, 17181, "Frost Channeling", "冰霜导能", "+2.5% cooldown recovery per rank.", "每级冷却恢复速度加快 2.5%。", Haste(0.025)),
    n!("mag_frs_12", Frost, 5, 0, 3, 28773, "Permafrost", "冰封", "+3% max health per rank.", "每级最大生命值提高 3%。", MaxHp(0.03)),
    n!("mag_frs_13", Frost, 5, 2, 3, 11426, "Imp. Ice Barrier", "强化寒冰护体", "+9.5% Ice Barrier absorb per rank.", "每级寒冰护体吸收量提高 9.5%。", ShieldPower(0.095)),
    m!("mag_frs_30", Frost, 6, 1, 1, Some(("mag_frs_20", 1)), 11426, "Water Elemental", "召唤水元素", "Start with Frostbolt. Water Elemental fights beside you; free Frost Nova every 8s.", "终极天赋。开局拥有寒冰箭，水元素投掷寒冰箭，每 8 秒释放免费冰霜新星。", Special),

    // ==================== WARLOCK: AFFLICTION (13) ====================
    n!("wlk_aff_01", Affliction, 0, 1, 5, 15231, "Suppression", "镇压", "+5% luck per rank.", "每级幸运提高 5%。", Luck(0.05)),
    n!("wlk_aff_02", Affliction, 0, 2, 5, 172, "Shadow Embrace", "暗影之拥", "+4% DoT damage per rank.", "每级持续伤害效果伤害提高 4%。", DotDamage(0.04)),
    n!("wlk_aff_03", Affliction, 1, 0, 3, 980, "Imp. Curse of Agony", "强化痛苦诅咒", "+5% Agony damage per rank.", "每级痛苦诅咒伤害提高 5%。", SpellDamage(&["curse_of_agony"], 0.05)),
    n!("wlk_aff_04", Affliction, 1, 2, 5, 689, "Imp. Drain Life", "强化吸取生命", "+8% Drain Life damage per rank.", "每级吸取生命伤害提高 8%。", SpellDamage(&["drain_life"], 0.08)),
    m!("wlk_aff_10", Affliction, 2, 1, 1, None, 686, "Nightfall", "夜幕", "Shadow Bolt corrupts foes; Corruption ticks have 2% chance to fire free Shadow Bolt (max 2/s).", "里程碑。暗影箭附加腐蚀；腐蚀每跳有 2% 几率射出免费暗影箭（每秒最多 2 次）。", Special),
    n!("wlk_aff_06", Affliction, 2, 2, 3, 6789, "Soul Siphon", "灵魂收割", "Death Coil deals +5% Drain Life bonus per rank.", "每级死亡缠绕伤害提高 10%。", SpellDamage(&["death_coil"], 0.10)),
    n!("wlk_aff_07", Affliction, 3, 0, 1, 172, "Grim Reach", "恐怖延伸", "+1 target for all DoT spells.", "持续伤害法术额外作用于 1 个目标。", SpellExtraTargets(&["corruption", "curse_of_agony", "immolate"], 1)),
    n!("wlk_aff_08", Affliction, 3, 2, 5, 686, "Shadow Mastery", "暗影掌握", "+3% Shadow spell damage per rank.", "每级暗影法术伤害提高 3%。", SchoolDamage(Affliction, 0.03)),
    m!("wlk_aff_20", Affliction, 4, 1, 1, Some(("wlk_aff_10", 1)), 980, "Contagion", "传染", "Corruption & Agony jump to nearest foe on death.", "里程碑。带腐蚀或痛苦诅咒的敌人死亡时效果跳向最近敌人。", Special),
    n!("wlk_aff_11", Affliction, 4, 2, 3, 980, "Amplify Curse", "诅咒增幅", "-8% Curse of Agony cooldown per rank.", "每级痛苦诅咒冷却缩短 8%。", SpellCooldown(&["curse_of_agony"], 0.08)),
    n!("wlk_aff_12", Affliction, 5, 0, 1, 689, "Siphon Life", "生命虹吸", "DoT ticks heal you for 1% of their damage.", "持续伤害每跳为你恢复 1% 伤害的生命。", Leech(0.01)),
    n!("wlk_aff_13", Affliction, 5, 2, 3, 172, "Fel Concentration", "邪能专注", "+6% DoT duration per rank.", "每级持续伤害持续时间延长 6%。", DotDuration(0.06)),
    m!("wlk_aff_30", Affliction, 6, 1, 1, Some(("wlk_aff_20", 1)), 172, "Seed of Corruption", "腐蚀之种", "Start with Corruption; DoT victims explode on death (6 yd, 3% max HP).", "终极天赋。开局拥有腐蚀术，受持续伤害而死的敌人爆炸 6 码造成 3% 最大生命伤害。", Special),

    // ==================== WARLOCK: DEMONOLOGY (14) ====================
    n!("wlk_dem_01", Demon, 0, 1, 5, 18788, "Demonic Familiar", "恶魔魔宠", "Permanent Imp fights beside you (+4% Imp power/rank).", "一只小鬼永久作战，每级火焰箭威力提高 4%。", PetDamage(0.04)),
    n!("wlk_dem_02", Demon, 0, 2, 5, 28773, "Demonic Embrace", "恶魔之拥", "+4% max health per rank.", "每级最大生命值提高 4%。", MaxHp(0.04)),
    n!("wlk_dem_03", Demon, 1, 0, 3, 16320, "Fel Stamina", "邪能耐力", "-2.5% damage taken per rank.", "每级受到的所有伤害降低 2.5%。", DamageReduction(0.025)),
    n!("wlk_dem_04", Demon, 1, 2, 5, 17181, "Fel Intellect", "邪能智力", "+2% cooldown recovery per rank.", "每级冷却恢复速度加快 2%。", Haste(0.02)),
    mx!("wlk_dem_10a", Demon, 2, 0, 3, Some(("wlk_dem_01", 5)), None, Some("wlk_dem_10b"), 6789, "Soul Eater", "灵魂吞噬者", "Permanent Felhunter biting 2 foes with execute scaling. Exclusive with Soul Link.", "里程碑。永久召唤地狱猎犬撕咬 2 敌，敌人血越低伤越高。与灵魂链接互斥。", PetDamage(0.15)),
    mx!("wlk_dem_10b", Demon, 2, 2, 3, Some(("wlk_dem_01", 5)), None, Some("wlk_dem_10a"), 18788, "Soul Link", "灵魂链接", "Permanent Voidwalker scaling with HP/DR and granting shields. Exclusive with Soul Eater.", "里程碑。永久召唤虚空行者并提供护盾。与灵魂吞噬者互斥。", DamageReduction(0.02)),
    n!("wlk_dem_06", Demon, 3, 0, 3, 686, "Unholy Power", "邪恶强化", "+5% demon damage per rank.", "每级恶魔伤害提高 5%。", PetDamage(0.05)),
    n!("wlk_dem_07", Demon, 3, 2, 3, 16666, "Master Summoner", "召唤大师", "+3% all damage per rank.", "每级所有伤害提高 3%。", AllDamage(0.03)),
    mx!("wlk_dem_20", Demon, 4, 1, 1, Some(("wlk_dem_10a", 3)), Some(("wlk_dem_10b", 3)), None, 23056, "Legion Gate", "军团之门", "Summon demons periodically whose kills trigger Death Coil.", "里程碑。定期召唤低阶恶魔作战，击杀触发死亡缠绕。", Special),
    n!("wlk_dem_08", Demon, 4, 2, 1, 18788, "Master Demonologist", "恶魔学识大师", "+10% demon damage.", "恶魔造成的伤害提高 10%。", PetDamage(0.10)),
    n!("wlk_dem_12", Demon, 5, 0, 3, 23056, "Summon Infernal", "召唤地狱火", "5% chance/rank on cast to drop a stunning Infernal.", "每级伤害法术有 5% 几率召唤陨石地狱火。", Special),
    n!("wlk_dem_13", Demon, 5, 2, 3, 28773, "Demonic Aegis", "恶魔庇护", "+5% max health per rank.", "每级最大生命值提高 5%。", MaxHp(0.05)),
    mx!("wlk_dem_30a", Demon, 6, 0, 1, Some(("wlk_dem_20", 1)), None, Some("wlk_dem_30b"), 5484, "Nathrezim Pact", "纳斯雷兹姆契约", "Summon a Dreadlord cleaving 6 foes with Searing Pain scaling. Exclusive with Butcher.", "终极天赋。定期召唤恐惧魔王强攻 6 敌。与屠夫互斥。", Special),
    mx!("wlk_dem_30b", Demon, 6, 2, 1, Some(("wlk_dem_20", 1)), None, Some("wlk_dem_30a"), 23056, "The Butcher", "屠夫", "Summon a Felguard cleaving 10 foes with execute bonus. Exclusive with Nathrezim Pact.", "终极天赋。定期召唤恶魔卫士横扫 10 敌并强化斩杀。与纳斯雷兹姆契约互斥。", Special),

    // ==================== WARLOCK: DESTRUCTION (13) ====================
    n!("wlk_dst_01", Destruction, 0, 1, 5, 686, "Imp. Shadow Bolt", "强化暗影箭", "+5% Shadow Bolt damage per rank.", "每级暗影箭伤害提高 5%。", SpellDamage(&["shadow_bolt"], 0.05)),
    n!("wlk_dst_02", Destruction, 0, 2, 5, 17181, "Cataclysm", "灾变", "+1.5% cooldown recovery per rank.", "每级冷却恢复速度加快 1.5%。", Haste(0.015)),
    n!("wlk_dst_03", Destruction, 1, 0, 5, 6353, "Intensity", "强烈", "+4% Soul Fire damage per rank.", "每级灵魂之火伤害提高 4%。", SpellDamage(&["soul_fire"], 0.04)),
    n!("wlk_dst_04", Destruction, 1, 2, 5, 5857, "Scorched Earth", "焦土", "+5% Hellfire damage & slow chance per rank.", "每级地狱烈焰伤害提高 5%，脉冲有几率减速。", SpellDamage(&["hellfire"], 0.05)),
    m!("wlk_dst_10", Destruction, 2, 1, 1, None, 5676, "Shadow Cleave", "暗影顺劈", "Shadow Bolt forks to 2 extra foes for 15% damage.", "里程碑。暗影箭命中分叉击中另外 2 个敌人，造成 15% 效果。", Special),
    n!("wlk_dst_06", Destruction, 2, 2, 3, 5676, "Imp. Searing Pain", "强化灼热之痛", "+8% Searing Pain & Immolate damage per rank.", "每级灼热之痛和献祭伤害提高 8%。", SpellDamage(&["searing_pain", "immolate"], 0.08)),
    n!("wlk_dst_07", Destruction, 3, 0, 3, 5740, "Destructive Reach", "毁灭延伸", "+8% Rain of Fire & Hellfire area per rank.", "每级火焰之雨和地狱烈焰范围扩大 8%。", SpellArea(&["rain_of_fire", "hellfire"], 0.08)),
    n!("wlk_dst_08", Destruction, 3, 2, 5, 8532, "Devastation", "毁灭之力", "+1% critical chance per rank.", "每级暴击几率提高 1%。", CritChance(0.01)),
    m!("wlk_dst_20", Destruction, 4, 1, 1, Some(("wlk_dst_10", 1)), 348, "Conflagrate", "燃烧", "Start with Immolate; Shadow Bolt/Searing Pain explode Immolated foes (6 yd, 15%).", "里程碑。开局拥有献祭，暗影箭和灼热之痛引爆献祭目标 6 码 15% 伤害。", Special),
    n!("wlk_dst_11", Destruction, 4, 2, 5, 5740, "Emberstorm", "火焰风暴", "+3% Fire spell damage per rank.", "每级火焰法术伤害提高 3%。", SchoolDamage(Destruction, 0.03)),
    n!("wlk_dst_12", Destruction, 5, 0, 3, 8532, "Ruin", "毁灭", "+8% critical damage per rank.", "每级暴击伤害提高 8%。", CritDamage(0.08)),
    n!("wlk_dst_13", Destruction, 5, 2, 3, 348, "Bane", "灾祸", "-7% Shadow Bolt & Immolate CD per rank.", "每级暗影箭和献祭冷却缩短 7%。", SpellCooldown(&["shadow_bolt", "immolate"], 0.07)),
    m!("wlk_dst_30", Destruction, 6, 1, 1, Some(("wlk_dst_20", 1)), 5740, "Rain of Chaos", "混乱之雨", "Drop a second slowing Rain of Fire every 13s.", "终极天赋。每 13 秒自动降下第二道减速火焰之雨。", Special),

    // ==================== DRUID: BALANCE (13) ====================
    n!("dru_bal_01", Balance, 0, 1, 5, 5176, "Imp. Wrath", "强化愤怒", "-4% Wrath cooldown per rank.", "每级愤怒冷却缩短 4%。", SpellCooldown(&["wrath"], 0.04)),
    n!("dru_bal_02", Balance, 0, 2, 3, 339, "Nature's Grasp", "自然之握", "+6% chance/rank on melee hit taken to cast free Entangling Roots.", "每级受近战攻击时有 6% 几率施放免费纠缠根须。", Special),
    n!("dru_bal_03", Balance, 1, 0, 5, 8921, "Imp. Moonfire", "强化月火术", "+8% Moonfire damage per rank.", "每级月火术伤害提高 8%。", SpellDamage(&["moonfire"], 0.08)),
    n!("dru_bal_04", Balance, 1, 2, 5, 16666, "Natural Weapons", "自然武器", "+2.5% all damage per rank.", "每级所有伤害提高 2.5%。", AllDamage(0.025)),
    m!("dru_bal_10", Balance, 2, 1, 1, None, 5176, "Omen of Clarity", "清晰预兆", "Every cast has 18% chance to drop a free Starfire.", "里程碑。每次施法有 18% 几率降下免费星火术。", Special),
    n!("dru_bal_06", Balance, 2, 2, 5, 8532, "Vengeance", "复仇", "+8% critical damage per rank.", "每级暴击伤害提高 8%。", CritDamage(0.08)),
    n!("dru_bal_07", Balance, 3, 0, 3, 2912, "Imp. Starfire", "强化星火术", "-8% Starfire cooldown per rank.", "每级星火术冷却缩短 8%。", SpellCooldown(&["starfire"], 0.08)),
    n!("dru_bal_08", Balance, 3, 2, 3, 17181, "Moonglow", "月光", "+3% cooldown recovery per rank.", "每级冷却恢复速度加快 3%。", Haste(0.03)),
    m!("dru_bal_20", Balance, 4, 1, 1, Some(("dru_bal_10", 1)), 2912, "Starfall", "星辰坠落", "Call down a free Starfire every 4s.", "里程碑。星辰在你周围坠落：每 4 秒一次免费星火术。", Special),
    n!("dru_bal_11", Balance, 4, 2, 3, 16914, "Gale Winds", "狂风", "+10% Hurricane area per rank.", "每级飓风范围扩大 10%。", SpellArea(&["hurricane"], 0.10)),
    n!("dru_bal_12", Balance, 5, 0, 5, 8921, "Moonfury", "月怒", "+3% Arcane & Nature damage per rank.", "每级奥术和自然法术伤害提高 3%。", SchoolDamage(Balance, 0.03)),
    n!("dru_bal_13", Balance, 5, 2, 2, 8532, "Nature's Reach", "自然延伸", "+2% critical chance per rank.", "每级暴击几率提高 2%。", CritChance(0.02)),
    m!("dru_bal_30", Balance, 6, 1, 1, Some(("dru_bal_20", 1)), 8921, "Force of Nature", "自然之力", "Two treants fight beside you; start runs with Moonfire.", "终极天赋。两个树人在你身边作战，每次冒险开始时拥有月火术。", Special),

    // ==================== DRUID: FERAL (14) ====================
    n!("dru_fer_01", Feral, 0, 1, 5, 779, "Ferocity", "凶暴", "+10% Swipe & Shred damage per rank.", "每级挥击和撕碎伤害提高 10%。", SpellDamage(&["swipe", "shred"], 0.10)),
    n!("dru_fer_02", Feral, 0, 2, 5, 16890, "Feral Aggression", "野性侵略", "Regenerate 0.15% max HP/s per rank.", "每级每秒恢复最大生命值的 0.15%。", RegenPct(0.0015)),
    n!("dru_fer_03", Feral, 1, 0, 3, 28773, "Feral Instinct", "野性本能", "+5% max health per rank.", "每级最大生命值提高 5%。", MaxHp(0.05)),
    n!("dru_fer_04", Feral, 1, 2, 5, 779, "Furor", "激怒", "+10% chance/rank on melee hit taken to strike back with Swipe.", "每级受近战攻击时有 10% 几率以免费挥击回击。", Special),
    m!("dru_fer_10", Feral, 2, 1, 1, None, 779, "Rake", "斜掠", "+20% HP, -8% DR. Start with Swipe & Shred; both bleed 100% over 6s.", "里程碑。最大生命 +20%、减伤 8%。开局拥有挥击和撕碎并附加 6 秒 100% 流血。", MaxHp(0.20)),
    n!("dru_fer_06", Feral, 2, 2, 3, 8532, "Sharpened Claws", "锋利之爪", "+1.5% critical chance per rank.", "每级暴击几率提高 1.5%。", CritChance(0.015)),
    n!("dru_fer_07", Feral, 3, 0, 3, 779, "Predatory Strikes", "猛兽攻击", "-10% Swipe cooldown per rank.", "每级挥击冷却缩短 10%。", SpellCooldown(&["swipe"], 0.10)),
    n!("dru_fer_08", Feral, 3, 2, 3, 16320, "Thick Hide", "厚皮", "-2.5% damage taken per rank.", "每级受到的所有伤害降低 2.5%。", DamageReduction(0.025)),
    m!("dru_fer_20", Feral, 4, 1, 1, Some(("dru_fer_10", 1)), 5221, "Blood Frenzy", "血之狂暴", "Crits bleed targets for 100% damage over 6s.", "里程碑。你的暴击撕开目标，6 秒内流血 100% 伤害。", Special),
    n!("dru_fer_11", Feral, 4, 2, 3, 5221, "Savage Fury", "野蛮暴怒", "+15% Shred damage per rank.", "每级撕碎伤害提高 15%。", SpellDamage(&["shred"], 0.15)),
    n!("dru_fer_12", Feral, 5, 0, 5, 16666, "Heart of the Wild", "野性之心", "+3.5% all damage per rank.", "每级所有伤害提高 3.5%。", AllDamage(0.035)),
    n!("dru_fer_13", Feral, 5, 2, 2, 5221, "Primal Fury", "原始狂怒", "+0.5% leech per rank.", "每级你造成的所有伤害的 0.5% 会治疗你。", Leech(0.005)),
    mx!("dru_fer_30a", Feral, 6, 0, 1, Some(("dru_fer_20", 1)), None, Some("dru_fer_30b"), 467, "Bear Form", "巨熊形态", "Bear Form: +25% HP, -10% DR, free Swipe every 3s healing 0.3%/hit. Start with Shred. Exclusive with Cat.", "终极天赋。巨熊形态：生命 +25%、减伤 10%，每 3 秒免费挥击并回血。开局拥有撕碎。与猎豹互斥。", MaxHp(0.25)),
    mx!("dru_fer_30b", Feral, 6, 2, 1, Some(("dru_fer_20", 1)), None, Some("dru_fer_30a"), 1850, "Cat Form", "猎豹形态", "Cat Form: +10% dmg, +10% crit, +15% speed, -20% Shred CD. Start with Shred. Exclusive with Bear.", "终极天赋。猎豹形态：伤害 +10%、暴击 +10%、移速 +15%、撕碎冷却 -20%。开局拥有撕碎。与巨熊互斥。", SpellCooldown(&["shred"], 0.20)),

    // ==================== DRUID: RESTORATION (13) ====================
    n!("dru_res_01", Life, 0, 1, 5, 28773, "Imp. Mark of the Wild", "强化野性印记", "+2% max health per rank.", "每级最大生命值提高 2%。", MaxHp(0.02)),
    n!("dru_res_02", Life, 0, 2, 5, 16890, "Furor Regen", "激怒", "+0.6 HP/s regen per rank.", "每级每秒额外恢复 0.6 点生命值。", RegenFlat(0.6)),
    n!("dru_res_03", Life, 1, 0, 5, 8936, "Imp. Healing Touch", "强化治疗之触", "+8% Regrowth & Rejuvenation healing per rank.", "每级愈合和回春术治疗量提高 8%。", HealPower(0.08)),
    n!("dru_res_04", Life, 1, 2, 5, 17181, "Nature's Focus", "自然集中", "+2% cooldown recovery per rank.", "每级冷却恢复速度加快 2%。", Haste(0.02)),
    m!("dru_res_10", Life, 2, 1, 1, None, 8936, "Swiftmend", "迅捷治愈", "Below 40% HP, cast a free Regrowth every 8s.", "里程碑。生命低于 40% 时，每 8 秒释放一次免费愈合。", Special),
    n!("dru_res_06", Life, 2, 2, 3, 16890, "Reflection", "反射", "+0.6 HP/s regen per rank.", "每级每秒额外恢复 0.6 点生命值。", RegenFlat(0.6)),
    n!("dru_res_07", Life, 3, 0, 5, 16666, "Tranquil Spirit", "宁静之魂", "+3.5% all damage per rank.", "每级所有伤害提高 3.5%。", AllDamage(0.035)),
    n!("dru_res_08", Life, 3, 2, 3, 774, "Imp. Rejuvenation", "强化回春术", "-8% Rejuvenation cooldown per rank.", "每级回春术冷却缩短 8%。", SpellCooldown(&["rejuvenation"], 0.08)),
    m!("dru_res_20", Life, 4, 1, 1, Some(("dru_res_10", 1)), 774, "Tranquility", "宁静", "Every heal deals 300% of its healing as Nature damage within 12 yd.", "里程碑。每次治疗对 12 码内敌人造成相当于治疗量 300% 的自然伤害。", Special),
    n!("dru_res_11", Life, 4, 2, 5, 774, "Gift of Nature", "自然赐福", "+8% healing & shield power per rank.", "每级治疗和护盾效果提高 8%。", HealPower(0.08)),
    n!("dru_res_12", Life, 5, 0, 3, 16320, "Imp. Tranquility", "强化宁静", "-1.5% damage taken per rank.", "每级受到的所有伤害降低 1.5%。", DamageReduction(0.015)),
    n!("dru_res_13", Life, 5, 2, 3, 5570, "Natural Shapeshifter", "自然变形", "+8% Insect Swarm & Moonfire damage per rank.", "每级虫群和月火术伤害提高 8%。", SpellDamage(&["insect_swarm", "moonfire"], 0.08)),
    m!("dru_res_30", Life, 6, 1, 1, Some(("dru_res_20", 1)), 5570, "Tree of Life", "生命之树", "Overhealing converts into a shield (up to 20% max HP); free Rejuvenation every 6s.", "终极天赋。过量治疗转化为护盾（最多 20% 最大生命），每 6 秒自动绽放免费回春术。", Special),
];

pub(super) fn tree_nodes(spec: Spec) -> impl Iterator<Item = &'static TalentNode> {
    ALL.iter().filter(move |n| n.spec == spec)
}

pub(super) fn by_id(id: &str) -> Option<&'static TalentNode> {
    ALL.iter().find(|n| n.id == id)
}

#[allow(dead_code)]
pub(super) fn _keep_build_import(_: &Build) {}
