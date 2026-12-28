//! Milestone and node combat hooks matching Azeroth Survivors across all 9 classes.
//! All clocks use run time so menus or level-up pauses never advance procs.
use super::{
    trees::{
        Spec::{self, *},
        TREES,
    },
    *,
};
use crate::creature_anim::{move_flags, MovementState};
use crate::survivors::zones::ground::Ground;
use crate::survivors::{
    abilities::{Hit, Params, PendingHits},
    data::{AbilityDef, Effect, Kind},
    enemies::Enemy,
    hero::Hero,
    math::Combat as CombatStats,
    styles,
    units::{self, flat, Fx, UnitSpec},
    Rng, Stats,
};
use std::collections::HashMap;

#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub(in crate::survivors) struct Build {
    pub(in crate::survivors) points: [u8; 27],
    pub(super) lead: u8,
    pub(super) paid: u32,
    #[serde(default)]
    pub(in crate::survivors) nodes: HashMap<String, u8>,
    #[serde(default)]
    pub(super) spell_dmg: HashMap<String, f32>,
    #[serde(default)]
    pub(super) spell_cd: HashMap<String, f32>,
    #[serde(default)]
    pub(super) spell_area: HashMap<String, f32>,
    #[serde(default)]
    pub(in crate::survivors) spell_targets: HashMap<String, usize>,
    #[serde(default)]
    pub(super) spell_hp_dmg: HashMap<String, f32>,
    #[serde(default)]
    pub(super) regen_pct: f32,
    #[serde(default)]
    pub(super) execute_bonus: f32,
    #[serde(default)]
    pub(super) cc_bonus: f32,
    #[serde(default)]
    pub(super) heal_bonus: f32,
    #[serde(default)]
    pub(super) shield_bonus: f32,
    #[serde(default)]
    pub(super) hp_dmg_pct: f32,
    school: [f32; 27],
    /// Timers for periodic milestones and rate-limited procs.
    next: [f32; 22],
    casts: u32,
    kills_acc: u32,
    fire_crits: u8,
    shots: u8,
    #[serde(skip)]
    rage: u8,
    #[serde(skip)]
    combo_points: u8,
    #[serde(skip)]
    soul_shards: u8,
    #[serde(skip)]
    stormstrikes: u8,
    #[serde(skip)]
    pub(in crate::survivors) echo_chain: HashMap<u32, u8>,
    /// Queued free proc casts to fire on next `pulse`.
    #[serde(skip)]
    queued_procs: Vec<QueuedProc>,
    saved_until: f32,
    rapture_until: f32,
    summoned: bool,
    pub(super) shield_last_max: f32,
}

#[derive(Debug, Clone, Copy)]
enum QueuedProc {
    ArcaneExplosion,
    Pyroblast,
    Whirlwind,
    HolyWrath,
    Consecration,
    Exorcism,
    MultiShot,
    AimedShot,
    ImmolationTrap,
    HolyNova,
    MindBlast,
    ShadowBolt,
    Starfire,
    Swipe,
    GhostlyStrike,
    EntanglingRoots,
    ShieldBurst(f32),
    HealNova(f32),
    KillBlast(Vec3, f32, f32, u32),
    FireNova(f32),
    FrostShock(f32),
    FreeEviscerate(f32),
    FreeSoulFire(f32),
    FreeBloodrage(f32),
    FaerieArc(Vec3, f32),
}

fn belongs(spec: Spec, key: &str) -> bool {
    TREES[spec as usize].spells.contains(&key)
}

impl Build {
    pub(super) fn empower(&mut self, spec: Spec, n: f32) {
        self.school[spec as usize] += n;
    }
    pub(super) fn node(&self, id: &str) -> u8 {
        self.nodes.get(id).copied().unwrap_or(0)
    }
    pub(in crate::survivors) fn has_node(&self, id: &str) -> bool {
        self.node(id) > 0
    }
    fn has(&self, spec: Spec, threshold: u8) -> bool {
        self.points[spec as usize] >= threshold
    }
    pub(in crate::survivors) fn empowered_shades(&self) -> bool {
        self.has_node("pri_sha_20") || self.has(Shadow, 20)
    }
    fn due_slot(&mut self, slot: usize, now: f32, cooldown: f32) -> bool {
        if self.next[slot] > now {
            return false;
        }
        self.next[slot] = now + cooldown;
        true
    }
    fn periodic(&self, combat: &mut CombatStats) {
        combat.pain_crit |= self.has(Shadow, 1);
        combat.periodic_crit |= self.has_node("wlk_aff_30") || self.has(Affliction, 30);
        if self.has_node("pri_sha_20") || self.has(Shadow, 20) {
            combat.periodic_speed += 0.25;
        }
        if styles::frostfire(&self.points) {
            combat.periodic_crit = true;
            combat.periodic_speed += 0.25;
        }
    }
    pub(in crate::survivors) fn stats(&self, s: &mut Stats, _now: f32, _hp: f32) {
        self.periodic(&mut s.combat);
        if self.regen_pct > 0. {
            s.regen += s.max_hp * self.regen_pct;
        }
        if self.hp_dmg_pct > 0. {
            s.combat.flat += s.max_hp * self.hp_dmg_pct;
        }
        if self.has_node("dru_fer_30b") {
            s.might *= 1.10;
            s.crit += 0.10;
            s.speed *= 1.15;
        }
        if self.has_node("dru_res_30") {
            s.regen += s.max_hp * 0.015;
        }
    }
    pub(in crate::survivors) fn auras(&self, spells: &mut Vec<u32>) {
        if self.has_node("pri_sha_30") || self.has(Shadow, 30) {
            spells.push(15473);
        }
    }
    pub(in crate::survivors) fn seed(&self) -> bool {
        self.has_node("wlk_aff_30") || self.has(Affliction, 30)
    }
    pub(in crate::survivors) fn totem_period(&self, t: f32) -> f32 {
        if self.has_node("sha_res_30") || self.has(Tides, 30) {
            t * 0.7
        } else {
            t
        }
    }
    pub(in crate::survivors) fn splash(&self, h: &mut Hit) {
        if h.secondary {
            return;
        }
        let Some(d) = data::ABILITIES.iter().find(|a| a.spell == h.spell) else {
            return;
        };
        let radius: f32 = match d.key {
            "frostbolt" if self.has_node("mag_frs_20") => 5.,
            "cleave" | "mortal_strike" | "execute" if self.has_node("war_arm_20") => 4.5,
            "shield_slam" if self.has_node("war_prt_10") => 8.,
            "judgement" if self.has_node("pal_ret_10") => 5.,
            "exorcism" if self.has_node("pal_ret_30") => 5.,
            "auto_shot" if self.has_node("hun_mm_10") => 4.,
            "sinister_strike" | "eviscerate" if self.has_node("rog_cmb_10") => 4.,
            "backstab" | "eviscerate" if self.has_node("rog_sub_30") => 5.,
            "shadow_bolt" if self.has_node("wlk_dst_10") => 4.5,
            _ => 0.,
        };
        h.splash = h.splash.max(radius);
    }
}

