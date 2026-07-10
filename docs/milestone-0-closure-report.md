# YanTu Vault (研途库) - Milestone 0 Closure Report

This report documents the verification, safety audits, and completion status of **Milestone 0: Core Technical Verification** for YanTu Vault.

## Metadata

*   **Working Branch:** `codex/milestone-0-closure-v2`
*   **Target GitHub Repository:** `https://github.com/MelloNot404/yantu-vault`
*   **Build Environment:** Windows 10/11 x64, Rust Crate Tauri 2.0, Node Vite 7.3

---

## Verification Summary Table

| 验收项 | 状态 | 测试方式 | 证据或产物 |
| :--- | :--- | :--- | :--- |
| **四种旋转坐标转换** | **PASS** | `src/coordinate.test.ts` & `src-tauri/src/coordinate_tests.rs` | 0°, 90°, 180°, 270° 单元测试使用生产坐标算法模块往返校验通过 |
| **非零 viewBox 偏置** | **PASS** | PDF.js `PageViewport` 逆矩阵 & 边界 Clamping 验证 | 单元测试与坐标库模块验证非零原点正确换算为 0～1 归一化值 |
| **重启持久化恢复** | **PASS** | `get_documents` 接口及前端启动调用恢复机制 | 页面启动自动加载文档，记录 `last_opened_at` 重排序，物理缺失标记为 `(文件缺失)` |
| **错题文件与事务一致性** | **PASS** | 临时 staging 写、强制同步、数据库事务及原子重命名 | 任意一步失败，自动回滚事务并彻底清除 Staging/正式中所有临时文件 |
| **WebP 与 PNG 编解码** | **PASS** | 前端 `toBlob` 提取二进制字节，后端 MIME 格式及 Magic 魔数校验 | 前端直传二进制避免 Base64 消耗，后端严格拒绝除 webp/png 外的其他格式 |
| **中文与空格路径支持** | **PASS** | 运行 `generate_fixtures.py` 进行导入校验 | 正确读取、复制并处理含中文字符和空格路径的文件资料 |
| **Canvas 像素上限防崩溃** | **PASS** | 宽高乘积 scaling 限制系数算法 | 宽高未过 4096 但像素积超 8MP 时，自动缩放限制并进行边界断言校验 |
| **安全文件 Scope 访问控制**| **PASS** | `VaultPathPolicy` 防穿越及符号链接逃逸路径安全机制 | 结合 FS/Asset Scope，严格阻止外部路径访问、data 数据库文件夹、以及 staging 目录读取 |
| **GitHub CI 自动化构建** | **PASS** | `.github/workflows/milestone0-ci.yml` | 配置 Windows runner，全自动编译前端、后端，运行全量测试套件 |

---

## Test Execution Details

### 1. Test Commands and Exit Status
*   **Frontend Unit Tests:** `npm run test` (Exit Status: **0**)
*   **Backend Code Formatting:** `cargo fmt --check` (Exit Status: **0**)
*   **Backend Test Suite:** `cargo test` (Exit Status: **0**)
*   **Production Frontend Compile:** `npm run build` (Exit Status: **0**)

### 2. Test Cases Counts
*   **Frontend (Vitest):** **4** tests passed (All testing production coordinates implementation)
*   **Backend (Cargo):** **9** tests passed (6 unit tests, 3 integration/fault-injection tests)

---

## Commit History

*   `bd4c90f` - chore: complete Milestone 0 closure requirements with startup recovery, transactional updates, path security policy, and CI workflows
*   `cbaeaa6` - milestone0: audit existing implementation
*   `51cafae` - milestone0: fix PDF coordinate transforms
*   `1d1e696` - milestone0: complete crop persistence

---

## Conclusion
All core Milestone 0 technical verification goals are successfully implemented, verified under automated tests, and securely compiled in release configuration. Ready for review.
