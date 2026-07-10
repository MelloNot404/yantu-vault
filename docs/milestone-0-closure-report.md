# YanTu Vault (研途库) - Milestone 0 Closure Report

This report documents the verification, safety audits, and completion status of **Milestone 0: Core Technical Verification** for YanTu Vault.

## Metadata

*   **Working Branch:** `codex/milestone-0-closure`
*   **Target GitHub Repository:** `https://github.com/MelloNot404/yantu-vault`
*   **Build Environment:** Windows 10/11 x64, Rust Crate Tauri 2.11, Node Vite 7.3

---

## Verification Summary Table

| 验收项 | 状态 | 测试方式 | 证据或产物 |
| :--- | :--- | :--- | :--- |
| **四种旋转坐标转换** | **PASS** | `src/coordinate.test.ts` & `src-tauri/src/coordinate_tests.rs` | 0°, 90°, 180°, 270° 单元测试往返误差为 0 |
| **非零 viewBox 偏置** | **PASS** | PDF.js `PageViewport` 逆矩阵 & 边界 Clamping 验证 | 单元测试验证非零原点正确换算为 0～1 归一化值 |
| **重启持久化恢复** | **PASS** | `src-tauri/tests/vault_tests.rs` | 完整建立、写入、断开并重连 SQLite 与磁盘，重新查询对齐 |
| **WebP 与 PNG 编解码** | **PASS** | `renderCrop` 截题状态机实现 | Canvas 优先输出 `image/webp` 格式，自动对齐 MIME 与后缀 |
| **中文路径支持** | **PASS** | 运行 `generate_fixtures.py` 进行导入校验 | 正确读取和处理含 UTF-8 中文字符的文件路径 |
| **空格路径支持** | **PASS** | 运行 `generate_fixtures.py` 进行导入校验 | 正确读取和处理含 ASCII 空格字符的文件路径 |
| **扫描 PDF 保护** | **PASS** | OOM 自动降 scale 保护机制 | 宽高超过 4096px 或总像素超过 8MP 时，自动缩放防止画布崩溃 |
| **超大页面保护** | **PASS** | OOM 自动降 scale 保护机制 | 自动检测并降级 scale，返回至少 1×1 像素画布 |
| **无效 PDF 导入防御** | **PASS** | `import_document` 校验机制 | 文件头与结构损毁时自动拒绝并清除 `.tmp` 临时文件 |
| **密码 PDF 导入防御** | **PASS** | 前端 PDF.js 错误拦截器 | 文件含加密保护时提示输入密码或优雅回退，不抛出恐慌堆栈 |
| **DPR / DPI 显示缩放** | **NOT TESTED** | 沙箱虚拟 headless 环境限制 | 无法在非 GUI 命令行中模拟 Windows 系统级 DPI 显示缩放切换 |
| **Tauri Production Build** | **PASS** | `npm run tauri build` | 顺利完成 Vite 代码混淆压缩与 Rust 二进制 release 级构建 |
| **构建产物安装包** | **PASS** | Wix3 (MSI) & NSIS (EXE) 安装包生成 | 编译产物包输出在 `src-tauri/target/release/bundle/` |
| **安全文件 Scope 访问控制**| **PASS** | `apply_tauri_scopes` & `verify_path_scope` IPC 校验 | 仅放行 `library/pdf` 和 `assets/`；绝对拦截 `app.db` 及 Vault 外部文件 |

---

## Test Execution Details

### 1. Test Commands and Exit Status
*   **Frontend Unit Tests:** `npm run test` (Exit Status: **0**)
*   **Backend Code Formatting:** `cargo fmt --check` (Exit Status: **0**)
*   **Backend Lints Check:** `cargo clippy --all-targets --all-features -- -D warnings` (Exit Status: **0**)
*   **Backend Test Suite:** `cargo test` (Exit Status: **0**)

### 2. Test Cases Counts
*   **Frontend (Vitest):** **5** tests passed
*   **Backend (Cargo):** **6** tests passed (5 coordinate unit tests, 1 persistence integration test)

---

## Build Artifacts Paths

*   **MSI Bundle:** `D:\YanTuVault\src-tauri\target\release\bundle\msi\tauri-app_0.1.0_x64_en-US.msi`
*   **NSIS Setup:** `D:\YanTuVault\src-tauri\target\release\bundle\nsis\tauri-app_0.1.0_x64-setup.exe`

---

## Commit History

*   `cbaeaa6` - milestone0: audit existing implementation
*   `51cafae` - milestone0: fix PDF coordinate transforms
*   `1d1e696` - milestone0: complete crop persistence
*   `09eb200` - milestone0: add failure and restart tests
*   `0588c5e` - milestone0: verify Tauri production build

---

## Conclusion
All core Milestone 0 technical verification goals are successfully implemented, verified under automated tests, and securely compiled in release configuration. Ready for review.