/// Returns the starting spell(s) for a new run based on learned Azeroth Survivors milestones.
pub(in crate::survivors) fn starting_spells(
    b: &RunBonuses,
    base_start: &'static str,
) -> Vec<&'static str> {
    let t = &b.talents;
    let mut primary = base_start;
    let mut extras: Vec<&'static str> = Vec::new();
    // Replacement overrides
    if t.has_node("mag_arc_30") {
        primary = "arcane_missiles";
    } else if t.has_node("mag_frs_30") {
        primary = "frostbolt";
    }
    if t.has_node("rog_sub_30") {
        primary = "backstab";
    }
    if t.has_node("pri_sha_20") {
        primary = "shadow_word_pain";
    }
    if t.has_node("sha_enh_10") {
        primary = "rockbiter_weapon";
    }
    if t.has_node("dru_fer_30a") || t.has_node("dru_fer_30b") {
        primary = "shred";
    }
    // Bonus starting spells granted alongside primary
    for (node, spell) in [
        ("mag_fir_30", "pyroblast"),
        ("war_arm_30", "mortal_strike"),
        ("war_fur_30", "whirlwind"),
        ("war_prt_30", "shield_slam"),
        ("pal_hol_10", "holy_shock"),
        ("pal_prt_20", "hammer_of_justice"),
        ("pal_ret_10", "judgement"),
        ("pal_ret_30", "exorcism"),
        ("hun_mm_30", "aimed_shot"),
        ("hun_sv_30", "frost_trap"),
        ("pri_dis_10", "power_word_shield"),
        ("sha_ele_30", "chain_lightning"),
        ("sha_enh_30", "stormstrike"),
        ("sha_res_10", "searing_totem"),
        ("sha_res_30", "magma_totem"),
        ("wlk_aff_30", "corruption"),
        ("wlk_dst_20", "immolate"),
        ("dru_bal_30", "moonfire"),
        ("dru_fer_10", "swipe"),
        ("dru_fer_10", "shred"),
    ] {
        if t.has_node(node) && spell != primary && !extras.contains(&spell) {
            extras.push(spell);
        }
    }
    let mut out = vec![primary];
    out.extend(extras);
    out
}

pub(super) fn passives(b: &mut RunBonuses) {
    let t = &mut b.talents;
    if t.has_node("war_prt_30") {
        b.combat.reduction += 0.10;
    }
    if t.has_node("pal_prt_30") {
        t.hp_dmg_pct += 0.01;
    }
    if t.has_node("dru_fer_10") {
        b.combat.reduction += 0.08;
    }
    if t.has_node("dru_fer_30a") {
        b.combat.reduction += 0.10;
    }
    if t.has_node("pri_sha_30") {
        t.empower(Shadow, 0.25);
    }
    if t.has_node("wlk_dem_10b") {
        b.combat.reduction += 0.05;
    }
    if t.has_node("sha_enh_30") {
        b.combat.leech += 0.01;
    }
}

pub(in crate::survivors) fn modify_cast(b: &RunBonuses, d: &AbilityDef, p: &mut Params) {
    let t = &b.talents;
    if t.lead == 0 && t.nodes.is_empty() {
        return;
    }
    if let Some(tree) = TREES.iter().find(|s| s.spells.contains(&d.key)) {
        let k = 1. + t.school[tree.spec as usize];
        p.dmg *= k;
        p.dot *= k;
    }
    if let Some(&bonus) = t.spell_dmg.get(d.key) {
        p.dmg *= 1. + bonus;
        p.dot *= 1. + bonus;
    }
    if let Some(&cut) = t.spell_cd.get(d.key) {
        p.cooldown *= (1. - cut.min(0.65)).max(0.35);
    }
    if let Some(&area) = t.spell_area.get(d.key) {
        p.radius *= 1. + area;
    }
    if let Some(&extra) = t.spell_targets.get(d.key) {
        p.count += extra;
    }
    if d.kind == Kind::Heal && t.heal_bonus > 0. {
        p.dmg *= 1. + t.heal_bonus;
    }
    if d.kind == Kind::Shield && t.shield_bonus > 0. {
        p.dmg *= 1. + t.shield_bonus;
    }
    // Paladin Holy 10pt: Holy Shock chains to 2 more foes
    if d.key == "holy_shock" && t.has_node("pal_hol_10") {
        p.count += 2;
    }
    // Rogue Combat 30pt (Killing Spree): Sinister Strike hits +1 extra foe
    if d.key == "sinister_strike" && t.has_node("rog_cmb_30") {
        p.count += 1;
    }
    // Priest Holy 30pt (Chastise): Smite hits +1 extra foe
    if d.key == "smite" && t.has_node("pri_hol_30") {
        p.count += 1;
    }
    // Shaman Elemental 20pt (Elemental Fury): Chain Lightning jumps +3 extra foes with zero decay
    if d.key == "chain_lightning" && t.has_node("sha_ele_20") {
        p.count += 3;
    }
    // Shaman Enhancement (Sweeping Storms): Stormstrike hits +1/rank extra foes
    let sweep = usize::from(t.node("sha_enh_13"));
    if d.key == "stormstrike" && sweep > 0 {
        p.count += sweep;
    }
    // Shaman Resto 10pt: totems drop twins (doubles effective output)
    if d.kind == Kind::Totem && t.has_node("sha_res_10") {
        p.dmg *= 1.65;
    }
}

fn reset_spell_cd(r: &mut Run, key: &str) {
    if let Some(o) = r.abilities.iter_mut().find(|o| o.def.key == key) {
        o.cd = 0.;
    }
}

pub(in crate::survivors) fn after_cast(r: &mut Run, d: &AbilityDef) {
    let now = r.elapsed;
    let max_hp = r.stats().max_hp;
    let t = &mut r.bonuses.talents;
    if t.lead == 0 && t.nodes.is_empty() {
        return;
    }
    t.casts = t.casts.wrapping_add(1);

    // Mage Arcane 10pt (Clearcasting): 30% chance on any cast for free Arcane Explosion
    if t.has_node("mag_arc_10") && (t.casts * 37 % 100) < 30 && t.due_slot(0, now, 0.35) {
        t.queued_procs.push(QueuedProc::ArcaneExplosion);
    }
    // Mage Arcane 30pt (Arcane Power): echoes can chain up to 3 extra times
    if t.has_node("mag_arc_30") && r.bonuses.echoes.contains_key(&d.spell) && t.due_slot(1, now, 0.25) {
        if d.key == "arcane_missiles" {
            t.queued_procs.push(QueuedProc::ArcaneExplosion);
        }
    }
    // Hunter MM 20pt (Rapid Fire): every 6 shots triggers free Aimed Shot (max 2/s)
    if t.has_node("hun_mm_20")
        && matches!(
            d.key,
            "auto_shot" | "arcane_shot" | "multi_shot" | "concussive_shot"
        )
    {
        t.shots += 1;
        if t.shots >= 6 && t.due_slot(2, now, 0.5) {
            t.shots = 0;
            t.queued_procs.push(QueuedProc::AimedShot);
        }
    }
    // Shaman Enhancement (Ancestral Fortitude): every 8 Stormstrikes casts free Healing Wave
    let anc = t.node("sha_enh_11");
    if anc > 0 && d.key == "stormstrike" {
        t.stormstrikes += 1;
        if t.stormstrikes >= 8 {
            t.stormstrikes = 0;
            let heal_amt = max_hp * (0.18 * f32::from(anc));
            r.hp = (r.hp + heal_amt).min(max_hp);
        }
    }
    // Shaman Elemental 10pt (Lightning Overload): 40% free recast on Lightning Bolt / Chain Lightning
    if t.has_node("sha_ele_10")
        && matches!(d.key, "lightning_bolt" | "chain_lightning")
        && (t.casts * 41 % 100) < 40
    {
        r.bonuses.echoes.entry(d.spell).or_insert(now + 0.14);
    }
    // Druid Balance 10pt (Omen of Clarity): 18% chance on cast for free Starfire
    if t.has_node("dru_bal_10") && (t.casts * 53 % 100) < 18 && t.due_slot(3, now, 0.45) {
        t.queued_procs.push(QueuedProc::Starfire);
    }
    // Druid Resto 20pt (Tranquility): every heal deals 300% of heal as Nature AoE within 12 yd
    if d.kind == Kind::Heal && t.has_node("dru_res_20") {
        t.queued_procs.push(QueuedProc::HealNova(max_hp * 0.45));
    }
    // Paladin Prot 20pt (Ardent Defender): Consecration grants 8% max HP shield (up to 30% + Blessed Body)
    if d.key == "consecration" && t.has_node("pal_prt_20") {
        let cap = max_hp * (0.30 + 0.03 * f32::from(t.node("pal_prt_11")));
        let add = max_hp * (0.08 + 0.03 * f32::from(t.node("pal_prt_11")));
        r.shield = (r.shield + add).min(cap);
        r.shield_t = r.shield_t.max(10.);
        r.bonuses.talents.shield_last_max = r.shield;
    }
    // Warrior Prot 20pt (Fortification): Shield Slam grants 10% max HP shield (up to 30% + Shield Mastery)
    if d.key == "shield_slam" && r.bonuses.talents.has_node("war_prt_20") {
        let m = f32::from(r.bonuses.talents.node("war_prt_11"));
        let cap = max_hp * (0.30 + 0.04 * m);
        let add = max_hp * (0.10 + 0.04 * m);
        r.shield = (r.shield + add).min(cap);
        r.shield_t = r.shield_t.max(10.);
        r.bonuses.talents.shield_last_max = r.shield;
    }
    // Druid Resto 30pt (Tree of Life): overhealing converts into shield up to 20% max HP
    if d.kind == Kind::Heal && r.bonuses.talents.has_node("dru_res_30") && r.hp >= max_hp * 0.9 {
        let cap = max_hp * 0.20;
        r.shield = (r.shield + max_hp * 0.10).min(cap);
        r.shield_t = r.shield_t.max(8.);
    }
}

