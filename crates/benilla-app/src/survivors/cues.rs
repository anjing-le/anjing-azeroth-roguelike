//! Only single-file SoundEntries rows. The title is the exact kit name used by
//! the existing 2D SFX mixer. Check its MPQ path before enqueueing a sound so a
//! partial or localized client simply omits missing lines.
use super::{draft::Rarity, gear::Piece, profile::AccountSave, settings::SurvivorsSettings, Run};
use crate::sound::{GlueSound, SoundConfig};
use benilla_assets::WorldAssets;
use bevy::prelude::*;

#[derive(Clone, Copy)]
struct Cue(&'static str, &'static str);
const LEVEL: Cue = Cue("LEVELUPSOUND", r"Sound\Spells\LevelUp.wav");
const OPEN: Cue = Cue("ChestOpen", r"Sound\Doodad\ChestOpen.wav");
const EPIC: Cue = Cue(
    "HolyImpactDDLow",
    r"Sound\Spells\DirectDamage\HolyImpactDDLow.wav",
);
const ORANGE: Cue = Cue(
    "HolyImpactDDUber",
    r"Sound\Spells\DirectDamage\HolyImpactDDUber.wav",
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
    pub chest: bool,
    card: Option<Rarity>,
    gear: Vec<Piece>,
    necklace: bool,
}
impl Feedback {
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
            && !self.chest
            && self.boss.is_none()
            && self.card.is_none()
            && self.gear.is_empty()
            && !self.necklace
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
    if !prefs.sound_enabled
        || prefs.master_vol <= 0.
        || prefs.sfx_vol <= 0.
        || config.muted
        || !config.enabled
        || config.world_hold
    {
        return;
    }
    // Grade drops after the cache has credited this frame's heroic clear.
    let orange = batch.necklace || batch.gear.iter().any(|p| p.rank(&a) == 5);
    let Ok(chain) = assets.chain.lock() else {
        return;
    };
    for Cue(name, path) in [
        batch.boss,
        batch.level.then_some(LEVEL),
        batch.chest.then_some(OPEN),
        batch
            .card
            .map(|g| if g == Rarity::Legendary { ORANGE } else { EPIC }),
        orange.then_some(TREASURE),
    ]
    .into_iter()
    .flatten()
    {
        if chain.contains(path) {
            messages.write(GlueSound(name));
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
        for Cue(name, path) in [LEVEL, OPEN, EPIC, ORANGE, TREASURE]
            .into_iter()
            .chain(VOICES.iter().map(|r| r.1))
        {
            let kit = cat.by_name(name).unwrap();
            assert_eq!(kit.files.len(), 1);
            assert_eq!(kit.files[0].0, path);
            assert!(chain.contains(path));
        }
    }
}
