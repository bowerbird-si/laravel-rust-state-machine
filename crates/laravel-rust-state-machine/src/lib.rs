//! Rust port of symfony/workflow: TODO: one sentence on what laravel-rust-state-machine does.
//!
//! Upstream: <https://github.com/symfony/workflow>
//!
//! ```
//! assert_eq!(laravel_rust_state_machine::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_state_machine::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
