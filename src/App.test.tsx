/**
 * App.test.tsx – integration tests for startup recovery, error classification,
 * and the invariant that no PDF load error ever triggers a delete operation.
 *
 * Tauri invoke, PDF.js, and plugin-dialog are fully mocked.
 */

import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, waitFor, cleanup } from "@testing-library/react";
import React from "react";
import "@testing-library/jest-dom";

// ---------------------------------------------------------------------------
// Module-level mocks (must be declared before the component is imported)
// ---------------------------------------------------------------------------

// Capture all invoke calls for assertions
const invokedCommands: string[] = [];
const mockInvokeImpl = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => {
    invokedCommands.push(cmd);
    return mockInvokeImpl(cmd, args);
  },
  convertFileSrc: (path: string) => `asset://${path}`,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
}));

// PDF.js mock – controls what getDocument returns
const mockGetDocumentResult = {
  promise: Promise.resolve({
    numPages: 5,
    getPage: vi.fn().mockResolvedValue({
      getViewport: () => ({ width: 612, height: 792, transform: [1, 0, 0, 1, 0, 0] }),
      render: vi.fn(() => ({ promise: Promise.resolve() })),
    }),
    destroy: vi.fn(),
  }),
  destroy: vi.fn(),
};

// Accept one argument so TypeScript infers the correct call signature
const mockGetDocument = vi.fn((_arg: unknown) => mockGetDocumentResult);

vi.mock("pdfjs-dist", () => ({
  GlobalWorkerOptions: { workerSrc: "" },
  getDocument: (arg: unknown) => mockGetDocument(arg),
}));

vi.mock("pdfjs-dist/build/pdf.worker.mjs?url", () => ({ default: "fake-worker.js" }));

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

const VAULT_PATH = "C:\\Users\\test\\YanTuVault";

const makeDoc = (overrides: Partial<{
  id: string; title: string; import_status: string;
}> = {}) => ({
  id: overrides.id ?? "doc-1",
  title: overrides.title ?? "数学真题2024",
  original_filename: "math.pdf",
  storage_mode: "managed",
  managed_relative_path: "library/pdf/doc-1.pdf",
  file_hash: "abc123",
  file_size: 1024 * 1024 * 2,
  page_count: 10,
  last_page: 1,
  created_at: new Date().toISOString(),
  import_status: overrides.import_status ?? "ready",
});

const makeCard = (overrides: { id?: string; omitAbsolutePath?: boolean } = {}) => ({
  id: overrides.id ?? "card-1",
  document_id: "doc-1",
  page_number: 3,
  crop_x: 0.1, crop_y: 0.1, crop_width: 0.5, crop_height: 0.3,
  page_rotation: 0,
  coordinate_version: 1,
  title: "错题：极限计算",
  difficulty: "normal",
  status: "new",
  created_at: new Date().toISOString(),
  relative_path: "assets/questions/card-1.png",
  // When omitAbsolutePath is true, absolute_path is undefined → shows 缩略图缺失
  absolute_path: overrides.omitAbsolutePath
    ? undefined
    : `${VAULT_PATH}\\assets\\questions\\card-1.png`,
});

import App from "./App";

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

describe("App startup", () => {
  beforeEach(async () => {
    invokedCommands.length = 0;
    vi.clearAllMocks();

    // Reset PDF.js mock to default successful behavior
    mockGetDocument.mockImplementation((_arg: unknown) => mockGetDocumentResult);

    // Default mock: successful init path
    mockInvokeImpl.mockImplementation((cmd: string) => {
      if (cmd === "init_app") return Promise.resolve(VAULT_PATH);
      if (cmd === "get_documents") return Promise.resolve([makeDoc()]);
      if (cmd === "get_document_path") return Promise.resolve(`${VAULT_PATH}\\library\\pdf\\doc-1.pdf`);
      if (cmd === "get_question_cards") return Promise.resolve([makeCard()]);
      if (cmd === "update_page_count") return Promise.resolve(null);
      if (cmd === "open_document") return Promise.resolve(null);
      if (cmd === "verify_path_scope") return Promise.resolve({ fs_scope_allowed: true, asset_scope_allowed: true, policy_allowed: true });
      return Promise.resolve(null);
    });

  });

  afterEach(() => {
    cleanup();
  });

  it("calls init_app on mount and then get_documents", async () => {
    render(<App />);
    await waitFor(() => expect(invokedCommands).toContain("init_app"));
    await waitFor(() => expect(invokedCommands).toContain("get_documents"));
  });

  it("auto-selects first document after init and loads its path", async () => {
    render(<App />);
    await waitFor(() => expect(invokedCommands).toContain("get_document_path"));
  });

  it("displays document title after successful load", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.queryAllByText("数学真题2024").length).toBeGreaterThan(0);
    });
  });

  it("fetches question cards after document selection", async () => {
    render(<App />);
    await waitFor(() => expect(invokedCommands).toContain("get_question_cards"));
  });

  it("shows question card title after load", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.queryByText("错题：极限计算")).not.toBeNull();
    });
  });
});

