use std::f32::consts::TAU;

use krilla::{
    color::rgb,
    geom::{Path, PathBuilder},
    num::NormalizedF32,
    paint::{Fill, FillRule},
};

pub type Color = [u8; 3];

/// Distance of the control points that turn a Bézier curve into a quarter of a circle.
const ROUND: f32 = 0.5523;

pub fn fill([red, green, blue]: Color) -> Fill {
    Fill {
        paint: rgb::Color::new(red, green, blue).into(),
        opacity: NormalizedF32::ONE,
        rule: FillRule::NonZero,
    }
}

#[derive(Clone, Copy)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    pub fn grow(self, margin: f32) -> Self {
        Self {
            x: self.x - margin,
            y: self.y - margin,
            width: self.width + 2.0 * margin,
            height: self.height + 2.0 * margin,
        }
    }

    pub fn rounded(self, radius: f32) -> Option<Path> {
        let mut path = PathBuilder::new();
        push_rounded(&mut path, self, radius);
        path.finish()
    }

    /// The bumps around a butter biscuit.
    pub fn scalloped(self, radius: f32) -> Option<Path> {
        let mut path = PathBuilder::new();
        push_rounded(&mut path, self, 0.0);
        let (right, bottom) = (self.x + self.width, self.y + self.height);
        for x in steps(self.x, self.width, radius) {
            push_circle(&mut path, x, self.y, radius);
            push_circle(&mut path, x, bottom, radius);
        }
        for y in steps(self.y, self.height, radius) {
            push_circle(&mut path, self.x, y, radius);
            push_circle(&mut path, right, y, radius);
        }
        path.finish()
    }
}

pub fn circles(circles: &[(f32, f32, f32)]) -> Option<Path> {
    let mut path = PathBuilder::new();
    for &(x, y, radius) in circles {
        push_circle(&mut path, x, y, radius);
    }
    path.finish()
}

pub fn round_biscuit(x: f32, y: f32, radius: f32) -> Option<Path> {
    let bumps = (0..12).map(|i| {
        let (sin, cos) = (TAU * i as f32 / 12.0).sin_cos();
        (x + radius * cos, y + radius * sin, radius * 0.3)
    });
    let shapes: Vec<_> = bumps.chain([(x, y, radius)]).collect();
    circles(&shapes)
}

pub fn steps(start: f32, length: f32, radius: f32) -> impl Iterator<Item = f32> {
    let count = (length / (radius * 1.8)).round().max(1.0);
    (0..=count as u32).map(move |i| start + length * i as f32 / count)
}

fn push_circle(path: &mut PathBuilder, x: f32, y: f32, radius: f32) {
    let area = Area {
        x: x - radius,
        y: y - radius,
        width: 2.0 * radius,
        height: 2.0 * radius,
    };
    push_rounded(path, area, radius);
}

fn push_rounded(path: &mut PathBuilder, area: Area, radius: f32) {
    let (left, top) = (area.x, area.y);
    let (right, bottom) = (left + area.width, top + area.height);
    let near = radius * (1.0 - ROUND);
    path.move_to(left + radius, top);
    path.line_to(right - radius, top);
    path.cubic_to(right - near, top, right, top + near, right, top + radius);
    path.line_to(right, bottom - radius);
    path.cubic_to(
        right,
        bottom - near,
        right - near,
        bottom,
        right - radius,
        bottom,
    );
    path.line_to(left + radius, bottom);
    path.cubic_to(
        left + near,
        bottom,
        left,
        bottom - near,
        left,
        bottom - radius,
    );
    path.line_to(left, top + radius);
    path.cubic_to(left, top + near, left + near, top, left + radius, top);
    path.close();
}