pub(in crate::survivors) fn modify_damage_taken(_r: &Run, dmg: f32) -> f32 {
    dmg
}

pub(in crate::survivors) fn on_wound(r: &mut Run, dmg: f32, broken: bool) {
    let now = r.elapsed;
    let max = r.stats().max_hp;
    // Shield-break procs (Priest Disc 10/20, Paladin Prot 30)
    if broken {
        let burst = r.bonuses.talents.shield_last_max.max(max * 0.25);
        if r.bonuses.talents.has_node("pri_dis_10") {
            r.bonuses.talents.queued_procs.push(QueuedProc::ShieldBurst(burst * 0.5));
        }
        if r.bonuses.talents.has_node("pal_prt_30") {
            r.bonuses.talents.queued_procs.push(QueuedProc::ShieldBurst(burst * 0.5));
        }
        if r.bonuses.talents.has_node("pri_dis_20") && now >= r.bonuses.talents.rapture_until {
            r.bonuses.talents.rapture_until = now + 15.;
            r.shield = max * 0.45;
            r.shield_t = 12.;
            r.bonuses.talents.shield_last_max = r.shield;
        }
    }
    // Reactive melee counter procs (Hunter Counterattack, Rogue Riposte, Druid Furor & Nature's Grasp)
    if dmg > 0. {
        let t = &mut r.bonuses.talents;
        if t.node("hun_sv_13") > 0 && t.due_slot(4, now, 3.5) {
            t.queued_procs.push(QueuedProc::ImmolationTrap);
        }
        if t.node("rog_cmb_13") > 0 && t.due_slot(5, now, 2.5) {
            t.queued_procs.push(QueuedProc::GhostlyStrike);
        }
        if t.node("dru_fer_04") > 0 && t.due_slot(6, now, 2.0) {
            t.queued_procs.push(QueuedProc::Swipe);
        }
        if t.node("dru_bal_02") > 0 && t.due_slot(7, now, 4.0) {
            t.queued_procs.push(QueuedProc::EntanglingRoots);
        }
    }
    // Cheat Death / Last Stand / Divine Intervention / Reincarnation
    if r.hp <= 0. && now >= r.bonuses.talents.saved_until {
        if r.bonuses.talents.has_node("war_prt_12") {
            r.bonuses.talents.saved_until = now + 90.;
            r.hp = max * 0.40;
            r.shield = max * 0.10;
            r.shield_t = 8.;
        } else if r.bonuses.talents.has_node("pal_prt_12") {
            r.bonuses.talents.saved_until = now + 90.;
            r.hp = max * 0.30;
            r.immune_t = 4.;
            r.bonuses.talents.queued_procs.push(QueuedProc::Consecration);
        } else if r.bonuses.talents.has_node("rog_sub_10") {
            r.bonuses.talents.saved_until = now + 150.;
            r.hp = max * 0.25;
            r.immune_t = 3.;
        } else if r.bonuses.talents.has_node("sha_res_20") {
            r.bonuses.talents.saved_until = now + 120.;
            r.hp = max * 0.50;
            r.immune_t = 2.;
        }
    }
}

/// Called on every DoT tick for tick-triggered milestones (Shadowy Apparitions & Nightfall).
pub(in crate::survivors) fn on_dot_tick(r: &mut Run, spell: u32, rng: &mut Rng) {
    let now = r.elapsed;
    let t = &mut r.bonuses.talents;
    if spell == styles::PAIN
        && t.has_node("pri_sha_20")
        && rng.f32() < 0.04
        && t.due_slot(12, now, 0.5)
    {
        t.queued_procs.push(QueuedProc::MindBlast);
    }
    if spell == 172
        && t.has_node("wlk_aff_10")
        && rng.f32() < 0.02
        && t.due_slot(13, now, 0.5)
    {
        t.queued_procs.push(QueuedProc::ShadowBolt);
    }
}

/// Called when an enemy dies so kill-triggered milestones & signature spells fire cleanly.
pub(in crate::survivors) fn on_kill(
    r: &mut Run,
    pos: Vec3,
    victim_max_hp: f32,
    had_dot: bool,
    was_marked: bool,
    rng: &mut Rng,
) {
    let now = r.elapsed;
    let has_redemption = r.abilities.iter().any(|o| o.def.key == "redemption");
    let has_soul_fire = r.abilities.iter().any(|o| o.def.key == "soul_fire");
    let skill_dmg = r.stats().skill_damage(1.0);
    let t = &mut r.bonuses.talents;
    t.kills_acc = t.kills_acc.wrapping_add(1);

    // Hunter's Mark death explosion (8 yd Arcane blast, 2s CD)
    if was_marked && t.due_slot(16, now, 2.0) {
        t.queued_procs
            .push(QueuedProc::KillBlast(pos, 8., skill_dmg * 110., 1130));
    }
    // Paladin Redemption: 10% on kill to erupt Holy light within 8 yd (max 2/s)
    if has_redemption && rng.f32() < 0.10 && t.due_slot(17, now, 0.5) {
        t.queued_procs
            .push(QueuedProc::KillBlast(pos, 8., skill_dmg * 48., 7328));
    }
    // Warlock Soul Fire: collect 1 Soul Shard per kill (1.2s CD); at 5 shards blast strongest foe!
    if has_soul_fire && t.due_slot(18, now, 1.2) {
        t.soul_shards = t.soul_shards.saturating_add(1);
        if t.soul_shards >= 5 {
            t.soul_shards = 0;
            t.queued_procs.push(QueuedProc::FreeSoulFire(skill_dmg * 220.));
        }
    }

    // Warrior Fury 10pt (Enrage): every 7 kills free Whirlwind
    if t.has_node("war_fur_10") && t.kills_acc.is_multiple_of(7) && t.due_slot(8, now, 0.4) {
        t.queued_procs.push(QueuedProc::Whirlwind);
    }
    // Rogue Combat 20pt (Adrenaline Rush): every 20 kills free Adrenaline Rush
    if t.has_node("rog_cmb_20") && t.kills_acc.is_multiple_of(20) {
        r.buff_haste = (0.60, now + 11.);
    }
    // Kill-explosion capstones (rate-limited for performance and balance)
    if t.has_node("mag_fir_30") && t.due_slot(9, now, 0.34) {
        t.queued_procs
            .push(QueuedProc::KillBlast(pos, 6., victim_max_hp * 0.25, 11103));
    } else if t.has_node("hun_sv_20") && t.due_slot(9, now, 0.4) {
        t.queued_procs
            .push(QueuedProc::KillBlast(pos, 6., victim_max_hp * 0.20, 13795));
    } else if t.has_node("rog_ass_30") && had_dot && t.due_slot(9, now, 0.4) {
        t.queued_procs
            .push(QueuedProc::KillBlast(pos, 7., victim_max_hp * 0.15, 2818));
    } else if t.has_node("pri_sha_30") && had_dot && t.due_slot(9, now, 0.4) {
        t.queued_procs
            .push(QueuedProc::KillBlast(pos, 6., victim_max_hp * 0.04, 15473));
    } else if t.has_node("wlk_aff_30") && had_dot && t.due_slot(9, now, 0.4) {
        t.queued_procs
            .push(QueuedProc::KillBlast(pos, 6., victim_max_hp * 0.03, 172));
    }
}

