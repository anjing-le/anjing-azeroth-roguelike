# Anjing Azeroth Roguelike — 深度玩法迭代蓝图与协作指南

> 本文档是本项目的**单一事实来源（Single Source of Truth）**，用于指导本仓库的所有迭代开发，方便多人或多个 AI Agent 在不同终端/会话下保持架构一致、不偏离设计原则。

---

## 0. 核心铁律（所有协作者与 Agent 必读）

1. **零暴雪素材入库红线**：`wow-data/`、`WoW/`、`*.MPQ`、`*.app/` 绝不可提交到 Git 仓库。代码里只引用 ID（`SpellId`、`CreatureDisplayInfo`、`ItemDisplayInfo`、`MapId` 等），所有资产均在运行时从本地 1.12.1 客户端 `Data/` 加载。
2. **素材先行核验原则（先查 DBC/MPQ，再定方案）**：设计任何新技能、双技能合成超武、宝箱模型、传送门特效或套装外观前，**必须先在本地 WoW 1.12.1 (build 5875) 的 `Spell.dbc` / `SpellVisual.dbc` / `GameObjectDisplayInfo.dbc` / `ItemDisplayInfo.dbc` 中核验真实存在的 ID 与可视效果**，严禁假设 60 级之后版本（TBC/WLK/正式服）才出现的模型或法术特效。
3. **小步快跑 + 原生实测**：每个子功能独立提交，改动后必须通过 `cargo check -p warcraft-survivors` 与本地 macOS 原生客户端实测手感。
4. **保持上游同步能力**：`upstream` 指向 `https://github.com/OutThisLife/azeroth-survivors-re.git`，尽量将新增逻辑封装在 `crates/benilla-app/src/survivors/` 的新子模块中，减少对底层 `benilla-*` 引擎的无谓侵入。

---

## 1. 当前基线盘点（继承自 `OutThisLife/azeroth-survivors-re @ 72048f4`）

### 已有资产与引擎能力（已在本地验证可用）
- **9 大经典职业**（`data.rs`）：
  - `Warrior`（起始：Cleave）· `Paladin`（Hammer of Wrath）· `Hunter`（Arcane Shot）
  - `Rogue`（Sinister Strike）· `Priest`（Smite）· `Shaman`（Lightning Bolt）
  - `Mage`（Frostbolt）· `Warlock`（Shadow Bolt）· `Druid`（Wrath）
- **16 张真实 3D 区域**（`data.rs` L1409–L1955）：
  - 新手/野外：`Elwynn Forest`, `Durotar`, `Teldrassil`, `Dun Morogh`, `Mulgore`, `Tirisfal Glades`, `The Barrens`, `Westfall`, `Duskwood`, `Redridge Mountains`, `Fire Plume Ridge`, `Gurubashi Arena`
  - 高级/经典地标与团本：`The Dark Portal`, `Gates of Ahn'Qiraj`, `Mount Hyjal`, `Naxxramas`
- **已加载的本地 1.12.1 数据库规模**：
  - `10,534` 生物显示外观 / `6,939` 人形 NPC 外观
  - `29,604` 装备与武器外观 / `1,459` 附魔（其中 `102` 种带发光特效）
  - `1,622` 场景物件（含宝箱、传送门、神龛等 `GameObjectDisplayInfo`）
  - `1,081` 区域表 / `8,401` 小地图瓦片 / 完整 `Spell.dbc` 与 `Talent.dbc` 解析器

### 原版主要短板（本次迭代重点解决）
1. `enemies.rs:424`：击杀 Boss 只掉一颗 `GemKind::Heal(1000.0)` 回血球，缺乏战利品正反馈。
2. 零局外成长与零职业天赋树（`menu.rs` 仅持久化上次选择的职业与地图）。
3. 升级三选一缺少刷新（Reroll）/ 禁用（Banish）与技能联动/超武合成。
4. 16 张地图彼此割裂，仅原地计时生存（`BOSS_EVERY_SECS = 135.0`），缺少跨图远征与高难度无尽挑战。
5. 纯英文界面，中文玩家辨识技能与卡牌成本高。

---

## 2. 五大核心迭代模块规划

### 模块一：Boss 击杀必升级 + 掉落魔兽宝箱（Phase 1 · 优先落地）
- **核心需求**：
  - 击杀任意 Boss 后，**100% 触发一次即时升级**（或发放一次免费秘籍三选一）；
  - 同时在 Boss 倒地位置生成 **1 个可拾取的 3D 魔兽宝箱**（从 1.12.1 `GameObjectDisplayInfo` 核验真实宝箱模型 + 金光/特效标记 + 小地图图标提示）。
