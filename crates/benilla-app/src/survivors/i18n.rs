//! Localized Survivors text. Gameplay stores stable keys so changing language never rerolls a card.
use super::{data, Notice};
use crate::local_state;
use bevy::prelude::*;

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Locale {
    En,
    #[default]
    Zh,
}

impl Locale {
    pub fn load() -> Self {
        let saved = local_state::home()
            .and_then(|dir| local_state::read_to_string(&dir.join("survivors-locale.txt")).ok());
        match saved.as_deref().map(str::trim) {
            Some("en") => Self::En,
            _ => Self::Zh,
        }
    }
    pub fn toggle(&mut self, fonts: &HudFont) {
        if !fonts.has_zh {
            warn!("survivors: Chinese unavailable, set WOW_CJK_FONT to a single-face Chinese TTF");
            return;
        }
        *self = if self.zh() { Self::En } else { Self::Zh };
        if let Some(dir) = local_state::home() {
            if let Err(e) =
                local_state::write_atomic(&dir.join("survivors-locale.txt"), self.text("en", "zh"))
            {
                warn!("survivors: could not save language: {e}");
            }
        }
    }
    pub fn zh(self) -> bool {
        self == Self::Zh
    }
    pub fn text<'a>(self, en: &'a str, zh: &'a str) -> &'a str {
        if self.zh() {
            zh
        } else {
            en
        }
    }
    pub fn race(self, race: u8) -> &'static str {
        if self.zh() {
            [
                "",
                "人类",
                "兽人",
                "矮人",
                "暗夜精灵",
                "亡灵",
                "牛头人",
                "侏儒",
                "巨魔",
            ]
            .get(race as usize)
            .copied()
            .unwrap_or("")
        } else {
            crate::char_select::race_name(race)
        }
    }
    pub fn class(self, c: &data::ClassDef) -> &'static str {
        self.text(
            c.name,
            match c.id {
                1 => "战士",
                2 => "圣骑士",
                3 => "猎人",
                4 => "潜行者",
                5 => "牧师",
                7 => "萨满祭司",
                8 => "法师",
                9 => "术士",
                11 => "德鲁伊",
                _ => "冒险者",
            },
        )
    }
    pub fn map(self, m: &data::MapDef) -> &'static str {
        self.text(m.name, location(m.name))
    }
    pub fn zone(self, m: &data::MapDef) -> &'static str {
        self.text(m.zone, location(m.zone))
    }
    pub fn victory(self, m: &data::MapDef) -> &'static str {
        self.text(
            m.victory,
            match m.name {
                "Stormwind Training Grounds" | "Orgrimmar Training Grounds" => "训练结束。",
                "The Barrens" => "贫瘠之地已被你征服。",
                "The Dark Portal" => "黑暗之门归于沉寂。",
                "Gates of Ahn'Qiraj" => "其拉虫人退回了甲虫之墙。",
                "Un'Goro Crater" => "连暴龙之王摩什也倒下了。",
                "Warsong Gulch" => "战歌峡谷的入侵者已被击退。",
                "Arathi Basin" => "阿拉希盆地重获自由。",
                "Feralas" => "通往厄运之槌的道路已经肃清。",
                "Scarlet Monastery" => "血色修道院的钟声止息了。",
                "Alterac Valley" => "奥特兰克山谷的风雪平息了。",
                "Blackrock Mountain" => "黑龙军团溃散了。",
                "Scholomance" => "诅咒教派撤离了凯尔达隆。",
                "Gurubashi Arena" => "全场都在高呼你的名字。",
                "Elwynn Forest" => "艾尔文森林重归安宁。",
                "Durotar" => "杜隆塔尔恢复了平静。",
                "Teldrassil" => "泰达希尔再度繁花盛开。",
                "Dun Morogh" => "你的足迹融化了丹莫罗的冰雪。",
                "Mulgore" => "莫高雷的兽群又能自由奔跑了。",
                "Tirisfal Glades" => "提瑞斯法林地重归安宁。",
                "Westfall" => "西部荒野的农田安全了。",
                "Duskwood" => "暮色森林的诅咒已经解除。",
                "Redridge Mountains" => "赤脊山重归安宁。",
                "Mount Hyjal" => "诺达希尔依然屹立。",
                "Naxxramas" => "克尔苏加德的浮空城陷入黑暗。",
                "Onyxia's Lair" => "黑龙公主的烈焰熄灭了。",
                _ => "战斗胜利！",
            },
        )
    }
    pub fn notice(self, n: Notice, click: bool) -> String {
        match n {
            Notice::Approaching(name) => {
                if self.zh() {
                    format!("{}正在逼近！", boss(name))
                } else {
                    format!("{name} approaches!")
                }
            }
            Notice::Floor(f) => format!(
                "{} {f}",
                self.text("Endless  ·  Floor", "无尽模式  ·  层数")
            ),
            Notice::Slaughter => self
                .text(
                    "Slaughter! An elite patrol is coming.",
                    "屠戮！精英小队来袭！",
                )
                .into(),
            Notice::Frenzy => self
                .text(
                    "Enrage! The boss strikes faster.",
                    "首领狂暴！躲开连续攻击！",
                )
                .into(),
            Notice::FinalCache => self.text("The final chest is ready!", "首领宝箱已可开启！").into(),
            Notice::CacheNeedsGold(cost) => {
                if self.zh() {
                    format!("开启战场宝箱需要 {cost} 金币！")
                } else {
                    format!("This cache needs {cost} gold.")
                }
            }
            Notice::Explosive => self
                .text("Destroy the explosive orb!", "易爆！击破火球！")
                .into(),
            Notice::Rare(i) => format!(
                "{}  ·  {}",
                self.text("Rare elite sighted", "发现银龙稀有精英"),
                super::rare::name(i, self)
            ),
            Notice::Mount(i) => format!(
                "{}  ·  {}",
                self.text("New mount", "获得新坐骑"),
                super::mounts::name(i, self)
            ),
            Notice::Achievement(i) => format!(
                "{}  ·  {}",
                self.text("Achievement", "达成成就"),
                super::perks::achievement_name(i, self)
            ),
            Notice::Surrounded => self.text("They're surrounding you!", "你被包围了！").into(),
            Notice::Slain(name) => match (self, click) {
                (Self::Zh, true) => format!("已击败{}！靠近并点击宝箱", boss(name)),
                (Self::Zh, false) => format!("已击败{}！靠近宝箱领取奖励", boss(name)),
                (Self::En, true) => format!("{name} is slain! Click the chest up close."),
                (Self::En, false) => format!("{name} is slain! Approach the chest."),
            },
            Notice::Learn(m) => {
                if self.zh() {
                    format!("已学会{}！遇险自动施放", mobility(m).0)
                } else {
                    format!("You learned {m}! Activates automatically in danger.")
                }
            }
            Notice::Talent(n) => {
                if self.zh() {
                    format!("获得 {n} 点账号天赋点！")
                } else {
                    format!("Account talent points +{n}!")
                }
            }
            Notice::Gear(p, race) => format!(
                "{} · {}",
                self.text("Collected", "新增收藏"),
                p.label(self, race)
            ),
            Notice::Relic(r) => format!("{} · {}", self.text("Relic", "获得遗物"), r.name(self)),
            Notice::Opened(name) => {
                if self.zh() {
                    format!("已击败{}！领主宝箱已开启", boss(name))
                } else {
                    format!("{name} is slain! Chest opened.")
                }
            }
        }
    }
}