pub(in crate::survivors) fn impact(
    r: &mut Run,
    h: &mut Hit,
    e: &mut Enemy,
    pos: Vec3,
    _distance: f32,
    rng: &mut Rng,
) {
    let now = r.elapsed;
    if e.hunters_mark {
        h.damage *= 1.20;
        h.dot *= 1.20;
    } else if e.exposed_until > now {
        h.damage *= 1.15;
        h.dot *= 1.15;
    }
    let key = data::ABILITIES
        .iter()
        .find(|d| d.spell == h.spell)
        .map_or("", |d| d.key);
    let max_hp = r.stats().max_hp;
    let skill_unit = r.stats().skill_damage(1.0);
    let has_poly = r.abilities.iter().any(|o| o.def.key == "polymorph");
    let has_bloodrage = r.abilities.iter().any(|o| o.def.key == "bloodrage");
    let has_seal_fate = r.abilities.iter().any(|o| o.def.key == "seal_fate");
    let has_shield = r.shield > 0. && r.shield_t > 0.;

    // Signature spell hooks (work even with 0 talent points!)
    // 1. Mage Polymorph: hitting a sheeped enemy detonates for 15% max HP Arcane AoE (7 yd);
    //    otherwise any non-secondary spell has 12% chance (3s CD) to sheep non-boss foes.
    if h.damage > 0. && !h.secondary {
        if e.sheep_until > now && h.spell != 118 {
            e.sheep_until = 0.;
            e.root_t = 0.;
            let blast = (e.max_hp * 0.15).min(max_hp * 3.0);
            r.bonuses
                .talents
                .queued_procs
                .push(QueuedProc::KillBlast(pos, 7., blast, 118));
        } else if has_poly
            && !e.boss
            && !e.elite
            && rng.f32() < 0.12
            && r.bonuses.talents.due_slot(19, now, 3.0)
        {
            e.sheep_until = now + 10.;
            e.root_t = e.root_t.max(10.);
            h.mark = 118;
            h.mark_dur = 10.;
        }
    }
    // 2. Druid Faerie Fire: mark target; hitting marked target arcs 80% dmg to 2 nearby foes (4/s)
    if key == "faerie_fire" {
        e.faerie_fire = true;
    } else if h.damage > 0.
        && !h.secondary
        && e.faerie_fire
        && r.bonuses.talents.due_slot(20, now, 0.25)
    {
        let arc = (h.damage * 0.80).min(max_hp * 2.0);
        r.bonuses
            .talents
            .queued_procs
            .push(QueuedProc::FaerieArc(pos, arc));
    }
    // 3. Warrior Bloodrage: hits build 2 rage (cap 10/s); at 100 rage erupts 9 yd burst!
    if has_bloodrage && h.damage > 0. && !h.secondary && r.bonuses.talents.due_slot(21, now, 0.2) {
        r.bonuses.talents.rage = r.bonuses.talents.rage.saturating_add(2);
        if r.bonuses.talents.rage >= 100 {
            r.bonuses.talents.rage = 0;
            r.bonuses
                .talents
                .queued_procs
                .push(QueuedProc::FreeBloodrage(skill_unit * 80.));
        }
    }
    // 4. Rogue Seal Fate: hits build 1 CP (crits 2 CP, cap 2/s); at 5 CP fires free Eviscerate!
    if has_seal_fate && h.damage > 0. && !h.secondary {
        let gain = if h.crit { 2 } else { 1 };
        r.bonuses.talents.combo_points = r.bonuses.talents.combo_points.saturating_add(gain);
        if r.bonuses.talents.combo_points >= 5 {
            r.bonuses.talents.combo_points = 0;
            r.bonuses
                .talents
                .queued_procs
                .push(QueuedProc::FreeEviscerate(skill_unit * 95.));
        }
    }
    // 5. Rogue Ghostly Strike: every hit grants stacking absorb shield up to 40% max HP
    if key == "ghostly_strike" && h.damage > 0. {
        let cap = max_hp * 0.40;
        r.shield = (r.shield + max_hp * 0.08).min(cap);
        r.shield_t = r.shield_t.max(8.);
    }
    // 6. Hunter's Mark sets persistent mark on target
    if key == "hunters_mark" {
        e.hunters_mark = true;
        e.exposed_until = e.exposed_until.max(now + 12.);
    }

    let t = &mut r.bonuses.talents;
    if t.lead == 0 && t.nodes.is_empty() {
        return;
    }
    // Small-node conditional damage multipliers
    if has_shield && (t.has_node("war_prt_20") || t.has_node("pal_prt_20")) {
        h.damage *= 1.20;
    }
    if t.execute_bonus > 0. && e.hp < e.max_hp * 0.30 {
        h.damage *= 1. + t.execute_bonus;
    }
    if t.cc_bonus > 0. && (e.root_t > 0. || e.stun_t > 0. || e.slow_t > 0. || e.fear_t > 0.) {
        h.damage *= 1. + t.cc_bonus;
    }
    if h.damage > 0. {
        if let Some(&pct) = t.spell_hp_dmg.get(key) {
            h.damage += max_hp * pct;
        }
        // Target max-HP bonus hits (Warrior Titan, Paladin Prot 30, Priest Shadow Weaving)
        if key == "shield_slam" && t.has_node("war_prt_30") {
            h.damage += (e.max_hp * 0.02).min(max_hp * 4.);
        }
        if key == "hammer_of_justice" && t.has_node("pal_prt_30") {
            h.damage += (e.max_hp * 0.015).min(max_hp * 3.);
        }
        if t.has_node("pri_sha_10") && belongs(Shadow, key) {
            h.damage += (e.max_hp * 0.005).min(max_hp * 2.);
        }
    }
    // Instant double-strike milestones (Warrior Flurry +40%, Rogue Mutilate +50%)
    if t.has_node("war_fur_20") && matches!(key, "whirlwind" | "bloodthirst") {
        h.damage *= 1.40;
    }
    if t.has_node("rog_ass_20") && matches!(key, "sinister_strike" | "backstab") {
        h.damage *= 1.50;
    }
    // Mage Frost 10pt (Frostbite): 40% freeze 1.5s
    if t.has_node("mag_frs_10") && belongs(Frost, key) && rng.f32() < 0.40 {
        e.root_t = e.root_t.max(if e.boss { 0.4 } else { 1.5 });
        h.mark = 122;
        h.mark_dur = e.root_t;
    }
    // Mage Fire small node Impact (2%/rank stun 1s) & Priest Shadow Blackout (2%/rank stun 1.5s)
    let fire_stun = f32::from(t.node("mag_fir_02")) * 0.02;
    if fire_stun > 0. && belongs(Fire, key) && rng.f32() < fire_stun {
        e.stun_t = e.stun_t.max(if e.boss { 0.25 } else { 1.0 });
    }
    let sha_stun = f32::from(t.node("pri_sha_02")) * 0.02;
    if sha_stun > 0. && belongs(Shadow, key) && rng.f32() < sha_stun {
        e.stun_t = e.stun_t.max(if e.boss { 0.3 } else { 1.5 });
    }
    // Hunter Survival 10pt (Entrapment): traps 50% root 2s
    if t.has_node("hun_sv_10") && matches!(key, "frost_trap" | "immolation_trap") && rng.f32() < 0.50 {
        e.root_t = e.root_t.max(if e.boss { 0.5 } else { 2.0 });
    }
    // Shaman Enhancement 20pt (Elemental Rend): expose target +10% for 4s
    if t.has_node("sha_enh_20") && matches!(key, "rockbiter_weapon" | "stormstrike") {
        e.exposed_until = e.exposed_until.max(now + 4.);
    }
    // Hunter's Mark exposes target
    if key == "hunters_mark" {
        e.exposed_until = e.exposed_until.max(now + 8.);
    }

    // DoT-applying milestones (Ignite, Deep Wounds, Deadly Poison, Purifying Fire, Nightfall, Rake, Blood Frenzy)
    if h.damage > 0. && !h.secondary {
        let mut add_bleed = |spell: u32, total_frac: f32, secs: f32| {
            let mut combat = r.bonuses.combat;
            r.bonuses.talents.periodic(&mut combat);
            let freq = if spell == styles::POISON { 3. } else { 1. };
            let dur = secs * (1. + combat.duration);
            e.add_dot(enemies::Dot {
                spell,
                unit: 0.,
                dps: (h.damage * total_frac) / secs.max(1.) / freq,
                left: dur,
                tick: combat.period() / freq,
            });
        };
        if r.bonuses.talents.has_node("mag_fir_10") && belongs(Fire, key) && h.crit {
            add_bleed(styles::IGNITE, 0.80, 4.);
        }
        if r.bonuses.talents.has_node("war_arm_10") && h.crit {
            add_bleed(12721, 0.80, 4.);
        }
        if r.bonuses.talents.has_node("rog_ass_10") {
            add_bleed(styles::POISON, 0.40, 4.);
        }
        if r.bonuses.talents.has_node("pri_hol_20") && matches!(key, "smite" | "holy_fire") && h.crit {
            add_bleed(14914, 0.30, 6.);
        }
        if r.bonuses.talents.has_node("wlk_aff_10") && key == "shadow_bolt" {
            add_bleed(172, 0.40, 8.);
        }
        if r.bonuses.talents.has_node("dru_fer_10") && matches!(key, "swipe" | "shred") {
            add_bleed(779, 1.0, 6.);
        }
        if r.bonuses.talents.has_node("dru_fer_20") && h.crit {
            add_bleed(5221, 1.0, 6.);
        }
    }

    // Crit-triggered & hit-triggered proc queues
    if h.damage > 0. && !h.secondary {
        let t = &mut r.bonuses.talents;
        // Mage Fire 20pt (Hot Streak): every 4th Fire crit casts free Pyroblast (max 2/s)
        if h.crit && t.has_node("mag_fir_20") && belongs(Fire, key) {
            t.fire_crits += 1;
            if t.fire_crits >= 4 && t.due_slot(10, now, 0.5) {
                t.fire_crits = 0;
                t.queued_procs.push(QueuedProc::Pyroblast);
            }
        }
        // Paladin Holy 20pt (Daybreak): Holy Shock crit triggers free Holy Wrath (3s CD)
        if h.crit && t.has_node("pal_hol_20") && key == "holy_shock" && t.due_slot(11, now, 3.) {
            t.queued_procs.push(QueuedProc::HolyWrath);
        }
        // Paladin Prot 10pt (Hallowed Ground): Hammer of Justice drops free Consecration (4s CD)
        if t.has_node("pal_prt_10") && key == "hammer_of_justice" && t.due_slot(12, now, 4.) {
            t.queued_procs.push(QueuedProc::Consecration);
        }
        // Paladin Ret 20pt (Art of War): 15% on crit for free Exorcism (1s CD)
        if h.crit && t.has_node("pal_ret_20") && rng.f32() < 0.15 && t.due_slot(13, now, 1.) {
            t.queued_procs.push(QueuedProc::Exorcism);
        }
        // Priest Holy 30pt (Chastise): Smite crit triggers free Holy Nova
        if h.crit && t.has_node("pri_hol_30") && key == "smite" && t.due_slot(14, now, 0.5) {
            t.queued_procs.push(QueuedProc::HolyNova);
        }
        // Shaman Enhancement proc engine (Windfury, Flametongue, Frostbrand, Storm Echo)
        let storm_echo = t.has_node("sha_enh_30");
        let wf = t.node("sha_enh_06");
        if wf > 0
            && matches!(key, "rockbiter_weapon" | "stormstrike")
            && rng.f32() < 0.10 * f32::from(wf)
        {
            h.damage *= 2.20;
            if storm_echo && rng.f32() < 0.05 {
                h.damage *= 1.50;
            }
        }
        let ft = t.node("sha_enh_07");
        if ft > 0 && key == "rockbiter_weapon" && rng.f32() < 0.05 * f32::from(ft) {
            let bonus = 1. + 0.10 * f32::from(ft);
            t.queued_procs.push(QueuedProc::FireNova(bonus));
            if storm_echo && rng.f32() < 0.05 {
                t.queued_procs.push(QueuedProc::FireNova(bonus));
            }
        }
        let fb = t.node("sha_enh_08");
        if fb > 0 && key == "stormstrike" && rng.f32() < 0.10 * f32::from(fb) {
            t.queued_procs.push(QueuedProc::FrostShock(1.0));
            if storm_echo && rng.f32() < 0.05 {
                t.queued_procs.push(QueuedProc::FrostShock(1.0));
            }
        }
        // Warlock Destruction 20pt (Conflagrate): Shadow Bolt / Searing Pain detonate Immolated foes (6 yd, 15%)
        if t.has_node("wlk_dst_20")
            && matches!(key, "shadow_bolt" | "searing_pain")
            && e.dots.iter().any(|d| d.spell == 348)
        {
            t.queued_procs
                .push(QueuedProc::KillBlast(pos, 6., h.damage * 0.15, 348));
        }
        // Warrior Arms 30pt (Mortal Wounds): MS/Execute crit resets CD (1s CD)
        let reset_war = h.crit
            && t.has_node("war_arm_30")
            && matches!(key, "mortal_strike" | "execute")
            && t.due_slot(15, now, 1.);
        // Hunter MM 30pt (Kill Shot): Aimed Shot crit resets CD (2s CD)
        let reset_hun = h.crit
            && t.has_node("hun_mm_30")
            && key == "aimed_shot"
            && t.due_slot(15, now, 2.);
        if reset_war || reset_hun {
            reset_spell_cd(r, key);
        }
    }
}

