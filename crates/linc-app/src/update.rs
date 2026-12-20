use anyhow::{Context, Result};
use semver::Version;
use serde::Deserialize;
use std::time::Duration;

const LATEST_RELEASE: &str = "https://api.github.com/repos/liyang8246/linc/releases/latest";

pub struct Update {
    pub tag: String,
    pub url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

pub fn check() -> Result<Option<Update>> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("Linc/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .https_only(true)
        .build()
        .context("build update client")?;
    let response = client
        .get(LATEST_RELEASE)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .context("check latest release")?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let release: Release = serde_json::from_str(
        &response
            .error_for_status()
            .context("latest release response")?
            .text()
            .context("read latest release")?,
    )
    .context("parse latest release")?;
    let latest = Version::parse(
        release
            .tag_name
            .trim_start_matches(|c| c == 'v' || c == 'V'),
    )
    .context("parse release tag")?;
    let current: Version = env!("CARGO_PKG_VERSION")
        .parse()
        .expect("valid package version");
    Ok((latest > current).then(|| Update {
        url: format!(
            "https://github.com/liyang8246/linc/releases/tag/{}",
            release.tag_name
        ),
        tag: release.tag_name,
    }))
}
