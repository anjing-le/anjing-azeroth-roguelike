//! Local units and effects, built the way the net layer builds streamed ones: a [`Guid`], a
//! [`NetEntity`] and an [`ObjectStore`] are all the attach, animation and spell-visual systems need.

use super::profile::HeroProfile;
use benilla_protocol::messages::{ItemInfo, ObjectFields, ObjectType};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::data::Weapon;
use super::RunEntity;
use crate::combat_text::CombatTextSpawn;
use crate::creature_anim::{CastEvent, CastEventKind, PlaySeq, SpellGoTargets, SwingMessage};
use crate::net::{FieldChanged, Guid, NetEntity, ObjectStore};

const FIELD_HEALTH: u16 = 22;
const FIELD_MAX_HEALTH: u16 = 28;
const FIELD_LEVEL: u16 = 34;
const FIELD_FACTION: u16 = 35;
const FIELD_BYTES_0: u16 = 36;
const FIELD_VIRTUAL_ITEM_DISPLAY: u16 = 37;
const FIELD_VIRTUAL_ITEM_INFO: u16 = 40;
const FIELD_AURA: u16 = 47;
const FIELD_AURAFLAGS: u16 = 95;
const FIELD_BYTES_2: u16 = 164;

/// `FactionTemplate.dbc`: friendly to players, and the hostile monster template.
pub(super) const FACTION_FRIENDLY: u32 = 35;
pub(super) const FACTION_MONSTER: u32 = 14;

const HIGH_CREATURE: u64 = 0xF130 << 48;
const HIGH_GAMEOBJECT: u64 = 0xF110 << 48;
const HIGH_DYNAMIC: u64 = 0xF100 << 48;

const FIELD_GO_DISPLAY: u16 = 8;
const FIELD_GO_STATE: u16 = 14;
const FIELD_GO_TYPE: u16 = 21;
/// `GAMEOBJECT_TYPE_GENERIC`: a model and nothing to use.
const GO_TYPE_GENERIC: u32 = 5;
const GO_TYPE_CHEST: u32 = 3;
/// `GO_STATE_READY`.
const GO_STATE_READY: u32 = 1;

pub(super) fn wow_to_bevy(p: [f32; 3]) -> Vec3 {
    Vec3::new(-p[1], p[2], -p[0])
}

fn bevy_to_wow(p: Vec3) -> [f32; 3] {
    [-p.z, -p.x, p.y]
}

/// The Bevy yaw that faces a model along `dir` (its XZ part).
pub(super) fn yaw_toward(dir: Vec3) -> f32 {
    (-dir.x).atan2(-dir.z)
}

pub(super) fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

pub(super) struct UnitSpec<'a> {
    pub serial: u64,
    pub display: u32,
    pub scale: f32,
    pub level: u32,
    pub faction: u32,
    /// `UNIT_FIELD_BYTES_0`: race, class, gender, power type.
    pub bytes0: u32,
    pub weapons: &'a [Weapon],
    /// `UNIT_FIELD_BYTES_2` byte 0: 0 stowed, 1 melee drawn, 2 ranged drawn.
    pub sheath: u8,
}

/// Spawn a unit the attach builds a body for; the caller adds its own components.
pub(super) fn spawn_unit(commands: &mut Commands, spec: &UnitSpec, pos: Vec3, yaw: f32) -> Entity {
    let guid = HIGH_CREATURE | spec.serial;
    let mut pairs: Vec<(u16, u32)> = vec![
        (0, guid as u32),
        (1, (guid >> 32) as u32),
        (2, 0x9),
        (4, spec.scale.to_bits()),
        (FIELD_HEALTH, 100),
        (FIELD_MAX_HEALTH, 100),
        (FIELD_LEVEL, spec.level),
        (FIELD_FACTION, spec.faction),
        (FIELD_BYTES_0, spec.bytes0),
        (FIELD_BYTES_2, u32::from(spec.sheath)),
    ];
    for &(slot, display, class, sub, material, inv, sheath) in spec.weapons {
        pairs.push((FIELD_VIRTUAL_ITEM_DISPLAY + slot, display));
        pairs.push((
            FIELD_VIRTUAL_ITEM_INFO + 2 * slot,
            u32::from(class)
                | u32::from(sub) << 8
                | u32::from(material) << 16
                | u32::from(inv) << 24,
        ));
        pairs.push((FIELD_VIRTUAL_ITEM_INFO + 2 * slot + 1, u32::from(sheath)));
    }
    commands
        .spawn((
            Guid(guid),
            NetEntity {
                kind: benilla_protocol::EntityKind::Unit,
                display_id: Some(spec.display),
                scale: spec.scale,
            },
            ObjectStore(ObjectFields::from_pairs(&pairs)),
            crate::creature_anim::MovementState::default(),
            crate::net::ScriptedFacing,
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            RunEntity,
        ))
        .id()
}

