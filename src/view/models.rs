//! One flat-shaded, vertex-painted mesh per object kind. Positions are in metres,
//! measured from the centre of the footprint; local +Z is forward.
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use std::f32::consts::{PI, TAU};

use super::rgb;
use crate::map::Kind;

#[derive(Default)]
struct Model {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

fn paint(color: u32) -> [f32; 4] {
    let c = rgb(color).to_linear();
    [c.red, c.green, c.blue, 1.0]
}

// Profiles list (height, radius) as fractions of the given dimensions.
type Profile = &'static [(f32, f32)];
const STRAIGHT: Profile = &[(0., 1.), (1., 1.)];
const CHIPPED: Profile = &[(0., 0.82), (0.18, 1.), (0.78, 0.94), (1., 0.68)];
const SPIRE: Profile = &[(0., 0.76), (0.12, 1.), (1., 0.)];
const GEM: Profile = &[(0., 0.), (0.45, 1.), (1., 0.)];
const CLOAK: Profile = &[(0., 1.), (0.82, 0.69), (1., 0.36)];

impl Model {
    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.compute_flat_normals();
        mesh
    }

    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: [f32; 4]) {
        self.points
            .extend([a.to_array(), b.to_array(), c.to_array()]);
        self.colors.extend([color; 3]);
    }

    fn form(&mut self, color: u32, base: [f32; 3], size: [f32; 3], sides: usize, profile: Profile) {
        let base = Vec3::from(base);
        let size = Vec3::from(size);
        let color = paint(color);
        let spoke = |i| {
            let angle = (i as f32 + 0.5) * TAU / sides as f32;
            let (x, z) = angle.sin_cos();
            Vec3::new(x, 0., z) * 0.5 / (PI / sides as f32).cos()
        };
        for i in 0..sides {
            let left = spoke(i);
            let right = spoke((i + 1) % sides);
            let ring = |(h, r)| {
                let centre = base + size * (Vec3::Y * h);
                (centre, centre + left * size * r, centre + right * size * r)
            };
            let (bottom, mut a, mut b) = ring(profile[0]);
            if a != b {
                self.tri(bottom, b, a, color);
            }
            for &level in &profile[1..] {
                let (_, c, d) = ring(level);
                if a != b {
                    self.tri(a, b, c, color);
                }
                if c != d {
                    self.tri(b, d, c, color);
                }
                (a, b) = (c, d);
            }
            if a != b {
                self.tri(base + Vec3::Y * size.y, a, b, color);
            }
        }
    }

    fn block(&mut self, color: u32, base: [f32; 3], size: [f32; 3]) {
        self.form(color, base, size, 4, STRAIGHT);
    }

    fn stone(&mut self, color: u32, base: [f32; 3], size: [f32; 3]) {
        self.form(color, base, size, 7, CHIPPED);
    }
}

const INK: u32 = 0x202039;
const GOLD: u32 = 0xffbd46;
const IVORY: u32 = 0xffedbf;
const SLATE: u32 = 0x59606a;
const ASH: u32 = 0x959384;
const MOSS: u32 = 0x799138;
const RED: u32 = 0xeb3730;

