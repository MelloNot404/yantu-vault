/**
 * Real PDF.js PageViewport coordinate round-trip tests.
 *
 * Loads actual fixture PDFs so that viewport.convertToPdfPoint /
 * convertToViewportPoint come from the genuine PDF.js transform matrix,
 * not from hand-rolled mocks.
 */

import { describe, it, expect, beforeAll } from "vitest";
import fs from "fs";
import path from "path";
import { pathToFileURL } from "url";
import nodeCrypto from "crypto";

// ── Node / JSDOM polyfills ──────────────────────────────────────────────────

if (!(Map.prototype as any).getOrInsertComputed) {
  (Map.prototype as any).getOrInsertComputed = function (
    key: any,
    callbackfn: (key: any) => any
  ): any {
    if (this.has(key)) return this.get(key);
    const value = callbackfn(key);
    this.set(key, value);
    return value;
  };
}

if (!(WeakMap.prototype as any).getOrInsertComputed) {
  (WeakMap.prototype as any).getOrInsertComputed = function (
    key: any,
    callbackfn: (key: any) => any
  ): any {
    if (this.has(key)) return this.get(key);
    const value = callbackfn(key);
    this.set(key, value);
    return value;
  };
}

if (!(Uint8Array.prototype as any).toHex) {
  (Uint8Array.prototype as any).toHex = function (this: Uint8Array): string {
    return Array.from(this)
      .map((b) => b.toString(16).padStart(2, "0"))
      .join("");
  };
}

Object.defineProperty(globalThis, "crypto", {
  value: nodeCrypto.webcrypto,
  writable: true,
  configurable: true,
});

if (typeof globalThis.DOMMatrix === "undefined") {
  (globalThis as any).DOMMatrix = class DOMMatrix {
    a = 1; b = 0; c = 0; d = 1; e = 0; f = 0;
    constructor(init?: number[]) {
      if (Array.isArray(init)) {
        [this.a, this.b, this.c, this.d, this.e, this.f] = init;
      }
    }
  };
}

// ── Dynamic imports (bypass ES-module hoisting) ────────────────────────────

const pdfjs = await import("pdfjs-dist");
const {
  viewportRectToNormalizedPdfRect,
  normalizedPdfRectToViewportRect,
  CoordinateError,
} = await import("./features/pdf-reader/coordinates");

pdfjs.GlobalWorkerOptions.workerSrc = pathToFileURL(
  path.resolve("node_modules/pdfjs-dist/build/pdf.worker.mjs")
).href;

// ── Test fixture loading ───────────────────────────────────────────────────

async function loadPage(fixture: string) {
  const data = new Uint8Array(
    fs.readFileSync(path.resolve(`test-fixtures/${fixture}`))
  );
  const doc = await pdfjs.getDocument({ data, useSystemFonts: false }).promise;
  return doc.getPage(1);
}

/** Tolerance in CSS pixels for round-trip assertions */
const TOLERANCE_PX = 0.5;