/// Spawn a generic GameObject showing `GameObjectDisplayInfo` row `display`.
pub(super) fn spawn_object(
    commands: &mut Commands,
    serial: u64,
    display: u32,
    scale: f32,
    pos: Vec3,
) -> Entity {
    spawn_go(commands, serial, display, scale, pos, GO_TYPE_GENERIC)
}

/// Only a CHEST (type 3) receives the engine's GameObject animation driver.
pub(super) fn spawn_chest(
    commands: &mut Commands,
    serial: u64,
    display: u32,
    scale: f32,
    pos: Vec3,
) -> Entity {
    spawn_go(commands, serial, display, scale, pos, GO_TYPE_CHEST)
}

fn spawn_go(
    commands: &mut Commands,
    serial: u64,
    display: u32,
    scale: f32,
    pos: Vec3,
    kind: u32,
) -> Entity {
    let guid = HIGH_GAMEOBJECT | serial;
    let pairs = [
        (0, guid as u32),
        (1, (guid >> 32) as u32),
        (2, 0x21),
        (4, scale.to_bits()),
        (FIELD_GO_DISPLAY, display),
        (FIELD_GO_STATE, GO_STATE_READY),
        (FIELD_GO_TYPE, kind),
    ];
    commands
        .spawn((
            Guid(guid),
            NetEntity {
                kind: benilla_protocol::EntityKind::GameObject,
                display_id: Some(display),
                scale,
            },
            ObjectStore(ObjectFields::from_pairs(&pairs)),
            Transform::from_translation(pos),
            Visibility::default(),
            RunEntity,
        ))
        .id()
}

/// Zero health: the animation selector plays Death and holds the corpse pose.
pub(super) fn kill_unit(store: &mut ObjectStore) {
    store
        .0
        .merge(ObjectFields::from_pairs(&[(FIELD_HEALTH, 0)]));
}

/// A dynamic object, as a ground spell's server would place it: the dest-effect systems arm the
/// spell's area visuals on it.
pub(super) fn spawn_area_object(
    commands: &mut Commands,
    serial: u64,
    spell: u32,
    radius: f32,
    pos: Vec3,
) -> Entity {
    let guid = HIGH_DYNAMIC | serial;
    let wow = bevy_to_wow(pos);
    commands
        .spawn((
            Guid(guid),
            NetEntity {
                kind: benilla_protocol::EntityKind::DynamicObject,
                display_id: None,
                scale: 1.0,
            },
            ObjectStore(ObjectFields::from_pairs(&[
                (0, guid as u32),
                (1, (guid >> 32) as u32),
                (2, 0x41),
                (3, spell),
                (4, 1.0f32.to_bits()),
                (8, 1),
                (9, spell),
                (10, radius.to_bits()),
                (11, wow[0].to_bits()),
                (12, wow[1].to_bits()),
                (13, wow[2].to_bits()),
                (14, 0),
            ])),
            Transform::from_translation(pos),
            Visibility::default(),
            RunEntity,
        ))
        .id()
}

/// Eight aura slots we drive on a unit, from `base` (a multiple of 8, so one flag word covers
/// them): the spell visuals' state kits arm and reap off these as off a server's.
#[derive(Component)]
pub(super) struct Marks {
    base: u8,
    slots: [(u32, f32); 8],
    dirty: bool,
}

