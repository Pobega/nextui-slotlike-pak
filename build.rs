use std::env;
use std::fs;
use std::path::Path;

const SS_XOR_KEY: &[u8] = b"slotlike-ss-key-v1";

fn xor_mask(input: &[u8]) -> Vec<u8> {
    input
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ SS_XOR_KEY[i % SS_XOR_KEY.len()])
        .collect()
}

fn format_byte_option(opt: Option<&[u8]>) -> String {
    match opt {
        Some(bytes) => {
            let masked = xor_mask(bytes);
            let joined: Vec<String> = masked.iter().map(|b| format!("{b}")).collect();
            format!("Some(&[{}])", joined.join(", "))
        }
        None => "None".to_string(),
    }
}

fn write_baked_credentials() {
    println!("cargo:rerun-if-env-changed=SS_DEV_ID");
    println!("cargo:rerun-if-env-changed=SS_DEV_PASSWORD");

    let dev_id = env::var("SS_DEV_ID").ok();
    let dev_pw = env::var("SS_DEV_PASSWORD").ok();
    let (id_opt, pw_opt) = match (dev_id.as_deref(), dev_pw.as_deref()) {
        (Some(id), Some(pw)) if !id.trim().is_empty() && !pw.trim().is_empty() => {
            (Some(id.trim().as_bytes()), Some(pw.trim().as_bytes()))
        }
        _ => (None, None),
    };

    let code = format!(
        "const SS_XOR_KEY: &[u8] = b\"slotlike-ss-key-v1\";\n\
         const BAKED_DEV_ID: Option<&[u8]> = {};\n\
         const BAKED_DEV_PASSWORD: Option<&[u8]> = {};\n\n\
         #[allow(dead_code)]\n\
         fn decode_xor(bytes: &[u8]) -> String {{\n\
             let decoded: Vec<u8> = bytes\n\
                 .iter()\n\
                 .enumerate()\n\
                 .map(|(i, b)| b ^ SS_XOR_KEY[i % SS_XOR_KEY.len()])\n\
                 .collect();\n\
             String::from_utf8(decoded).unwrap_or_default()\n\
         }}\n\n\
         pub fn baked_dev_credentials() -> Option<(String, String)> {{\n\
             match (BAKED_DEV_ID, BAKED_DEV_PASSWORD) {{\n\
                 (Some(id), Some(pw)) => Some((decode_xor(id), decode_xor(pw))),\n\
                 _ => None,\n\
             }}\n\
         }}\n",
        format_byte_option(id_opt),
        format_byte_option(pw_opt),
    );

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR must be set");
    let dest = Path::new(&out_dir).join("ss_creds.rs");
    fs::write(dest, code).expect("failed to write ss_creds.rs");
}

fn main() {
    println!("cargo:rerun-if-env-changed=SDL2_LIB_DIR");
    if let Ok(dir) = env::var("SDL2_LIB_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            println!("cargo:rustc-link-search=native={trimmed}");
        }
    }
    println!("cargo:rustc-link-lib=SDL2");
    write_baked_credentials();
}
