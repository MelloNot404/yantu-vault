export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export function clampNormalizedRect(rect: Rect): Rect {
  const x = Math.max(0, Math.min(1, rect.x));
  const y = Math.max(0, Math.min(1, rect.y));
  const w = Math.max(0.0001, Math.min(1 - x, rect.w));
  const h = Math.max(0.0001, Math.min(1 - y, rect.h));
  return { x, y, w, h };
}

export interface ViewportLike {
  convertToPdfPoint: (x: number, y: number) => number[];
  convertToViewportPoint: (x: number, y: number) => number[];
  viewBox: number[];
}

export function viewportRectToNormalizedPdfRect(
  viewport: ViewportLike,
  rect: Rect
): Rect {
  const [x1_pdf, y1_pdf] = viewport.convertToPdfPoint(rect.x, rect.y);
  const [x2_pdf, y2_pdf] = viewport.convertToPdfPoint(rect.x + rect.w, rect.y + rect.h);

  const [vx1, vy1, vx2, vy2] = viewport.viewBox;
  const w_pdf = vx2 - vx1;
  const h_pdf = vy2 - vy1;

  const x1_norm = (x1_pdf - vx1) / w_pdf;
  const y1_norm = (vy2 - y1_pdf) / h_pdf;
  const x2_norm = (x2_pdf - vx1) / w_pdf;
  const y2_norm = (vy2 - y2_pdf) / h_pdf;

  const norm = {
    x: Math.min(x1_norm, x2_norm),
    y: Math.min(y1_norm, y2_norm),
    w: Math.abs(x2_norm - x1_norm),
    h: Math.abs(y2_norm - y1_norm),
  };

  return clampNormalizedRect(norm);
}

export function normalizedPdfRectToViewportRect(
  viewport: ViewportLike,
  rect: Rect
): Rect {
  const [vx1, vy1, vx2, vy2] = viewport.viewBox;
  const w_pdf = vx2 - vx1;
  const h_pdf = vy2 - vy1;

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
