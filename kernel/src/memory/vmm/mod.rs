use alloc::vec::Vec;
use bitflags::bitflags;

use crate::{
    HHDM_REQUEST, align_up, arch::{Arch, Processor}, early_init_pagemap, memory::slab::{slab_alloc, slab_dealloc}, println, util::Once,
};

bitflags! {
    #[derive(PartialEq, Clone, Copy)]
    pub struct VMMFlags: u8 {
        const WRITE = 1 << 0;
        const EXECUTABLE = 1 << 1;
        const GLOBAL = 1 << 2;
        const USER = 1 << 3;
        const NOCACHE = 1 << 4;
    }
}

pub struct VMMRegion {
    next: Option<*mut VMMRegion>,
    base: usize,
    length: usize,
    flags: VMMFlags,
}

impl VMMRegion {
    pub fn new(base: usize, length: usize, flags: VMMFlags) -> *mut VMMRegion {
        let ne = slab_alloc(size_of::<VMMRegion>())
            .unwrap()
            .cast::<VMMRegion>();
        unsafe {
            ne.write(VMMRegion {
                next: None,
                base,
                length,
                flags,
            });
        }
        ne
    }
}
pub struct Pagemap {
    pub arch_page: *mut u64,
    khead: Option<*mut VMMRegion>,
    uhead: Option<*mut VMMRegion>,
}
pub static mut kermap: Option<Pagemap> = None;
impl Pagemap {
    pub fn new(

    ) -> Self {
        let z = max_hhdm_phy_and_kernelsz.get().expect("looks like your stupid mia");
        let kernel_region = VMMRegion::new(
        crate::KERNELADDR_REQUEST.response().unwrap().virtual_base as usize,
        z.1,
        VMMFlags::GLOBAL | VMMFlags::EXECUTABLE,
    );
    let hhdm_region = VMMRegion::new(
        HHDM_REQUEST.response().unwrap().offset as usize,
        z.0,
        VMMFlags::GLOBAL | VMMFlags::EXECUTABLE | VMMFlags::WRITE,
    );
    let t = Processor::pagetable_init(z.0, z.1);
    unsafe {
        (*hhdm_region).next = Some(kernel_region);
    }
    Pagemap {
        arch_page: t,
        khead: Some(hhdm_region),
        uhead: None
    }
    }
    fn calculate_region_location(
        &self,
        amount: usize,
    ) -> Result<(usize, *mut VMMRegion, *mut VMMRegion), &'static str> {
        let mut cur: Option<*mut VMMRegion> = self.khead;
        let mut prev: Option<*mut VMMRegion> = None;
        while cur.is_some() {
            if prev.is_none() {
                prev = cur;
                cur = unsafe { cur.unwrap().read().next };
                continue;
            }
            let w = unsafe { prev.unwrap().read() };
            let q = unsafe { cur.unwrap().read() };
            let calculation = q.base.saturating_sub(w.base + w.length);
            if calculation
                >= (align_up(amount as u64, Processor::PAGE_SIZE as u64) as usize
                    + Processor::PAGE_SIZE as usize)
            {
                return Ok((w.base + w.length, prev.unwrap(), cur.unwrap()));
            } else {
                prev = cur;
                cur = unsafe { cur.unwrap().read().next };
                continue;
            }
        }
        return Err("could not find vmm region");
    }
    pub fn vmm_alloc_with_phys(
        &self,
        amount: usize,
        flags: VMMFlags,
        pa: Vec<u64>,
    ) -> Result<*mut (), &'static str> {
        if flags.contains(VMMFlags::USER) {
            panic!("todo")
        } else {
            let cal = self.calculate_region_location(amount).unwrap();
            let e = VMMRegion::new(
                cal.0,
                align_up(amount as u64, Processor::PAGE_SIZE as u64) as usize,
                flags,
            );
            unsafe {
                (*cal.1).next = Some(e);
            }
            unsafe {
                (*e).next = Some(cal.2);
            }
            let info = unsafe { e.read() };
            self.arch_map_region(info.base, info.length, pa, flags);
            return Ok(core::ptr::without_provenance_mut::<()>(info.base));
        }
        panic!("gg");
    }
    // WARNING: UNMAPPED POINTER
    pub fn vmm_alloc_without_backing(
        &self,
        amount: usize,
        flags: VMMFlags,
    ) -> Result<*mut (), &'static str> {
        if flags.contains(VMMFlags::USER) {
            panic!("todo")
        } else {
            let cal = self.calculate_region_location(amount).unwrap();
            let e = VMMRegion::new(
                cal.0,
                align_up(amount as u64, Processor::PAGE_SIZE as u64) as usize,
                flags,
            );
            unsafe {
                (*cal.1).next = Some(e);
            }
            unsafe {
                (*e).next = Some(cal.2);
            }
            let info = unsafe { e.read() };
            return Ok(core::ptr::without_provenance_mut::<()>(info.base));

        }
        panic!("uhm meow");
    }
    pub fn vmm_alloc(&self, amount: usize, flags: VMMFlags) -> Result<*mut (), &'static str> {
        if flags.contains(VMMFlags::USER) {
            panic!("todo")
        } else {
            let cal = self.calculate_region_location(amount).unwrap();
            let e = VMMRegion::new(
                cal.0,
                align_up(amount as u64, Processor::PAGE_SIZE as u64) as usize,
                flags,
            );
            unsafe {
                (*cal.1).next = Some(e);
            }
            unsafe {
                (*e).next = Some(cal.2);
            }
            let info = unsafe { e.read() };
            self.arch_map_region_alloc(info.base, info.length, flags);
            return Ok(core::ptr::without_provenance_mut::<()>(info.base));
        }
    }
    pub fn vmm_dealloc(&mut self, base: *mut (), user_allocated: bool) {
        if base.is_null() {
            return;
        }
        if !user_allocated {
            let mut prev: Option<*mut VMMRegion> = None;
            let mut cur = self.khead;

            while cur.is_some() {
                let current = cur.unwrap();
                if unsafe { current.read().base } == base.addr() {
                    // do unmap and dealloc
                    let info = unsafe { current.read() };
                    self.arch_unmap_region(info.base, info.length);
                    if let Some(yo) = prev {
                        unsafe {
                            (*yo).next = (*current).next;
                        };
                    } else {
                        self.khead = unsafe { (*current).next };
                    }
                    slab_dealloc(current.cast());
                    return;
                } else {
                    prev = cur;
                    cur = unsafe { current.read().next };
                    continue;
                }
            }
        } else {
            panic!("todo");
        }
    }
}
pub static max_hhdm_phy_and_kernelsz: Once<(usize, usize)> = Once::new();
pub fn vmm_init() {
    let shit = Processor::pt_early_init();
    let kernel_region = VMMRegion::new(
        crate::KERNELADDR_REQUEST.response().unwrap().virtual_base as usize,
        shit.1,
        VMMFlags::GLOBAL | VMMFlags::EXECUTABLE,
    );
    let hhdm_region = VMMRegion::new(
        HHDM_REQUEST.response().unwrap().offset as usize,
        shit.0,
        VMMFlags::GLOBAL | VMMFlags::EXECUTABLE | VMMFlags::WRITE,
    );
    max_hhdm_phy_and_kernelsz.call_once(|| (shit.0, shit.1));
    unsafe {
        (*hhdm_region).next = Some(kernel_region);
    }
    unsafe {
        kermap = Some(Pagemap {
            arch_page: Processor::get_root_table(),
            khead: Some(hhdm_region),
            uhead: None,
        })
    }
}
pub fn vmm_ap_init() {
    early_init_pagemap!().switch_to_pagemap();
}