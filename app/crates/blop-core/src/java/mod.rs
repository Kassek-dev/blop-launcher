//! Java runtimes (ADR-0008): Mojang's runtime first; Adoptium fallback and system Java come later (S-4 plan B).

pub mod mojang;

pub use mojang::ensure_runtime;
