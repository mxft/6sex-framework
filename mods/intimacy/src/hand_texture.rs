//! Per-actor ownership and lifetime of the handprint masks.
use crate::title_texture::{Device, R8Texture, ResultOf};
use std::sync::Mutex;

pub(crate) const SIZE: usize = 512;
const BLANK: &[u8; SIZE * SIZE] = &[0; SIZE * SIZE];
const MAX_SLOTS: usize = 8;

struct Slot {
    owner: Option<u32>,
    quarantined: bool,
    texture: R8Texture,
}

// Retain each published texture and descriptor for the process lifetime.
// Render packets can outlive their originating character. An unconfirmed
// detach must keep its slot reserved, even when the mask is blank.
struct Pool {
    runtime: Option<Device>,
    failed_publication: Option<Device>,
    slots: Vec<Slot>,
    retry_after: u64,
}

static POOL: Mutex<Pool> = Mutex::new(Pool {
    runtime: None,
    failed_publication: None,
    slots: Vec::new(),
    retry_after: 0,
});

impl Pool {
    fn runtime(&mut self) -> ResultOf<Device> {
        if let Some(rt) = self.runtime {
            return Ok(rt);
        }
        let rt = Device::inspect()?;
        self.runtime = Some(rt);
        Ok(rt)
    }

    fn write(&mut self, owner: u32, mask: &[u8; SIZE * SIZE]) -> ResultOf<u32> {
        let pos = self
            .slots
            .iter()
            .position(|slot| slot.owner == Some(owner))
            .or_else(|| {
                self.slots
                    .iter()
                    .position(|slot| slot.owner.is_none() && !slot.quarantined)
            });
        let slot = if let Some(pos) = pos {
            self.write_slot(pos, mask)?;
            &mut self.slots[pos]
        } else {
            if self.slots.len() >= MAX_SLOTS {
                return Err("all private textures still attached");
            }
            let rt = self.runtime()?;
            // A failed SRV publication can already have consumed a native
            // descriptor. Never keep popping from that same allocator.
            if self.failed_publication == Some(rt) {
                return Err("unsupported texture publication on this device");
            }
            let texture = match R8Texture::publish(rt, SIZE, mask) {
                Ok(texture) => texture,
                Err(reason) => {
                    self.failed_publication = Some(rt);
                    return Err(reason);
                }
            };
            self.slots.push(Slot {
                owner: None,
                quarantined: false,
                texture,
            });
            self.slots.last_mut().unwrap()
        };
        slot.owner = Some(owner);
        Ok(slot.texture.index())
    }

    fn write_slot(&mut self, pos: usize, mask: &[u8]) -> ResultOf<()> {
        let slot = &mut self.slots[pos];
        if let Err(reason) = slot.texture.update(mask) {
            slot.owner = None;
            slot.quarantined = true;
            self.runtime = None;
            return Err(reason);
        }
        Ok(())
    }
}

// Workers may validate a binding but must never invoke graphics methods.
pub(crate) fn valid(owner: u32, mask: u32) -> bool {
    POOL.try_lock().is_ok_and(|pool| {
        pool.slots.iter().any(|slot| {
            slot.owner == Some(owner)
                && slot.texture.index() == mask
                && slot.texture.validate().is_ok()
        })
    })
}

pub(crate) enum Upload {
    Published(u32),
    Busy,
    Failed,
}

/// Call on the script update thread, before attaching the index to this actor.
/// Each mask is one complete row-major R8 mip. No Present or draw-hook calls.
pub(crate) fn upload(owner: u32, mask: &[u8]) -> Upload {
    let Ok(mask) = mask.try_into() else {
        return Upload::Failed;
    };
    let Ok(mut pool) = POOL.try_lock() else {
        return Upload::Busy;
    };
    if owner == 0 {
        return Upload::Failed;
    }
    let now = crate::now_ms();
    if now < pool.retry_after && !pool.slots.iter().any(|s| s.owner == Some(owner)) {
        return Upload::Failed;
    }
    match pool.write(owner, mask) {
        Ok(index) => Upload::Published(index),
        Err(reason) => {
            pool.runtime = None;
            pool.retry_after = now + 2000;
            tracing::warn!(reason, "intimacy/handprint: private texture unavailable");
            Upload::Failed
        }
    }
}

/// Only after confirmed detach or destruction. Otherwise upload a blank mask
/// for the old owner, leaving the slot unavailable to any subsequent actor.
pub(crate) fn retire(owner: u32) -> bool {
    let Ok(mut pool) = POOL.try_lock() else {
        return false;
    };
    let Some(pos) = pool.slots.iter().position(|slot| slot.owner == Some(owner)) else {
        return true;
    };
    match pool.write_slot(pos, BLANK) {
        Ok(()) => pool.slots[pos].owner = None,
        Err(reason) => tracing::warn!(reason, "intimacy/handprint: quarantined private texture"),
    }
    true
}
