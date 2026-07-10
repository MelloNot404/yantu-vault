export type PdfLoadErrorKind =
  | "missing"
  | "password_required"
  | "invalid"
  | "worker_error"
  | "temporary"
  | "unknown";

const stringifyError = (error: unknown): string => {
  if (!error) return "";
  if (typeof error === "string") return error;
  if (error instanceof Error) return `${error.name}: ${error.message}`;
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
};

export const classifyPdfLoadError = (error: unknown): PdfLoadErrorKind => {
  const text = stringifyError(error).toLowerCase();

  if (
    text.includes("not found") ||
    text.includes("no such file") ||
    text.includes("系统找不到指定") ||
    text.includes("文件不存在") ||
    text.includes("os error 2") ||
    text.includes("404")
  ) {
    return "missing";
  }

  if (
    text.includes("password") ||
    text.includes("encrypted") ||
    text.includes("needpassword") ||
    text.includes("incorrectpassword") ||
    text.includes("口令") ||
    text.includes("密码")
  ) {
    return "password_required";
  }

  if (
    text.includes("invalid pdf") ||
    text.includes("invalidpdf") ||
    text.includes("bad xref") ||
    text.includes("format error") ||
    text.includes("corrupt") ||
    text.includes("损坏") ||
    text.includes("不是有效")
  ) {
    return "invalid";
  }

  if (
    text.includes("worker") ||
    text.includes("fake worker") ||
    text.includes("setting up fake worker failed")
  ) {
    return "worker_error";
  }

  if (
    text.includes("network") ||
    text.includes("fetch") ||
    text.includes("timeout") ||
    text.includes("temporar") ||
    text.includes("aborted")
  ) {
    return "temporary";
  }

  return "unknown";
};

export const getPdfLoadErrorMessage = (kind: PdfLoadErrorKind): string => {
  switch (kind) {
    case "missing":
      return "PDF 文件缺失：记录已保留，请检查原文件或重新导入。";
    case "password_required":
      return "该 PDF 受密码保护，当前版本暂不支持打开。";
    case "invalid":
      return "PDF 文件无效或已损坏：记录已保留，请更换文件后重新导入。";
    case "worker_error":
      return "PDF 渲染组件加载失败：请尝试重新加载。";
    case "temporary":
      return "PDF 临时加载失败：请稍后重试。";
    case "unknown":
    default:
      return "PDF 加载失败：记录已保留，请重试或重新导入。";
  }
};
