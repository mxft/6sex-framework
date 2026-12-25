use super::*;
use capture::Sample;
use std::fmt::Write;

const RIGHT: Vec3 = Vec3::new(1., 0., 0.);
const FORWARD: Vec3 = Vec3::new(0., 1., 0.);
const CASES: [&str; 4] = ["Lateral sway", "Long reach", "Close contact", "High target"];

fn fixture(case: usize, t: u64) -> Sample {
    let seat = Seat {
        left: RIGHT.scale(-0.09),
        right: RIGHT.scale(0.09),
        knees: Vec3::new(0., 0.435, 0.01),
        up: UP,
    };
    let shoulder = Vec3::new(0.185, if case == 1 { -0.31 } else { -0.158 }, 0.53);
    let pivot = shoulder.sub(RIGHT.scale(0.15));
    let a = Vec3::new(0.22, 0.24, -0.95).normalize();
    let b = Vec3::new(-0.17, 0.92, -0.36).normalize();
    let elbow = shoulder.add(a.scale(0.300));
    let wrist = elbow.add(b.scale(0.258));
    let hinge = a.cross(b).normalize();
    let base = arm_ik::swing(UP, hinge, RIGHT);
    let orient = |d: Vec3| arm_ik::swing(base.rotate_vec(RIGHT), d, hinge).mul(base);
    let arm = Arm {
        shoulder,
        elbow,
        wrist,
        clavicle_obj: Quat::IDENTITY,
        upper_obj: orient(a),
        fore_obj: orient(b),
    };
    let knuckle = wrist.add(FORWARD.scale(0.09));
    let knuckles = Some((
        knuckle.sub(RIGHT.scale(0.032)),
        knuckle.add(RIGHT.scale(0.032)),
    ));
    let palm = wrist.lerp(knuckle, 0.72);
    let wave = (t.min(RELEASE) as f32 * 0.0045).sin();
    let height = if case == 3 { 0.415 } else { 0.28 };
    let x = if case == 0 { 0.055 * wave } else { 0. };
    let distance = match case {
        0 => 0.605 + 0.052 * wave,
        1 => 0.687 + 0.071 * ease(t as f32 / 380.),
        2 => 0.485 + 0.014 * wave,
        _ => 0.578 + 0.045 * wave,
    };
    let y = shoulder.y
        + (distance.powi(2) - (shoulder.z - height).powi(2) - (shoulder.x - x - 0.1).powi(2))
            .sqrt();
    let center = Vec3::new(x, y, height);
    let dancer = Dancer {
        at: t,
        left: center.sub(RIGHT.scale(0.10)),
        right: center.add(RIGHT.scale(0.10)),
        chest: center.add(Vec3::new(0., 0.36, -0.15)),
        cheek: Some(center.add(Vec3::new(0.10, -0.04, 0.046))),
    };
    let contact = plan_contact(seat, dancer, arm, pivot, Some(palm), t != 0)
        .expect("fixture outside the prompt window");
    let pivots = BodyPose::seated(Vec3::ZERO, RIGHT, UP, t, IMPACT, END, 1.).pivots;
    Sample {
        ms: t,
        pivots,
        stroke: Stroke {
            arm,
            pivot,
            hand: Quat::IDENTITY,
            knuckles,
            seat,
            contact,
            t,
            fade: 1.,
            arc: 0.,
        },
    }
}

fn read_samples(text: &str) -> Vec<Sample> {
    let mut lines = text.lines();
    let columns = match lines.next().and_then(|line| line.split(',').next()) {
        Some("gesture-v1") => 74,
        Some("gesture-v2") => 75,
        _ => panic!("Unsupported capture"),
    };
    let mut frames = Vec::new();
    for line in lines {
        let data = line
            .split(',')
            .map(|x| x.parse::<f32>().expect("invalid capture value"))
            .collect::<Vec<_>>();
        assert_eq!(data.len(), columns);
        assert!(data.iter().all(|n| n.is_finite()));
        let v = |i: usize| {
            let a = 4 + 3 * i;
            Vec3::new(data[a], data[a + 1], data[a + 2])
        };
        let q = |i: usize| {
            let a = 58 + 4 * i;
            Quat::new(data[a], data[a + 1], data[a + 2], data[a + 3])
        };
        let mask = data[3] as u8;
        let arm = Arm {
            shoulder: v(0),
            elbow: v(1),
            wrist: v(2),
            clavicle_obj: q(0),
            upper_obj: q(1),
            fore_obj: q(2),
        };
        let seat = Seat {
            left: v(6),
            right: v(7),
            knees: v(8),
            up: v(9),
        };
        let contact = Contact {
            wrist: v(10),
            normal: v(11),
            fingers: v(12),
            lateral: v(13),
            turn: Quat::IDENTITY,
        };
        let stroke = Stroke {
            arm,
            pivot: v(3),
            hand: q(3),
            knuckles: (mask & 1 != 0).then(|| (v(4), v(5))),
            seat,
            contact,
            t: data[1] as u64,
            fade: data[2],
            arc: data.get(74).copied().unwrap_or_default(),
        };
        let pivots = std::array::from_fn(|i| (mask & (2 << i) != 0).then(|| v(14 + i)));
        frames.push(Sample {
            ms: data[0] as u64,
            stroke,
            pivots,
        });
    }
    assert!(
        frames.len() >= 2 && frames.windows(2).all(|p| p[0].ms < p[1].ms),
        "Need ordered pose samples"
    );
    frames
}

