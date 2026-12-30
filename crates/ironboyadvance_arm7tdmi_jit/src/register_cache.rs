const HOST_REGISTER_BASE: u8 = 23;

#[derive(Debug, Clone, Copy)]
struct CachedRegister {
    guest_register: u32,
    changed: bool,
}

#[derive(Default)]
pub struct RegisterCache {
    slots: [Option<CachedRegister>; 6],
}

impl RegisterCache {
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
                    changed: false,
                });
                return Some(HOST_REGISTER_BASE + i as u8);
            }
        }

        None
    }

    pub fn mark_changed(&mut self, guest_register: u32) {
        for slot in self.slots.iter_mut() {
            if let Some(slot) = slot
                && slot.guest_register == guest_register
            {
                slot.changed = true;
            }
        }
    }
}
