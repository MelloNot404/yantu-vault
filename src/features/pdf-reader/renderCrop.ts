import { normalizedPdfRectToViewportRect } from "./coordinates";

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface ScaleResult {
  finalScale: number;
  width: number;
  height: number;
}

export function calculateSafeCropScale(
  targetW: number,
  targetH: number,
  requestedScale: number
): ScaleResult {
  const MAX_WIDTH = 4096;
  const MAX_HEIGHT = 4096;
  const MAX_PIXELS = 8388608;

  const sideFactor = Math.min(1, MAX_WIDTH / targetW, MAX_HEIGHT / targetH);
  const pixelFactor = Math.min(1, Math.sqrt(MAX_PIXELS / (targetW * targetH)));
  const factor = Math.min(sideFactor, pixelFactor);
  const finalScale = requestedScale * factor;

  const finalW = Math.max(1, Math.round(targetW * factor));
  const finalH = Math.max(1, Math.round(targetH * factor));

  return {
    finalScale,
    width: finalW,
    height: finalH,
  };
}

export async function renderCrop(
  page: any,
  normCoords: Rect,
  rotation: number,
  requestedScale: number = 2.0
) {
  // 1. Get viewport at requested scale & rotation
  const userViewport = page.getViewport({ scale: requestedScale, rotation });
  const cropViewportRect = normalizedPdfRectToViewportRect(userViewport, normCoords);

  const targetW = cropViewportRect.w;
  const targetH = cropViewportRect.h;

  // 2. Adjust scale if it exceeds bounds
  const safeScale = calculateSafeCropScale(targetW, targetH, requestedScale);

  // 3. Obtain final viewport at safe scale
  const scaledViewport = page.getViewport({ scale: safeScale.finalScale, rotation });

  const finalW = safeScale.width;
  const finalH = safeScale.height;

  // Assertions
  const MAX_WIDTH = 4096;
  const MAX_HEIGHT = 4096;
  const MAX_PIXELS = 8388608;
  if (finalW > MAX_WIDTH || finalH > MAX_HEIGHT || (finalW * finalH) > MAX_PIXELS || finalW < 1 || finalH < 1) {
    throw new Error("高清裁剪 Canvas 尺寸超出安全像素限制范围");
  }

  // Create temporary canvas
  const tempCanvas = document.createElement("canvas");
  tempCanvas.width = finalW;
  tempCanvas.height = finalH;
  const tempContext = tempCanvas.getContext("2d");
  if (!tempContext) throw new Error("无法获取2D画布上下文");

  // Transform matrix to render only the cropped region on canvas
  const [vx1, vy1, vx2, vy2] = page.view;
  const w_pdf = vx2 - vx1;
  const h_pdf = vy2 - vy1;
  const x1_pdf = normCoords.x * w_pdf + vx1;
  const y1_pdf = vy2 - normCoords.y * h_pdf;
  const x2_pdf = (normCoords.x + normCoords.w) * w_pdf + vx1;
  const y2_pdf = vy2 - (normCoords.y + normCoords.h) * h_pdf;

  const [x1_v, y1_v] = scaledViewport.convertToViewportPoint(x1_pdf, y1_pdf);
  const [x2_v, y2_v] = scaledViewport.convertToViewportPoint(x2_pdf, y2_pdf);
  const min_x_v = Math.min(x1_v, x2_v);
  const min_y_v = Math.min(y1_v, y2_v);

  const transformMatrix = [
    safeScale.finalScale,
    0,
    0,
    safeScale.finalScale,
    -min_x_v,
    -min_y_v
  ];

  await page.render({
    canvasContext: tempContext,
    viewport: page.getViewport({ scale: 1.0, rotation }),
    transform: transformMatrix,
    canvas: tempCanvas,
  }).promise;

  return { tempCanvas, targetW: finalW, targetH: finalH };
}
