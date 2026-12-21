mod capability_granter;
pub mod extension_settings;
pub mod headless_host;
pub mod wasm_host;

#[cfg(test)]
mod extension_store_test;

use anyhow::{Context as _, Result, anyhow, bail};
use async_compression::futures::bufread::GzipDecoder;
use async_tar::Archive;
use client::proto;
use collections::{BTreeMap, BTreeSet, FxHashSet, HashMap, HashSet, btree_map};
pub use extension::ExtensionManifest;
use extension::extension_builder::{CompileExtensionOptions, ExtensionBuilder};
use extension::{
    ExtensionEvents, ExtensionGrammarProxy, ExtensionHostProxy, ExtensionLanguageProxy,
    ExtensionLanguageServerProxy, ExtensionSnippetProxy, ExtensionThemeProxy,
};
use extension::{ExtensionMetadata, ExtensionProvides, GetExtensionsResponse};
use fs::{Fs, RemoveOptions, RenameOptions};
use futures::future::join_all;
use futures::{
    AsyncReadExt as _, Future, FutureExt as _, StreamExt as _,
    channel::{
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded},
        oneshot,
    },
    io::BufReader,
    select_biased,
};
use gpui::{
    App, AppContext as _, AsyncApp, Context, Entity, EntityId, EventEmitter, Global, Subscription,
    Task, TaskExt, UpdateGlobal as _, WeakEntity, actions,
};
use http_client::{AsyncBody, HttpClient};
use language::{
    LanguageConfig, LanguageMatcher, LanguageName, LanguageQueries, LoadedLanguage, QueryFile,
    QueryFileContents, QueryFiles, Rope,
};
use release_channel::ReleaseChannel;
use remote::{ConnectionState, RemoteClient, RemoteClientEvent};
use semver::Version;
use serde::{Deserialize, Serialize};
use settings::{SemanticTokenRules, Settings, SettingsStore};
use std::ops::RangeInclusive;
use std::str::FromStr;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::{
    borrow::Cow,
    cmp::Ordering,
    path::{self, Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use url::Url;
use util::{
    PathExt, ResultExt,
    paths::{PathStyle, RemotePathBuf},
};
use wasm_host::{
    WasmExtension, WasmHost,
    wit::{is_supported_wasm_api_version, wasm_api_version_range},
};

pub use extension::{
    ExtensionLibraryKind, GrammarManifestEntry, OldExtensionManifest, SchemaVersion,
};
pub use extension_settings::ExtensionSettings;

use crate::headless_host::hash_directory_contents;

pub const RELOAD_DEBOUNCE_DURATION: Duration = Duration::from_millis(200);
const FS_WATCH_LATENCY: Duration = Duration::from_millis(100);
pub(crate) const REMOTE_SYNC_RETRY_DELAY: Duration = Duration::from_secs(1);
pub(crate) const MAX_REMOTE_SYNC_RETRY_DELAY: Duration = Duration::from_secs(60);
pub(crate) const MAX_REMOTE_SYNC_ATTEMPTS: usize = 10;
pub(crate) const REMOTE_SYNC_TIMEOUT: Duration = Duration::from_secs(60 * 60);

pub(crate) fn remote_sync_retry_delay(attempts: usize) -> Duration {
    let exponential = REMOTE_SYNC_RETRY_DELAY * 2u32.saturating_pow(attempts.min(30) as u32);
    exponential.min(MAX_REMOTE_SYNC_RETRY_DELAY)
}

async fn with_remote_sync_timeout<T>(
    cx: &AsyncApp,
    timeout: Duration,
    description: &str,
    future: impl Future<Output = Result<T>>,
) -> Result<T> {
    let timer = cx.background_executor().timer(timeout).fuse();
    let future = future.fuse();
    futures::pin_mut!(timer, future);
    select_biased! {
        result = future => result,
        _ = timer => anyhow::bail!("timed out after {timeout:?} while {description}"),
    }
}

// Sync authorizes only the extensions and versions offered by this client, once each.
fn validate_remote_uploads(
    offered: &[proto::Extension],
    missing: &[proto::Extension],
) -> Result<()> {
    let mut remaining = offered
        .iter()
        .map(|extension| (extension.id.as_str(), extension))
        .collect::<HashMap<_, _>>();
    for extension in missing {
        anyhow::ensure!(
            remaining.remove(extension.id.as_str()) == Some(extension),
            "remote project requested an extension outside the current sync"
        );
    }
    Ok(())
}

/// Built-in or unsupported extensions. Ignore old installs without deleting user files.
static SUPPRESSED_EXTENSIONS: LazyLock<FxHashSet<&str>> = LazyLock::new(|| {
    FxHashSet::from_iter([
        "snippets",
        "ruff",
        "ty",
        "basedpyright",
        "basher",
        // ACP
        "opencode",
        "mistral-vibe",
        "auggie",
        "stakpak",
        "codebuddy",
        "autohand-acp",
        "corust-agent",
        "factory-droid",
        "qqcode",
    ])
});

// Only the public registry is needed. Never derive an extension endpoint from
// account settings, an editor URL, or an extension's repository URL.
fn marketplace_url(segments: &[&str], query: &[(&str, &str)]) -> Result<Url> {
    let mut url = Url::parse("https://api.zed.dev/extensions")?;
    for segment in segments {
        anyhow::ensure!(
            valid_marketplace_segment(segment),
            "invalid extension ID or version"
        );
    }
    url.path_segments_mut()
        .expect("registry URL is hierarchical")
        .extend(segments);
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    Ok(url)
}

#[derive(Clone)]
enum MarketplaceInstall {
    Latest,
    Startup,
    DevContainer,
    Selected(Arc<str>),
    Upgrade(Arc<str>),
    AutoUpdate { from: Arc<str>, to: Arc<str> },
}

impl MarketplaceInstall {
    fn only_if_missing(&self) -> bool {
        matches!(self, Self::Startup | Self::DevContainer)
    }

    fn enabled(&self, id: &str, settings: &ExtensionSettings) -> bool {
        match self {
            Self::Startup => settings.auto_install_extensions.get(id) == Some(&true),
            Self::DevContainer => settings.should_auto_install(id),
            Self::AutoUpdate { .. } => settings.should_auto_update(id),
            _ => true,
        }
    }

    fn download_url(&self, id: &str, channel: ReleaseChannel) -> Result<Url> {
        if let Some(version) = self.requested_version() {
            return marketplace_url(&[id, version, "download"], &[]);
        }

        let schema_versions = schema_version_range();
        let wasm_api_versions = wasm_api_version_range(channel);
        marketplace_url(
            &[id, "download"],
            &[
                ("min_schema_version", &schema_versions.start().to_string()),
                ("max_schema_version", &schema_versions.end().to_string()),
                (
                    "min_wasm_api_version",
                    &wasm_api_versions.start().to_string(),
                ),
                ("max_wasm_api_version", &wasm_api_versions.end().to_string()),
            ],
        )
    }

    fn requested_version(&self) -> Option<&Arc<str>> {
        match self {
            Self::Latest | Self::Startup | Self::DevContainer => None,
            Self::Selected(version)
            | Self::Upgrade(version)
            | Self::AutoUpdate { to: version, .. } => Some(version),
        }
    }
}

async fn stage_extension_download(
    http_client: Arc<dyn HttpClient>,
    fs: Arc<dyn Fs>,
    url: Url,
    staging_dir: PathBuf,
    requested_id: Arc<str>,
    requested_version: Option<Arc<str>>,
) -> Result<(tempfile::TempDir, PathBuf)> {
    log::info!(
        "installing extension {requested_id} {}",
        requested_version.as_deref().unwrap_or("latest")
    );
    let mut response = http_client
        .get(url.as_ref(), Default::default(), true)
        .await
        .context("downloading extension")?;
    anyhow::ensure!(
        response.status().is_success(),
        "extension download returned {}",
        response.status()
    );

    let content_length = response
        .headers()
        .get(http_client::http::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<usize>().ok());

    let mut body = BufReader::new(response.body_mut());
    let mut tar_gz_bytes = Vec::new();
    body.read_to_end(&mut tar_gz_bytes).await?;

    if let Some(content_length) = content_length {
        let actual_len = tar_gz_bytes.len();
        if content_length != actual_len {
            bail!(
                "downloaded extension size {actual_len} does not match content length {content_length}"
            );
        }
    }

    let decompressed_bytes = GzipDecoder::new(BufReader::new(tar_gz_bytes.as_slice()));
    let archive = Archive::new(decompressed_bytes);

    fs.create_dir(&staging_dir).await?;
    let temp_dir = tempfile::tempdir_in(&staging_dir)?;
    let staged = temp_dir.path().join("new").join(requested_id.as_ref());
    archive.unpack(&staged).await?;
    let manifest = ExtensionManifest::load(fs, &staged).await?;
    anyhow::ensure!(
        manifest.id == requested_id,
        "downloaded extension ID does not match request"
    );
    if let Some(version) = requested_version {
        anyhow::ensure!(
            manifest.version == version,
            "downloaded extension version does not match request"
        );
    }
    Ok((temp_dir, staged))
}

// The index can miss an installation, and another instance may have installed
// or changed it while we downloaded the archive. Recheck before moving anything.
async fn publish_installation(
    fs: Arc<dyn Fs>,
    temp_dir: tempfile::TempDir,
    staged: &Path,
    destination: &Path,
    request: &MarketplaceInstall,
) -> Result<bool> {
    let previous = temp_dir.path().join("previous");
    let existing = fs.metadata(destination).await?;
    if request.only_if_missing() && existing.is_some() {
        return Ok(false);
    }
    if let MarketplaceInstall::AutoUpdate { from, .. } = request {
        if !existing
            .as_ref()
            .is_some_and(|entry| entry.is_dir && !entry.is_symlink)
        {
            return Ok(false);
        }
        let manifest = ExtensionManifest::load(fs.clone(), destination).await?;
        if manifest.version != *from
            || destination.file_name().and_then(|id| id.to_str()) != Some(manifest.id.as_ref())
        {
            return Ok(false);
        }
    }
    if let Some(existing) = &existing {
        // A development override may have appeared while the download was in flight.
        anyhow::ensure!(
            !existing.is_symlink,
            "cannot replace a development extension"
        );
        fs.rename(destination, &previous, RenameOptions::default())
            .await?;
    }
    let result = fs
        .rename(
            staged,
            destination,
            RenameOptions {
                create_parents: true,
                ..Default::default()
            },
        )
        .await;
    if let Err(error) = result {
        if existing.is_some()
            && let Err(restore_error) = fs
                .rename(&previous, destination, RenameOptions::default())
                .await
        {
            let backup = temp_dir.keep();
            return Err(error.context(format!(
                "could not restore previous extension from {backup:?}: {restore_error}"
            )));
        }
        return Err(error);
    }
    Ok(true)
}

fn valid_marketplace_segment(value: &str) -> bool {
    !matches!(value, "" | "." | "..")
        && !value.contains(['/', '\\', ':'])
        && !value.chars().any(char::is_control)
}

/// Returns the [`SchemaVersion`] range that is compatible with this version of QMR Zed.
pub fn schema_version_range() -> RangeInclusive<SchemaVersion> {
    SchemaVersion::ZERO..=SchemaVersion::CURRENT
}

/// Returns whether the given extension version is compatible with this version of QMR Zed.
pub fn is_version_compatible(
    release_channel: ReleaseChannel,
    extension_version: &ExtensionMetadata,
) -> bool {
    let schema_version = extension_version.manifest.schema_version.unwrap_or(0);
    if SchemaVersion::CURRENT.0 < schema_version {
        return false;
    }

    if let Some(wasm_api_version) = extension_version
        .manifest
        .wasm_api_version
        .as_ref()
        .and_then(|wasm_api_version| Version::from_str(wasm_api_version).ok())
        && !is_supported_wasm_api_version(release_channel, wasm_api_version)
    {
        return false;
    }

    true
}

enum ReloadRequest {
    Reload {
        modified: Option<Arc<str>>,
        completion: Option<oneshot::Sender<()>>,
    },
    WaitForIndex(oneshot::Sender<()>),
}

pub struct ExtensionStore {
    pub proxy: Arc<ExtensionHostProxy>,
    pub builder: Arc<ExtensionBuilder>,
    pub extension_index: ExtensionIndex,
    pub fs: Arc<dyn Fs>,
    http_client: Arc<dyn HttpClient>,
    reload_tx: UnboundedSender<ReloadRequest>,
    pub installed_dir: PathBuf,
    pub staging_dir: PathBuf,
    pub outstanding_operations: BTreeMap<Arc<str>, ExtensionOperation>,
    pending_version_selections: HashMap<Arc<str>, Arc<str>>,
    pub index_path: PathBuf,
    pub modified_extensions: HashSet<Arc<str>>,
    pub wasm_host: Arc<WasmHost>,
    pub wasm_extensions: Vec<(Arc<ExtensionManifest>, WasmExtension)>,
    pub tasks: Vec<Task<()>>,
    remote_clients: HashMap<EntityId, RemoteClientState>,
}

struct RemoteClientState {
    dirty_tx: UnboundedSender<RemoteSyncSignal>,
    _task: Task<()>,
    _subscriptions: Subscription,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RemoteSyncSignal {
    IndexChanged,
    Reconnected,
}

#[derive(Clone, Copy)]
pub enum ExtensionOperation {
    Upgrade,
    Install,
    Remove,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtensionStatus {
    NotInstalled,
    Installing,
    Upgrading,
    Installed(Arc<str>),
    Removing,
}

#[derive(Clone)]
pub enum Event {
    ExtensionsUpdated,
    StartedReloading,
    ExtensionInstalled(Arc<str>),
    ExtensionUninstalled(Arc<str>),
    ExtensionFailedToLoad(Arc<str>),
}

impl EventEmitter<Event> for ExtensionStore {}

struct GlobalExtensionStore(Entity<ExtensionStore>);

impl Global for GlobalExtensionStore {}

#[derive(Debug, Deserialize, Serialize, Default, PartialEq, Eq)]
pub struct ExtensionIndex {
    pub extensions: BTreeMap<Arc<str>, ExtensionIndexEntry>,
    pub themes: BTreeMap<Arc<str>, ExtensionIndexThemeEntry>,
    #[serde(default)]
    pub icon_themes: BTreeMap<Arc<str>, ExtensionIndexIconThemeEntry>,
    pub languages: BTreeMap<LanguageName, ExtensionIndexLanguageEntry>,
}

impl ExtensionIndex {
    fn extensions_to_sync_to_remote(&self) -> RemoteSyncExtensions {
        let mut extensions = RemoteSyncExtensions::default();

        for (id, entry) in &self.extensions {
            if entry.manifest.remote_load().is_some() {
                extensions.insert_extension_and_language_dependencies(self, id);
            }
        }

        extensions
    }
}

#[derive(Default)]
struct RemoteSyncExtensions(HashMap<Arc<str>, ExtensionIndexEntry>);

impl RemoteSyncExtensions {
    fn insert_extension_and_language_dependencies(
        &mut self,
        index: &ExtensionIndex,
        id: &Arc<str>,
    ) {
        if self.0.contains_key(id) {
            return;
        }

        let Some(entry) = index.extensions.get(id) else {
            return;
        };

        self.0.insert(id.clone(), entry.clone());

        let Some(remote_load) = entry.manifest.remote_load() else {
            return;
        };

        for language in remote_load.language_dependencies() {
            if let Some(language_entry) = index.languages.get(&language) {
                self.insert_extension_and_language_dependencies(index, &language_entry.extension);
            }
        }
    }

    fn into_entries(self) -> impl Iterator<Item = (Arc<str>, ExtensionIndexEntry)> {
        self.0.into_iter()
    }

    fn contains(&self, id: &str) -> bool {
        self.0.contains_key(id)
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Deserialize, Serialize)]
pub struct ExtensionIndexEntry {
    pub manifest: Arc<ExtensionManifest>,
    pub dev: bool,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Deserialize, Serialize)]
pub struct ExtensionIndexThemeEntry {
    pub extension: Arc<str>,
    pub path: PathBuf,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Deserialize, Serialize)]
pub struct ExtensionIndexIconThemeEntry {
    pub extension: Arc<str>,
    pub path: PathBuf,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Deserialize, Serialize)]
pub struct ExtensionIndexLanguageEntry {
    pub extension: Arc<str>,
    pub path: PathBuf,
    pub matcher: Arc<LanguageMatcher>,
    pub hidden: bool,
    pub grammar: Option<Arc<str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query_files: Option<QueryFiles>,
}

actions!(
    zed,
    [
        /// Reloads all installed extensions.
        ReloadExtensions
    ]
);

pub fn init(
    extension_host_proxy: Arc<ExtensionHostProxy>,
    fs: Arc<dyn Fs>,
    managed_resources: Entity<managed_resources::ManagedResourceStore>,
    cx: &mut App,
) {
    let store = cx.new(move |cx| {
        let http = cx.http_client();
        ExtensionStore::new(
            paths::extensions_dir().clone(),
            None,
            extension_host_proxy,
            fs,
            http.clone(),
            http,
            managed_resources,
            cx,
        )
    });

    cx.on_action(|_: &ReloadExtensions, cx| {
        let store = cx.global::<GlobalExtensionStore>().0.clone();
        store.update(cx, |store, cx| drop(store.reload(None, cx)));
    });

    store
        .update(cx, |store, cx| store.update_extensions_on_startup(cx))
        .detach_and_log_err(cx);
    cx.set_global(GlobalExtensionStore(store));
}

impl ExtensionStore {
    pub fn try_global(cx: &App) -> Option<Entity<Self>> {
        cx.try_global::<GlobalExtensionStore>()
            .map(|store| store.0.clone())
    }

    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalExtensionStore>().0.clone()
    }

    pub fn new(
        extensions_dir: PathBuf,
        build_dir: Option<PathBuf>,
        extension_host_proxy: Arc<ExtensionHostProxy>,
        fs: Arc<dyn Fs>,
        http_client: Arc<dyn HttpClient>,
        builder_client: Arc<dyn HttpClient>,
        managed_resources: Entity<managed_resources::ManagedResourceStore>,
        cx: &mut Context<Self>,
    ) -> Self {
        let work_dir = extensions_dir.join("work");
        let build_dir = build_dir.unwrap_or_else(|| extensions_dir.join("build"));
        let installed_dir = extensions_dir.join("installed");
        let staging_dir = extensions_dir.join("staging");
        let index_path = extensions_dir.join("index.json");

        let (reload_tx, mut reload_rx) = unbounded();
        let mut this = Self {
            proxy: extension_host_proxy.clone(),
            extension_index: Default::default(),
            installed_dir,
            staging_dir,
            index_path,
            builder: Arc::new(ExtensionBuilder::new(builder_client, build_dir)),
            outstanding_operations: Default::default(),
            pending_version_selections: HashMap::default(),
            modified_extensions: Default::default(),
            wasm_host: WasmHost::new(
                fs.clone(),
                http_client.clone(),
                managed_resources,
                extension_host_proxy,
                work_dir,
                cx,
            ),
            wasm_extensions: Vec::new(),
            fs,
            http_client,
            reload_tx,
            tasks: Vec::new(),

            remote_clients: HashMap::default(),
        };

        // The extensions store maintains an index file, which contains a complete
        // list of the installed extensions and the resources that they provide.
        // This index is loaded synchronously on startup.
        let (index_content, index_metadata, extensions_metadata) =
            cx.foreground_executor().block_on(async {
                futures::join!(
                    this.fs.load(&this.index_path),
                    this.fs.metadata(&this.index_path),
                    this.fs.metadata(&this.installed_dir),
                )
            });

        // Normally, there is no need to rebuild the index. But if the index file
        // is invalid or is out-of-date according to the filesystem mtimes, then
        // it must be asynchronously rebuilt.
        let mut extension_index = ExtensionIndex::default();
        let mut extension_index_needs_rebuild = true;
        if let Ok(index_content) = index_content
            && let Some(index) = serde_json::from_str(&index_content).log_err()
        {
            extension_index = index;
            if let (Ok(Some(index_metadata)), Ok(Some(extensions_metadata))) =
                (index_metadata, extensions_metadata)
                && index_metadata
                    .mtime
                    .bad_is_greater_than(extensions_metadata.mtime)
            {
                extension_index_needs_rebuild = false;
            }
        }

        // The cached index can be displayed immediately, but it must not
        // satisfy a sync waiting for a fresh scan.
        let load_initial_extensions = this.extensions_updated(extension_index, cx);
        if extension_index_needs_rebuild {
            drop(this.reload(None, cx));
        }

        // Perform all extension loading in a single task to ensure that we
        // never attempt to simultaneously load/unload extensions from multiple
        // parallel tasks.
        this.tasks.push(cx.spawn(async move |this, cx| {
            async move {
                load_initial_extensions.await;

                let mut index_changed = false;
                // Only acknowledge requests consumed before this scan. A reload
                // queued during I/O belongs to the next batch.
                let mut completions = Vec::<oneshot::Sender<()>>::new();
                let mut debounce_timer = futures::future::Fuse::terminated();

                loop {
                    select_biased! {
                        _ = debounce_timer => {
                            if index_changed {
                                let index = this
                                    .update(cx, |this, cx| this.rebuild_extension_index(cx))?
                                    .await;
                                this.update(cx, |this, cx| this.extensions_updated(index, cx))?
                                    .await;
                                for completion in completions.drain(..) {
                                    completion.send(()).ok();
                                }
                                index_changed = false;
                            }
                        }
                        request = reload_rx.next() => {
                            let Some(request) = request else { break; };
                            let (modified, completion) = match request {
                                ReloadRequest::WaitForIndex(completion) => {
                                    if index_changed {
                                        completions.push(completion);
                                    } else {
                                        completion.send(()).ok();
                                    }
                                    continue;
                                }
                                ReloadRequest::Reload { modified, completion } => (modified, completion),
                            };
                            completions.extend(completion);
                            this.update(cx, |this, _cx| {
                                this.modified_extensions.extend(modified);
                            })?;
                            index_changed = true;
                            debounce_timer = cx.background_executor().timer(RELOAD_DEBOUNCE_DURATION).fuse()
                        }
                    }
                }

                anyhow::Ok(())
            }
            .map(drop)
            .await;
        }));

        // Watch the installed extensions directory for changes. Whenever changes are
        // detected, rebuild the extension index, and load/unload any extensions that
        // have been added, removed, or modified.
        this.tasks.push(cx.background_spawn({
            let fs = this.fs.clone();
            let reload_tx = this.reload_tx.clone();
            let installed_dir = this.installed_dir.clone();
            async move {
                let (mut paths, _) = fs.watch(&installed_dir, FS_WATCH_LATENCY).await;
                while let Some(events) = paths.next().await {
                    for event in events {
                        let Ok(event_path) = event.path.strip_prefix(&installed_dir) else {
                            continue;
                        };

                        let mut components = event_path.components();
                        if let Some(path::Component::Normal(extension_dir_name)) = components.next()
                            && let Some(extension_id) = extension_dir_name.to_str()
                        {
                            // On Windows, indexing can trigger a change on the directory
                            // itself. Recheck its manifest without unnecessarily restarting
                            // the extension. File changes still force a reload.
                            let metadata_only = cfg!(target_os = "windows")
                                && event.kind == Some(fs::PathEventKind::Changed)
                                && components.next().is_none();
                            let modified = (!metadata_only).then(|| extension_id.into());
                            reload_tx
                                .unbounded_send(ReloadRequest::Reload {
                                    modified,
                                    completion: None,
                                })
                                .ok();
                        }
                    }
                }
            }
        }));

        this
    }

    pub fn reload(
        &mut self,
        modified_extension: Option<Arc<str>>,
        cx: &mut Context<Self>,
    ) -> impl Future<Output = ()> + use<> {
        let (tx, rx) = oneshot::channel();
        self.reload_tx
            .unbounded_send(ReloadRequest::Reload {
                modified: modified_extension,
                completion: Some(tx),
            })
            .expect("reload task exited");
        cx.emit(Event::StartedReloading);
        async move {
            rx.await.ok();
        }
    }

    fn extensions_dir(&self) -> PathBuf {
        self.installed_dir.clone()
    }

    pub fn outstanding_operations(&self) -> &BTreeMap<Arc<str>, ExtensionOperation> {
        &self.outstanding_operations
    }

    pub fn installed_extensions(&self) -> &BTreeMap<Arc<str>, ExtensionIndexEntry> {
        &self.extension_index.extensions
    }

    /// Returns the status of the extension, where outstanding operations take
    /// precedence over the installed state.
    pub fn extension_status(&self, extension_id: &str) -> ExtensionStatus {
        match self.outstanding_operations.get(extension_id) {
            Some(ExtensionOperation::Install) => ExtensionStatus::Installing,
            Some(ExtensionOperation::Remove) => ExtensionStatus::Removing,
            Some(ExtensionOperation::Upgrade) => ExtensionStatus::Upgrading,
            None => match self.extension_index.extensions.get(extension_id) {
                Some(extension) => ExtensionStatus::Installed(extension.manifest.version.clone()),
                None => ExtensionStatus::NotInstalled,
            },
        }
    }

    pub fn is_dev_extension(&self, extension_id: &str) -> bool {
        self.extension_index
            .extensions
            .get(extension_id)
            .is_some_and(|extension| extension.dev)
    }

    pub fn dev_extensions(&self) -> impl Iterator<Item = &Arc<ExtensionManifest>> {
        self.extension_index
            .extensions
            .values()
            .filter_map(|extension| extension.dev.then_some(&extension.manifest))
    }

    pub fn extension_manifest_for_id(&self, extension_id: &str) -> Option<&Arc<ExtensionManifest>> {
        self.extension_index
            .extensions
            .get(extension_id)
            .map(|extension| &extension.manifest)
    }

    /// Returns the names of themes provided by extensions.
    pub fn extension_themes<'a>(
        &'a self,
        extension_id: &'a str,
    ) -> impl Iterator<Item = &'a Arc<str>> {
        self.extension_index
            .themes
            .iter()
            .filter_map(|(name, theme)| theme.extension.as_ref().eq(extension_id).then_some(name))
    }

    /// Returns the path to the theme file within an extension, if there is an
    /// extension that provides the theme.
    pub fn path_to_extension_theme(&self, theme_name: &str) -> Option<PathBuf> {
        let entry = self.extension_index.themes.get(theme_name)?;

        Some(
            self.extensions_dir()
                .join(entry.extension.as_ref())
                .join(&entry.path),
        )
    }

    /// Returns the names of icon themes provided by extensions.
    pub fn extension_icon_themes<'a>(
        &'a self,
        extension_id: &'a str,
    ) -> impl Iterator<Item = &'a Arc<str>> {
        self.extension_index
            .icon_themes
            .iter()
            .filter_map(|(name, icon_theme)| {
                icon_theme
                    .extension
                    .as_ref()
                    .eq(extension_id)
                    .then_some(name)
            })
    }

    /// Returns the path to the icon theme file within an extension, if there is
    /// an extension that provides the icon theme.
    pub fn path_to_extension_icon_theme(
        &self,
        icon_theme_name: &str,
    ) -> Option<(PathBuf, PathBuf)> {
        let entry = self.extension_index.icon_themes.get(icon_theme_name)?;

        let icon_theme_path = self
            .extensions_dir()
            .join(entry.extension.as_ref())
            .join(&entry.path);
        let icons_root_path = self.extensions_dir().join(entry.extension.as_ref());

        Some((icon_theme_path, icons_root_path))
    }

    // The cached index can be stale at startup. Join the same queue as the watcher
    // so neither automatic installs nor remote sync race a pending scan.
    fn wait_for_index(&self) -> oneshot::Receiver<()> {
        let (completion, ready) = oneshot::channel();
        self.reload_tx
            .unbounded_send(ReloadRequest::WaitForIndex(completion))
            .log_err();
        ready
    }

    fn update_extensions_on_startup(&self, cx: &mut Context<Self>) -> Task<Result<()>> {
        let ready = self.wait_for_index();
        cx.spawn(async move |this, cx| {
            ready.await.context("extension index unavailable")?;
            this.update(cx, |store, cx| {
                // A profile change during the scan may add or remove extension IDs.
                let extensions = ExtensionSettings::get_global(cx)
                    .auto_install_extensions
                    .keys()
                    .cloned()
                    .collect();
                store.install_missing_extensions(extensions, MarketplaceInstall::Startup, cx);
                store.check_for_updates(cx)
            })?
            .await
        })
    }

    pub fn install_dev_container_extensions(
        &self,
        extensions: Vec<Arc<str>>,
        cx: &mut Context<Self>,
    ) -> Task<Result<()>> {
        let ready = self.wait_for_index();
        cx.spawn(async move |this, cx| {
            ready.await.context("extension index unavailable")?;
            this.update(cx, |store, cx| {
                store.install_missing_extensions(extensions, MarketplaceInstall::DevContainer, cx)
            })
        })
    }

    fn install_missing_extensions(
        &mut self,
        extensions: Vec<Arc<str>>,
        request: MarketplaceInstall,
        cx: &mut Context<Self>,
    ) {
        for id in extensions {
            if !self.extension_index.extensions.contains_key(&id)
                && !self.outstanding_operations.contains_key(&id)
                && !SUPPRESSED_EXTENSIONS.contains(id.as_ref())
                && valid_marketplace_segment(&id)
                && request.enabled(&id, ExtensionSettings::get_global(cx))
            {
                self.install_or_upgrade_extension(id, request.clone(), cx)
                    .detach_and_log_err(cx);
            }
        }
    }

    fn check_for_updates(&self, cx: &mut Context<Self>) -> Task<Result<()>> {
        let settings = ExtensionSettings::get_global(cx);
        let installed: BTreeMap<_, _> = self
            .extension_index
            .extensions
            .iter()
            .filter(|(id, entry)| {
                !entry.dev
                    && settings.should_auto_update(id)
                    && valid_marketplace_segment(id)
                    && !id.contains(',')
            })
            .map(|(id, entry)| (id.clone(), entry.manifest.version.clone()))
            .collect();
        if installed.is_empty() {
            return Task::ready(Ok(()));
        }

        let ids = installed
            .keys()
            .map(AsRef::as_ref)
            .collect::<Vec<&str>>()
            .join(",");
        let channel = ReleaseChannel::global(cx);
        let schema_versions = schema_version_range();
        let wasm_api_versions = wasm_api_version_range(channel);
        let url = marketplace_url(
            &["updates"],
            &[
                ("min_schema_version", &schema_versions.start().to_string()),
                ("max_schema_version", &schema_versions.end().to_string()),
                (
                    "min_wasm_api_version",
                    &wasm_api_versions.start().to_string(),
                ),
                ("max_wasm_api_version", &wasm_api_versions.end().to_string()),
                ("ids", &ids),
            ],
        );
        let updates = self.fetch_extensions_from_api(url, None, cx);
        cx.spawn(async move |this, cx| {
            for extension in updates.await? {
                let task = this.update(cx, |store, cx| {
                    let id = &extension.id;
                    let entry = store.extension_index.extensions.get(id)?;
                    // Never let a stale registry response undo a removal, version pin or dev override.
                    if entry.dev
                        || installed.get(id) != Some(&entry.manifest.version)
                        || !ExtensionSettings::get_global(cx).should_auto_update(id)
                        || !is_version_compatible(channel, &extension)
                        || Version::parse(&entry.manifest.version).ok()?
                            >= Version::parse(&extension.manifest.version).ok()?
                    {
                        return None;
                    }
                    let request = MarketplaceInstall::AutoUpdate {
                        from: entry.manifest.version.clone(),
                        to: extension.manifest.version,
                    };
                    Some(store.install_or_upgrade_extension(extension.id, request, cx))
                })?;
                if let Some(task) = task {
                    task.await.log_err();
                }
            }
            Ok(())
        })
    }

    pub fn fetch_extensions(
        &self,
        search: Option<&str>,
        provides_filter: Option<&BTreeSet<ExtensionProvides>>,
        cx: &mut Context<Self>,
    ) -> Task<Result<Vec<ExtensionMetadata>>> {
        let version = SchemaVersion::CURRENT.to_string();
        let mut query = vec![("max_schema_version", version.as_str())];
        if let Some(search) = search {
            query.push(("filter", search));
        }

        let provides_filter = provides_filter.map(|provides_filter| {
            provides_filter
                .iter()
                .map(|provides| provides.to_string())
                .collect::<Vec<_>>()
                .join(",")
        });
        if let Some(provides_filter) = provides_filter.as_deref() {
            query.push(("provides", provides_filter));
        }

        self.fetch_extensions_from_api(marketplace_url(&[], &query), None, cx)
    }

    pub fn fetch_extension_versions(
        &self,
        extension_id: &str,
        cx: &mut Context<Self>,
    ) -> Task<Result<Vec<ExtensionMetadata>>> {
        self.fetch_extensions_from_api(
            marketplace_url(&[extension_id], &[]),
            Some(extension_id),
            cx,
        )
    }

    fn fetch_extensions_from_api(
        &self,
        url: Result<Url>,
        requested_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Task<Result<Vec<ExtensionMetadata>>> {
        let requested_id = requested_id.map(str::to_owned);
        let http_client = self.http_client.clone();
        cx.spawn(async move |_, _| {
            let mut response = http_client
                .get(url?.as_ref(), AsyncBody::empty(), true)
                .await?;

            anyhow::ensure!(
                response.status().is_success(),
                "extension registry returned {}",
                response.status()
            );
            let mut body = Vec::new();
            response
                .body_mut()
                .read_to_end(&mut body)
                .await
                .context("error reading extensions")?;

            let mut response: GetExtensionsResponse = serde_json::from_slice(&body)?;

            response.data.retain(|extension| {
                let provides = &extension.manifest.provides;
                requested_id
                    .as_deref()
                    .is_none_or(|id| id == extension.id.as_ref())
                    && valid_marketplace_segment(&extension.id)
                    && valid_marketplace_segment(&extension.manifest.version)
                    && !SUPPRESSED_EXTENSIONS.contains(extension.id.as_ref())
                    && (provides.is_empty() || provides.iter().any(ExtensionProvides::is_supported))
            });

            Ok(response.data)
        })
    }

    fn wait_for_operation(&self, id: &str, cx: &mut Context<Self>) -> Option<Task<Result<()>>> {
        let (id, _) = self.outstanding_operations.get_key_value(id)?;
        let id = id.clone();
        let (tx, ready) = oneshot::channel();
        let mut tx = Some(tx);
        let subscription = cx.observe_self(move |store, _| {
            if !store.outstanding_operations.contains_key(&id)
                && let Some(tx) = tx.take()
            {
                tx.send(()).ok();
            }
        });
        Some(cx.spawn(async move |_, _| {
            let result = ready.await.context("extension store dropped");
            drop(subscription);
            result
        }))
    }

    fn finish_operation(&mut self, id: &str, cx: &mut Context<Self>) {
        self.outstanding_operations.remove(id);
        // A startup update may still be in flight when the user confirms
        // a version. Honor the most recent explicit choice, even on failure.
        if let Some((id, version)) = self.pending_version_selections.remove_entry(id) {
            self.install_extension(id, version, cx);
        }
        cx.notify();
    }

    pub fn install_extension(
        &mut self,
        extension_id: Arc<str>,
        version: Arc<str>,
        cx: &mut Context<Self>,
    ) {
        if self.outstanding_operations.contains_key(&extension_id) {
            self.pending_version_selections
                .insert(extension_id, version);
            return;
        }
        self.install_or_upgrade_extension(extension_id, MarketplaceInstall::Selected(version), cx)
            .detach_and_log_err(cx);
    }

    pub fn install_latest_extension(&mut self, extension_id: Arc<str>, cx: &mut Context<Self>) {
        self.install_or_upgrade_extension(extension_id, MarketplaceInstall::Latest, cx)
            .detach_and_log_err(cx);
    }

    pub fn upgrade_extension(
        &mut self,
        extension_id: Arc<str>,
        version: Arc<str>,
        cx: &mut Context<Self>,
    ) -> Task<Result<()>> {
        self.install_or_upgrade_extension(extension_id, MarketplaceInstall::Upgrade(version), cx)
    }

    fn install_or_upgrade_extension(
        &mut self,
        extension_id: Arc<str>,
        request: MarketplaceInstall,
        cx: &mut Context<Self>,
    ) -> Task<Result<()>> {
        let url = match request.download_url(&extension_id, ReleaseChannel::global(cx)) {
            Ok(url) => url,
            Err(error) => return Task::ready(Err(error)),
        };
        let operation = match request {
            MarketplaceInstall::Upgrade(_) | MarketplaceInstall::AutoUpdate { .. } => {
                ExtensionOperation::Upgrade
            }
            _ => ExtensionOperation::Install,
        };
        let extension_dir = self.installed_dir.join(extension_id.as_ref());
        let staging_dir = self.staging_dir.clone();
        let http_client = self.http_client.clone();
        let fs = self.fs.clone();
        let pin_version = matches!(request, MarketplaceInstall::Selected(_));

        match self.outstanding_operations.entry(extension_id.clone()) {
            btree_map::Entry::Occupied(_) => return Task::ready(Ok(())),
            btree_map::Entry::Vacant(e) => e.insert(operation),
        };
        cx.notify();

        cx.spawn(async move |this, cx| {
            let _finish = cx.on_drop(&this, {
                let extension_id = extension_id.clone();
                move |this, cx| this.finish_operation(&extension_id, cx)
            });

            if request.only_if_missing() && fs.metadata(&extension_dir).await?.is_some() {
                this.update(cx, |store, cx| store.reload(None, cx))?.await;
                return Ok(());
            }

            let (temp_dir, staged) = cx
                .background_spawn(stage_extension_download(
                    http_client,
                    fs.clone(),
                    url,
                    staging_dir,
                    extension_id.clone(),
                    request.requested_version().cloned(),
                ))
                .await?;

            if !this.read_with(cx, |_, cx| {
                request.enabled(&extension_id, ExtensionSettings::get_global(cx))
            })? {
                cx.background_spawn(async move { drop(temp_dir) }).detach();
                return Ok(());
            }
            let published = cx
                .background_spawn(async move {
                    publish_installation(fs, temp_dir, &staged, &extension_dir, &request).await
                })
                .await?;
            this.update(cx, |store, cx| {
                store.reload(published.then(|| extension_id.clone()), cx)
            })?
            .await;

            if published && matches!(operation, ExtensionOperation::Install) {
                this.update(cx, |this, cx| {
                    this.extension_installed(extension_id, pin_version, cx);
                })?;
            }
            Ok(())
        })
    }

    fn extension_installed(
        &self,
        extension_id: Arc<str>,
        pin_version: bool,
        cx: &mut Context<Self>,
    ) {
        if pin_version {
            let id = extension_id.clone();
            settings::update_settings_file(self.fs.clone(), cx, move |content, _| {
                content.extension.auto_update_extensions.insert(id, false);
            });
        }
        cx.emit(Event::ExtensionInstalled(extension_id.clone()));
        if let Some(events) = ExtensionEvents::try_global(cx)
            && let Some(manifest) = self.extension_manifest_for_id(&extension_id)
        {
            events.update(cx, |this, cx| {
                this.emit(extension::Event::ExtensionInstalled(manifest.clone()), cx)
            });
        }
    }

    pub fn uninstall_extension(
        &mut self,
        extension_id: Arc<str>,
        cx: &mut Context<Self>,
    ) -> Task<Result<()>> {
        let extension_dir = self.installed_dir.join(extension_id.as_ref());
        let work_dir = self.wasm_host.work_dir.join(extension_id.as_ref());
        let fs = self.fs.clone();

        let extension_manifest = self.extension_manifest_for_id(&extension_id).cloned();

        match self.outstanding_operations.entry(extension_id.clone()) {
            btree_map::Entry::Occupied(_) => return Task::ready(Ok(())),
            btree_map::Entry::Vacant(e) => e.insert(ExtensionOperation::Remove),
        };

        cx.spawn(async move |extension_store, cx| {
            let _finish = cx.on_drop(&extension_store, {
                let extension_id = extension_id.clone();
                move |this, cx| this.finish_operation(&extension_id, cx)
            });

            fs.remove_dir(
                &extension_dir,
                RemoveOptions {
                    recursive: true,
                    ignore_if_not_exists: true,
                },
            )
            .await
            .with_context(|| format!("Removing extension dir {extension_dir:?}"))?;

            extension_store
                .update(cx, |extension_store, cx| extension_store.reload(None, cx))?
                .await;

            // There's a race between wasm extension fully stopping and the directory removal.
            // On Windows, it's impossible to remove a directory that has a process running in it.
            for i in 0..3 {
                cx.background_executor()
                    .timer(Duration::from_millis(i * 100))
                    .await;
                let removal_result = fs
                    .remove_dir(
                        &work_dir,
                        RemoveOptions {
                            recursive: true,
                            ignore_if_not_exists: true,
                        },
                    )
                    .await;
                match removal_result {
                    Ok(()) => break,
                    Err(e) => {
                        if i == 2 {
                            log::error!("Failed to remove extension work dir {work_dir:?} : {e}");
                        }
                    }
                }
            }

            extension_store.update(cx, |_, cx| {
                cx.emit(Event::ExtensionUninstalled(extension_id.clone()));
                if let Some(events) = ExtensionEvents::try_global(cx)
                    && let Some(manifest) = extension_manifest
                {
                    events.update(cx, |this, cx| {
                        this.emit(extension::Event::ExtensionUninstalled(manifest.clone()), cx)
                    });
                }
            })?;

            anyhow::Ok(())
        })
    }

    pub fn install_dev_extension(
        &mut self,
        extension_source_path: PathBuf,
        cx: &mut Context<Self>,
    ) -> Task<Result<()>> {
        let extensions_dir = self.extensions_dir();
        let fs = self.fs.clone();
        let builder = self.builder.clone();

        cx.spawn(async move |this, cx| {
            let mut extension_manifest =
                ExtensionManifest::load(fs.clone(), &extension_source_path).await?;
            let extension_id = extension_manifest.id.clone();

            // A startup download can create or replace the marketplace copy.
            // Wait before deciding whether it needs to be uninstalled.
            while let Some(pending) =
                this.update(cx, |store, cx| store.wait_for_operation(&extension_id, cx))?
            {
                pending.await?;
            }
            if let Some(uninstall) = this.update(cx, |store, cx| {
                store
                    .extension_index
                    .extensions
                    .get(&extension_id)
                    .is_some_and(|entry| !entry.dev)
                    .then(|| store.uninstall_extension(extension_id.clone(), cx))
            })? {
                uninstall.await?;
            }

            this.update(cx, |store, cx| {
                let btree_map::Entry::Vacant(slot) =
                    store.outstanding_operations.entry(extension_id.clone())
                else {
                    bail!("another operation on extension {extension_id} is in progress");
                };
                slot.insert(ExtensionOperation::Install);
                cx.notify();
                anyhow::Ok(())
            })??;

            let _finish = cx.on_drop(&this, {
                let extension_id = extension_id.clone();
                move |this, cx| this.finish_operation(&extension_id, cx)
            });

            cx.background_spawn({
                let extension_source_path = extension_source_path.clone();
                let fs = fs.clone();
                async move {
                    builder
                        .compile_extension(
                            &extension_source_path,
                            &mut extension_manifest,
                            CompileExtensionOptions::dev(),
                            fs,
                        )
                        .await
                }
            })
            .await
            .inspect_err(|error| {
                util::log_err(error);
            })?;

            let output_path = &extensions_dir.join(extension_id.as_ref());
            if let Some(metadata) = fs.metadata(output_path).await? {
                if metadata.is_symlink {
                    fs.remove_file(
                        output_path,
                        RemoveOptions {
                            recursive: false,
                            ignore_if_not_exists: true,
                        },
                    )
                    .await?;
                } else {
                    bail!("extension {extension_id} is still installed");
                }
            }

            fs.create_symlink(output_path, extension_source_path)
                .await?;

            this.update(cx, |this, cx| this.reload(None, cx))?.await;
            this.update(cx, |this, cx| {
                this.extension_installed(extension_id, false, cx)
            })?;

            Ok(())
        })
    }

    pub fn rebuild_dev_extension(&mut self, extension_id: Arc<str>, cx: &mut Context<Self>) {
        let path = self.installed_dir.join(extension_id.as_ref());
        let builder = self.builder.clone();
        let fs = self.fs.clone();

        match self.outstanding_operations.entry(extension_id.clone()) {
            btree_map::Entry::Occupied(_) => return,
            btree_map::Entry::Vacant(e) => e.insert(ExtensionOperation::Upgrade),
        };

        cx.notify();
        let compile = cx.background_spawn(async move {
            let mut manifest = ExtensionManifest::load(fs.clone(), &path).await?;
            builder
                .compile_extension(&path, &mut manifest, CompileExtensionOptions::dev(), fs)
                .await
        });

        cx.spawn(async move |this, cx| {
            let result = compile.await;

            this.update(cx, |this, cx| this.finish_operation(&extension_id, cx))?;

            if result.is_ok() {
                this.update(cx, |this, cx| this.reload(Some(extension_id), cx))?
                    .await;
            }

            result
        })
        .detach_and_log_err(cx)
    }

    /// Updates the set of installed extensions.
    ///
    /// First, this unloads any themes, languages, or grammars that are
    /// no longer in the manifest, or whose files have changed on disk.
    /// Then it loads any themes, languages, or grammars that are newly
    /// added to the manifest, or whose files have changed on disk.
    #[ztracing::instrument(skip_all)]
    fn extensions_updated(
        &mut self,
        mut new_index: ExtensionIndex,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let old_index = &self.extension_index;

        new_index
            .extensions
            .retain(|id, _| !SUPPRESSED_EXTENSIONS.contains(id.as_ref()));
        new_index
            .themes
            .retain(|_, entry| new_index.extensions.contains_key(&entry.extension));
        new_index
            .icon_themes
            .retain(|_, entry| new_index.extensions.contains_key(&entry.extension));
        new_index
            .languages
            .retain(|_, entry| new_index.extensions.contains_key(&entry.extension));

        // Determine which extensions need to be loaded and unloaded, based
        // on the changes to the manifest and the extensions that we know have been
        // modified.
        let mut extensions_to_unload = Vec::default();
        let mut extensions_to_load = Vec::default();
        {
            let mut old_keys = old_index.extensions.iter().peekable();
            let mut new_keys = new_index.extensions.iter().peekable();
            loop {
                match (old_keys.peek(), new_keys.peek()) {
                    (None, None) => break,
                    (None, Some(_)) => {
                        extensions_to_load.push(new_keys.next().unwrap().0.clone());
                    }
                    (Some(_), None) => {
                        extensions_to_unload.push(old_keys.next().unwrap().0.clone());
                    }
                    (Some((old_key, _)), Some((new_key, _))) => match old_key.cmp(new_key) {
                        Ordering::Equal => {
                            let (old_key, old_value) = old_keys.next().unwrap();
                            let (new_key, new_value) = new_keys.next().unwrap();
                            if old_value != new_value || self.modified_extensions.contains(old_key)
                            {
                                extensions_to_unload.push(old_key.clone());
                                extensions_to_load.push(new_key.clone());
                            }
                        }
                        Ordering::Less => {
                            extensions_to_unload.push(old_keys.next().unwrap().0.clone());
                        }
                        Ordering::Greater => {
                            extensions_to_load.push(new_keys.next().unwrap().0.clone());
                        }
                    },
                }
            }
            self.modified_extensions.clear();
        }

        if extensions_to_load.is_empty() && extensions_to_unload.is_empty() {
            return Task::ready(());
        }

        let reload_count = extensions_to_unload
            .iter()
            .filter(|id| extensions_to_load.contains(id))
            .count();

        log::info!(
            "extensions updated. loading {}, reloading {}, unloading {}",
            extensions_to_load.len() - reload_count,
            reload_count,
            extensions_to_unload.len() - reload_count
        );

        let remote_sync_changed = !self.remote_clients.is_empty() && {
            let old_remote = old_index.extensions_to_sync_to_remote();
            let new_remote = new_index.extensions_to_sync_to_remote();
            extensions_to_unload
                .iter()
                .any(|id| old_remote.contains(id))
                || extensions_to_load.iter().any(|id| new_remote.contains(id))
        };

        let themes_to_remove = old_index
            .themes
            .iter()
            .filter_map(|(name, entry)| {
                if extensions_to_unload.contains(&entry.extension) {
                    Some(name.clone().into())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        let icon_themes_to_remove = old_index
            .icon_themes
            .iter()
            .filter_map(|(name, entry)| {
                if extensions_to_unload.contains(&entry.extension) {
                    Some(name.clone().into())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        let mut languages_to_remove = Vec::new();
        let mut languages_to_readd = Vec::new();
        for (name, entry) in &old_index.languages {
            if !extensions_to_unload.contains(&entry.extension) {
                continue;
            }
            match new_index.languages.get(name) {
                Some(new_entry) if !extensions_to_load.contains(&new_entry.extension) => {
                    languages_to_readd.push((name.clone(), new_entry.clone()));
                }
                _ => languages_to_remove.push(name.clone()),
            }
        }
        let mut grammars_to_remove = Vec::new();
        let mut server_removal_tasks = Vec::with_capacity(extensions_to_unload.len());
        for extension_id in &extensions_to_unload {
            let Some(extension) = old_index.extensions.get(extension_id) else {
                continue;
            };
            grammars_to_remove.extend(extension.manifest.grammars.keys().cloned());
            for (language_server_name, config) in &extension.manifest.language_servers {
                for language in config.languages() {
                    server_removal_tasks.push(self.proxy.remove_language_server(
                        &language,
                        language_server_name,
                        cx,
                    ));
                }
            }
        }

        self.wasm_extensions
            .retain(|(extension, _)| !extensions_to_unload.contains(&extension.id));
        self.proxy.remove_user_themes(themes_to_remove);
        self.proxy.remove_icon_themes(icon_themes_to_remove);
        self.proxy
            .remove_languages(&languages_to_remove, &grammars_to_remove);

        // Remove semantic token rules for languages being unloaded.
        let semantic_token_rules_to_remove = languages_to_remove
            .iter()
            .filter(|language| !self.proxy.is_language_registered(language))
            .chain(languages_to_readd.iter().map(|(name, _)| name))
            .collect::<Vec<_>>();
        if !semantic_token_rules_to_remove.is_empty() {
            SettingsStore::update_global(cx, |store, _| {
                for language in semantic_token_rules_to_remove {
                    store.remove_language_semantic_token_rules(language.as_ref());
                }
            });
        }

        let mut grammars_to_add = Vec::new();
        let mut themes_to_add = Vec::new();
        let mut icon_themes_to_add = Vec::new();
        let mut snippets_to_add = Vec::new();
        for extension_id in &extensions_to_load {
            let Some(extension) = new_index.extensions.get(extension_id) else {
                continue;
            };

            grammars_to_add.extend(extension.manifest.grammars.keys().map(|grammar_name| {
                let mut grammar_path = self.installed_dir.clone();
                grammar_path.extend([extension_id.as_ref(), "grammars"]);
                grammar_path.push(grammar_name.as_ref());
                grammar_path.set_extension("wasm");
                (grammar_name.clone(), grammar_path)
            }));
            themes_to_add.extend(extension.manifest.themes.iter().map(|theme_path| {
                let mut path = self.installed_dir.clone();
                path.extend([Path::new(extension_id.as_ref()), theme_path.as_std_path()]);
                path
            }));
            icon_themes_to_add.extend(extension.manifest.icon_themes.iter().map(
                |icon_theme_path| {
                    let mut path = self.installed_dir.clone();
                    path.extend([
                        Path::new(extension_id.as_ref()),
                        icon_theme_path.as_std_path(),
                    ]);

                    let mut icons_root_path = self.installed_dir.clone();
                    icons_root_path.extend([Path::new(extension_id.as_ref())]);

                    (path, icons_root_path)
                },
            ));
            snippets_to_add.extend(extension.manifest.snippets.iter().flat_map(|snippets| {
                snippets.paths().map(|snippets_path| {
                    let mut path = self.installed_dir.clone();
                    path.extend([Path::new(extension_id.as_ref()), snippets_path.as_path()]);
                    path
                })
            }));
        }

        for (name, entry) in &languages_to_readd {
            let Some(grammar_name) = entry.grammar.clone() else {
                continue;
            };
            if !grammars_to_remove.contains(&grammar_name) {
                continue;
            }
            let owner = std::iter::once(&entry.extension)
                .chain(new_index.extensions.keys())
                .find(|id| {
                    new_index
                        .extensions
                        .get(id.as_ref())
                        .is_some_and(|extension| {
                            extension.manifest.grammars.contains_key(&grammar_name)
                        })
                });
            let Some(owner) = owner else {
                log::warn!(
                    "not re-registering grammar {grammar_name} for language {name}: no installed extension provides it"
                );
                continue;
            };
            let mut grammar_path = self.installed_dir.clone();
            grammar_path.extend([owner.as_ref(), "grammars"]);
            grammar_path.push(grammar_name.as_ref());
            grammar_path.set_extension("wasm");
            grammars_to_add.push((grammar_name, grammar_path));
        }

        self.proxy.register_grammars(grammars_to_add);
        let languages_to_add = new_index
            .languages
            .iter()
            .filter(|(_, entry)| extensions_to_load.contains(&entry.extension))
            .map(|(name, entry)| (name.clone(), entry.clone()))
            .chain(languages_to_readd)
            .collect::<Vec<_>>();
        let mut semantic_token_rules_paths: Vec<(LanguageName, PathBuf)> = Vec::new();
        for (language_name, language) in languages_to_add {
            let mut language_path = self.installed_dir.clone();
            language_path.extend([
                Path::new(language.extension.as_ref()),
                language.path.as_path(),
            ]);
            let rules_path = language_path.join(SemanticTokenRules::FILE_NAME);

            let registered = self.proxy.register_language(
                language_name.clone(),
                language.grammar.clone(),
                language.matcher.clone(),
                language.hidden,
                Arc::new({
                    let fs = self.fs.clone();
                    let query_files = language.query_files;
                    move || {
                        let fs = fs.clone();
                        let language_path = language_path.clone();
                        async move { load_plugin_language(fs, &language_path, query_files).await }
                            .boxed()
                    }
                }),
            );
            if !registered {
                continue;
            }

            semantic_token_rules_paths.push((language_name, rules_path));
        }

        let fs = self.fs.clone();
        let wasm_host = self.wasm_host.clone();
        let root_dir = self.installed_dir.clone();
        let proxy = self.proxy.clone();
        let extension_entries = extensions_to_load
            .iter()
            .filter_map(|name| new_index.extensions.get(name).cloned())
            .collect::<Vec<_>>();
        self.extension_index = new_index;
        cx.notify();
        cx.emit(Event::ExtensionsUpdated);
        if remote_sync_changed {
            self.sync_remote_clients();
        }

        cx.spawn(async move |this, cx| {
            let semantic_token_rules_to_add = cx
                .background_spawn({
                    let fs = fs.clone();
                    async move {
                        let _ = join_all(server_removal_tasks).await;
                        for theme_path in themes_to_add {
                            proxy
                                .load_user_theme(theme_path, fs.clone())
                                .await
                                .log_err();
                        }

                        for (icon_theme_path, icons_root_path) in icon_themes_to_add {
                            proxy
                                .load_icon_theme(icon_theme_path, icons_root_path, fs.clone())
                                .await
                                .log_err();
                        }

                        for snippets_path in &snippets_to_add {
                            match fs
                                .load(snippets_path)
                                .await
                                .with_context(|| format!("Loading snippets from {snippets_path:?}"))
                            {
                                Ok(snippets_contents) => {
                                    proxy
                                        .register_snippet(snippets_path, &snippets_contents)
                                        .log_err();
                                }
                                Err(e) => log::error!("Cannot load snippets: {e:#}"),
                            }
                        }

                        // Load semantic token rules if present in the language directory.
                        let mut semantic_token_rules_to_add = Vec::new();
                        for (language_name, rules_path) in semantic_token_rules_paths {
                            if !fs.is_file(&rules_path).await {
                                continue;
                            }
                            let rules = fs
                                .load(&rules_path)
                                .await
                                .and_then(|content| SemanticTokenRules::parse(&content));
                            if let Some(rules) = rules.log_err() {
                                semantic_token_rules_to_add.push((language_name, rules));
                            }
                        }
                        semantic_token_rules_to_add
                    }
                })
                .await;

            // Register semantic token rules for newly loaded extension languages.
            if !semantic_token_rules_to_add.is_empty() {
                this.update(cx, |_, cx| {
                    SettingsStore::update_global(cx, |store, _| {
                        for (language_name, rules) in semantic_token_rules_to_add {
                            store.set_language_semantic_token_rules(language_name.0, rules);
                        }
                    })
                })
                .ok();
            }

            let mut wasm_extensions = Vec::new();
            for extension in extension_entries {
                if extension.manifest.lib.kind.is_none() {
                    continue;
                };

                let extension_path = root_dir.join(extension.manifest.id.as_ref());
                let wasm_extension = WasmExtension::load(
                    &extension_path,
                    &extension.manifest,
                    wasm_host.clone(),
                    cx,
                )
                .await
                .with_context(|| format!("Loading extension from {extension_path:?}"));

                match wasm_extension {
                    Ok(wasm_extension) => {
                        wasm_extensions.push((extension.manifest.clone(), wasm_extension))
                    }
                    Err(e) => {
                        log::error!(
                            "Failed to load extension: {}, {:#}",
                            extension.manifest.id,
                            e
                        );
                        this.update(cx, |_, cx| {
                            cx.emit(Event::ExtensionFailedToLoad(extension.manifest.id.clone()))
                        })
                        .ok();
                    }
                }
            }

            this.update(cx, |this, cx| {
                for (manifest, wasm_extension) in &wasm_extensions {
                    let extension = Arc::new(wasm_extension.clone());

                    for (language_server_id, language_server_config) in &manifest.language_servers {
                        for language in language_server_config.languages() {
                            this.proxy.register_language_server(
                                extension.clone(),
                                language_server_id.clone(),
                                language,
                            );
                        }
                    }
                }

                this.wasm_extensions.extend(wasm_extensions);
                this.proxy.set_extensions_loaded();
                this.proxy.reload_current_theme(cx);
                this.proxy.reload_current_icon_theme(cx);

                if let Some(events) = ExtensionEvents::try_global(cx) {
                    events.update(cx, |this, cx| {
                        this.emit(extension::Event::ExtensionsInstalledChanged, cx)
                    });
                }
            })
            .ok();
        })
    }

    fn rebuild_extension_index(&self, cx: &mut Context<Self>) -> Task<ExtensionIndex> {
        let fs = self.fs.clone();
        let work_dir = self.wasm_host.work_dir.clone();
        let extensions_dir = self.installed_dir.clone();
        let index_path = self.index_path.clone();
        let proxy = self.proxy.clone();
        cx.background_spawn(async move {
            let start_time = Instant::now();
            let mut index = ExtensionIndex::default();

            fs.create_dir(&work_dir).await.log_err();
            fs.create_dir(&extensions_dir).await.log_err();

            let extension_paths = fs.read_dir(&extensions_dir).await;
            if let Ok(mut extension_paths) = extension_paths {
                while let Some(extension_dir) = extension_paths.next().await {
                    let Ok(extension_dir) = extension_dir else {
                        continue;
                    };

                    if extension_dir
                        .file_name()
                        .is_some_and(|file_name| file_name == ".DS_Store")
                    {
                        continue;
                    }

                    Self::add_extension_to_index(
                        fs.clone(),
                        extension_dir,
                        &mut index,
                        proxy.clone(),
                    )
                    .await
                    .log_err();
                }
            }

            if let Ok(index_json) = serde_json::to_string_pretty(&index) {
                fs.save(&index_path, &index_json.as_str().into(), Default::default())
                    .await
                    .context("failed to save extension index")
                    .log_err();
            }

            log::info!("rebuilt extension index in {:?}", start_time.elapsed());
            index
        })
    }

    async fn add_extension_to_index(
        fs: Arc<dyn Fs>,
        extension_dir: PathBuf,
        index: &mut ExtensionIndex,
        proxy: Arc<ExtensionHostProxy>,
    ) -> Result<()> {
        let mut extension_manifest = ExtensionManifest::load(fs.clone(), &extension_dir).await?;
        let extension_id = extension_manifest.id.clone();

        // TODO: distinguish dev extensions more explicitly, by the absence
        // of a checksum file that we'll create when downloading normal extensions.
        let is_dev = fs
            .metadata(&extension_dir)
            .await?
            .with_context(|| format!("missing extension directory {extension_dir:?}"))?
            .is_symlink;

        let language_dir = extension_dir.join("languages");
        if let Ok(mut language_paths) = fs.read_dir(&language_dir).await {
            while let Some(language_path) = language_paths.next().await {
                let language_path = language_path
                    .with_context(|| format!("reading entries in language dir {language_dir:?}"))?;
                let Ok(relative_path) = language_path.strip_prefix(&extension_dir) else {
                    continue;
                };
                let Ok(Some(fs_metadata)) = fs.metadata(&language_path).await else {
                    continue;
                };
                if !fs_metadata.is_dir {
                    continue;
                }
                let config = {
                    let fs = fs.clone();
                    let language_config_path = language_path.join(LanguageConfig::FILE_NAME);
                    async move {
                        let config = fs.load(&language_config_path).await.with_context(|| {
                            format!("loading language config from {language_config_path:?}")
                        })?;
                        LanguageConfig::from_toml(&config).map_err(anyhow::Error::from)
                    }
                };
                let query_files = async {
                    Ok(discover_query_files(fs.clone(), &language_path)
                        .await
                        .log_err())
                };
                let (config, query_files) = futures::try_join!(config, query_files)?;

                let relative_path = relative_path.to_rel_path_buf()?;
                if !extension_manifest.languages.contains(&relative_path) {
                    extension_manifest.languages.push(relative_path.clone());
                }

                index.languages.insert(
                    config.name.clone(),
                    ExtensionIndexLanguageEntry {
                        extension: extension_id.clone(),
                        path: relative_path.as_std_path().to_path_buf(),
                        matcher: config.matcher,
                        hidden: config.hidden,
                        grammar: config.grammar,
                        query_files,
                    },
                );
            }
        }

        if let Ok(mut theme_paths) = fs.read_dir(&extension_dir.join("themes")).await {
            while let Some(theme_path) = theme_paths.next().await {
                let theme_path = theme_path?;
                let Ok(relative_path) = theme_path.strip_prefix(&extension_dir) else {
                    continue;
                };

                let Some(theme_families) = proxy
                    .list_theme_names(theme_path.clone(), fs.clone())
                    .await
                    .log_err()
                else {
                    continue;
                };

                let relative_path = relative_path.to_rel_path_buf()?;
                if !extension_manifest.themes.contains(&relative_path) {
                    extension_manifest.themes.push(relative_path.clone());
                }

                for theme_name in theme_families {
                    index.themes.insert(
                        theme_name.into(),
                        ExtensionIndexThemeEntry {
                            extension: extension_id.clone(),
                            path: relative_path.as_std_path().to_path_buf(),
                        },
                    );
                }
            }
        }

        if let Ok(mut icon_theme_paths) = fs.read_dir(&extension_dir.join("icon_themes")).await {
            while let Some(icon_theme_path) = icon_theme_paths.next().await {
                let icon_theme_path = icon_theme_path?;
                let Ok(relative_path) = icon_theme_path.strip_prefix(&extension_dir) else {
                    continue;
                };

                let Some(icon_theme_families) = proxy
                    .list_icon_theme_names(icon_theme_path.clone(), fs.clone())
                    .await
                    .log_err()
                else {
                    continue;
                };

                let relative_path = relative_path.to_rel_path_buf()?;
                if !extension_manifest.icon_themes.contains(&relative_path) {
                    extension_manifest.icon_themes.push(relative_path.clone());
                }

                for icon_theme_name in icon_theme_families {
                    index.icon_themes.insert(
                        icon_theme_name.into(),
                        ExtensionIndexIconThemeEntry {
                            extension: extension_id.clone(),
                            path: relative_path.as_std_path().to_path_buf(),
                        },
                    );
                }
            }
        }

        let extension_wasm_path = extension_dir.join("extension.wasm");
        if fs.is_file(&extension_wasm_path).await {
            extension_manifest
                .lib
                .kind
                .get_or_insert(ExtensionLibraryKind::Rust);
        }

        index.extensions.insert(
            extension_id.clone(),
            ExtensionIndexEntry {
                dev: is_dev,
                manifest: Arc::new(extension_manifest),
            },
        );

        Ok(())
    }

    fn prepare_remote_extension(
        &self,
        offered: &proto::Extension,
        tmp_dir: PathBuf,
        cx: &mut Context<Self>,
    ) -> Task<Result<()>> {
        let id = offered.id.as_str();
        let Some(entry) = self.extension_index.extensions.get(id).filter(|entry| {
            valid_marketplace_segment(id)
                && entry.dev == offered.dev
                && entry.manifest.id.as_ref() == id
                && entry.manifest.version.as_ref() == offered.version
        }) else {
            return Task::ready(Err(anyhow!("extension {id} changed; sync again")));
        };
        // An index change can reach the peer while the local loader is still
        // finishing the install. Wait for it, then revalidate the original offer.
        if let Some(pending) = self.wait_for_operation(id, cx) {
            let offered = offered.clone();
            return cx.spawn(async move |this, cx| {
                with_remote_sync_timeout(
                    cx,
                    REMOTE_SYNC_TIMEOUT,
                    "waiting for a local extension operation",
                    pending,
                )
                .await?;
                this.update(cx, |store, cx| {
                    store.prepare_remote_extension(&offered, tmp_dir, cx)
                })?
                .await
            });
        }
        let src_dir = self.extensions_dir().join(id);
        let entry = entry.clone();
        let fs = self.fs.clone();
        cx.background_spawn(async move {
            const EXTENSION_TOML: &str = "extension.toml";
            const EXTENSION_WASM: &str = "extension.wasm";
            const CONFIG_TOML: &str = LanguageConfig::FILE_NAME;

            let id = &entry.manifest.id;
            let source = fs
                .metadata(&src_dir)
                .await?
                .with_context(|| format!("extension {id} no longer installed"))?;
            anyhow::ensure!(
                source.is_dir && source.is_symlink == entry.dev,
                "extension {id} changed source; sync again"
            );

            // A development extension's root can be a symlink, but syncing its
            // runtime files must not follow a link out of the extension.
            let root = fs.canonicalize(&src_dir).await?;
            let copy_file = async |relative_path: &Path| -> Result<()> {
                let path = root.join(relative_path);
                if !fs.is_file(&path).await {
                    return Ok(());
                }
                let path = fs.canonicalize(&path).await?;
                anyhow::ensure!(
                    path.starts_with(&root),
                    "extension file outside its folder: {relative_path:?}"
                );
                let destination = tmp_dir.join(relative_path);
                fs.create_dir(
                    destination
                        .parent()
                        .context("missing extension file parent")?,
                )
                .await?;
                fs.copy_file(&path, &destination, fs::CopyOptions::default())
                    .await
            };

            // The watcher can lag behind an upgrade. Verify the manifest before
            // sending the snapshot, including when converting legacy JSON to TOML.
            let manifest = if entry.dev || !fs.is_file(&root.join(EXTENSION_TOML)).await {
                let manifest = ExtensionManifest::load(fs.clone(), &root).await?;
                let manifest_toml = toml::to_string(&entry.manifest)?;
                fs.save(
                    &tmp_dir.join(EXTENSION_TOML),
                    &Rope::from(manifest_toml),
                    language::LineEnding::Unix,
                )
                .await?;
                manifest
            } else {
                copy_file(Path::new(EXTENSION_TOML)).await?;
                ExtensionManifest::load(fs.clone(), &tmp_dir).await?
            };
            anyhow::ensure!(
                manifest.id == entry.manifest.id && manifest.version == entry.manifest.version,
                "extension {id} no longer matches the offered version; sync again"
            );

            copy_file(Path::new(EXTENSION_WASM)).await?;
            for language_path in &entry.manifest.languages {
                copy_file(&language_path.as_std_path().join(CONFIG_TOML)).await?;
            }

            anyhow::ensure!(
                fs.metadata(&src_dir).await?.is_some_and(|current| {
                    current.is_dir
                        && current.is_symlink == entry.dev
                        && current.inode == source.inode
                        && current.mtime == source.mtime
                }),
                "extension {id} was replaced during sync; sync again"
            );
            Ok(())
        })
    }

    pub fn register_remote_client(
        &mut self,
        client: &Entity<RemoteClient>,
        cache_id_provider: impl AsyncFn() -> Result<[u8; 16]> + 'static,
        cx: &mut Context<Self>,
    ) {
        let entity_id = client.entity_id();
        if self.remote_clients.contains_key(&entity_id) {
            return;
        }

        let (dirty_tx, dirty_rx) = unbounded();

        let event_subscription = cx.subscribe(client, |store, client, event, _cx| match event {
            RemoteClientEvent::Reconnected => {
                if let Some(state) = store.remote_clients.get(&client.entity_id()) {
                    state
                        .dirty_tx
                        .unbounded_send(RemoteSyncSignal::Reconnected)
                        .ok();
                }
            }
            RemoteClientEvent::Disconnected { .. } => {}
        });
        let release_subscription = cx.observe_release(client, move |store, _client, _cx| {
            store.remote_clients.remove(&entity_id);
        });

        let task = cx.spawn({
            let client = client.downgrade();
            let ready = self.wait_for_index();
            async move |this, cx| {
                if ready.await.is_ok() {
                    Self::reconcile_remote_client(this, client, cache_id_provider, dirty_rx, cx)
                        .await;
                }
            }
        });

        self.remote_clients.insert(
            entity_id,
            RemoteClientState {
                dirty_tx,
                _task: task,
                _subscriptions: Subscription::join(event_subscription, release_subscription),
            },
        );
    }

    fn sync_remote_clients(&mut self) {
        for state in self.remote_clients.values() {
            state
                .dirty_tx
                .unbounded_send(RemoteSyncSignal::IndexChanged)
                .ok();
        }
    }

    async fn reconcile_remote_client(
        this: WeakEntity<Self>,
        client: WeakEntity<RemoteClient>,
        cache_id_provider: impl AsyncFn() -> Result<[u8; 16]>,
        mut dirty_rx: UnboundedReceiver<RemoteSyncSignal>,
        cx: &mut AsyncApp,
    ) {
        let mut cache_id = None;
        let mut failed_attempts = 0_usize;
        loop {
            while let Ok(signal) = dirty_rx.try_recv() {
                if signal == RemoteSyncSignal::Reconnected {
                    failed_attempts = 0;
                }
            }

            let Ok(connection_state) =
                client.read_with(cx, |client, _cx| client.connection_state())
            else {
                return;
            };
            if connection_state == ConnectionState::Disconnected
                || connection_state == ConnectionState::Reconnecting
            {
                failed_attempts = 0;
                if dirty_rx.next().await.is_none() {
                    return;
                }
                continue;
            }

            // Reuse the workspace key across retries and reconnects, but don't cache a
            // database error or allocate a key for an unsupported server.
            let workspace_cache_id = async {
                if let Some(id) = cache_id {
                    return Ok(id);
                }
                let id = cache_id_provider().await?;
                cache_id = Some(id);
                Ok(id)
            };
            match Self::sync_extensions_to_remote(&this, client.clone(), workspace_cache_id, cx)
                .await
            {
                Ok(()) => {
                    failed_attempts = 0;
                    if dirty_rx.next().await.is_none() {
                        return;
                    }
                }
                Err(error) => {
                    failed_attempts += 1;
                    if failed_attempts >= MAX_REMOTE_SYNC_ATTEMPTS {
                        log::error!(
                            "Failed to sync extensions to a remote client {failed_attempts} times, waiting for an extension or connection change before retrying: {error:#}"
                        );
                        match dirty_rx.next().await {
                            None => return,
                            Some(RemoteSyncSignal::Reconnected) => failed_attempts = 0,
                            Some(RemoteSyncSignal::IndexChanged) => {}
                        }
                        continue;
                    }
                    let delay = remote_sync_retry_delay(failed_attempts - 1);
                    log::error!(
                        "Failed to sync extensions to a remote client (attempt {failed_attempts}), will retry in {delay:?}: {error:#}"
                    );
                    let timer = cx.background_executor().timer(delay).fuse();
                    futures::pin_mut!(timer);
                    loop {
                        select_biased! {
                            signal = dirty_rx.next() => {
                                match signal {
                                    None => return,
                                    Some(RemoteSyncSignal::Reconnected) => {
                                        failed_attempts = 0;
                                        break;
                                    }
                                    Some(RemoteSyncSignal::IndexChanged) => {}
                                }
                            }
                            _ = timer => break,
                        }
                    }
                }
            }
        }
    }

    async fn sync_extensions_to_remote(
        this: &WeakEntity<Self>,
        client: WeakEntity<RemoteClient>,
        workspace_cache_id: impl Future<Output = Result<[u8; 16]>>,
        cx: &mut AsyncApp,
    ) -> Result<()> {
        anyhow::ensure!(
            client.read_with(cx, |client, _| client.connection_state())?
                == ConnectionState::Connected,
            "the remote project is not connected"
        );
        // An older server would ignore the key and reconcile a shared directory.
        anyhow::ensure!(
            client.read_with(cx, |client, _| client.supports_workspace_extension_sync())?,
            "update the remote server before syncing extensions to this workspace"
        );
        let workspace_cache_id = workspace_cache_id.await?;
        let entries = this.update(cx, |this, _cx| {
            this.extension_index
                .extensions_to_sync_to_remote()
                .into_entries()
                .collect::<Vec<_>>()
        })?;
        let mut prepared_dev_payloads = HashMap::default();
        let mut failed_installs = Vec::new();
        let mut extensions = Vec::new();
        for (id, entry) in entries {
            if !headless_host::valid_cache_id(&id) {
                failed_installs.push(format!("{id}: invalid remote extension ID"));
                continue;
            }
            let mut extension = proto::Extension {
                id: id.to_string(),
                version: entry.manifest.version.to_string(),
                dev: entry.dev,
                content_fingerprint: None,
            };
            if entry.dev {
                match Self::prepare_dev_extension_payload(this, &extension, cx).await {
                    Ok((payload_dir, fingerprint)) => {
                        extension.content_fingerprint = Some(fingerprint);
                        prepared_dev_payloads.insert(extension.id.clone(), payload_dir);
                    }
                    // Keep the ID in the requested set so a transient failure
                    // doesn't remove the remote copy or block other extensions.
                    Err(error) => failed_installs.push(format!("{id}: {error:#}")),
                }
            }
            extensions.push(extension);
        }

        let request = client.update(cx, |client, _cx| {
            client.proto_client().request(proto::SyncExtensions {
                extensions: extensions.clone(),
                workspace_cache_id: workspace_cache_id.to_vec(),
            })
        })?;
        let response = with_remote_sync_timeout(
            cx,
            REMOTE_SYNC_TIMEOUT,
            "requesting the remote extension list",
            request,
        )
        .await?;
        validate_remote_uploads(&extensions, &response.missing_extensions)?;
        let path_style = client.read_with(cx, |client, _| client.path_style())?;

        for missing_extension in response.missing_extensions {
            let prepared_payload = prepared_dev_payloads.remove(&missing_extension.id);
            if missing_extension.dev && prepared_payload.is_none() {
                // Never fall back to uploading the live directory after a failed snapshot.
                continue;
            }
            if let Err(error) = Self::install_extension_on_remote(
                this,
                &client,
                &missing_extension,
                &response.tmp_dir,
                path_style,
                prepared_payload,
                cx,
            )
            .await
            {
                log::error!(
                    "Failed to install extension {} on the remote: {error:#}",
                    missing_extension.id
                );
                failed_installs.push(format!("{}: {error:#}", missing_extension.id));
            }
        }
        if !prepared_dev_payloads.is_empty() {
            cx.background_executor()
                .spawn(async move { drop(prepared_dev_payloads) })
                .detach();
        }

        anyhow::ensure!(
            failed_installs.is_empty(),
            "failed to install extensions on the remote: {}",
            failed_installs.join("; ")
        );
        anyhow::Ok(())
    }

    async fn prepare_dev_extension_payload(
        this: &WeakEntity<Self>,
        extension: &proto::Extension,
        cx: &mut AsyncApp,
    ) -> Result<(tempfile::TempDir, u64)> {
        let payload_dir = cx
            .background_executor()
            .spawn(async move { tempfile::tempdir() })
            .await?;
        this.update(cx, |this, cx| {
            this.prepare_remote_extension(extension, payload_dir.path().to_owned(), cx)
        })?
        .await?;
        let fs = this.read_with(cx, |this, _cx| this.fs.clone())?;
        let fingerprint = cx
            .background_executor()
            .spawn({
                let path = payload_dir.path().to_owned();
                async move { hash_directory_contents(&fs, &path).await }
            })
            .await?;
        Ok((payload_dir, fingerprint))
    }

    async fn install_extension_on_remote(
        this: &WeakEntity<Self>,
        client: &WeakEntity<RemoteClient>,
        missing_extension: &proto::Extension,
        remote_tmp_dir: &str,
        path_style: PathStyle,
        prepared_payload: Option<tempfile::TempDir>,
        cx: &mut AsyncApp,
    ) -> Result<()> {
        let already_prepared = prepared_payload.is_some();
        let tmp_dir = match prepared_payload {
            Some(payload_dir) => payload_dir,
            None => {
                cx.background_executor()
                    .spawn(async move { tempfile::tempdir() })
                    .await?
            }
        };
        let result = Self::upload_extension_to_remote(
            this,
            client,
            missing_extension,
            remote_tmp_dir,
            path_style,
            tmp_dir.path().to_owned(),
            already_prepared,
            cx,
        )
        .await;
        cx.background_executor()
            .spawn(async move { drop(tmp_dir) })
            .detach();
        result
    }

    async fn upload_extension_to_remote(
        this: &WeakEntity<Self>,
        client: &WeakEntity<RemoteClient>,
        missing_extension: &proto::Extension,
        remote_tmp_dir: &str,
        path_style: PathStyle,
        local_dir: PathBuf,
        already_prepared: bool,
        cx: &mut AsyncApp,
    ) -> Result<()> {
        static UPLOAD_NONCE: AtomicU64 = AtomicU64::new(0);

        if !already_prepared {
            this.update(cx, |this, cx| {
                this.prepare_remote_extension(missing_extension, local_dir.clone(), cx)
            })?
            .await?;
        }
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let upload_name = format!(
            "{}-{}-{}-{}",
            missing_extension.id,
            std::process::id(),
            UPLOAD_NONCE.fetch_add(1, AtomicOrdering::Relaxed),
            timestamp,
        );
        let dest_dir = RemotePathBuf::new(
            path_style
                .join(remote_tmp_dir, &upload_name)
                .with_context(|| {
                    format!(
                        "failed to construct destination path: {remote_tmp_dir:?}, {upload_name:?}"
                    )
                })?,
            path_style,
        );
        log::info!(
            "Uploading extension {} to {:?}",
            missing_extension.id,
            dest_dir
        );

        let upload = client.update(cx, |client, cx| {
            client.upload_directory(local_dir, dest_dir.clone(), cx)
        })?;
        with_remote_sync_timeout(cx, REMOTE_SYNC_TIMEOUT, "uploading an extension", upload).await?;

        log::info!("Finished uploading extension {}", missing_extension.id);

        let install = client.update(cx, |client, _cx| {
            client.proto_client().request(proto::InstallExtension {
                tmp_dir: dest_dir.to_proto(),
                extension: Some(missing_extension.clone()),
            })
        })?;
        with_remote_sync_timeout(cx, REMOTE_SYNC_TIMEOUT, "installing an extension", install)
            .await?;
        Ok(())
    }
}

async fn load_plugin_language(
    fs: Arc<dyn Fs>,
    language_path: &Path,
    query_files: Option<QueryFiles>,
) -> Result<LoadedLanguage> {
    let config = {
        let fs = fs.clone();
        let config_path = language_path.join(LanguageConfig::FILE_NAME);
        async move {
            let contents = fs.load(&config_path).await?;
            LanguageConfig::from_toml(&contents).map_err(anyhow::Error::from)
        }
    };
    let (config, queries) = futures::try_join!(config, async move {
        Ok(load_plugin_queries(fs, &language_path, query_files).await)
    },)?;

    Ok(LoadedLanguage {
        config,
        queries,
        toolchain_provider: None,
        manifest_name: None,
    })
}

async fn discover_query_files(fs: Arc<dyn Fs>, root_path: &Path) -> Result<QueryFiles> {
    let mut paths = fs.read_dir(root_path).await?;
    let mut query_files = QueryFiles::empty();
    while let Some(path) = paths.next().await {
        let path = path?;
        let Some(query_file) = path
            .file_name()
            .and_then(|file_name| file_name.to_str())
            .and_then(|file_name| file_name.parse::<QueryFile>().ok())
        else {
            continue;
        };
        query_files.insert(query_file.into());
    }
    Ok(query_files)
}

async fn load_plugin_queries(
    fs: Arc<dyn Fs>,
    root_path: &Path,
    query_files: Option<QueryFiles>,
) -> LanguageQueries {
    let query_files = query_files.unwrap_or_else(QueryFiles::all);
    let files = join_all(query_files.query_files().map(|query_file| {
        let fs = fs.clone();
        let path = root_path.join(query_file.file_name());
        async move {
            fs.load(&path)
                .await
                .ok()
                .map(|contents| QueryFileContents::new(query_file, Cow::Owned(contents)))
        }
    }))
    .await;
    LanguageQueries::from_files(files.into_iter().flatten())
}
