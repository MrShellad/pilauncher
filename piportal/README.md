# PiPortal

PiLauncher 的官方网站（SEO SSR）、管理面板系统与客户端云端服务后端，独立于主启动器 Rust Workspace 运行。

## 目录结构

```text
piportal/
├── ore-ui-web/        # 独立 Web 版 OreUI 组件库（1:1 衍生自 nsh-oreui 令牌 + showheyohtaki/motion-prompt 动效）
├── server/            # Rust (Axum 0.8 + SQLx SQLite + Tokio) 统一服务 API（CMS/包体上传/激活统计/硬件调查/SSE Push）
├── web/               # Next.js 15 App Router（SEO 展示官网 + 公开硬件统计 + OreUI 展厅 + /admin 管理面板）
├── docker-compose.yml # 容器化一键部署编排
└── .env.example       # 环境变量模板
```

## 快速启动（本地开发）

### 1. 启动 Rust 服务 API（默认监听 `:4100`）

```powershell
cd piportal/server
cargo run
```

首次启动会自动初始化 SQLite 数据库（`data/piportal.db`）并写入默认示例站点信息与管理员账号：
- 默认管理员账号：`admin`
- 默认密码：`PiPortalAdmin!2026`（请通过 `PIPORTAL_ADMIN_PASSWORD` 或 `scripts/gen-deploy-env.ps1` 修改）
- **随机安全管理入口**：首次部署启动时若未指定 `PIPORTAL_ADMIN_ENTRY_CODE`，服务端会自动生成 24 位加密随机码并持久化至 `server/data/admin_entry_code.txt`，启动日志将输出唯一管理地址 `http://localhost:3000/m/<随机码>`；直接访问 `/admin` 一律返回 `404`，前台官网不暴露任何后台入口。

也可在部署前运行脚本一键生成包含随机入口码与强密码的 `.env`：

```powershell
# Windows PowerShell
.\scripts\gen-deploy-env.ps1

# Linux / macOS
./scripts/gen-deploy-env.sh
```

### 2. 启动 Next.js 前端（默认监听 `:3000`）

```powershell
cd piportal/web
pnpm install
pnpm dev
```

访问地址：
- **SEO 展示官网**：`http://localhost:3000/`
- **下载中心**：`http://localhost:3000/download`
- **更新日志时间轴**：`http://localhost:3000/changelog`
- **公开硬件统计看板**：`http://localhost:3000/stats`
- **Web OreUI + Motion-Prompt 动效展厅**：`http://localhost:3000/ui-gallery`
- **管理面板（隐藏随机入口）**：`http://localhost:3000/m/<部署生成的随机码>`

## 启动器客户端开放接口（`/api/v1/*`）

| 接口 | 方法 | 说明 |
| :--- | :--- | :--- |
| `/api/v1/telemetry/activate` | `POST` | 启动器首次匿名激活登记（基于随机 `install_id` 去重） |
| `/api/v1/telemetry/heartbeat` | `POST` | 每日活跃心跳（统计 DAU / WAU / MAU） |
| `/api/v1/survey/submit` | `POST` | 回收经用户明确同意的匿名硬件调查快照 |
| `/api/v1/feedback` | `POST` | 回收用户缺陷/建议/满意度评分与脱敏诊断摘要 |
| `/api/v1/releases/latest` | `GET` | 按 `channel` / `os` / `arch` 检查最新版本与校验和 |
| `/api/v1/client/sync` | `GET` | 聚合同步：最新版本 + 定向 Push 消息 + 硬件调查邀请 |
| `/api/v1/client/push/stream` | `GET (SSE)` | 实时推送长连接，按客户端属性实时过滤并接收发布/撤回事件 |
| `/api/v1/client/messages/{id}/ack` | `POST` | 上报消息展示（`impression`）、点击（`click`）与关闭（`dismiss`） |
