fn main() {
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    println!("cargo:rerun-if-changed=../../.git/refs/heads");
    let head = std::process::Command::new("git")
        .args(["rev-parse", "--short=8", "HEAD"])
        .output()
        .unwrap();
    assert!(head.status.success());
    println!(
        "cargo:rustc-env=LINC_HASH={}",
        String::from_utf8(head.stdout).unwrap().trim()
    );
    let source = include_str!("../../Cargo.lock")
        .lines()
        .find(|line| line.starts_with("source = \"git+https://github.com/EasyTier/EasyTier.git?"))
        .unwrap();
    println!(
        "cargo:rustc-env=EASYTIER_HASH={}",
        &source.split_once('#').unwrap().1[..8]
    );
    linc_build::build();
}
