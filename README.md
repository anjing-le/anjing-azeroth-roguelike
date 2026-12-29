<p align="center">
  <a href="#开始游戏"><img src="assets/readme/01-cover.webp" alt="艾泽拉斯幸存者 · Azeroth Survivors，点击查看安装方法" width="100%" /></a>
</p>

<p align="center">
  <strong>十分钟，五场首领战</strong><br />
  你来走位、选技能，英雄自动施法。
</p>

<p align="center">
  <a href="docs/screenshots/combat.jpg"><img src="docs/screenshots/combat.jpg" alt="阿拉希盆地实机画面，冰霜法师和水元素抵挡兽群，右下角是各技能的伤害统计" width="100%" /></a><br />
  <sub>阿拉希盆地 · 冰霜法师 · 距第一位首领还有 12 秒</sub>
</p>

<p align="center">
  <a href="#电脑端"><img src="assets/readme/desktop.webp" width="49%" alt="电脑端安装指南 · macOS 和 Windows" /></a>
  <a href="#手机端"><img src="assets/readme/mobile.webp" width="49%" alt="手机端安装指南 · iOS 和 Android" /></a>
</p>

<p align="center">
  自备 WoW 1.12.1（5875）<code>Data</code> 目录<br />
  <a href="#常用操作">常用操作</a> · <a href="#存档与续玩">存档</a> · <a href="#玩法速查">玩法速查</a> · <a href="#开发与构建">构建</a>
</p>

## 从艾尔文森林出发

<p align="center">
  <a href="assets/readme/02-adventure.webp"><img src="assets/readme/02-adventure.webp" alt="选择职业、升级选技、开箱寻宝、挑战首领" width="100%" /></a>
</p>

《艾泽拉斯幸存者》是一款单人 3D Roguelike。进入森林 90 秒后，霍格就会找上门。撑到第 10 分钟，迎战艾德温·范克里夫。

**升级选技能，开箱挑首饰**。图里的火法在第 3 秒就能强化炎爆术，第 33 秒又开出了专属项链「落日」。戴上它，炎爆术对半血以下的敌人伤害翻倍，还能斩杀生命值不超过 40% 的小怪。

<table>
  <tr>
    <td width="50%" align="center">
      <a href="docs/screenshots/menu.jpg"><img src="docs/screenshots/menu.jpg" alt="大厅内选择人类法师，右侧显示艾尔文森林的五位首领与登场时间" width="100%" /></a><br />
      <b>选好职业和战场</b>
    </td>
    <td width="50%" align="center">
      <a href="docs/screenshots/level-up.jpg"><img src="docs/screenshots/level-up.jpg" alt="火法升级，在强化炎爆术、学习火焰冲击和冰霜新星之间选择" width="100%" /></a><br />
      <b>三选一学技能</b>
    </td>
  </tr>
  <tr>
    <td align="center">
      <a href="docs/screenshots/chest.jpg"><img src="docs/screenshots/chest.jpg" alt="战场装备箱里开出了炎爆术的传说项链「落日」、法术能量之戒与特效灵魂石" width="100%" /></a><br />
      <b>开箱挑一件首饰</b>
    </td>
    <td align="center">
      <a href="docs/screenshots/boss.jpg"><img src="docs/screenshots/boss.jpg" alt="奥特兰克山谷首领战演示，艾索雷苟斯正在施法，地面红圈提示攻击范围" width="100%" /></a><br />
      <b>躲开蓝龙的法术</b>
    </td>
  </tr>
</table>

<p align="center"><sub>点图放大 · 升级与开箱来自同一局 · 蓝龙战为实机演示</sub></p>

<details>
<summary><b>回到大厅，怎么配天赋和装备？</b></summary>

9 个职业、27 系天赋，共 355 个节点。账号共享最多 51 点，每个职业能保存 3 套方案，随时免费重置。想先试伤害，可以去木桩训练场，临时换技能、品质和首饰，不影响正式对局。

