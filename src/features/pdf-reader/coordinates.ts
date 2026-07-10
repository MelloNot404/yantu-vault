export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Minimum crop size in normalized units (roughly 1px at scale 1.0 on a 612-wide page) */
const MIN_NORMALIZED_DIMENSION = 1 / 4096;

export class CoordinateError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "CoordinateError";
  }
}

/**
 * Clamp a normalized rect to [0,1]. Returns null if the area would be smaller than
 * MIN_NORMALIZED_DIMENSION in either dimension (rejects degenerate selections).
 */
export function clampNormalizedRect(rect: Rect): Rect {
  const rawX = Math.min(rect.x, rect.x + rect.w);
  const rawY = Math.min(rect.y, rect.y + rect.h);
  const rawX2 = Math.max(rect.x, rect.x + rect.w);
  const rawY2 = Math.max(rect.y, rect.y + rect.h);

  const x = Math.max(0, Math.min(1, rawX));
  const y = Math.max(0, Math.min(1, rawY));
  const x2 = Math.max(0, Math.min(1, rawX2));
  const y2 = Math.max(0, Math.min(1, rawY2));

  const w = x2 - x;
  const h = y2 - y;

  if (w < MIN_NORMALIZED_DIMENSION || h < MIN_NORMALIZED_DIMENSION) {
    throw new CoordinateError(
      `Selection too small: normalized dimensions (${w.toFixed(6)}, ${h.toFixed(6)}) are below minimum ${MIN_NORMALIZED_DIMENSION}`
    );
  }

  return { x, y, w, h };
}

export interface ViewportLike {
  convertToPdfPoint: (x: number, y: number) => number[];
  convertToViewportPoint: (x: number, y: number) => number[];
  viewBox: number[];
}

function validateViewport(viewport: ViewportLike): void {
  const [vx1, vy1, vx2, vy2] = viewport.viewBox;
  if (!isFinite(vx1) || !isFinite(vy1) || !isFinite(vx2) || !isFinite(vy2)) {
    throw new CoordinateError("viewBox contains non-finite values");
  }
  const w = vx2 - vx1;
  const h = vy2 - vy1;
  if (w <= 0 || h <= 0) {
    throw new CoordinateError(
      `viewBox has non-positive dimensions: width=${w}, height=${h}`
    );
  }
}

function validateFiniteRect(rect: Rect, label: string): void {
  if (
    !isFinite(rect.x) ||
    !isFinite(rect.y) ||
    !isFinite(rect.w) ||
    !isFinite(rect.h)
  ) {
    throw new CoordinateError(`${label} contains non-finite values`);
  }
}

/**
 * Convert a viewport-space rectangle (CSS pixels, top-left origin) to a normalized
 * PDF rectangle where (0,0) is the top-left of the page content and (1,1) is the
 * bottom-right.
 *
 * Uses the real PDF.js PageViewport.convertToPdfPoint so rotation and non-zero
 * viewBox offsets are handled correctly.
 */
export function viewportRectToNormalizedPdfRect(
  viewport: ViewportLike,
  rect: Rect
): Rect {
  validateViewport(viewport);
  validateFiniteRect(rect, "viewport rect");

  // Handle reverse-drag (negative w/h) by normalising to top-left + positive dims
  const x1 = rect.w >= 0 ? rect.x : rect.x + rect.w;
  const y1 = rect.h >= 0 ? rect.y : rect.y + rect.h;
  const x2 = rect.w >= 0 ? rect.x + rect.w : rect.x;
  const y2 = rect.h >= 0 ? rect.y + rect.h : rect.y;

  const [x1_pdf, y1_pdf] = viewport.convertToPdfPoint(x1, y1);
  const [x2_pdf, y2_pdf] = viewport.convertToPdfPoint(x2, y2);

  const [vx1, vy1, vx2, vy2] = viewport.viewBox;
  const w_pdf = vx2 - vx1;
  const h_pdf = vy2 - vy1;

  // Normalise to [0,1] where y-axis is flipped (PDF origin is bottom-left)
  const xa = (x1_pdf - vx1) / w_pdf;
  const ya = (vy2 - y1_pdf) / h_pdf;
  const xb = (x2_pdf - vx1) / w_pdf;
  const yb = (vy2 - y2_pdf) / h_pdf;

  const norm: Rect = {
    x: Math.min(xa, xb),
    y: Math.min(ya, yb),
    w: Math.abs(xb - xa),
    h: Math.abs(yb - ya),
  };

  return clampNormalizedRect(norm);
}

/**
 * Convert a normalized PDF rectangle back to viewport-space coordinates.
 *
 * Uses the real PDF.js PageViewport.convertToViewportPoint so rotation and
 * non-zero viewBox offsets are handled correctly.
 */
export function normalizedPdfRectToViewportRect(
  viewport: ViewportLike,
  rect: Rect
): Rect {
  validateViewport(viewport);
  validateFiniteRect(rect, "normalized PDF rect");

  const [vx1, vy1, vx2, vy2] = viewport.viewBox;
  const w_pdf = vx2 - vx1;
  const h_pdf = vy2 - vy1;

  // Convert from normalized [0,1] back to PDF coordinates (y-axis flipped)
  const x1_pdf = rect.x * w_pdf + vx1;
  const y1_pdf = vy2 - rect.y * h_pdf;
  const x2_pdf = (rect.x + rect.w) * w_pdf + vx1;
  const y2_pdf = vy2 - (rect.y + rect.h) * h_pdf;

  const [x1_css, y1_css] = viewport.convertToViewportPoint(x1_pdf, y1_pdf);
  const [x2_css, y2_css] = viewport.convertToViewportPoint(x2_pdf, y2_pdf);

  return {
    x: Math.min(x1_css, x2_css),
    y: Math.min(y1_css, y2_css),
    w: Math.abs(x2_css - x1_css),
    h: Math.abs(y2_css - y1_css),
  };
}
