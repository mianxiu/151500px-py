//! Boundary classification for MAIN visible content (mirrors verified JSX rules).
#![allow(dead_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundsKind {
    FullCanvas,
    EdgeSubject,
    Subject,
}

impl BoundsKind {
    #[allow(dead_code)]
    pub fn as_str(&self) -> &'static str {
        match self {
            BoundsKind::FullCanvas => "full_canvas",
            BoundsKind::EdgeSubject => "edge_subject",
            BoundsKind::Subject => "subject",
        }
    }
}

pub fn classify_bounds(
    bounds: [f64; 4],
    width: f64,
    height: f64,
    transparent_pixels: Option<i64>,
    tolerance: f64,
) -> Result<BoundsKind, String> {
    let [left, top, right, bottom] = bounds;
    let all_finite = [left, top, right, bottom, width, height]
        .iter()
        .all(|v| v.is_finite());
    if !all_finite
        || width <= 0.0
        || height <= 0.0
        || right <= left
        || bottom <= top
        || right <= 0.0
        || bottom <= 0.0
        || left >= width
        || top >= height
    {
        return Err("MAIN 没有画布内的有效可见内容。".to_string());
    }
    let edges = [
        left <= tolerance,
        top <= tolerance,
        right >= width - tolerance,
        bottom >= height - tolerance,
    ];
    if edges.iter().all(|&e| e) && transparent_pixels == Some(0) {
        return Ok(BoundsKind::FullCanvas);
    }
    if edges.iter().any(|&e| e) {
        Ok(BoundsKind::EdgeSubject)
    } else {
        Ok(BoundsKind::Subject)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_subject_is_not_full() {
        for bounds in [
            [0.0, 50.0, 300.0, 150.0],
            [0.0, 0.0, 300.0, 150.0],
            [0.0, 50.0, 400.0, 150.0],
        ] {
            assert_eq!(
                classify_bounds(bounds, 400.0, 200.0, Some(0), 1.0).unwrap(),
                BoundsKind::EdgeSubject
            );
        }
        assert_eq!(
            classify_bounds([20.0, 30.0, 180.0, 350.0], 200.0, 400.0, Some(0), 1.0).unwrap(),
            BoundsKind::Subject
        );
    }

    #[test]
    fn full_requires_alpha_and_four_borders() {
        assert_eq!(
            classify_bounds([1.0, 1.0, 399.0, 199.0], 400.0, 200.0, Some(0), 1.0).unwrap(),
            BoundsKind::FullCanvas
        );
        assert_eq!(
            classify_bounds([0.0, 0.0, 400.0, 200.0], 400.0, 200.0, Some(1), 1.0).unwrap(),
            BoundsKind::EdgeSubject
        );
        assert!(classify_bounds([0.0, 0.0, 0.0, 0.0], 400.0, 200.0, Some(0), 1.0).is_err());
        assert!(classify_bounds([-200.0, 0.0, -100.0, 50.0], 400.0, 200.0, Some(0), 1.0).is_err());
    }
}
