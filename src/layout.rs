use crate::patch::Edit;
use anyhow::Result;
use iced_x86::{BlockEncoderOptions, code_asm::*};

// RVAs for the exact Windows build identified in main.rs. All code and
// data references stay relative to the image, including under ASLR.
pub const WIDTH: u64 = 0x57bee0;
const W: u32 = 0x847ca4;
const H: u32 = 0x847ca8;
const DPI: u32 = 0x847cac;
const UI_SCALE: u32 = 0x7f301c;
const ITEMS: u32 = 0x808d48;
const COUNT: u32 = 0x808d50;
const SIDE_BAR: u32 = 0x808d70;
const TEXT_ORIGIN: u32 = 0x73dce0;
const HUD_LEFT: u32 = 0x8307c0;
const SET_ORIGIN: u64 = 0x57e270;

// These sites ask for the actual layout bounds. Adjacent calls to the same
// width getter calculate font scale or projection and must keep the real width.
const RIGHT: &[u32] = &[
    0x026cc6, // campaign level and its background
    0x0892f2, // Stats button, tabs, rows, hover and selection
    0x0c24e2, // planning detail panel
    0x16c4bb, // view legend when the bar is hidden
    0x1b7502, // tooltips attached to a toolbar slot
    0x293779, // selected unit / structure information
];
const BAR: &[u32] = &[
    0x3bddf7, // planning, battle and collapsed layouts
    0x3c302b, // midpoint used for the lower button groups
];

fn rel(rva: u32) -> AsmMemoryOperand {
    // A default label has displacement zero and selects RIP-relative addressing.
    ptr(CodeLabel::default()) + rva as i64
}

// Return the one-sided inset in pixels, rounded once. Use only the registers
// clobbered by the game's width getter. Keep the upper lanes of xmm0 zero.
fn pixel_inset(a: &mut CodeAssembler, eighteen: CodeLabel) -> Result<()> {
    let mut done = a.create_label();
    let mut wide = a.create_label();
    let mut subtract = a.create_label();
    a.xorps(xmm0, xmm0)?;
    a.mov(eax, rel(W))?;
    a.mov(ecx, rel(H))?;
    a.test(ecx, ecx)?;
    a.jle(done)?;
    a.add(ecx, ecx)?;
    a.cmp(eax, ecx)?;
    a.jl(done)?; // below 2:1
    a.add(ecx, rel(H))?;
    a.cmp(eax, ecx)?;
    a.jl(wide)?;
    a.imul_3(ecx, rel(H), 21)?;
    a.jmp(subtract)?;
    a.set_label(&mut wide)?;
    a.imul_3(ecx, rel(H), 16)?;
    a.set_label(&mut subtract)?;
    a.imul_3(eax, eax, 9)?;
    a.sub(eax, ecx)?;
    a.movd(xmm0, eax)?;
    a.cvtdq2ps(xmm0, xmm0)?;
    a.divss(xmm0, dword_ptr(eighteen))?;
    a.roundss(xmm0, xmm0, 8)?;
    a.set_label(&mut done)?;
    Ok(())
}

fn width(a: &mut CodeAssembler, eighteen: CodeLabel, both: bool) -> Result<()> {
    pixel_inset(a, eighteen)?;
    a.cvttss2si(ecx, xmm0)?;
    if both {
        a.add(ecx, ecx)?;
    }
    a.mov(eax, rel(W))?;
    a.sub(eax, ecx)?;
    a.mov(ecx, 1)?;
    a.test(eax, eax)?;
    a.cmovg(ecx, eax)?;
    a.movd(xmm0, ecx)?;
    a.cvtdq2ps(xmm0, xmm0)?;
    a.ret()?;
    Ok(())
}

fn logical_inset(a: &mut CodeAssembler, eighteen: CodeLabel) -> Result<()> {
    pixel_inset(a, eighteen)?;
    // Same rounding as layout_toolbar. For a window at least twice as wide
    // as it is tall, min(width / 1280, height / 800) is always height / 800.
    // Preserve xmm1 and xmm2, which carry the text y and background right.
    a.movss(xmm3, rel(DPI))?;
    a.maxss(xmm3, rel(0x6e9e08))?; // 1
    a.movss(xmm4, rel(UI_SCALE))?;
    a.maxss(xmm4, rel(0x6e9e80))?; // 0.25
    a.mulss(xmm3, xmm4)?;
    a.movaps(xmm4, xmm3)?;
    a.minss(xmm4, rel(0x6e9e08))?;
    a.cvtsi2ss(xmm5, dword_ptr(rel(H)))?;
    a.divss(xmm5, rel(0x6e9e00))?; // 800
    a.maxss(xmm5, xmm4)?;
    a.minss(xmm3, xmm5)?;
    a.mulss(xmm3, rel(0x6e9e0c))?; // 16
    a.roundss(xmm3, xmm3, 11)?; // truncate
    a.mulss(xmm3, rel(0x6e9e10))?; // 1/16
    a.maxss(xmm3, rel(0x6e9e14))?; // 0.5
    a.divss(xmm0, xmm3)?;
    a.ret()?;
    Ok(())
}

