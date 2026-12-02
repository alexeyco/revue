//! The revue review engine. The binary (`src/main.rs`) is the composition
//! root; this library target lets the binary, the tests, and the benchmarks
//! share one compilation of the engine.

pub mod adapters;
pub mod core;