impl Marks {
    pub fn buffs() -> Self {
        Self {
            base: 0,
            slots: [(0, 0.0); 8],
            dirty: false,
        }
    }
    pub fn debuffs() -> Self {
        Self {
            base: 32,
            slots: [(0, 0.0); 8],
            dirty: false,
        }
    }

    /// Show `spell` for `secs`, refreshing it if already shown.
    pub fn add(&mut self, spell: u32, secs: f32) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.0 == spell) {
            slot.1 = slot.1.max(secs);
            return;
        }
        if let Some(slot) = self.slots.iter_mut().find(|s| s.0 == 0) {
            *slot = (spell, secs);
            self.dirty = true;
        }
    }

    /// Exactly these spells, held until changed.
    pub fn set(&mut self, spells: &[u32]) {
        let mut want = [(0u32, f32::INFINITY); 8];
        for (slot, &spell) in want.iter_mut().zip(spells) {
            slot.0 = spell;
        }
        if want.iter().map(|s| s.0).ne(self.slots.iter().map(|s| s.0)) {
            self.slots = want;
            self.dirty = true;
        }
    }

    pub fn clear(&mut self) {
        if self.slots.iter().any(|s| s.0 != 0) {
            self.slots = [(0, 0.0); 8];
            self.dirty = true;
        }
    }

    pub fn tick(&mut self, dt: f32) {
        for slot in &mut self.slots {
            if slot.0 != 0 {
                slot.1 -= dt;
                if slot.1 <= 0.0 {
                    *slot = (0, 0.0);
                    self.dirty = true;
                }
            }
        }
    }

    /// Write the slots into the unit's aura arrays and ring the watch, if they changed.
    pub fn flush(
        &mut self,
        entity: Entity,
        guid: u64,
        store: &mut ObjectStore,
        fields: &mut MessageWriter<FieldChanged>,
    ) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let mut pairs = Vec::with_capacity(9);
        let mut word = 0u32;
        for (i, &(spell, _)) in self.slots.iter().enumerate() {
            pairs.push((FIELD_AURA + u16::from(self.base) + i as u16, spell));
            if spell != 0 {
                // Effect 0 live, and a buff is cancelable.
                let flags = 0x2 | u32::from(self.base < 32);
                word |= flags << (i * 4);
            }
        }
        pairs.push((FIELD_AURAFLAGS + u16::from(self.base >> 3), word));
        store.0.merge(ObjectFields::from_pairs(&pairs));
        fields.write(FieldChanged {
            entity,
            guid,
            kind: ObjectType::Unit,
            index: FIELD_AURA + u16::from(self.base),
            old: 0,
            new: 1,
        });
    }
}

/// The messages that make a local cast look like a server's.
#[derive(SystemParam)]
pub(super) struct Fx<'w> {
    seq: ResMut<'w, PlaySeq>,
    casts: MessageWriter<'w, CastEvent>,
    gos: MessageWriter<'w, SpellGoTargets>,
    swings: MessageWriter<'w, SwingMessage>,
    text: MessageWriter<'w, CombatTextSpawn>,
    side: MessageWriter<'w, SideNumber>,
    prefs: Res<'w, super::settings::SurvivorsSettings>,
}

/// More impacts than this per cast only cost frames.
const MAX_VISUAL_HITS: usize = 12;

