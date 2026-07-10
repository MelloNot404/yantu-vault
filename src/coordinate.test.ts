import { describe, it, expect, beforeAll } from "vitest";
import fs from "fs";
import path from "path";
import { pathToFileURL } from "url";
import nodeCrypto from "crypto";

// Polyfill standard Map/WeakMap getOrInsertComputed methods for Node.js runtime environments
if (!Map.prototype.getOrInsertComputed) {
  Map.prototype.getOrInsertComputed = function (key: any, callbackfn: (key: any) => any): any {
    if (this.has(key)) {
      return this.get(key);
    }
    const value = callbackfn(key);
    this.set(key, value);
    return value;
  };
}

if (!WeakMap.prototype.getOrInsertComputed) {
  WeakMap.prototype.getOrInsertComputed = function (key: any, callbackfn: (key: any) => any): any {
    if (this.has(key)) {
      return this.get(key);
    }
    const value = callbackfn(key);
    this.set(key, value);
    return value;
  };
}

// Polyfill standard Uint8Array.prototype.toHex for Node.js runtime environments
if (!Uint8Array.prototype.toHex) {
  Uint8Array.prototype.toHex = function (this: Uint8Array): string {
    return Array.from(this)
      .map((b) => b.toString(16).padStart(2, "0"))
      .join("");
  };
}

// Overwrite read-only globalThis.crypto property in JSDOM environment
Object.defineProperty(globalThis, "crypto", {
  value: nodeCrypto.webcrypto,
  writable: true,
  configurable: true,
});

// DOMMatrix shim for Node.js/JSDOM test environment to prevent ES module hoisting issues
if (typeof globalThis.DOMMatrix === "undefined") {
  globalThis.DOMMatrix = class DOMMatrix {
    a = 1; b = 0; c = 0; d = 1; e = 0; f = 0;
    constructor(init?: number[]) {
      if (Array.isArray(init)) {
        this.a = init[0]; this.b = init[1]; this.c = init[2]; this.d = init[3]; this.e = init[4]; this.f = init[5];
      }
    }
  } as any;
}

// Dynamically import libraries to bypass compile-time ES import hoisting
const pdfjs = await import("pdfjs-dist");
const { viewportRectToNormalizedPdfRect, normalizedPdfRectToViewportRect } = await import("./features/pdf-reader/coordinates");

// Configure worker for Node environment tests converting file path to standard file:// URL
pdfjs.GlobalWorkerOptions.workerSrc = pathToFileURL(path.resolve("node_modules/pdfjs-dist/build/pdf.worker.mjs")).href;

describe("Frontend Coordinate Conversions with Real PDF.js PageViewport from Fixtures", () => {
  let standardPage: any;
  let nonZeroPage: any;

  beforeAll(async () => {
    // Load standard PDF
    const stdData = new Uint8Array(fs.readFileSync(path.resolve("test-fixtures/standard.pdf")));
    const stdDoc = await pdfjs.getDocument({ data: stdData, useSystemFonts: false }).promise;
    standardPage = await stdDoc.getPage(1);

    // Load non-zero origin PDF
    const nzData = new Uint8Array(fs.readFileSync(path.resolve("test-fixtures/non_zero_origin.pdf")));
    const nzDoc = await pdfjs.getDocument({ data: nzData, useSystemFonts: false }).promise;
    nonZeroPage = await nzDoc.getPage(1);
  });

  const rotations = [0, 90, 180, 270];
  const scales = [0.5, 1.0, 1.5, 2.0];

  it("should verify PageViewports loaded from real PDFs", () => {
    expect(standardPage).toBeDefined();
    expect(nonZeroPage).toBeDefined();
  });

  // Test matrix of combinations
  for (const rotation of rotations) {
    for (const scale of scales) {
      it(`should round-trip correctly for Standard PDF at rotation=${rotation}, scale=${scale}`, () => {
        const viewport = standardPage.getViewport({ scale, rotation });
        
        expect(viewport.scale).toBe(scale);
        expect(viewport.rotation).toBe(rotation);
        expect(viewport.viewBox).toEqual([0, 0, 612, 792]);

        const vWidth = viewport.width;
        const vHeight = viewport.height;

        const originalRect = {
          x: vWidth * 0.2,
          y: vHeight * 0.3,
          w: vWidth * 0.4,
          h: vHeight * 0.3,
        };

        // Viewport -> Normalized PDF
        const normalized = viewportRectToNormalizedPdfRect(viewport, originalRect);

        // Normalized PDF -> Viewport
        const recovered = normalizedPdfRectToViewportRect(viewport, normalized);

        // Assert error margin <= 0.5px
        expect(Math.abs(recovered.x - originalRect.x)).toBeLessThanOrEqual(0.5);
        expect(Math.abs(recovered.y - originalRect.y)).toBeLessThanOrEqual(0.5);
        expect(Math.abs(recovered.w - originalRect.w)).toBeLessThanOrEqual(0.5);
        expect(Math.abs(recovered.h - originalRect.h)).toBeLessThanOrEqual(0.5);
      });

      it(`should round-trip correctly for Non-Zero Origin PDF at rotation=${rotation}, scale=${scale}`, () => {
        const viewport = nonZeroPage.getViewport({ scale, rotation });

        expect(viewport.scale).toBe(scale);
        expect(viewport.rotation).toBe(rotation);
        expect(viewport.viewBox).toEqual([100, 100, 612, 792]);

        const vWidth = viewport.width;
        const vHeight = viewport.height;

        const originalRect = {
          x: vWidth * 0.2,
          y: vHeight * 0.3,
          w: vWidth * 0.4,
          h: vHeight * 0.3,
        };

        const normalized = viewportRectToNormalizedPdfRect(viewport, originalRect);
        const recovered = normalizedPdfRectToViewportRect(viewport, normalized);

        expect(Math.abs(recovered.x - originalRect.x)).toBeLessThanOrEqual(0.5);
        expect(Math.abs(recovered.y - originalRect.y)).toBeLessThanOrEqual(0.5);
        expect(Math.abs(recovered.w - originalRect.w)).toBeLessThanOrEqual(0.5);
        expect(Math.abs(recovered.h - originalRect.h)).toBeLessThanOrEqual(0.5);
      });
    }
  }

  it("should handle page boundaries and out of bounds clamping", () => {
    const viewport = standardPage.getViewport({ scale: 1.0, rotation: 0 });
    const outOfBoundsRect = {
      x: -50,
      y: -50,
      w: 800,
      h: 1000,
    };

    const normalized = viewportRectToNormalizedPdfRect(viewport, outOfBoundsRect);
    expect(normalized.x).toBe(0);
    expect(normalized.y).toBe(0);
    expect(normalized.w).toBe(1);
    expect(normalized.h).toBe(1);
  });

  it("should handle right-to-left / bottom-to-top drag rectangles gracefully", () => {
    const viewport = standardPage.getViewport({ scale: 1.0, rotation: 0 });
    const reverseRect = {
      x: 300,
      y: 400,
      w: -100,
      h: -150,
    };

    const normalized = viewportRectToNormalizedPdfRect(viewport, reverseRect);
    expect(normalized.x).toBeCloseTo(200 / 612, 5);
    expect(normalized.y).toBeCloseTo(250 / 792, 5);
    expect(normalized.w).toBeCloseTo(100 / 612, 5);
    expect(normalized.h).toBeCloseTo(150 / 792, 5);
  });
});
