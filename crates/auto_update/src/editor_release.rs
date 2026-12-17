use anyhow::{Context as _, Result, ensure};
use http_client::{AsyncBody, HttpClient, HttpRequestExt, RedirectPolicy, Request};
use release_channel::{REPOSITORY_URL, ReleaseChannel, display_version};
use semver::Version;
use serde::Deserialize;
use settings::UpdateChannel;
use sha2::{Digest, Sha256};
use smol::{
    fs,
    io::{AsyncReadExt, AsyncWriteExt},
};
use std::{
    collections::HashSet,
    num::NonZeroU16,
    path::{Path, PathBuf},
    time::Duration,
};

const RELEASES_API: &str = "https://api.github.com/repos/trash-maker-2027/Qmr-Zed/releases";
const METADATA_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorRelease {
    pub version: Version,
    package: &'static str,
    size: u64,
    digest: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DownloadedUpdate {
    pub release: EditorRelease,
    path: PathBuf,
    checksum: String,
}

pub(crate) fn package_name(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("QMRZed-x86_64.exe"),
        ("linux", "x86_64") => Some("zed-linux-x86_64.tar.gz"),
        _ => None,
    }
}

async fn read_metadata(body: AsyncBody, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    body.take(limit as u64 + 1).read_to_end(&mut bytes).await?;
    ensure!(
        bytes.len() <= limit,
        "release metadata exceeds {limit} bytes"
    );
    Ok(bytes)
}

fn parse_tag(tag: &str) -> Option<Version> {
    let public = tag.strip_prefix('v')?;
    let version = if public.contains('-') {
        Version::parse(public).ok()?
    } else {
        Version::parse(&public.replacen("pre", "-pre.", 1)).ok()?
    };
    if !(1000..=9999).contains(&version.major) || !version.build.is_empty() {
        return None;
    }
    chrono::NaiveDate::from_ymd_opt(
        version.major.try_into().ok()?,
        version.minor.try_into().ok()?,
        version.patch.try_into().ok()?,
    )?;
    if !version.pre.is_empty() {
        version
            .pre
            .strip_prefix("pre.")?
            .parse::<NonZeroU16>()
            .ok()?;
    }
    // The first three previews have immutable "-pre.N" tags. All later ones use "preN".
    (display_version(&version.to_string()) == public).then_some(version)
}

fn latest_on_channel(releases: Vec<Release>, channel: UpdateChannel) -> Option<(Version, Release)> {
    let preview = channel == UpdateChannel::Preview;
    releases
        .into_iter()
        .filter(|release| !release.draft && release.prerelease == preview)
        .filter_map(|release| {
            let version = parse_tag(&release.tag_name)?;
            (version.pre.is_empty() != preview).then_some((version, release))
        })
        .max_by(|(left, _), (right, _)| left.cmp(right))
}

fn select_package(
    latest: Option<(Version, Release)>,
    package: &'static str,
) -> Result<Option<EditorRelease>> {
    let Some((version, release)) = latest else {
        return Ok(None);
    };
    let asset = release
        .assets
        .into_iter()
        .find(|asset| asset.name == package && asset.size > 0)
        .with_context(|| format!("{} is missing {package}", release.tag_name))?;
    Ok(Some(EditorRelease {
        version,
        package,
        size: asset.size,
        digest: asset.digest,
    }))
}

impl EditorRelease {
    pub fn display_version(&self) -> String {
        display_version(&self.version.to_string())
    }

    pub fn channel(&self) -> ReleaseChannel {
        if self.version.pre.is_empty() {
            ReleaseChannel::Stable
        } else {
            ReleaseChannel::Preview
        }
    }

    pub fn notes_url(&self) -> String {
        super::notes_url(self.channel(), self.version.clone())
    }

    fn asset_url(&self, name: &str) -> String {
        format!(
            "{REPOSITORY_URL}/releases/download/v{}/{name}",
            self.display_version()
        )
    }

