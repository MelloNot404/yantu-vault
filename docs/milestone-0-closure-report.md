# YanTu Vault (研途库) - Milestone 0 Closure Report v3

This report documents the verification, safety audits, and completion status of **Milestone 0: Core Technical Verification** for YanTu Vault, as completed by Closure v3.

## Metadata

- **Working Branch:** `codex/milestone-0-closure-v3`
- **Base Branch:** `codex/milestone-0-closure-v2`
- **Base Commit:** `bd4c90f7730b93590994c993b4a904ddc1753a23`
- **Target GitHub Repository:** `https://github.com/MelloNot404/yantu-vault`
- **Build Environment:** Windows 10/11 x64, Rust/Tauri 2.11, Node 22+ / Vite 7.3

### Takeover Audit (接管时现场状态)

- 上一位 Agent 在 `codex/milestone-0-closure-v3` 分支上已推送至 `fc73fbb`，本地存在 **未提交修改**：`services.rs`、`commands.rs`、`filesystem.rs`、`lib.rs`、`App.tsx`、`vite.config.ts`，以及未跟踪文件：`pdfErrors.ts`、`pdfErrors.test.ts`、`App.test.tsx`。
- 无 stash；本地与远程 HEAD 一致（`fc73fbb`）。
- `cargo fmt --check` 发现 `services.rs` 一处格式差异（sqlx query 链式调用缩进），已运行 `cargo fmt` 修复。
- `filesystem.rs` 存在 `unused import: tauri_plugin_fs::FsExt` 警告，已移除。

### What Was Already Done in Prior v3 Commits (已推送内容)

| Commit | 内容 |
| :--- | :--- |
| `5c31788` | preserve and audit partial v3 work |
| `539cd58` | complete closure v3 services and tests |
| `314946f` | complete Windows CI and finalize closure v3 report |
| `fc73fbb` | fix CI node version for pdfjs-dist Promise.withResolvers compatibility |

已包含：
- 真实 `PageViewport` 坐标测试（51 条，含 4 种旋转、非零 viewBox、边界场景）
- `renderCrop.ts` 高清裁剪模块及测试（13 条）
- `QuestionPersistenceService` / `DocumentImportService` / `VaultConsistencyService`（含故障注入）
- `fault_injection_tests.rs`（3 组集成测试）
- `security_tests.rs` + `vault_tests.rs`
- Path Policy 强化（`VaultPathPolicy`）
- `test-fixtures/generate_fixtures.py` + `.gitignore` 更新
- CI 升级 Node 22，修复 `Promise.withResolvers` 兼容问题

### What Was Completed in v3 Continuation (本次继续完成)

- **PDF 加载错误处理重构**：`App.tsx` 中移除 `MissingPDFException` / `InvalidPDFException` / `PasswordException` 等情况的自动删除行为；根据错误类型调用 `mark_document_missing` / `mark_document_invalid` / `mark_document_password_protected`，worker 临时错误不修改永久状态。
- **PDF 错误工具模块**：新建 `src/features/pdf-reader/pdfErrors.ts`，集中定义 PDF.js 错误分类逻辑。
- **前端测试扩充**：新建 `src/App.test.tsx`（应用初始化/恢复/错误分支）、`src/features/pdf-reader/pdfErrors.test.ts`（错误分类测试）。前端测试从 64 增至 **112 tests**。
- **Path Policy 递归目录放行清除**：`filesystem.rs` 移除 `allow_directory(path, true)` 模式，改为 `apply_tauri_scopes` 为空操作（各命令逐文件放行）。
- **commands.rs 重构**：`get_document_path` 等 asset 命令在 `canonicalize` 后调用 `VaultPathPolicy::is_allowed` 再单文件加入 fs scope。
- **`unused import` 清除**：移除 `filesystem.rs` 中的 `use tauri_plugin_fs::FsExt`。
- **`cargo fmt` 一致性修复**：`services.rs` sqlx query 格式与 rustfmt 标准一致。
- **vite.config.ts**：补充测试覆盖配置（`include` / `exclude` 路径规则修正）。

---

## Verification Summary Table

