<p align="center">
  <a href="https://raw.githubusercontent.com/anjing-le/anjing-azeroth-roguelike/main/assets/readme/gameplay-guide.webp" title="点击放大查看实机长图"><img src="assets/readme/gameplay-guide.webp" width="100%" alt="艾泽拉斯幸存者 · 十分钟，五场首领战。实机画面展示冰法战斗、升级三选一、开箱选首饰、三系天赋、套装混搭和蓝龙首领战。" /></a>
</p>

<details>
<summary>实机截图与安装</summary>

[战斗](docs/screenshots/combat.jpg) · [选人](docs/screenshots/menu.jpg) · [升级](docs/screenshots/level-up.jpg) · [宝箱](docs/screenshots/chest.jpg) · [首领](docs/screenshots/boss.jpg) · [天赋](docs/screenshots/talents.jpg) · [装备](docs/screenshots/collection.jpg) · [触控演示](docs/screenshots/touch.jpg)

自备 **WoW 1.12.1（5875）** 的 `Data/` 文件夹。仓库不含客户端数据。

电脑装好 [Rust](https://rustup.rs/) 后，在仓库根目录运行以下命令，首次启动时选择 `Data/`。

```sh
cargo run --locked --release -p warcraft-survivors
```

[安装与操作详解](https://github.com/anjing-le/anjing-azeroth-roguelike/blob/badc4e246bb4a622ff0d216497f98686e11692e0/README.md#开始游戏) · [iOS 构建](scripts/build-ios.sh) · [Android 构建](scripts/build-android.sh) · [WebGPU](web/README.md)

基于 [azeroth-survivors-re](https://github.com/OutThisLife/azeroth-survivors-re) 开发，灵感来自 [Aethus](https://wow.aethus.pl/)。与暴雪娱乐无隶属关系。代码许可为 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)。

</details>
