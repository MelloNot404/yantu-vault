// Bounding box: [x, y, width, height]
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Normalizes crop selection from the rotated viewport space to the unrotated page space.
/// Coordinate boundaries are strictly clamped between 0.0 and 1.0.
pub fn normalize_crop(rect: Rect, rotation: i32) -> Rect {
    let x_rot = rect.x.clamp(0.0, 1.0);
    let y_rot = rect.y.clamp(0.0, 1.0);
    let w_rot = rect.w.clamp(0.0, 1.0 - x_rot);
    let h_rot = rect.h.clamp(0.0, 1.0 - y_rot);

    let (x, y, w, h) = match rotation {
        90 => (y_rot, 1.0 - (x_rot + w_rot), h_rot, w_rot),
        180 => (1.0 - (x_rot + w_rot), 1.0 - (y_rot + h_rot), w_rot, h_rot),
        270 => (1.0 - (y_rot + h_rot), x_rot, h_rot, w_rot),
        _ => (x_rot, y_rot, w_rot, h_rot), // 0 or fallback
    };

    // Double clamp outputs to ensure exact boundaries
    Rect {
        x: x.clamp(0.0, 1.0),
        y: y.clamp(0.0, 1.0),
        w: w.clamp(0.0001, 1.0),
        h: h.clamp(0.0001, 1.0),
    }
}

/// Denormalizes crop selection from the unrotated page space back to the rotated viewport space.
pub fn denormalize_crop(rect: Rect, rotation: i32) -> Rect {
    let x_un = rect.x.clamp(0.0, 1.0);
    let y_un = rect.y.clamp(0.0, 1.0);
    let w_un = rect.w.clamp(0.0, 1.0 - x_un);
    let h_un = rect.h.clamp(0.0, 1.0 - y_un);

    let (x_rot, y_rot, w_rot, h_rot) = match rotation {
        90 => (1.0 - (y_un + h_un), x_un, h_un, w_un),
        180 => (1.0 - (x_un + w_un), 1.0 - (y_un + h_un), w_un, h_un),
        270 => (y_un, 1.0 - (x_un + w_un), h_un, w_un),
        _ => (x_un, y_un, w_un, h_un),
    };

    Rect {
        x: x_rot.clamp(0.0, 1.0),
        y: y_rot.clamp(0.0, 1.0),
        w: w_rot.clamp(0.0001, 1.0),
        h: h_rot.clamp(0.0001, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-9;

    fn assert_rect_approx(r1: Rect, r2: Rect) {
        assert!(
            (r1.x - r2.x).abs() < EPSILON,
            "x mismatch: {:?} vs {:?}",
            r1,
            r2
        );
        assert!(
            (r1.y - r2.y).abs() < EPSILON,
            "y mismatch: {:?} vs {:?}",
            r1,
            r2
        );
        assert!(
            (r1.w - r2.w).abs() < EPSILON,
            "w mismatch: {:?} vs {:?}",
            r1,
            r2
        );
        assert!(
            (r1.h - r2.h).abs() < EPSILON,
            "h mismatch: {:?} vs {:?}",
            r1,
            r2
        );
    }

    #[test]
    fn test_round_trip_rotation_0() {
        let original_rotated = Rect {
            x: 0.1,
            y: 0.2,
            w: 0.3,
            h: 0.4,
        };
        let normalized = normalize_crop(original_rotated, 0);
        let back_to_rotated = denormalize_crop(normalized, 0);
        assert_rect_approx(original_rotated, back_to_rotated);
    }

    #[test]
    fn test_round_trip_rotation_90() {
        let original_rotated = Rect {
            x: 0.1,
            y: 0.2,
            w: 0.3,
            h: 0.4,
        };
        let normalized = normalize_crop(original_rotated, 90);
        let back_to_rotated = denormalize_crop(normalized, 90);
        assert_rect_approx(original_rotated, back_to_rotated);
    }

    #[test]
    fn test_round_trip_rotation_180() {
        let original_rotated = Rect {
            x: 0.1,
            y: 0.2,
            w: 0.3,
            h: 0.4,
        };
        let normalized = normalize_crop(original_rotated, 180);
        let back_to_rotated = denormalize_crop(normalized, 180);
        assert_rect_approx(original_rotated, back_to_rotated);
    }

    #[test]
    fn test_round_trip_rotation_270() {
        let original_rotated = Rect {
            x: 0.1,
            y: 0.2,
            w: 0.3,
            h: 0.4,
        };
        let normalized = normalize_crop(original_rotated, 270);
        let back_to_rotated = denormalize_crop(normalized, 270);
        assert_rect_approx(original_rotated, back_to_rotated);
    }

    #[test]
    fn test_clamping_and_out_of_bounds() {
        let out_of_bounds = Rect {
            x: -0.5,
            y: 1.5,
            w: 2.0,
            h: 2.0,
        };
        let normalized = normalize_crop(out_of_bounds, 90);
        assert!(normalized.x >= 0.0 && normalized.x <= 1.0);
        assert!(normalized.y >= 0.0 && normalized.y <= 1.0);
        assert!(normalized.w > 0.0 && normalized.w <= 1.0);
        assert!(normalized.h > 0.0 && normalized.h <= 1.0);
    }
}