fn translate_bar(a: &mut CodeAssembler, inset: CodeLabel) -> Result<()> {
    let mut finish = a.create_label();
    let mut next = a.create_label();
    let mut skip_right = a.create_label();
    let mut items = a.create_label();
    a.call(inset)?;
    a.movd(eax, xmm0)?;
    a.test(eax, eax)?;
    a.je(finish)?;
    // The four return values in xmm13 are left, top, right and bottom.
    a.shufps(xmm0, xmm0, 0x44)?;
    a.addps(xmm13, xmm0)?;
    a.movups(xmm1, rel(SIDE_BAR))?;
    a.movaps(xmm2, xmm1)?;
    a.unpckhpd(xmm2, xmm2)?;
    a.ucomiss(xmm2, xmm1)?;
    a.jbe(items)?;
    a.addps(xmm1, xmm0)?;
    a.movups(rel(SIDE_BAR), xmm1)?;
    a.set_label(&mut items)?;
    a.mov(rax, rel(ITEMS))?;
    a.mov(rcx, rel(COUNT))?;
    a.test(rcx, rcx)?;
    a.jle(finish)?;
    // Entries are rebuilt on every layout pass. Text-only entries store
    // just an origin with zero in the right and bottom fields.
    a.set_label(&mut next)?;
    a.movss(xmm1, ptr(rax))?;
    a.movss(xmm2, ptr(rax + 8))?;
    a.ucomiss(xmm2, xmm1)?;
    a.jbe(skip_right)?;
    a.addss(xmm2, xmm0)?;
    a.movss(ptr(rax + 8), xmm2)?;
    a.set_label(&mut skip_right)?;
    a.addss(xmm1, xmm0)?;
    a.movss(ptr(rax), xmm1)?;
    a.add(rax, 0x70)?;
    a.dec(rcx)?;
    a.jne(next)?;
    a.set_label(&mut finish)?;
    a.mov(rax, qword_ptr(rsp + 0x7e8))?; // displaced instruction
    a.jmp(0x3c33f0u64)?;
    Ok(())
}

type Branch = (u32, u32, CodeLabel);

fn anchored_controls(
    a: &mut CodeAssembler,
    inset: CodeLabel,
    branches: &mut Vec<Branch>,
) -> Result<()> {
    // Only xmm5 is scratch at the adjustment sites. Preserve the other
    // registers and flags around the inset calculation, including the two
    // index registers used by the label array.
    let mut delta = a.create_label();
    a.set_label(&mut delta)?;
    a.pushfq()?;
    a.push(rax)?;
    a.push(rcx)?;
    a.sub(rsp, 0x50)?;
    a.movaps(ptr(rsp + 0x20), xmm0)?;
    a.movaps(ptr(rsp + 0x30), xmm3)?;
    a.movaps(ptr(rsp + 0x40), xmm4)?;
    a.call(inset)?;
    a.movaps(xmm5, xmm0)?;
    a.movaps(xmm4, ptr(rsp + 0x40))?;
    a.movaps(xmm3, ptr(rsp + 0x30))?;
    a.movaps(xmm0, ptr(rsp + 0x20))?;
    a.add(rsp, 0x50)?;
    a.pop(rcx)?;
    a.pop(rax)?;
    a.popfq()?;
    a.ret()?;

    let mut adjust =
        |site: u32, len: u32, emit: fn(&mut CodeAssembler) -> Result<()>| -> Result<()> {
            let mut label = a.create_label();
            a.set_label(&mut label)?;
            a.lea(rsp, ptr(rsp - 0x30))?;
            a.movaps(ptr(rsp + 0x20), xmm5)?;
            a.call(delta)?;
            emit(a)?;
            a.movaps(xmm5, ptr(rsp + 0x20))?;
            a.lea(rsp, ptr(rsp + 0x30))?;
            a.jmp(u64::from(site + len))?;
            branches.push((site, site + len, label));
            Ok(())
        };
    // Tutorial and new-unit cards start at x=16. Shift the destination
    // before interpolation so the centered intro and shared close hitbox
    // stay aligned. The next branch uses the flags from before this load.
    adjust(0x2fa588, 7, |a| {
        a.movaps(xmm7, rel(0x6ed550))?;
        a.addss(xmm7, xmm5)?;
        Ok(())
    })?;

    // Loadout subtracts 48 twice before dividing the row into seven slots.
    for site in [0x1071fc, 0x2c80a9] {
        adjust(site, 8, |a| {
            a.movss(xmm0, rel(0x6ea7d8))?;
            a.subss(xmm0, xmm5)?;
            Ok(())
        })?;
    }
    for site in [0x107350, 0x107427] {
        adjust(site, 9, |a| {
            a.addss(xmm9, rel(0x6ea818))?;
            a.addss(xmm9, xmm5)?;
            Ok(())
        })?;
    }
    adjust(0x38323b, 10, |a| {
        a.addss(xmm8, xmm10)?;
        a.addss(xmm8, xmm10)?;
        a.subss(xmm8, xmm5)?;
        a.subss(xmm8, xmm5)?;
        Ok(())
    })?;
    adjust(0x3833d8, 9, |a| {
        a.addss(xmm1, xmm2)?;
        a.addss(xmm1, xmm5)?;
        a.addss(xmm8, xmm1)?;
        Ok(())
    })?;
    // Back button, title, label origins, and the width available to text.
    adjust(0x29b258, 7, |a| {
        a.movaps(xmm1, rel(0x6ecf50))?;
        a.shufps(xmm5, xmm5, 0x44)?;
        a.addps(xmm1, xmm5)?;
        Ok(())
    })?;
    adjust(0x2c717a, 8, |a| {
        a.movq(xmm0, qword_ptr(rel(0x6ed140)))?;
        a.addss(xmm0, xmm5)?;
        Ok(())
    })?;
    for site in [0x2c786d, 0x2c7bb8, 0x2c8920, 0x2cad29, 0x2cbb5e] {
        adjust(site, 7, |a| {
            a.addss(xmm5, rel(0x6ea818))?;
            a.movss(ptr(rcx + rax * 8), xmm5)?;
            Ok(())
        })?;
    }
    adjust(0x2c7767, 8, |a| {
        a.movss(xmm2, rel(0x6ea7d8))?;
        a.subss(xmm2, xmm5)?;
        a.subss(xmm2, xmm5)?;
        Ok(())
    })?;
    for site in [0x2c7c56, 0x2c7e4a] {
        adjust(site, 8, |a| {
            a.addss(xmm6, rel(0x6ea818))?;
            a.addss(xmm6, xmm5)?;
            Ok(())
        })?;
    }
    for site in [0x2c7c85, 0x2c7e7a] {
        adjust(site, 8, |a| {
            a.movss(xmm1, rel(0x6ea3d0))?;
            a.subss(xmm1, xmm5)?;
            Ok(())
        })?;
    }
    Ok(())
}