impl Fx<'_> {
    pub fn enabled(&self) -> bool {
        !self.prefs.disable_spell_fx
    }
    pub fn auras(&self) -> bool {
        self.enabled() && self.prefs.show_auras
    }
    /// `SMSG_SPELL_GO`: the cast kit on the caster, and a missile or an impact at each hit.
    pub fn cast(&mut self, caster: Entity, spell: u32, hits: &[Entity], dest: Option<Vec3>) {
        if !self.enabled() {
            return;
        }
        let seq = self.seq.next();
        self.casts.write(CastEvent {
            entity: caster,
            spell_id: spell,
            kind: CastEventKind::Go,
            seq,
        });
        self.gos.write(SpellGoTargets {
            caster,
            spell_id: spell,
            hits: hits.iter().copied().take(MAX_VISUAL_HITS).collect(),
            misses: Vec::new(),
            dest,
            ammo_display_id: None,
            seq,
        });
    }

    /// Only the spell's impact kit, on `target`: no cast animation on anyone.
    pub fn impact(&mut self, target: Entity, spell: u32) {
        if !self.enabled() {
            return;
        }
        let seq = self.seq.next();
        self.casts.write(CastEvent {
            entity: target,
            spell_id: spell,
            kind: CastEventKind::Impact {
                weapon_visual: None,
            },
            seq,
        });
    }

    /// A melee swing: the attack animation, the victim's flinch, blood and the hit sound.
    pub fn swing(&mut self, attacker: Entity, victim: Entity, damage: f32) {
        let seq = self.seq.next();
        self.swings.write(SwingMessage {
            attacker,
            victim: Some(victim),
            hit_info: 0x2,
            victim_state: 1,
            damage: damage.max(0.0) as u32,
            displayed: false,
            seq,
        });
    }

    /// A floating number over `anchor`, 0xAARRGGBB.
    pub fn number(&mut self, anchor: Entity, amount: f32, crit: bool, color: u32) {
        if !self.prefs.floating_combat_text {
            return;
        }
        let shown = amount.round().max(1.0) as i64;
        let direction = match self.prefs.combat_text_mode {
            super::settings::TextMode::Rising => 0.,
            super::settings::TextMode::Left => -1.,
            super::settings::TextMode::Right => 1.,
        };
        if direction != 0. {
            self.side.write(SideNumber {
                anchor,
                shown,
                crit,
                color,
                direction,
            });
            return;
        }
        self.text.write(CombatTextSpawn {
            anchor,
            text: shown.to_string(),
            category: if crit { 2 } else { 0 },
            color: Some(color),
        });
    }
}

pub(super) const COLOR_SPELL: u32 = 0xFFFF_DE00;
pub(super) const COLOR_MELEE: u32 = 0xFFFF_FFFF;
pub(super) const COLOR_HURT: u32 = 0xFFFF_3030;
pub(super) const COLOR_HEAL: u32 = 0xFF30_FF30;

/// Appearance slots in the account. The first nine are armour; the last overrides a weapon.
/// A ranged override goes in visible slot 17, preserving melee weapons when stowed.
pub(super) const GEAR_SLOTS: [u8; 10] = [0, 2, 14, 4, 8, 9, 5, 6, 7, 15];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct GearVisual {
    pub display: u32,
    pub inventory_type: u8,
    pub class: u8,
    pub subclass: u8,
    pub sheath: u8,
    pub material: u8,
}

/// The equipment module supplies stable keys. No server or item cache is needed on disk.
#[derive(Resource, Default)]
pub(super) struct GearCatalog(pub std::collections::HashMap<String, GearVisual>);

