use std::{
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use anyhow::{Context as _, Result};
use client::{TypedEnvelope, proto};
use collections::{BTreeMap, BTreeSet, FxHasher, HashSet};
use extension::{
    Event, Extension, ExtensionEvents, ExtensionHostProxy, ExtensionLanguageProxy,
    ExtensionLanguageServerProxy, ExtensionManifest,
};
use fs::{Fs, RemoveOptions, RenameOptions};
use futures::{
    StreamExt as _,
    future::{FutureExt as _, join_all},
};
use gpui::{App, AppContext as _, AsyncApp, Context, Entity, Task, WeakEntity};
use http_client::HttpClient;
use language::{LanguageConfig, LanguageName, LanguageQueries, LoadedLanguage};
use lsp::LanguageServerName;
use util::ResultExt as _;

use crate::wasm_host::{WasmExtension, WasmHost};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ExtensionVersion {
    pub id: String,
    pub version: String,
    pub dev: bool,
    pub content_fingerprint: Option<u64>,
}

// This travels with the staged directory when it is renamed into place.
// Never infer ownership or the source of a cached copy from its manifest.
pub(crate) const INSTALL_RECEIPT: &str = ".qmr-synced.json";

pub(crate) const STALE_UPLOAD_TTL: Duration =
    Duration::from_secs(crate::REMOTE_SYNC_TIMEOUT.as_secs() * 3);

pub struct HeadlessExtensionStore {
    pub fs: Arc<dyn Fs>,
    pub extension_dir: PathBuf,
    pub proxy: Arc<ExtensionHostProxy>,
    pub wasm_host: Arc<WasmHost>,
    pub(crate) loaded_extensions: BTreeMap<Arc<str>, LoadedExtension>,
    operation_lock: Arc<futures::lock::Mutex<()>>,
    _stale_uploads_sweep: Task<()>,
}

#[derive(Clone)]
pub(crate) struct LoadedExtension {
    pub version: Arc<str>,
    pub dev: bool,
    pub languages: Vec<(LanguageName, LanguageConfig)>,
    pub language_servers: Vec<(LanguageServerName, LanguageName)>,
    pub wasm_extension: Option<Arc<dyn Extension>>,
    pub content_fingerprint: Option<u64>,
}

impl LoadedExtension {
    fn matches(&self, extension: &ExtensionVersion) -> bool {
        self.dev == extension.dev && self.version.as_ref() == extension.version
    }
}

impl HeadlessExtensionStore {
    pub fn new(
        fs: Arc<dyn Fs>,
        http_client: Arc<dyn HttpClient>,
        extension_dir: PathBuf,
        extension_host_proxy: Arc<ExtensionHostProxy>,
        managed_resources: Entity<managed_resources::ManagedResourceStore>,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| {
            let stale_uploads_sweep = cx.spawn({
                let fs = fs.clone();
                let uploads = extension_dir.join("uploads");
                async move |_, cx| {
                    loop {
                        remove_stale_uploads(&fs, &uploads).await;
                        cx.background_executor().timer(STALE_UPLOAD_TTL).await;
                    }
                }
            });

            Self {
                fs: fs.clone(),
                wasm_host: WasmHost::new(
                    fs.clone(),
                    http_client.clone(),
                    managed_resources,
                    extension_host_proxy.clone(),
                    extension_dir.join("work"),
                    cx,
                ),
                extension_dir,
                proxy: extension_host_proxy,
                loaded_extensions: BTreeMap::default(),
                operation_lock: Arc::default(),
                _stale_uploads_sweep: stale_uploads_sweep,
            }
        })
    }

    pub fn sync_extensions(
        &mut self,
        extensions: Vec<ExtensionVersion>,
        cx: &Context<Self>,
    ) -> Task<Result<Vec<ExtensionVersion>>> {
        let operation_lock = self.operation_lock.clone();
        let fs = self.fs.clone();
        let root = self.extension_dir.clone();
        cx.spawn(async move |store, cx| {
            let _operation_guard = operation_lock.lock().await;
            let requested =
                HashSet::from_iter(extensions.iter().map(|extension| extension.id.as_str()));
            anyhow::ensure!(
                requested.len() == extensions.len()
                    && requested.iter().all(|id| valid_cache_id(id)),
                "invalid remote extension list"
            );
            // Only reconcile installs owned by this workspace cache. This also
            // retries any removals that failed in a previous server process.
            let cached = cached_extensions(&fs, &root).await?;
            let to_remove = store.read_with(cx, |store, _| {
                store
                    .loaded_extensions
                    .keys()
                    .chain(cached.keys())
                    .filter(|id| !requested.contains(id.as_ref()))
                    .cloned()
                    .collect::<BTreeSet<_>>()
            })?;
            let to_load = store.read_with(cx, |store, _| {
                extensions
                    .into_iter()
                    .filter(|extension| {
                        extension.dev
                            || !cached.contains_key(extension.id.as_str())
                            || store
                                .loaded_extensions
                                .get(extension.id.as_str())
                                .is_none_or(|loaded| !loaded.matches(extension))
                    })
                    .collect::<Vec<ExtensionVersion>>()
            })?;

            let mut extensions_changed = false;
            let result = async {
                let mut missing = Vec::new();

                for extension_id in to_remove {
                    log::info!("removing extension: {extension_id}");
                    let (was_loaded, removal) = store.update(cx, |store, cx| {
                        (
                            store.loaded_extensions.contains_key(&extension_id),
                            store.uninstall_extension(&extension_id, cx),
                        )
                    })?;
                    if was_loaded {
                        extensions_changed = true;
                    }
                    if let Err(error) = removal.await {
                        log::error!("failed to remove extension: {extension_id}, {error:#}");
                    }
                }

                for extension in to_load {
                    let Some(installed) = cached.get(extension.id.as_str()).filter(|installed| {
                        installed.version == extension.version && installed.dev == extension.dev
                    }) else {
                        missing.push(extension);
                        continue;
                    };
                    match Self::load_extension(store.clone(), &extension, installed, cx).await {
                        Ok(changed) => {
                            extensions_changed |= changed;
                            if extension.dev && extension.content_fingerprint.is_none() {
                                missing.push(extension)
                            }
                        }
                        Err(error) => {
                            log::info!("failed to load extension: {}, {:#}", extension.id, error);
                            missing.push(extension)
                        }
                    }
                }

                anyhow::Ok(missing)
            }
            .await;

            if extensions_changed {
                store.update(cx, |_, cx| notify_extensions_changed(cx)).ok();
            }

            result
        })
    }

    async fn load_extension(
        store: WeakEntity<Self>,
        extension: &ExtensionVersion,
        installed: &ExtensionVersion,
        cx: &mut AsyncApp,
    ) -> Result<bool> {
        let (fs, wasm_host, extension_dir, loaded_fingerprint) =
            store.read_with(cx, |store, _cx| {
                (
                    store.fs.clone(),
                    store.wasm_host.clone(),
                    store.extension_dir.join(&extension.id),
                    store
                        .loaded_extensions
                        .get(extension.id.as_str())
                        .filter(|loaded| loaded.matches(extension))
                        .and_then(|loaded| loaded.content_fingerprint),
                )
            })?;
        let fingerprint = fingerprint_directory(&fs, &extension_dir, cx).await?;
        let expected = if extension.dev {
            extension.content_fingerprint
        } else {
            installed.content_fingerprint
        };
        anyhow::ensure!(
            expected.is_none_or(|expected| expected == fingerprint),
            "cached extension {} changed",
            extension.id
        );
        let content_fingerprint = extension.dev.then_some(fingerprint);
        if content_fingerprint.is_some() && content_fingerprint == loaded_fingerprint {
            return Ok(false);
        }
        let loaded = Self::prepare_extension(
            fs,
            wasm_host,
            extension_dir,
            extension,
            content_fingerprint,
            cx,
        )
        .await?;
        let removal_tasks = store.update(cx, |store, cx| {
            store.commit_extension(extension.id.as_str().into(), Some(loaded), cx)
        })?;
        for removal in join_all(removal_tasks).await {
            removal.log_err();
        }
        Ok(true)
    }

    async fn prepare_extension(
        fs: Arc<dyn Fs>,
        wasm_host: Arc<WasmHost>,
        load_dir: PathBuf,
        extension: &ExtensionVersion,
        content_fingerprint: Option<u64>,
        cx: &mut AsyncApp,
    ) -> Result<LoadedExtension> {
        let manifest = Arc::new(ExtensionManifest::load(fs.clone(), &load_dir).await?);

        anyhow::ensure!(
            manifest.id.as_ref() == extension.id && manifest.version.as_ref() == extension.version,
            "expected {} v{}, found {} v{}",
            extension.id,
            extension.version,
            manifest.id,
            manifest.version
        );
        anyhow::ensure!(
            !manifest.languages.is_empty() || manifest.allow_remote_load(),
            "extension {} cannot be loaded on the remote",
            extension.id
        );

        let mut languages = Vec::new();
        for language_path in &manifest.languages {
            let config_path = load_dir.join(language_path).join(LanguageConfig::FILE_NAME);
            let config = fs.load(&config_path).await?;
            let mut config = LanguageConfig::from_toml(&config)?;
            config.grammar = None;
            languages.push((config.name.clone(), config));
        }

        let mut language_servers = Vec::new();
        let mut wasm_extension: Option<Arc<dyn Extension>> = None;
        if manifest.allow_remote_load() {
            wasm_extension = Some(Arc::new(
                WasmExtension::load(&load_dir, &manifest, wasm_host, cx).await?,
            ));

            for (language_server_id, language_server_config) in &manifest.language_servers {
                for language in language_server_config.languages() {
                    language_servers.push((language_server_id.clone(), language));
                }
            }
        }

        Ok(LoadedExtension {
            version: extension.version.as_str().into(),
            dev: extension.dev,
            languages,
            language_servers,
            wasm_extension,
            content_fingerprint,
        })
    }

    pub(crate) fn commit_extension(
        &mut self,
        extension_id: Arc<str>,
        loaded: Option<LoadedExtension>,
        cx: &mut App,
    ) -> Vec<Task<Result<()>>> {
        let previous = match loaded {
            Some(loaded) => self.loaded_extensions.insert(extension_id.clone(), loaded),
            None => self.loaded_extensions.remove(&extension_id),
        };
        let current = self.loaded_extensions.get(&extension_id).cloned();

        let mut removal_tasks = Vec::new();
        if let Some(previous) = previous {
            let mut languages_to_remove = Vec::new();
            for (language, _) in &previous.languages {
                if current.as_ref().is_some_and(|current| {
                    current.languages.iter().any(|(name, _)| name == language)
                }) {
                    continue;
                }
                match self.surviving_language_config(language) {
                    Some(config) => register_language_from_config(&self.proxy, config),
                    None => languages_to_remove.push(language.clone()),
                }
            }
            self.proxy.remove_languages(&languages_to_remove, &[]);

            for (server_name, language) in &previous.language_servers {
                removal_tasks.push(self.proxy.remove_language_server(language, server_name, cx));
                let in_current = current.as_ref().is_some_and(|current| {
                    current
                        .language_servers
                        .iter()
                        .any(|(name, language_name)| {
                            name == server_name && language_name == language
                        })
                });
                if in_current {
                    continue;
                }
                if let Some(extension) = self.surviving_language_server(server_name, language) {
                    self.proxy.register_language_server(
                        extension,
                        server_name.clone(),
                        language.clone(),
                    );
                }
            }
        }

        if let Some(current) = &current {
            for (_, config) in &current.languages {
                register_language_from_config(&self.proxy, config.clone());
            }
            if let Some(wasm_extension) = &current.wasm_extension {
                for (server_name, language) in &current.language_servers {
                    self.proxy.register_language_server(
                        wasm_extension.clone(),
                        server_name.clone(),
                        language.clone(),
                    );
                    log::info!("Loaded language server: {server_name}");
                }
            }
        }

        removal_tasks
    }

    fn surviving_language_config(&self, language: &LanguageName) -> Option<LanguageConfig> {
        self.loaded_extensions.values().find_map(|extension| {
            extension
                .languages
                .iter()
                .find(|(name, _)| name == language)
                .map(|(_, config)| config.clone())
        })
    }

    fn surviving_language_server(
        &self,
        server_name: &LanguageServerName,
        language: &LanguageName,
    ) -> Option<Arc<dyn Extension>> {
        self.loaded_extensions.values().find_map(|extension| {
            let wasm_extension = extension.wasm_extension.clone()?;
            extension
                .language_servers
                .iter()
                .any(|(name, language_name)| name == server_name && language_name == language)
                .then_some(wasm_extension)
        })
    }

    fn uninstall_extension(
        &mut self,
        extension_id: &Arc<str>,
        cx: &mut Context<Self>,
    ) -> Task<Result<()>> {
        let removal_tasks = self.commit_extension(extension_id.clone(), None, cx);

        let path = self.extension_dir.join(extension_id.as_ref());
        let fs = self.fs.clone();
        cx.spawn(async move |_, cx| {
            for removal in join_all(removal_tasks).await {
                removal.log_err();
            }

            verify_cache_removal(&fs, &path, cx).await?;
            remove_cached_extension(&fs, &path).await
        })
    }

    pub fn install_extension(
        &mut self,
        extension: ExtensionVersion,
        tmp_path: PathBuf,
        cx: &mut Context<Self>,
    ) -> Task<Result<()>> {
        let path = self.extension_dir.join(&extension.id);
        let fs = self.fs.clone();
        let wasm_host = self.wasm_host.clone();
        let operation_lock = self.operation_lock.clone();

        cx.spawn(async move |store, cx| {
            let _operation_guard = operation_lock.lock().await;
            let mut installed_dir_touched = false;
            let result = async {
                anyhow::ensure!(valid_cache_id(&extension.id), "invalid remote extension ID");
                let fingerprint = fingerprint_directory(&fs, &tmp_path, cx).await?;
                anyhow::ensure!(
                    extension
                        .content_fingerprint
                        .is_none_or(|expected| fingerprint == expected),
                    "uploaded extension does not match the offered content"
                );
                let content_fingerprint = extension.dev.then_some(fingerprint);
                let receipt = ExtensionVersion {
                    content_fingerprint: Some(fingerprint),
                    ..extension.clone()
                };
                if extension.dev
                    && store.read_with(cx, |store, _| {
                        store
                            .loaded_extensions
                            .get(extension.id.as_str())
                            .is_some_and(|loaded| {
                                loaded.matches(&extension)
                                    && loaded.content_fingerprint == content_fingerprint
                            })
                    })?
                    && read_receipt(&fs, &path).await?.as_ref() == Some(&receipt)
                    && fingerprint_directory(&fs, &path, cx).await? == fingerprint
                {
                    fs.remove_dir(
                        &tmp_path,
                        RemoveOptions {
                            recursive: true,
                            ignore_if_not_exists: true,
                        },
                    )
                    .await?;
                    return Ok(());
                }
                let loaded = Self::prepare_extension(
                    fs.clone(),
                    wasm_host,
                    tmp_path.clone(),
                    &extension,
                    content_fingerprint,
                    cx,
                )
                .await?;

                // The directory rename publishes the receipt with the payload.
                // No receipt may already exist in a client upload.
                fs.write_new(
                    &tmp_path.join(INSTALL_RECEIPT),
                    &serde_json::to_vec(&receipt)?,
                )
                .await?;
                verify_cache_removal(&fs, &path, cx).await?;
                installed_dir_touched = true;
                remove_cached_extension(&fs, &path).await?;
                fs.rename(
                    &tmp_path,
                    &path,
                    RenameOptions {
                        create_parents: true,
                        ..Default::default()
                    },
                )
                .await
                .with_context(|| format!("Failed to rename {tmp_path:?} to {path:?}"))?;

                let removal_tasks = store.update(cx, |store, cx| {
                    store.commit_extension(extension.id.as_str().into(), Some(loaded), cx)
                })?;
                installed_dir_touched = false;
                for removal in join_all(removal_tasks).await {
                    removal.log_err();
                }

                store.update(cx, |_, cx| notify_extensions_changed(cx))?;
                anyhow::Ok(())
            }
            .await;

            if result.is_err() {
                fs.remove_dir(
                    &tmp_path,
                    RemoveOptions {
                        recursive: true,
                        ignore_if_not_exists: true,
                    },
                )
                .await
                .log_err();

                if installed_dir_touched
                    && let Ok(removal_tasks) = store.update(cx, |store, cx| {
                        store.commit_extension(extension.id.as_str().into(), None, cx)
                    })
                {
                    for removal in join_all(removal_tasks).await {
                        removal.log_err();
                    }
                    store.update(cx, |_, cx| notify_extensions_changed(cx)).ok();
                }
            }

            result
        })
    }

    pub async fn handle_sync_extensions(
        extension_store: Entity<HeadlessExtensionStore>,
        envelope: TypedEnvelope<proto::SyncExtensions>,
        mut cx: AsyncApp,
    ) -> Result<proto::SyncExtensionsResponse> {
        let requested_extensions =
            envelope
                .payload
                .extensions
                .into_iter()
                .map(|p| ExtensionVersion {
                    id: p.id,
                    version: p.version,
                    dev: p.dev,
                    content_fingerprint: p.content_fingerprint,
                });
        let missing_extensions = extension_store
            .update(&mut cx, |extension_store, cx| {
                extension_store.sync_extensions(requested_extensions.collect(), cx)
            })
            .await?;

        let (fs, uploads) = extension_store.read_with(&cx, |store, _| {
            (store.fs.clone(), store.extension_dir.join("uploads"))
        });
        fs.create_dir(&uploads).await?;
        anyhow::ensure!(
            valid_upload_folder(&fs, &uploads).await?,
            "invalid extension upload folder"
        );
        remove_stale_uploads(&fs, &uploads).await;

        Ok(proto::SyncExtensionsResponse {
            missing_extensions: missing_extensions
                .into_iter()
                .map(|e| proto::Extension {
                    id: e.id,
                    version: e.version,
                    dev: e.dev,
                    content_fingerprint: e.content_fingerprint,
                })
                .collect(),
            tmp_dir: uploads.to_string_lossy().into_owned(),
        })
    }

    pub async fn handle_install_extension(
        extensions: Entity<HeadlessExtensionStore>,
        envelope: TypedEnvelope<proto::InstallExtension>,
        mut cx: AsyncApp,
    ) -> Result<proto::Ack> {
        let extension = envelope
            .payload
            .extension
            .context("Invalid InstallExtension request")?;
        let tmp_path = PathBuf::from(envelope.payload.tmp_dir);
        let (fs, uploads) = extensions.read_with(&cx, |store, _| {
            (store.fs.clone(), store.extension_dir.join("uploads"))
        });
        anyhow::ensure!(
            tmp_path.parent() == Some(uploads.as_path())
                && tmp_path.file_name().is_some()
                && valid_upload_folder(&fs, &uploads).await?
                && fs
                    .metadata(&tmp_path)
                    .await?
                    .is_some_and(|entry| entry.is_dir && !entry.is_symlink),
            "invalid upload for this remote workspace"
        );

        extensions
            .update(&mut cx, |extensions, cx| {
                extensions.install_extension(
                    ExtensionVersion {
                        id: extension.id,
                        version: extension.version,
                        dev: extension.dev,
                        content_fingerprint: extension.content_fingerprint,
                    },
                    tmp_path,
                    cx,
                )
            })
            .await?;

        Ok(proto::Ack {})
    }
}