#[derive(Resource)]
pub(super) struct HudFont {
    pub en: Handle<Font>,
    pub zh: Handle<Font>,
    pub has_zh: bool,
}
impl HudFont {
    pub fn load(server: &AssetServer, fonts: &mut Assets<Font>, locale: &mut Locale) -> Self {
        let en = crate::char_select::wow_font(server);
        let zh = cjk_font().map(|font| fonts.add(font));
        Self::resolve(en, zh, locale)
    }
    fn resolve(en: Handle<Font>, zh: Option<Handle<Font>>, locale: &mut Locale) -> Self {
        if let Some(zh) = zh {
            Self {
                en,
                zh,
                has_zh: true,
            }
        } else {
            warn!("survivors: no usable Chinese font, displaying English. Set WOW_CJK_FONT to a Chinese .ttf");
            *locale = Locale::En;
            Self {
                zh: en.clone(),
                en,
                has_zh: false,
            }
        }
    }
    pub fn get(&self, lang: Locale) -> &Handle<Font> {
        if lang.zh() {
            &self.zh
        } else {
            &self.en
        }
    }
    pub fn toggle_text(&self) -> &'static str {
        if self.has_zh {
            "简体中文 / EN"
        } else {
            "English (no CJK font)"
        }
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
#[path = "font_face.rs"]
mod font_face;

fn static_chinese(face: &ttf_parser::Face<'_>) -> bool {
    !face.is_variable()
        && face
            .raw_face()
            .table(ttf_parser::Tag::from_bytes(b"CFF2"))
            .is_none()
        && "A0简体中文领主宝箱技能".chars().all(|c| {
            face.glyph_index(c)
                .and_then(|id| face.glyph_bounding_box(id))
                .is_some()
        })
}

fn parse_font(bytes: Vec<u8>) -> Option<Font> {
    if bytes.starts_with(b"ttcf") || !static_chinese(&ttf_parser::Face::parse(&bytes, 0).ok()?) {
        return None;
    }
    Font::try_from_bytes(bytes).ok()
}

#[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
fn desktop_font(bytes: Vec<u8>) -> Option<Font> {
    let Some(count) = ttf_parser::fonts_in_collection(&bytes) else {
        return parse_font(bytes);
    };
    let face = (0..count.min(128))
        .filter_map(|i| ttf_parser::Face::parse(&bytes, i).ok())
        .filter(static_chinese)
        .max_by_key(|face| {
            let sc = face
                .names()
                .into_iter()
                .filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
                .filter_map(|n| n.to_string())
                .any(|n| n.contains("SC"));
            (
                sc,
                std::cmp::Reverse(face.weight().to_number().abs_diff(600)),
            )
        })?;
    parse_font(font_face::standalone(&face)?)
}

#[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
fn candidates(
    explicit: Option<std::path::PathBuf>,
    data: Option<std::path::PathBuf>,
) -> Vec<std::path::PathBuf> {
    use std::path::PathBuf;
    let mut paths: Vec<PathBuf> = explicit.into_iter().collect();
    if let Some(dir) = data {
        let fonts = dir.join("Fonts");
        paths.extend(
            ["FZLBJW.TTF", "FZXHLJW.TTF", "ARKai_T.ttf", "ARKai_C.ttf"]
                .map(|file| fonts.join(file)),
        );
        // Also allow arbitrary names and lowercase extensions on case-sensitive disks.
        let mut user: Vec<_> = std::fs::read_dir(&fonts)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("ttc")
                })
            })
            .collect();
        user.sort();
        for path in user {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot")
            .or_else(|| std::env::var_os("WINDIR"))
            .unwrap_or_else(|| r"C:\Windows".into());
        let fonts = PathBuf::from(root).join("Fonts");
        paths.extend(
            [
                "simhei.ttf",
                "msyh.ttf",
                "msyh.ttc",
                "Deng.ttf",
                "simkai.ttf",
                "simfang.ttf",
                "arialuni.ttf",
            ]
            .map(|name| fonts.join(name)),
        );
    }
    #[cfg(not(windows))]
    paths.extend(
        [
            "/System/Library/Fonts/STHeiti Medium.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansCJKsc-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansSC-Regular.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttf",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttf",
        ]
        .map(PathBuf::from),
    );
    paths
}

