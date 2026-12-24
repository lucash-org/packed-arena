//! Dependency-free packed structural arenas for Lucash and other hosts.

pub mod packed_arena;
pub mod packed_terms;

pub use self::packed_arena::PackedArena;
pub use self::packed_terms::{
    CacheAdmission, ExternalKey, MAX_DEEP_DEPTH, MAX_DEPTH, MemoryUsage, PackedTerms, Shape, Term,
    TermKey,
};