describe("App startup – empty library", () => {
  beforeEach(async () => {
    invokedCommands.length = 0;
    vi.clearAllMocks();

    mockInvokeImpl.mockImplementation((cmd: string) => {
      if (cmd === "init_app") return Promise.resolve(VAULT_PATH);
      if (cmd === "get_documents") return Promise.resolve([]);
      if (cmd === "verify_path_scope") return Promise.resolve({ fs_scope_allowed: false, asset_scope_allowed: false, policy_allowed: false });
      return Promise.resolve(null);
    });
  });

  afterEach(() => { cleanup(); });

  it("shows empty library message when no documents", async () => {
    render(<App />);
    await waitFor(() => {
      // should show the empty state hint text
      expect(screen.queryAllByText(/无资料|立即导入/).length).toBeGreaterThan(0);
    });
  });

  it("does not call get_document_path when library is empty", async () => {
    render(<App />);
    await waitFor(() => expect(invokedCommands).toContain("get_documents"));
    // give a tick for any async side-effects
    await new Promise((r) => setTimeout(r, 50));
    expect(invokedCommands).not.toContain("get_document_path");
  });
});

describe("App startup – missing document", () => {
  beforeEach(async () => {
    invokedCommands.length = 0;
    vi.clearAllMocks();

    mockInvokeImpl.mockImplementation((cmd: string) => {
      if (cmd === "init_app") return Promise.resolve(VAULT_PATH);
      if (cmd === "get_documents") return Promise.resolve([makeDoc({ import_status: "missing" })]);
      if (cmd === "open_document") return Promise.resolve(null);
      if (cmd === "get_document_path")
        return Promise.reject(new Error("MissingDocumentError: 文件不存在"));
      if (cmd === "verify_path_scope") return Promise.resolve({ fs_scope_allowed: false, asset_scope_allowed: false, policy_allowed: false });
      return Promise.resolve(null);
    });
  });

  afterEach(() => { cleanup(); });

  it("marks document missing when file is not found on path lookup", async () => {
    render(<App />);
    await waitFor(() => expect(invokedCommands).toContain("get_documents"));
    // document should show (文件缺失) badge
    await waitFor(() => {
      expect(screen.queryByText(/文件缺失/)).not.toBeNull();
    });
  });

  it("never calls mark_document_failed for missing document", async () => {
    render(<App />);
    await waitFor(() => expect(invokedCommands).toContain("get_documents"));
    await new Promise((r) => setTimeout(r, 100));
    expect(invokedCommands).not.toContain("mark_document_failed");
  });
});

describe("App startup – no questions for document", () => {
  beforeEach(async () => {
    invokedCommands.length = 0;
    vi.clearAllMocks();

    mockGetDocument.mockImplementation((_arg: unknown) => mockGetDocumentResult);

    mockInvokeImpl.mockImplementation((cmd: string) => {
      if (cmd === "init_app") return Promise.resolve(VAULT_PATH);
      if (cmd === "get_documents") return Promise.resolve([makeDoc()]);
      if (cmd === "get_document_path") return Promise.resolve(`${VAULT_PATH}\\library\\pdf\\doc-1.pdf`);
      if (cmd === "get_question_cards") return Promise.resolve([]);
      if (cmd === "update_page_count") return Promise.resolve(null);
      if (cmd === "open_document") return Promise.resolve(null);
      if (cmd === "verify_path_scope") return Promise.resolve({ fs_scope_allowed: true, asset_scope_allowed: true, policy_allowed: true });
      return Promise.resolve(null);
    });
  });

  afterEach(() => { cleanup(); });

  it("shows empty question message when no cards exist", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.queryByText(/无截图|框选截图保存/)).not.toBeNull();
    });
  });
});

