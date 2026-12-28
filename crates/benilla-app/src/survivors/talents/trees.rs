//! The art and grid come from TalentTab and Talent. These milestones belong to Survivors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::survivors) enum Spec {
    Arcane,
    Fire,
    Frost,
    Arms,
    Fury,
    Guard,
    Light,
    Bulwark,
    Retribution,
    Beast,
    Marksman,
    Survival,
    Assassin,
    Combat,
    Subtlety,
    Discipline,
    Holy,
    Shadow,
    Elemental,
    Enhance,
    Tides,
    Affliction,
    Demon,
    Destruction,
    Balance,
    Feral,
    Life,
}

pub(super) struct Milestone {
    pub name: (&'static str, &'static str),
    pub effect: (&'static str, &'static str),
}

pub(super) struct Branch {
    pub spec: Spec,
    pub tab: u32,
    pub zh: &'static str,
    pub spells: &'static [&'static str],
    pub milestones: [Milestone; 3],
}

pub(super) const TREES: &[Branch; 27] = &[
    Branch { spec: Spec::Arcane, tab: 81, zh: "奥术", spells: &["arcane_missiles","arcane_explosion"], milestones: [
        Milestone { name: ("Arcane Concentration", "奥术专注"), effect: ("Every fourth cast cuts all cooldowns by 1s.", "每第4次施法后，所有技能冷却缩短1秒。") },
        Milestone { name: ("Presence of Mind", "气定神闲"), effect: ("Every 14s reset the longest cooldown and gain 35% crit for 4s.", "每14秒刷新最久的冷却，4秒内暴击率提高35%。") },
        Milestone { name: ("Arcane Power", "奥术强化"), effect: ("Every 16s gain 50% damage and 15% haste for 6s.", "每16秒强化6秒，伤害提高50%，急速提高15%。") },
    ]},
    Branch { spec: Spec::Fire, tab: 41, zh: "火焰", spells: &["fireball","flamestrike","fire_blast","blast_wave","pyroblast"], milestones: [
        Milestone { name: ("Ignite", "点燃"), effect: ("Fire hits pool their burn over 4s. Pyroblast doubles it. Fire Blast spreads it.", "火焰伤害积累 4 秒点燃池，炎爆术点燃翻倍，火焰冲击扩散。") },
        Milestone { name: ("Hot Streak", "法术连击"), effect: ("Two consecutive crits or five fire casts launch a free Pyroblast at the strongest foe.", "连续两次暴击或累计5次火焰施法，免费向强敌发射炎爆术。") },
        Milestone { name: ("Fire Impact", "火焰冲撞"), effect: ("Every 8s stun nearby foes for 2s and leave a 4s Flamestrike.", "每8秒在目标脚下引爆，眩晕2秒并留下4秒烈焰风暴。") },
    ]},
    Branch { spec: Spec::Frost, tab: 61, zh: "冰霜", spells: &["frostbolt","frost_nova","blizzard","cone_of_cold","ice_barrier"], milestones: [
        Milestone { name: ("Frostbite", "霜寒刺骨"), effect: ("Frost hits have a 25% chance to freeze for 2s. Deal 60% more to frozen targets.", "冰霜命中有25%几率冻结2秒。对已冻结目标伤害提高60%。") },
        Milestone { name: ("Splitting Ice", "分裂寒冰"), effect: ("Frostbolt hits two more targets. Frost area grows by 25%.", "寒冰箭多击中2个目标，冰霜技能范围提高25%。") },
        Milestone { name: ("Water Elemental", "召唤水元素"), effect: ("A water elemental freezes and shatters targets with twin bolts.", "水元素连发双箭，第一箭冻结敌人，第二箭碎冰溅射。") },
    ]},
    Branch { spec: Spec::Arms, tab: 161, zh: "武器", spells: &["mortal_strike","heroic_strike","sweeping_strikes"], milestones: [
        Milestone { name: ("Deep Wounds", "重伤"), effect: ("Critical hits bleed for 20% per second for 4s.", "暴击附加4秒流血，每秒造成暴击伤害的20%。") },
        Milestone { name: ("Sweeping Strikes", "横扫攻击"), effect: ("Melee hits cleave enemies within 4 yards.", "近战直接命中溅射周围4码的敌人。") },
        Milestone { name: ("Mortal Wounds", "致死创伤"), effect: ("Expose targets for 5s. Double damage below 35% health.", "攻击使敌人易伤5秒。对低于35%生命的敌人伤害翻倍。") },
    ]},
    Branch { spec: Spec::Fury, tab: 164, zh: "狂怒", spells: &["cleave","execute","whirlwind","bloodthirst"], milestones: [
        Milestone { name: ("Enrage", "暴怒"), effect: ("Gain 30% damage for 4s after taking damage.", "受伤后4秒内伤害提高30%。") },
        Milestone { name: ("Flurry", "乱舞"), effect: ("Critical hits grant 20% haste for 4s.", "暴击后4秒内急速提高20%。") },
        Milestone { name: ("Bladestorm", "剑刃风暴"), effect: ("Every 10s spin six times over 3s, striking nearby foes.", "每10秒旋转3秒，对周围敌人连续打击6次。") },
    ]},
    Branch { spec: Spec::Guard, tab: 163, zh: "防护", spells: &["thunder_clap","demoralizing_shout","retaliation","shield_slam"], milestones: [
        Milestone { name: ("Shockwave", "震荡波"), effect: ("Every 7s slam enemies around you and stun them for 1.5s.", "每7秒震击身边敌人并眩晕1.5秒。") },
        Milestone { name: ("Fortification", "坚固"), effect: ("Gain 3 armor and take 15% less damage.", "护甲提高3，每次受击额外减伤15%。") },
        Milestone { name: ("Titan", "泰坦"), effect: ("Gain 35% health and shield for 20% of max health every 12s.", "生命提高35%，每12秒获得最大生命20%的护盾。") },
    ]},
    Branch { spec: Spec::Light, tab: 382, zh: "神圣", spells: &["holy_shock","holy_wrath","exorcism","holy_light"], milestones: [
        Milestone { name: ("Divine Favor", "神恩术"), effect: ("Every 10s heal 10% and gain guaranteed crits for 3s.", "每10秒恢复10%生命并获得3秒必定暴击。") },
        Milestone { name: ("Daybreak", "破晓"), effect: ("Every 6s shock three targets and heal 5%.", "每6秒以神圣震击打击3个目标，回复5%生命。") },
        Milestone { name: ("Gift of Light", "圣光之赐"), effect: ("Every 16s heal 25% and gain immunity for 2s.", "每16秒恢复25%生命，并获得2秒免疫。") },
    ]},
    Branch { spec: Spec::Bulwark, tab: 383, zh: "防护", spells: &["consecration","hammer_of_justice","divine_shield","holy_shield"], milestones: [
        Milestone { name: ("Hallowed Ground", "神圣之地"), effect: ("Consecrate the ground under you for 5s every 8s.", "每8秒在脚下铺设持续5秒的奉献。") },
        Milestone { name: ("Ardent Defender", "炽热防御者"), effect: ("Take 45% less damage below 40% health.", "生命低于40%时受到的伤害降低45%。") },
        Milestone { name: ("Hammer of the Righteous", "正义之锤"), effect: ("Every 4s strike four foes, weakening them for 3s.", "每4秒神锤打击4个敌人并使其虚弱3秒。") },
    ]},
    Branch { spec: Spec::Retribution, tab: 381, zh: "惩戒", spells: &["hammer_of_wrath","judgement","retribution_aura"], milestones: [
        Milestone { name: ("Seal of Command", "命令圣印"), effect: ("Direct hits have a 30% chance to deal 70% additional holy damage.", "直接攻击有30%几率造成额外70%神圣伤害。") },
        Milestone { name: ("Art of War", "战争艺术"), effect: ("Critical hits cut the longest cooldown by 2s, once per second.", "暴击立即使最长冷却缩短2秒，间隔1秒。") },
        Milestone { name: ("Divine Storm", "神圣风暴"), effect: ("Every 5s throw three hammers and sweep the area, draining 8%.", "每 5 秒掷出三柄飞锤并释放圣光风暴，吸取风暴伤害的 8%。") },
    ]},
    Branch { spec: Spec::Beast, tab: 361, zh: "兽王", spells: &["arcane_shot","multi_shot","raptor_strike"], milestones: [
        Milestone { name: ("Tame Beast", "驯服野兽"), effect: ("A wolf follows you and bites nearby foes.", "狼伙伴跟随并持续撕咬附近的敌人。") },
        Milestone { name: ("Frenzy", "狂乱"), effect: ("A tiger joins your wolf. Both pounce and bleed enemies.", "猛虎加入狼群。双兽扑咬并造成流血。") },
        Milestone { name: ("Bestial Wrath", "狂野怒火"), effect: ("Your wolf cleaves. Both of you enrage for 6s every 15s.", "狼的攻击溅射。每15秒人与狼一起狂暴6秒。") },
    ]},
    Branch { spec: Spec::Marksman, tab: 363, zh: "射击", spells: &["aimed_shot","volley","wyvern_sting"], milestones: [
        Milestone { name: ("Piercing Shots", "穿刺射击"), effect: ("Critical shots bleed for 25% per second for 4s.", "射击暴击使敌人流血4秒，每秒造成25%暴击伤害。") },
        Milestone { name: ("Rapid Fire", "急速射击"), effect: ("Every 12s gain 30% haste for 5s.", "每12秒获得5秒急速射击，急速提高30%。") },
        Milestone { name: ("Kill Shot", "杀戮射击"), effect: ("Every 3s snipe the weakest foe for quadruple damage below 30% health.", "每3秒狙击生命比例最低的敌人，低于30%时伤害为4倍。") },
    ]},
    Branch { spec: Spec::Survival, tab: 362, zh: "生存", spells: &["explosive_trap","concussive_shot","serpent_sting","frost_trap","immolation_trap"], milestones: [
        Milestone { name: ("Entrapment", "诱捕"), effect: ("Attacks have an 18% chance to root for 2s.", "攻击有18%几率定身敌人2秒。") },
        Milestone { name: ("Explosive Ammo", "爆炸弹药"), effect: ("Shots explode in a 3-yard radius.", "箭矢命中时产生半径3码的爆炸。") },
        Milestone { name: ("Wyvern Sting", "翼龙钉刺"), effect: ("Every 6s put three foes to sleep for 3s and poison them for 6s.", "每6秒使3个敌人昏睡3秒并中毒6秒。") },
    ]},
    Branch { spec: Spec::Assassin, tab: 182, zh: "刺杀", spells: &["eviscerate","rupture","garrote"], milestones: [
        Milestone { name: ("Deadly Poison", "致命毒药"), effect: ("Stack fast poison. Eviscerate detonates it into a 4s pool.", "每秒跳 3 次的剧毒可叠加。剔骨引爆剧毒，留下 4 秒毒池。") },
        Milestone { name: ("Mutilate", "毁伤"), effect: ("Deal 60% more damage to targets with periodic damage.", "命中带有持续伤害的目标时额外造成60%伤害。") },
        Milestone { name: ("Venom Bloom", "剧毒绽放"), effect: ("Every 4s poisoned foes erupt, hitting others within 3 yards.", "每4秒引爆附近中毒的敌人，波及其周围3码。") },
    ]},
    Branch { spec: Spec::Combat, tab: 181, zh: "战斗", spells: &["blade_flurry","sinister_strike","backstab","kick"], milestones: [
        Milestone { name: ("Blade Flurry", "剑刃乱舞"), effect: ("Melee hits cleave foes within 3 yards.", "近战击中时溅射周围3码的敌人。") },
        Milestone { name: ("Adrenaline Rush", "冲动"), effect: ("Every 14s gain 35% haste for 6s.", "每14秒急速提高35%，持续6秒。") },
        Milestone { name: ("Killing Spree", "杀戮盛筵"), effect: ("Every 8s cut up to five foes, send a blade wave and evade for 1s.", "每 8 秒连斩至多 5 个敌人，挥出剑气波并闪避 1 秒。") },
    ]},
    Branch { spec: Spec::Subtlety, tab: 183, zh: "敏锐", spells: &["gouge","kidney_shot","ambush","hemorrhage"], milestones: [
        Milestone { name: ("Cheat Death", "欺诈死亡"), effect: ("Once per run survive a fatal hit at 20% health with 3s immunity.", "致命伤害改为保留20%生命并免疫3秒，每局一次。") },
        Milestone { name: ("Preparation", "伺机待发"), effect: ("Every 12s reset your automatic defense and cut cooldowns by 2s.", "每12秒刷新自动防御技能，并使所有技能冷却缩短2秒。") },
        Milestone { name: ("Shadow Dance", "暗影之舞"), effect: ("Every 12s push back and slow nearby foes, take 70% less damage and run 40% faster for 3s. +50% damage for 5s.", "每12秒消失，击退减速近敌，减伤70%、加速40%持续3秒，伤害提高50%持续5秒。") },
    ]},
    Branch { spec: Spec::Discipline, tab: 201, zh: "戒律", spells: &["power_word_shield","psychic_scream","flash_heal","devouring_plague"], milestones: [
        Milestone { name: ("Divine Aegis", "神圣庇护"), effect: ("Crits shield for 20% of damage, stacking to 30% of max health.", "暴击时获得相当于伤害20%的护盾，最多叠加至生命的30%。") },
        Milestone { name: ("Rapture", "全神贯注"), effect: ("A broken shield heals 8% and cuts all cooldowns by 2s.", "护盾被击破时恢复8%生命并缩短所有冷却2秒。") },
        Milestone { name: ("Penance", "苦修"), effect: ("Every 5s channel three bolts at the strongest foe, draining 15% each.", "每5秒对强敌连射3道圣光，每道吸血15%。") },
    ]},
    Branch { spec: Spec::Holy, tab: 202, zh: "神圣", spells: &["smite","holy_fire","holy_nova","renew"], milestones: [
        Milestone { name: ("Radiance", "光辉"), effect: ("Release a Holy Nova and heal 6% every 6s.", "每6秒释放神圣新星并恢复6%生命。") },
        Milestone { name: ("Purifying Fire", "净化之焰"), effect: ("Holy spells scorch enemies for 4s.", "神圣技能命中后灼烧敌人4秒。") },
        Milestone { name: ("Chastise", "惩戒"), effect: ("Every 5s smite the three strongest foes, stunning them for 2s.", "每5秒以圣火击晕最强的3个敌人2秒。") },
    ]},
    Branch { spec: Spec::Shadow, tab: 203, zh: "暗影", spells: &["shadow_word_pain","mind_blast","mind_flay"], milestones: [
        Milestone { name: ("Shadow Weaving", "暗影之波"), effect: ("Shadow attacks expose foes for 5s, increasing damage taken by 20%.", "暗影攻击使敌人易伤5秒，承受伤害提高20%。") },
        Milestone { name: ("Shadowy Apparition", "暗影幻灵"), effect: ("+15% crit, +15% more for Pain and Touch, +30% tick speed. Their crits always launch a stronger apparition that bursts within 4.5 yd.", "暴击+15%，痛和触另加15%，跳速+30%。两者暴击必出强化幻灵，撞击时引爆4.5码暗影伤害。") },
        Milestone { name: ("Shadowform", "暗影形态"), effect: ("Shadow spells gain 50% power. Drain 4% of all direct damage.", "暗影技能强度提高50%，所有直接伤害吸血4%。") },
    ]},
    Branch { spec: Spec::Elemental, tab: 261, zh: "元素", spells: &["lightning_bolt","chain_lightning","flame_shock","fire_nova_totem"], milestones: [
        Milestone { name: ("Lightning Overload", "闪电超载"), effect: ("Every third elemental cast launches lightning at three foes.", "每第三次元素法术触发额外的三目标闪电。") },
        Milestone { name: ("Elemental Fury", "元素之怒"), effect: ("Critical damage increases by 40%.", "暴击伤害额外提高40%。") },
        Milestone { name: ("Elemental Mastery", "元素掌握"), effect: ("Every 10s reset the longest cooldown and gain guaranteed crits for 3s.", "每10秒获得3秒必定暴击并刷新最久的冷却。") },
    ]},
    Branch { spec: Spec::Enhance, tab: 263, zh: "增强", spells: &["earth_shock","frost_shock","lightning_shield","stormstrike"], milestones: [
        Milestone { name: ("Rockbiter", "石化入门"), effect: ("Gain 2 armor and deal 25% more damage within 8 yards.", "护甲提高2，8码内伤害提高25%。") },
        Milestone { name: ("Elemental Rend", "元素破甲"), effect: ("Shocks and Lightning Shield expose targets for 5s.", "震击与闪电之盾使目标易伤5秒。") },
        Milestone { name: ("Storm Echo", "风暴回响"), effect: ("Every fourth cast unleashes a storm that stuns for 1s.", "每第四次施法触发风暴，击中附近敌人并眩晕1秒。") },
    ]},
    Branch { spec: Spec::Tides, tab: 262, zh: "恢复", spells: &["searing_totem","magma_totem","chain_heal"], milestones: [
        Milestone { name: ("Call of Elements", "元素召唤"), effect: ("Summon a fire elemental. Totems last 35% longer.", "召唤火元素协助战斗，图腾持续时间提高35%。") },
        Milestone { name: ("Reincarnation", "复生"), effect: ("Once per run return at 50% health with 3s immunity.", "每局首次致命伤害时恢复50%生命并免疫3秒。") },
        Milestone { name: ("Totemic Wrath", "图腾之怒"), effect: ("Double totem speed. Earth and fire sentries chain area bursts.", "图腾射速翻倍。地火守卫驻留在阵地并触发连环爆炸。") },
    ]},
    Branch { spec: Spec::Affliction, tab: 302, zh: "痛苦", spells: &["corruption","curse_of_agony","death_coil","drain_life"], milestones: [
        Milestone { name: ("Nightfall", "夜幕"), effect: ("Every third Affliction cast fires an empowered Shadow Bolt.", "每3次痛苦法术免费施放一发强化暗影箭。") },
        Milestone { name: ("Contagion", "传染"), effect: ("Affliction spells spread to foes within 3 yards.", "痛苦法术向附近3码的敌人传播。") },
        Milestone { name: ("Seed of Corruption", "腐蚀之种"), effect: ("Periodic damage can crit. Infected foes explode on death and spread corruption within 8 yards.", "持续伤害可暴击，感染的敌人死亡时爆炸，向 8 码内传播腐蚀。") },
    ]},
    Branch { spec: Spec::Demon, tab: 303, zh: "恶魔", spells: &["shadow_bolt","hellfire","fear"], milestones: [
        Milestone { name: ("Soul Link", "灵魂链接"), effect: ("Summon a voidwalker to absorb 20% of incoming damage and drain life.", "召唤虚空行者，分担20%伤害并吸取生命。") },
        Milestone { name: ("Legion Gate", "军团之门"), effect: ("Summon a felguard and drop a heavy infernal from the sky.", "召唤恶魔卫士。地狱火从天而降，砸晕附近敌人。") },
        Milestone { name: ("Nathrezim Pact", "纳斯雷兹姆契约"), effect: ("A doomguard descends. Demons deal 60% more damage.", "末日守卫从天而降，所有恶魔伤害提高 60%。") },
    ]},
    Branch { spec: Spec::Destruction, tab: 301, zh: "毁灭", spells: &["immolate","rain_of_fire","searing_pain","shadowburn","conflagrate"], milestones: [
        Milestone { name: ("Shadow Cleave", "暗影顺劈"), effect: ("Shadow Bolt and direct Destruction hits cleave within 4 yards.", "暗影箭与毁灭系直接攻击溅射周围4码。") },
        Milestone { name: ("Conflagrate", "燃烧"), effect: ("Direct hits ignite targets with periodic damage for 80% extra damage.", "直接攻击点燃带有持续伤害的敌人，追加80%伤害。") },
        Milestone { name: ("Rain of Chaos", "混乱之雨"), effect: ("Every 9s rain chaos on the strongest foe for 6s.", "每9秒在强敌脚下召唤6秒混乱火雨。") },
    ]},
    Branch { spec: Spec::Balance, tab: 283, zh: "平衡", spells: &["wrath","moonfire","starfire","hurricane"], milestones: [
        Milestone { name: ("Omen of Clarity", "清晰预兆"), effect: ("Every fourth cast resets the longest cooldown.", "每第4次施法刷新最久的冷却。") },
        Milestone { name: ("Starfall", "星辰坠落"), effect: ("Call down Starfire every 6s. Moonfire ticks on swarmed foes trigger extra Starfall.", "每 6 秒降下星火。虫群削弱目标，双持续伤害叠加时月火额外触发星落。") },
        Milestone { name: ("Force of Nature", "自然之力"), effect: ("Three treants follow you and attack nearby enemies.", "召唤3个树人跟随并攻击附近敌人。") },
    ]},
    Branch { spec: Spec::Feral, tab: 281, zh: "野性", spells: &["thorns","entangling_roots","ferocious_bite","swipe","rake"], milestones: [
        Milestone { name: ("Rake", "斜掠"), effect: ("Hits within 8 yards cause bleeding for 4s.", "8码内的攻击附加4秒流血。") },
        Milestone { name: ("Blood Frenzy", "血之狂暴"), effect: ("Drain 8% against bleeding targets. Crits grant haste for 4s.", "伤害命中流血目标时吸血8%，暴击后获得4秒急速。") },
        Milestone { name: ("Bear and Cat", "巨熊与猎豹"), effect: ("Bear form reduces damage by 40% below half health. Otherwise cat form grants 25% speed and damage.", "半血以下变为巨熊，减伤40%。平时化豹，移速和伤害提高25%。") },
    ]},
    Branch { spec: Spec::Life, tab: 282, zh: "恢复", spells: &["rejuvenation","insect_swarm","regrowth"], milestones: [
        Milestone { name: ("Swiftmend", "迅捷治愈"), effect: ("Heal 20% when below 60% health. 10s cooldown.", "低于60%生命时立即恢复20%，冷却10秒。") },
        Milestone { name: ("Tranquility", "宁静"), effect: ("Every 14s restore 5% health per second for 5s.", "每14秒引导5秒治疗，每秒恢复5%生命。") },
        Milestone { name: ("Tree of Life", "生命之树"), effect: ("Assume tree form. Gain 25% max health and restore 2% per second.", "化身生命之树，最大生命提高25%，每秒额外恢复2%生命。") },
    ]},
];
