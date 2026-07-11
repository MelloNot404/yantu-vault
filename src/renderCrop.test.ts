import { describe, it, expect, beforeAll } from "vitest";
import fs from "fs";
import path from "path";
import { pathToFileURL } from "url";
import nodeCrypto from "crypto";
import canvasPkg from "canvas";

// Ensure CanvasRenderingContext2D is registered on window so path2d-polyfill executes successfully
const CanvasRenderingContext2D = (canvasPkg as any).CanvasRenderingContext2D || (canvasPkg as any).Context2d;
if (typeof window !== "undefined") {
  (window as any).CanvasRenderingContext2D = CanvasRenderingContext2D;
}
(globalThis as any).CanvasRenderingContext2D = CanvasRenderingContext2D;

// Dynamically import polyfill to run AFTER CanvasRenderingContext2D is set up
await import("../node_modules/path2d-polyfill/dist/path2d-polyfill.min.js");

// Copy registered Path2D to globalThis
if (typeof globalThis.Path2D === "undefined" && typeof window !== "undefined") {
  globalThis.Path2D = (window as any).Path2D;
}

console.log("POLYFILL RUN CHECK:", {
  globalThisPath2D: (globalThis as any).Path2D,
  windowPath2D: (globalThis as any).window?.Path2D,
});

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
const { calculateSafeCropScale, renderCrop } = await import("./features/pdf-reader/renderCrop");

// Configure worker for Node environment tests converting file path to standard file:// URL
pdfjs.GlobalWorkerOptions.workerSrc = pathToFileURL(path.resolve("node_modules/pdfjs-dist/build/pdf.worker.mjs")).href;

describe("calculateSafeCropScale limits", () => {
  const cases = [
    { w: 5000, h: 1000 },
    { w: 100, h: 100 },
    { w: 1000, h: 5000 },
    { w: 3000, h: 3000 },
    { w: 10000, h: 10000 },
  ];

  for (const c of cases) {
    it(`should safely scale crop dimensions for ${c.w}x${c.h}`, () => {
      const requestedScale = 2.0;
      const res = calculateSafeCropScale(c.w * requestedScale, c.h * requestedScale, requestedScale);

      expect(res.finalScale).toBeLessThanOrEqual(requestedScale);
      expect(res.width).toBeLessThanOrEqual(4096);
      expect(res.height).toBeLessThanOrEqual(4096);
      expect(res.width * res.height).toBeLessThanOrEqual(8388608);
      expect(res.width).toBeGreaterThanOrEqual(1);
      expect(res.height).toBeGreaterThanOrEqual(1);
    });
  }
});

describe("renderCrop visual validation with crop_test.pdf", () => {
  let cropPage: any;

  beforeAll(async () => {
    // Load crop_test PDF containing 2x2 colored quadrants
    const cropData = new Uint8Array(fs.readFileSync(path.resolve("test-fixtures/crop_test.pdf")));
    const cropDoc = await pdfjs.getDocument({ data: cropData, useSystemFonts: false }).promise;
    cropPage = await cropDoc.getPage(1);
  });

  const quadrants = [
    {
      name: "Top-Left (RED)",
      rect: { x: 0.0, y: 0.0, w: 0.5, h: 0.5 },
      checkColor: (r: number, g: number, b: number) => {
        expect(r).toBeGreaterThan(200);
        expect(g).toBeLessThan(50);
        expect(b).toBeLessThan(50);
      },
    },
    {
      name: "Top-Right (GREEN)",
      rect: { x: 0.5, y: 0.0, w: 0.5, h: 0.5 },
      checkColor: (r: number, g: number, b: number) => {
        expect(r).toBeLessThan(50);
        expect(g).toBeGreaterThan(100);
        expect(b).toBeLessThan(50);
      },
    },
    {
      name: "Bottom-Left (BLUE)",
      rect: { x: 0.0, y: 0.5, w: 0.5, h: 0.5 },
      checkColor: (r: number, g: number, b: number) => {
        expect(r).toBeLessThan(50);
        expect(g).toBeLessThan(50);
        expect(b).toBeGreaterThan(200);
      },
    },
    {
      name: "Bottom-Right (YELLOW)",
      rect: { x: 0.5, y: 0.5, w: 0.5, h: 0.5 },
      checkColor: (r: number, g: number, b: number) => {
        expect(r).toBeGreaterThan(200);
        expect(g).toBeGreaterThan(200);
        expect(b).toBeLessThan(50);
      },
    },
  ];

  for (const quad of quadrants) {
    it(`should crop ${quad.name} correctly at rotation=0`, async () => {
      const { tempCanvas } = await renderCrop(cropPage, quad.rect, 0, 1.0);
      expect(tempCanvas.width).toBe(300);
      expect(tempCanvas.height).toBe(400);

      const ctx = tempCanvas.getContext("2d")!;
      // Read pixel far from text labels
      const pixel = ctx.getImageData(20, 20, 1, 1).data;
      quad.checkColor(pixel[0], pixel[1], pixel[2]);
    });

    it(`should crop ${quad.name} correctly at rotation=90`, async () => {
      const { tempCanvas } = await renderCrop(cropPage, quad.rect, 90, 1.0);
      // width and height swap when rotation is 90
      expect(tempCanvas.width).toBe(400);
      expect(tempCanvas.height).toBe(300);

      const ctx = tempCanvas.getContext("2d")!;
      const pixel = ctx.getImageData(20, 20, 1, 1).data;
      quad.checkColor(pixel[0], pixel[1], pixel[2]);
    });

    it(`should crop ${quad.name} correctly at rotation=180`, async () => {
      const { tempCanvas } = await renderCrop(cropPage, quad.rect, 180, 1.0);
      // rotation 180 preserves width/height
      expect(tempCanvas.width).toBe(300);
      expect(tempCanvas.height).toBe(400);

      const ctx = tempCanvas.getContext("2d")!;
      // Sample from corner (10,10) — solid color region far from center text label
      const pixel = ctx.getImageData(10, 10, 1, 1).data;
      quad.checkColor(pixel[0], pixel[1], pixel[2]);
    });

    it(`should crop ${quad.name} correctly at rotation=270`, async () => {
      const { tempCanvas } = await renderCrop(cropPage, quad.rect, 270, 1.0);
      // width and height swap when rotation is 270
      expect(tempCanvas.width).toBe(400);
      expect(tempCanvas.height).toBe(300);

      const ctx = tempCanvas.getContext("2d")!;
      const pixel = ctx.getImageData(20, 20, 1, 1).data;
      quad.checkColor(pixel[0], pixel[1], pixel[2]);
    });
  }
});
