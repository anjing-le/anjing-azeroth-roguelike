//! AZS1: CRC-32/ISO-HDLC of the UTF-8 JSON bytes, then unpadded Base64url.
//! The checksum detects copy errors. Only the usual account importer validates the data.
use super::{AccountSave, HeroProfile};
use serde_json::Value;
use std::io::{self, ErrorKind};

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 0 { 0 } else { 0xedb8_8320 };
        }
    }
    !crc
}

fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() * 4).div_ceil(3));
    for chunk in bytes.chunks(3) {
        let word = u32::from_be_bytes([
            0,
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ]);
        for i in 0..=chunk.len() {
            out.push(ALPHABET[((word >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, reason)
}

fn unbase64(input: &str) -> io::Result<Vec<u8>> {
    let body = input.trim_end_matches('=');
    let padding = input.len() - body.len();
    if body.is_empty() || padding > 2 || (padding != 0 && !input.len().is_multiple_of(4)) {
        return Err(invalid("invalid Base64 length"));
    }
    let mut out = Vec::with_capacity(body.len() / 4 * 3 + 2);
    let (mut buffer, mut bits) = (0u16, 0);
    for ch in body.bytes() {
        let digit = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return Err(invalid("invalid Base64url character")),
        };
        buffer = (buffer << 6) | u16::from(digit);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    if bits == 6 || buffer & ((1 << bits) - 1) != 0 {
        return Err(invalid("truncated or noncanonical Base64"));
    }
    Ok(out)
}

// Sort only HashSets. Slots, loadouts, active pets and the class list are ordered.
fn sort_set(value: &mut Value) {
    if let Some(items) = value.as_array_mut() {
        items.sort_unstable_by(|a, b| {
            a.as_str()
                .cmp(&b.as_str())
                .then_with(|| a.as_u64().cmp(&b.as_u64()))
        });
    }
}

pub(in crate::survivors) fn encode_account(account: &AccountSave) -> io::Result<String> {
    let mut value = serde_json::to_value(account)?;
    for field in ["achievements", "unlocked_cosmetics", "codex_discovered"] {
        sort_set(&mut value[field]);
    }
    sort_set(&mut value["companions"]["owned"]);
    sort_set(&mut value["mounts"]["owned"]);
    // Omit untouched fields (especially empty presets) using the very same
    // #[serde(default)] values that fill them in on an older JSON import.
    let defaults = serde_json::to_value(HeroProfile::default())?;
    if let Some(heroes) = value["heroes"].as_array_mut() {
        for hero in heroes {
            sort_set(&mut hero["collected_gear"]);
            if let Some(fields) = hero.as_object_mut() {
                fields.retain(|key, val| defaults.get(key) != Some(val));
            }
        }
    }
    value.sort_all_objects();
    let bytes = serde_json::to_vec(&value)?;
    Ok(format!("AZS1:{:08X}:{}", crc32(&bytes), base64(&bytes)))
}

pub(in crate::survivors) fn decode_account(input: &str) -> io::Result<AccountSave> {
    let text = input.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if text.starts_with('{') {
        // A space in a hero's name is data, not wrapping.
        return AccountSave::import_json(text);
    }
    let code: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let (checksum, payload) = code
        .strip_prefix("AZS1:")
        .and_then(|rest| rest.split_once(':'))
        .ok_or_else(|| invalid("expected AZS1 or account JSON"))?;
    if checksum.len() != 8 || !checksum.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid("expected eight CRC32 hex digits"));
    }
    let expected = u32::from_str_radix(checksum, 16).map_err(|_| invalid("invalid CRC32"))?;
    let bytes = unbase64(payload)?;
    if crc32(&bytes) != expected {
        return Err(invalid("CRC32 mismatch"));
    }
    let json = std::str::from_utf8(&bytes).map_err(|_| invalid("invalid UTF-8"))?;
    AccountSave::import_json(json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    fn populated() -> AccountSave {
        let mut account = AccountSave {
            shared_talent_points: 51,
            talent_xp: 87,
            gold: u64::MAX - 1,
            tomes: [4,2,1,3,8],
            marks: 72,
            active_class: 8,
            endless_best_floor: 14,
            achievement_points: 250,
            achievements: ["first_boss".into(), "heroic".into()].into(),
            codex_discovered: ["sigil.1".into(), "charm.2".into()].into(),
            unlocked_cosmetics: ["cloak".into(), "helm".into()].into(),
            mounts: serde_json::from_str(
                r#"{"owned":[24252,17481],"preferred":[17481,24252,null,null,null,null,null,null,null]}"#
            ).unwrap(),
            daily_bests: serde_json::from_str(
                r#"{"2026-12-28":{"cleared":true,"floor":3,"bosses":5,"kills":1234}}"#
            ).unwrap(),
            ..AccountSave::default()
        };
        account.unlocked_zones.push("ungoro_crater".into());
        account.max_heroic_by_zone.insert("ungoro_crater".into(), 5);
        account.gear_misses.insert("ungoro_crater:2".into(), 17);
        account.perks.insert("sharp_eye".into(), 3);
        account.companions.owned.insert("whelp".into());
        account.companions.active.insert(0, "whelp".into());
        assert_eq!(account.heroes.len(), 9);
        for (i, hero) in account.heroes.iter_mut().enumerate() {
            let class = super::super::data::CLASSES[i].id;
            hero.name = format!("林 风{i}");
            hero.appearance.hair_color = 3;
            hero.active_loadout = i % 3;
            hero.talent_loadouts[1] = [("1".into(), 5), ("2".into(), 3)].into();
            hero.choices[1].utility[2] = true;
            for (tier, slot) in [(6, 0), (9, 9)] {
                let key = format!("set.{class}.{tier}.{slot}");
                hero.collected_gear.insert(key.clone());
                hero.gear_quality
                    .insert(key.clone(), if tier == 9 { 5 } else { 3 });
                hero.equipped_gear[slot] = Some(key);
            }
            hero.presets[2].saved = true;
            hero.presets[2].gear = hero.equipped_gear.clone();
            hero.presets[2].book = hero.talent_loadouts[1].clone();
        }
        account
    }

    #[test]
    fn all_classes_survive_wrapped_chat_and_reencode_identically() {
        let account = populated();
        let code = encode_account(&account).unwrap();
        assert!(code.starts_with("AZS1:"));
        let body = &code[14..];
        assert!(body.bytes().all(|c| ALPHABET.contains(&c)));
        let json = unbase64(body).unwrap();
        assert!(json.len() < serde_json::to_vec(&account).unwrap().len());
        assert_eq!(
            serde_json::from_slice::<AccountSave>(&json).unwrap(),
            account
        );

        let mut rng = StdRng::seed_from_u64(5875);
        let mut wrapped = String::from("\u{feff} \r\n");
        for (i, ch) in code.chars().enumerate() {
            if i == 2 || i == 10 || rng.gen_ratio(1, 37) {
                wrapped.push_str("\r\n \t\u{3000}");
            }
            wrapped.push(ch);
        }
        wrapped.push('\n');
        let decoded = decode_account(&wrapped).unwrap();
        assert_eq!(decoded, account);
        assert_eq!(encode_account(&decoded).unwrap(), code);
    }

    #[test]
    fn legacy_azs1_migrates_armor_once_and_explicit_white_stays_white() {
        let mut a = AccountSave::default();
        let key = "set.1.0.4".to_owned();
        a.max_heroic_by_zone.insert("elwynn_forest".into(), 5);
        a.hero_mut().collected_gear.insert(key.clone());
        let original = encode_account(&a).unwrap();
        let mut loaded = decode_account(&original).unwrap();
        assert_eq!(loaded.hero().gear_quality.get(&key), Some(&3));
        loaded.hero_mut().gear_quality.insert(key.clone(), 0);
        let next = encode_account(&loaded).unwrap();
        assert_eq!(decode_account(&next).unwrap(), loaded);
        assert_eq!(decode_account(&next).unwrap().hero().gear_quality[&key], 0);
    }

    #[test]
    fn corrupted_byte_fails_checksum_before_parsing_json() {
        let code = encode_account(&populated()).unwrap();
        let (header, body) = code.rsplit_once(':').unwrap();
        let mut bytes = unbase64(body).unwrap();
        bytes[0] ^= 1;
        let changed = format!("{header}:{}", base64(&bytes));
        assert_eq!(
            decode_account(&changed).unwrap_err().to_string(),
            "CRC32 mismatch"
        );
    }

    #[test]
    fn known_vectors_and_valid_padding() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        for (raw, encoded) in [
            (&b"f"[..], "Zg"),
            (b"fo", "Zm8"),
            (b"foo", "Zm9v"),
            (&[0xfb, 0xff], "-_8"),
        ] {
            assert_eq!(base64(raw), encoded);
            assert_eq!(unbase64(encoded).unwrap(), raw);
        }
        assert_eq!(unbase64("Zg==").unwrap(), b"f");
        assert_eq!(unbase64("Zm8=").unwrap(), b"fo");
        // Independent UTF-8 fixture (zlib.crc32 and urlsafe_b64encode).
        let decoded = decode_account(
            "AZS1:99d6b65a:eyJoZXJvZXMiOlt7Im5hbWUiOiLmnpcg6aOOIn1dLCJnb2xkIjozMjF9",
        )
        .unwrap();
        assert_eq!(decoded.hero().name, "林 风");
        assert_eq!(decoded.gold, 321);
        assert_eq!(decoded.tomes, [0; 5]);
        assert_eq!(
            decode_account(&encode_account(&decoded).unwrap()).unwrap(),
            decoded
        );
    }

    #[test]
    fn old_json_keeps_spaces_migrates_and_fills_defaults() {
        let old = "\u{feff} \n {\"heroes\":[{\"name\":\"林 风\"}],\n \"unlocked_zones\":[\"azshara\"], \"extra\":7} \r\n";
        let account = decode_account(old).unwrap();
        assert_eq!(account.hero().name, "林 风");
        assert_eq!(account.heroes.len(), 9);
        assert_eq!(account.unlocked_zones, ["elwynn_forest", "feralas"]);
        assert_eq!(
            AccountSave::import(&encode_account(&account).unwrap()).unwrap(),
            account
        );
    }

    #[test]
    fn malformed_or_truncated_input_never_imports_defaults() {
        for bad in [
            "",
            " \n",
            "{}",
            "[]",
            r#"{"heroes":[]}"#,
            r#"{"heroes":["#,
            "AZS2:A3A6BF43:e30",
            "AZS1:",
            "AZS1:12345678:",
            "AZS1:nnnnnnnn:e30",
            "AZS1:+3A6BF43:e30",
            "AZS1:A3A6BF43:e30",
            "AZS1:9DE3B68A:eyJoZXJvZXMiOltdfQ==",
        ] {
            assert!(decode_account(bad).is_err(), "{bad}");
        }
        for bad in [
            "A", "Zm9vA", "Zg=", "Zg===", "Zm9v=", "Zh", "Zm9", "Z=g", "+/", "你好",
        ] {
            assert!(unbase64(bad).is_err(), "{bad}");
        }
        let code = encode_account(&populated()).unwrap();
        for end in [1, 13, 14, code.len() / 2, code.len() - 1] {
            assert!(decode_account(&code[..end]).is_err());
        }
    }
}