fn points(sample: Sample) -> [Vec3; 18] {
    let Sample {
        stroke: s, pivots, ..
    } = sample;
    let c = s.contact;
    let up = s.seat.up;
    let right = c.lateral;
    let forward = up.cross(right);
    let body = BodyPose::from_pivots(pivots, right, up, s.t, IMPACT, END, s.fade);
    let Solved {
        moved,
        ik,
        wrist_local,
    } = s.solve(body).unwrap();
    let hip = s.seat.left.lerp(s.seat.right, 0.5);
    let spine = body.posed_pivots();
    let waist = spine[1].unwrap_or_else(|| hip.lerp(body.point(s.pivot), 0.32));
    let chest = spine[3].unwrap_or_else(|| hip.lerp(body.point(s.pivot), 0.72));
    let base = s.pivot.sub(right.scale(s.pivot.sub(hip).dot(right)));
    let neck = body.point(base.add(up.scale(0.047)));
    let head = neck.add(
        Quat::IDENTITY
            .slerp(body.rotation(Quat::IDENTITY), 0.29)
            .rotate_vec(up.scale(0.119).add(forward.scale(0.04))),
    );
    let left = body.point(base.scale(2.).sub(s.arm.shoulder));
    let hand = ik.fore_obj.mul(wrist_local).mul(s.hand.conj());
    let rotate = |p: Vec3| ik.wrist.add(hand.rotate_vec(p.sub(s.arm.wrist)));
    let (index, pinky) = s.knuckles.unwrap_or_else(|| {
        let end = s.arm.wrist.add(forward.scale(0.09));
        (end.sub(right.scale(0.032)), end.add(right.scale(0.032)))
    });
    let palm = crate::hand_mask::palm_center(s.arm.wrist, index, pinky);
    let target = c.wrist.add(c.fingers.scale(palm.dist(s.arm.wrist)));
    let transform = |p: Vec3| Vec3::new(p.dot(right), p.dot(up), -p.dot(forward));
    let mut out = [
        hip,
        s.seat.left,
        s.seat.right,
        s.seat.knees,
        waist,
        chest,
        left,
        neck,
        head,
        body.point(s.pivot),
        moved.shoulder,
        ik.elbow,
        ik.wrist,
        rotate(index),
        rotate(pinky),
        rotate(palm),
        target,
        c.normal,
    ];
    for p in &mut out[..17] {
        *p = transform(p.sub(hip)).add(Vec3::new(0., 0.5, 0.));
    }
    out[17] = transform(c.normal);
    assert!(out.iter().all(|p| p.len_sq().is_finite()));
    out
}

#[test]
fn export_preview() {
    let mut json = format!(
        r#"{{"lift":{},"impact":{},"release":{},"end":{},"rebound":{},"clips":["#,
        motion::LIFT,
        IMPACT,
        RELEASE,
        END,
        motion::REBOUND
    );
    let mut append = |name: &str, samples: Vec<Sample>| {
        if !json.ends_with('[') {
            json.push(',');
        }
        let delay = samples
            .iter()
            .find(|frame| frame.stroke.t >= IMPACT && frame.stroke.fade == 1.)
            .map_or(0, |frame| frame.ms.saturating_sub(frame.stroke.t));
        write!(json, r#"{{"name":"{name}","delay":{delay},"frames":["#).unwrap();
        for (i, s) in samples.into_iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            write!(json, "[{}", s.ms).unwrap();
            for p in points(s) {
                write!(json, ",{:.6},{:.6},{:.6}", p.x, p.y, p.z).unwrap();
            }
            json.push(']');
        }
        json.push_str("]}");
    };
    if let Some(path) = std::env::var_os("SIXSEX_GESTURE_LAB_CAPTURE") {
        append(
            "Recorded take",
            read_samples(&std::fs::read_to_string(path).unwrap()),
        );
    }
    for (i, name) in CASES.iter().enumerate() {
        append(name, (0..=END).step_by(5).map(|t| fixture(i, t)).collect());
    }
    json.push_str("]}");
    if let Some(path) = std::env::var_os("SIXSEX_GESTURE_LAB_OUT") {
        std::fs::write(path, json).unwrap();
    }
}

