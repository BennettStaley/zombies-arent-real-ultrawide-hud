use crate::layout;
use anyhow::{Result, ensure};
use iced_x86::{Decoder, DecoderOptions};
use pelite::{
    image::*,
    pe64::{Pe, PeFile, headers_mut},
};
use std::mem::size_of;

// A direct branch at an identified instruction boundary. No changes to the
// framebuffer getters themselves, their imports, or any world-space call.
pub struct Edit {
    pub site: u32,
    pub end: u32,
    pub target: u32,
    pub call: bool,
}

impl Edit {
    fn apply(&self, image: &mut [u8]) -> Result<()> {
        let pe = PeFile::from_bytes(image)?;
        let start = pe.rva_to_file_offset(self.site)?;
        let end = pe.rva_to_file_offset(self.end)?;
        let window = &mut image[start..end];
        ensure!(window.len() >= 5);
        let mut decoder = Decoder::with_ip(64, window, self.site.into(), DecoderOptions::NONE);
        for op in &mut decoder {
            ensure!(!op.is_invalid(), "Invalid instruction at {:x}", self.site);
            if self.call {
                ensure!(
                    op.code() == iced_x86::Code::Call_rel32_64
                        && op.near_branch_target() == layout::WIDTH
                );
            }
        }
        window.fill(0x90);
        window[0] = if self.call { 0xe8 } else { 0xe9 };
        let delta = i32::try_from(self.target as i64 - (self.site as i64 + 5))?;
        window[1..5].copy_from_slice(&delta.to_le_bytes());
        Ok(())
    }
}

pub fn build(original: &[u8]) -> Result<Vec<u8>> {
    let pe = PeFile::from_bytes(original)?;
    let optional = pe.optional_header();
    let base = optional.SizeOfImage;
    let (code, edits) = layout::assemble(base)?;
    let size = u32::try_from(code.len())?;
    let raw_size = size.next_multiple_of(optional.FileAlignment);
    // A changed file cannot retain the publisher's signature. Leave the signed
    // original intact in the backup and emit an unsigned local copy.
    let cert = pe.data_directory()[IMAGE_DIRECTORY_ENTRY_SECURITY];
    let raw = cert.VirtualAddress;
    ensure!(raw as usize + cert.Size as usize == original.len());
    ensure!(
        pe.section_headers()
            .iter()
            .map(|s| s.file_range().end)
            .max()
            == Some(raw)
    );
    ensure!(raw.is_multiple_of(optional.FileAlignment));
    let new_header = pe.dos_header().e_lfanew as usize
        + size_of::<u32>()
        + size_of::<IMAGE_FILE_HEADER>()
        + pe.file_header().SizeOfOptionalHeader as usize
        + pe.file_header().NumberOfSections as usize * size_of::<IMAGE_SECTION_HEADER>();
    let header_end = new_header + size_of::<IMAGE_SECTION_HEADER>();
    ensure!(header_end <= optional.SizeOfHeaders as usize);
    ensure!(original[new_header..header_end].iter().all(|&b| b == 0));
    let section = IMAGE_SECTION_HEADER {
        Name: *b".hud\0\0\0\0",
        VirtualSize: size,
        VirtualAddress: base,
        SizeOfRawData: raw_size,
        PointerToRawData: raw,
        PointerToRelocations: 0,
        PointerToLinenumbers: 0,
        NumberOfRelocations: 0,
        NumberOfLinenumbers: 0,
        Characteristics: IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ,
    };
    let mut out = original[..raw as usize].to_vec();
    for edit in &edits {
        edit.apply(&mut out)?;
    }
    out.extend_from_slice(&code);
    out.resize((raw + raw_size) as usize, 0);
    out[new_header..header_end].copy_from_slice(dataview::bytes(&section));
    PeFile::from_bytes(&out)?;
    // SAFETY: pelite validated the headers immediately above. Only the
    // previously checked, unused section table slot is added.
    let (_, nt, directories, _) = unsafe { headers_mut(&mut out) };
    nt.FileHeader.NumberOfSections += 1;
    nt.OptionalHeader.SizeOfImage = (base + size).next_multiple_of(optional.SectionAlignment);
    nt.OptionalHeader.SizeOfCode += raw_size;
    directories[IMAGE_DIRECTORY_ENTRY_SECURITY] = IMAGE_DATA_DIRECTORY {
        VirtualAddress: 0,
        Size: 0,
    };
    let pe = PeFile::from_bytes(&out)?;
    ensure!(pe.rva_to_file_offset(base)? == raw as usize);
    for edit in edits {
        let offset = pe.rva_to_file_offset(edit.site)?;
        let op =
            Decoder::with_ip(64, &out[offset..], edit.site.into(), DecoderOptions::NONE).decode();
        ensure!(op.near_branch_target() == edit.target as u64);
        ensure!((base..base + size).contains(&edit.target));
    }
    let checksum = pe.headers().check_sum();
    // SAFETY: validation above includes the new section.
    unsafe { headers_mut(&mut out) }.1.OptionalHeader.CheckSum = checksum;
    Ok(out)
}
