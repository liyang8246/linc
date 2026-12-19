mod windows;

pub fn build() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        windows::build();
    }
}
