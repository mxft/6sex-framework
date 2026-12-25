//! Contact geometry is captured on the pose worker. Only the script pump paints the mask.
use crate::hand_texture::SIZE;
use crate::live_mesh::HandprintTriangle;
use crate::math::{Quat, Vec3};
use crate::pose::{Basis, Bone, Pose};

#[derive(Clone, Copy)]
pub(crate) struct HandRig([[Option<Bone>; 4]; 5]);

pub(crate) fn palm_center(wrist: Vec3, index: Vec3, pinky: Vec3) -> Vec3 {
    wrist.lerp(index.lerp(pinky, 0.5), 0.72)
}

impl HandRig {
    pub fn resolve(skel: usize) -> Self {
        Self(std::array::from_fn(|i| {
            std::array::from_fn(|j| Bone::resolve(skel, &format!("SKEL_R_Finger{i}{j}")))
        }))
    }

    pub fn knuckles(self, pose: &Pose) -> Option<(Vec3, Vec3)> {
        Some((pose.position(self.0[1][1]?)?, pose.position(self.0[4][1]?)?))
    }

    pub fn strike(
        self,
        pose: &Pose,
        basis: Basis,
        wrist: Vec3,
        rotation: Quat,
        contact: Vec3,
        normal: Vec3,
        fingers: Vec3,
        strength: f32,
    ) -> Option<Strike> {
        let project = |bone: Option<Bone>| {
            let v = pose.position(bone?)?.sub(wrist);
            (v.len_sq() < 0.30 * 0.30).then(|| rotation.rotate_vec(v))
        };
        let joints = self.0.map(|bones| bones.map(project));
        let (palm, y, mut shape) = Shape::from_joints(joints, normal, fingers)?;
        shape.strength = strength;
        Some(Strike {
            center: basis.world(contact.add(palm)),
            normal: basis.world_direction(normal),
            fingers: basis.world_direction(y),
            shape,
        })
    }
}