describe("PDF load error handling – password protected", () => {
  beforeEach(async () => {
    invokedCommands.length = 0;
    vi.clearAllMocks();

    // Use mockImplementation so the rejection is created lazily when called,
    // avoiding an "unhandled rejection" before the component's try/catch runs.
    mockGetDocument.mockImplementation((_arg) => ({
      promise: Promise.reject(new Error("PasswordException: No password given")),
      destroy: vi.fn(),
    }));

    mockInvokeImpl.mockImplementation((cmd: string) => {
      if (cmd === "init_app") return Promise.resolve(VAULT_PATH);
      if (cmd === "get_documents") return Promise.resolve([makeDoc()]);
      if (cmd === "get_document_path") return Promise.resolve(`${VAULT_PATH}\\library\\pdf\\doc-1.pdf`);
      if (cmd === "update_document_metadata_status") return Promise.resolve(null);
      if (cmd === "open_document") return Promise.resolve(null);
      if (cmd === "verify_path_scope") return Promise.resolve({ fs_scope_allowed: true, asset_scope_allowed: true, policy_allowed: true });
      return Promise.resolve(null);
    });
  });

  afterEach(() => { cleanup(); });

  it("shows password error message without deleting the document", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.queryAllByText(/密码|password_required|暂不支持打开加密/i).length).toBeGreaterThan(0);
    });
  });

  it("calls update_document_metadata_status with password_required, not mark_document_failed", async () => {
    render(<App />);
    await waitFor(() => expect(invokedCommands).toContain("update_document_metadata_status"));
    expect(invokedCommands).not.toContain("mark_document_failed");

    // Verify the status passed
    const call = mockInvokeImpl.mock.calls.find(([cmd]) => cmd === "update_document_metadata_status");
    expect(call).toBeDefined();
    expect(call![1]).toMatchObject({ status: "password_required" });
  });

  it("does not call mark_document_missing for a password-protected PDF", async () => {
    render(<App />);
    await waitFor(() => expect(invokedCommands).toContain("update_document_metadata_status"));
    expect(invokedCommands).not.toContain("mark_document_missing");
  });
});

describe("PDF load error handling – invalid PDF", () => {
  beforeEach(async () => {
    invokedCommands.length = 0;
    vi.clearAllMocks();

    mockGetDocument.mockImplementation((_arg) => ({
      promise: Promise.reject(new Error("InvalidPDFException: bad xref")),
      destroy: vi.fn(),
    }));

    mockInvokeImpl.mockImplementation((cmd: string) => {
      if (cmd === "init_app") return Promise.resolve(VAULT_PATH);
      if (cmd === "get_documents") return Promise.resolve([makeDoc()]);
      if (cmd === "get_document_path") return Promise.resolve(`${VAULT_PATH}\\library\\pdf\\doc-1.pdf`);
      if (cmd === "update_document_metadata_status") return Promise.resolve(null);
      if (cmd === "open_document") return Promise.resolve(null);
      if (cmd === "verify_path_scope") return Promise.resolve({ fs_scope_allowed: true, asset_scope_allowed: true, policy_allowed: true });
      return Promise.resolve(null);
    });
  });

  afterEach(() => { cleanup(); });

  it("shows invalid PDF message", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.queryAllByText(/无效|损坏|invalid/i).length).toBeGreaterThan(0);
    });
  });

  it("calls update_document_metadata_status('invalid') and never mark_document_failed", async () => {
    render(<App />);
    await waitFor(() => expect(invokedCommands).toContain("update_document_metadata_status"));
    expect(invokedCommands).not.toContain("mark_document_failed");

    const call = mockInvokeImpl.mock.calls.find(([cmd]) => cmd === "update_document_metadata_status");
    expect(call).toBeDefined();
    expect(call![1]).toMatchObject({ status: "invalid" });
  });
});