#[test]
fn solved_contact_sends_one_audio_event() {
    let check = |samples: Vec<Sample>| {
        let expected = usize::from(
            samples
                .iter()
                .any(|frame| frame.stroke.t >= IMPACT && frame.stroke.fade == 1.),
        );
        let mut impact = Impact::default();
        let (mut hits, mut reactions) = (0, 0);
        for Sample {
            ms,
            stroke: s,
            pivots,
        } in samples
        {
            let body = BodyPose::from_pivots(
                pivots,
                s.contact.lateral,
                s.seat.up,
                s.t,
                IMPACT,
                END,
                s.fade,
            );
            let solved = s.solve(body).unwrap();
            let error = solved.ik.wrist.dist(s.contact.wrist);
            if impact.contact(ms, s.t, error, s.fade < 1.) {
                hits += 1;
                let incoming = ripple::incoming(solved.moved, s.contact, s.seat.up, s.arc);
                assert!(incoming.len_sq().is_finite() && incoming.len_sq() > 0.);
                assert!(incoming.dot(s.contact.normal) < 0.);
                for fps in [15, 30, 60, 144] {
                    let mut peaks = [0f32; 3];
                    for frame in 1..=fps {
                        for (i, peak) in peaks.iter_mut().enumerate() {
                            if let Some((d, _)) = ripple::response(1000 * frame / fps, i, incoming)
                            {
                                *peak = peak.max(d.len_sq().sqrt());
                            }
                        }
                    }
                    assert!(
                        peaks[0] > peaks[1] && peaks[1] > peaks[2] && peaks[2] > 0.,
                        "{fps} fps: {peaks:?}"
                    );
                }
            }
            reactions += usize::from(impact.take(ms + 16));
        }
        assert_eq!((hits, reactions), (expected, expected));
    };
    for case in 0..CASES.len() {
        check((0..=END).step_by(5).map(|t| fixture(case, t)).collect());
    }
    if let Some(path) = std::env::var_os("SIXSEX_GESTURE_AUDIO_CAPTURE") {
        check(read_samples(&std::fs::read_to_string(path).unwrap()));
    }
}

#[test]
fn recorded_inputs_reproduce_the_same_pose() {
    let mut takes = vec![fixture(0, 125), fixture(1, IMPACT), fixture(2, END)];
    takes[0].pivots[1] = None;
    takes[0].stroke.knuckles = None;
    takes[0].stroke.arc = -0.75;
    let mut bytes = vec![];
    capture::write_samples(&takes, &mut bytes).unwrap();
    let decoded = read_samples(std::str::from_utf8(&bytes).unwrap());
    assert_eq!(decoded.len(), takes.len());
    for (a, b) in takes.into_iter().zip(decoded) {
        assert_eq!(points(a), points(b));
    }
}

#[test]
fn recorded_hitch_reacquires_contact_once_or_cancels() {
    let check = |samples: Vec<Sample>| {
        let resume = RELEASE + 40;
        if !samples
            .iter()
            .any(|f| f.ms > resume && f.stroke.t >= IMPACT && f.stroke.fade == 1.)
        {
            return;
        }
        for reachable in [true, false] {
            let mut gesture = Gesture {
                start: Some(0),
                ..Default::default()
            };
            let (mut hits, mut reactions) = (0, 0);
            for &Sample {
                ms,
                mut stroke,
                pivots,
            } in &samples
            {
                if (IMPACT..=resume).contains(&ms) {
                    continue;
                }
                let target = (ms < IMPACT || reachable).then_some(stroke.contact);
                let Some((contact, phase, fade)) = gesture.track_pose(ms, Some(ms), target) else {
                    continue;
                };
                stroke.contact = contact;
                stroke.t = phase;
                stroke.fade = fade;
                let body = BodyPose::from_pivots(
                    pivots,
                    contact.lateral,
                    stroke.seat.up,
                    phase,
                    IMPACT,
                    END,
                    fade,
                );
                let solved = stroke.solve(body).unwrap();
                let error = solved.ik.wrist.dist(contact.wrist);
                if gesture.applied(ms, phase, error) {
                    assert!(ms > resume && (IMPACT..=RELEASE).contains(&phase));
                    hits += 1;
                }
                reactions += usize::from(gesture.impact.take(ms + 16));
            }
            let expected = usize::from(
                reachable
                    && samples
                        .iter()
                        .any(|f| (resume + 1..=IMPACT + MAX_AGE).contains(&f.ms)),
            );
            assert_eq!((hits, reactions), (expected, expected));
        }
    };
    for case in 0..CASES.len() {
        check((0..=END).step_by(17).map(|t| fixture(case, t)).collect());
    }
    if let Some(path) = std::env::var_os("SIXSEX_GESTURE_AUDIO_CAPTURE") {
        check(read_samples(&std::fs::read_to_string(path).unwrap()));
    }
}