pub(super) fn model(kind: Kind) -> Mesh {
    let mut m = Model::default();
    match kind {
        Kind::Start | Kind::Guide => traveller(&mut m, kind == Kind::Guide),
        Kind::Enemy => sentinel(&mut m),
        Kind::Pine => {
            m.form(0x6b4333, [0., 0., 0.], [0.61, 2.2, 0.61], 7, CLOAK);
            for (y, w, color) in [
                (0.72, 2.35, 0x184e43),
                (1.4, 1.96, 0x206353),
                (2.1, 1.54, 0x35795b),
                (2.79, 1.03, 0x619653),
            ] {
                m.form(color, [0., y, 0.], [w, 1.32 + w * 0.2, w], 9, SPIRE);
            }
        }
        Kind::Rock => {
            m.stone(SLATE, [0., -0.13, 0.], [1.6, 1.04, 1.38]);
            m.stone(0x777e76, [0.59, -0.11, 0.37], [0.7, 0.65, 0.63]);
            m.stone(MOSS, [-0.19, 0.81, -0.11], [0.91, 0.14, 0.73]);
            m.stone(ASH, [-0.59, 0., 0.61], [0.35, 0.29, 0.4]);
        }
        Kind::Pillar => {
            pier(&mut m, 0.);
            let start = m.points.len();
            m.form(ASH, [0., 1.25, 0.], [0.78, 0.45, 0.78], 8, STRAIGHT);
            for p in &mut m.points[start..] {
                if p[1] > 1.3 {
                    p[1] += p[0] * 0.68;
                }
            }
            m.stone(MOSS, [-0.42, 0.12, 0.43], [0.44, 0.24, 0.41]);
        }
        Kind::Arch => {
            for x in [-1.58, 1.58] {
                pier(&mut m, x);
                m.block(ASH, [x, 1.25, 0.], [0.78, 0.58, 0.78]);
                m.block(SLATE, [x, 1.83, 0.], [1., 0.22, 1.]);
            }
            // Wedge stones in a half-circle, with a projecting keystone.
            for i in -5..=5 {
                let start = m.points.len();
                let key = i == 0;
                let h = if key { 0.98 } else { 0.72 };
                m.form(
                    if key { 0xc39d65 } else { ASH },
                    [0., 1.58 - h / 2., 0.],
                    [0.34, h, h],
                    4,
                    &[(0., 1.), (1., 1.54)],
                );
                let turn = Quat::from_rotation_z(i as f32 * PI / 11.);
                for p in &mut m.points[start..] {
                    *p = (turn * Vec3::from(*p) + Vec3::Y * 2.05).to_array();
                }
            }
        }
        Kind::Shrine => {
            m.stone(SLATE, [0., 0., 0.], [2.36, 0.24, 2.36]);
            m.form(ASH, [0., 0.22, 0.], [1.66, 0.6, 1.66], 8, CLOAK);
            m.form(GOLD, [0., 0.76, 0.], [1.19, 0.11, 1.19], 8, STRAIGHT);
            m.stone(0x375262, [0., 0.86, 0.], [1.57, 0.32, 1.57]);
            m.form(0x40f4ed, [0., 1.28, 0.], [0.75, 1.46, 0.75], 6, GEM);
            for x in [-0.92, 0.92] {
                m.form(SLATE, [x, 0.12, 0.], [0.42, 1.52, 0.51], 5, CLOAK);
                m.form(GOLD, [x, 1.56, 0.], [0.3, 0.5, 0.36], 5, SPIRE);
            }
        }
        Kind::Path => {
            for (i, (x, z, w)) in [
                (0., 0., 0.66),
                (-0.54, -0.25, 0.45),
                (0.55, -0.2, 0.5),
                (-0.42, 0.4, 0.54),
                (0.26, 0.52, 0.51),
                (0.73, 0.32, 0.3),
                (-0.12, -0.56, 0.55),
                (-0.8, 0.22, 0.16),
            ]
            .into_iter()
            .enumerate()
            {
                m.stone(
                    [0xbaab8e, 0x998f7c, 0xc7bca2][i % 3],
                    [x, -0.045, z],
                    [w, 0.08 + w * 0.05, w * 0.84],
                );
            }
        }
        Kind::Grass => {
            for i in 0..9 {
                let (x, z) = (i as f32 * 2.4).sin_cos();
                let y = 0.34 + x * 0.12;
                m.form(
                    if i % 2 == 0 { MOSS } else { 0xb0b941 },
                    [x * 0.38, 0., z * 0.28],
                    [0.15, y, 0.13],
                    4,
                    SPIRE,
                );
                if i % 3 == 0 {
                    m.stone(0xe695c7, [x * 0.38, y - 0.12, z * 0.28], [0.14, 0.2, 0.14]);
                }
            }
        }
    }
    m.finish()
}

fn pier(m: &mut Model, x: f32) {
    m.block(SLATE, [x, 0., 0.], [1.07, 0.24, 1.07]);
    m.form(ASH, [x, 0.24, 0.], [0.93, 0.22, 0.93], 8, STRAIGHT);
    m.form(0x83827b, [x, 0.46, 0.], [0.78, 0.68, 0.78], 8, STRAIGHT);
    m.form(SLATE, [x, 1.14, 0.], [0.84, 0.11, 0.84], 8, STRAIGHT);
}

fn traveller(m: &mut Model, guide: bool) {
    let cloth = if guide { 0x266e68 } else { 0x2858c1 };
    for x in [-0.2, 0.2] {
        m.stone(INK, [x, 0., 0.06], [0.28, 0.33, 0.44]);
    }
    m.form(GOLD, [0., 0.22, -0.1], [1.02, 0.12, 0.98], 9, STRAIGHT);
    m.form(cloth, [0., 0.32, -0.1], [1.04, 0.81, 0.99], 9, CLOAK);
    m.stone(
        if guide { IVORY } else { 0xf34c2d },
        [0., 0.89, 0.],
        [1.06, 0.38, 0.99],
    );
    m.stone(
        if guide { IVORY } else { 0x347cea },
        [0., 1.14, -0.04],
        [0.96, 0.92, 0.98],
    );
    m.stone(INK, [0., 1.26, 0.32], [0.72, 0.58, 0.44]);
    for x in [-0.14, 0.14] {
        m.block(IVORY, [x, 1.49, 0.54], [0.078, 0.15, 0.06]);
    }
    if guide {
        m.form(0x914329, [0., 1.84, 0.], [1.45, 0.15, 1.44], 10, STRAIGHT);
        m.form(0xd68036, [0., 1.96, 0.], [0.89, 0.55, 0.89], 8, CLOAK);
        m.form(GOLD, [0., 1.99, 0.], [0.92, 0.1, 0.92], 8, STRAIGHT);
        m.block(0x593527, [-0.67, 0., 0.25], [0.09, 1.61, 0.09]);
        m.stone(GOLD, [-0.67, 1.55, 0.25], [0.3, 0.29, 0.3]);
    } else {
        m.block(0xf34c2d, [0.2, 0.47, -0.51], [0.25, 0.67, 0.16]);
        m.form(GOLD, [0., 1.88, -0.18], [0.27, 0.44, 0.38], 5, SPIRE);
        m.block(0x71352d, [-0.53, 0.5, 0.16], [0.09, 0.47, 0.1]);
        m.block(GOLD, [-0.53, 0.9, 0.16], [0.36, 0.11, 0.19]);
        m.form(
            0xc8f4fc,
            [-0.53, 1., 0.16],
            [0.18, 0.86, 0.12],
            4,
            &[(0., 1.), (0.76, 1.), (1., 0.)],
        );
    }
}

