<img width="1920" height="1080" alt="brag" src="https://github.com/user-attachments/assets/fa574bb6-7bd4-4e78-8b72-14c58e3c716e" />

<div align="center">

# Anjing Azeroth Roguelike

**基于 Rust + [Bevy](https://bevy.org) 与 WoW 1.12.1 原生客户端引擎打造的深度艾泽拉斯 3D 肉鸽（Roguelike）迭代版**

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue.svg)](LICENSE-MIT)

</div>

> **致谢与声明**：本项目基于开源项目 [OutThisLife/azeroth-survivors-re](https://github.com/OutThisLife/azeroth-survivors-re) 二次开发，玩法灵感源自 **Aethus** 创作的免费粉丝游戏 *Azeroth Survivors*（[wow.aethus.pl](https://wow.aethus.pl/)），底层运行于 `benilla` / `wenilla` 开源 WoW 1.12.1 引擎之上。
> **本仓库不包含任何暴雪（Blizzard）版权美术、模型、音频、地图或 MPQ 文件**，所有原版游戏资源均在本地运行时由用户自行提供（`wow-data/Data/` 已严格 `.gitignore`）。

---

## 项目定位：为什么要做这个迭代版？

本作使用本机的 WoW 1.12.1 客户端数据，在 Metal / WebGPU 上渲染角色、地形和法术。玩家可用 9 个职业挑战 13 个区域，在局内搭配法术和遗物，局外解锁共享天赋点、套装、外观和伙伴。

下表列出当前可玩的模块和后续方向。

| 迭代模块 | 核心目标 | 当前状态 |
| :--- | :--- | :--- |
| **1. Boss 击杀正反馈** | 击杀立即升 1 级，保留经验掉落。靠近金色标记的宝箱回血并额外三选一 | 已接入独立装备掉落和本局遗物 |
| **2. 中英文双语切换** | 选人、战斗、选卡、宝箱与结算支持简体中文和 English，默认中文 | 已实现，选人和暂停时可切换 |
| **账号与玩家模型（T0）** | 账号共用进度、九职业独立档案、五项外观、十个外观槽和每局加成接口 | 已接入玩家模型、装备与存档 |
| **军械库大厅与选项（T1）** | 三栏选人、起名与捏脸、七分类设置、存档交换、实时和结算伤害统计 | 大厅和角色页已接入，支持扩展页签 |
| **职业天赋树（T2）** | 9 职业 27 系、432 个天赋节点、81 个实战里程碑 | 已接入，账号共享 51 点上限，每职业三套方案 |
| **职业套装与图鉴（T3）** | 9 职业各 7 阶 × 10 部位，2 / 4 / 6 件效果、独立幻化与 141 件遗物 | 已接入收藏、掉落表、图鉴与跨局 PRD |
| **区域战役与无尽（T4）** | 13 区、65 场首领战、英雄 I–V、超速模式、传送门远征和无尽层数 | 已接入选区、难度、首领技能和通关结算 |
| **成就与奖励（T4）** | 14 项成就、9 项账号特权、2 只拾取伙伴、6 件独立外观 | 已接入军械库、选牌和存档 |
| **第三人称视角（T4）** | 左键环视、右键转向、双键奔跑、平滑缩放和地形抬升 | 已接入跟随、自由和垂直俯视三种模式 |
| **双技能超武** | 两项技能合成终极形态 | 后续方向，待核验可用的原版特效 |

### 开发约定（只维护本 README，不新增多余文档）
1. **零暴雪素材入库**：`wow-data/`、`*.MPQ`、`*.app/` 绝不提交 Git；代码只引用 1.12.1 资产 ID。
2. **先核验 1.12.1 素材再设计**：所有新技能、超武、宝箱、传送门与套装外观必须确认在本地 1.12.1（build 5875）MPQ/DBC 中真实存在。
3. **代码尽量收口在 `survivors/`**：新增玩法模块优先放在 `crates/benilla-app/src/survivors/`，减少侵入底层引擎；不新建额外过程文档，进度直接更新本 `README.md`。
4. 提交前执行 `cargo check -p warcraft-survivors`、`WOW_DATA="$PWD/wow-data/Data" cargo test --release -p benilla-app --lib survivors::`、`make macos-app` 和 `git status --short`。检查变更文件中没有 MPQ、客户端数据、应用包或额外文档。

---

## 画面预览

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/menu.jpg" alt="早期版本的角色与区域选择界面"></td>
    <td width="50%"><img src="docs/screenshots/combat.jpg" alt="艾尔文森林3D实战画面"></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/level-up.jpg" alt="品质分级三选一技能卡"></td>
    <td><img src="docs/screenshots/results.jpg" alt="战斗结算画面"></td>
  </tr>
</table>

---

## 快速开始（macOS 原生推荐 & 浏览器版）

### 前置依赖
- [Rust](https://rustup.rs/)（项目通过 `rust-toolchain.toml` 自动锁定 `1.98.1`）
- 用户自行提供的 WoW 1.12.1 (build 5875) 客户端 `Data/*.MPQ`。使用下列 Make 目标前，先将本地数据放在 Git 已忽略的 `wow-data/Data/`，确认包含 `terrain.MPQ` 和 `patch.MPQ`。从命令行运行时也可用 `WOW_DATA` 指向自己的 `Data` 目录。
- `make`、`curl`、`unzip`（macOS / Linux 自带；Windows 需使用 Git Bash）

### 方式一：macOS 原生 Metal 3D 客户端（最流畅，推荐）

```bash
git clone https://github.com/anjing-le/anjing-azeroth-roguelike.git
cd anjing-azeroth-roguelike

# 在仓库根目录检查本地数据，再构建双击启动的应用包
test -f wow-data/Data/terrain.MPQ && test -f wow-data/Data/patch.MPQ && \
  WOW_DATA_DIR="$PWD/wow-data" make macos-app && \
  open "Azeroth Survivors.app"
```

或者直接命令行编译并运行：

```bash
make native
# 或指向本机已有的 1.12.1 Data 目录
WOW_DATA=/path/to/WoW/Data cargo run --release -p warcraft-survivors
```

### 方式二：本地浏览器 WASM 版

```bash
make build     # 检查本地素材、安装 wasm 工具链并编译 web/dist/
make start     # 启动本地服务 → 浏览器打开 http://127.0.0.1:8090/
```

---

## 操作说明

**军械库大厅**。左侧选职业，悬停法术图标看效果。中间可起名、随机取名和拖动旋转角色。点击「军械库」或「角色」选择种族、性别和五项外观，灰色种族与当前职业不兼容。每个职业单独保存名字和外观。名字最多 12 个字符，按 Enter 确认、Esc 取消。种族特长是经典设定介绍。右栏可翻页选区域、查看首领时间轴。左下角查看难度、机制和奖励倍率。第一次从艾尔文森林的普通难度出发，未开放的区域会标明锁定状态。

**天赋**。从大厅打开「天赋」，左键加点，右键退点。每系按 0、5、10、15、20、25、30 点逐行解锁，连线表示前置天赋。每系投入 10、20、30 点自动激活对应里程碑，投入最多的专精还会提升本系技能的抽取权重。每个职业有三套方案，重置免费。所有职业都能独立使用完整的账号点数。

天赋布局、等级和图标来自本地 1.12.1 客户端，数值和战斗机制按本作设计。每 100 天赋经验换 1 点，最多 51 点。每局前 50 次击杀各得 4 经验，第 10 次击杀另得 200，每位首领加 30（最多五位），通关再得 50。普通难度下，一局 40 次击杀加 1 位首领可得 390 经验，完整通关最多得 600，约 2–3 局达到 10 点、5–8 局达到 30 点。

**收藏与幻化**。选中单件后，「穿」决定属性和套装效果，「观」固定外观。再次点击可卸下或解除幻化。试衣间支持拖动旋转，整套操作只改已收集的部位。默认拥有十件新手装备。其后依次是地下城、T1、T2、军衔、T0.5 和 T3，军衔外观随阵营变化。套装采用本地 `ItemDisplayInfo` 的职业系列外观，披风、武器及原套缺少的部位按本作十槽规则搭配。数值、套装效果与掉落归属由本作定义。

**首领掉落表**。六档基础长期掉率依次为 60%、50%、40%、30%、25%、20%。每个职业、区域、首领和部位独立计数。连续未掉落 `m` 次后，下一箱概率为 `min(1, C × (m + 1))`。根据目标长期掉率反算 C，例如 20% 时约为 0.055704。掉落后重置，失败次数随账号保存。重复装备折成金币。通灵学院的每位首领同时独立判定两个 T0.5 部位。

**遗物图鉴**。102 条职业专属传说项链各对应一个技能，另外有 9 枚戒指、14 件饰品和 16 条通用项链。领主宝箱优先强化已学技能，并额外给予通用遗物。精英有机会掉落大型紫色光球，靠近拾取。发现记录全账号永久共享，属性和技能变化只在本局生效。战斗时悬停技能可查看对应项链效果。

### 区域、难度和远征

**战役顺序**。艾尔文森林 → 暮色森林 → 战歌峡谷 → 安戈洛环形山 → 阿拉希盆地 → 菲拉斯 → 古拉巴什竞技场 → 血色修道院 → 奥特兰克山谷 → 黑石山 → 通灵学院 → 安其拉之门 → 纳克萨玛斯。副本主题使用对应的室外战场，例如通灵学院在凯尔达隆，纳克萨玛斯在东瘟疫之地。首领使用本地生物模型，战斗编组与技能由本作定义。客户端 DBC 缺少完整的服务端 NPC 对照表，部分人形首领使用同种族及相符装束的模型。

**10 分钟战斗**。在 1:30、3:30、5:30、7:30 迎战前四位首领，10:00 关底首领登场。击杀首领、打开关底宝箱并处理完选牌才会通关。每区有独立昼夜光照，常规活怪目标从 36 增到 240，每 0.08 秒最多补 8 只。连续击杀会攒满左下角的屠戮槽，额外引来精英小队。局内前 25 级沿用快速升级节奏，之后随怪群密度和单只经验提高，逐步拉开选牌间隔。首领必升一级，账号天赋经验单独计算。顶部首领血条显示狂暴状态和技能倒计时，冲锋需要横向躲开，火雨和暗影裂隙需要离开地面预警范围。

| 难度 | 敌人生命 / 伤害 | 印记 | 套装掉率及天赋经验 | 首领和词缀 |
| --- | --- | --- | --- | --- |
| 普通 | ×1 / ×1 | ×1 | ×1 | 一项招牌技能 |
| 英雄 I、II | ×1.79 / ×1.65、×1.97 / ×1.76 | ×1.25、×1.50 | ×1.3、×1.4 | 第二项技能、半血狂暴 |
| 英雄 III、IV | ×2.18 / ×1.89、×2.44 / ×2.02 | ×1.80、×2.15 | ×1.5、×1.6 | 新增激励，敌人阵亡时强化附近同伴。首领技能冷却缩短 25%，范围扩大 |
| 英雄 V | ×2.72 / ×2.16 | ×2.50 | ×1.7 | 追加易爆球、多段技能和精英护卫。易爆球需在 5 秒内击破 |

每次通关解锁下一区域和本区的下一档英雄难度。进度全账号共享。通关纳克萨玛斯英雄 V 后解锁超速模式，使用英雄 V 的强度和 1.5 倍战斗速度。

- **胜利撤离**。结算本局并保留已获得的账号奖励。
- **继续无尽**。原地保留构筑，每消灭一轮首领或存活 90 秒升一层，额外奖励金币、印记和天赋经验。每层生命 ×1.35、伤害加 22%、移速加 4%（最多加 60%）。第 1 层单首领和激励，第 3 层双首领和易爆，第 5 层精英潮、提前至 70% 生命狂暴、技能加速。无尽中按 Esc 可随时携带全部已得收益撤离，账号记录历史最高层。
- **远征**。还有下一区域时可开启传送门，走进去或点击前往。保留等级、法术、被动和本局遗物，回满生命，重新开始该区计时。下一区域尚未解锁所选难度时，传送门会标明普通难度。

**成就与奖励**。每项成就首次达成自动发放 10 成就点、45 金币和 3 印记。金币可购买选牌和拾取特权。开局手牌让首次升级四选一，三思可重抽，放逐从本局卡池移除单张卡，跳过换 20 金币。次数每局补满。锐眼每级增加 2 个百分点的装备目标掉率，最多 5 级。购买的外观和伙伴可跨职业使用。

**伙伴**。初次获得机械松鼠，用印记领养蓝龙宝宝后可同时出战。两只伙伴追逐拾取范围外的经验球和金币。长绳、快爪、寻金者和光球牧者分别扩大搜寻距离、加快移动、增加每堆金币和扩大吸球半径。伙伴不会代开宝箱。

### 设置与存档

**选项与统计**。在大厅或暂停菜单打开「选项」，可调整控制、界面、战斗、图像、声音、按键和存档。开启「保留升级」后，按闪烁角标上的按键集中选卡，默认是 L。宝箱仍可独立领取。「点击开启附近宝箱」需要先走近，再点宝箱标记。右侧伤害面板按技能列出有效伤害、每秒伤害、暴击次数和占比，暂停与选卡时间不计入 DPS。关闭「伤害统计置顶」仍可在结算时查看。

**存档与选项**。首次启动会从旧版 `survivors-pick.txt` 迁移选人记录。账号保存在 `benilla-config/survivors-save.json`，选项在 `survivors-settings.json`。账号变更后保留最近五个不同版本，`survivors-save.backup-1.json` 是上一版。若主存档损坏，启动时优先读取最新可用备份。原始损坏内容会保留在 `survivors-save.damaged.json`。备份与配置都保存在本地。

「存档」页的导出和导入共用配置目录中的 `survivors-export.json`。导入前将要读取的账号 JSON 放到该位置。恢复备份或导入会替换当前账号，在暂停中确认载入还会结束当前对局。语言和客户端选项单独保存。

**语言与字体**。选人或暂停时切换语言，选择会写入 `benilla-config/survivors-locale.txt`。英文沿用客户端字体。中文优先读取 `WOW_CJK_FONT` 指向的单面中文 TTF，再探测系统字体，找不到可用字体时会记录警告并使用英文。浏览器可在启动前将自己的 TTF 字节作为 `Uint8Array` 放在 `window.WOW_CJK_FONT`。

**领主宝箱**。击杀 Boss 时的升级与经验升级分别计数，全部选完再发宝箱奖励。宝箱不会被磁铁吸走，离开小地图范围后金色菱形会停在边缘。默认走到 2.2 码内开启，恢复最大生命的 50%。奖励包括技能或被动连升两级（不超过上限）、新职业技能与本局赐福。领主赐福提高 10% 伤害和 15% 最大生命并回满血。满级时用偏伤害或偏生命的赐福补足三个不同选项。

### 默认快捷键

- **WASD** 或方向键移动，**Space** 跳跃，**F** 使用职业位移技（5 级解锁）
- **1 / 2 / 3** 选择奖励，首次四选一时也可按 **4**。**R** 在有重抽次数时重抽，**L** 使用保留的升级
- 通关后按 **1** 胜利撤离、**2** 原地进入无尽，或在还有下一区域时按 **3** 开启远征传送门
- **Esc** 在普通战斗中暂停或继续，在大厅打开选项或返回上一级，在传送门前返回通关选择，在无尽中立即撤离
- 默认第三人称视距 18 码、俯角 30°。**左键拖动**环视，跟随模式下移动时平滑回正。**右键拖动**同步调整镜头和人物朝向，**左右键同时按住**向前跑
- **C** 切换垂直俯视和上一种第三人称视角。**滚轮**平滑缩放，最近约 3 码，默认最远 50 码。**G** 切换画面锐化滤镜

---

## 核心代码目录速览（面向开发者与 AI Agent）

整个肉鸽玩法主要集中在 `crates/benilla-app/src/survivors/`，底层引擎已提供完备的 WoW 1.12.1 资源读取与渲染支持：

| 路径 | 职责说明 |
| :--- | :--- |
| `crates/benilla-app/src/survivors/data.rs` | 9 大职业、102 项技能、10 种被动、战场坐标与普通怪物编组 |
| `crates/benilla-app/src/survivors/enemies.rs` | 刷怪循环、Boss 刷新、怪物 AI、受击与战利品掉落（Boss 宝箱改造主入口） |
| `crates/benilla-app/src/survivors/chest.rs` | 领主宝箱、拾取与奖励池，开箱事件供装备系统订阅 |
| `crates/benilla-app/src/survivors/i18n.rs` | 语言持久化、中文字体探测、双语名称与 HUD 刷新 |
| `crates/benilla-app/src/survivors/abilities.rs` | 16 种技能释放形态、弹道/范围/DoT/图腾结算与 1.12.1 特效触发 |
| `crates/benilla-app/src/survivors/cards.rs` | 升级三选一卡牌生成、品质色判定、翻转动画与选中结算 |
| `crates/benilla-app/src/survivors/hud.rs` | 战斗 HUD、血条/经验条、技能栏与结算界面 |
| `crates/benilla-app/src/survivors/menu.rs` | 三栏大厅、`ArmoryTabBody` 页签容器、`LobbyCatalog` 区域与难度入口 |
| `crates/benilla-app/src/survivors/armory_ui.rs` | 3D 角色旋转、九个装备槽、姓名、种族与五项外观 |
| `crates/benilla-app/src/survivors/options_ui.rs` | 大厅和暂停共用的选项、改键、存档管理和保留升级角标 |
| `crates/benilla-app/src/survivors/dps.rs` | 战斗和结算共用的伤害统计 |
| `crates/benilla-app/src/survivors/gear/` | 套装、幻化、首领掉落表、PRD、遗物图鉴与战斗效果 |
| `crates/benilla-app/src/survivors/talents/` | 天赋分配、三系界面、节点加成、里程碑与战斗召唤物 |
| `crates/benilla-app/src/survivors/zones.rs`、`zones/` | 战役顺序、首领编组、昼夜、技能预警、血条与词缀 |
| `crates/benilla-app/src/survivors/difficulty.rs`、`endgame.rs` | 难度解锁、通关结算、远征传送门和无尽层数 |
| `crates/benilla-app/src/survivors/perks.rs`、`companion.rs` | 账号成就、特权、奖励外观和自动拾取伙伴 |
| `crates/benilla-app/src/survivors/panel.rs` | 军械库各扩展页共用的布局和控件 |
| `crates/benilla-app/src/survivors/profile.rs`、`settings.rs` | 账号档案、五份轮转备份、选项和按键 |
| `crates/benilla-app/src/survivors/units.rs`、`hero.rs` | 玩家外观、装备显示、英雄移动与相机 |
| `crates/benilla-app/src/survivors/mod.rs` | 每局资源、`RunSetup` 初始加成与按技能统计的有效伤害 |
| `crates/benilla-app/src/survivors/mobility.rs` | F 键各职业专属位移技能 |
| `crates/benilla-formats/src/talents.rs` | 底层现成的 WoW `Talent.dbc` 天赋树解析模块 |
| `crates/benilla-app/src/ui_talent.rs` | 底层现成的天赋面板 UI 底座 |
| `crates/warcraft-survivors/src/main.rs` | 原生桌面客户端启动入口 |

---

## 协议与法律声明

- 本仓库中的引擎与玩法代码延续上游采用 **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)** 双开源协议；`third_party/` 下各子模块保留各自原开源协议。
- 本项目与暴雪娱乐（Blizzard Entertainment）无任何隶属或赞助关系，**仓库内不托管、不分发行任何暴雪版权数据文件**。*World of Warcraft* 为 Blizzard Entertainment, Inc. 注册商标。
