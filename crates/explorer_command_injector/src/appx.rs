use std::{mem::DropGuard, path::Path};

use anyhow::{Context as _, Result, ensure};
use url::Url;
use windows::{
    Foundation::Uri,
    Management::Deployment::{AddPackageOptions, PackageManager},
    Win32::{
        Foundation::{ERROR_INSTALL_PACKAGE_NOT_FOUND, ERROR_PACKAGE_NOT_REGISTERED_FOR_USER},
        System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    },
    core::{HRESULT, HSTRING},
};

const PACKAGE_NAME: &str = cfg_select! {
    feature = "stable" => { "Sanstoolow0513.QMRZed" },
    feature = "preview" => { "Sanstoolow0513.QMRZed.Preview" },
    feature = "nightly" => { "Sanstoolow0513.QMRZed.Nightly" },
    _ => { "Sanstoolow0513.QMRZed.Dev" },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Register,
    Unregister,
}

impl Action {
    pub fn parse(argument: &str) -> Option<Self> {
        match argument {
            "--register-explorer-extension" => Some(Self::Register),
            "--unregister-explorer-extension" => Some(Self::Unregister),
            _ => None,
        }
    }

    pub fn run(self, app_dir: &Path) -> Result<()> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }?;
        let _winrt = DropGuard::new((), |()| unsafe { RoUninitialize() });
        let manager = PackageManager::new()?;
        let deployment = match self {
            Self::Register => {
                let (directory, package) = package_urls(app_dir)?;
                let directory = Uri::CreateUri(&HSTRING::from(directory.as_str()))?;
                let package = Uri::CreateUri(&HSTRING::from(package.as_str()))?;
                let options = AddPackageOptions::new()?;
                options.SetExternalLocationUri(&directory)?;
                manager.AddPackageByUriAsync(&package, &options)
            }
            Self::Unregister => {
                // The publisher can be overridden at build time. Never guess the package
                // family or unregister another channel or another installation.
                let packages = manager.FindPackagesByUserSecurityId(&HSTRING::new())?;
                let mut installed = None;
                for package in packages {
                    let id = package.Id()?;
                    if id.Name()? != PACKAGE_NAME {
                        continue;
                    }
                    let location = package.EffectiveExternalPath()?.to_os_string();
                    if same_installation(app_dir, Path::new(&location)) {
                        installed = Some(id.FullName()?);
                        break;
                    }
                }
                let Some(full_name) = installed else {
                    return Ok(());
                };
                manager.RemovePackageAsync(&full_name)
            }
        };

        // Setup must finish unregistering before replacing the external DLL.
        let result = match deployment.and_then(|operation| operation.join()) {
            Ok(result) => result,
            Err(error) if self.already_absent(error.code()) => return Ok(()),
            Err(error) => return Err(error).context("Explorer extension deployment failed"),
        };
        let code = result.ExtendedErrorCode()?;
        ensure!(
            code.is_ok() || self.already_absent(code),
            "Deployment failed ({code:?}, activity {:?}): {}",
            result.ActivityId()?,
            result.ErrorText()?
        );
        Ok(())
    }

    fn already_absent(self, code: HRESULT) -> bool {
        self == Self::Unregister
            && (code == HRESULT::from_win32(ERROR_INSTALL_PACKAGE_NOT_FOUND.0)
                || code == HRESULT::from_win32(ERROR_PACKAGE_NOT_REGISTERED_FOR_USER.0))
    }
}

fn same_installation(app_dir: &Path, external: &Path) -> bool {
    match (app_dir.canonicalize(), external.canonicalize()) {
        (Ok(current), Ok(installed)) => current == installed,
        _ => false,
    }
}

fn package_urls(app_dir: &Path) -> Result<(Url, Url)> {
    let directory = Url::from_directory_path(app_dir)
        .map_err(|()| anyhow::anyhow!("Invalid install path: {}", app_dir.display()))?;
    let package = directory.join("appx/zed_explorer_command_injector.appx")?;
    Ok((directory, package))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_matches_the_bundled_manifest() {
        let manifest = cfg_select! {
            feature = "stable" => { include_str!("../AppxManifest.xml") },
            feature = "preview" => { include_str!("../AppxManifest-Preview.xml") },
            feature = "nightly" => { include_str!("../AppxManifest-Nightly.xml") },
            _ => { include_str!("../AppxManifest-Dev.xml") },
        };
        assert!(manifest.contains(&format!("Name=\"{PACKAGE_NAME}\"")));
    }

    #[test]
    fn package_paths_are_relative_to_the_install_root() -> Result<()> {
        let (directory, package) = package_urls(Path::new(r"C:\QMR Zed's #1"))?;
        assert_eq!(directory.as_str(), "file:///C:/QMR%20Zed's%20%231/");
        assert_eq!(
            package.as_str(),
            "file:///C:/QMR%20Zed's%20%231/appx/zed_explorer_command_injector.appx"
        );
        Ok(())
    }

    #[test]
    fn installer_commands_match_the_helper() {
        let installer = include_str!("../../zed/resources/windows/zed.iss");
        for (argument, action) in [
            ("--register-explorer-extension", Action::Register),
            ("--unregister-explorer-extension", Action::Unregister),
        ] {
            assert!(installer.contains(argument));
            assert_eq!(Action::parse(argument), Some(action));
        }
        assert_eq!(Action::parse("--launch"), None);
        assert_eq!(Action::parse("--user-data-dir"), None);
    }

    #[test]
    fn only_remove_the_matching_external_installation() {
        let current = std::env::current_dir().unwrap();
        assert!(same_installation(&current, &current.join(".")));
        assert!(!same_installation(&current, current.parent().unwrap()));
        assert!(!same_installation(&current, Path::new("")));
    }

    #[test]
    fn absent_package_is_only_successful_for_removal() {
        for error in [
            ERROR_INSTALL_PACKAGE_NOT_FOUND,
            ERROR_PACKAGE_NOT_REGISTERED_FOR_USER,
        ] {
            let code = HRESULT::from_win32(error.0);
            assert!(Action::Unregister.already_absent(code));
            assert!(!Action::Register.already_absent(code));
        }
        let denied = windows::Win32::Foundation::E_ACCESSDENIED;
        assert!(!Action::Unregister.already_absent(denied));
    }
}
