<p align="center">
  <img src="logo.png" alt="PiLauncher Logo" width="128" />
</p>

<h1 align="center">PiLauncher</h1>

<p align="center">
  基于 Rust、Native Shell (NSH 0.11)、TSX 与 SQLite 构建的跨平台 Minecraft 启动器
</p>

<p align="center">
  <a href="http://pilauncher.com/">官方网站</a> · <a href="https://github.com/MrShellad/pilauncher">GitHub 仓库</a>
</p>

---

## 项目简介

PiLauncher（工作区内部模块前缀 `ore-*`）是一个面向桌面端（Windows / Linux / macOS）、掌机与大屏设备（Steam Deck / 游戏手柄）以及移动端横屏（Android）的跨平台开源 Minecraft 启动器。

本项目基于 **Rust 原生核心 + Native Shell (`longbridge/nsh` 0.11) + TSX 界面层 + [`nsh-oreui`](https://github.com/MrShellad/OreUI-NSH) 组件库** 进行彻底重构，追求原生渲染性能、高度解耦的模块架构以及无鼠标闭环的手柄交互体验。

> 当前 `main` 分支处于 Alpha 重构阶段。旧版本代码已归档至 `legacy/v0.1-main` 分支，两者历史相互独立。

---

## 界面预览

### 首页与 3D 角色预览
![首页与快速启动](readme/001.png)

### 新建实例与加载器选择
![新建实例](readme/002.png)

### 资源下载市场
![资源下载市场](readme/003.png)

---

## 核心特性

- **多模态交互与手柄优先**：内置基于 `gilrs` 的跨平台手柄输入采集、空间焦点管理栈与动态按键提示栏（InputLegend），支持键鼠、手柄与触控无缝切换，针对 `1280x800` Steam Deck 及大屏动态 `ui_scale` 缩放优化。
- **完整的 Java 版实例生命周期**：支持 Vanilla 原版以及 Fabric、Quilt、Forge、NeoForge 加载器的版本解析、安装与启动；支持实例目录隔离、Java 运行时自动探测、基于系统物理内存的动态 JVM 内存建议、文件完整性校验、实时日志查看与导出、截图管理及游玩时长统计。
- **多源资源市场**：内置 Modrinth 与 CurseForge 资源检索、多维筛选、版本依赖解析、本地 Mod 指纹识别、批量更新检查与一键安装（支持 Mod、整合包、资源包、光影包等）。
- **账号与皮肤衣柜**：支持 Microsoft OAuth Device Code 登录（内置纯 Rust 二维码生成与扫码流程）及本地离线账号；支持皮肤与披风切换及原生 GPU 3D 预览。
- **高可靠下载与可观测排错**：具备并发限流、校验重试与主机熔断保护的下载引擎；基于 `tracing` 的结构化日志系统与敏感凭据（Token）强制脱敏机制。
- **可扩展的多版本核心架构**：通过 Trait 抽象与 Workspace Crate 分层隔离业务逻辑与平台适配，并预留基岩版（`ore-edition-bedrock`）扩展接口。

---

## 目录结构

```text
.
├── Cargo.toml                 # Rust Workspace 根配置与统一依赖声明
├── rust-toolchain.toml        # 固定 Rust 工具链版本 (1.97.0)
├── crates/                    # 核心业务与基础设施 Rust Crates
├── platforms/
│   └── desktop-runner/        # Windows 原生 GPU 桌面端宿主 (Win32 + Direct2D + wgpu)
├── ui/                        # NSH TSX 前端界面、多语言文案与静态资源
│   ├── nsh.json               # NSH 应用清单与依赖配置
│   ├── App.tsx                # 应用入口与路由外壳
│   └── src/                   # 页面、组件、焦点系统与状态管理
├── tools/
│   ├── ore-cli/               # 开发者命令行调试与验证工具
│   └── clean-build-cache.ps1  # 本地构建缓存清理脚本
├── run-desktop.bat            # Windows 桌面端一键编译与启动脚本
├── .env.example               # 本地开发环境变量模板
├── THIRD_PARTY_NOTICES.md     # 第三方开源组件与资源授权致谢
└── LICENSE                    # GNU GPL v3.0-only 开源协议全文
```

---

## 核心 Crates 一览

| Crate | 职责说明 |
| :--- | :--- |
| `ore-domain` | 领域模型、错误定义、设置结构与敏感信息脱敏封装 |
| `ore-ports` | 跨模块 Trait 契约定义，实现核心逻辑与具体实现解耦 |
| `ore-event` | 异步事件广播总线 |
| `ore-storage-sqlite` | 基于 `sqlx` 的 SQLite 持久化层与本地加密凭据存储 |
| `ore-diagnostics` | `tracing` 日志初始化、内存环形缓冲与脱敏诊断报告导出 |
| `ore-auth` | Microsoft / Xbox Live / Minecraft OAuth 认证流程 |
| `ore-meta-mojang` | Mojang 版本清单、平台规则求值、加载器合并与下载规划 |
| `ore-download` | 高并发流式下载器、哈希校验、重试退避与主机限流保护 |
| `ore-java` | 跨平台 JRE / JDK 探测与版本匹配 |
| `ore-edition-java` | Java 版实例部署、Forge/NeoForge 处理器执行与启动参数组装 |
| `ore-edition-bedrock` | 基岩版扩展预留模块 |
| `ore-market-modrinth` | Modrinth API v2 客户端与批量哈希更新查询 |
| `ore-market-curseforge` | CurseForge Core API v1 客户端 |
| `ore-input` | 跨平台手柄采集与导航动作归一化 |
| `ore-audio` | 基于 `rodio` 的音频播放与背景音乐服务 |
| `ore-app-core` | 应用服务层组装（账号、实例、下载、市场、衣柜、设置与任务调度） |
| `ore-nsh-bridge` | 暴露给 NSH TSX 前端的原生模块桥接层与 DTO 转换 |

---

## 快速开始

### 1. 环境准备

- **Rust 工具链**：按照 [rust-toolchain.toml](rust-toolchain.toml) 安装 Rust `1.97.0`（支持 Rust 2024 Edition）。
- **系统依赖**：Windows 需具备 MSVC Build Tools；首次编译会自动从 GitHub 拉取 `longbridge/nsh` 与 `MrShellad/OreUI-NSH`。

### 2. 配置环境变量

将 [.env.example](.env.example) 复制为 `.env`（该文件已被 `.gitignore` 忽略，请勿提交到版本库）并按需填写：

| 变量名 | 说明 | 是否必填 |
| :--- | :--- | :--- |
| `ORE_MSA_CLIENT_ID` | 自有的 Microsoft Azure 应用注册 Client ID，用于微软正版 OAuth 登录 | 使用正版登录时必填 |
| `ORE_CURSEFORGE_API_KEY` | CurseForge Core API v1 密钥（同样支持 `CURSEFORGE_API_KEY`） | 使用 CurseForge 市场时选填 |
| `ORE_LOG` | `tracing` 日志过滤级别（默认 `info`，排查问题可设为 `debug`） | 选填 |

### 3. 运行测试与启动应用

运行后端工作区单元测试：

```bash
cargo test --workspace
```

在 Windows 上编译并启动原生 GPU 桌面端窗口：

```powershell
# 方式一：使用快捷脚本（自动处理旧进程并编译启动）
.\run-desktop.bat

# 方式二：直接使用 Cargo 编译桌面端宿主
cargo build --manifest-path platforms/desktop-runner/Cargo.toml
```

运行命令行工具查看可用调试命令：

```bash
cargo run -p ore-cli -- --help
```

---

## 开源协议与声明

- **开源协议**：本项目基于 **GNU General Public License v3.0 only (`GPL-3.0-only`)** 开源，完整条款请参见 [LICENSE](LICENSE)。
- **第三方致谢**：本项目使用的上游开源库、组件系统、图标、字体及架构参考来源均已登记在 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 中。
- **免责声明**：PiLauncher 是非官方的独立开源启动器项目，与 Mojang Synergies AB 或 Microsoft 没有任何隶属、赞助或官方合作关系。Minecraft 是 Mojang Synergies AB 的商标。