#[derive(Component)]
pub(in crate::survivors) struct Ally {
    spec: Spec,
    slot: usize,
    spell: u32,
    next: f32,
    damage: f32,
    delay: f32,
    landing: Option<f32>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(in crate::survivors) struct SavedAlly {
    slot: usize,
    next: f32,
    landing: Option<f32>,
    pub(in crate::survivors) at: [f32; 3],
}
impl Ally {
    pub(in crate::survivors) fn saved(&self, p: Vec3) -> SavedAlly {
        SavedAlly {
            slot: self.slot,
            next: self.next,
            landing: self.landing,
            at: p.to_array(),
        }
    }
}
impl SavedAlly {
    pub(in crate::survivors) fn spawn(self, cmd: &mut Commands, r: &mut Run) {
        let Some((spec, display, spell, damage, delay)) =
            allies(&r.bonuses.talents).get(self.slot).copied()
        else {
            return;
        };
        let who = units::spawn_unit(
            cmd,
            &UnitSpec {
                serial: r.guid(),
                display,
                scale: if matches!(display, 68 | 169) { 1.15 } else { 0.75 },
                level: 60,
                faction: units::FACTION_FRIENDLY,
                bytes0: 0,
                weapons: &[],
                sheath: 0,
            },
            self.at.into(),
            0.,
        );
        cmd.entity(who).insert(Ally {
            spec,
            slot: self.slot,
            spell,
            next: self.next,
            damage,
            delay,
            landing: self.landing,
        });
    }
}

/// Follower models are real local 1.12.1 CreatureDisplayInfo records.
pub(super) fn allies(t: &Build) -> Vec<(Spec, u32, u32, f32, f32)> {
    let mut group = Vec::new();
    if t.has_node("mag_frs_30") {
        group.push((Frost, 110, 116, 26., 1.4));
    }
    if t.has_node("hun_bm_10") {
        group.push((Beast, 161, 1515, 20., 1.2));
    }
    if t.has_node("hun_bm_30") {
        group.push((Beast, 320, 1515, 26., 1.0));
    }
    if t.node("wlk_dem_01") > 0 {
        group.push((Demon, 4449, 133, 14., 1.4));
    }
    if t.has_node("wlk_dem_10a") {
        group.push((Demon, 850, 6789, 24., 1.2));
    }
    if t.has_node("wlk_dem_10b") {
        group.push((Demon, 1130, 6789, 20., 1.4));
    }
    if t.has_node("wlk_dem_20") {
        group.push((Demon, 5047, 6789, 22., 1.3));
    }
    if t.has_node("wlk_dem_12") {
        group.push((Demon, 169, 23056, 36., 1.5));
    }
    if t.has_node("wlk_dem_30a") || t.has_node("wlk_dem_30b") {
        group.push((Demon, 68, 686, 48., 1.5));
    }
    if t.has_node("dru_bal_30") {
        group.extend([(Balance, 864, 5176, 18., 1.5); 2]);
    }
    group
}

#[allow(clippy::too_many_arguments)]
pub(in crate::survivors) fn pulse(
    mut cmds: Commands,
    mut r: ResMut<Run>,
    hero: Query<(Entity, &Transform), With<Hero>>,
    enemies: Query<(Entity, &Transform, &Enemy)>,
    mut fx: Fx,
    mut hits: MessageWriter<Hit>,
    mut pending: ResMut<PendingHits>,
) {
    if (r.bonuses.talents.lead == 0
        && r.bonuses.talents.nodes.is_empty()
        && r.bonuses.talents.queued_procs.is_empty())
        || r.dead_t.is_some()
        || r.hp <= 0.
    {
        return;
    }
    let Ok((me, tf)) = hero.single() else { return };
    let pos = tf.translation;
    let now = r.elapsed;
    if !r.bonuses.talents.summoned {
        r.bonuses.talents.summoned = true;
        for (slot, (spec, display, spell, damage, delay)) in
            allies(&r.bonuses.talents).into_iter().enumerate()
        {
            let heavy = matches!(display, 68 | 169);
            let who = units::spawn_unit(
                &mut cmds,
                &UnitSpec {
                    serial: r.guid(),
                    display,
                    scale: if heavy { 1.15 } else { 0.75 },
                    level: 60,
                    faction: units::FACTION_FRIENDLY,
                    bytes0: 0,
                    weapons: &[],
                    sheath: 0,
                },
                if heavy { pos + Vec3::Y * 14. } else { pos },
                0.,
            );
            cmds.entity(who).insert(Ally {
                spec,
                slot,
                spell,
                landing: heavy.then_some(now + 0.8),
                next: now + 0.3,
                damage,
                delay,
            });
        }
    }

    let stats = r.stats();
    let cap = stats.max_hp;
    let mut heal = 0.;

    // Periodic self-heals & defensive milestones
    if r.hp < cap * 0.40 && r.bonuses.talents.has_node("dru_res_10") && r.bonuses.talents.due_slot(0, now, 8.) {
        heal += 0.35;
        fx.cast(me, 8936, &[me], None);
    }
    if r.bonuses.talents.has_node("dru_res_30") && r.bonuses.talents.due_slot(1, now, 6.) {
        r.heals.push((774, cap * 0.04, 6.));
        if r.bonuses.talents.has_node("dru_res_20") {
            r.bonuses.talents.queued_procs.push(QueuedProc::HealNova(cap * 0.35));
        }
        fx.impact(me, 774);
    }

    // Gather nearby foes for offensive procs and periodic capstones
    let mut foes: Vec<_> = enemies
        .iter()
        .filter(|(_, _, e)| !e.dead)
        .map(|(e, tf, foe)| (e, tf.translation, foe, hero::reach(pos, tf.translation)))
        .filter(|(_, _, _, dist)| *dist <= 32.)
        .collect();
    foes.sort_unstable_by(|a, b| a.3.total_cmp(&b.3));

    let procs = std::mem::take(&mut r.bonuses.talents.queued_procs);
    if !foes.is_empty() {
        let strongest = *foes
            .iter()
            .max_by(|a, b| a.2.hp.total_cmp(&b.2.hp))
            .unwrap();
        let mut fire =
            |spell: u32, target: Entity, dmg: f32, effect: Effect, splash: f32, delay: f32| {
                let mut h = Hit::direct(spell, target, dmg, false);
                h.secondary = true;
                h.effect = effect;
                h.splash = splash;
                h.color = units::COLOR_SPELL;
                if delay <= 0. {
                    hits.write(h);
                } else {
                    pending.0.push((now + delay, h));
                }
            };

        for proc in procs {
            match proc {
                QueuedProc::ArcaneExplosion => {
                    fx.cast(me, 1449, &[], None);
                    for f in foes.iter().take_while(|f| f.3 <= 9. * stats.area) {
                        fire(12536, f.0, stats.skill_damage(16.), Effect::None, 0., 0.);
                    }
                }
                QueuedProc::Pyroblast => {
                    fx.cast(me, 11366, &[strongest.0], None);
                    fire(11366, strongest.0, stats.skill_damage(85.), Effect::None, 3., 0.22);
                }
                QueuedProc::Whirlwind => {
                    fx.cast(me, 1680, &[], None);
                    for f in foes.iter().take_while(|f| f.3 <= 8. * stats.area) {
                        fire(1680, f.0, stats.skill_damage(26.), Effect::None, 0., 0.);
                    }
                }
                QueuedProc::HolyWrath => {
                    fx.cast(me, 2812, &[], None);
                    for f in foes.iter().take_while(|f| f.3 <= 12. * stats.area) {
                        fire(2812, f.0, stats.skill_damage(28.), Effect::None, 0., 0.);
                    }
                }
                QueuedProc::Consecration => {
                    crate::survivors::abilities::trigger_area(
                        &mut cmds,
                        &mut r,
                        &mut fx,
                        me,
                        "consecration",
                        pos,
                        6.,
                    );
                }
                QueuedProc::Exorcism => {
                    fx.cast(me, 879, &[strongest.0], None);
                    fire(879, strongest.0, stats.skill_damage(52.), Effect::None, 3., 0.1);
                }
                QueuedProc::MultiShot => {
                    for f in foes.iter().take(3) {
                        fx.cast(me, 2643, &[f.0], None);
                        fire(2643, f.0, stats.skill_damage(18.), Effect::None, 0., 0.12);
                    }
                }
                QueuedProc::AimedShot => {
                    fx.cast(me, 19434, &[strongest.0], None);
                    fire(19434, strongest.0, stats.skill_damage(78.), Effect::None, 0., 0.12);
                }
                QueuedProc::ImmolationTrap => {
                    crate::survivors::abilities::trigger_area(
                        &mut cmds,
                        &mut r,
                        &mut fx,
                        me,
                        "immolation_trap",
                        pos,
                        6.,
                    );
                }
                QueuedProc::HolyNova => {
                    fx.cast(me, 15237, &[], None);
                    for f in foes.iter().take_while(|f| f.3 <= 10. * stats.area) {
                        fire(15237, f.0, stats.skill_damage(22.), Effect::Drain(0.1), 0., 0.);
                    }
                }
                QueuedProc::MindBlast => {
                    fx.cast(me, 8092, &[strongest.0], None);
                    fire(15473, strongest.0, stats.skill_damage(42.), Effect::None, 3., 0.1);
                }
                QueuedProc::ShadowBolt => {
                    fx.cast(me, 686, &[strongest.0], None);
                    fire(686, strongest.0, stats.skill_damage(38.), Effect::None, 0., 0.15);
                }
                QueuedProc::Starfire => {
                    fx.cast(me, 2912, &[strongest.0], None);
                    fire(2912, strongest.0, stats.skill_damage(58.), Effect::None, 0., 0.05);
                }
                QueuedProc::Swipe => {
                    fx.cast(me, 779, &[], None);
                    for f in foes.iter().take_while(|f| f.3 <= 7. * stats.area) {
                        fire(779, f.0, stats.skill_damage(24.), Effect::None, 0., 0.);
                    }
                }
                QueuedProc::GhostlyStrike => {
                    fx.impact(foes[0].0, 14278);
                    fire(14278, foes[0].0, stats.skill_damage(34.), Effect::Drain(0.15), 0., 0.);
                }
                QueuedProc::EntanglingRoots => {
                    for f in foes.iter().take(2) {
                        fx.impact(f.0, 339);
                        fire(339, f.0, stats.skill_damage(16.), Effect::Root(2.5), 0., 0.);
                    }
                }
                QueuedProc::ShieldBurst(dmg) => {
                    fx.cast(me, 15237, &[], None);
                    for f in foes.iter().take_while(|f| f.3 <= 10.) {
                        fire(15237, f.0, dmg, Effect::None, 0., 0.);
                    }
                }
                QueuedProc::HealNova(dmg) => {
                    fx.cast(me, 774, &[], None);
                    for f in foes.iter().take_while(|f| f.3 <= 12.) {
                        fire(774, f.0, dmg * 3., Effect::None, 0., 0.);
                    }
                }
                QueuedProc::KillBlast(at, radius, dmg, spell) => {
                    for f in &foes {
                        if flat(f.1 - at).length() <= radius {
                            fx.impact(f.0, spell);
                            fire(spell, f.0, dmg.min(cap * 8.), Effect::None, 0., 0.);
                        }
                    }
                }
                QueuedProc::FireNova(mult) => {
                    fx.cast(me, 1535, &[], None);
                    for f in foes.iter().take_while(|f| f.3 <= 12. * stats.area) {
                        fire(1535, f.0, stats.skill_damage(29.) * mult, Effect::None, 0., 0.);
                    }
                }
                QueuedProc::FrostShock(mult) => {
                    for f in foes.iter().take(3) {
                        fx.impact(f.0, 8056);
                        fire(
                            8056,
                            f.0,
                            stats.skill_damage(42.) * mult,
                            Effect::Slow(0.5, 4.),
                            0.,
                            0.,
                        );
                    }
                }
                QueuedProc::FreeEviscerate(dmg) => {
                    if let Some(target) = foes
                        .iter()
                        .filter(|f| f.3 <= 9.)
                        .max_by(|a, b| a.2.hp.total_cmp(&b.2.hp))
                    {
                        let mult = if target.2.hp < target.2.max_hp * 0.30 {
                            2.0
                        } else {
                            1.0
                        };
                        fx.impact(target.0, 2098);
                        fire(2098, target.0, dmg * mult, Effect::None, 0., 0.);
                    }
                }
                QueuedProc::FreeSoulFire(dmg) => {
                    fx.cast(me, 6353, &[strongest.0], None);
                    fire(6353, strongest.0, dmg, Effect::None, 3., 0.25);
                }
                QueuedProc::FreeBloodrage(dmg) => {
                    fx.cast(me, 8599, &[], None);
                    for f in foes.iter().take_while(|f| f.3 <= 9. * stats.area) {
                        fire(8599, f.0, dmg, Effect::None, 0., 0.);
                    }
                }
                QueuedProc::FaerieArc(at, dmg) => {
                    for f in foes
                        .iter()
                        .filter(|f| flat(f.1 - at).length() <= 8. && flat(f.1 - at).length() > 0.2)
                        .take(2)
                    {
                        fx.impact(f.0, 770);
                        fire(770, f.0, dmg, Effect::None, 0., 0.05);
                    }
                }
            }
        }

        // Periodic offensive milestones (always run on clean timers)
        let mut drop_immo = false;
        let mut drop_rain = false;
        let t = &mut r.bonuses.talents;
        // Warrior Fury 30pt (Bladestorm): free Whirlwind every 3s
        if t.has_node("war_fur_30") && t.due_slot(2, now, 3.) {
            fx.cast(me, 1680, &[], None);
            for f in foes.iter().take_while(|f| f.3 <= 8. * stats.area) {
                fire(1680, f.0, stats.skill_damage(26.), Effect::None, 0., 0.);
            }
        }
        // Paladin Holy 30pt (Gift of Light): free Holy Wrath every 14s
        if t.has_node("pal_hol_30") && t.due_slot(2, now, 14.) {
            fx.cast(me, 2812, &[], None);
            for f in foes.iter().take_while(|f| f.3 <= 12. * stats.area) {
                fire(2812, f.0, stats.skill_damage(38.), Effect::None, 0., 0.);
            }
        }
        // Hunter Survival 30pt (Wyvern Sting): auto Immolation Trap every 5s
        if t.has_node("hun_sv_30") && t.due_slot(2, now, 5.) {
            drop_immo = true;
        }
        // Rogue Combat 30pt (Killing Spree): free Sinister Strike every 3s
        if t.has_node("rog_cmb_30") && t.due_slot(2, now, 3.) {
            for f in foes.iter().take_while(|f| f.3 <= 9.).take(3) {
                fx.impact(f.0, 1752);
                fire(1752, f.0, stats.skill_damage(32.), Effect::None, 0., 0.);
            }
        }
        // Rogue Subtlety 20pt (Preparation): free Gouge every 6s
        if t.has_node("rog_sub_20") && t.due_slot(3, now, 6.) {
            for f in foes.iter().take_while(|f| f.3 <= 8.).take(3) {
                fx.impact(f.0, 1776);
                fire(1776, f.0, stats.skill_damage(22.), Effect::Stun(1.5), 0., 0.);
            }
        }
        // Priest Disc 30pt (Penance): 3-bolt Penance every 3s
        if t.has_node("pri_dis_30") && t.due_slot(2, now, 3.) {
            fx.cast(me, 585, &[foes[0].0], None);
            for i in 0..3 {
                fire(585, foes[0].0, stats.skill_damage(28.), Effect::Drain(0.1), 0., i as f32 * 0.22);
            }
        }
        // Priest Holy 10pt (Radiance): free Holy Nova every 24s
        if t.has_node("pri_hol_10") && t.due_slot(3, now, 24.) {
            fx.cast(me, 15237, &[], None);
            for f in foes.iter().take_while(|f| f.3 <= 10. * stats.area) {
                fire(15237, f.0, stats.skill_damage(28.), Effect::Drain(0.15), 0., 0.);
            }
        }
        // Shaman Elemental 30pt (Elemental Mastery): free Chain Lightning every 3s
        if t.has_node("sha_ele_30") && t.due_slot(2, now, 3.) {
            for (k, f) in foes.iter().take(5).enumerate() {
                fx.cast(me, 421, &[f.0], None);
                fire(421, f.0, stats.skill_damage(32.), Effect::None, 0., 0.06 * k as f32);
            }
        }
        // Mage Frost 30pt (Water Elemental): free Frost Nova every 8s
        if t.has_node("mag_frs_30") && t.due_slot(2, now, 8.) {
            fx.cast(me, 122, &[], None);
            for f in foes.iter().take_while(|f| f.3 <= 10. * stats.area) {
                fire(122, f.0, stats.skill_damage(18.), Effect::Root(2.0), 0., 0.);
            }
        }
        // Warlock Destro 30pt (Rain of Chaos): free slowing Rain of Fire every 13s
        if t.has_node("wlk_dst_30") && t.due_slot(2, now, 13.) {
            drop_rain = true;
        }
        // Druid Balance 20pt (Starfall): free Starfire every 4s
        if t.has_node("dru_bal_20") && t.due_slot(2, now, 4.) {
            fx.cast(me, 2912, &[strongest.0], None);
            fire(2912, strongest.0, stats.skill_damage(56.), Effect::None, 0., 0.);
        }
        // Druid Feral 30pt Bear Form: free Swipe every 3s healing 0.3%/hit
        if t.has_node("dru_fer_30a") && t.due_slot(2, now, 3.) {
            fx.cast(me, 779, &[], None);
            let mut hit_count = 0u32;
            for f in foes.iter().take_while(|f| f.3 <= 7. * stats.area) {
                fire(779, f.0, stats.skill_damage(26.), Effect::None, 0., 0.);
                hit_count += 1;
            }
            heal += 0.003 * (hit_count.min(12) as f32);
        }

        if drop_immo {
            crate::survivors::abilities::trigger_area(
                &mut cmds,
                &mut r,
                &mut fx,
                me,
                "immolation_trap",
                pos,
                8.,
            );
        }
        if drop_rain {
            crate::survivors::abilities::trigger_area(
                &mut cmds,
                &mut r,
                &mut fx,
                me,
                "rain_of_fire",
                strongest.1,
                6.,
            );
        }
    }

    if heal > 0. {
        let amount = (cap - r.hp).min(heal * cap);
        if amount > 0. {
            r.hp += amount;
            fx.number(me, amount, false, units::COLOR_HEAL);
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(in crate::survivors) fn summon_tick(
    time: Res<Time>,
    mut r: ResMut<Run>,
    world: Ground,
    hero: Query<&Transform, (With<Hero>, Without<Ally>)>,
    enemies: Query<(Entity, &Transform, &Enemy), Without<Ally>>,
    mut allies: Query<(Entity, &mut Ally, &mut Transform, &mut MovementState)>,
    mut fx: Fx,
    mut hits: MessageWriter<Hit>,
) {
    if allies.is_empty() || r.dead_t.is_some() {
        return;
    }
    let Ok(tf) = hero.single() else { return };
    let pos = tf.translation;
    let stats = r.stats();
    let power = |base| stats.skill_damage(base) * (1. + stats.combat.summon);
    let bm_frenzy = r.bonuses.talents.has_node("hun_bm_20");
    let bm_cleave = r.bonuses.talents.has_node("hun_bm_30");
    let dem_shield = r.bonuses.talents.has_node("wlk_dem_10b");
    let mut trigger_multi = false;
    let mut void_shield = 0.0f32;

    for (e, mut a, mut body, mut movement) in &mut allies {
        let target = enemies
            .iter()
            .filter(|(_, _, n)| !n.dead)
            .map(|(id, p, _)| (id, p.translation, hero::reach(p.translation, pos)))
            .filter(|f| f.2 <= 26.)
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some(land) = a.landing {
            let at = target.map_or(pos, |f| f.1);
            if land > r.elapsed {
                let frac = (land - r.elapsed) / 0.8;
                body.translation = at + Vec3::Y * 14. * frac * frac;
                continue;
            }
            a.landing = None;
            body.translation = at;
            fx.cast(e, 23056, &[], Some(at));
            if let Some((target, ..)) = target {
                let mut meteor = Hit::direct(23056, target, power(70.), false);
                meteor.splash = 7.;
                meteor.secondary = true;
                meteor.effect = Effect::Stun(1.5);
                hits.write(meteor);
            }
        }
        let melee = a.spec == Beast || a.spec == Balance;
        let angle = 2.4 * a.slot as f32;
        let anchor = pos + Vec3::new(angle.cos(), 0., angle.sin()) * 3.1;
        let goal = if melee {
            target.map_or(anchor, |f| f.1)
        } else {
            anchor
        };
        let d = flat(goal - body.translation);
        let follow_gap = if melee && target.is_some() { 1.4 } else { 0.35 };
        let speed = if d.length() > follow_gap {
            if a.spec == Beast && d.length() > 4. { 30. } else { 12. }
        } else {
            0.
        };
        if d.length() > 38. {
            body.translation = anchor;
        } else {
            body.translation += d.normalize_or_zero() * (time.delta_secs() * speed).min(d.length());
        }
        body.translation.y = world
            .terrain_height_under(body.translation)
            .unwrap_or(pos.y);
        movement.speed = speed;
        movement.flags = if speed > 0. { move_flags::FORWARD } else { 0 };
        if speed > 0. {
            body.rotation = Quat::from_rotation_y(units::yaw_toward(d));
        }
        let Some((victim, p, _)) = target else {
            continue;
        };
        if a.next > r.elapsed || (melee && hero::reach(p, body.translation) > 3.2) {
            continue;
        }
        let (interval, scale) = crate::survivors::math::cadence(a.delay, stats.haste);
        a.next = r.elapsed + interval;
        body.rotation = Quat::from_rotation_y(units::yaw_toward(p - body.translation));
        let damage = power(a.damage) * scale;
        let mut h = Hit::direct(a.spell, victim, damage, false);
        h.secondary = true;
        match a.spec {
            Frost => {
                h.effect = Effect::Slow(0.5, 2.);
                fx.cast(e, 116, &[victim], None);
            }
            Beast => {
                if bm_cleave {
                    h.splash = 5.;
                }
                if bm_frenzy {
                    trigger_multi = true;
                }
                fx.swing(e, victim, damage);
            }
            Demon => {
                if dem_shield {
                    void_shield += damage * 0.05;
                }
                fx.cast(e, a.spell, &[victim], None);
            }
            _ => {
                fx.swing(e, victim, damage);
            }
        }
        hits.write(h);
    }
    let now = r.elapsed;
    if trigger_multi && r.bonuses.talents.due_slot(11, now, 1.2) {
        r.bonuses.talents.queued_procs.push(QueuedProc::MultiShot);
    }
    if void_shield > 0. {
        let cap = stats.max_hp * 0.10;
        r.shield = (r.shield + void_shield).min(cap).max(r.shield);
        r.shield_t = r.shield_t.max(6.);
    }
}

/// Druid Bear / Cat / Tree of Life shapeshift via UNIT_FIELD_DISPLAYID.
pub(in crate::survivors) fn shape(
    r: Res<Run>,
    mut heroes: Query<&mut crate::net::ObjectStore, With<Hero>>,
) {
    let t = &r.bonuses.talents;
    let display = if t.has_node("dru_fer_30a") {
        2281
    } else if t.has_node("dru_fer_30b") {
        892
    } else if t.has_node("dru_res_30") {
        864
    } else {
        return;
    };
    if let Ok(mut store) = heroes.single_mut() {
        if store.0.unit_displayid() != Some(display) {
            store
                .0
                .merge(benilla_protocol::messages::ObjectFields::from_pairs(&[(
                    131,
                    display as u32,
                )]));
        }
    }
}
