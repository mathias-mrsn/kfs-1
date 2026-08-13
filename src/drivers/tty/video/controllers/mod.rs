//! Wrappers around the 4 VGA register blocks accessed via I/O ports.
//!
//! `crtc` (cursor, HW scroll, geometry), `attrc` (palette, blink/intensity
//! bit), `dac` (256-entry RGB palette), `gfxc` (VRAM memory mapping).
//! Independent from one another; orchestrated by `vgacon.rs`.

pub(super) mod attrc;
pub(super) mod crtc;
pub(super) mod dac;
pub(super) mod gfxc;