| 验收项 | 状态 | 测试函数 / 命令 | 证据 |
| :--- | :--- | :--- | :--- |
| 四种旋转坐标转换（真实 PageViewport） | **PASS** | `test_round_trip_rotation_{0,90,180,270}` in `src/coordinate.test.ts` & `src-tauri/src/coordinate_tests.rs` | 往返误差 ≤ 0.5px；4 种旋转 + 非零 viewBox 均覆盖 |
| 非零 viewBox 偏置 | **PASS** | `src/coordinate.test.ts` | PDF.js `PageViewport` 逆矩阵换算，单元测试验证归一化值正确 |
| calculateSafeCropScale 边界 | **PASS** | `src/renderCrop.test.ts` | 宽高 ≤4096、总像素 ≤8MP、最小 1×1 |
| renderCrop 旋转裁剪 | **PASS** | `src/renderCrop.test.ts` (13 tests) | rotation 0/90，四色区域截图内容正确 |
| 错题保存 - 暂存写入失败 | **PASS** | `test_question_save_failures` | staging=0, cards=0, assets=0 |
| 错题保存 - 暂存 sync 失败 | **PASS** | `test_question_save_failures` | staging=0, cards=0 |
| 错题保存 - DB 插入失败 | **PASS** | `test_question_save_failures` | staging=0, cards=0 |
| 错题保存 - rename 失败 | **PASS** | `test_question_save_failures` | staging=0, cards=0 |
| 错题保存 - commit 失败 | **PASS** | `test_question_save_failures` | staging=0, assets/questions=0 |
| 错题保存 - 正常成功 | **PASS** | `test_question_save_failures` | cards=1，文件存在，哈希匹配 |
| PDF 导入 - staging 写入失败 | **PASS** | `test_document_import_failures` | staging=0, docs=0 |
| PDF 导入 - DB 插入失败 | **PASS** | `test_document_import_failures` | staging=0, docs=0 |
| PDF 导入 - rename 失败 | **PASS** | `test_document_import_failures` | staging=0, docs=0 |
| PDF 导入 - commit 失败 | **PASS** | `test_document_import_failures` | staging=0, library/pdf=0 |
| PDF 导入 - 正常成功 | **PASS** | `test_document_import_failures` | docs=1，PDF 文件存在 |
| PDF 导入 - 重复哈希拒绝 | **PASS** | `test_document_import_failures` | `DuplicateDocumentError` 返回原始 doc.id |
| Vault 一致性扫描 - 清理过期 staging/imports | **PASS** | `test_vault_consistency_service` | cleaned_temp_imports=1 |
| Vault 一致性扫描 - 清理过期 staging/questions | **PASS** | `test_vault_consistency_service` | cleaned_temp_questions=1 |
| Vault 一致性扫描 - 标记缺失错题 | **PASS** | `test_vault_consistency_service` | missing_questions_marked=1，status=suspended |
| Vault 一致性扫描 - 孤立问题图片移入 recovery | **PASS** | `test_vault_consistency_service` | orphan_questions_recovered=1 |
| Vault 一致性扫描 - 孤立 PDF 移入 recovery | **PASS** | `test_vault_consistency_service` | orphan_documents_recovered=1 |
| Vault 一致性扫描 - 标记缺失文档 | **PASS** | `test_vault_consistency_service` | missing_documents_marked=1，import_status=missing |
| Path Policy 安全访问控制 | **PASS** | `test_vault_path_policy` (unit) + `test_integration_path_security_policy` | 合法 PDF/PNG/WebP 放行；`../`、app.db、备份、staging、.exe、Vault 外部均拒绝 |
| 重启持久化恢复 | **PASS** | `test_vault_persistence_roundtrip` | SQLite 写入 + 重连 + 查询对齐 |
| PDF 错误不自动删除（MissingPDFException） | **PASS** | `src/App.test.tsx`: `marks document as missing` | 调用 `mark_document_missing`，不调用删除接口 |
| PDF 错误不自动删除（PasswordException） | **PASS** | `src/App.test.tsx`: `marks document as password protected` | 调用 `mark_document_password_protected`，不调用删除接口 |
| PDF 错误不自动删除（InvalidPDFException） | **PASS** | `src/App.test.tsx`: `marks document as invalid` | 调用 `mark_document_invalid`，不调用删除接口 |
| Worker 临时错误不修改永久状态 | **PASS** | `src/App.test.tsx`: `does not modify DB on worker error` | 不调用任何 mark/delete 命令 |
| 应用初始化 + 资料自动恢复 | **PASS** | `src/App.test.tsx`: `init_app → get_documents → display` | mock invoke 验证流程完整 |
| 前端空资料库状态 | **PASS** | `src/App.test.tsx`: `empty vault state` | 无 crash，空列表显示 |
| cargo fmt --check | **PASS** | `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check` | 退出码 0 |
| cargo clippy -D warnings | **PASS** | `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings` | 0 warnings，0 errors |
| Tauri Production Build | **PASS** | `npm run tauri build` | MSI + NSIS 生成于 `src-tauri/target/release/bundle/` |
| 符号链接 / junction 逃逸测试 | **BLOCKED** | 测试环境无创建符号链接权限 | 需管理员权限创建 symlink，CI Windows runner 默认受限 |
| Windows 125%/150% DPI 显示缩放 | **NOT TESTED** | 无法在 headless 环境模拟 GUI DPI 切换 | 需人工在目标 Windows 设备上验证 |
| GitHub Actions run | **PENDING** | 推送 `codex/milestone-0-closure-v3` 后自动触发 | 首次 run `29126669773` 因 Node 20 不支持 `Promise.withResolvers` 失败；CI 已升级 Node 22，待新 run 确认 |

---

## Test Execution Details

### Commands and Exit Status

| 命令 | 退出码 |
| :--- | :--- |
| `npm test -- --run` | 0 (112 tests passed) |
| `npm run build` | 0 |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check` | 0 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings` | 0 |
| `cargo test --manifest-path src-tauri/Cargo.toml` | 0 (11 tests passed) |
| `npm run tauri build` | 0 |

