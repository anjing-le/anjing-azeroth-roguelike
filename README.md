<div align="center">

# ⚔️ Anjing Azeroth Roguelike

**基于 Rust + Bevy 与魔兽世界 1.12.1 原版引擎打造的 3D 艾泽拉斯暗黑肉鸽**

*10 分钟一局 · 纯自动爽刷 · 双树天赋 · 4+4 套装与 27 把经典神兵 · 魔兽自由视角 · 摸鱼老板键*

[![Rust](https://img.shields.io/badge/Rust-Bevy%200.18-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/macOS-Apple%20Silicon%20%2F%20Intel-black?logo=apple)](https://github.com/anjing-le/anjing-azeroth-roguelike/releases)
[![WebGPU](https://img.shields.io/badge/Web-WebGPU-blueviolet)](web/README.md)
[![License](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-blue)](LICENSE-MIT)
[![Assets](https://img.shields.io/badge/Blizzard%20Assets-0%25%20Included-brightgreen)](#版权与致谢)

<br/>

<img src="docs/screenshots/combat.jpg" alt="艾泽拉斯 3D 实机激战 — 法术轰炸、银龙稀有精英、学派伤害统计与小地图雷达" width="100%" />

</div>

---

## ✨ 核心亮点

- **9 大职业 × 28 套流派**　102 个技能全部自动施放，使用本地 1.12.1 素材。可体验暗牧双跳与幻灵爆炸、火法点燃扩散、痛苦术腐蚀之种连爆等。
- **🌳 现代双树天赋 + 反肝继承**：左侧四大纯被动二选一 + 右侧三系 51 点混点，全账号共享天赋点，3 套方案自由切换。
- **4+4 双套装与 27 把毕业神兵**　启程、荒野、熔火 T1、黑翼 T2、督军 PvP、幽暗 T0.5、纳克 T3 共 7 套防具可自由混搭。风剑、炎魔锤、鸡腿杖等神兵可在原产地升至传说品质。「推荐配装」会根据已收藏装备的实际品质求解，缺件可查首领掉落表，也可在「收藏 → 军需官」用全账号共享的远征币为当前职业补齐。
- **🗺️ 13 大经典战场 + 无尽殿堂 + 主城木桩**：1:1 复刻原版艾泽拉斯幸存者 13 区推进链（含安戈洛环形山、菲拉斯、通灵学院、黑石山、纳克萨玛斯及隐藏黑暗之门/海加尔山无尽殿堂）；支持 **魔兽原生左右键第三人称视角** 与 **主城木桩训练场**。
- **☕ 为上班摸鱼深度打磨**：暂停 **断点暂离续玩**、`F9` **一键老板键**（瞬停 + 静音 + 黑屏）、16 条关底 Boss 原版语音、8 只 60 级传奇坐骑脱战自动骑乘、银龙稀有精英、每日词缀挑战与战绩海报 PNG 导出。

---

## 🖼️ 实机画面

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/menu.jpg" alt="黑金三栏军械库大厅" /><br/>
      <sub><b>黑金军械库大厅</b> · 9 职业捏脸换装 · 13 区域时间轴 · 推荐配装</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/talents.jpg" alt="现代魔兽双树天赋" /><br/>
      <sub><b>现代双树天赋</b> · 左树二选一 · 右树 51 点三系混点与路线指引</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/collection.jpg" alt="4+4 双套装与 27 把神兵" /><br/>
      <sub><b>4+4 双套装与 27 神兵</b> · 右键秒穿 · 独立幻化 · 绿灰套装面板</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/level-up.jpg" alt="品质暴击三选一与金币重抽" /><br/>
      <sub><b>极简 8 选 6 凑 Build</b> · 白至橙品质暴击 · PRD 保底 · 金币重抽</sub>
    </td>
  </tr>
</table>

---

## 🚀 30 秒开玩

> **准备 `Data` 数据目录**<br/>
> 请自备 WoW 1.12.1（build 5875）的完整 `Data/` 文件夹，内含 14 个 `.MPQ`。macOS、Windows、iOS 和安卓共用同一份数据。**发布包不含游戏素材**。

### 方式一：下载独立应用（推荐，无需安装 Rust）
1. 从 [Releases](https://github.com/anjing-le/anjing-azeroth-roguelike/releases) 下载适合自己电脑的安装包并解压。
2. 把 `Data/` 或 `wow-data/Data/` 放在 macOS 的 `Azeroth Survivors.app` 或 Windows 的 `.exe` 旁边，再启动游戏。校验通过后直接进入，数据放在别处时可在引导页选择或拖入目录。

### 方式二：源码编译运行
```bash
git clone https://github.com/anjing-le/anjing-azeroth-roguelike.git
cd anjing-azeroth-roguelike

# 直接启动（未找到可用数据时弹出引导页）
WOW_DATA="/path/to/WoW/Data" cargo run --release -p warcraft-survivors

# 打包独立无素材 macOS .app（含本机签名）
make macos-app && open "Azeroth Survivors.app"
```

**手机中文字体**　把支持简体中文的静态字体 `cjk.ttf` 放入 `Data/`（iPhone 在「文件 → 我的 iPhone → Azeroth Survivors → Data」，安卓随目录一起导入）。未提供可用字体时，游戏会尝试系统字体，仍不可用就显示英文。

**跨平台存档码同步**<br/>
在「选项 → 存档」点「复制存档码」，将完整存档码发到另一台设备，复制后在同一页点「粘贴存档码导入」，核对账号再确认覆盖。

---

## ⌨️ 常用操作

**0.6.0 暴雪原味 UI 与经典六区 HUD**　全站弹窗、按钮与页签回归 1.12.1 原生石雕金边、暗红浮雕按钮与立体投影字体。底部居中动作条紧贴紫色经验条（宽屏带双狮鹫端饰），右侧衔接原生 MicroMenu（`C` 实时人物面板 / `P` 构筑 / `N` 天赋 / `M` 地图 / `Esc` 菜单与一键静音）。左上角展示原生玩家头像框（可点开人物面板，选项可隐藏脚底血条），右下角 Details! 伤害统计支持边框 `▾`/`▴` 一键向下折叠（手机默认收起）。浮动伤害按本局实时均伤动态分 4 档并支持 0.35 秒合并限流；首领登场/狂暴/银龙/终箱触发橙金团队警报与原生 `RaidWarning` 音效，首领顶部附带原版金色施法读条，血量低于 30% 亮暗红脉冲警示；手机切后台自动暂停，桌面支持失焦自动暂停开关。

**0.5.0 战斗与选牌**　击杀经验直接入条。小怪按时间、等级和近 20 秒击杀速度成长。五位首领都会预警和狂暴。常规持续伤害在目标死亡后传给 7.5 码内最近的存活敌人，同法术最多叠到单次强度的 8 倍。暗牧的痛满级附带吸血鬼之触，二者暴击都会召唤爆炸范围 4.5 码的幻灵。技能卡每张带 1～3 条强化，幸运同时影响品质、词条数量和值。

**金币与远征币**　局内金币用于追加重抽，依次消耗 100、200、400 金币，此后每次 400。结算按击杀首领、区域通关、实际难度和无尽击破层数发远征币，剩余金币递减折算，上限 120。零进度无收益，超时进层不计击破。旧账号和 AZS1 的余额原数保留。大厅「奖励」和「军需官」均可买全职业共享的属性秘典，每种按 5,000 × 下一等级的三次方定价，从下一局生效。

**技能与装备彻底分离 + 金币开地上宝箱**　局内升级只出本职业技能与词条强化；地上刷新的世界宝箱与首领宝箱/银龙精英只出局内装备（戒指、饰品、职业项链），绝不混池。开启地上世界宝箱需消耗局内金币（30 起步，每开 1 个递增 25 金，顶部金币条实时显示下个宝箱所需费用）。首领前四个宝箱靠近即开；账号还没发现过职业传说项链时，首个首领宝箱必出一条对应本职业已学技能的项链。关底或无尽层的大箱需读条 2 秒，掀盖后逐行点取「首领战利品」。中途可暂停并保存暂离，续玩时只显示尚未领取的奖励。

**横屏触控**　左手按摇杆时右手只转镜头，松开摇杆后两指都在保护区外才能捏合缩放（4～55 码）。双击空地回正。「选项 → 控制 → 智能视角」在手机上默认开启，拖动时让出镜头，松开后随移动平滑跟转。点「视角」依次切换近景（11 码）、标准（18 码）、远景（30 码）和垂直俯视。暂停后进入「选项」，在「触控」调默认视距和灵敏度，在「触控布局」实时预览摇杆，在「图像」切换省电、均衡（手机默认）和高画质。

| 按键 | 功能 |
| :--- | :--- |
| **WASD / 鼠标双键** | 移动；**左键拖动**环视，**右键拖动**转向，**滚轮**缩放视距，**`V`** 切换俯视/第三人称 |
| **`1` `2` `3` / `R` / `L`** | 选牌 / 重抽（免费次数用尽后花局内金币追加） / 展开保留的升级 |
| **`M`** | 开关半透明战术大地图（红金骷髅标 Boss、银星标稀有、金标引宝箱奇遇） |
| **`C` / `P` / `N`** | 实时人物面板（也可点头像） / 法术书与构筑 / 本局天赋与里程碑 |
| **`F`** | 查看位移技说明，5 级解锁后遇险自动施放。手机可点右下角技能图标查看 |
| **`Esc`** | 暂停菜单，支持保存暂离、设置、切换语言。无尽模式在菜单内选择「撤离并结算」 |
| **`F9`** | **一键老板键**（瞬间暂停、静音并黑屏，再按还原；支持在选项改键） |

---

<details>
<summary><b>📖 展开查看：完整 13 区域战役、英雄 I–V 难度、坐骑与机制速查</b></summary>

- **13 区域推进链**：艾尔文森林 → 暮色森林 → 战歌峡谷 → 安戈洛环形山 → 阿拉希盆地 → 菲拉斯 → 古拉巴什竞技场 → 血色修道院 → 奥特兰克山谷 → 黑石山 → 通灵学院 → 安其拉之门 → 纳克萨玛斯（通关解锁 **黑暗之门** 与 **海加尔山** 终局无尽殿堂）。
- **10 分钟节奏与无尽**　前四位首领在 1:30、3:30、5:30 和 7:30 出现，各有指定的防具掉落部位。10:00 关底首领的掉落池包含本区压轴大件、对应的毕业神兵和符合条件的坐骑。领取完毕后可胜利撤离、原地无尽或经传送门远征下一区域。无尽从第 3 层起有双首领，击败两位后开一个大箱。
- **账号共享挑战进度**　任一区域打通英雄 N，所有已解锁区域都能直接挑战英雄 N。跳级通关会补齐当地低阶记录，并提升该区域已收藏装备的品质。过程首领在 35% 血量狂暴，关底首领在普通、英雄和无尽分别为 40%、50% 和 70%。英雄难度还会逐步加入激励与易爆。打通纳克萨玛斯英雄 V 可解锁超速模式。
- **装备原地升品**　按本次掉落或通关难度升品。普通白、英雄 I 绿、英雄 II 蓝，7 套防具从英雄 III 起封顶史诗紫。27 把毕业神兵在英雄 III 和 IV 都是紫色，英雄 V 升至传说橙并获得附魔流光。每件装备只占一个收藏位，重复掉落若不能升品就折算为局内金币。
- **军需官直买**　可购买当前职业尚未收藏的防具（60～500 远征币）与毕业神兵（1800 远征币）。确认后以白色入库，即使原产地已通关英雄 V 也要重新挑战才能升品。坐骑（1200 远征币）和外观（180～600 远征币）单独分组。
- **底层永不溢出公式**：魔兽正统急速 `CD = max(0.2, 基础 ÷ (1 + 急速))`（低于 0.2s 溢出转增伤）、暴击 >100% 转暴伤、固定减伤封顶 80% 溢出转反伤；掉装与品质暴击均采用跨局 **PRD 伪随机保底**。
- **8 只传奇坐骑**：瑞文戴尔死亡战马、迅捷祖利安猛虎、黑色其拉作战坦克、冬泉霜刃豹、迅捷白马、迅捷棕狼及圣骑/术士职业马，脱战移动自动骑乘提速 45%。
- **存档与数据路径**：独立 `.app` 默认存档位于 `~/Library/Application Support/Azeroth Survivors/benilla-config/`（源码模式用项目下 `benilla-config/`，支持 JSON 导入导出与 5 份轮转防损坏备份；设 `BENILLA_HOME` 可自定义）。

</details>

<details>
<summary><b>🛠️ 展开查看：开发者构建、浏览器版与核心源码目录</b></summary>

- **本机浏览器版（WebGPU）**：`make build && make start`（访问 `http://127.0.0.1:8090/`）。
- **维护者打发布包**：`make macos-release` 在 `target/releases/` 生成纯净无素材 ZIP 及 `.sha256`（仅含可执行文件、`Info.plist` 与本机签名）。
- **本地数据单测**　`WOW_DATA="$PWD/wow-data/Data" BENILLA_REQUIRE_DATA=1 cargo test -p benilla-app --lib survivors` 会同时核对图标、模型与音效。
- **核心模块收口在 `crates/benilla-app/src/survivors/`**：
  - `mod.rs` / `math.rs` / `draft.rs` / `cards.rs` — 局内循环、属性公式、8 选 6 品质卡池
  - `talents/`（`mod.rs`, `forks.rs`, `effects.rs`, `ui.rs`） — 27 系天赋、双树二选一与推荐路线
  - `styles.rs` / `apparitions.rs` / `abilities.rs` — 28 套流派、暗牧双跳与幻灵爆炸
  - `gear/`（`sets.rs`, `weapons.rs`, `solver.rs`, `planner.rs`, `codex.rs`, `quartermaster.rs`） — 套装与神兵、推荐配装、141 件局内遗物与军需官
  - `chest.rs` / `chest/` — 首领开箱、逐格领取与未领战利品记录
  - `zones.rs` / `zones/` / `difficulty.rs` / `endgame.rs` — 13 区域、首领机制、英雄词缀与无尽远征
  - `events.rs` / `dps.rs` / `minimap.rs` / `training.rs` — 局内奇遇、学派 DPS、大小地图与木桩训练场
  - `resume.rs` / `privacy.rs` / `cues.rs` / `mounts.rs` / `rare.rs` / `daily.rs` / `poster.rs` / `install/` — 断点续玩、老板键、原声语音、坐骑、银龙、每日挑战、战绩海报与首次引导

</details>

---

## 版权与致谢

- 基于开源项目 [OutThisLife/azeroth-survivors-re](https://github.com/OutThisLife/azeroth-survivors-re) 二次开发，玩法灵感源自 **Aethus** 的免费粉丝作品 [*Azeroth Survivors*](https://wow.aethus.pl/)，底层运行于开源 WoW 1.12.1 引擎 `benilla` / `wenilla`。
- 引擎与玩法代码采用 **[MIT](LICENSE-MIT) / [Apache-2.0](LICENSE-APACHE)** 双开源协议。本项目与暴雪娱乐（Blizzard Entertainment）无任何隶属关系，**仓库与发布包绝不托管或分发任何暴雪版权数据文件**。