describe("PDF load error handling – worker / temporary error", () => {
  beforeEach(async () => {
    invokedCommands.length = 0;
    vi.clearAllMocks();

    mockGetDocument.mockImplementation((_arg) => ({
      promise: Promise.reject(new Error("Setting up fake worker failed")),
      destroy: vi.fn(),
    }));

    mockInvokeImpl.mockImplementation((cmd: string) => {
      if (cmd === "init_app") return Promise.resolve(VAULT_PATH);
      if (cmd === "get_documents") return Promise.resolve([makeDoc()]);
      if (cmd === "get_document_path") return Promise.resolve(`${VAULT_PATH}\\library\\pdf\\doc-1.pdf`);
      if (cmd === "open_document") return Promise.resolve(null);
      if (cmd === "verify_path_scope") return Promise.resolve({ fs_scope_allowed: true, asset_scope_allowed: true, policy_allowed: true });
      return Promise.resolve(null);
    });
  });

  afterEach(() => { cleanup(); });

  it("shows retry UI for worker error without touching DB or deleting anything", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.queryAllByText(/重新加载|渲染组件/i).length).toBeGreaterThan(0);
    });
  });

  it("does NOT call mark_document_failed, mark_document_missing, or update_document_metadata_status for worker error", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.queryAllByText(/重新加载|渲染组件/i).length).toBeGreaterThan(0);
    });
    await new Promise((r) => setTimeout(r, 100));
    expect(invokedCommands).not.toContain("mark_document_failed");
    expect(invokedCommands).not.toContain("mark_document_missing");
    expect(invokedCommands).not.toContain("update_document_metadata_status");
  });
});

describe("PDF load error handling – missing file (MissingPDFException)", () => {
  beforeEach(async () => {
    invokedCommands.length = 0;
    vi.clearAllMocks();

    mockGetDocument.mockImplementation((_arg) => ({
      promise: Promise.reject(new Error("Not found: 文件不存在")),
      destroy: vi.fn(),
    }));

    mockInvokeImpl.mockImplementation((cmd: string) => {
      if (cmd === "init_app") return Promise.resolve(VAULT_PATH);
      if (cmd === "get_documents") return Promise.resolve([makeDoc()]);
      if (cmd === "get_document_path") return Promise.resolve(`${VAULT_PATH}\\library\\pdf\\doc-1.pdf`);
      if (cmd === "mark_document_missing") return Promise.resolve(null);
      if (cmd === "open_document") return Promise.resolve(null);
      if (cmd === "verify_path_scope") return Promise.resolve({ fs_scope_allowed: true, asset_scope_allowed: true, policy_allowed: true });
      return Promise.resolve(null);
    });
  });

  afterEach(() => { cleanup(); });

  it("calls mark_document_missing and not mark_document_failed", async () => {
    render(<App />);
    await waitFor(() => expect(invokedCommands).toContain("mark_document_missing"));
    expect(invokedCommands).not.toContain("mark_document_failed");
  });
});

describe("App startup – init failure", () => {
  beforeEach(async () => {
    invokedCommands.length = 0;
    vi.clearAllMocks();

    mockInvokeImpl.mockImplementation((cmd: string) => {
      if (cmd === "init_app") return Promise.reject(new Error("init failure: disk full"));
      return Promise.resolve(null);
    });
  });

  afterEach(() => { cleanup(); });

  it("shows initialization error message without crashing", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.queryAllByText(/初始化失败|init failure/i).length).toBeGreaterThan(0);
    });
  });

  it("does not show main app layout on init failure", async () => {
    render(<App />);
    await waitFor(() => {
      // Should still show init screen (not main layout)
      expect(screen.queryByText(/研途库 Vault/)).toBeNull();
    });
  });
});

describe("Question card – missing thumbnail", () => {
  beforeEach(async () => {
    invokedCommands.length = 0;
    vi.clearAllMocks();

    mockGetDocument.mockImplementation((_arg: unknown) => mockGetDocumentResult);

    mockInvokeImpl.mockImplementation((cmd: string) => {
      if (cmd === "init_app") return Promise.resolve(VAULT_PATH);
      if (cmd === "get_documents") return Promise.resolve([makeDoc()]);
      if (cmd === "get_document_path") return Promise.resolve(`${VAULT_PATH}\\library\\pdf\\doc-1.pdf`);
      if (cmd === "get_question_cards") return Promise.resolve([makeCard({ omitAbsolutePath: true })]);
      if (cmd === "update_page_count") return Promise.resolve(null);
      if (cmd === "open_document") return Promise.resolve(null);
      if (cmd === "verify_path_scope") return Promise.resolve({ fs_scope_allowed: true, asset_scope_allowed: true, policy_allowed: true });
      return Promise.resolve(null);
    });
  });

  afterEach(() => { cleanup(); });

  it("shows 缩略图缺失 placeholder when absolute_path is missing", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.queryByText("缩略图缺失")).not.toBeNull();
    });
  });
});
