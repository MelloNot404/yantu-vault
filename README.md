# 研途库 (YanTu Vault) - Milestone 0 核心技术验证

研途库（YanTu Vault）是一款专为考研学生设计的本地化、离线优先的 PDF 资料管理与错题复习桌面应用。

本项目目前已成功完成 **Milestone 0：核心技术验证** 阶段。

---

## 🛠️ 技术栈
*   **桌面框架**: Tauri 2 (Rust)
*   **前端框架**: React 19, TypeScript, Vite
*   **PDF 渲染**: PDF.js v4+ (采用 WebWorker 异步渲染与高清 Canvas 裁剪)
*   **本地数据库**: SQLite (基于 Rust SQLx 实现运行时自动迁移与外键级联约束)
*   **安全机制**: 动态配置 Tauri 2 的 FS 范围与 WebView CSP 规则，只允许访问 Vault 内部的安全子目录

---

## 📂 项目目录结构说明
```text
D:/YanTuVault/
├── data/                    # 用户库数据目录 (Vault)
│   └── app.db               # SQLite 本地数据库 (包含外键级联与索引)
├── library/                 # 资料库 (Vault)
│   └── pdf/                 # 托管的正式 PDF 资料文件夹 (以 UUID 命名)
├── assets/                  # 静态资源库 (Vault)
│   ├── questions/           # 错题 WebP 裁剪图片文件夹
│   └── thumbnails/          # 资料封面缩略图文件夹
├── src/                     # React 前端源代码
│   ├── App.tsx              # 前端主入口 (包含框选坐标公式、PDF渲染器、高DPI裁剪逻辑)
│   ├── App.css              # 精细定制的深色模式样式
│   └── coordinate.test.ts   # 前端坐标转换单元测试
└── src-tauri/               # Rust 后端源代码
    ├── migrations/          # SQLite 迁移文件 (运行时自动加载)
    ├── src/
    │   ├── errors.rs        # 统一的、序列化友好的错误管理模块
    │   ├── filesystem.rs    # AppData 配置、Vault 初始化与动态 Scope 绑定
    │   ├── database.rs      # SQLite WAL 连接池初始化与迁移
    │   ├── domain.rs        # 数据模型实体定义 (Document, QuestionCard)
    │   ├── repositories.rs  # Repository 数据访问层 (隐藏原始 SQL)
    │   ├── commands.rs      # Tauri 核心 IPC 命令 (保存、原子复制、文件校验等)
    │   ├── coordinate_tests.rs # 针对 0°, 90°, 180°, 270° 四种旋转的坐标圆整算法及单元测试
    │   └── lib.rs           # 后端核心入口与状态挂载
    └── Cargo.toml           # 包含 sqlx, tokio, tauri, sha2 等依赖配置
```

---

## 📐 坐标转换公式与高清裁剪设计

### 1. 坐标旋转转换
数据库保存标准化的 `0.0` 到 `1.0` 之间的比例坐标，该坐标基于 **未缩放、未旋转的原始 PDF 页面**。

在前端进行框选时，通过以下公式将旋转后的 Viewport 坐标（用户鼠标选区）映射到未旋转的原始 PDF 坐标 $(x, y, w, h)$：
*   **$0^\circ$ 旋转**:
    $$x = x_{rot}, \quad y = y_{rot}, \quad w = w_{rot}, \quad h = h_{rot}$$
*   **$90^\circ$ 旋转**:
    $$x = y_{rot}, \quad y = 1 - (x_{rot} + w_{rot}), \quad w = h_{rot}, \quad h = w_{rot}$$
*   **$180^\circ$ 旋转**:
    $$x = 1 - (x_{rot} + w_{rot}), \quad y = 1 - (y_{rot} + h_{rot}), \quad w = w_{rot}, \quad h = h_{rot}$$
*   **$270^\circ$ 旋转**:
    $$x = 1 - (y_{rot} + h_{rot}), \quad y = x_{rot}, \quad w = h_{rot}, \quad h = w_{rot}$$

在重新高亮显示选区时，会调用逆变换将 $(x, y, w, h)$ 投射回当前的屏幕显示坐标。

### 2. 内存安全的高清裁剪
为避免极端情况下渲染整页导致内存崩溃（OOM），本方案采用 viewport translate matrix 变换仅渲染选中区域：
*   设定缩放比 $S = 2.0$。
*   利用公式设定临时 canvas 尺寸并实施边界检验，最大输出单边不得超过 4096px，总像素不得超过 8,388,608 像素。
*   通过 `transform = [S, 0, 0, S, -x * W_un * S, -y * H_un * S]` 矩阵传递至 PDF.js `page.render()` 任务，以获得极速、高清晰度、直立不旋转的 WebP / PNG 输出。

---

## 🚀 启动与测试指南

### 1. 环境要求
*   **操作系统**: Windows 10 或 Windows 11 (x64)
*   **开发环境**: Node.js v18.0 或更高版本, Rust v1.75 或更高版本
*   **其他依赖**: WebView2 运行时 (Windows 11 自带，Windows 10 自动下载) 以及 WiX Toolset v3 (打包 MSI 必备，Tauri 会在首次 build 时自动下载并配置)

### 2. 安装项目依赖
在项目根目录下执行：
```powershell
npm install
```

### 3. 运行测试 Fixture 生成脚本
在进行测试前，可以运行以下脚本生成多种场景的测试 PDF 文件（包含空格路径、中文名、受密码保护、中文目录等）：
```powershell
python test-fixtures/generate_fixtures.py
```

### 4. 启动开发模式 (Development Mode)
启动前端热更新和 Tauri 窗口进行调试：
```powershell
npm run tauri dev
```

### 5. 运行测试集 (Tests)

#### 运行前端测试 (Vitest)
验证前端坐标转换与边界约束逻辑：
```powershell
npm run test
```

#### 运行 Rust 后端测试
验证后端坐标映射、SQLite 数据模型持久化、文件事务和安全 Scopes 等测试点：
```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

### 6. 构建生产发布包 (Production Build)
构建并打包 Windows 安装程序 (.msi / .exe)：
```powershell
npm run tauri build
```
编译成功后的安装包将输出至：`src-tauri/target/release/bundle/msi/` 或 `src-tauri/target/release/bundle/nsis/` 中。

---

## ⚠️ 已知限制 (Known Limitations)
1.  **DPI 显示缩放测试限制**: Windows 系统的显示缩放比例（DPR）在无图形界面的 CI/CD 沙箱自动化测试中无法直接模拟切换，部分 DPI 自适应功能需要在物理 Windows 设备上进行手动缩放验证。
2.  **安全隔离约束**: WebView 原生的 `asset` 协议已被限制仅能读取 Vault 中的特定文件类型目录（PDF 和 questions/ 等 WebP 图片），任何企图读取 `app.db`、`vault.json` 或者是 Vault 目录之外的敏感数据请求都会被 Tauri 安全协议拦截。