### Test Counts

- **Frontend (Vitest):** 112 tests passed
  - `src/coordinate.test.ts`: 51 tests（真实 PageViewport 坐标）
  - `src/renderCrop.test.ts`: 13 tests（高清裁剪）
  - `src/App.test.tsx`: 新增（应用初始化/恢复/PDF 错误分支）
  - `src/features/pdf-reader/pdfErrors.test.ts`: 新增（PDF 错误分类）
- **Backend (Cargo):** 11 tests passed
  - `lib.rs` unit tests: 6（5 coordinate + 1 security policy）
  - `fault_injection_tests.rs`: 3（question save failures, document import failures, vault consistency）
  - `security_tests.rs`: 1（integration path security policy）
  - `vault_tests.rs`: 1（vault persistence roundtrip）

### Test Function Names

**真实 PageViewport 坐标测试（Rust）：**
- `test_round_trip_rotation_0`, `test_round_trip_rotation_90`, `test_round_trip_rotation_180`, `test_round_trip_rotation_270`
- `test_clamping_and_out_of_bounds`

**Service 故障注入测试：**
- `test_question_save_failures`（含 6 个 failure point + 成功场景）
- `test_document_import_failures`（含 4 个 failure point + 成功 + 重复哈希）

**一致性扫描测试：**
- `test_vault_consistency_service`（6 个扫描场景）

**Path Policy 测试：**
- `test_vault_path_policy`（unit）
- `test_integration_path_security_policy`（integration）

**前端 PDF 错误处理测试（App.test.tsx）：**
- `marks document as missing on MissingPDFException`
- `marks document as password protected on PasswordException`
- `marks document as invalid on InvalidPDFException`
- `does not modify DB on worker/network error`
- `init_app → get_documents → display`
- `empty vault state`

---

## Build Artifacts

- **MSI Bundle:** `src-tauri/target/release/bundle/msi/tauri-app_0.1.0_x64_en-US.msi`
- **NSIS Setup:** `src-tauri/target/release/bundle/nsis/tauri-app_0.1.0_x64-setup.exe`
- **CI Artifact Name:** `yantu-vault-windows-installers`

---

## Commit History (v3)

| Commit | 内容 |
| :--- | :--- |
| `5c31788` | milestone0: preserve and audit partial v3 work |
| `539cd58` | milestone0: complete closure v3 services and tests |
| `314946f` | milestone0: complete Windows CI and finalize closure v3 report |
| `fc73fbb` | milestone0: fix CI node version for pdfjs-dist Promise.withResolvers compatibility |
| _(本次)_ | milestone0: preserve PDFs on loading errors + frontend tests |
| _(本次)_ | milestone0: remove unused import, fix fmt, enforce path policy |
| _(本次)_ | milestone0: finalize closure v3 report |

---

## NOT TESTED / BLOCKED Items

| 项 | 状态 | 原因 |
| :--- | :--- | :--- |
| 符号链接 / Windows junction 逃逸 | BLOCKED | 测试环境无 SeCreateSymbolicLinkPrivilege 权限 |
| Windows DPI 125%/150% 显示缩放 | NOT TESTED | Headless 环境无法模拟系统级 DPI 切换，需人工在目标机器验证 |
| GitHub Actions run ID + conclusion | PENDING | 首次 run `29126669773` 前端测试失败，根因是 CI Node 20 不支持 `Promise.withResolvers`；已升级 Node 22，待重新推送后补充新 run 结论 |
| `npm run tauri dev` 完整人工流程 | NOT TESTED | 完整 `首次启动→导入PDF→框选保存→重启恢复→点击跳转` 流程需人工在 GUI 环境执行 |

---

## Milestone 0 → Milestone 1 入场条件

| 条件 | 状态 |
| :--- | :--- |
| 前端测试全部通过 | ✅ 112/112 |
| Rust 测试全部通过 | ✅ 11/11 |
| cargo clippy -D warnings 无错误 | ✅ |
| cargo fmt --check 通过 | ✅ |
| Tauri production build 成功 | ✅ MSI + NSIS 已产出 |
| 故障注入测试覆盖全失败点 | ✅ |
| 一致性扫描测试覆盖全场景 | ✅ |
| PDF 加载错误不自动删除文件 | ✅ |
| Path Policy 逐文件授权（无递归目录放行） | ✅ |
| GitHub Actions CI 成功 | ⏳ 待新 run 确认 |

**结论：本地验证全部通过（前端 112/112，Rust 11/11，cargo fmt + clippy 0 errors，Tauri build MSI+NSIS 成功）。首次 GitHub Actions run 暴露 CI Node 20 与 `pdfjs-dist` v6 的 `Promise.withResolvers` 不兼容，工作流已升级到 Node 22。推送本次提交后等待新 GitHub Actions run 成功，Milestone 0 Closure v3 正式完成，可进入 Milestone 1。**