pub fn assemble(base: u32) -> Result<(Vec<u8>, Vec<Edit>)> {
    let mut a = CodeAssembler::new(64)?;
    let mut eighteen = a.create_label();
    let mut twelve = a.create_label();
    let mut inset = a.create_label();
    let mut right = a.create_label();
    let mut bar = a.create_label();
    let mut translate = a.create_label();
    let mut origin = a.create_label();
    let mut back = a.create_label();

    a.set_label(&mut right)?;
    width(&mut a, eighteen, false)?;
    a.set_label(&mut bar)?;
    width(&mut a, eighteen, true)?;
    a.set_label(&mut inset)?;
    logical_inset(&mut a, eighteen)?;
    a.set_label(&mut translate)?;
    translate_bar(&mut a, inset)?;

    // Move the top-left readout in both Sokol and the game's font renderer.
    // Both use a 16-logical-pixel cell. Keep their full-screen canvas.
    a.set_label(&mut origin)?;
    a.call(inset)?;
    a.mulss(xmm0, rel(0x6e9e10))?;
    a.addss(xmm0, rel(0x6e9e08))?;
    a.movss(rel(TEXT_ORIGIN), xmm0)?;
    a.call(SET_ORIGIN)?;
    a.jmp(0x510873u64)?;
    a.set_label(&mut back)?;
    a.call(inset)?;
    a.addss(xmm2, xmm0)?;
    a.addss(xmm0, dword_ptr(twelve))?;
    a.movss(rel(HUD_LEFT), xmm0)?;
    a.jmp(0x510355u64)?;
    let mut branches = vec![
        (0x3c33e8, 0x3c33f0, translate),
        (0x510864, 0x510873, origin),
        (0x51034b, 0x510355, back),
    ];
    anchored_controls(&mut a, inset, &mut branches)?;
    a.set_label(&mut twelve)?;
    a.dd(&[12f32.to_bits()])?;
    a.set_label(&mut eighteen)?;
    a.dd(&[18f32.to_bits()])?;

    let compiled = a.assemble_options(
        base.into(),
        BlockEncoderOptions::RETURN_NEW_INSTRUCTION_OFFSETS,
    )?;
    let mut edits = vec![];
    for (sites, label) in [(RIGHT, right), (BAR, bar)] {
        let target = u32::try_from(compiled.label_ip(&label)?)?;
        for &site in sites {
            edits.push(Edit {
                site,
                end: site + 5,
                target,
                call: true,
            });
        }
    }
    for (site, end, label) in branches {
        let target = u32::try_from(compiled.label_ip(&label)?)?;
        edits.push(Edit {
            site,
            end,
            target,
            call: false,
        });
    }
    Ok((compiled.inner.code_buffer, edits))
}