async fn valid_upload_folder(fs: &Arc<dyn Fs>, uploads: &Path) -> Result<bool> {
    let Some(root) = uploads.parent() else {
        return Ok(false);
    };
    for path in [root, uploads] {
        if !fs
            .metadata(path)
            .await?
            .is_some_and(|entry| entry.is_dir && !entry.is_symlink)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) async fn remove_stale_uploads(fs: &Arc<dyn Fs>, uploads_dir: &Path) {
    if !matches!(valid_upload_folder(fs, uploads_dir).await, Ok(true)) {
        return;
    }
    let Ok(mut entries) = fs.read_dir(uploads_dir).await else {
        return;
    };
    let now = SystemTime::now();
    while let Some(entry) = entries.next().await {
        let Some(path) = entry.log_err() else {
            continue;
        };
        let Ok(Some(metadata)) = fs.metadata(&path).await else {
            continue;
        };
        if metadata.is_symlink || !metadata.is_dir {
            continue;
        }
        let is_stale = match now.duration_since(metadata.mtime.timestamp_for_user()) {
            Ok(age) => age > STALE_UPLOAD_TTL,
            Err(error) => error.duration() > STALE_UPLOAD_TTL,
        };
        if !is_stale {
            continue;
        }
        fs.remove_dir(
            &path,
            RemoveOptions {
                recursive: true,
                ignore_if_not_exists: true,
            },
        )
        .await
        .log_err();
    }
}

pub(super) fn valid_cache_id(id: &str) -> bool {
    crate::valid_marketplace_segment(id)
        && !id.ends_with(['.', ' '])
        && !id.eq_ignore_ascii_case("work")
        && !id.eq_ignore_ascii_case("uploads")
}

async fn read_receipt(fs: &Arc<dyn Fs>, path: &Path) -> Result<Option<ExtensionVersion>> {
    let Some(id) = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|id| valid_cache_id(id))
    else {
        return Ok(None);
    };
    if !fs
        .metadata(path)
        .await?
        .is_some_and(|entry| entry.is_dir && !entry.is_symlink)
    {
        return Ok(None);
    }
    let receipt = path.join(INSTALL_RECEIPT);
    if !fs
        .metadata(&receipt)
        .await?
        .is_some_and(|entry| !entry.is_symlink && !entry.is_dir && !entry.is_fifo)
    {
        return Ok(None);
    }
    let installed: ExtensionVersion = serde_json::from_str(&fs.load(&receipt).await?)?;
    Ok((installed.id == id && installed.content_fingerprint.is_some()).then_some(installed))
}