fn sentinel(m: &mut Model) {
    m.stone(0x453749, [0., 0.25, 0.], [1.08, 1.16, 0.78]);
    for sign in [-1., 1.] {
        m.stone(SLATE, [0.28 * sign, 0., 0.08], [0.49, 0.44, 0.61]);
        m.stone(0x624754, [0.69 * sign, 0.38, 0.2], [0.54, 0.74, 0.6]);
        m.stone(0x89404b, [0.64 * sign, 1.02, 0.], [0.59, 0.5, 0.66]);
        m.form(RED, [0.64 * sign, 1.41, 0.], [0.28, 0.46, 0.32], 5, SPIRE);
    }
    m.stone(INK, [0., 1.13, 0.], [0.94, 0.85, 0.89]);
    m.form(
        0xe5c59a,
        [0., 1.02, 0.38],
        [0.9, 0.97, 0.47],
        6,
        &[(0., 0.26), (0.6, 1.), (1., 0.98)],
    );
    m.block(INK, [0., 1.51, 0.61], [0.68, 0.21, 0.11]);
    for x in [-0.18, 0.18] {
        m.block(RED, [x, 1.55, 0.68], [0.16, 0.11, 0.06]);
    }
    m.form(RED, [0., 1.86, 0.03], [0.42, 0.47, 0.57], 4, GEM);
}

pub(super) fn ground(half: f32) -> Mesh {
    let mut m = Model::default();
    let edge = [
        Vec3::new(-half, 0., -half),
        Vec3::new(-half, 0., half),
        Vec3::new(half, 0., half),
        Vec3::new(half, 0., -half),
    ];
    for i in 0..4 {
        let a = edge[i];
        let b = edge[(i + 1) % 4];
        let drop = Vec3::Y * 1.2;
        let cliff = paint(0x48423e);
        m.tri(a, a - drop, b, cliff);
        m.tri(b, a - drop, b - drop, cliff);
    }
    // Irregular meadow facets and scattered clumps; deterministic across editor reloads.
    let n = (half * 1.5).ceil().clamp(2., 128.) as i32;
    let step = half * 2. / n as f32;
    let corner = |i: i32, j: i32| {
        let offset = |x: i32, z: i32| {
            let jitter = if x == 0 || x == n {
                0.
            } else {
                0.28 * ((x * 71 + z * 31) as f32).sin()
            };
            (x as f32 + jitter) * step - half
        };
        Vec3::new(offset(i, j), 0., offset(j, i))
    };
    for i in 0..n {
        for j in 0..n {
            let a = corner(i, j);
            let b = corner(i, j + 1);
            let c = corner(i + 1, j + 1);
            let d = corner(i + 1, j);
            let p = (a + c) / 2.;
            let wave = (p.x * 0.63 + p.z * 0.4).sin() + (p.z * 0.75 - p.x * 0.23).cos();
            let light = 0.5 + wave * 0.19;
            let tint = |t: f32| [0.118 + 0.139 * t, 0.205 + 0.135 * t, 0.076 + 0.011 * t, 1.];
            m.tri(a, b, c, tint(light));
            m.tri(c, d, a, tint(light + 0.07));
            if (i * 23 + j * 11) % 5 < 2 {
                for k in [-1., 0., 1.] {
                    let q = p + Vec3::new(k * 0.097, 0.005, k * k * 0.09);
                    let tip = q + Vec3::new(k * 0.056, 0.16 - k * k * 0.06, -0.06);
                    m.tri(
                        q - Vec3::X * 0.043,
                        q + Vec3::X * 0.043,
                        tip,
                        paint(if wave > 0. { 0xbcbb54 } else { 0x678a39 }),
                    );
                }
            }
        }
    }
    m.finish()
}
