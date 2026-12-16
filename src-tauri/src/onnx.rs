//! The process-wide ONNX Runtime environment.
//!
//! Since ort 2.0.0-rc.15 every session is created in an explicit
//! [`Environment`], and parakeet-rs 0.5 refuses to load a model without one.
//! ONNX Runtime expects a single environment per process, so face detection,
//! face identity, frame interpolation and Parakeet TDT all share this one.

use ort::environment::Environment;
use std::sync::LazyLock;

static ENVIRONMENT: LazyLock<Result<Environment, String>> = LazyLock::new(|| {
    ort::init()
        .with_name("ai-media-cutter")
        .build()
        .map_err(|e| format!("Failed to start ONNX Runtime: {e}"))
});

/// Returns the shared environment, creating it on first use. It lives until
/// the process exits; a failure to create it is cached and returned each time.
pub(crate) fn environment() -> Result<Environment, String> {
    ENVIRONMENT.clone()
}