    pub(crate) async fn latest(
        client: &dyn HttpClient,
        channel: UpdateChannel,
        package: &'static str,
    ) -> Result<Option<Self>> {
        // /latest excludes previews. Unlike tool installers, background checks must not
        // pick up GITHUB_TOKEN from a developer's environment.
        let mut next_links = HashSet::new();
        let mut latest: Option<(Version, Release)> = None;
        loop {
            let page = next_links.len() + 1;
            let request = Request::get(format!("{RELEASES_API}?per_page=100&page={page}"))
                .header("Accept", "application/vnd.github+json")
                .follow_redirects(RedirectPolicy::NoFollow)
                .timeout(METADATA_TIMEOUT)
                .body(Default::default())?;
            let response = client.send(request).await?;
            ensure!(
                response.status().is_success(),
                "GitHub: {}",
                response.status()
            );
            // Use the links only as pagination signals. Always construct URLs for
            // this repository ourselves, even if a proxy supplies a different host.
            let next = response
                .headers()
                .get_all("Link")
                .iter()
                .filter_map(|link| link.to_str().ok())
                .flat_map(|links| links.split(','))
                .map(str::trim)
                .find(|link| link.contains("rel=\"next\""))
                .map(str::to_owned);
            let body = read_metadata(response.into_body(), 8 * 1024 * 1024).await?;
            let releases = serde_json::from_slice(&body).context("invalid GitHub release list")?;
            // Release creation order can differ from version order after a backfill.
            // Keep only one candidate, and validate its assets once we know the winner.
            if let Some(candidate) = latest_on_channel(releases, channel)
                && latest
                    .as_ref()
                    .is_none_or(|(version, _)| candidate.0 > *version)
            {
                latest = Some(candidate);
            }
            let Some(next) = next else {
                return select_package(latest, package);
            };
            ensure!(
                next_links.insert(next),
                "GitHub release pagination did not advance"
            );
        }
    }

    async fn asset_body(
        &self,
        client: &dyn HttpClient,
        name: &str,
        timeout: Duration,
    ) -> Result<AsyncBody> {
        let request = Request::get(self.asset_url(name))
            .follow_redirects(RedirectPolicy::FollowLimit(5))
            .timeout(timeout)
            .body(Default::default())?;
        let response = client.send(request).await?;
        ensure!(
            response.status().is_success(),
            "{name}: {}",
            response.status()
        );
        Ok(response.into_body())
    }

    async fn checksum(&self, client: &dyn HttpClient) -> Result<String> {
        let body = self
            .asset_body(client, "SHA256SUMS.txt", METADATA_TIMEOUT)
            .await?;
        let manifest = String::from_utf8(read_metadata(body, 64 * 1024).await?)?;
        let mut matches = manifest.lines().filter_map(|line| {
            let mut fields = line.split_whitespace();
            let checksum = fields.next()?;
            let name = fields.next()?;
            (name.strip_prefix('*').unwrap_or(name) == self.package && fields.next().is_none())
                .then_some(checksum)
        });
        let checksum = matches
            .next()
            .context("package missing from SHA256SUMS.txt")?;
        ensure!(
            matches.next().is_none()
                && checksum.len() == 64
                && checksum.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "invalid SHA256SUMS.txt entry for {}",
            self.package
        );
        if let Some(digest) = &self.digest {
            ensure!(
                digest.eq_ignore_ascii_case(&format!("sha256:{checksum}")),
                "GitHub digest and SHA256SUMS.txt disagree for {}",
                self.package
            );
        }
        Ok(checksum.to_ascii_lowercase())
    }

    pub(crate) async fn download(
        self,
        client: &dyn HttpClient,
        cache_dir: &Path,
    ) -> Result<DownloadedUpdate> {
        let directory = cache_dir.join(self.channel().dev_name());
        let checksum = self.checksum(client).await?;
        let path = directory.join(self.package);
        fs::create_dir_all(&directory).await?;
        if open_verified_package(&path, self.size, &checksum)
            .await?
            .is_none()
        {
            let body = self
                .asset_body(client, self.package, DOWNLOAD_TIMEOUT)
                .await?;

            // Never publish a partial or unverified installer, even when switching channels.
            let temp = tempfile::NamedTempFile::new_in(&directory)?.into_temp_path();
            let mut file = fs::File::create(&temp).await?;
            let received =
                smol::io::copy(body.take(self.size.saturating_add(1)), &mut file).await?;
            file.flush().await?;
            drop(file);
            ensure!(
                received == self.size,
                "expected {} bytes, received {received}",
                self.size
            );
            ensure!(
                open_verified_package(&temp, self.size, &checksum)
                    .await?
                    .is_some(),
                "SHA-256 mismatch for {}",
                self.package
            );
            temp.persist(&path)?;
        }
        Ok(DownloadedUpdate {
            release: self,
            path,
            checksum,
        })
    }
}

