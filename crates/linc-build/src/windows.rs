use std::{env, fs, path::PathBuf};

pub fn build() {
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("windows");
    let src = dir.join("third_party").join(arch);
    println!("cargo:rerun-if-changed={}", src.display());

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let dest = out
        .ancestors()
        .find(|dir| dir.ends_with("build"))
        .and_then(|dir| dir.parent())
        .unwrap();
    for dll in ["wintun.dll", "Packet.dll"] {
        fs::copy(src.join(dll), dest.join(dll)).unwrap();
    }
    for file in ["app.rc", "app.manifest", "logo.ico"] {
        println!("cargo:rerun-if-changed={}", dir.join(file).display());
    }
    env::set_current_dir(dir).unwrap();
    embed_resource::compile_for("app.rc", ["easytier-cpui"], embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
