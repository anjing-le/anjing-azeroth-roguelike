//! Persist catalogue keys, never pointers. Entity keys are only used for a local
//! join during restoration, never as live world IDs.
use super::super::{
    data::{self, AbilityDef, ClassDef, EnemyDef, PassiveDef},
    enemies, events, rare,
};
use bevy::prelude::*;
use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};

macro_rules! catalog {
    ($module:ident, $entry:ty, $key:ty, $encode:expr, $lookup:expr) => {
        pub(in crate::survivors) mod $module {
            use super::*;
            pub fn serialize<S: Serializer>(v: &$entry, s: S) -> Result<S::Ok, S::Error> {
                ($encode)(*v).serialize(s)
            }
            pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<$entry, D::Error> {
                ($lookup)(<$key>::deserialize(d)?)
                    .ok_or_else(|| D::Error::custom(concat!("unknown ", stringify!($module))))
            }
        }
    };
}
catalog!(class, &'static ClassDef, u8, |c: &ClassDef| c.id, |id| {
    data::CLASSES.iter().find(|c| c.id == id)
});
catalog!(
    ability,
    &'static AbilityDef,
    String,
    |a: &'static AbilityDef| a.key,
    |key: String| data::ABILITIES.iter().find(|a| a.key == key)
);
#[derive(Deserialize)]
enum CardKey {
    Ability(String),
    Passive(String),
}
impl<'de> Deserialize<'de> for super::super::hud::Power {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::try_from(CardKey::deserialize(d)?).map_err(D::Error::custom)
    }
}
impl TryFrom<CardKey> for super::super::hud::Power {
    type Error = &'static str;
    fn try_from(v: CardKey) -> Result<Self, Self::Error> {
        match v {
            CardKey::Ability(k) => data::ABILITIES
                .iter()
                .find(|a| a.key == k)
                .map(|a| Self::Ability(a.key)),
            CardKey::Passive(k) => data::PASSIVES
                .iter()
                .find(|p| p.key == k)
                .map(|p| Self::Passive(p.key)),
        }
        .ok_or("unknown banished card")
    }
}
catalog!(id, Entity, u64, Entity::to_bits, Entity::try_from_bits);
catalog!(point, Vec3, [f32; 3], |p: Vec3| p.to_array(), |p| Some(
    Vec3::from_array(p)
));
catalog!(
    enemy,
    &'static EnemyDef,
    (String, u32),
    |e: &'static EnemyDef| (e.name, e.display),
    |(name, display): (String, u32)| {
        [&enemies::ORB, &events::THIEF]
            .into_iter()
            .chain(&rare::RARES)
            .chain((0..data::MAPS.len()).flat_map(|i| {
                let row = data::roster(i);
                row.enemies.iter().chain(&row.bosses)
            }))
            .find(|e| e.display == display && e.name == name)
    }
);

pub(in crate::survivors) mod passives {
    use super::*;
    pub fn serialize<S: Serializer>(v: &[(&PassiveDef, u8)], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(v.iter().map(|(p, n)| (p.key, *n)))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Vec<(&'static PassiveDef, u8)>, D::Error> {
        Vec::<(String, u8)>::deserialize(d)?
            .into_iter()
            .map(|(key, n)| {
                data::PASSIVES
                    .iter()
                    .find(|p| p.key == key)
                    .map(|p| (p, n))
                    .ok_or_else(|| D::Error::custom("unknown passive"))
            })
            .collect()
    }
}