#[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
pub(super) fn cjk_font() -> Option<Font> {
    for path in candidates(
        std::env::var_os("WOW_CJK_FONT").map(Into::into),
        std::env::var_os("WOW_DATA").map(Into::into),
    ) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if let Some(font) = desktop_font(bytes) {
            info!("survivors: Chinese font loaded from {}", path.display());
            return Some(font);
        }
        warn!("survivors: unusable Chinese font at {}", path.display());
    }
    None
}

// On mobile only consume the single face selected and outline-checked by the launcher.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub(super) fn cjk_font() -> Option<Font> {
    let file = std::path::PathBuf::from(std::env::var_os("WOW_CJK_FONT")?);
    if !file.extension()?.eq_ignore_ascii_case("ttf") {
        return None;
    }
    parse_font(std::fs::read(file).ok()?)
}

/// A web host can provide the player's TTF bytes before boot without a filesystem or network read.
#[cfg(target_arch = "wasm32")]
fn cjk_font() -> Option<Font> {
    use wasm_bindgen::JsCast;
    let value = js_sys::Reflect::get(&js_sys::global(), &"WOW_CJK_FONT".into()).ok()?;
    let bytes = value.dyn_into::<js_sys::Uint8Array>().ok()?;
    parse_font(bytes.to_vec())
}

pub(super) fn mobility(name: &str) -> (&'static str, &'static str) {
    match name {
        "Concussion Blow" => ("震荡猛击", "使 6 码内最近的敌人昏迷 1.5 秒。"),
        "Blessing of Freedom" => ("自由祝福", "移动速度提高 60%，持续 5 秒。"),
        "Aspect of the Cheetah" => ("猎豹守护", "移动速度提高 70%，持续 4 秒。"),
        "Sprint" => ("疾跑", "移动速度提高 80%，持续 4 秒。"),
        "Fade" => (
            "渐隐术",
            "击退并减速近身小怪，受到伤害降低 70%，移速提高 40%，持续 4 秒。",
        ),
        "Ghost Wolf" => ("幽魂之狼", "化为幽魂之狼，移动速度提高 60%，持续 6 秒。"),
        "Frost Nova" => ("冰霜新星", "冻结 8 码内的敌人 2.5 秒。"),
        "Howl of Terror" => ("恐惧嚎叫", "恐惧 12 码内的敌人，持续 4 秒。"),
        "Dash" => ("急奔", "移动速度提高 80%，持续 4 秒。"),
        _ => ("位移技能", "快速移动。"),
    }
}

