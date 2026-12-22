//! The shader programs of the port, compiled from WGSL at build time.
//!
//! The files in `wgsl/ipr` are IPR's own (MIT, see `wgsl/ipr/LICENSE`). The others are written for
//! this port. Every resource sits at the register with the number of its WGSL binding: textures and
//! storage buffers at `t<n>`, storage textures at `u<n>`, samplers at `s<n>`.

/// Which stage a program belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Vertex,
    Pixel,
    Compute,
}

/// One compiled entry point.
pub struct Program {
    pub name: &'static str,
    pub stage: Stage,
    /// Direct3D 11 bytecode, shader model 5.0. Empty when built for another system.
    pub dxbc: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/programs.rs"));
