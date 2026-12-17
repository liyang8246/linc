use std::{env, fs, path::PathBuf};

fn main() {
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let src = format!("third_party/{arch}");
    println!("cargo:rerun-if-changed={src}");

    // Cargo 不同版本在 build/ 下的目录层数不同。
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let dest = out
        .ancestors()
        .find(|dir| dir.ends_with("build"))
        .and_then(|dir| dir.parent())
        .unwrap();
    for dll in ["wintun.dll", "Packet.dll"] {
        fs::copy(format!("{src}/{dll}"), dest.join(dll)).unwrap();
    }
    for file in ["app.rc", "app.manifest", "logo.ico"] {
        println!("cargo:rerun-if-changed={file}");
    }
    embed_resource::compile_for("app.rc", ["easytier-cpui"], embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
