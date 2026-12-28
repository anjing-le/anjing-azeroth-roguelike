//! Each title is the exact kit name used by
//! the existing 2D SFX mixer. Check its MPQ path before enqueueing a sound so a
//! partial or localized client simply omits missing lines.
use super::{draft::Rarity, gear::Piece, profile::AccountSave, settings::SurvivorsSettings, Run};
use crate::sound::{GlueSound, SoundConfig};
use benilla_assets::WorldAssets;
use bevy::prelude::*;

#[derive(Clone, Copy)]
struct Cue(&'static str, &'static str);
impl Cue {
    fn resolve(self, chain: &benilla_formats::Chain) -> Option<GlueSound> {
        chain.contains(self.1).then_some(GlueSound(self.0))
    }
}
const LEVEL: Cue = Cue("LEVELUPSOUND", r"Sound\Spells\LevelUp.wav");
const RAID: Cue = Cue("RaidWarning", r"Sound\interface\RaidWarning.wav");
const LEVEL_MODEL: &str = r"Spells\LevelUp\LevelUp.m2";
const PICK_LOCK: Cue = Cue("Item - Lockpick", r"Sound\Item\UseSounds\UseLockPick01.wav");
const OPEN: Cue = Cue("ChestOpen", r"Sound\Doodad\ChestOpen.wav");
const EPIC: Cue = Cue(
    "HolyImpactDDLow",
    r"Sound\Spells\DirectDamage\HolyImpactDDLow.wav",
);
const ORANGE: Cue = Cue(
    "HolyImpactDDUber",
    r"Sound\Spells\DirectDamage\HolyImpactDDUber.wav",
);
const COINS: Cue = Cue("LOOTWINDOWCOINSOUND", r"Sound\Interface\LootCoinSmall.wav");
const ARMOR: Cue = Cue(
    "PickUpMetalSmall",
    r"Sound\interface\PickUp\PickUpMetalSmall.wav",
);
const TREASURE: Cue = Cue("ArcaneCrystalOpen", r"Sound\Doodad\ArcaneCrystalOpen.wav");

#[rustfmt::skip]
const VOICES:&[(&str,Cue)]=&[
    ("Edwin VanCleef", Cue("A_Edwin VanCleef Aggro01",r"Sound\Creature\EdwinVanCleef\EdwinVanCleefAggro01.wav")),
    ("Herod", Cue("A_Herod Aggro01",r"Sound\Creature\Herod\HerodAggro01.wav")),
    ("Scarlet Commander Mograine", Cue("A_ScarletCmdrMograineMassAggro1",r"Sound\Creature\ScarletCommanderMograine\ScarletCommanderMograineMassAggro01.wav")),
    ("High Inquisitor Whitemane", Cue("A_HighInquisWhitemaneSpawn01",r"Sound\Creature\HighInquisitorWhitemane\HighInquisitorWhitemaneSpawn01.wav")),
    ("Houndmaster Loksey", Cue("A_Houndmaster Loksey Aggro01",r"Sound\Creature\HoundmasterLoksey\HoundmasterLokseyAggro01.wav")),
    ("Arcanist Doan", Cue("A_Arcanist Doan Aggro01",r"Sound\Creature\ArcanistDoan\ArcanistDoanAggro01.wav")),
    ("Chief Ukorz Sandscalp", Cue("A_ChiefUkorzSandscalpAggro01",r"Sound\Creature\ChiefUkorzSandscalp\ChiefUkorzSandscalpAggro01.wav")),
    ("Nefarian", Cue("A_NefarianAggro",r"Sound\Creature\Nefarian\NefarianAggro.wav")),
    ("Bloodlord Mandokir", Cue("A_BloodlordMandokirAggro",r"Sound\Creature\Patch1.7_VO_Lines\BloodLordMandokirAggro.wav")),
    ("Hakkar", Cue("A_HakkarAggro",r"Sound\Creature\Patch1.7_VO_Lines\HakkarAggro.wav")),
    ("C'Thun", Cue("A_CthunDeathIsClose",r"Sound\Creature\CThun\CThunDeathIsClose.wav")),
    ("Ossirian the Unscarred", Cue("A_OssirianTrespassers",r"Sound\Creature\Ossirian\OssirianTrespassers.wav")),
    ("General Rajaxx", Cue("A_RajaxxCrushThem",r"Sound\Creature\Rajaxx\RajaxxCrushThem.wav")),
    ("Anub'Rekhan", Cue("A_ANU_NAXX_AGGRO01",r"Sound\Creature\Anubrekhan\ANU_NAXX_AGGRO01.wav")),
    ("Kel'Thuzad", Cue("A_KEL_NAXX_AGGRO01",r"Sound\Creature\Kelthuzad\KEL_NAXX_AGGRO01.wav")),
    ("Noth the Plaguebringer", Cue("A_NOTH_NAXX_AGGRO01",r"Sound\Creature\NothTheFrozen\NOTH_NAXX_AGGRO01.wav")),
    ("Patchwerk", Cue("A_PAT_NAXX_AGGRO01",r"Sound\Creature\Patchwerk\PAT_NAXX_AGGRO01.wav")),
];

