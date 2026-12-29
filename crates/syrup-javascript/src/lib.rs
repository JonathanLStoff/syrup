//! Runs small JavaScript scripts, for macros, preset automation and expressions.
//!
//! ```
//! use syrup_core::json::json;
//! use syrup_javascript::{JavascriptEngine, Settings};
//!
//! let mut engine = JavascriptEngine::new(Settings::default())?;
//! engine.register("synth.setCutoff", |values| {
//!     let hertz = values.first().and_then(|value| value.as_f64());
//!     hertz.map(|hertz| json!(hertz.min(20_000.0))).ok_or("a number is missing".to_owned())
//! })?;
//! engine.set("velocity", json!(0.5))?;
//! assert_eq!(engine.run("synth.setCutoff(1000 * velocity)")?, json!(500));
//!
//! engine.run("function double(x) { return 2 * x }")?;
//! assert_eq!(engine.call("double", &[json!(21)])?, json!(42));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod convert;
mod engine;
mod interpreter;

pub use engine::{JavascriptEngine, ScriptError, Settings};