pub(super) fn ability(key: &str) -> &'static str {
    match key {
        "shield_slam" => "盾牌猛击",
        "bloodthirst" => "嗜血",
        "holy_light" => "圣光术",
        "holy_shield" => "神圣之盾",
        "retribution_aura" => "惩罚光环",
        "raptor_strike" => "猛禽一击",
        "frost_trap" => "冰霜陷阱",
        "immolation_trap" => "献祭陷阱",
        "wyvern_sting" => "翼龙钉刺",
        "backstab" => "背刺",
        "garrote" => "绞喉",
        "ambush" => "伏击",
        "hemorrhage" => "出血",
        "kick" => "脚踢",
        "mind_flay" => "精神鞭笞",
        "renew" => "恢复",
        "flash_heal" => "快速治疗",
        "devouring_plague" => "噬灵瘟疫",
        "stormstrike" => "风暴打击",
        "chain_heal" => "治疗链",
        "fire_nova_totem" => "火焰新星图腾",
        "ice_barrier" => "寒冰护体",
        "drain_life" => "吸取生命",
        "fear" => "恐惧术",
        "conflagrate" => "燃烧",
        "ferocious_bite" => "凶猛撕咬",
        "swipe" => "挥击",
        "rake" => "扫击",
        "regrowth" => "愈合",
        "frostbolt" => "寒冰箭",
        "fireball" => "火球术",
        "arcane_missiles" => "奥术飞弹",
        "frost_nova" => "冰霜新星",
        "arcane_explosion" => "魔爆术",
        "blizzard" => "暴风雪",
        "flamestrike" => "烈焰风暴",
        "fire_blast" => "火焰冲击",
        "cone_of_cold" => "冰锥术",
        "blast_wave" => "冲击波",
        "pyroblast" => "炎爆术",
        "cleave" => "顺劈斩",
        "heroic_strike" => "英勇打击",
        "whirlwind" => "旋风斩",
        "thunder_clap" => "雷霆一击",
        "sweeping_strikes" => "横扫攻击",
        "demoralizing_shout" => "挫志怒吼",
        "execute" => "斩杀",
        "mortal_strike" => "致死打击",
        "retaliation" => "反击风暴",
        "sinister_strike" => "邪恶攻击",
        "eviscerate" => "剔骨",
        "blade_flurry" => "剑刃乱舞",
        "rupture" => "割裂",
        "gouge" => "凿击",
        "kidney_shot" => "肾击",
        "smite" => "惩击",
        "shadow_word_pain" => "暗言术：痛",
        "holy_fire" => "神圣之火",
        "mind_blast" => "心灵震爆",
        "holy_nova" => "神圣新星",
        "psychic_scream" => "心灵尖啸",
        "power_word_shield" => "真言术：盾",
        "shadow_bolt" => "暗影箭",
        "corruption" => "腐蚀术",
        "curse_of_agony" => "痛苦诅咒",
        "immolate" => "献祭",
        "rain_of_fire" => "火焰之雨",
        "hellfire" => "地狱烈焰",
        "death_coil" => "死亡缠绕",
        "searing_pain" => "灼热之痛",
        "shadowburn" => "暗影灼烧",
        "arcane_shot" => "奥术射击",
        "multi_shot" => "多重射击",
        "serpent_sting" => "毒蛇钉刺",
        "volley" => "乱射",
        "explosive_trap" => "爆炸陷阱",
        "concussive_shot" => "震荡射击",
        "aimed_shot" => "瞄准射击",
        "lightning_bolt" => "闪电箭",
        "chain_lightning" => "闪电链",
        "earth_shock" => "地震术",
        "flame_shock" => "烈焰震击",
        "frost_shock" => "冰霜震击",
        "searing_totem" => "灼热图腾",
        "magma_totem" => "熔岩图腾",
        "lightning_shield" => "闪电之盾",
        "hammer_of_wrath" => "愤怒之锤",
        "consecration" => "奉献",
        "holy_shock" => "神圣震击",
        "exorcism" => "驱邪术",
        "holy_wrath" => "神圣愤怒",
        "hammer_of_justice" => "制裁之锤",
        "divine_shield" => "圣盾术",
        "judgement" => "审判",
        "wrath" => "愤怒",
        "moonfire" => "月火术",
        "starfire" => "星火术",
        "hurricane" => "飓风",
        "insect_swarm" => "虫群",
        "entangling_roots" => "纠缠根须",
        "thorns" => "荆棘术",
        "rejuvenation" => "回春术",
        "battle_shout" => "战斗怒吼",
        "rend" => "撕裂",
        "bloodrage" => "血性狂暴",
        "redemption" => "救赎",
        "auto_shot" => "自动射击",
        "kill_command" => "杀戮命令",
        "hunters_mark" => "猎人印记",
        "ghostly_strike" => "鬼魅攻击",
        "adrenaline_rush" => "冲动",
        "slice_and_dice" => "切割",
        "seal_fate" => "封印命运",
        "lightwell" => "光束泉",
        "healing_wave" => "治疗波",
        "rockbiter_weapon" => "石化武器",
        "polymorph" => "变形术",
        "soul_fire" => "灵魂之火",
        "demonic_empowerment" => "恶魔增效",
        "faerie_fire" => "精灵之火",
        "shred" => "撕碎",
        _ => "未知法术",
    }
}

pub(super) fn passive(key: &str) -> &'static str {
    match key {
        "might" => "战争符文",
        "fortitude" => "泰坦圣印",
        "pack" => "迅捷长靴",
        "renew" => "生命泉水",
        "intellect" => "极速符文",
        "amplify" => "扩散宝珠",
        "detect" => "贪婪磁石",
        "wisdom" => "老兵卷轴",
        "wild" => "精钢护板",
        "kings" => "精准透镜",
        _ => "未知强化",
    }
}

pub(super) fn location(key: &str) -> &'static str {
    if let Some(i) = super::gear::loot_table::zone(key) {
        return super::gear::loot_table::ZONES[i].name.1;
    }
    match key {
        "Ashenvale" => "灰谷",
        "Arathi Highlands" => "阿拉希高地",
        "Alterac Mountains" => "奥特兰克山脉",
        "Burning Steppes" => "燃烧平原",
        "Western Plaguelands" => "西瘟疫之地",
        "Stormwind Training Grounds" => "暴风城训练场",
        "Orgrimmar Training Grounds" => "奥格瑞玛训练场",
        "Stormwind City" => "暴风城",
        "Orgrimmar" => "奥格瑞玛",
        "The Barrens" => "贫瘠之地",
        "Kalimdor" => "卡利姆多",
        "The Dark Portal" => "黑暗之门",
        "Blasted Lands" => "诅咒之地",
        "Gates of Ahn'Qiraj" => "安其拉之门",
        "Silithus" => "希利苏斯",
        "Fire Plume Ridge" => "火羽山",
        "Tanaris" => "塔纳利斯",
        "Gurubashi Arena" => "古拉巴什竞技场",
        "Stranglethorn Vale" => "荆棘谷",
        "Elwynn Forest" => "艾尔文森林",
        "Eastern Kingdoms" => "东部王国",
        "Durotar" => "杜隆塔尔",
        "Teldrassil" => "泰达希尔",
        "Dun Morogh" => "丹莫罗",
        "Mulgore" => "莫高雷",
        "Tirisfal Glades" => "提瑞斯法林地",
        "Westfall" => "西部荒野",
        "Duskwood" => "暮色森林",
        "Redridge Mountains" => "赤脊山",
        "Mount Hyjal" => "海加尔山",
        "Naxxramas" => "纳克萨玛斯",
        "Eastern Plaguelands" => "东瘟疫之地",
        "Onyxia's Lair" => "奥妮克希亚的巢穴",
        "Dustwallow Marsh" => "尘泥沼泽",
        _ => "未知区域",
    }
}

