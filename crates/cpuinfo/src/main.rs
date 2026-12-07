//! Getting the list of CPU flags when running in qemu is tricky (no cpuinfo), so we
//! just roll our own.
//!
//! Needed list collected from `rg -o -I 'target_feature.*".*"' | sort | uniq`

#![cfg_attr(
    any(target_arch = "loongarch32", target_arch = "loongarch64"),
    feature(stdarch_loongarch_feature_detection)
)]
#![cfg_attr(
    any(target_arch = "riscv32", target_arch = "riscv64"),
    feature(stdarch_riscv_feature_detection)
)]

use std::collections::BTreeSet;
use std::error::Error as StdError;
use std::fmt::Write;

macro_rules! feature {
    (aarch64, $feat:tt, $features:ident) => {
        feature!(
            @inner
            $features,
            cfg(target_arch = "aarch64"),
            is_aarch64_feature_detected,
            $feat,
        );
    };
    (arm, $feat:tt, $features:ident) => {
        feature!(
            @inner
            $features,
            cfg(target_arch = "arm"),
            is_arm_feature_detected,
            $feat,
        );
    };
    (loongarch, $feat:tt, $features:ident) => {
        feature!(
            @inner
            $features,
            cfg(any(target_arch = "loongarch32", target_arch = "loongarch64")),
            is_loongarch_feature_detected,
            $feat,
        );
    };
    (riscv, $feat:tt, $features:ident) => {
        feature!(
            @inner
            $features,
            cfg(any(target_arch = "riscv32", target_arch = "riscv64")),
            is_riscv_feature_detected,
            $feat,
        );
    };
    (sparc, $feat:tt, $features:ident) => {
        feature!(
            @inner
            $features,
            cfg(any(target_arch = "sparc", target_arch = "sparc64")),
            is_sparc_feature_detected,
            $feat,
        );
    };
    (x86, $feat:tt, $features:ident) => {
        feature!(
            @inner
            $features,
            cfg(any(target_arch = "x86", target_arch = "x86_64")),
            is_x86_feature_detected,
            $feat,
        );
    };
    (@inner $features:ident, $cfg:meta, $mac:ident, $feat:tt,) => {
        #[$cfg]
        {
            if cfg!(target_feature = $feat) {
                let new = $features.enabled.insert($feat);
                assert!(new, "feature {} was repeated", $feat);
            }
            if std::arch::$mac!($feat) {
                let new = $features.machine.insert($feat);
                assert!(new, "feature {} was repeated", $feat);
            }
        }
    };
}

fn main() {
    let out = create_output().unwrap();
    println!("{out}");
}

#[derive(Debug, Default)]
struct Features {
    /// Features enabled statically (via cfg).
    enabled: BTreeSet<&'static str>,
    // Features available on the machine.
    machine: BTreeSet<&'static str>,
}

