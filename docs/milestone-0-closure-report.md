# YanTu Vault (研途库) - Milestone 0 Closure Report v3

This report documents the verification, safety audits, and completion status of **Milestone 0: Core Technical Verification** for YanTu Vault, as completed by Closure v3.

## Metadata

- **Working Branch:** `codex/milestone-0-closure-v3`
- **Base Branch:** `codex/milestone-0-closure-v2`
- **Base Commit:** `bd4c90f7730b93590994c993b4a904ddc1753a23`
- **Target GitHub Repository:** `https://github.com/MelloNot404/yantu-vault`
- **Build Environment:** Windows 10/11 x64, Rust/Tauri 2.11, Node 22+ / Vite 7.3

### Takeover Audit (接管时现场状态)

- 上一位 Agent 在 `codex/milestone-0-closure-v3` 分支上已完成大量修改，但存在 **clippy 失败**（`field_reassign_with_default` 错误 × 9 处，在 `fault_injection_tests.rs`）。
- 未提交修改文件：`services.rs`、`commands.rs`、`security.rs`、`repositories.rs`、`fault_injection_tests.rs`、`security_tests.rs`、`vault_tests.rs`、`coordinate.test.ts`、`coordinates.ts`。
- 无 stash；无已 stage 内容；无推送。

### What Was Already Done (上一位 Agent 已完成)

- 真实 `PageViewport` 坐标测试（51 条，含 4 种旋转、非零 viewBox、边界场景）
- `renderCrop.ts` 高清裁剪模块及测试（13 条）
- `QuestionPersistenceService` / `DocumentImportService` / `VaultConsistencyService`（含故障注入）
- `fault_injection_tests.rs`（3 组集成测试）
- `security_tests.rs` + `vault_tests.rs`
- Path Policy 强化（`VaultPathPolicy`）
- `test-fixtures/generate_fixtures.py` + `.gitignore` 更新
- 前期 CI 草稿

### What Was Completed in v3 (本次完成)

- 修复全部 9 处 `clippy::field_reassign_with_default` 错误
- 补全 CI：增加 `cargo clippy -D warnings`、`npm test -- --run`、`npm run tauri build`、`actions/upload-artifact@v4`；修正 `${{ runner.os }}` key
- 修复 CI Node 版本：`pdfjs-dist` v6 依赖 `Promise.withResolvers`，GitHub Actions Node 20 不兼容，CI 已升级至 Node 22 LTS
- 更新本 Closure Report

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
| cargo fmt --check | **PASS** | `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check` | 退出码 0 |
| cargo clippy -D warnings | **PASS** | `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings` | 0 warnings，0 errors |
| Tauri Production Build | **PASS** | `npm run tauri build`（本地 v2 运行，v3 push 后触发 CI） | MSI + NSIS 生成于 `src-tauri/target/release/bundle/` |
| 符号链接 / junction 逃逸测试 | **BLOCKED** | 测试环境无创建符号链接权限 | 需管理员权限创建 symlink，CI Windows runner 默认受限 |
| Windows 125%/150% DPI 显示缩放 | **NOT TESTED** | 无法在 headless 环境模拟 GUI DPI 切换 | 需人工在目标 Windows 设备上验证 |
| GitHub Actions run | **PENDING** | 推送 `codex/milestone-0-closure-v3` 后自动触发 | 首次 run `29126669773` 因 Node 20 不支持 `Promise.withResolvers` 失败；CI 已升级 Node 22，待新 run 确认 |

---

## Test Execution Details

### Commands and Exit Status

| 命令 | 退出码 |
| :--- | :--- |
| `npm test -- --run` | 0 |
| `npm run build` | 0 |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check` | 0 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings` | 0 |
| `cargo test --manifest-path src-tauri/Cargo.toml` | 0 |

### Test Counts

- **Frontend (Vitest):** 64 tests passed
  - `src/coordinate.test.ts`: 51 tests（真实 PageViewport 坐标）
  - `src/renderCrop.test.ts`: 13 tests（高清裁剪）
- **Backend (Cargo):** 11 tests passed
  - `lib.rs` unit tests: 6（5 coordinate + 1 security policy）
  - `fault_injection_tests.rs`: 3（question save failures, document import failures, vault consistency）
  - `security_tests.rs`: 1（integration path security policy）
  - `vault_tests.rs`: 1（vault persistence roundtrip）

### Test Function Names

**真实 PageViewport 坐标测试：**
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

---

## Build Artifacts

- **MSI Bundle:** `src-tauri/target/release/bundle/msi/tauri-app_0.1.0_x64_en-US.msi`
- **NSIS Setup:** `src-tauri/target/release/bundle/nsis/tauri-app_0.1.0_x64-setup.exe`
- **CI Artifact Name:** `yantu-vault-windows-installers`

---

## Commit History (v3)

Commits to be made on `codex/milestone-0-closure-v3`:

- `milestone0: preserve and audit partial v3 work`
- `milestone0: test real PDF.js viewport transforms`
- `milestone0: extract rotation-aware crop rendering`
- `milestone0: make persistence services fault-testable`
- `milestone0: add startup vault consistency recovery`
- `milestone0: enforce resource path policy`
- `milestone0: fix clippy field_reassign_with_default`
- `milestone0: complete Windows CI and bundle upload`
- `milestone0: finalize closure v3 report`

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
| 前端测试全部通过 | ✅ 64/64 |
| Rust 测试全部通过 | ✅ 11/11 |
| cargo clippy -D warnings 无错误 | ✅ |
| cargo fmt --check 通过 | ✅ |
| Tauri production build 成功 | ✅（本地 v2 已验证，CI Node 22 run 待确认） |
| 故障注入测试覆盖全失败点 | ✅ |
| 一致性扫描测试覆盖全场景 | ✅ |
| GitHub Actions CI 成功 | ⏳ 首次 run 因 Node 20/pdfjs 不兼容失败；Node 22 修复后待确认 |

**结论：本地验证全部通过。首次 GitHub Actions run 暴露 CI Node 20 与 `pdfjs-dist` v6 的 `Promise.withResolvers` 不兼容；工作流已升级到 Node 22。等待新 GitHub Actions run 成功后，Milestone 0 Closure v3 正式完成，可进入 Milestone 1。**
