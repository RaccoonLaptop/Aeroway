use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn main() {
    let fingerprint = std::fs::read_to_string("../dist/index.html")
        .map(|html| {
            let mut hasher = DefaultHasher::new();
            html.hash(&mut hasher);
            format!("{:016x}", hasher.finish())
        })
        .unwrap_or_else(|_| "dev".into());
    println!("cargo:rerun-if-changed=../dist/index.html");
    println!("cargo:rustc-env=AEROWAY_UI_FINGERPRINT={fingerprint}");
    tauri_build::build()
}