- **宝箱开启奖励池（分阶段丰富）**：
  - v1：必出高品质强化（如：史诗/传说级技能升阶、稀有被动、全属性小幅永久提升、局外荣誉/金币奖励）；
  - v2（联动模块三）：掉落经典魔兽装备/套装部件与传奇武器（如风剑、灰烬使者、祈福等），拾取后实时替换主角手持武器/外观与附魔光效。
- **涉及源码**：
  - `crates/benilla-app/src/survivors/enemies.rs`（`drop_loot`、Boss 死亡事件）
  - `crates/benilla-app/src/survivors/mod.rs`（`Run` 状态记录待开启宝箱/队列升级）
  - `crates/benilla-app/src/survivors/cards.rs` & `hud.rs`（宝箱开箱展示弹窗与连续升级队列处理）

---

### 模块二：中英文双语切换（i18n）（Phase 1 · 优先落地）
- **核心需求**：
  - 支持在主界面与暂停菜单一键切换 **简体中文 / English**，偏好持久化到本地配置。
- **关键技术约束与解法**：
  - WoW 1.12.1 英文客户端 `fonts.MPQ` 默认英文字体不含 CJK 字形。
  - 解法：引入开源中文字体（或加载 macOS 系统字体 / 轻量开源 CJK `.ttf` 如思源黑体/霞鹜文楷，注意协议合规）作为中文模式 `HudFont`；新建 `crates/benilla-app/src/survivors/i18n.rs`，集中管理 UI 文案、9 大职业、16 张地图、技能名、被动名、稀有度与 Boss 名的双语映射表。
- **涉及源码**：
  - 新增 `crates/benilla-app/src/survivors/i18n.rs`
  - `menu.rs`、`hud.rs`、`cards.rs`、`data.rs`

---

### 模块三：职业天赋树 & 经典套装效果（长期匠心打磨 · 逐职业共创）
- **协作与设计方式（非常重要）**：
  - **不搞流水线套模板！** 我们将结合**实际进游戏试玩手感 + 借鉴历代《魔兽世界》（60 级 / TBC / WLK / 军团再临等经典设计）+ 主理人原创想法**，**一次专注打磨 1 个职业**，把三系专精的机制差异真正做出来。
  - **逐职业迭代顺序建议**（可随时调整）：
    1. `[ ]` **Mage（法师）**：冰 / 火 / 奥三系（如：碎冰暴击、点燃传染、奥术充能）
    2. `[ ]` **Warrior（战士）**：武器 / 狂暴 / 防护（如：致死横扫、激怒攻速、盾反反伤）
    3. `[ ]` **Rogue（潜行者）**：刺杀 / 战斗 / 敏锐（如：毒药叠层、剑刃乱舞、暗影步）
    4. `[ ]` **Paladin（圣骑士）**：神圣 / 防护 / 惩戒（如：奉献圣光、清算反击、命令圣印）
    5. `[ ]` **Hunter（猎人）**：野兽控制 / 射击 / 生存
    6. `[ ]` **Warlock（术士）**：痛苦 / 恶魔学识 / 毁灭
    7. `[ ]` **Shaman（萨满祭司）**：元素 / 增强 / 恢复
    8. `[ ]` **Priest（牧师）**：戒律 / 神圣 / 暗影
    9. `[ ]` **Druid（德鲁伊）**：平衡 / 野性战斗 / 恢复
- **套装效果设计（2 件套 / 4 件套 / 6 件套）**：
  - 结合魔兽经典 T1 / T2 / T3 套装思路，为每个职业设计改变技能机制的套装特效（而非单纯加百分比），并支持通过引擎已有的 `ItemDisplayInfo` / 附魔光效在角色模型上实时呈现。
- **底座复用**：
  - 参考并复用 `crates/benilla-formats/src/talents.rs`（`Talent.dbc` 图标与结构）与 `crates/benilla-app/src/ui_talent.rs`。
  - 局外持久化文件统一存放在 `benilla-config/`（已 git-ignored）。

---

### 模块四：抽卡优化 & 双技能合成「终极超武」（严格素材核验前置）
- **抽卡体验优化**：
  - 升级三选一面板新增 **刷新（Reroll）**、**禁用（Banish）** 与 **跳过回血/换金币**，减少脸黑卡手。
