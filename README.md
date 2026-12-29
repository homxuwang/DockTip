# DockTip 🐱

一只附着在系统任务栏 / Dock 顶边散步、打盹、玩耍的轻量级原生桌面宠物。

猫咪的 2.5D 骨骼与 SDF 着色器形象参考自 [brocketdesign/cat-cursor](https://github.com/brocketdesign/cat-cursor)，第一版交互与产品形态参考自 [DockCat](https://ooowisely.github.io/dockcat-web/)。

## 第一版（v0.1）核心功能

- **任务栏精准贴合**：自动检测 Windows 任务栏顶边位置与高分屏 DPI 缩放（PerMonitorV2），支持自动隐藏任务栏回退；全屏游戏/应用时自动礼貌隐藏。
- **100% 透明区域鼠标穿透**：基于 Win32 `UpdateLayeredWindow` 逐像素 Alpha 命中测试——透明背景完全穿透不遮挡工作，直接点击猫咪本体可互动。
- **自主日常行为状态机**：
  - 🐾 **任务栏巡逻散步**：沿任务栏顶边悠闲踱步、自然转向。
  - 💤 **坐下与蜷缩睡觉**：原地坐下、团成猫条打盹、闭眼缓慢呼吸并飘出 `Zzz`（打盹时自动降帧，几乎零 CPU 占用）。
  - 🎾 **原地逗猫玩耍**：支持 4 种玩具动画（毛线球、发条老鼠、逗猫羽毛、小鱼干玩偶）。
  - 🧶 **抛毛线球追逐**：右键菜单可抛出一颗在任务栏上弹跳滚动的毛线球，猫咪会飞奔过去挥爪拍打。
  - 💛 **点击抚摸互动**：左键轻点唤醒熟睡的猫咪（伸懒腰），或触发呼噜飘爱心 / 喵叫气泡；鼠标靠近时猫咪会微微转头注视。
- **6 种内置猫咪毛色**：大橘（Marmalade）、小黑（Midnight）、奶牛猫（Tuxedo）、三花（Calico）、暹罗（Siamese）、银虎斑（Smoke），系统托盘图标随毛色同步变化。
- **低 CPU 帧缓存**：内置内存 LRU + RLE 磁盘帧缓存（`%LOCALAPPDATA%\DockTip\frame-cache-v1`）与零拷贝紧致 Alpha 裁剪，大幅降低 D3D11 与 DWM 占用；支持全屏隐藏时自动释放显存与内存。
- **离线猫咪音效**：纯 Rust 实时合成柔和喵叫、呼噜与拍爪 WAV 音效，通过 WinMM 异步播放，托盘菜单一键静音。
- **开机自启与配置记忆**：支持写入 `HKCU\...\Run` 开机自启，自动记忆毛色、体型、音效与帧缓存开关。
- **零外部依赖原生架构**：
  - **Windows（主力实现）**：纯 **Rust + Direct3D 11 (`cat.hlsl`)**，零第三方 crate，编译为单个轻量 `.exe`，支持硬件加速与 WARP 软件回退。
  - **macOS（预留结构）**：原生 **Swift** 目录结构（`macos/`），包含 Dock 栏检测、同步的状态机与毛色配置、悬浮窗及 Universal 打包脚本。

## 项目结构

```text
DockTip/
├── windows/                 # Windows 原生 Rust + Direct3D 11 实现
│   ├── Cargo.toml           # 零外部依赖
│   ├── cat.hlsl             # 实时 2.5D SDF 胶囊体猫咪着色器
│   ├── src/
│   │   ├── maths.rs         # 向量与数学工具
│   │   ├── style.rs         # 6 种内置猫咪毛色
│   │   ├── pose.rs          # 弹簧阻尼姿态动画器
│   │   ├── rig.rs           # 3D 骨骼投影到 2D 胶囊图元
│   │   ├── toys.rs          # 4 种玩具轨迹与猫咪玩耍姿态
│   │   ├── effects.rs       # 纯 Rust 抗锯齿特效（Zzz / 爱心 / 气泡 / 玩具 / 毛线球）
│   │   ├── taskbar.rs       # 任务栏位置与 DPI 检测
│   │   ├── pet_brain.rs     # 自主桌宠 AI 状态机与弹跳毛线球物理
│   │   ├── win32.rs         # Win32 / GDI32 / Shell32 / DWM 原始 FFI
│   │   ├── renderer.rs      # Direct3D 11 GPU 渲染器（支持 WARP 回退）
│   │   ├── overlay.rs       # 透明置顶悬浮窗与主循环
│   │   ├── tray.rs          # 系统托盘图标与右键菜单
│   │   └── main.rs          # 单实例入口与 --logictest
│   └── tests/pet_tests.rs   # 核心动画、骨骼、任务栏与状态机集成测试
├── macos/                   # macOS 原生 Swift 脚手架（对齐 Windows 架构）
│   ├── Sources/
│   │   ├── DockDetector.swift
│   │   ├── Style.swift
│   │   ├── PetBrain.swift
│   │   ├── Overlay.swift
│   │   └── main.swift
│   └── build.sh
└── .github/workflows/       # Windows / macOS 自动编译与测试 CI
```

## 构建与运行

### Windows（Rust）

需要安装 [Rust 工具链](https://rustup.rs/)（Windows MSVC 或 GNU 均可，无需其他任何依赖）：

```powershell
cd windows
cargo test
cargo build --release
.\target\release\docktip.exe
```

启动后猫咪会直接出现在任务栏顶边：
- **左键点击猫咪**：抚摸呼噜 / 喵叫 / 唤醒伸懒腰
- **右键点击猫咪或右下角托盘图标**：切换状态（巡逻 / 睡觉 / 玩玩具 / 抛毛线球）、切换毛色、调整体型、退出

### macOS（Swift 脚手架）

```zsh
cd macos
chmod +x build.sh
./build.sh
open build/DockTip.app
```

## 致谢

- 猫咪 3D 胶囊骨骼、弹簧姿态系统与 SDF 着色器设计参考自 [brocketdesign/cat-cursor](https://github.com/brocketdesign/cat-cursor)
- 任务栏 / Dock 桌宠交互理念参考自 [DockCat](https://ooowisely.github.io/dockcat-web/)
