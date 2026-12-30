const HOST_REGISTER_BASE: u8 = 23;

#[derive(Debug, Clone, Copy)]
struct CachedRegister {
    guest_register: u32,
    dirty: bool,
}

#[derive(Default)]
pub struct RegisterCache {
    slots: [Option<CachedRegister>; 5],
}

impl RegisterCache {
    pub fn is_full(&self) -> bool {
        self.slots.iter().all(Option::is_some)
    }

    pub fn host_register(&self, guest_register: u32) -> Option<u8> {
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(slot) = slot
                && slot.guest_register == guest_register
            {
                return Some(HOST_REGISTER_BASE + i as u8);
            }
        }

        None
    }

    pub fn dirty_host_register(&self, guest_register: u32) -> Option<u8> {
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(slot) = slot
                && slot.guest_register == guest_register
                && slot.dirty
            {
                return Some(HOST_REGISTER_BASE + i as u8);
            }
        }

        None
    }

    pub fn remove(&mut self, guest_register: u32) {
        for slot in self.slots.iter_mut() {
            if let Some(cached) = slot
                && cached.guest_register == guest_register
            {
                *slot = None;
            }
        }
    }

    pub fn add(&mut self, guest_register: u32) -> Option<u8> {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(CachedRegister {
                    guest_register,
                    dirty: false,
                });
                return Some(HOST_REGISTER_BASE + i as u8);
            }
        }

        None
    }

    pub fn mark_dirty(&mut self, guest_register: u32) {
        for slot in self.slots.iter_mut() {
            if let Some(slot) = slot
                && slot.guest_register == guest_register
            {
                slot.dirty = true;
            }
        }
    }
}