async fn cached_extensions(
    fs: &Arc<dyn Fs>,
    root: &Path,
) -> Result<BTreeMap<Arc<str>, ExtensionVersion>> {
    let mut cached = BTreeMap::default();
    let Some(metadata) = fs.metadata(root).await? else {
        return Ok(cached);
    };
    anyhow::ensure!(
        metadata.is_dir && !metadata.is_symlink,
        "invalid extension cache {root:?}"
    );
    let mut entries = fs.read_dir(root).await?;
    while let Some(entry) = entries.next().await {
        if let Some(Some(install)) = read_receipt(fs, &entry?).await.log_err() {
            cached.insert(Arc::from(install.id.as_str()), install);
        }
    }
    Ok(cached)
}

async fn verify_cache_removal(fs: &Arc<dyn Fs>, path: &Path, cx: &AsyncApp) -> Result<()> {
    if fs.metadata(path).await?.is_none() {
        return Ok(());
    }
    let receipt = read_receipt(fs, path)
        .await?
        .with_context(|| format!("not removing an unmanaged extension folder: {path:?}"))?;
    // A cache directory may have been repurposed or gained unrelated files.
    anyhow::ensure!(
        receipt.content_fingerprint == Some(fingerprint_directory(fs, path, cx).await?),
        "not removing a modified extension folder: {path:?}"
    );
    Ok(())
}