fn create_output() -> Result<String, Box<dyn StdError>> {
    #[allow(unused_mut)] // not used on all targets
    let mut features = Features::default();

    feature!(aarch64, "fp16", features); // f16
    feature!(aarch64, "neon", features);

    // Macro doesn't recognize these
    // feature!(arm, "mclass", features);
    // feature!(arm, "thumb-mode", features);
    // feature!(arm, "thumb2", features);
    // feature!(arm, "v5te", features);
    // feature!(arm, "v6k", features);
    // feature!(arm, "v6t2", features);
    // feature!(arm, "vfp2", features);
    // feature!(arm, "vfp2sp", features);

    feature!(loongarch, "32s", features);
    feature!(loongarch, "d", features);
    feature!(loongarch, "lsx", features);
    feature!(loongarch, "f", features);

    // Values commented out are not yet known
    feature!(riscv, "b", features); // bitmanip
    feature!(riscv, "d", features); // f64
    feature!(riscv, "f", features); // f32
    feature!(riscv, "m", features); // integer multiplication / division
    // feature!(riscv, "q", features); // f128
    feature!(riscv, "v", features); // vector operations
    feature!(riscv, "zbb", features); // bitmanip
    feature!(riscv, "zfa", features); // additional float ops
    feature!(riscv, "zfbfmin", features); // bf16<->f32
    feature!(riscv, "zfh", features); // f16
    feature!(riscv, "zfhmin", features); // f16<->f32
    feature!(riscv, "zvfbfmin", features); // vector bf16<->f32
    feature!(riscv, "zvfbfwma", features); // bf16 widening mul-add
    feature!(riscv, "zvfh", features); // vector f16
    feature!(riscv, "zvfhmin", features); // vector f16<->f32

    // Macro does not yet exist
    // feature!(sparc, "vis3", features);

    feature!(x86, "avx", features);
    feature!(x86, "avx2", features);
    feature!(x86, "avx512bf16", features);
    feature!(x86, "avx512bw", features);
    feature!(x86, "avx512f", features);
    feature!(x86, "avx512fp16", features);
    feature!(x86, "ermsb", features);
    feature!(x86, "fma", features);
    feature!(x86, "sse", features);
    feature!(x86, "sse2", features);
    // Macro doesn't know this feature
    // feature!(x86, "fma4", defaults, machine);

    let mut out = String::new();

    // Features enabled statically (via cfg)
    write!(out, "enabled-features:")?;
    let mut has_enabled_features = false;
    for feat in &features.enabled {
        let sep = if has_enabled_features { "," } else { "" };
        write!(out, "{sep}+{feat}")?;
        has_enabled_features = true;
    }
    writeln!(out)?;

    // Features available on the machine (out of those we care about)
    write!(out, "machine-features:")?;
    let mut has_machine_features = false;
    for feat in &features.machine {
        let sep = if has_machine_features { "," } else { "" };
        write!(out, "{sep}+{feat}")?;
        has_machine_features = true;
    }
    writeln!(out)?;

    // Features that exist on the machine but aren't enabled
    write!(out, "machine-feature-difference:")?;
    let mut has_additional_machine_features = false;
    for feat in features.machine.difference(&features.enabled) {
        let sep = if has_additional_machine_features {
            ","
        } else {
            ""
        };
        write!(out, "{sep}+{feat}")?;
        has_additional_machine_features = true;
    }
    writeln!(out)?;

    // True if there are additional features on the machine that we should test with
    writeln!(
        out,
        "test-with-machine-features:{}",
        has_additional_machine_features
    )?;

    Ok(out)
}

#[cfg(test)]
mod tests {
    use regex::regex;

    use super::*;

    #[cfg(target_arch = "aarch64")]
    #[test]
    fn test_aarch64() {
        if cfg!(target_os = "none") {
            return;
        }

        // neon is a default feature on all aarch64 targets
        let out = create_output().unwrap();
        println!("```\n{out}```");

        let re = regex!(
            r#"(?x)^
        enabled-features:.*\+neon.*\n
        machine-features:.*\+neon.*\n
        machine-feature-difference:(?<diff>.*)\n
        test-with-machine-features:.*\n
        $"#
        );
        let caps = re.captures(&out).unwrap();
        assert!(!caps["diff"].contains("neon"));
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn test_x86() {
        if cfg!(target_os = "none") {
            return;
        }

        let out = create_output().unwrap();
        println!("```\n{out}```");

        // sse2 is a default feature on all hardfloat x86-64 targets
        let re = regex!(
            r#"(?x)^
        enabled-features:.*\+sse,\+sse2.*\n
        machine-features:.*\+sse,\+sse2.*\n
        machine-feature-difference:(?<diff>.*)\n
        test-with-machine-features:.*\n
        $"#
        );
        let caps = re.captures(&out).unwrap();
        assert!(!caps["diff"].contains("sse"));
    }

    #[test]
    fn test_any() {
        let out = create_output().unwrap();
        println!("```\n{out}```");

        let re = regex!(
            r#"(?x)^
        enabled-features:.*\n
        machine-features:.*\n
        machine-feature-difference:.*\n
        test-with-machine-features:.*\n
        $"#
        );
        assert!(re.is_match(&out));
    }
}
