import { describe, it, expect } from "vitest";

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

// Coordinate conversions implementation to test
function normalizeCrop(rect: Rect, rotation: number): Rect {
  const x_rot = Math.max(0, Math.min(1, rect.x));
  const y_rot = Math.max(0, Math.min(1, rect.y));
  const w_rot = Math.max(0, Math.min(1 - x_rot, rect.w));
  const h_rot = Math.max(0, Math.min(1 - y_rot, rect.h));

  let x = x_rot;
  let y = y_rot;
  let w = w_rot;
  let h = h_rot;

  if (rotation === 90) {
    x = y_rot;
    y = 1.0 - (x_rot + w_rot);
    w = h_rot;
    h = w_rot;
  } else if (rotation === 180) {
    x = 1.0 - (x_rot + w_rot);
    y = 1.0 - (y_rot + h_rot);
    w = w_rot;
    h = h_rot;
  } else if (rotation === 270) {
    x = 1.0 - (y_rot + h_rot);
    y = x_rot;
    w = h_rot;
    h = w_rot;
  }

  return {
    x: Math.max(0, Math.min(1, x)),
    y: Math.max(0, Math.min(1, y)),
    w: Math.max(0.0001, Math.min(1, w)),
    h: Math.max(0.0001, Math.min(1, h)),
  };
}

function denormalizeCrop(rect: Rect, rotation: number): Rect {
  const x_un = Math.max(0, Math.min(1, rect.x));
  const y_un = Math.max(0, Math.min(1, rect.y));
  const w_un = Math.max(0, Math.min(1 - x_un, rect.w));
  const h_un = Math.max(0, Math.min(1 - y_un, rect.h));

  let x_rot = x_un;
  let y_rot = y_un;
  let w_rot = w_un;
  let h_rot = h_un;

  if (rotation === 90) {
    x_rot = 1.0 - (y_un + h_un);
    y_rot = x_un;
    w_rot = h_un;
    h_rot = w_un;
  } else if (rotation === 180) {
    x_rot = 1.0 - (x_un + w_un);
    y_rot = 1.0 - (y_un + h_un);
    w_rot = w_un;
    h_rot = h_un;
  } else if (rotation === 270) {
    x_rot = y_un;
    y_rot = 1.0 - (x_un + w_un);
    w_rot = h_un;
    h_rot = w_un;
  }

  return {
    x: Math.max(0, Math.min(1, x_rot)),
    y: Math.max(0, Math.min(1, y_rot)),
    w: Math.max(0.0001, Math.min(1, w_rot)),
    h: Math.max(0.0001, Math.min(1, h_rot)),
  };
}

describe("Frontend Coordinate Conversions", () => {
  const original = { x: 0.1, y: 0.2, w: 0.3, h: 0.4 };
  const epsilon = 1e-7;

  const expectNear = (r1: Rect, r2: Rect) => {
    expect(Math.abs(r1.x - r2.x)).toBeLessThan(epsilon);
    expect(Math.abs(r1.y - r2.y)).toBeLessThan(epsilon);
    expect(Math.abs(r1.w - r2.w)).toBeLessThan(epsilon);
    expect(Math.abs(r1.h - r2.h)).toBeLessThan(epsilon);
  };

  it("should successfully round-trip at 0 degrees", () => {
    const normalized = normalizeCrop(original, 0);
    const denormalized = denormalizeCrop(normalized, 0);
    expectNear(original, denormalized);
  });

  it("should successfully round-trip at 90 degrees", () => {
    const normalized = normalizeCrop(original, 90);
    const denormalized = denormalizeCrop(normalized, 90);
    expectNear(original, denormalized);
  });

  it("should successfully round-trip at 180 degrees", () => {
    const normalized = normalizeCrop(original, 180);
    const denormalized = denormalizeCrop(normalized, 180);
    expectNear(original, denormalized);
  });

  it("should successfully round-trip at 270 degrees", () => {
    const normalized = normalizeCrop(original, 270);
    const denormalized = denormalizeCrop(normalized, 270);
    expectNear(original, denormalized);
  });

  it("should clamp values out of bounds to [0, 1] range", () => {
    const outOfBounds = { x: -0.5, y: 1.5, w: 2.0, h: 2.0 };
    const normalized = normalizeCrop(outOfBounds, 90);
    expect(normalized.x).toBeGreaterThanOrEqual(0);
    expect(normalized.x).toBeLessThanOrEqual(1);
    expect(normalized.y).toBeGreaterThanOrEqual(0);
    expect(normalized.y).toBeLessThanOrEqual(1);
  });
});