impl GearCatalog {
    pub fn visual(&self, profile: &HeroProfile, index: usize) -> Option<GearVisual> {
        let cosmetic = match index {
            0 => profile.cosmetic_helm.as_ref(),
            2 => profile.cosmetic_cloak.as_ref(),
            _ => None,
        };
        [
            cosmetic,
            profile.transmog_gear.get(index)?.as_ref(),
            profile.equipped_gear.get(index)?.as_ref(),
        ]
        .into_iter()
        .flatten()
        .find_map(|key| {
            if matches!(profile.race, 2 | 5 | 6 | 8) && key.starts_with("set.") {
                if let Some(v) = self.0.get(&format!("{key}.h")) {
                    return Some(*v);
                }
            }
            self.0.get(key).copied()
        })
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GearDisplays {
    pub class: usize,
    pub body: u32,
    pub entries: [u32; 19],
    pub enchant: [u32; 3],
}

fn slot_for(inv: u8) -> Option<u8> {
    Some(match inv {
        1 => 0,
        3 => 2,
        4 => 3,
        5 | 20 => 4,
        6 => 5,
        7 => 6,
        8 => 7,
        9 => 8,
        10 => 9,
        16 => 14,
        13 | 17 | 21 => 15,
        14 | 22 | 23 => 16,
        15 | 25 | 26 => 17,
        19 => 18,
        _ => return None,
    })
}

impl GearDisplays {
    pub fn resolve(
        profile: &HeroProfile,
        class: usize,
        catalog: &benilla_formats::CharCreateCatalog,
        gear: &GearCatalog,
        displays: &benilla_formats::ItemDisplayCatalog,
        items: &mut crate::items::Items,
    ) -> Option<Self> {
        let def = super::data::CLASSES.get(class)?;
        let body = catalog.body_display(profile.race, profile.sex)?;
        let mut entries = [0; 19];
        let mut wear = |slot: u8, item: GearVisual| {
            if item.display == 0 || item.display > 0xffff || displays.get(item.display).is_none() {
                return;
            }
            // Private template handles for the offline Items cache. Only the verified DBC id
            // inside the template is sent to the renderer. Never sent to a server or saved.
            let entry = 0x4000_0000
                | u32::from(def.id) << 21
                | u32::from(item.inventory_type) << 16
                | item.display;
            if items.template_cached(entry).is_none() {
                items.insert_template(entry, Some(local_template(item)));
            }
            entries[slot as usize] = entry;
        };
        for item in catalog.start_outfit(profile.race, def.id, profile.sex) {
            if let Some(slot) = slot_for(item.inv_type).filter(|s| !matches!(s, 15..=17)) {
                wear(
                    slot,
                    GearVisual {
                        display: item.display_id,
                        inventory_type: item.inv_type,
                        class: 4,
                        ..default()
                    },
                );
            }
        }
        for &(slot, display, class, subclass, material, inventory_type, sheath) in def.weapons {
            wear(
                15 + slot as u8,
                GearVisual {
                    display,
                    inventory_type,
                    class,
                    subclass,
                    material,
                    sheath,
                },
            );
        }
        for (i, expected) in GEAR_SLOTS.into_iter().enumerate() {
            if let Some(item) = gear.visual(profile, i) {
                if let Some(slot) = slot_for(item.inventory_type)
                    .filter(|s| *s == expected || (i == 9 && matches!(*s, 16 | 17)))
                {
                    wear(slot, item);
                }
            }
        }
        if let Some(v) = super::gear::offhand(profile, class) {
            wear(16, v);
        }
        // Two-handed skins cannot share the off hand with a starter shield.
        if gear
            .visual(profile, 9)
            .is_some_and(|v| v.inventory_type == 17)
        {
            entries[16] = 0;
        }
        Some(Self {
            class,
            body,
            entries,
            enchant: [0; 3],
        })
    }

    fn fields(&self) -> impl Iterator<Item = (u16, u32)> + '_ {
        self.entries
            .iter()
            .enumerate()
            .map(|(slot, &entry)| (260 + 12 * slot as u16, entry))
            .chain(
                self.enchant
                    .iter()
                    .enumerate()
                    .map(|(i, &id)| (261 + 12 * (15 + i as u16), id)),
            )
    }
    pub fn apply(&self, store: &mut ObjectStore) {
        store
            .0
            .merge(ObjectFields::from_pairs(&self.fields().collect::<Vec<_>>()));
    }
}

fn player_fields(serial: u64, profile: &HeroProfile, gear: &GearDisplays) -> ObjectFields {
    let class = &super::data::CLASSES[gear.class];
    let [skin, face, hair, color, facial] = profile.appearance.indices();
    let mut pairs = vec![
        (0, serial as u32),
        (1, (serial >> 32) as u32),
        (2, 0x19),
        (4, 1f32.to_bits()),
        (FIELD_HEALTH, 100),
        (FIELD_MAX_HEALTH, 100),
        (FIELD_LEVEL, 60),
        (FIELD_FACTION, FACTION_FRIENDLY),
        (
            FIELD_BYTES_0,
            u32::from_le_bytes([profile.race, class.id, profile.sex, class.power]),
        ),
        (FIELD_BYTES_2, u32::from(class.sheath)),
        (193, u32::from_le_bytes([skin, face, hair, color])),
        (194, u32::from(facial)),
    ];
    pairs.extend(gear.fields());
    ObjectFields::from_pairs(&pairs)
}

/// Use the player appearance compositor and the normal equipment and animation systems.
/// The local survivor drives movement itself, so it is deliberately not a network SelfPlayer.
pub(super) fn spawn_player_hero(
    commands: &mut Commands,
    serial: u64,
    profile: &HeroProfile,
    gear_displays: &GearDisplays,
    pos: Vec3,
    yaw: f32,
) -> Entity {
    commands
        .spawn((
            Guid(serial),
            NetEntity {
                kind: benilla_protocol::EntityKind::Player,
                display_id: Some(gear_displays.body),
                scale: 1.0,
            },
            ObjectStore(player_fields(serial, profile, gear_displays)),
            *gear_displays,
            crate::creature_anim::MovementState::default(),
            crate::net::ScriptedFacing,
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            super::hero::Hero { vy: 0., air: 0. },
            Marks::buffs(),
            RunEntity,
        ))
        .id()
}

// Only the rendering fields are used. The remainder is a neutral, unequippable server template.
fn local_template(item: GearVisual) -> ItemInfo {
    ItemInfo {
        class: u32::from(item.class),
        subclass: u32::from(item.subclass),
        name: String::new(),
        display_info_id: item.display,
        quality: 1,
        flags: 0,
        buy_price: 0,
        sell_price: 0,
        inventory_type: u32::from(item.inventory_type),
        allowable_class: -1,
        allowable_race: -1,
        item_level: 0,
        required_level: 0,
        required_skill: 0,
        required_skill_rank: 0,
        required_spell: 0,
        required_honor_rank: 0,
        required_city_rank: 0,
        required_rep_faction: 0,
        required_rep_rank: 0,
        max_count: 0,
        stackable: 1,
        container_slots: 0,
        stats: Vec::new(),
        damages: Vec::new(),
        dmg_min: 0.0,
        dmg_max: 0.0,
        dmg_type: 0,
        armor: 0,
        resistances: [0; 6],
        delay_ms: 0,
        ammo_type: 0,
        ranged_mod_range: 0.0,
        spells: Vec::new(),
        spell_charges_0: 0,
        use_spell: None,
        bonding: 0,
        description: String::new(),
        page_text: 0,
        language_id: 0,
        page_material: 0,
        start_quest: 0,
        lock_id: 0,
        material: u32::from(item.material),
        sheath: u32::from(item.sheath),
        random_property: 0,
        block: 0,
        item_set: 0,
        max_durability: 0,
        area: 0,
        map: 0,
        bag_family: 0,
    }
}

// Side-scrolling damage uses the same numbers as the default, anchored at the impact point.
#[derive(Message)]
pub(super) struct SideNumber {
    anchor: Entity,
    shown: i64,
    crit: bool,
    color: u32,
    direction: f32,
}

#[derive(Component)]
pub(super) struct Floating {
    pos: Vec3,
    age: f32,
    direction: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn side_numbers(
    mut commands: Commands,
    mut events: MessageReader<SideNumber>,
    time: Res<Time>,
    camera: Query<(&Camera, &GlobalTransform), With<benilla_world::view::WorldCamera>>,
    positions: Query<&Transform>,
    scale: Res<UiScale>,
    font: Res<super::i18n::HudFont>,
    lang: Res<super::i18n::Locale>,
    mut floats: Query<(Entity, &mut Floating, &mut Node, &mut TextColor)>,
) {
    let Ok((cam, tf)) = camera.single() else {
        return;
    };
    for (e, mut f, mut n, mut c) in &mut floats {
        f.age += time.delta_secs();
        let age = f.age / 1.15;
        if age >= 1. {
            commands.entity(e).despawn();
            continue;
        }
        if let Ok(p) = cam.world_to_viewport(tf, f.pos) {
            n.display = Display::Flex;
            n.left = Val::Px(p.x / scale.0 + f.direction * (10. + 90. * age) - 15.);
            n.top = Val::Px(p.y / scale.0 - 52. * age);
            c.0.set_alpha(((1. - age) * 3.).min(1.));
        } else {
            n.display = Display::None;
        }
    }
    for ev in events
        .read()
        .take(100usize.saturating_sub(floats.iter().len()))
    {
        let Ok(at) = positions.get(ev.anchor) else {
            continue;
        };
        commands.spawn((
            RunEntity,
            Floating {
                pos: at.translation + Vec3::Y * 2.,
                age: 0.,
                direction: ev.direction,
            },
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            super::hud::text_bundle(
                font.get(*lang),
                ev.shown.to_string(),
                if ev.crit { 27. } else { 18. },
                super::hud::rgb(ev.color & 0xffffff),
            ),
            GlobalZIndex(101),
            bevy::ui::FocusPolicy::Pass,
        ));
    }
}

#[cfg(test)]
mod gear_tests {
    use super::*;
    #[test]
    fn visible_player_fields_track_every_slot_and_revert_to_starter_gear() {
        let path = benilla_formats::wow_data_or_skip!();
        let mut mpqs = benilla_formats::open_chain(&path).unwrap();
        let catalog = benilla_formats::CharCreateCatalog::load(&mut mpqs).unwrap();
        let displays = benilla_formats::load_item_display_catalog(&mut mpqs).unwrap();
        let mut items = crate::items::Items::default();
        let mut profile = HeroProfile {
            race: 1,
            sex: 1,
            ..default()
        };
        profile.appearance.set([1, 2, 3, 4, 1]);
        profile.clamp_appearance(&catalog);
        let mut gear = GearCatalog::default();
        let empty =
            GearDisplays::resolve(&profile, 0, &catalog, &gear, &displays, &mut items).unwrap();
        let mut store = ObjectStore(player_fields(99, &profile, &empty));
        let f = &store.0;
        assert_eq!(
            [
                f.player_skin(),
                f.player_face(),
                f.player_hair_style(),
                f.player_hair_color(),
                f.player_facial_hair()
            ],
            profile.appearance.indices().map(Some)
        );
        // Fixture rows from the local 5875 ItemDisplayInfo. No item or drop table is required.
        let ids = [
            36730, 36429, 35444, 36366, 36435, 36437, 36968, 35175, 36534, 7483,
        ];
        let inv = [1, 3, 16, 5, 9, 10, 6, 7, 8, 13];
        for (i, display) in ids.into_iter().enumerate() {
            assert!(displays.get(display).is_some());
            profile.equipped_gear[i] = Some(i.to_string());
            gear.0.insert(
                i.to_string(),
                GearVisual {
                    display,
                    inventory_type: inv[i],
                    ..default()
                },
            );
        }
        let dressed =
            GearDisplays::resolve(&profile, 0, &catalog, &gear, &displays, &mut items).unwrap();
        dressed.apply(&mut store);
        for (i, slot) in GEAR_SLOTS.into_iter().enumerate() {
            let entry = store.0.player_visible_item_entry(slot).unwrap();
            assert_eq!(
                items.template_cached(entry).unwrap().display_info_id,
                ids[i]
            );
        }
        profile.transmog_gear[2] = Some("cape".into());
        gear.0.insert(
            "cape".into(),
            GearVisual {
                display: 35565,
                inventory_type: 16,
                ..default()
            },
        );
        let transmog =
            GearDisplays::resolve(&profile, 0, &catalog, &gear, &displays, &mut items).unwrap();
        assert_ne!(transmog.entries[14], dressed.entries[14]);
        assert_eq!(profile.equipped_gear[2].as_deref(), Some("2"));
        gear.0.clear();
        let reset =
            GearDisplays::resolve(&profile, 0, &catalog, &gear, &displays, &mut items).unwrap();
        assert_eq!(reset, empty);
        reset.apply(&mut store);
        for slot in GEAR_SLOTS {
            assert_eq!(
                store.0.player_visible_item_entry(slot),
                Some(empty.entries[slot as usize]).filter(|&id| id != 0)
            );
        }
    }
}
