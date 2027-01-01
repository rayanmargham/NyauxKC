use alloc::vec::Vec;
use alloc::vec;
use bytemuck::{Pod, Zeroable};

use crate::{memory::vmm::Pagemap, println, vfs::{ROOTFS, lookup}};

type Elf64_Addr = u64;
type Elf64_Half = u16;
type Elf64_Off = u64;
type Elf64_Sword = i32;
type Elf64_Word = u32;
type Elf64_Xword = u64;
type Elf64_Sxword = i64;

#[repr(C, packed)]
#[derive(Pod, Clone, Copy, Zeroable)]
struct elf_ehdr {
    e_ident: [u8; 16],
    e_type: Elf64_Half,
    e_machine: Elf64_Word,
    e_entry: Elf64_Addr,
    e_phoff: Elf64_Off,
    e_shoff: Elf64_Off,
    e_flags: Elf64_Word,
    e_ehsize: Elf64_Half,
    e_phentsize: Elf64_Half,
    e_phnum: Elf64_Half,
    e_shentsize: Elf64_Half,
    e_shnum: Elf64_Half,
    e_shstrndx: Elf64_Half
}
impl Pagemap {
    pub fn load_elf_into_pagemap_with_path(&mut self, path: &str) -> Result<(), &'static str>{
        let v = ROOTFS.get().unwrap().lock_read();
        let innervnode = v.inner_root_vnode();
        drop(v);
        let elf_vnode = lookup(innervnode, path).ok_or("no elf")?;
        let l = elf_vnode.lock_read();
        let mut elf_hdr_bytes = vec![0; size_of::<elf_ehdr>()];
        let bytes_read = l.v_data.read(&mut elf_hdr_bytes[0..size_of::<elf_ehdr>()], 0);
        println!("{}", bytes_read);
        let elf_ehdr = bytemuck::from_bytes::<elf_ehdr>(&elf_hdr_bytes);
        println!("found {:?} in elf", &elf_ehdr.e_ident[0..4]);
        todo!()
    }
}