- **双技能合成「终极超武」—— 素材可行性核验清单（必做前置！）**：
  - ⚠️ **重要约束**：60 级 1.12.1 客户端里**没有**后期资料片才加入的法术模型（例如《大地的裂变》之后的「寒冰宝珠 Frozen Orb」）。
  - 因此，每设计一条双技能合成公式，**必须先写查询脚本或跑 `benilla-extract` 核实 1.12.1 `Spell.dbc` 中真实存在的法术 ID、视觉 Kit 与音效**，例如优先从以下 1.12.1 原生顶级特效中取材：
    - 法师：`Blizzard`（暴风雪）、`Flamestrike`（烈焰风暴）、`Arcane Explosion`（魔爆术）、`Pyroblast`（炎爆术）、`Frost Nova`（冰霜新星连环）
    - 战士：`Whirlwind`（旋风斩强化）、`Thunder Clap`（雷霆一击震荡）、`Challenging Shout` / 剑刃风暴式高速旋风
    - 萨满：`Chain Lightning`（多段强化闪电链）、`Fire Nova Totem`（火焰新星图腾连爆）、`Lightning Shield`（高压雷电护盾）
    - 术士：`Hellfire`（地狱烈焰）、`Rain of Fire`（火焰之雨）、`Death Coil`（死亡缠绕）
    - 圣骑士：`Consecration`（大范围神圣奉献）、`Holy Wrath`（神圣愤怒）
    - 德鲁伊：`Hurricane`（飓风）、`Starfire`（星火天降）、`Tranquility`（宁静光环）
  - 最终合成公式以「**1.12.1 真实特效炫酷 + 战斗手感和定位互补**」为验收标准。

---

### 模块五：远征连战 & 高难度无尽模式（Endgame 核心）
- **玩法结构**：
  1. **经典单图模式**（保留原版快速开局体验，支持任意挑选 16 张地图）。
  2. **远征连战模式（Expedition Campaign）**：
     - 规划经典艾泽拉斯推进路线，例如：
       - **联盟远征线**：`Elwynn Forest` → `Westfall` → `Duskwood` → `Redridge Mountains` → `Gurubashi Arena` → `Fire Plume Ridge` → `Gates of Ahn'Qiraj` → `Naxxramas`
       - **部落远征线**：`Durotar` → `The Barrens` → `Mulgore` → `Tirisfal Glades` → `Gurubashi Arena` → `The Dark Portal` → `Mount Hyjal` → `Naxxramas`
     - 击败当前区域最终 Boss 后开启**发光传送门**，保留当前等级、技能、天赋与套装进度，无缝切入下一张真实 3D 地图（怪物强度与掉落品质阶梯上升）。
  3. **高难度无尽模式（Endless / Heroic+）**：
     - 打穿远征终章（或直接选择无尽入口）后开启；
     - 引入**无尽波次缩放曲线**（每分钟递进血量/移速/刷怪密度）、**精英与 Boss 词缀**（如：狂暴、急速、护盾、反伤、双 Boss 同场）以及**无尽排行榜/最高层数本地记录**，专门用来检验满编职业天赋树 + 套装效果 + 超武构筑的极限强度！

---

## 3. 推荐实施阶段（Roadmap）

- **Milestone 1（v0.3 · 基础体验质变）**
  - [ ] 模块一：Boss 击杀必升级 + 3D 宝箱掉落与开启奖励
  - [ ] 模块二：中英文双语切换（含 CJK 字体加载）
  - [ ] 抽卡增加刷新（Reroll）基础功能
- **Milestone 2（v0.4 · 1.12.1 素材核验 & 首个职业深度重做）**
  - [ ] 导出/核验 1.12.1 可用顶级法术特效、宝箱/传送门 `GameObject`、经典武器/套装 `ItemDisplayInfo` 清单（归档至 `docs/assets_1121_catalog.md`）
  - [ ] 选定第 1 个标杆职业（与主理人一起进游戏体验并定稿），完整实现「三系天赋树 + 经典套装效果 + 双技能超武」闭环
- **Milestone 3（v0.5 · 远征连战 & 高难度无尽）**
  - [ ] 跨图传送门与连战状态保留
  - [ ] 高难度无尽模式（词缀、缩放曲线、局外最高记录）
- **Milestone 4（v0.6+ · 全 9 职业持续精雕）**
  - [ ] 逐个职业耐心补全三系天赋树、专属套装与终极超武

---

## 4. 多 Agent 协作约定

1. **接手前必读**：先读 `README.md`、`docs/ITERATION_PLAN.md` 以及 `crates/benilla-app/src/survivors/mod.rs`，不要重复造轮子。
2. **分支与提交规范**：建议每个子特性使用独立分支（如 `feat/boss-chest`、`feat/i18n-zh`、`feat/talent-mage`），提交信息清晰写明改动模块与验证结果。
3. **验证门槛**：每次提交前确保执行：
   ```bash
   cargo check -p warcraft-survivors
   git status --short   # 确认无 wow-data / *.MPQ / *.app 被跟踪
   ```
4. **文档同步**：每完成一个里程碑或核验出一批可用的 1.12.1 素材 ID，及时更新本文档的勾选状态或补充到 `docs/assets_1121_catalog.md`。
