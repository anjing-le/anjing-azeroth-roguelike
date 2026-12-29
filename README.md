<div align="center">

# ⚔️ Anjing Azeroth Roguelike

**基于 Rust + Bevy 与魔兽世界 1.12.1 原版素材引擎打造的 3D 艾泽拉斯暗黑肉鸽**

*10 分钟一局 · 纯自动爽刷 · 104 技能 × 27 系天赋 · 1:1 复刻原版战场/首饰/词条 · 跨端互通 · 摸鱼老板键*

[![Rust](https://img.shields.io/badge/Rust-Bevy%200.18-orange?logo=rust)](https://www.rust-lang.org/)
[![Desktop](https://img.shields.io/badge/Desktop-macOS%20%7C%20Windows-black?logo=apple)](https://github.com/anjing-le/anjing-azeroth-roguelike/releases)
[![Mobile](https://img.shields.io/badge/Mobile-iOS%20%7C%20Android-1f6feb)](https://github.com/anjing-le/anjing-azeroth-roguelike/releases)
[![WebGPU](https://img.shields.io/badge/Web-WebGPU-blueviolet)](web/README.md)
[![License](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-blue)](LICENSE-MIT)
[![Assets](https://img.shields.io/badge/Blizzard%20Assets-0%25%20Included-brightgreen)](#版权与致谢)

<br/>

<img src="docs/screenshots/combat.jpg" alt="艾泽拉斯 3D 实机激战 — 法术轰炸、银龙稀有精英、学派伤害统计与小地图雷达" width="100%" />

</div>

---

## ✨ 核心亮点

- **⚔️ 9 大职业 × 27 系专精 × 104 个原版技能**：纯自动施放、零操作负担。355 节点 7×3 三系天赋树 + 左侧流派二选一，全账号共享天赋点，支持 3 套预设秒切（暗牧双跳幻灵爆炸、火法点燃扩散、痛苦术腐蚀连爆等 27 套招牌流派）。
- **💍 技能与局内首饰彻底分离（1:1 原版机制）**：升级三选一 **100% 纯技能**，由幸运值与 PRD 保底驱动白→橙品质与单词条成长；地上世界宝箱（阶梯金币开启 `30 → 55 → 80...`）、首领宝箱与银龙 **100% 纯首饰**，收录 **39 件魔兽经典首饰**（9 枚戒指 + 14 件饰品 + 16 条通用项链）与 **104 条橙色职业传说改造项链**，严格遵循 **2 戒 / 2 饰 / 1 唯一替换项链** 槽位规则。
- **🛡️ 4+4 双套装与 27 把毕业神兵**：7 套经典防具自由混搭，风剑、炎魔锤、鸡腿杖等 27 把神兵可在原产地随英雄难度原地升品至橙装流光；内置自动配装求解器与军需官远征币补件。
- **🗺️ 13 大原版战役图 + 3 大隐藏终局殿堂**：1:1 对齐《艾泽拉斯幸存者》全 13 区（含安戈洛环形山、菲拉斯、通灵学院、黑石山、纳克萨玛斯）与 3 大隐藏无尽殿堂——**奥妮克希亚的巢穴**（黑龙公主坐镇，通关黑石山解锁）、**黑暗之门**、**海加尔山**，外加主城木桩训练场。
- **🎨 暴雪原味 UI × 跨端摸鱼神器**：1.12.1 原生石雕金边 UI、经典六区 HUD、Details! 可折叠伤害统计、首领金色施法条与 17 条原声语音 + 66 位首领开战喊话；支持 **macOS / Windows / iOS / Android** 共用一份 `Data/` 与跨端存档码同步、断点暂离续玩及 `F9` **一键老板键**。

---

## 🖼️ 实机画面

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/menu.jpg" alt="黑金三栏军械库大厅" /><br/>
      <sub><b>黑金军械库大厅</b> · 9 职业捏脸换装 · 16 张经典战场 · 推荐配装</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/talents.jpg" alt="27 系 355 节点双树天赋" /><br/>
      <sub><b>27 系双树天赋</b> · 355 节点 7×3 天赋树 · 全账号共享天赋点</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/collection.jpg" alt="4+4 双套装与 27 把神兵" /><br/>
      <sub><b>4+4 双套装与 27 神兵</b> · 右键秒穿 · 独立幻化 · 首领掉落表</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/level-up.jpg" alt="品质暴击三选一与金币重抽" /><br/>
      <sub><b>幸运驱动选牌</b> · 技能/首饰分池 · 白至橙品质暴击 · PRD 保底</sub>
    </td>
  </tr>
</table>

---

## 🚀 30 秒开玩

> **自备 `Data/` 目录（跨端通用）**<br/>
> 请准备 WoW 1.12.1（build 5875）完整 `Data/` 文件夹（14 个 `.MPQ`）。macOS、Windows、iOS、Android 共用同一份数据，**仓库与发布包不含任何游戏素材**。

### 方式一：下载独立应用（推荐）
1. 前往 [Releases](https://github.com/anjing-le/anjing-azeroth-roguelike/releases) 下载对应平台安装包并解压。
2. 将 `Data/`（或 `wow-data/Data/`）放在 `Azeroth Survivors.app` / `.exe` 同级目录，启动后自动校验开玩；若放在其他位置，可在首次引导页直接选择或拖入。

### 方式二：源码编译
```bash
git clone https://github.com/anjing-le/anjing-azeroth-roguelike.git
cd anjing-azeroth-roguelike

# 直接启动（未检测到 Data 时自动弹出引导页）
WOW_DATA="/path/to/WoW/Data" cargo run --release -p warcraft-survivors

# 打包独立无素材 macOS .app（含本机签名）
make macos-app && open "Azeroth Survivors.app"
```

- **移动端中文字体**：将简体中文静态字体 `cjk.ttf` 放入 `Data/`（iPhone 路径：`文件 → 我的 iPhone → Azeroth Survivors → Data`），即可显示完整中文。
- **跨平台存档同步**：在「选项 → 存档」点击「复制存档码」，到另一台设备粘贴导入即可完整迁移进度。

---

## ⌨️ 常用操作

| 按键 / 手势 | 功能 |
| :--- | :--- |
| **WASD / 鼠标双键** | 移动；**左键拖动**环视，**右键拖动**转向，**滚轮**缩放视距，**`V`** 切换俯视/第三人称 |
| **`1` `2` `3` / `R` / `L`** | 选牌 / 重抽（免费次数用尽后花局内金币追加） / 展开保留升级 |
| **`M` / `C` / `P` / `N`** | 战术大地图 / 实时人物面板（也可点头像） / 法术书与构筑 / 天赋与里程碑 |
| **`F` / `Esc` / `F9`** | 位移技（5 级遇险自动放） / 暂停与断点暂离（无尽在此撤离结算） / **一键老板键** |
| **手机横屏触控** | 左手浮动摇杆、右手滑屏转视角、松杆双指捏合缩放（4～55 码）、双击回正、智能视角与切后台自动暂停 |

---

<details>
<summary><b>📖 展开查看：完整 16 张地图推进链、局内首饰与核心机制速查</b></summary>

- **13 区战役 + 3 隐藏终局**：艾尔文森林 → 暮色森林 → 战歌峡谷 → 安戈洛环形山 → 阿拉希盆地 → 菲拉斯 → 古拉巴什竞技场 → 血色修道院 → 奥特兰克山谷 → 黑石山（通关解锁隐藏图 **奥妮克希亚的巢穴**）→ 通灵学院 → 安其拉之门 → 纳克萨玛斯（通关解锁 **黑暗之门** 与 **海加尔山** 无尽殿堂）。
- **技能升级与幸运系统**：击杀经验直接入条；升级只出本职业技能单词条强化（伤害 / 急速 / 暴击 / 范围 / 目标数）。幸运值由**局内时间 + 英雄难度/无尽层数 + 装备/天赋幸运**共同构成，直接提升蓝/紫/橙出率与单卡高档加成，并带 PRD 连续未出保底（最多 5 次必出史诗）。
- **地上宝箱与 2/2/1 首饰槽**：地图周期性刷新地上世界宝箱，需花费局内金币开启（30 起步，每次 +25，顶部 HUD 实时显示下个宝箱费用），三选一均衡出 **戒指（上限 2） / 饰品（上限 2） / 项链（唯一 1 条）**。戒指与饰品满槽后只刷已有件无限强化；选新项链会干净移除旧项链属性/法术改造并替换，职业传说项链固定为橙卡。
- **10 分钟首领战与英雄 I–V**：前四位首领在 `1:30 / 3:30 / 5:30 / 7:30` 登场并各带指定防具掉落；`10:00` 关底首领掉落压轴大件、毕业神兵与坐骑（开终箱读条 2 秒后手动逐格拾取），通关后可选胜利撤离、原地无尽（第 3 层起双首领）或远征下一区。任一区域打通英雄 N 后全已解锁区域共享该难度，支持跳级补齐与装备原地升品（神兵英雄 V 升至传说橙流光）。
- **金币与远征币**：局内金币用于开地上宝箱与追加重抽（100 / 200 / 400）；结算按首领数、通关数、难度与无尽击破层数发放账号共享远征币，可在军需官直买缺件防具、毕业神兵、坐骑、外观及全职业属性秘典。
- **底层无溢出公式与坐骑**：急速 `CD = max(0.2, 基础 ÷ (1 + 急速))`（溢出转增伤）、暴击 >100% 转暴伤、减伤封顶 80% 溢出转反伤；8 只 60 级传奇坐骑脱战自动骑乘提速 45%。
- **存档路径**：独立 `.app` 默认存档位于 `~/Library/Application Support/Azeroth Survivors/benilla-config/`（源码模式用项目下 `benilla-config/`，带 5 份防损坏轮转备份；可设 `BENILLA_HOME` 自定义）。

</details>

<details>
<summary><b>🛠️ 展开查看：多端打包、本地 1.12.1 全量测试与源码导航</b></summary>

- **多端构建脚本**：
  - macOS：`make macos-app` / `make macos-release`
  - Windows：`scripts/build-windows.ps1`
  - iOS：`IOS_TEAM_ID=<TEAM_ID> scripts/build-ios.sh`
  - Android：`scripts/build-android.sh`
  - WebGPU：`make build && make start`（访问 `http://127.0.0.1:8090/`）
- **本地 1.12.1 数据单测**：
  ```bash
  WOW_DATA="$PWD/wow-data/Data" BENILLA_REQUIRE_DATA=1 cargo test -p benilla-app --lib survivors
  ```
  自动校验全部 16 张地图地形可行走性、WMO 避让、怪物/坐骑 M2+BLP 解码、104 技能与 143 首饰图标、17 条语音解码及中文字体字形。
- **核心模块（`crates/benilla-app/src/survivors/`）**：
  - `mod.rs` / `math.rs` / `draft.rs` / `cards.rs` — 局内循环、幸运与 PRD 卡池、公式
  - `talents/` — 9 职业 27 系 355 节点 7×3 天赋树与流派二选一
  - `abilities.rs` / `styles.rs` / `apparitions.rs` — 104 技能、DoT 继承叠加与 27 系招牌机制
  - `gear/` — 7 套防具、27 神兵、39 经典首饰 + 104 职业传说项链、2/2/1 槽位、配装求解与军需官
  - `chest.rs` / `chest/` — 金币世界宝箱、首领 2 秒开箱与逐格拾取
  - `zones.rs` / `zones/` / `difficulty.rs` / `endgame.rs` — 13 战役区 + 3 隐藏终局、66 首领机制与无尽远征
  - `hud.rs` / `action_bar.rs` / `combat_text.rs` / `alerts.rs` / `touch.rs` — 原味 UI、六区 HUD、4 档跳字、警报与横屏触控
  - `resume.rs` / `save_code.rs` / `privacy.rs` / `cues.rs` / `mounts.rs` / `rare.rs` / `daily.rs` / `training.rs` — 断点续玩、存档码、老板键、语音、坐骑、银龙、每日挑战与木桩场

</details>

---

## 版权与致谢

- 基于开源项目 [OutThisLife/azeroth-survivors-re](https://github.com/OutThisLife/azeroth-survivors-re) 二次开发，玩法灵感源自 **Aethus** 的免费粉丝作品 [*Azeroth Survivors*](https://wow.aethus.pl/)，底层运行于开源 WoW 1.12.1 引擎 `benilla` / `wenilla`。
- 引擎与玩法代码采用 **[MIT](LICENSE-MIT) / [Apache-2.0](LICENSE-APACHE)** 双开源协议。本项目与暴雪娱乐（Blizzard Entertainment）无任何隶属关系，**仓库与发布包绝不托管或分发任何暴雪版权数据文件**。
