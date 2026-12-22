//! SVG path `d` serialization from contours (and `ttf_parser::OutlineBuilder` helper).

use crate::geometry::{Contour, Segment};
use std::fmt::Write;

/// Serialize a list of closed Bezier contours to a compact SVG path `d` string.
pub fn contours_to_svg_d(contours: &[Contour]) -> String {
    let mut out = String::with_capacity(256);
    for contour in contours {
        let Some(first) = contour.first() else {
            continue;
        };
        let p0 = first.start();
        let _ = write!(out, "M{:.1} {:.1}", p0.x, p0.y);
        for seg in contour {
            match *seg {
                Segment::Line(_, p1) => {
                    let _ = write!(out, "L{:.1} {:.1}", p1.x, p1.y);
                }
                Segment::Quad(_, p1, p2) => {
                    let _ = write!(out, "Q{:.1} {:.1} {:.1} {:.1}", p1.x, p1.y, p2.x, p2.y);
                }
                Segment::Cubic(_, p1, p2, p3) => {
                    let _ = write!(
                        out,
                        "C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
                        p1.x, p1.y, p2.x, p2.y, p3.x, p3.y
                    );
                }
            }
        }
        out.push('Z');
    }
    out
}