pub(super) fn boss(key: &str) -> &'static str {
    if let Some(n) = super::gear::loot_table::translation(key) {
        return n;
    }
    match key {
        "Echeyakee" => "埃其亚基",
        "Takk the Leaper" => "跳跃者塔克",
        "Lakota'mani" => "拉克塔曼",
        "Humar the Pridelord" => "狮王休玛",
        "Agathelos the Raging" => "暴怒的阿迦赛罗斯",
        "Hezrul Bloodmark" => "赫兹鲁尔·血印",
        "Akubar the Seer" => "预言者阿库巴尔",
        "Onyxia" => "奥妮克希亚",
        "Dreadscale Matriarch" => "恐鳞龙母",
        "Emberstrife" => "埃博斯塔夫",
        "Onyxian Warder" => "奥妮克希亚守卫",
        "Brood Marshal" => "龙巢元帅",
        "Lord Azrethoc" => "阿兹雷索克领主",
        "Lord Hel'nurath" => "赫尔努拉斯领主",
        "Teremus the Devourer" => "吞噬者特雷姆斯",
        "Lord Banehollow" => "贝恩霍勒领主",
        "Lord Kazzak" => "卡扎克领主",
        "Kurinnaxx" => "库林纳克斯",
        "General Rajaxx" => "拉贾克斯将军",
        "Moam" => "莫阿姆",
        "Buru the Gorger" => "吞咽者布鲁",
        "Princess Huhuran" => "哈霍兰公主",
        "Ossirian the Unscarred" => "无疤者奥斯里安",
        "Ravasaur Matriarch" => "暴掠龙女王",
        "Uhk'loc" => "乌克洛克",
        "Blazerunner" => "火焰使者",
        "Baron Charr" => "查尔大王",
        "Tyrant Devilsaur" => "暴君魔暴龙",
        "King Mosh" => "暴龙之王摩什",
        "King Bangalash" => "虎王邦加拉什",
        "Mokk the Savage" => "野蛮的莫克",
        "Bloodlord Mandokir" => "血领主曼多基尔",
        "High Priest Thekal" => "高阶祭司塞卡尔",
        "Jin'do the Hexxer" => "妖术师金度",
        "Hakkar" => "哈卡",
        "Mother Fang" => "毒牙母蜘蛛",
        "Narg the Taskmaster" => "工头纳尔格",
        "Hogger" => "霍格",
        "Thuros Lightfingers" => "狡猾的索罗斯",
        "Fedfennel" => "费德菲尼尔",
        "Gruff Swiftbite" => "格拉夫·疾齿",
        "Geolord Mottle" => "地占师墨特",
        "Razormane Dustrunner" => "剃刀鬃尘行者",
        "Razormane Battleguard" => "剃刀鬃卫兵",
        "Burning Blade Neophyte" => "火刃新兵",
        "Death Flayer" => "死亡毒蝎",
        "Burning Blade Cultist" => "火刃信徒",
        "Threggil" => "瑟雷基尔",
        "Uruson" => "乌鲁森",
        "Gnarlpine Defender" => "瘤背防御者",
        "Duskstalker" => "暮色巡游者",
        "Oakenscowl" => "奥肯斯古尔",
        "Gnarlpine Augur" => "瘤背占卜师",
        "Edan the Howler" => "咆哮者伊丹",
        "Timber" => "狂暴的冬狼",
        "Great Father Arctikus" => "霜鬃长老阿克提卡斯",
        "Old Icebeard" => "老冰胡子",
        "Vagash" => "瓦加什",
        "Bjarn" => "白熊比格尔",
        "Prairie Stalker" => "草原捕食者",
        "Mazzranache" => "马兹拉纳其",
        "Snagglespear" => "断矛",
        "Swoop" => "俯冲猎鹰",
        "Elder Plainstrider" => "老平原陆行鸟",
        "Ghost Howl" => "鬼嚎",
        "Farmer Solliden" => "农夫索利丹",
        "Tormented Spirit" => "饱受折磨的灵魂",
        "Bayne" => "贝恩",
        "Ressan the Needler" => "毒针雷萨恩",
        "Fellicent's Shade" => "菲林森特的阴影",
        "Gorefang" => "血牙狼人",
        "Brainwashed Noble" => "被洗脑的贵族",
        "Marisa du'Paige" => "玛里莎·杜派格",
        "Sergeant Brashclaw" => "布拉克爪中士",
        "Klaven Mortwake" => "克拉文·摩特维克",
        "Lupos" => "鲁伯斯",
        "Vultros" => "秃鹫之王",
        "Naraxis" => "纳拉克西斯",
        "Nightbane Vile Fang" => "夜行邪齿狼人",
        "Nightbane Tainted One" => "夜行堕落狼人",
        "Fenros" => "芬罗斯",
        "Nefaru" => "奈法鲁",
        "Blackrock Hunter" => "黑石猎人",
        "Singe" => "辛格",
        "Tharil'zun" => "萨瑞尔祖恩",
        "Blackrock Gladiator" => "黑石角斗士",
        "Rohh the Silent" => "沉默的罗恩",
        "Kazon" => "卡松",
        "Prince Xavalis" => "萨瓦里斯王子",
        "Lady Hederine" => "赫达琳女士",
        "Taerar" => "泰拉尔",
        "Lethon" => "莱索恩",
        "Emeriss" => "艾莫莉丝",
        "Ysondre" => "伊森德雷",
        "Anub'Rekhan" => "阿努布雷坎",
        "Grand Widow Faerlina" => "黑女巫法琳娜",
        "Patchwerk" => "帕奇维克",
        "Gluth" => "格拉斯",
        "Thaddius" => "塔迪乌斯",
        "Kel'Thuzad" => "克尔苏加德",
        _ => "领主",
    }
}