#[derive(Default, Clone)]
pub(super) struct Feedback {
    boss: Option<Cue>,
    pub level: bool,
    pub raid: bool,
    pub chest: bool,
    pub unlocking: bool,
    pickup: Option<Cue>,
    card: Option<Rarity>,
    gear: Vec<Piece>,
    necklace: bool,
}
impl Feedback {
    pub fn pickup(&mut self, rank: Option<u8>) {
        self.pickup = Some(match rank {
            None => COINS,
            Some(5) => ORANGE,
            Some(3..=4) => EPIC,
            Some(_) => ARMOR,
        });
    }
    pub fn arrival(&mut self, name: &str) {
        // The second lord on high floors cannot speak over the first.
        if self.boss.is_none() {
            self.boss = VOICES.iter().find(|(n, _)| *n == name).map(|(_, cue)| *cue);
        }
    }
    pub fn roll(&mut self, grade: Rarity) {
        if grade >= Rarity::Epic {
            self.card = self.card.max(Some(grade));
        }
    }
    pub fn drop(&mut self, notice: super::Notice) {
        match notice {
            super::Notice::Gear(p, _) => self.gear.push(p),
            super::Notice::Relic(relic) if relic.skill().is_some() => self.necklace = true,
            _ => {}
        }
    }
    fn empty(&self) -> bool {
        !self.level
            && !self.raid
            && !self.chest
            && !self.unlocking
            && self.pickup.is_none()
            && self.boss.is_none()
            && self.card.is_none()
            && self.gear.is_empty()
            && !self.necklace
    }
}

/// World SFX (footsteps and spell impacts) share the same missing-pack policy as cues.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn optional_audio(kits: Option<ResMut<crate::sound::SoundKits>>) {
    if let Some(mut kits) = kits {
        kits.use_optional_mpq();
    }
}

fn audible(prefs: &SurvivorsSettings, config: &SoundConfig) -> bool {
    prefs.sound_enabled
        && prefs.master_vol > 0.
        && prefs.sfx_vol > 0.
        && config.enabled
        && !config.muted
        && !config.world_hold
        && config.master > 0.
        && config.sfx > 0.
}

/// Use the same one-shot and foot attachment as the streamed level-up. Local
/// progress must not overwrite the equipped avatar's network UNIT_FIELD_LEVEL.
fn pillar(visuals:&crate::creature_anim::SpellVisuals,entity:Entity) -> Option<crate::creature_anim::SpellKitFx> {
    use crate::creature_anim::{spell_visual::FxSlot, FxClass,FxStage,SpellKitFx};
    let (effect,path)=visuals.0.hardcoded_effect("HARDCODED Unit Level Up")?;
    Some(SpellKitFx::Begin{entity, spell_id:0,persistent:false,class:FxClass::Hold,stage:FxStage::OneShot,
        effects:vec![FxSlot{tag:0x13,effect,path:path.into()}]})
}

