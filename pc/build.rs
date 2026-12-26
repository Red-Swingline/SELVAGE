//! Links to the system SDL2. If only the runtime library is installed (no
//! libsdl2-dev), make the `libSDL2.so` name the linker looks for.
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = env::var("OUT_DIR").unwrap();
    for dir in ["/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/usr/lib64", "/usr/lib"] {
        let runtime = Path::new(dir).join("libSDL2-2.0.so.0");
        if !Path::new(dir).join("libSDL2.so").exists() && runtime.exists() {
            let link = Path::new(&out).join("libSDL2.so");
            let _ = fs::remove_file(&link);
            std::os::unix::fs::symlink(runtime, link).unwrap();
            println!("cargo:rustc-link-search=native={out}");
            return;
        }
    }
}
