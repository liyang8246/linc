//! 把 EasyTier 依赖自带的 Windows 驱动 DLL 复制到可执行文件旁。
//! 运行时 wintun 按名字加载 wintun.dll，官方 GUI 也是把同一批文件作为资源随包发布。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_HOME");
    println!("cargo:rerun-if-env-changed=LINC_EASYTIER_THIRD_PARTY");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let target = env::var("TARGET").unwrap_or_default();
    let arch = if target.starts_with("x86_64") {
        "x86_64"
    } else if target.starts_with("i686") {
        "i686"
    } else if target.starts_with("aarch64") {
        "arm64"
    } else {
        return;
    };
    let Ok(out) = env::var("OUT_DIR") else { return };
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".into());
    // Cargo 1.100 的布局是 target/<profile>/build/<crate>/<hash>/out，直接找 profile 目录更稳。
    let Some(profile_dir) = Path::new(&out)
        .ancestors()
        .find(|path| path.file_name().is_some_and(|name| name == profile.as_str()))
        .map(Path::to_path_buf)
    else {
        return;
    };
    let Some(src) = find_third_party(arch) else {
        println!(
            "cargo:warning=未找到 EasyTier 的 third_party/{arch}（wintun.dll），网络启动时无法创建虚拟网卡"
        );
        return;
    };
    println!("cargo:rerun-if-changed={}", src.display());
    for name in ["wintun.dll", "Packet.dll", "WinDivert64.sys", "WinDivert32.sys"] {
        let from = src.join(name);
        if !from.is_file() {
            continue;
        }
        let to = profile_dir.join(name);
        let same = fs::metadata(&from)
            .and_then(|f| fs::metadata(&to).map(|t| t.len() == f.len()))
            .unwrap_or(false);
        if !same {
            if let Err(error) = fs::copy(&from, &to) {
                println!("cargo:warning=复制 {name} 失败: {error}");
            }
        }
    }
}

fn find_third_party(arch: &str) -> Option<PathBuf> {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").ok()?);
    let mut roots = Vec::new();
    roots.push(manifest.join("third_party"));
    roots.push(manifest.join(".agents/clonedeps/repos/easytier__0d9c/third_party"));
    if let Some(root) = env::var_os("LINC_EASYTIER_THIRD_PARTY") {
        roots.push(PathBuf::from(root));
    }
    let cargo_home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(".cargo")));
    if let Some(home) = cargo_home {
        let checkouts = home.join("git/checkouts");
        if let Ok(repos) = fs::read_dir(&checkouts) {
            for repo in repos.flatten() {
                let path = repo.path();
                if !path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("EasyTier-"))
                {
                    continue;
                }
                if let Ok(revs) = fs::read_dir(path) {
                    for rev in revs.flatten() {
                        roots.push(rev.path().join("easytier/third_party"));
                    }
                }
            }
        }
    }
    roots
        .into_iter()
        .map(|root| root.join(arch))
        .find(|dir| dir.join("wintun.dll").is_file())
}