pub(super) fn level_pillar(
    mut r:ResMut<Run>,prefs:Res<SurvivorsSettings>,
    visuals:Option<Res<crate::creature_anim::SpellVisuals>>, assets:Option<Res<WorldAssets>>,
    hero:Query<Entity,With<super::hero::Hero>>,
    mut fx:MessageWriter<crate::creature_anim::SpellKitFx>,
){
    if !r.sounds.level || !prefs.level_up_glow || prefs.disable_spell_fx {return;}
    let (Some(v),Some(assets),Ok(entity))=(visuals,assets,hero.single()) else{return};
    let Some(pillar)=pillar(&v,entity) else{return};
    if assets.chain.lock().is_ok_and(|c|c.contains(LEVEL_MODEL)) {
        fx.write(pillar);
        // The 1.12.1 pillar plays $SND(888). Keep the direct cue only as a fallback.
        r.sounds.level=false;
    }
}

pub(super) fn drain(
    mut r: ResMut<Run>,
    a: Res<AccountSave>,
    prefs: Res<SurvivorsSettings>,
    cfg: Option<Res<SoundConfig>>,
    assets: Option<Res<WorldAssets>>,
    mut messages: MessageWriter<GlueSound>,
) {
    if r.sounds.empty() {
        return;
    }
    let batch = std::mem::take(&mut r.sounds);
    let (Some(config), Some(assets)) = (cfg, assets) else {
        return;
    };
    if !audible(&prefs, &config) {
        return;
    }
    // Grade drops after the cache has credited this frame's heroic clear.
    let orange = batch.necklace || batch.gear.iter().any(|p| p.rank(&a) == 5);
    let Ok(chain) = assets.chain.lock() else {
        return;
    };
    for cue in [
        batch.boss,
        batch.pickup,
        batch.raid.then_some(RAID),
        batch.level.then_some(LEVEL),
        batch.chest.then_some(OPEN),
        batch.unlocking.then_some(PICK_LOCK),
        batch
            .card
            .map(|g| if g == Rarity::Legendary { ORANGE } else { EPIC }),
        orange.then_some(TREASURE),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(sound) = cue.resolve(&chain) {
            messages.write(sound);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_strongest_roll_and_first_voice_survive_a_batch() {
        let mut f = Feedback::default();
        f.arrival("Kel'Thuzad");
        f.arrival("High Inquisitor Whitemane");
        f.roll(Rarity::Legendary);
        f.roll(Rarity::Epic);
        assert_eq!(f.card, Some(Rarity::Legendary));
        assert_eq!(f.boss.unwrap().0, "A_KEL_NAXX_AGGRO01");
    }
    #[test]
    fn every_name_and_path_resolves_in_the_local_sound_catalogue() {
        let p = benilla_formats::wow_data_or_skip!();
        let mut chain = benilla_formats::open_chain(&p).unwrap();
        let cat = benilla_formats::load_sound_kit_catalog(&mut chain).unwrap();
        let mut sources = std::collections::BTreeMap::new();
        for cue @ Cue(name, path) in [RAID, LEVEL, OPEN, EPIC, ORANGE, TREASURE, PICK_LOCK, COINS, ARMOR]
            .into_iter()
            .chain(VOICES.iter().map(|r| r.1))
        {
            let kit = cat.by_name(name).unwrap();
            assert_eq!(kit.files.len(), if name == PICK_LOCK.0 { 3 } else { 1 });
            for (variant, _) in &kit.files[1..] {
                let wav = chain.read(variant).unwrap();
                assert!(
                    kira::sound::static_sound::StaticSoundData::from_cursor(std::io::Cursor::new(
                        wav
                    ))
                    .unwrap()
                    .num_frames()
                        > 0
                );
            }
            assert_eq!(kit.files[0].0, path);
            assert_eq!(cue.resolve(&chain).unwrap().0, name);
            let wav = chain.read(path).unwrap();
            let decoded =
                kira::sound::static_sound::StaticSoundData::from_cursor(std::io::Cursor::new(wav))
                    .unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(decoded.num_frames() > 0, "{path}");
            let archive = chain.find_file_archive(path).unwrap().file_name().unwrap();
            *sources.entry(archive.to_owned()).or_insert(0) += 1;
        }
        assert_eq!(VOICES.len(), 17);
        let mut featured = Feedback::default();
        for &(boss, cue) in VOICES {
            assert!(
                super::super::gear::loot_table::ZONES
                    .iter()
                    .any(|z| z.bosses.iter().any(|b| b.0 == boss)),
                "{boss}"
            );
            featured.arrival(boss);
            assert_eq!(featured.boss.take().unwrap().0, cue.0);
        }
        assert!(Cue("unavailable", r"Sound\Missing\no-such-line.wav")
            .resolve(&chain)
            .is_none());
        eprintln!(
            "survivors: decoded {} voices + 9 SFX kits from {sources:?}",
            VOICES.len()
        );
    }

    #[test]
    fn pillar_is_the_local_one_shot_with_its_own_ding(){
        use crate::creature_anim::{SpellVisuals,SpellKitFx,FxStage};
        let p=benilla_formats::wow_data_or_skip!();
        let mut c=benilla_formats::open_chain(&p).unwrap();
        let v=SpellVisuals(benilla_formats::load_spell_visual_catalog(&mut c).unwrap());
        let Some(SpellKitFx::Begin{stage:FxStage::OneShot,persistent:false,effects,..})=pillar(&v,Entity::PLACEHOLDER) else {panic!("missing level-up visual")};
        assert_eq!((effects[0].tag,effects[0].effect),(0x13,21));
        assert_eq!(effects[0].path.replace(".mdl",".m2"),LEVEL_MODEL);
        assert!(benilla_formats::load_m2_animation_summary(&mut c,&effects[0].path).unwrap().sequence_count>0);
        let raw=c.read(LEVEL_MODEL).unwrap();
        assert!(raw.windows(8).any(|v| &v[..4]==b"$SND" && v[4..]==888u32.to_le_bytes()));
        let cat=benilla_formats::load_sound_kit_catalog(&mut c).unwrap();
        assert_eq!(cat.get(888).unwrap().files[0].0,LEVEL.1);
    }

    #[test]
    fn missing_assets_muting_and_zero_volume_never_queue_or_replay_sounds() {
        let mut app = App::new();
        app.init_resource::<Run>()
            .init_resource::<AccountSave>()
            .init_resource::<SurvivorsSettings>()
            .init_resource::<SoundConfig>()
            .add_message::<GlueSound>()
            .add_systems(Update, drain);
        let mut f = Feedback {
            level: true,
            raid: true,
            chest: true,
            ..default()
        };
        f.arrival("Hakkar");
        app.world_mut().resource_mut::<Run>().sounds = f;
        app.update();
        assert!(app.world().resource::<Run>().sounds.empty());
        assert!(app.world().resource::<Messages<GlueSound>>().is_empty());
        let prefs = SurvivorsSettings::default();
        let cfg = SoundConfig::default();
        assert!(audible(&prefs, &cfg));
        for cfg in [
            SoundConfig {
                muted: true,
                ..default()
            },
            SoundConfig {
                world_hold: true,
                ..default()
            },
            SoundConfig {
                enabled: false,
                ..default()
            },
            SoundConfig {
                sfx: 0.,
                ..default()
            },
            SoundConfig {
                master: 0.,
                ..default()
            },
        ] {
            assert!(!audible(&prefs, &cfg));
        }
        for prefs in [
            SurvivorsSettings {
                sound_enabled: false,
                ..default()
            },
            SurvivorsSettings {
                sfx_vol: 0.,
                ..default()
            },
            SurvivorsSettings {
                master_vol: 0.,
                ..default()
            },
        ] {
            assert!(!audible(&prefs, &cfg));
        }
    }
}
