//! Dependency-free packed structural arenas for Lucash and other hosts.

pub mod float_rows;
pub mod packed_arena;
pub mod packed_terms;

pub use self::float_rows::{FloatRows, MAX_FLOAT_WIDTH, MAX_ROW_SPAN, MAX_SELECTED_ROWS};
pub use self::packed_arena::PackedArena;
pub use self::packed_terms::{
    CacheAdmission, ExternalKey, MAX_DEEP_DEPTH, MAX_DEPTH, MemoryUsage, PackedTerms, Shape, Term,
    TermKey,
};
