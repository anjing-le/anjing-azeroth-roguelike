//! Read through the same local patch chain as the renderer. Never export client data.
use super::*;
use crate::survivors::{mobility, rare, styles};
use benilla_formats::{
    blp_to_rgba, load_m2_mesh, load_spell_catalog, load_spell_visual_catalog, Chain,
};
use std::collections::HashSet;

fn check_blp(chain: &Chain, path: &str) {
    let bytes = chain.read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let (w, h, data) = blp_to_rgba(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert!(
        w > 0 && h > 0 && data.len() == (w * h * 4) as usize,
        "{path}"
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn local_client_archives_open_individually() {
    let path = benilla_formats::wow_data_or_skip!();
    // Count the physical install separately. Base/backup archives do not
    // participate in the client's patch chain and must never mask a bad path.
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&path).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("mpq"))
        {
            benilla_formats::open_chain(&path).unwrap();
            names.push(path.file_name().unwrap().to_owned());
        }
    }
    names.sort();
    assert!(!names.is_empty());
    eprintln!(
        "survivors: {} physical archives opened: {names:?}",
        names.len()
    );
}

#[test]
fn every_skill_has_a_decodable_icon_and_resolvable_visual_chain() {
    let path = benilla_formats::wow_data_or_skip!();
    let mut chain = benilla_formats::open_chain(&path).unwrap();
    let spells = load_spell_catalog(&mut chain).unwrap();
    let visuals = load_spell_visual_catalog(&mut chain).unwrap();
    let mut icons = HashSet::new();
    let mut kits = HashSet::new();
    let mut effects = HashSet::new();
    let class_skills: HashSet<_> = CLASSES
        .iter()
        .flat_map(|c| c.pool.iter().copied())
        .collect();
    assert_eq!(ABILITIES.len(), 102);
    assert_eq!(class_skills.len(), ABILITIES.len());
    for d in ABILITIES {
        assert!(class_skills.contains(d.key), "orphan skill {}", d.key);
        let row = spells
            .get(d.spell)
            .unwrap_or_else(|| panic!("{}: {}", d.key, d.spell));
        assert!(!row.name.is_empty());
        let icon = row.icon.as_deref().unwrap();
        if icons.insert(icon) {
            check_blp(&chain, &format!("{icon}.blp"));
        }
        let s = visuals
            .stages(row.visual)
            .unwrap_or_else(|| panic!("{} visual {}", d.key, row.visual));
        effects.extend(
            [s.missile_model, s.area_effect]
                .into_iter()
                .filter(|&id| id != 0),
        );
        for id in [s.precast, s.cast, s.impact, s.state, s.channel, s.area_kit] {
            if id != 0 && kits.insert(id) {
                let kit = visuals
                    .kit(id)
                    .unwrap_or_else(|| panic!("{} kit {id}", d.key));
                effects.extend(kit.effects().map(|(_, id)| id));
                effects.extend(kit.world_effect);
            }
        }
    }
    let mut textures = HashSet::new();
    for &id in &effects {
        let model = visuals
            .effect_path(id)
            .unwrap_or_else(|| panic!("effect {id}"));
        let parts = load_m2_mesh(&mut chain, model).unwrap_or_else(|e| panic!("{model}: {e}"));
        textures.extend(parts.into_iter().filter_map(|part| part.texture));
    }
    for file in &textures {
        check_blp(&chain, file);
    }
    eprintln!(
        "survivors: {} class skills, {} distinct icons, {} visual kits, {} effects, {} textures",
        ABILITIES.len(),
        icons.len(),
        kits.len(),
        effects.len(),
        textures.len()
    );

    let extra = PASSIVES
        .iter()
        .map(|p| p.spell)
        .chain(
            CLASSES
                .iter()
                .map(|c| mobility::for_class(c.id).unwrap().spell),
        )
        .chain(ABILITIES.iter().flat_map(|d| [d.mark, d.totem.1]))
        .chain(rare::ICONS)
        .chain([
            styles::SHADE,
            styles::POISON,
            styles::IGNITE,
            28158,
            8092,
            23056,
            1535,
            8599,
            12042,
            17,
            642,
            20230,
            774,
            871,
            5720,
            6671,
        ]);
    for id in extra.filter(|&id| id != 0) {
        let row = spells.get(id).unwrap_or_else(|| panic!("spell {id}"));
        let path = row
            .icon
            .as_deref()
            .unwrap_or_else(|| panic!("spell {id} missing icon"));
        check_blp(&chain, &format!("{path}.blp"));
    }
    assert_eq!(
        spells.get(6671).unwrap().icon.as_deref(),
        Some(r"Interface\Icons\INV_Scroll_05")
    );
}

#[test]
fn ui_atlases_and_button_states_decode_from_the_install() {
    let path = benilla_formats::wow_data_or_skip!();
    let chain = benilla_formats::open_chain(&path).unwrap();
    for atlas in [
        r"Icons\INV_Misc_PocketWatch_01",
        r"Icons\INV_Misc_ArmorKit_08",
        r"Icons\INV_Misc_OrnateBox",
        r"Icons\INV_Misc_Book_09",
        r"Icons\INV_Misc_Note_01",
        r"Icons\INV_Misc_Head_Dragon_01",
        r"Icons\INV_Misc_Coin_02",
        r"MainMenuBar\UI-MainMenuBar-Dwarf",
        r"Icons\INV_Misc_QuestionMark",
        r"Tooltips\UI-Tooltip-Background",
        r"Minimap\UI-Minimap-Border",
        r"Minimap\UI-TOD-Indicator",
        r"Glues\CharacterCreate\UI-CharacterCreate-Classes",
        r"PaperDoll\UI-PaperDoll-Slot-Head",
        r"PaperDoll\UI-PaperDoll-Slot-Shoulder",
        r"Icons\INV_Misc_Cape_02",
        r"PaperDoll\UI-PaperDoll-Slot-Chest",
        r"PaperDoll\UI-PaperDoll-Slot-Wrists",
        r"PaperDoll\UI-PaperDoll-Slot-Hands",
        r"PaperDoll\UI-PaperDoll-Slot-Waist",
        r"PaperDoll\UI-PaperDoll-Slot-Legs",
        r"PaperDoll\UI-PaperDoll-Slot-Feet",
        r"Buttons\UI-Panel-MinimizeButton-Up",
        r"Buttons\UI-Panel-MinimizeButton-Down",
        r"Buttons\WHITE8X8",
        r"Buttons\UI-Quickslot2",
        r"TargetingFrame\UI-StatusBar",
        r"Tooltips\UI-Tooltip-Border",
        r"TargetingFrame\UI-TargetingFrame-Rare",
        r"TargetingFrame\UI-RaidTargetingIcons",
        r"Minimap\POIIcons",
        r"Minimap\ObjectIcons",
    ] {
        check_blp(&chain, &format!(r"Interface\{atlas}.blp"));
    }
    for state in ["Up", "Down", "Disabled"] {
        for button in ["ZoomIn", "ZoomOut"] {
            check_blp(
                &chain,
                &format!(r"Interface\Minimap\UI-Minimap-{button}Button-{state}.blp"),
            );
        }
    }
}
