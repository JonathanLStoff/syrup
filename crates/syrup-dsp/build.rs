use std::env;
use std::path::PathBuf;

fn is_on(feature: &str) -> bool {
    env::var_os(format!("CARGO_FEATURE_{feature}")).is_some()
}

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(has_fftw_api)");
    let (kind, library, folder, parts) = if is_on("FFT_INTEL_MKL") {
        ("dylib", "mkl_rt", "MKLROOT", ["lib", "lib/intel64"])
    } else if is_on("FFT_FFTW_STATIC") {
        ("static", "fftw3f", "SYRUP_FFTW_DIR", ["", "lib"])
    } else if is_on("FFT_FFTW_SHARED") {
        ("dylib", "fftw3f", "SYRUP_FFTW_DIR", ["", "lib"])
    } else {
        return;
    };
    println!("cargo::rerun-if-env-changed={folder}");
    println!("cargo::rustc-cfg=has_fftw_api");
    println!("cargo::rustc-link-lib={kind}={library}");
    if let Some(folder) = env::var_os(folder).map(PathBuf::from) {
        for part in parts.map(|part| folder.join(part)) {
            println!("cargo::rustc-link-search=native={}", part.display());
        }
    }
}