describe("Real PDF.js PageViewport – coordinate round-trip", () => {
  let stdPage: any;   // standard.pdf  → viewBox [0, 0, 612, 792]
  let nzPage: any;    // non_zero_origin.pdf → viewBox [100, 100, 612, 792]

  beforeAll(async () => {
    stdPage = await loadPage("standard.pdf");
    nzPage  = await loadPage("non_zero_origin.pdf");
  });

  // ── Sanity: fixtures load correctly ─────────────────────────────────────
  it("standard.pdf page loaded and has expected viewBox [0,0,612,792]", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    expect(vp.viewBox).toEqual([0, 0, 612, 792]);
  });

  it("non_zero_origin.pdf page loaded and has expected viewBox [100,100,612,792]", () => {
    const vp = nzPage.getViewport({ scale: 1.0, rotation: 0 });
    expect(vp.viewBox).toEqual([100, 100, 612, 792]);
  });

  // ── Round-trip matrix: 4 rotations × 4 scales × 2 fixtures ──────────────
  const rotations = [0, 90, 180, 270] as const;
  const scales    = [0.5, 1.0, 1.5, 2.0] as const;

  for (const rotation of rotations) {
    for (const scale of scales) {
      it(`round-trip standard.pdf rot=${rotation} scale=${scale}`, () => {
        const vp = stdPage.getViewport({ scale, rotation });
        const { width: vW, height: vH } = vp;

        const original = { x: vW * 0.2, y: vH * 0.3, w: vW * 0.4, h: vH * 0.3 };
        const normalized = viewportRectToNormalizedPdfRect(vp, original);
        const recovered  = normalizedPdfRectToViewportRect(vp, normalized);

        expect(Math.abs(recovered.x - original.x)).toBeLessThanOrEqual(TOLERANCE_PX);
        expect(Math.abs(recovered.y - original.y)).toBeLessThanOrEqual(TOLERANCE_PX);
        expect(Math.abs(recovered.w - original.w)).toBeLessThanOrEqual(TOLERANCE_PX);
        expect(Math.abs(recovered.h - original.h)).toBeLessThanOrEqual(TOLERANCE_PX);
      });

      it(`round-trip non_zero_origin.pdf rot=${rotation} scale=${scale}`, () => {
        const vp = nzPage.getViewport({ scale, rotation });
        const { width: vW, height: vH } = vp;

        const original = { x: vW * 0.2, y: vH * 0.3, w: vW * 0.4, h: vH * 0.3 };
        const normalized = viewportRectToNormalizedPdfRect(vp, original);
        const recovered  = normalizedPdfRectToViewportRect(vp, normalized);

        expect(Math.abs(recovered.x - original.x)).toBeLessThanOrEqual(TOLERANCE_PX);
        expect(Math.abs(recovered.y - original.y)).toBeLessThanOrEqual(TOLERANCE_PX);
        expect(Math.abs(recovered.w - original.w)).toBeLessThanOrEqual(TOLERANCE_PX);
        expect(Math.abs(recovered.h - original.h)).toBeLessThanOrEqual(TOLERANCE_PX);
      });
    }
  }

  // ── Drag directions ──────────────────────────────────────────────────────
  it("left-to-right drag: positive w/h normalizes correctly", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    const rect = { x: 100, y: 100, w: 200, h: 150 };
    const norm = viewportRectToNormalizedPdfRect(vp, rect);
    expect(norm.w).toBeGreaterThan(0);
    expect(norm.h).toBeGreaterThan(0);
    const recovered = normalizedPdfRectToViewportRect(vp, norm);
    expect(Math.abs(recovered.x - 100)).toBeLessThanOrEqual(TOLERANCE_PX);
    expect(Math.abs(recovered.y - 100)).toBeLessThanOrEqual(TOLERANCE_PX);
    expect(Math.abs(recovered.w - 200)).toBeLessThanOrEqual(TOLERANCE_PX);
    expect(Math.abs(recovered.h - 150)).toBeLessThanOrEqual(TOLERANCE_PX);
  });

  it("right-to-left drag: negative w normalizes to equivalent positive rect", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    // Equivalent to selecting from (300,250) to (100,100)
    const reverseRect = { x: 300, y: 250, w: -200, h: -150 };
    const forwardRect = { x: 100, y: 100, w:  200, h:  150 };

    const normReverse = viewportRectToNormalizedPdfRect(vp, reverseRect);
    const normForward = viewportRectToNormalizedPdfRect(vp, forwardRect);

    expect(Math.abs(normReverse.x - normForward.x)).toBeLessThan(0.001);
    expect(Math.abs(normReverse.y - normForward.y)).toBeLessThan(0.001);
    expect(Math.abs(normReverse.w - normForward.w)).toBeLessThan(0.001);
    expect(Math.abs(normReverse.h - normForward.h)).toBeLessThan(0.001);
  });

  // ── Rotation: width/height swap at 90°/270° ──────────────────────────────
  it("rotation 90°: viewport width/height are swapped vs rotation 0°", () => {
    const vp0  = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    const vp90 = stdPage.getViewport({ scale: 1.0, rotation: 90 });
    // At 90 degrees the logical width and height are swapped
    expect(Math.abs(vp0.width  - vp90.height)).toBeLessThan(1);
    expect(Math.abs(vp0.height - vp90.width )).toBeLessThan(1);
  });

  it("rotation 90° round-trip on standard.pdf is within tolerance", () => {
    const vp = stdPage.getViewport({ scale: 1.5, rotation: 90 });
    const { width: vW, height: vH } = vp;
    const rect = { x: vW * 0.1, y: vH * 0.1, w: vW * 0.5, h: vH * 0.5 };
    const recovered = normalizedPdfRectToViewportRect(
      vp,
      viewportRectToNormalizedPdfRect(vp, rect)
    );
    expect(Math.abs(recovered.x - rect.x)).toBeLessThanOrEqual(TOLERANCE_PX);
    expect(Math.abs(recovered.y - rect.y)).toBeLessThanOrEqual(TOLERANCE_PX);
    expect(Math.abs(recovered.w - rect.w)).toBeLessThanOrEqual(TOLERANCE_PX);
    expect(Math.abs(recovered.h - rect.h)).toBeLessThanOrEqual(TOLERANCE_PX);
  });

  // ── Boundary clamping ────────────────────────────────────────────────────
  it("out-of-bounds rect is clamped to full page [0,0,1,1]", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    const norm = viewportRectToNormalizedPdfRect(vp, { x: -50, y: -50, w: 800, h: 1000 });
    expect(norm.x).toBeCloseTo(0, 5);
    expect(norm.y).toBeCloseTo(0, 5);
    expect(norm.w).toBeCloseTo(1, 3);
    expect(norm.h).toBeCloseTo(1, 3);
  });

  it("top-edge only selection (thin horizontal strip)", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    const rect = { x: 0, y: 0, w: 612, h: 10 };
    const norm = viewportRectToNormalizedPdfRect(vp, rect);
    expect(norm.y).toBeCloseTo(0, 3);
    expect(norm.w).toBeCloseTo(1, 3);
  });

  it("bottom-edge only selection (thin horizontal strip)", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    const { height } = vp;
    const rect = { x: 0, y: height - 10, w: 612, h: 10 };
    const norm = viewportRectToNormalizedPdfRect(vp, rect);
    expect(norm.y + norm.h).toBeCloseTo(1, 2);
  });

  it("left-edge only selection (thin vertical strip)", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    const rect = { x: 0, y: 0, w: 10, h: 792 };
    const norm = viewportRectToNormalizedPdfRect(vp, rect);
    expect(norm.x).toBeCloseTo(0, 3);
  });

  it("right-edge only selection (thin vertical strip)", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    const { width } = vp;
    const rect = { x: width - 10, y: 0, w: 10, h: 792 };
    const norm = viewportRectToNormalizedPdfRect(vp, rect);
    expect(norm.x + norm.w).toBeCloseTo(1, 2);
  });

  it("partially out-of-bounds rect is clamped", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    // Starts in-bounds, ends beyond page
    const rect = { x: 400, y: 400, w: 400, h: 600 };
    const norm = viewportRectToNormalizedPdfRect(vp, rect);
    expect(norm.x).toBeGreaterThanOrEqual(0);
    expect(norm.y).toBeGreaterThanOrEqual(0);
    expect(norm.x + norm.w).toBeLessThanOrEqual(1.001);
    expect(norm.y + norm.h).toBeLessThanOrEqual(1.001);
  });

  // ── Tiny selection rejection ──────────────────────────────────────────────
  it("extremely small selection (0.1 × 0.1 px) throws CoordinateError", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    expect(() =>
      viewportRectToNormalizedPdfRect(vp, { x: 100, y: 100, w: 0.1, h: 0.1 })
    ).toThrow(CoordinateError);
  });

  it("zero-size selection throws CoordinateError", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    expect(() =>
      viewportRectToNormalizedPdfRect(vp, { x: 100, y: 100, w: 0, h: 0 })
    ).toThrow(CoordinateError);
  });

  it("tiny but valid selection (5px square) should not throw", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    // 5px at scale 1.0 on 612px → normalized ~0.008, well above MIN
    expect(() =>
      viewportRectToNormalizedPdfRect(vp, { x: 100, y: 100, w: 5, h: 5 })
    ).not.toThrow();
  });

  // ── Non-finite input rejection ────────────────────────────────────────────
  it("NaN in rect throws CoordinateError", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    expect(() =>
      viewportRectToNormalizedPdfRect(vp, { x: NaN, y: 0, w: 100, h: 100 })
    ).toThrow(CoordinateError);
  });

  it("Infinity in rect throws CoordinateError", () => {
    const vp = stdPage.getViewport({ scale: 1.0, rotation: 0 });
    expect(() =>
      viewportRectToNormalizedPdfRect(vp, { x: 0, y: 0, w: Infinity, h: 100 })
    ).toThrow(CoordinateError);
  });

  // ── Non-zero viewBox specific assertions ─────────────────────────────────
  it("non-zero viewBox: center selection maps to ~[0.5,0.5] normalized", () => {
    // At rotation=0 scale=1.0, the non-zero viewBox fixture exposes
    // PDF.js viewBox [100,100,612,792], i.e. non-zero lower-left origin.
    const vp = nzPage.getViewport({ scale: 1.0, rotation: 0 });
    const { width: vW, height: vH } = vp;
    // Centre point
    const rect = { x: vW * 0.45, y: vH * 0.45, w: vW * 0.1, h: vH * 0.1 };
    const norm = viewportRectToNormalizedPdfRect(vp, rect);
    expect(norm.x).toBeGreaterThan(0.3);
    expect(norm.y).toBeGreaterThan(0.3);
    expect(norm.x + norm.w).toBeLessThan(0.7);
    expect(norm.y + norm.h).toBeLessThan(0.7);
  });

  it("non-zero viewBox rot=90 round-trip", () => {
    const vp = nzPage.getViewport({ scale: 1.0, rotation: 90 });
    const { width: vW, height: vH } = vp;
    const rect = { x: vW * 0.2, y: vH * 0.2, w: vW * 0.4, h: vH * 0.4 };
    const recovered = normalizedPdfRectToViewportRect(
      vp,
      viewportRectToNormalizedPdfRect(vp, rect)
    );
    expect(Math.abs(recovered.x - rect.x)).toBeLessThanOrEqual(TOLERANCE_PX);
    expect(Math.abs(recovered.y - rect.y)).toBeLessThanOrEqual(TOLERANCE_PX);
    expect(Math.abs(recovered.w - rect.w)).toBeLessThanOrEqual(TOLERANCE_PX);
    expect(Math.abs(recovered.h - rect.h)).toBeLessThanOrEqual(TOLERANCE_PX);
  });
});
