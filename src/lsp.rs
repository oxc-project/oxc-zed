use log::{debug, warn};
use std::env;
use std::path::{Path, PathBuf};
use zed_extension_api::serde_json::{Value, from_str};
use zed_extension_api::settings::LspSettings;
use zed_extension_api::{
    Command, LanguageServerId, LanguageServerInstallationStatus, Result, Worktree,
    npm_install_package, npm_package_installed_version, npm_package_latest_version,
    set_language_server_installation_status,
};

use crate::settings::{package_root, vite_plus_dir_args};

pub const OXLINT_SERVER_ID: &str = "oxlint";
pub const OXFMT_SERVER_ID: &str = "oxfmt";

pub trait ZedLspSupport: Send + Sync {
    /// Returns the exe path in the worktree, and whether it is `vp` of Vite+.
    fn get_workspace_exe_path(&self, worktree: &Worktree) -> Result<Option<(PathBuf, bool)>> {
        let package_name = self.get_package_name();
        let package_root = self.get_package_root(worktree)?.unwrap_or_default();
        let package_json = read_package_json(worktree, &package_root);
        let workspace_root_path = worktree.root_path();
        let install_root = Path::new(workspace_root_path.as_str()).join(package_root);

        // Prefer `vite-plus`, which runs the tool through `vp` to read `vite.config.*`.
        for (package_dir, exe_name) in
            [("vite-plus", "vp"), (package_name.as_str(), package_name.as_str())]
        {
            if package_json
                .as_ref()
                .is_some_and(|package_json| package_exists(package_json, package_dir))
            {
                return self
                    .get_exe_path_from(&install_root, package_dir, exe_name)
                    .map(|path| Some((path, package_dir == "vite-plus")));
            }
        }

        Ok(None)
    }

    /// Returns the configured `packageRoot`, relative to the worktree.
    fn get_package_root(&self, worktree: &Worktree) -> Result<Option<PathBuf>> {
        // The package is named like its language server.
        package_root(&LspSettings::for_worktree(self.get_package_name().as_str(), worktree)?)
    }

    fn exe_exists(&self, worktree: &Worktree) -> Result<bool> {
        Ok(self.get_workspace_exe_path(worktree)?.is_some())
    }

    fn get_exe_path_from(&self, from: &Path, package_dir: &str, exe_name: &str) -> Result<PathBuf> {
        // Doesn't use `node_modules/.bin` due to PNPM storing bash scripts there
        // instead of Node.js scripts.
        Ok(from.join("node_modules").join(package_dir).join("bin").join(exe_name))
    }

    fn get_server_args(&self, worktree: &Worktree) -> Result<Vec<String>> {
        if let Some((path, vite_plus)) = self.get_workspace_exe_path(worktree)? {
            debug!("Found exe installation in worktree at path {path:?}");
            let mut args = vec![path.to_string_lossy().to_string()];
            if vite_plus {
                args.extend(vite_plus_dir_args(
                    Path::new(worktree.root_path().as_str()),
                    self.get_package_root(worktree)?.as_deref(),
                ));
                args.push(self.get_vite_plus_subcommand().to_string());
            }
            args.push("--lsp".to_string());
            return Ok(args);
        }

        let package_name = self.get_package_name();
        let path = self.get_exe_path_from(
            env::current_dir().map_err(|err| err.to_string())?.as_path(),
            package_name.as_str(),
            package_name.as_str(),
        )?;
        debug!("Using exe installation from extension at path {path:?}");
        Ok(vec![path.to_string_lossy().to_string(), "--lsp".to_string()])
    }

    fn get_package_name(&self) -> String;

    fn get_vite_plus_subcommand(&self) -> &'static str;

    fn language_server_command(
        &self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command>;

    fn language_server_initialization_options(
        &self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Option<Value>>;

    fn language_server_workspace_configuration(
        &self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Option<Value>>;

    fn update_extension_language_server_if_outdated(
        &self,
        language_server_id: &LanguageServerId,
    ) -> Result<()> {
        set_language_server_installation_status(
            language_server_id,
            &LanguageServerInstallationStatus::CheckingForUpdate,
        );

        let package_name = self.get_package_name();
        let current_version = npm_package_installed_version(package_name.as_str())?;
        let latest_version = npm_package_latest_version(package_name.as_str());
        debug!(
            "Package {package_name:?} versions - Current: {current_version:?}, Latest: {latest_version:?}",
        );
        if let Some(version) = version_to_install(current_version.as_deref(), latest_version) {
            set_language_server_installation_status(
                language_server_id,
                &LanguageServerInstallationStatus::Downloading,
            );
            npm_install_package(package_name.as_str(), &version)?;
            set_language_server_installation_status(
                language_server_id,
                &LanguageServerInstallationStatus::None,
            );
        }

        Ok(())
    }
}

/// Returns the `package.json` in `package_root`, which is relative to the worktree.
pub fn read_package_json(worktree: &Worktree, package_root: &Path) -> Option<Value> {
    // Reading files from node_modules doesn't seem to be possible now,
    // https://github.com/zed-industries/zed/issues/10760.
    // Instead we try to read the `package.json`, see if the package is installed
    let path = package_root.join("package.json");
    from_str(&worktree.read_text_file(&path.to_string_lossy()).ok()?).ok()
}

pub fn package_exists(package_json: &Value, package_name: &str) -> bool {
    !package_json["dependencies"][package_name].is_null()
        || !package_json["devDependencies"][package_name].is_null()
}

/// Returns the version to install, or `None` to use the installed one.
///
/// Zed can run the lookup in the user's project, where npm refuses to run if `devEngines` requires
/// another package manager. Installs run in the extension's directory, so `latest` works there.
fn version_to_install(current: Option<&str>, latest: Result<String>) -> Option<String> {
    match latest {
        Ok(latest) => (current != Some(latest.as_str())).then_some(latest),
        Err(err) => {
            warn!("Failed to look up the latest version, installed version: {current:?}: {err}");
            current.is_none().then(|| "latest".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::version_to_install;

    #[test]
    fn installs_latest_version_only_if_outdated() {
        assert_eq!(version_to_install(None, Ok("1.1.0".into())).as_deref(), Some("1.1.0"));
        assert_eq!(version_to_install(Some("1.0.0"), Ok("1.1.0".into())).as_deref(), Some("1.1.0"));
        assert_eq!(version_to_install(Some("1.1.0"), Ok("1.1.0".into())), None);
    }

    #[test]
    fn failed_lookup_uses_installed_version() {
        assert_eq!(version_to_install(Some("1.0.0"), Err("EBADDEVENGINES".into())), None);
    }

    #[test]
    fn failed_lookup_without_installed_version_installs_latest_tag() {
        assert_eq!(
            version_to_install(None, Err("EBADDEVENGINES".into())).as_deref(),
            Some("latest")
        );
    }
}
