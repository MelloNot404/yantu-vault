import { describe, it, expect } from "vitest";
import { viewportRectToNormalizedPdfRect, normalizedPdfRectToViewportRect } from "./features/pdf-reader/coordinates";

function createMockViewport(w: number, h: number, scale: number, rotation: number) {
  return {
    viewBox: [0, 0, w, h],
    convertToPdfPoint(x_css: number, y_css: number): [number, number] {
      if (rotation === 0) {
        return [x_css / scale, h - y_css / scale];
      } else if (rotation === 90) {
        return [y_css / scale, x_css / scale];
      } else if (rotation === 180) {
        return [w - x_css / scale, y_css / scale];
      } else if (rotation === 270) {
        return [w - y_css / scale, h - x_css / scale];
      }
      return [0, 0];
    },
    convertToViewportPoint(x_pdf: number, y_pdf: number): [number, number] {
      if (rotation === 0) {
        return [x_pdf * scale, (h - y_pdf) * scale];
      } else if (rotation === 90) {
        return [y_pdf * scale, x_pdf * scale];
      } else if (rotation === 180) {
        return [(w - x_pdf) * scale, y_pdf * scale];
      } else if (rotation === 270) {
        return [(h - y_pdf) * scale, (w - x_pdf) * scale];
      }
      return [0, 0];
    }
  };
}

describe("Frontend Coordinate Conversions using Production Functions", () => {
  const original = { x: 50, y: 100, w: 200, h: 150 }; // CSS coordinates
  const scale = 1.5;
  const w_pdf = 612;
  const h_pdf = 792;

  const expectNear = (r1: { x: number; y: number; w: number; h: number }, r2: { x: number; y: number; w: number; h: number }) => {
    expect(Math.abs(r1.x - r2.x)).toBeLessThan(0.5);
    expect(Math.abs(r1.y - r2.y)).toBeLessThan(0.5);
    expect(Math.abs(r1.w - r2.w)).toBeLessThan(0.5);
    expect(Math.abs(r1.h - r2.h)).toBeLessThan(0.5);
  };

  it("should successfully round-trip at 0 degrees", () => {
    const viewport = createMockViewport(w_pdf, h_pdf, scale, 0);
    const normalized = viewportRectToNormalizedPdfRect(viewport, original);
    const recovered = normalizedPdfRectToViewportRect(viewport, normalized);
    expectNear(original, recovered);
  });

  it("should successfully round-trip at 90 degrees", () => {
    const viewport = createMockViewport(w_pdf, h_pdf, scale, 90);
    const normalized = viewportRectToNormalizedPdfRect(viewport, original);
    const recovered = normalizedPdfRectToViewportRect(viewport, normalized);
    expectNear(original, recovered);
  });

  it("should successfully round-trip at 180 degrees", () => {
    const viewport = createMockViewport(w_pdf, h_pdf, scale, 180);
    const normalized = viewportRectToNormalizedPdfRect(viewport, original);
    const recovered = normalizedPdfRectToViewportRect(viewport, normalized);
    expectNear(original, recovered);
  });

  it("should successfully round-trip at 270 degrees", () => {
    const viewport = createMockViewport(w_pdf, h_pdf, scale, 270);
    const normalized = viewportRectToNormalizedPdfRect(viewport, original);
    const recovered = normalizedPdfRectToViewportRect(viewport, normalized);
    expectNear(original, recovered);
  });
});
