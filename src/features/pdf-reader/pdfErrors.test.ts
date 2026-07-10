import { describe, it, expect } from "vitest";
import { classifyPdfLoadError, getPdfLoadErrorMessage } from "./pdfErrors";

// ---------------------------------------------------------------------------
// classifyPdfLoadError
// ---------------------------------------------------------------------------

describe("classifyPdfLoadError", () => {
  // --- missing ---
  it('classifies "Not found" as missing', () => {
    expect(classifyPdfLoadError(new Error("Not found: foo.pdf"))).toBe("missing");
  });
  it("classifies 404 string as missing", () => {
    expect(classifyPdfLoadError("404")).toBe("missing");
  });
  it("classifies os error 2 as missing", () => {
    expect(classifyPdfLoadError(new Error("os error 2"))).toBe("missing");
  });
  it("classifies 文件不存在 as missing", () => {
    expect(classifyPdfLoadError("文件不存在")).toBe("missing");
  });

  // --- password_required ---
  it('classifies "password" error as password_required', () => {
    expect(classifyPdfLoadError(new Error("password required"))).toBe("password_required");
  });
  it("classifies PasswordException string as password_required", () => {
    expect(classifyPdfLoadError("PasswordException")).toBe("password_required");
  });
  it("classifies encrypted as password_required", () => {
    expect(classifyPdfLoadError(new Error("This file is encrypted"))).toBe("password_required");
  });
  it("classifies 密码 as password_required", () => {
    expect(classifyPdfLoadError("密码错误")).toBe("password_required");
  });

  // --- invalid ---
  it('classifies "Invalid PDF" as invalid', () => {
    expect(classifyPdfLoadError(new Error("Invalid PDF structure"))).toBe("invalid");
  });
  it("classifies bad xref as invalid", () => {
    expect(classifyPdfLoadError(new Error("bad xref entry"))).toBe("invalid");
  });
  it("classifies corrupt as invalid", () => {
    expect(classifyPdfLoadError("corrupt file header")).toBe("invalid");
  });

  // --- worker_error ---
  it("classifies worker error as worker_error", () => {
    expect(classifyPdfLoadError(new Error("Setting up fake worker failed"))).toBe("worker_error");
  });
  it("classifies pdf.worker string as worker_error", () => {
    expect(classifyPdfLoadError("could not load worker")).toBe("worker_error");
  });

  // --- temporary ---
  it("classifies network error as temporary", () => {
    expect(classifyPdfLoadError(new Error("network error"))).toBe("temporary");
  });
  it("classifies fetch as temporary", () => {
    expect(classifyPdfLoadError("fetch failed")).toBe("temporary");
  });
  it("classifies timeout as temporary", () => {
    expect(classifyPdfLoadError(new Error("timeout exceeded"))).toBe("temporary");
  });
  it("classifies aborted as temporary", () => {
    expect(classifyPdfLoadError(new Error("aborted"))).toBe("temporary");
  });

  // --- unknown ---
  it("classifies unknown error object as unknown", () => {
    expect(classifyPdfLoadError(new Error("something very weird"))).toBe("unknown");
  });
  it("classifies null as unknown", () => {
    expect(classifyPdfLoadError(null)).toBe("unknown");
  });
  it("classifies empty string as unknown", () => {
    expect(classifyPdfLoadError("")).toBe("unknown");
  });
  it("classifies arbitrary object as unknown", () => {
    expect(classifyPdfLoadError({ code: 999, detail: "wat" })).toBe("unknown");
  });

  // --- no auto-delete side-effects are possible in pure functions ---
  it("password error does not return missing (no file deletion logic)", () => {
    const kind = classifyPdfLoadError(new Error("PasswordException: No password given"));
    expect(kind).toBe("password_required");
    expect(kind).not.toBe("missing");
  });
  it("worker error does not return missing (no file deletion logic)", () => {
    const kind = classifyPdfLoadError(new Error("Setting up fake worker failed"));
    expect(kind).toBe("worker_error");
    expect(kind).not.toBe("missing");
  });
});

// ---------------------------------------------------------------------------
// getPdfLoadErrorMessage
// ---------------------------------------------------------------------------

describe("getPdfLoadErrorMessage", () => {
  it("returns a non-empty string for each kind", () => {
    const kinds = [
      "missing",
      "password_required",
      "invalid",
      "worker_error",
      "temporary",
      "unknown",
    ] as const;
    for (const k of kinds) {
      const msg = getPdfLoadErrorMessage(k);
      expect(typeof msg).toBe("string");
      expect(msg.length).toBeGreaterThan(0);
    }
  });

  it("password message mentions 暂不支持打开", () => {
    expect(getPdfLoadErrorMessage("password_required")).toContain("暂不支持打开");
  });

  it("missing message mentions 记录已保留", () => {
    expect(getPdfLoadErrorMessage("missing")).toContain("记录已保留");
  });

  it("worker_error message mentions 重新加载", () => {
    expect(getPdfLoadErrorMessage("worker_error")).toContain("重新加载");
  });
});
