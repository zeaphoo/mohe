//! GraphicElm, port of GraphicElm.java.
//!
//! Java: `class GraphicElm extends CircuitElm { int getPostCount() { return 0; } }`
//! Rust has no inheritance here; TextElm (text_elm.rs) and BoxElm (box_elm.rs)
//! replicate this contract directly: `post_count() == 0`, no electrical behavior.

/// Marker for the Java GraphicElm base class (no posts, no electrical behavior).
pub struct GraphicElm;

impl GraphicElm {
    // Java GraphicElm.getPostCount
    pub fn post_count() -> usize {
        0
    }
}
