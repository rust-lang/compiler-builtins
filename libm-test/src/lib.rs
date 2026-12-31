#![cfg_attr(f16_enabled, feature(f16))]
#![cfg_attr(f128_enabled, feature(f128))]
#![allow(clippy::unusual_byte_groupings)] // sometimes we group by sign_exp_sig
#![allow(unstable_name_collisions)] // FIXME(float_masks): remove when stable

pub mod builtins_wrapper;
pub mod domain;
pub mod generate;
#[cfg(feature = "build-mpfr")]
pub mod mpfloat;
mod num;
pub mod op;
mod precision;
mod run_cfg;
mod test_traits;

use std::env;
use std::fs::File;
use std::io::{LineWriter, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::SystemTime;

pub use libm::support::{Float, Int, IntTy, MinInt};
// Dev deps can't be optional, needed to avoid unused warnings
#[cfg(feature = "build-musl")]
use musl_math_sys as _;
pub use num::{FloatExt, linear_ints, logspace};
pub use op::{
    Arg0, Arg1, Arg2, BaseName, Group, Identifier, MathOp, OpCFn, OpCRet, OpRustArgs, OpRustFn,
    OpRustRet, Ret0, Ret1, Ty,
};
pub use precision::{MaybeOverride, SpecialCase, default_ulp};
use run_cfg::extensive_max_iterations;
pub use run_cfg::{
    CheckBasis, CheckCtx, EXTENSIVE_ENV, GeneratorKind, bigint_fuzz_iteration_count,
    skip_extensive_test,
};
use serde_json::{Value, json};
pub use test_traits::{CheckOutput, Tuple, TupleCall};

use crate::generate::random::{SEED_ENV, seed};

/// Name of the current function.
#[macro_export]
macro_rules! function {
    () => {{
        fn f() {}
        std::any::type_name_of_val(&f)
            .strip_suffix("::f")
            .unwrap_or("")
            .trim_end_matches("::{{closure}}")
    }};
}

/// Result type for tests is usually from `anyhow`. Most times there is no success value to
/// propagate.
pub type TestResult<T = (), E = anyhow::Error> = Result<T, E>;

/// True if `EMULATED` is set and nonempty. Used to determine how many iterations to run.
pub const fn emulated() -> bool {
    match option_env!("EMULATED") {
        Some(s) if s.is_empty() => false,
        None => false,
        Some(_) => true,
    }
}

/// True if `CI` is set and nonempty.
pub const fn ci() -> bool {
    match option_env!("CI") {
        Some(s) if s.is_empty() => false,
        None => false,
        Some(_) => true,
    }
}

/// Print to stderr and additionally log it to `target/test-log.jsonl`. This is useful for saving
/// output that would otherwise be consumed by the test harness.
pub fn test_log(v: &Value) {
    /// Handle to a file opened in append mode, unless a suitable path can't be determined.
    static OUTFILE1: Mutex<Option<LineWriter<File>>> = Mutex::new(None);
    let mut guard = OUTFILE1.lock().unwrap();
    if guard.is_none() {
        // If the target directory is overridden, use that environment variable. Otherwise, save
        // at the default path `{workspace_root}/target`.
        let target_dir = match env::var("CARGO_TARGET_DIR") {
            Ok(s) => PathBuf::from(s),
            Err(_) => {
                let Ok(x) = env::var("CARGO_MANIFEST_DIR") else {
                    return;
                };

                PathBuf::from(x).join("../target")
            }
        };
        let outfile = target_dir.join("test-log.jsonl");

        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap();
        let cargo_features = env!("CFG_CARGO_FEATURES").split(",").collect::<Vec<_>>();
        let target_features = env!("CFG_TARGET_FEATURES").split(",").collect::<Vec<_>>();

        let j = json! {{
            "kind": "setup",
            "timestamp": now.as_secs(),
            "arch": env::consts::ARCH,
            "os": env::consts::OS,
            "bits": usize::BITS,
            "emulated": emulated(),
            "ci": ci(),
            "cargo_features": cargo_features,
            "opt_level": env!("CFG_OPT_LEVEL"),
            "extensive_iterations": extensive_max_iterations(),
            "target_features": target_features,
            SEED_ENV: seed().1,
        }};

        let f = File::options()
            .create(true)
            .append(true)
            .open(outfile)
            .expect("failed to open logfile");
        let mut f = LineWriter::new(f);
        writeln!(&mut f, "{j}").unwrap();

        *guard = Some(f);
    };
    let f = guard.as_mut().unwrap();

    eprintln!("{v}");
    writeln!(f, "{v}").unwrap();
}