impl DownloadedUpdate {
    pub(crate) async fn open_verified(&self) -> Result<(&Path, fs::File)> {
        let file = open_verified_package(&self.path, self.release.size, &self.checksum)
            .await?
            .context("downloaded update is missing or has changed")?;
        Ok((&self.path, file))
    }
}

async fn open_verified_package(path: &Path, size: u64, checksum: &str) -> Result<Option<fs::File>> {
    let metadata = match fs::symlink_metadata(path).await {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if !metadata.is_file() || metadata.len() != size {
        return Ok(None);
    }
    let mut options = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use smol::fs::windows::OpenOptionsExt as _;
        use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;

        // Another instance must not replace Setup while the user answers save prompts.
        options.share_mode(FILE_SHARE_READ.0);
    }
    let mut file = options.read(true).open(path).await?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok((format!("{:x}", hasher.finalize()) == checksum).then_some(file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_client::{FakeHttpClient, RequestTimeout, Response};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    const WINDOWS: &str = "QMRZed-x86_64.exe";
    const LINUX: &str = "zed-linux-x86_64.tar.gz";

    #[test]
    fn accepts_only_versioned_qmr_release_tags() -> Result<()> {
        for (tag, expected) in [
            ("v2026.12.13-pre.3", "2026.12.13-pre.3"),
            ("v2026.12.19pre1", "2026.12.19-pre.1"),
            ("v2027.1.2pre10", "2027.1.2-pre.10"),
            ("v2028.2.29pre65535", "2028.2.29-pre.65535"),
            ("v2028.2.29", "2028.2.29"),
        ] {
            assert_eq!(parse_tag(tag), Some(expected.parse()?));
        }
        for tag in [
            "stable",
            "test",
            "2026.12.19",
            "v0.231.0",
            "v2026.2.29",
            "v2027.01.2",
            "v2027.1.2pre0",
            "v2027.1.2pre01",
            "v2027.1.2pre65536",
            "v2027.1.2-rc.1",
            "v2027.1.2+build.1",
            "v2027.1.2pre1/extra",
            "v2027.1.2-pre.1",
        ] {
            assert_eq!(parse_tag(tag), None, "{tag}");
        }
        Ok(())
    }

    #[test]
    fn selects_highest_version_with_matching_channel_and_package() -> Result<()> {
        let releases = || {
            [
                ("v2027.1.2pre2", true, false),
                ("v2026.12.31", false, false),
                ("v2027.1.2pre10", true, false),
                ("v2026.12.13-pre.3", true, false),
                ("v2027.1.2", false, false),
                ("v2027.1.3", false, true),
                ("v2027.1.4pre1", true, true),
                ("v2027.1.5pre1", false, false),
                ("v2027.1.6", true, false),
                ("v2027.2.29", false, false),
                ("test", true, false),
            ]
            .into_iter()
            .map(|(tag, prerelease, draft)| Release {
                tag_name: tag.to_string(),
                prerelease,
                draft,
                assets: vec![Asset {
                    name: WINDOWS.into(),
                    size: 10,
                    digest: None,
                }],
            })
            .collect()
        };
        let stable = select_package(
            latest_on_channel(releases(), UpdateChannel::Stable),
            WINDOWS,
        )?
        .context("stable")?;
        let preview = select_package(
            latest_on_channel(releases(), UpdateChannel::Preview),
            WINDOWS,
        )?
        .context("preview")?;
        assert_eq!(stable.display_version(), "2027.1.2");
        assert_eq!(preview.display_version(), "2027.1.2pre10");
        assert!(stable.version > preview.version);
        assert_eq!(
            preview.notes_url(),
            format!("{REPOSITORY_URL}/releases/tag/v2027.1.2pre10")
        );
        assert!(
            select_package(latest_on_channel(releases(), UpdateChannel::Preview), LINUX).is_err()
        );
        assert!(
            select_package(
                latest_on_channel(Vec::new(), UpdateChannel::Preview),
                WINDOWS
            )?
            .is_none()
        );
        assert_eq!(package_name("windows", "x86_64"), Some(WINDOWS));
        assert_eq!(package_name("linux", "x86_64"), Some(LINUX));
        assert_eq!(package_name("linux", "aarch64"), None);
        assert_eq!(package_name("macos", "x86_64"), None);
        Ok(())
    }

    #[test]
    fn checks_public_fork_without_credentials_and_paginates_by_channel() -> Result<()> {
        smol::block_on(async {
            let client = FakeHttpClient::create(|request| async move {
                assert!(!request.headers().contains_key("Authorization"));
                assert_eq!(
                    request.extensions().get::<RequestTimeout>(),
                    Some(&RequestTimeout(METADATA_TIMEOUT))
                );
                let first =
                    request.uri().to_string() == format!("{RELEASES_API}?per_page=100&page=1");
                if first {
                    let previous = serde_json::json!([{
                        "tag_name": "v2026.12.14",
                        "draft": false,
                        "prerelease": false,
                        "assets": []
                    }, {
                        "tag_name": "v2026.12.13-pre.2",
                        "draft": false,
                        "prerelease": true,
                        "assets": [{"name": LINUX, "size": 7}]
                    }]);
                    return Ok(Response::builder()
                        .header("Link", r#"<https://example.org/untrusted>; rel="next""#)
                        .body(previous.to_string().into())?);
                }
                assert_eq!(
                    request.uri().to_string(),
                    format!("{RELEASES_API}?per_page=100&page=2")
                );
                let preview = serde_json::json!([{
                    "tag_name": "v2026.12.13-pre.3",
                    "draft": false,
                    "prerelease": true,
                    "assets": [{
                        "name": LINUX,
                        "size": 7,
                        "browser_download_url": "https://example.org/untrusted"
                    }]
                }]);
                Ok(Response::new(preview.to_string().into()))
            });
            let release = EditorRelease::latest(client.as_ref(), UpdateChannel::Preview, LINUX)
                .await?
                .context("expected a preview")?;
            assert_eq!(
                release.asset_url(LINUX),
                format!("{REPOSITORY_URL}/releases/download/v2026.12.13-pre.3/{LINUX}")
            );
            Ok(())
        })
    }

    #[test]
    fn stable_release_selection_compares_every_page_before_validating_the_package() -> Result<()> {
        smol::block_on(async {
            let client = FakeHttpClient::create(|request| async move {
                let (tag, next) = match request.uri().query() {
                    Some("per_page=100&page=1") => ("v2026.12.16", Some(2)),
                    Some("per_page=100&page=2") => ("v2026.12.19", Some(3)),
                    Some("per_page=100&page=3") => ("v2026.12.14", None),
                    other => anyhow::bail!("unexpected query {other:?}"),
                };
                let mut response = Response::builder();
                if let Some(next) = next {
                    response = response
                        .header("Link", r#"<https://example.org/first>; rel="first""#)
                        .header(
                            "Link",
                            format!(r#"<{RELEASES_API}?page={next}>; rel="next""#),
                        );
                }
                let assets = if next.is_some() {
                    serde_json::json!([{"name": WINDOWS, "size": 7}])
                } else {
                    serde_json::json!([])
                };
                let page = serde_json::json!([{
                    "tag_name":tag, "draft":false, "prerelease":false, "assets":assets
                }]);
                Ok(response.body(page.to_string().into())?)
            });
            let release = EditorRelease::latest(client.as_ref(), UpdateChannel::Stable, WINDOWS)
                .await?
                .context("expected a stable release")?;
            assert_eq!(release.display_version(), "2026.12.19");
            Ok(())
        })
    }

    #[test]
    fn rejects_a_repeated_next_link_instead_of_polling_forever() {
        smol::block_on(async {
            let client = FakeHttpClient::create(|request| async move {
                assert!(matches!(
                    request.uri().query(),
                    Some("per_page=100&page=1" | "per_page=100&page=2")
                ));
                Ok(Response::builder()
                    .header("Link", format!(r#"<{RELEASES_API}?page=2>; rel="next""#))
                    .body("[]".into())?)
            });
            let result =
                EditorRelease::latest(client.as_ref(), UpdateChannel::Preview, LINUX).await;
            assert!(
                result
                    .expect_err("repeated page")
                    .to_string()
                    .contains("pagination")
            );
        });
    }

    fn package_release() -> EditorRelease {
        EditorRelease {
            version: Version::new(2027, 1, 2),
            package: WINDOWS,
            size: 7,
            digest: Some(format!("sha256:{:x}", Sha256::digest(b"package"))),
        }
    }

    #[test]
    fn verifies_download_cache_and_rechecks_before_install() -> Result<()> {
        smol::block_on(async {
            let requests = Arc::new(AtomicUsize::new(0));
            let client = FakeHttpClient::create({
                let requests = requests.clone();
                move |request| {
                    let requests = requests.clone();
                    async move {
                        let root = format!("{REPOSITORY_URL}/releases/download/v2027.1.2");
                        let url = request.uri().to_string();
                        if url == format!("{root}/SHA256SUMS.txt") {
                            let sum = format!(
                                "{:x}  {LINUX}\n{:x} *{WINDOWS}\r\n",
                                Sha256::digest(b"linux"),
                                Sha256::digest(b"package")
                            );
                            return Ok(Response::new(sum.into()));
                        }
                        assert_eq!(url, format!("{root}/{WINDOWS}"));
                        requests.fetch_add(1, Ordering::SeqCst);
                        Ok(Response::new("package".into()))
                    }
                }
            });
            let cache = tempfile::tempdir()?;
            let download = || package_release().download(client.as_ref(), cache.path());
            let first = download().await?;
            let (path, verified) = first.open_verified().await?;
            assert_eq!(fs::read(path).await?, b"package");
            #[cfg(windows)]
            assert!(fs::OpenOptions::new().write(true).open(path).await.is_err());
            drop(verified);
            download().await?;
            assert_eq!(requests.load(Ordering::SeqCst), 1);
            fs::write(&first.path, b"changed").await?;
            assert!(first.open_verified().await.is_err());
            let repaired = download().await?;
            assert_eq!(requests.load(Ordering::SeqCst), 2);
            let (path, _verified) = repaired.open_verified().await?;
            assert_eq!(fs::read(path).await?, b"package");
            Ok(())
        })
    }

    #[gpui::test]
    async fn rejects_missing_ambiguous_or_conflicting_checksums() {
        let checksum = format!("{:x}", Sha256::digest(b"package"));
        for manifest in [
            format!("{checksum}  {LINUX}"),
            format!("invalid  {WINDOWS}"),
            format!("{checksum}  {WINDOWS}\n{checksum}  {WINDOWS}"),
            format!("{:x}  {WINDOWS}", Sha256::digest(b"changed")),
            format!("{checksum}  {WINDOWS}\n{}", " ".repeat(64 * 1024)),
        ] {
            let client = FakeHttpClient::create(move |_| {
                let manifest = manifest.clone();
                async move { Ok(Response::new(manifest.into())) }
            });
            assert!(package_release().checksum(client.as_ref()).await.is_err());
        }
    }

    #[test]
    fn failed_downloads_leave_the_previous_cache_intact() -> Result<()> {
        smol::block_on(async {
            for (status, content) in [
                (404, "package"),
                (200, "short"),
                (200, "too long"),
                (200, "changed"),
            ] {
                let client = FakeHttpClient::create(move |request| async move {
                    if request.uri().path().ends_with("SHA256SUMS.txt") {
                        return Ok(Response::new(
                            format!("{:x}  {WINDOWS}", Sha256::digest(b"package")).into(),
                        ));
                    }
                    Ok(Response::builder().status(status).body(content.into())?)
                });
                let cache = tempfile::tempdir()?;
                let directory = cache.path().join("stable");
                fs::create_dir_all(&directory).await?;
                let path = directory.join(WINDOWS);
                fs::write(&path, "previous").await?;
                assert!(
                    package_release()
                        .download(client.as_ref(), cache.path())
                        .await
                        .is_err()
                );
                assert_eq!(fs::read_to_string(&path).await?, "previous");
                assert_eq!(std::fs::read_dir(&directory)?.count(), 1);
            }
            Ok(())
        })
    }
}
