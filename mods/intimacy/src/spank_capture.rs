use super::*;
use std::io::{BufWriter, Write};
use std::sync::OnceLock;

static DIRECTORY: OnceLock<std::path::PathBuf> = OnceLock::new();
static REMAINING: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn init() {
    if let Ok(root) = crate::focus::runner_dir() {
        let path = root.join("logs");
        if path.join("gesture-lab.enabled").is_file() && DIRECTORY.set(path).is_ok() {
            REMAINING.store(8, Ordering::Relaxed);
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub ms: u64,
    pub stroke: Stroke,
    pub pivots: [Option<Vec3>; 4],
}

#[derive(Default)]
pub(super) struct Recording(Vec<Sample>);

impl Recording {
    pub(super) fn begin(&mut self) {
        self.0 = Vec::new();
        if REMAINING
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
            .is_ok()
        {
            self.0 = Vec::with_capacity(256);
        }
    }

    pub(super) fn push(&mut self, ms: u64, stroke: Stroke, pivots: [Option<Vec3>; 4]) {
        if self.0.len() < self.0.capacity() && self.0.last().is_none_or(|last| ms > last.ms) {
            self.0.push(Sample { ms, stroke, pivots });
        }
    }

    pub(super) fn save(self) {
        let Some(path) = DIRECTORY.get() else { return };
        if self.0.len() < 2 {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("gesture-log".into())
            .spawn(move || {
                let time = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default();
                let file = path.join(format!(
                    "gesture-{}-{}.csv",
                    time.as_millis(),
                    std::process::id()
                ));
                if let Err(e) = std::fs::File::create_new(file)
                    .and_then(|f| write_samples(&self.0, BufWriter::new(f)))
                {
                    tracing::warn!("Gesture capture failed {e}");
                }
            });
    }
}

// Save pre-IK inputs in actor space so a later build can re-solve the same take.
pub(super) fn write_samples(samples: &[Sample], mut dst: impl Write) -> std::io::Result<()> {
    write!(dst, "gesture-v2,phase_ms,fade,optional_mask")?;
    for field in [
        "shoulder",
        "elbow",
        "wrist",
        "clavicle",
        "index",
        "pinky",
        "left_hip",
        "right_hip",
        "knees",
        "up",
        "target",
        "normal",
        "fingers",
        "right",
        "spine0",
        "spine1",
        "spine2",
        "spine3",
    ] {
        write!(dst, ",{field}_x,{field}_y,{field}_z")?;
    }
    for field in ["clavicle_q", "upper_q", "fore_q", "hand_q"] {
        write!(dst, ",{field}x,{field}y,{field}z,{field}w")?;
    }
    writeln!(dst, ",arc")?;
    for &Sample { ms, stroke, pivots } in samples {
        let Stroke {
            arm,
            pivot,
            hand,
            knuckles,
            seat,
            contact: c,
            t,
            fade,
            arc,
        } = stroke;
        let mut mask = u8::from(knuckles.is_some());
        for (i, p) in pivots.iter().enumerate() {
            mask |= u8::from(p.is_some()) << (i + 1);
        }
        write!(dst, "{ms},{t},{fade},{mask}")?;
        let (index, pinky) = knuckles.unwrap_or_default();
        for v in [
            arm.shoulder,
            arm.elbow,
            arm.wrist,
            pivot,
            index,
            pinky,
            seat.left,
            seat.right,
            seat.knees,
            seat.up,
            c.wrist,
            c.normal,
            c.fingers,
            c.lateral,
        ]
        .into_iter()
        .chain(pivots.map(Option::unwrap_or_default))
        {
            write!(dst, ",{},{},{}", v.x, v.y, v.z)?;
        }
        for q in [arm.clavicle_obj, arm.upper_obj, arm.fore_obj, hand] {
            write!(dst, ",{},{},{},{}", q.x, q.y, q.z, q.w)?;
        }
        writeln!(dst, ",{arc}")?;
    }
    dst.flush()
}