#[test]
fn hitches_land_only_on_a_fresh_reachable_pose() {
    let base = fixture(0, 430);
    for late in [480, 520, 578] {
        for reachable in [true, false] {
            let mut g = Gesture {
                start: Some(0),
                last_phase: 430,
                last_contact: Some(base.stroke.contact),
                cooldown: END + 180,
                ..Default::default()
            };
            let (_, frozen, _) = g.track_pose(late, Some(430), g.last_contact).unwrap();
            assert_eq!(frozen, 430);
            assert!(!g.applied(late, frozen, 0.));
            let mut frame = fixture(0, late);
            let now = late + 10;
            let target = reachable.then_some(frame.stroke.contact);
            let (c, t, fade) = g.track_pose(now, Some(now), target).unwrap();
            if !reachable {
                assert_eq!(g.cancelled, Some(now));
                assert_eq!(t, 430);
                assert!(!g.applied(now, t, 0.));
                assert!(g.motion(now + 160).is_none());
                assert!(!g.impact.take(now + 16));
                continue;
            }
            assert_eq!(t, IMPACT);
            assert_eq!(c.wrist, frame.stroke.contact.wrist);
            frame.stroke.t = t;
            frame.stroke.fade = fade;
            let solved = points(frame);
            let error = solved[15].dist(solved[16]);
            assert!(g.applied(now, t, error));
            assert!(g.impact.take(now + 16));
            assert!(!g.impact.take(now + 17));
            assert_eq!(g.motion(now + 40).unwrap().1, RELEASE);
            assert_eq!(g.cooldown, END + 180 + now - IMPACT);
        }
    }
}

#[test]
fn either_pose_order_delivers_one_applied_hit_at_low_frame_rates() {
    for fps in [15, 24, 30, 60, 120] {
        for lag in [0, 1] {
            let mut g = Gesture {
                start: Some(0),
                ..Default::default()
            };
            let mut hits = 0;
            for frame in 1..=fps {
                let now = 1000 * frame / fps;
                let at = 1000 * (frame - lag) / fps;
                let mut sample = fixture(0, at);
                let Some((c, phase, fade)) =
                    g.track_pose(now, Some(at), Some(sample.stroke.contact))
                else {
                    continue;
                };
                sample.stroke.contact = c;
                sample.stroke.t = phase;
                sample.stroke.fade = fade;
                let joints = points(sample);
                if g.applied(now, phase, joints[15].dist(joints[16])) {
                    hits += 1;
                }
            }
            assert_eq!(hits, 1, "{fps} fps with {lag} frame lag");
        }
    }
}

#[test]
fn stronger_arcs_change_speed_and_recoil_without_moving_the_palm_target() {
    let s = fixture(0, IMPACT).stroke;
    let incoming = |arc| ripple::incoming(s.arm, s.contact, s.seat.up, arc);
    let low = incoming(-1.);
    let high = incoming(1.);
    assert!(low.len_sq() < high.len_sq());
    let peak = |velocity| ripple::response(66, 0, velocity).unwrap().0.len_sq();
    assert!(peak(low) < peak(high));
    for arc in [-1., 1.] {
        let frame = points(Sample {
            stroke: Stroke { arc, ..s },
            ..fixture(0, IMPACT)
        });
        assert!(frame[15].dist(frame[16]) < 0.002);
    }
}