<table>
  <tr>
    <td width="50%" align="center">
      <a href="docs/screenshots/talents.jpg"><img src="docs/screenshots/talents.jpg" alt="法师三系天赋，奥术 20 点、火焰 0 点、冰霜 31 点" width="100%" /></a><br />
      <b>三系自由配点</b>
    </td>
    <td width="50%" align="center">
      <a href="docs/screenshots/collection.jpg"><img src="docs/screenshots/collection.jpg" alt="装备收藏页，按部位展示七套防具，下方可保存和载入配装" width="100%" /></a><br />
      <b>换装与幻化</b>
    </td>
  </tr>
</table>

7 套防具可以混搭。想打群怪，可以凑 4 件熔火和 4 件黑翼，扩大法术范围、叠加易伤，再靠暴击收尾。也可以点「推荐配装」预览组合，确认后再穿上。幻化只改外观。

</details>

## 开始游戏

电脑和手机共用同一份 **WoW 1.12.1（build 5875）客户端数据**。请保留完整的 `Data/` 目录和其中的 MPQ 文件，无需解包。仓库和构建脚本都不提供这些文件。

### 电脑端

先装好 [Git](https://git-scm.com/) 和 [Rust](https://rustup.rs/)。macOS 还需要 Xcode 命令行工具，Windows 需要 MSVC 的 C++ 生成工具和 Windows SDK。然后在终端运行以下命令。

```sh
git clone https://github.com/anjing-le/anjing-azeroth-roguelike.git
cd anjing-azeroth-roguelike
cargo run --locked --release -p warcraft-survivors
```

首次启动时，按提示选择客户端根目录或 `Data/`。校验通过后游戏会记住路径。也可以把数据放到项目下的 `wow-data/Data/`，或将 `WOW_DATA` 指向已有的 `Data/` 目录。

<details>
<summary>已有 macOS 或 Windows 安装包</summary>

解压后打开 `Azeroth Survivors.app` 或 `Azeroth-Survivors.exe`。如果 `Data/` 和程序放在同一目录，启动时就会自动识别。其他位置的文件可以通过首次启动引导选择。

在 [GitHub Releases](https://github.com/anjing-le/anjing-azeroth-roguelike/releases) 查看发布记录。Apple 芯片选 `macOS-arm64`，Intel Mac 选 `macOS-x86_64`，Windows 选 `Windows-x86_64`。若暂无对应安装包，请使用上面的源码启动方式。

</details>

### 手机端

准备 iOS 15 及以上设备，或支持 arm64 的 Android 8.0 及以上设备。先按[移动端打包说明](#开发与构建)构建并安装应用，再导入数据。

- **iPhone / iPad**　把整个 `Data` 文件夹放入「文件 → 我的 iPhone / iPad → Azeroth Survivors」。确认文件已下载到本机，再从应用切换器关闭并重开游戏。
- **Android**　点「选择并导入 Data 文件夹」。游戏会复制一份数据到本机，请预留空间，导入时保持应用打开。

如果中文显示成方块，把支持简体中文的静态字体命名为 `cjk.ttf`，放入 `Data/` 后重新导入。

<details>
<summary>查看横屏触控界面与手势</summary>

<p align="center">
  <a href="docs/screenshots/touch.jpg"><img src="docs/screenshots/touch.jpg" alt="桌面端开启横屏触控布局，右侧是升级和菜单按钮，底部是技能栏" width="100%" /></a><br />
  <sub>阿拉希盆地 · 桌面端触控模式演示</sub>
</p>

左手按住并拖动摇杆移动，右手滑动转视角。松开摇杆后双指捏合可缩放，双击回正镜头。

</details>

### 常用操作

| 操作 | 默认按键 |
| --- | --- |
| 移动、跳跃 | `WASD` 或方向键移动，按住鼠标双键向前跑，`空格` 跳跃 |
| 调整视角 | 左键拖动环视，右键拖动转身，滚轮缩放 |
| 选牌、重抽 | 按卡面数字 `1` 至 `4` 选牌，`R` 重抽，`L` 展开保留的升级 |
| 查看战况 | `M` 大地图，`C` 人物，`P` 法术书，`N` 天赋 |
| 防御技 | `F` 查看说明。5 级习得后，遇险时自动触发 |
| 暂停 | `Esc` 打开暂停菜单。老板键 `F9` 黑屏、静音并暂停，再按一次恢复 |

### 存档与续玩

**在本机接着打**　暂停后选「保存进度并暂离」，下次在大厅点「继续上次冒险」。

**换设备继续养角色**　在「选项 → 存档」点「复制存档码」，到另一台设备选「粘贴存档码导入」。存档码只带走账号进度。**确认导入会覆盖目标设备的账号并清除该设备的暂离进度**，有未结算的对局请先打完。

<details>
<summary>本机存档路径与备份</summary>

- 从源码启动或直接运行仓库根目录下的应用时，使用项目中的 `benilla-config/`。
- macOS 独立应用默认使用 `~/Library/Application Support/Azeroth Survivors/benilla-config/`。
- Windows 独立程序默认使用 `%APPDATA%\Azeroth Survivors\benilla-config`。

独立程序旁已有 `benilla-config` 时优先使用它，也可设置 `BENILLA_HOME` 指定目录。账号保存在 `survivors-save.json`，另有 5 份轮转备份。暂离进度单独保存在 `survivors-resume.json`。

</details>

## 玩法速查

<details>
<summary><b>什么时候打首领？通关后还能接着玩吗？</b></summary>

战役的五位首领分别在 `1:30`、`3:30`、`5:30`、`7:30`、`10:00` 登场。击杀首领立即升一级。走近关底宝箱，等 2 秒读条结束后逐件拾取战利品。

游戏为 66 位首领准备了中英文开场喊话，其中 17 位可播放本地客户端语音。缺少对应音频时仍会显示文字。

- **胜利撤离**　结算本局，带着远征币回大厅。
- **无尽模式**　保留本局技能和首饰，原地继续。第 3 层起同时迎战两名首领，可从暂停菜单撤离结算。
- **远征传送门**　还有下一区域可去时，穿过传送门继续这趟冒险。

</details>

<details>
<summary><b>13 个战役区域与 3 张隐藏地图</b></summary>

| 战役 | 行进路线 |
| --- | --- |
| 01–04 | 艾尔文森林 → 暮色森林 → 战歌峡谷 → 安戈洛环形山 |
| 05–08 | 阿拉希盆地 → 菲拉斯 → 古拉巴什竞技场 → 血色修道院 |
| 09–13 | 奥特兰克山谷 → 黑石山 → 通灵学院 → 安其拉之门 → 纳克萨玛斯 |

打通黑石山，解锁**奥妮克希亚的巢穴**。打通纳克萨玛斯，解锁**黑暗之门**和**海加尔山**。这三张图都能直接进入无尽模式。

普通之上有英雄 I 至 V。任一区域通过英雄难度，其他已解锁区域就能直接挑战同阶。还可以试试每天更换词缀的每日挑战。

</details>

<details>
<summary><b>技能、首饰和装备，哪些能带到下一局？</b></summary>

**本局技能**　9 个职业共有 104 个技能。主专精决定起手技能和 8 个候选技能，每局最多携带 6 个。升级通常三选一，解锁特权后首次可四选一。强化可增加伤害、急速、暴击、范围或目标数。

- 卡牌从普通到传说分五档。时间、难度、无尽层数和装备天赋会影响幸运值。连续 5 张新卡都低于精良，下一张至少是史诗。
- 免费重抽用完后，前两次付费重抽分别花 100、200 金币，从第三次起每次 400。开启战场宝箱也花金币，首箱 30，此后每箱贵 25。
- 冷却时间为 `max(0.2 秒, 基础冷却 ÷ (1 + 急速))`。超过上限的急速转为伤害，超过 100% 的暴击率转为暴击伤害，固定减伤超过 80% 的部分转为反伤。

**本局首饰**　戒指和饰品各戴 2 件，项链只戴 1 条。戒指和饰品满槽后只会强化已有的，换项链会移除旧效果。图鉴保留发现记录，共 9 枚戒指、14 件饰品、16 条通用项链和 104 条职业传说项链。职业项链只匹配已学技能。

**长期收藏**　7 套防具、27 把神兵和 8 只坐骑可以跨局使用。提高装备产地的通关难度能为装备升品，英雄 V 可升至传说。远征币可在军需官处补齐缺件。选好坐骑后，脱战赶路会自动上马，移速提高 45%。

</details>

## 开发与构建

<details>
<summary>从源码构建 macOS、Windows、iOS、Android 和 WebGPU 版本</summary>

在仓库根目录执行对应命令。桌面发布包输出到 `target/releases/`，移动端安装包输出到 `target/mobile/`。

- [macOS](scripts/build-macos-app.sh)　`make macos-app` 在根目录生成 `Azeroth Survivors.app`。`make macos-release` 生成 ZIP 与 SHA-256 校验文件。
- [Windows x64](scripts/build-windows.ps1)　在 PowerShell 中运行 `powershell -NoProfile -File .\scripts\build-windows.ps1`，使用 `x86_64-pc-windows-msvc` 工具链。
- [iOS](scripts/build-ios.sh)　准备好 Xcode 和 XcodeGen，运行 `rustup target add aarch64-apple-ios` 和 `scripts/build-ios.sh`。默认 IPA 需要重新签名。有本机签名配置时，可以设置 `IOS_TEAM_ID` 后构建。
- [Android arm64](scripts/build-android.sh)　需要 JDK 17、Gradle 8.11.1 以上的 8.x 版本、SDK 35、NDK r28 和 cargo-ndk 4。运行 `rustup target add aarch64-linux-android` 和 `scripts/build-android.sh`。
- [WebGPU](web/README.md)　准备好本地数据后，运行 `make build && make start`，在支持 WebGPU 的浏览器打开 [本地页面](http://127.0.0.1:8090/)。

</details>

<details>
<summary>检查代码、运行本地数据测试与查找源码</summary>

```sh
cargo check -p warcraft-survivors
WOW_DATA="$PWD/wow-data/Data" BENILLA_REQUIRE_DATA=1 cargo test -p benilla-app --lib survivors
```

第二条命令需要本地客户端数据，覆盖地图地形、模型、技能与首饰图标、首领语音等检查。

玩法代码集中在 [`crates/benilla-app/src/survivors/`](crates/benilla-app/src/survivors/)。

- [战斗循环](crates/benilla-app/src/survivors/mod.rs) · [伤害公式](crates/benilla-app/src/survivors/math.rs) · [卡池与幸运](crates/benilla-app/src/survivors/draft.rs) · [技能](crates/benilla-app/src/survivors/abilities.rs) · [天赋](crates/benilla-app/src/survivors/talents/)
- [装备与推荐配装](crates/benilla-app/src/survivors/gear/) · [宝箱](crates/benilla-app/src/survivors/chest.rs) · [首领掉落表](crates/benilla-app/src/survivors/gear/loot_table.rs) · [地图](crates/benilla-app/src/survivors/zones.rs) · [无尽与远征](crates/benilla-app/src/survivors/endgame.rs)
- [战斗界面](crates/benilla-app/src/survivors/hud.rs) · [触控](crates/benilla-app/src/survivors/touch.rs) · [续玩](crates/benilla-app/src/survivors/resume.rs) · [存档码](crates/benilla-app/src/survivors/save_code.rs) · [首次启动](crates/benilla-app/src/survivors/install.rs)

</details>

## 版权与致谢

Anjing Azeroth Roguelike 基于 [OutThisLife/azeroth-survivors-re](https://github.com/OutThisLife/azeroth-survivors-re) 二次开发，玩法灵感来自 Aethus 的粉丝作品 [Azeroth Survivors](https://wow.aethus.pl/)。项目使用 Rust、Bevy 和 `benilla` / `wenilla`，代码采用 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 许可。

本项目与暴雪娱乐无隶属关系，不分发魔兽世界客户端数据。页面插画由 ImageGen 生成，实机截图来自本地运行的游戏。
