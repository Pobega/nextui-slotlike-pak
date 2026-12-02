fn main() {
    println!("cargo:rerun-if-env-changed=SDL2_LIB_DIR");
    if let Ok(dir) = std::env::var("SDL2_LIB_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            println!("cargo:rustc-link-search=native={trimmed}");
        }
    }
    println!("cargo:rustc-link-lib=SDL2");
}