#[test]
fn full_chain_has_no_pops_or_stretch_and_hits_with_the_palm() {
    for case in 0..CASES.len() {
        for arc in [-1., 0., 1.] {
            let take = |t| {
                let mut sample = fixture(case, t);
                sample.stroke.arc = arc;
                points(sample)
            };
            let mut last = take(0);
            let mut peak = [0f32; 3];
            for t in 1..=END {
                let frame = take(t);
                for j in [10, 11, 12, 13, 14] {
                    let step = frame[j].dist(last[j]);
                    assert!(
                        step < 0.008,
                        "case {case} at {t} ms joint {j} jumps {step} m"
                    );
                }
                let phase = if t < motion::LIFT {
                    0
                } else if t <= IMPACT {
                    1
                } else {
                    2
                };
                peak[phase] = peak[phase].max(frame[15].dist(last[15]));
                let forearm = frame[12].sub(frame[11]).normalize();
                let hand = frame[15].sub(frame[12]).normalize();
                assert!(
                    forearm.dot(hand) > 0.6,
                    "case {case} at {t} ms bends the wrist too far"
                );
                assert!((frame[10].dist(frame[11]) - 0.30).abs() < 1e-5);
                assert!((frame[11].dist(frame[12]) - 0.258).abs() < 1e-5);
                if (IMPACT..=RELEASE).contains(&t) {
                    let miss = frame[15].dist(frame[16]);
                    assert!(
                        miss < 0.002,
                        "case {case} at {t} ms misses palm by {miss} m"
                    );
                }
                last = frame;
            }
            assert!(
                peak[1] > peak[0] * 1.05 && peak[1] > peak[2] * 1.05,
                "case {case} speeds {peak:?}"
            );
            for (end, start) in last[..16].iter().zip(take(0)) {
                assert!(end.dist(start) < 1e-5);
            }
        }
    }
}

#[test]
fn recorded_handprint_uses_the_solved_wrist_and_rig() {
    let (Some(bind), Some(capture)) = (
        std::env::var_os("SIXSEX_HAND_BIND"),
        std::env::var_os("SIXSEX_GESTURE_AUDIO_CAPTURE"),
    ) else {
        return;
    };
    let mut joints = [[None; 4]; 5];
    for line in std::fs::read_to_string(bind).unwrap().lines().skip(1) {
        let mut fields = line.split(',');
        let Some(id) = fields.next().unwrap().strip_prefix("SKEL_R_Finger") else {
            continue;
        };
        let mut coord = || fields.next().unwrap().parse::<f32>().unwrap();
        let id: usize = id.parse().unwrap();
        joints[id / 10][id % 10] = Some(Vec3::new(coord(), coord(), coord()));
    }
    let frames = read_samples(&std::fs::read_to_string(capture).unwrap());
    let mut impact = Impact::default();
    let mut hits = 0;
    for Sample {
        ms,
        stroke: s,
        pivots,
    } in &frames
    {
        let c = s.contact;
        let body = BodyPose::from_pivots(*pivots, c.lateral, s.seat.up, s.t, IMPACT, END, s.fade);
        let solved = s.solve(body).unwrap();
        if !impact.contact(*ms, s.t, solved.ik.wrist.dist(c.wrist), s.fade < 1.) {
            continue;
        }
        let rot = solved.ik.fore_obj.mul(solved.wrist_local);
        let points = joints.map(|finger| finger.map(|joint| joint.map(|v| rot.rotate_vec(v))));
        let (palm, y, shape) =
            crate::hand_mask::Shape::from_joints(points, c.normal, c.fingers).unwrap();
        assert!(y.dot(c.fingers) > 0.8);
        assert!(palm.dot(c.normal).abs() < 0.03);
        crate::hand_mask::tests::check_shape(shape);
        let joint = |point| s.arm.wrist.add(s.hand.rotate_vec(point));
        let index = joint(joints[1][1].unwrap());
        let pinky = joint(joints[4][1].unwrap());
        let calibrated = Stroke {
            knuckles: Some((index, pinky)),
            ..*s
        }
        .solve(body)
        .unwrap();
        let rot = calibrated.ik.fore_obj.mul(calibrated.wrist_local);
        let points = joints.map(|finger| finger.map(|joint| joint.map(|v| rot.rotate_vec(v))));
        let (palm, _, _) =
            crate::hand_mask::Shape::from_joints(points, c.normal, c.fingers).unwrap();
        let length = crate::hand_mask::palm_center(s.arm.wrist, index, pinky).dist(s.arm.wrist);
        assert!(palm.dist(c.fingers.scale(length)) < 0.001);
        hits += 1;
    }
    assert_eq!(
        hits,
        usize::from(
            frames
                .iter()
                .any(|f| f.stroke.t >= IMPACT && f.stroke.fade == 1.)
        )
    );
}