impl Shape {
    pub(crate) fn from_joints(
        joints: [[Option<Vec3>; 4]; 5],
        normal: Vec3,
        fingers: Vec3,
    ) -> Option<(Vec3, Vec3, Self)> {
        // Finger10 and Finger40 are metacarpal bases, only 19 mm from the wrist.
        let index = joints[1][1]?;
        let pinky = joints[4][1]?;
        let across = index.sub(pinky);
        let width = across.len_sq().sqrt();
        let knuckle = index.lerp(pinky, 0.5);
        let length = knuckle.len_sq().sqrt();
        if !(0.032..0.115).contains(&width) || !(0.045..0.15).contains(&length) {
            return None;
        }
        let palm = palm_center(Vec3::ZERO, index, pinky);
        let along = knuckle.sub(normal.scale(knuckle.dot(normal)));
        if !(fingers.dot(along) > 0.025 && across.dot(along.cross(normal)).abs() > 0.0005) {
            return None;
        }
        let y = along.normalize();
        let x = y.cross(normal).normalize();
        let side = across.dot(x).signum();
        let uv = |p: Vec3| [p.sub(palm).dot(x) * side, p.sub(palm).dot(y)];
        let mut digits = [[[0.; 2]; 4]; 5];
        for (i, j) in joints.into_iter().enumerate() {
            let base = usize::from(i != 0);
            let root = j[base]?;
            let mid = j[base + 1]?;
            let distal = j[base + 2]?;
            // Distal phalanges end at the last articulated joint in this rig.
            let tip = distal.add(distal.sub(mid).scale(0.65));
            digits[i] = [root, mid, distal, tip].map(uv);
        }
        Some((
            palm,
            y,
            Shape {
                strength: 1.,
                side,
                width,
                length,
                digits,
            },
        ))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Strike {
    pub center: Vec3,
    pub normal: Vec3,
    pub fingers: Vec3,
    pub shape: Shape,
}

type Point = [f32; 2];

#[derive(Clone, Copy)]
pub(crate) struct Shape {
    strength: f32,
    side: f32,
    width: f32,
    length: f32,
    digits: [[Point; 4]; 5],
}

fn smooth(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn pad(x: f32, y: f32) -> f32 {
    smooth((1.22 - (x * x + y * y).sqrt()) / 0.65)
}

impl Shape {
    fn pressure(&self, x: f32, y: f32) -> f32 {
        let x = x * self.side;
        let (w, h) = (self.width, self.length);
        let (u, v) = (x / w, y / h);
        // Heel, thenar pad, outer palm and knuckle ridge. Keep the arch lighter.
        let mut a = (0.42 * pad(u / 0.56, (v + 0.36) / 0.28))
            .max(0.59 * pad((u - 0.27 + v * 0.2) / 0.27, (v + 0.22) / 0.38))
            .max(0.47 * pad((u + 0.38) / 0.22, (v + 0.13) / 0.39))
            .max(0.56 * pad(u / 0.67, (v - 0.14) / 0.23))
            .max(0.19 * pad(u / 0.64, (v + 0.06) / 0.5));
        for (digit, points) in self.digits.iter().enumerate() {
            let radius = w * [0.185, 0.145, 0.15, 0.136, 0.12][digit];
            for (j, pair) in points.windows(2).enumerate() {
                let [ax, ay] = pair[0];
                let dx = pair[1][0] - ax;
                let dy = pair[1][1] - ay;
                let t =
                    (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-8)).clamp(0., 1.);
                let r = radius * (1. - 0.045 * (j as f32 + t));
                let p = pad((x - ax - t * dx) / r, (y - ay - t * dy) / r);
                let force = match j {
                    0 => 0.44,
                    1 => 0.38,
                    _ => 0.44 + 0.26 * t,
                };
                a = a.max(p * force);
            }
        }
        let mottling =
            0.93 + 0.04 * (x * 531. + y * 319.).sin() + 0.03 * (y * 697. - x * 117.).cos();
        a * mottling
    }
}

pub(crate) const LIFETIME: u64 = 45_000;
const STRIKE_OPACITY: f32 = 0.4;

pub(super) struct Stamp {
    pub at: u64,
    strength: f32,
    pub pixels: Vec<(u32, u8)>,
}

fn edge(a: Point, b: Point, p: Point) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

impl Stamp {
    pub fn paint(at: u64, shape: Shape, faces: &[HandprintTriangle]) -> Option<Self> {
        let mut image = vec![[0u8; 4]; SIZE * SIZE];
        let mut work = 0usize;
        for face in faces {
            if !face
                .uv
                .iter()
                .chain(&face.xy)
                .flatten()
                .all(|v| v.is_finite())
            {
                continue;
            }
            let [a, b, c] = face.uv.map(|uv| uv.map(|t| t * SIZE as f32));
            let area = edge(a, b, c);
            if area.abs() < 1e-6 {
                continue;
            }
            let bounds = |i: usize| {
                let lo = a[i].min(b[i]).min(c[i]).floor().clamp(0., SIZE as f32) as usize;
                let hi = a[i].max(b[i]).max(c[i]).ceil().clamp(0., SIZE as f32) as usize;
                lo..hi
            };
            let (xs, ys) = (bounds(0), bounds(1));
            work += xs.len() * ys.len();
            if work > SIZE * SIZE * 4 {
                return None;
            }
            for y in ys {
                for x in xs.clone() {
                    let pixel = &mut image[y * SIZE + x];
                    for (row, dy) in [0.25, 0.75].into_iter().enumerate() {
                        for (col, dx) in [0.25, 0.75].into_iter().enumerate() {
                            let p = [x as f32 + dx, y as f32 + dy];
                            let u = edge(b, c, p) / area;
                            let v = edge(c, a, p) / area;
                            let w = 1. - u - v;
                            if u.min(v).min(w) < -1e-5 {
                                continue;
                            }
                            let coord = |i: usize| {
                                u * face.xy[0][i] + v * face.xy[1][i] + w * face.xy[2][i]
                            };
                            let sub = &mut pixel[row * 2 + col];
                            *sub = (*sub)
                                .max((shape.pressure(coord(0), coord(1)) * 255.).round() as u8);
                        }
                    }
                }
            }
        }
        let pixels: Vec<_> = image
            .into_iter()
            .enumerate()
            .filter_map(|(i, samples)| {
                let a = ((samples.into_iter().map(u16::from).sum::<u16>() + 2) / 4) as u8;
                (a > 0).then_some((i as u32, a))
            })
            .collect();
        (pixels.len() >= 8 && pixels.len() < SIZE * SIZE / 4).then_some(Self {
            at,
            pixels,
            strength: shape.strength,
        })
    }

    pub fn blend(&self, now: u64, image: &mut [u8]) {
        let age = now.saturating_sub(self.at) as f32;
        let gain = STRIKE_OPACITY
            * self.strength
            * smooth(age / 500.)
            * (1. - smooth((age - 3000.) / (LIFETIME as f32 - 3000.)));
        for &(i, a) in &self.pixels {
            let v = &mut image[i as usize];
            *v += ((255 - *v) as f32 * gain * (a as f32 / 255.)).round() as u8;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[test]
    fn redness_builds_only_where_strikes_overlap_and_fades_per_strike() {
        let first = Stamp {
            at: 100,
            strength: 1.,
            pixels: vec![(0, 160), (1, 60)],
        };
        let second = Stamp {
            at: 1100,
            strength: 1.,
            pixels: vec![(0, 160), (2, 40)],
        };
        let sample = |age, strikes: &[&Stamp]| {
            let mut buf = [0; 3];
            for s in strikes {
                s.blend(100 + age, &mut buf);
            }
            buf
        };
        assert_eq!(sample(0, &[&first]), [0; 3]);
        assert_eq!(sample(250, &[&first]), [32, 12, 0]);
        assert_eq!(sample(500, &[&first]), [64, 24, 0]);
        let mut variable = Stamp {
            at: 100,
            strength: 0.75,
            pixels: first.pixels.clone(),
        };
        assert_eq!(sample(500, &[&variable]), [48, 18, 0]);
        variable.strength = 1.2;
        assert_eq!(sample(500, &[&variable]), [77, 29, 0]);
        assert_eq!(sample(LIFETIME, &[&variable]), [0; 3]);
        assert_eq!(sample(3000, &[&first]), [64, 24, 0]);
        assert_eq!(sample(24000, &[&first]), [32, 12, 0]);
        assert_eq!(sample(LIFETIME, &[&first]), [0; 3]);
        assert_eq!(sample(1500, &[&first, &second]), [112, 24, 16]);
        assert_eq!(sample(1500, &[&first; 3])[0], 148);
        assert_eq!(sample(1500, &[&first; 4])[0], 175);
        assert!(sample(1500, &[&first; 100])[0] >= 253);
        assert_eq!(sample(LIFETIME + 1000, &[&first, &second]), [0; 3]);
        let late = Stamp {
            at: first.at + LIFETIME - 1000,
            ..second
        };
        assert_eq!(sample(LIFETIME, &[&first, &late]), [64, 0, 16]);
    }

    pub(crate) fn check_shape(shape: Shape) {
        let vertex = |x: f32, y: f32| ([x, y], [0.2 + x * 0.6, 0.2 + y * 0.6]);
        let corners = [
            vertex(-0.1, -0.1),
            vertex(0.1, -0.1),
            vertex(0.1, 0.16),
            vertex(-0.1, 0.16),
        ];
        let face = |idx: [usize; 3]| HandprintTriangle {
            xy: idx.map(|i| corners[i].0),
            uv: idx.map(|i| corners[i].1),
        };
        let patch = [face([0, 1, 2]), face([0, 2, 3])];
        let stamp = Stamp::paint(0, shape, &patch).unwrap();
        assert!(stamp.pixels.len() > 400 && stamp.pixels.len() < 2600);
        let mut buf = vec![0; SIZE * SIZE];
        stamp.blend(500, &mut buf);
        for digit in shape.digits {
            let [x, y] = digit[3];
            let [u, v] = vertex(shape.side * x, y)
                .1
                .map(|t| (t * SIZE as f32) as usize);
            assert!(buf[v * SIZE + u] > 50);
        }
        let repeat = Stamp::paint(0, shape, &[patch[0], patch[1], patch[0]]).unwrap();
        assert_eq!(stamp.pixels, repeat.pixels);
        assert!(Stamp::paint(0, shape, &[face([0, 0, 1])]).is_none());
    }

    #[test]
    fn metacarpals_do_not_define_palm_length() {
        let mut joints = [[None; 4]; 5];
        for i in 1..=4 {
            let x = (2.5 - i as f32) * 0.024;
            for (j, h) in [0.019, 0.09, 0.128, 0.152].into_iter().enumerate() {
                joints[i][j] = Some(Vec3::new(x, h, 0.));
            }
        }
        for (i, (x, y)) in [(0.01, 0.02), (0.055, 0.05), (0.073, 0.08)]
            .into_iter()
            .enumerate()
        {
            joints[0][i] = Some(Vec3::new(x, y, 0.));
        }
        let y = Vec3::new(0., 1., 0.);
        let z = Vec3::new(0., 0., 1.);
        let (palm, forward, shape) = Shape::from_joints(joints, z, y).unwrap();
        assert!((palm.y - 0.0648).abs() < 1e-5 && forward.dot(y) > 0.99);
        check_shape(shape);
        assert!(Shape::from_joints(joints, y, y).is_none());
        joints[3][2] = None;
        assert!(Shape::from_joints(joints, z, y).is_none());
    }
}