/// Static labels are translated in place. Dynamic text is owned by the corresponding HUD system.
#[derive(Component)]
pub(super) struct Words(pub &'static str, pub &'static str);

#[allow(clippy::type_complexity)]
pub(super) fn sync(
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    roots: Query<
        Entity,
        Or<(
            With<super::hud::HudRoot>,
            With<super::hud::LevelUpRoot>,
            With<super::hud::PauseRoot>,
            With<super::hud::OverRoot>,
            With<super::hud::GameTooltip>,
        )>,
    >,
    children: Query<&Children>,
    mut texts: Query<(&mut TextFont, &mut Text, Option<&Words>)>,
) {
    if !lang.is_changed() && !fonts.is_changed() {
        return;
    }
    for root in &roots {
        for e in children.iter_descendants(root) {
            if let Ok((mut font, mut text, words)) = texts.get_mut(e) {
                font.font = fonts.get(*lang).clone();
                if let Some(words) = words {
                    text.0 = lang.text(words.0, words.1).into();
                }
            }
        }
    }
}

pub(super) fn boss_yell(name: &str, lang: Locale) -> Option<&'static str> {
    let (en, zh) = match name {
        // Elwynn Forest
        "Hogger" => ("Grrr... fresh meat!", "呜噜……新鲜的肉！"),
        "Mother Fang" => (
            "Mother Fang skitters out of the mine!",
            "毒牙之母从矿洞深处爬了出来！",
        ),
        "Rhahk'Zor" => (
            "VanCleef pay big for your heads!",
            "范克里夫会花大价钱买你们的脑袋！",
        ),
        "Mr. Smite" => (
            "We're under attack! Avast, ye swabs! Repel the invaders!",
            "我们遭到袭击了！站住，蠢货们，击退入侵者！",
        ),
        "Edwin VanCleef" => ("Lapdogs, all of you!", "你们全都是走狗！"),
        // Duskwood
        "Naraxis" => (
            "Naraxis drops from the branches!",
            "纳拉克西斯从树梢扑了下来！",
        ),
        "Mor'Ladim" => (
            "You will join my army in death!",
            "你们将在死亡中加入我的大军！",
        ),
        "Stitches" => ("Stitches hungry! Stitches eat!", "缝合怪饿了！缝合怪要吃！"),
        "Lupos" => (
            "Lupos howls, and the Nightbane answer!",
            "卢普斯发出嚎叫，夜行狼群齐声回应！",
        ),
        "Morbent Fel" => (
            "The dead of Raven Hill rise at my command!",
            "乌鸦岭的亡者们，听我号令起立吧！",
        ),
        // Warsong Gulch
        "Doomguard Commander" => (
            "Your world is ours to burn!",
            "你们的世界注定由我们来焚毁！",
        ),
        "Mannoroth's Herald" => ("Kneel before the Legion!", "向燃烧军团跪拜吧！"),
        "Varimathras" => (
            "The dreadlords remember Warsong. Do you?",
            "恐惧魔王记得战歌峡谷，你还记得吗？",
        ),
        "Lord Hel'nurath" => (
            "Who dares summon Hel'nurath? Your soul is forfeit!",
            "谁敢召唤赫尔努拉斯？你的灵魂归我了！",
        ),
        "Lord Kazzak" => ("All mortals will perish!", "所有凡人都将毁灭！"),
        // Un'Goro Crater
        "Ravasaur Matriarch" => (
            "The Ravasaur Matriarch shrieks, and her pack answers!",
            "暴掠龙族母发出尖啸，族群纷纷围拢过来！",
        ),
        "Uhk'loc" => (
            "Uhk'loc beats his chest and charges!",
            "乌克洛克捶打胸膛，猛冲而来！",
        ),
        "Lar'korwi" => (
            "Lar'korwi comes for whoever took her eggs!",
            "拉克维向偷蛋者扑杀而来！",
        ),
        "Tyrant Devilsaur" => (
            "The ground shakes as a Tyrant Devilsaur bursts from the trees!",
            "大地震颤，暴君魔暴龙冲出了丛林！",
        ),
        "King Mosh" => (
            "King Mosh roars, and the whole crater falls silent.",
            "暴龙之王摩什一声怒吼，整个环形山陷入死寂。",
        ),
        // Arathi Basin
        "Kovork" => (
            "Kovork crush little ones! Basin belong to Boulderfist!",
            "科沃克碾碎小个子！盆地属于石拳氏族！",
        ),
        "Nimar the Slayer" => (
            "Your head will hang in Witherbark Village!",
            "你的头颅将被挂在枯木部族！",
        ),
        "Marez Cowl" => (
            "The Syndicate thanks you for your sacrifice.",
            "辛迪加感谢你的牺牲。",
        ),
        "Lord Falconcrest" => (
            "The Basin was always Alterac's. We are only taking it back.",
            "盆地本就属于奥特兰克，我们只是取回失地。",
        ),
        "Lord Aliden Perenolde" => (
            "Alterac will rise again, and the Highlands will kneel to it!",
            "奥特兰克必将复兴，高地终将臣服！",
        ),
        // Feralas
        "Zevrim Thornhoof" => (
            "Your blood will feed the forest's corruption!",
            "你们的鲜血将滋养森林的腐化！",
        ),
        "Alzzin the Wildshaper" => (
            "The wilds will consume you!",
            "荒野将会吞噬你们！",
        ),
        "Tendris Warpwood" => (
            "Who disturbs the Warpwood?",
            "是谁惊扰了扭木？",
        ),
        "Immol'thar" => (
            "Immol'thar breaks free of its prison!",
            "伊莫塔尔挣脱了牢笼！",
        ),
        "King Gordok" => ("Me smash! You die!", "我砸！你死！"),
        // Gurubashi Arena
        "High Priestess Jeklik" => (
            "Lord Hir'eek, grant me wings of vengeance!",
            "希里克大人，赐予我复仇之翼！",
        ),
        "High Priest Venoxis" => (
            "Let the coils of hate unfurl!",
            "让仇恨的毒蛇盘绕出击吧！",
        ),
        "Bloodlord Mandokir" => (
            "I'll feed your souls to Hakkar himself!",
            "我要把你们的灵魂亲手献给哈卡！",
        ),
        "Jin'do the Hexxer" => (
            "Welcome to da great show, friends. Step right up to die!",
            "欢迎来到盛大演出，朋友们，上来受死吧！",
        ),
        "Hakkar the Soulflayer" => (
            "PRIDE HERALDS THE END OF YOUR WORLD. COME, MORTALS! FACE THE WRATH OF THE SOULFLAYER!",
            "傲慢预示着你们世界的终结！来吧，凡人们，直面夺灵者的怒火！",
        ),
        // Scarlet Monastery
        "Houndmaster Loksey" => ("Release the hounds!", "放狗！"),
        "Arcanist Doan" => (
            "You will not defile these mysteries!",
            "你们休想亵渎这些奥秘！",
        ),
        "Herod" => (
            "Ah, I've been waiting for a real challenge!",
            "啊，我一直在等一场真正的挑战！",
        ),
        "Scarlet Commander Mograine" => (
            "Infidels! They must be purified!",
            "异端！他们必须被净化！",
        ),
        "High Inquisitor Whitemane" => (
            "Mograine has fallen? You shall pay for this treachery!",
            "莫格莱尼倒下了？你们必将为这背叛付出代价！",
        ),
        // Alterac Valley
        "Korrak the Bloodrager" => (
            "Korrak smash puny ones!",
            "科尔拉克碾碎弱小的家伙！",
        ),
        "Ivus the Forest Lord" => (
            "Who disturbs the slumber of the forest?",
            "是谁惊扰了森林的沉眠？",
        ),
        "Lokholar the Ice Lord" => (
            "I am the Ice Lord. Your blood will freeze in your veins!",
            "我乃冰雪之王，你们的血液将在血管中冻结！",
        ),
        "Glacius the Frozen Titan" => (
            "The mountain remembers. The mountain will bury you!",
            "群山铭记一切，群山必将埋葬你们！",
        ),
        "Azuregos" => (
            "This place is under my protection. The mysteries of the arcane shall remain inviolate!",
            "此地受我守护，奥术的奥秘不容侵犯！",
        ),
        // Blackrock Mountain
        "General Angerforge" => (
            "Dark Iron! To arms! Crush the intruders!",
            "黑铁氏族！拿起武器！粉碎入侵者！",
        ),
        "Warchief Rend Blackhand" => (
            "Blackrock will never fall! For the true Horde!",
            "黑石永不陷落！为了真正的部落！",
        ),
        "Emperor Dagran Thaurissan" => (
            "Come to aid the Throne!",
            "前来护驾！",
        ),
        "Majordomo Executus" => (
            "Reckless mortals! None may challenge the sons of the living flame!",
            "鲁莽的凡人！无人能够挑战活焰之子！",
        ),
        "Nefarian" => (
            "Well done, my minions. Now let's see how they contend with the true Lord of Blackrock Spire!",
            "干得好，我的爪牙们。现在看看他们如何面对黑石塔真正的主人！",
        ),
        // Scholomance
        "Kirtonos the Herald" => (
            "Who dares call me from the shadows?",
            "是谁敢将我从暗影中唤出？",
        ),
        "Ras Frostwhisper" => (
            "Your warmth will not last here.",
            "你的体温在这里撑不了多久。",
        ),
        "Doctor Theolen Krastinov" => (
            "Hold still. This will only hurt the whole time.",
            "别动，这只会从头疼到尾。",
        ),
        "Lord Alexei Barov" => (
            "The Barov name still means something in these halls.",
            "巴罗夫之名在这座大厅里依然举足轻重。",
        ),
        "Darkmaster Gandling" => (
            "School is in session. Class dismissed.",
            "现在开始上课……下课了。",
        ),
        // Gates of Ahn'Qiraj
        "Kurinnaxx" => (
            "The sands erupt as Kurinnaxx surfaces!",
            "黄沙喷涌，库林纳克斯破土而出！",
        ),
        "General Rajaxx" => (
            "Impudent fool! I will kill you myself!",
            "狂妄的蠢货！我要亲手杀了你！",
        ),
        "Princess Huhuran" => (
            "Princess Huhuran goes into a frenzy!",
            "哈霍兰公主陷入了狂乱！",
        ),
        "Ossirian the Unscarred" => (
            "Sands of the desert, rise and block out the sun!",
            "沙漠之沙啊，升起并遮蔽烈日吧！",
        ),
        "C'Thun" => ("YOU ARE ALREADY DEAD.", "你已经死了。"),
        // Naxxramas
        "Anub'Rekhan" => (
            "Ahh... welcome to my parlor.",
            "啊……欢迎光临我的客厅。",
        ),
        "Noth the Plaguebringer" => ("Glory to the master!", "荣耀归于主人！"),
        "Patchwerk" => ("Patchwerk want to play!", "帕奇维克要玩！"),
        "Sapphiron" => (
            "Sapphiron rises from the frozen lair, its wings filling the hall with frost!",
            "萨菲隆从冰窟腾空而起，双翼将寒霜洒满大厅！",
        ),
        "Kel'Thuzad" => (
            "Your petty magics are no challenge to the might of the Scourge!",
            "你们那点可笑的法术在天灾军团的伟力面前不堪一击！",
        ),
        // Hidden Lair: Onyxia's Lair
        "Onyxia" => (
            "How fortuitous. Usually, I must leave my lair in order to feed.",
            "真是凑巧。平时我还得离开巢穴才能觅食呢。",
        ),
        _ => return None,
    };
    Some(lang.text(en, zh))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn translations_cover_all_gameplay_keys() {
        for def in data::ABILITIES {
            assert_ne!(ability(def.key), "未知法术", "{}", def.key);
        }
        for p in data::PASSIVES {
            assert_ne!(passive(p.key), "未知强化");
        }
        for class in data::CLASSES {
            let m = super::super::mobility::for_class(class.id).unwrap();
            assert_ne!(mobility(m.name).0, "位移技能");
        }
        for (i, m) in data::MAPS.iter().enumerate() {
            assert_ne!(Locale::Zh.map(m), "未知区域");
            assert_ne!(Locale::Zh.zone(m), "未知区域");
            assert_ne!(Locale::Zh.victory(m), "战斗胜利！");
            for b in &data::roster(i).bosses {
                assert_ne!(boss(b.name), "领主", "{}", b.name);
            }
        }
        for z in &super::super::gear::loot_table::ZONES {
            for (en, _) in z.bosses {
                assert!(boss_yell(en, Locale::En).is_some(), "missing en yell: {en}");
                assert!(boss_yell(en, Locale::Zh).is_some(), "missing zh yell: {en}");
            }
        }
        assert!(boss_yell("Onyxia", Locale::En).is_some());
        assert!(boss_yell("Onyxia", Locale::Zh).is_some());
    }

    #[test]
    fn no_usable_chinese_face_falls_back_to_english_even_for_a_saved_zh_locale() {
        let mut locale = Locale::Zh;
        let fonts = HudFont::resolve(default(), None, &mut locale);
        assert!(!fonts.has_zh);
        assert_eq!(locale, Locale::En);
        assert_eq!(fonts.get(Locale::Zh), fonts.get(Locale::En));
        locale.toggle(&fonts);
        assert_eq!(locale, Locale::En);
    }

    #[test]
    fn invalid_fonts_are_rejected() {
        assert!(parse_font(b"ttcf".to_vec()).is_none());
        assert!(parse_font(vec![1, 2]).is_none());
    }

    #[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
    #[test]
    fn user_fonts_precede_system_fonts() {
        let paths = candidates(Some("override.ttf".into()), Some("Data".into()));
        assert_eq!(paths[0], std::path::Path::new("override.ttf"));
        for (i, name) in ["FZLBJW.TTF", "FZXHLJW.TTF", "ARKai_T.ttf"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(paths[i + 1], std::path::Path::new("Data/Fonts").join(name));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn check_local_ui_glyphs_when_installed() {
        let Some(font) = cjk_font() else { return };
        let face = ttf_parser::Face::parse(&font.data, 0).unwrap();
        for source in [
            include_str!("i18n.rs"),
            include_str!("hud.rs"),
            include_str!("cards.rs"),
            include_str!("menu.rs"),
        ] {
            for c in source
                .chars()
                .filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c))
            {
                assert!(face.glyph_index(c).is_some(), "missing {c}");
            }
        }
    }
}