async fn remove_cached_extension(fs: &Arc<dyn Fs>, path: &Path) -> Result<()> {
    fs.remove_dir(
        path,
        RemoveOptions {
            recursive: true,
            ignore_if_not_exists: true,
        },
    )
    .await
    .with_context(|| format!("removing cached extension {path:?}"))
}

async fn fingerprint_directory(fs: &Arc<dyn Fs>, path: &Path, cx: &AsyncApp) -> Result<u64> {
    let fs = fs.clone();
    let path = path.to_path_buf();
    cx.background_executor()
        .spawn(async move { hash_directory_contents(&fs, &path).await })
        .await
}

pub(crate) async fn hash_directory_contents(fs: &Arc<dyn Fs>, root: &Path) -> Result<u64> {
    let mut hasher = FxHasher::default();
    let mut directories = vec![root.to_path_buf()];
    while let Some(directory) = directories.pop() {
        let mut paths = Vec::new();
        let mut entries = fs.read_dir(&directory).await?;
        while let Some(entry) = entries.next().await {
            paths.push(entry?);
        }
        paths.sort();
        for path in paths {
            if directory == root && path.file_name().is_some_and(|name| name == INSTALL_RECEIPT) {
                continue;
            }
            let metadata = fs
                .metadata(&path)
                .await?
                .with_context(|| format!("missing metadata for {path:?}"))?;
            for component in path.strip_prefix(root)?.components() {
                component.as_os_str().to_string_lossy().hash(&mut hasher);
            }
            if metadata.is_symlink {
                2_u8.hash(&mut hasher);
                fs.read_link(&path)
                    .await?
                    .to_string_lossy()
                    .hash(&mut hasher);
            } else if metadata.is_dir {
                1_u8.hash(&mut hasher);
                directories.push(path);
            } else {
                0_u8.hash(&mut hasher);
                fs.load_bytes(&path).await?.hash(&mut hasher);
            }
        }
    }
    Ok(hasher.finish())
}

fn notify_extensions_changed(cx: &mut App) {
    if let Some(events) = ExtensionEvents::try_global(cx) {
        events.update(cx, |events, cx| {
            events.emit(Event::ExtensionsInstalledChanged, cx)
        });
    }
}

fn register_language_from_config(proxy: &ExtensionHostProxy, config: LanguageConfig) {
    proxy.register_language(
        config.name.clone(),
        None,
        config.matcher.clone(),
        config.hidden,
        Arc::new(move || {
            let config = config.clone();
            async move {
                Ok(LoadedLanguage {
                    config,
                    queries: LanguageQueries::default(),
                    toolchain_provider: None,
                    manifest_name: None,
                })
            }
            .boxed()
        }),
    );
}
