use log::{debug, warn};
use std::env;
use std::path::{Path, PathBuf};
use zed_extension_api::serde_json::{Value, from_str};
use zed_extension_api::{
    Command, LanguageServerId, LanguageServerInstallationStatus, Result, Worktree,
    node_binary_path, npm_install_package, npm_package_installed_version,
    npm_package_latest_version, set_language_server_installation_status,
};

pub const OXLINT_SERVER_ID: &str = "oxlint";
pub const OXFMT_SERVER_ID: &str = "oxfmt";

pub trait ZedLspSupport: Send + Sync {
    /// Returns the exe path in the worktree, and whether it is `vp` of Vite+.
    fn get_workspace_exe_path(&self, worktree: &Worktree) -> Result<Option<(PathBuf, bool)>> {
        // Reading files from node_modules doesn't seem to be possible now,
        // https://github.com/zed-industries/zed/issues/10760.
        // Instead we try to read the `package.json`, see if the package is installed
        let package_json = worktree.read_text_file("package.json").unwrap_or(String::from(r#"{}"#));

        let package_json: Option<Value> = from_str(package_json.as_str()).ok();
        let package_name = self.get_package_name();
        let workspace_root_path = worktree.root_path();
        let workspace_root = Path::new(workspace_root_path.as_str());

        // Prefer `vite-plus`, which runs the tool through `vp` to read `vite.config.*`.
        for (package_dir, exe_name) in
            [("vite-plus", "vp"), (package_name.as_str(), package_name.as_str())]
        {
            if package_json
                .as_ref()
                .is_some_and(|package_json| package_exists(package_json, package_dir))
            {
                return self
                    .get_exe_path_from(workspace_root, package_dir, exe_name)
                    .map(|path| Some((path, package_dir == "vite-plus")));
            }
        }

        Ok(None)
    }

    fn exe_exists(&self, worktree: &Worktree) -> Result<bool> {
        Ok(self.get_workspace_exe_path(worktree)?.is_some())
    }

    fn get_exe_path_from(&self, from: &Path, package_dir: &str, exe_name: &str) -> Result<PathBuf> {
        // Doesn't use `node_modules/.bin` due to PNPM storing bash scripts there
        // instead of Node.js scripts.
        Ok(from.join("node_modules").join(package_dir).join("bin").join(exe_name))
    }

    /// Returns the command and its arguments. `binary.path` and `binary.arguments` from the settings
    /// win over the detected ones.
    fn get_server_command(
        &self,
        worktree: &Worktree,
        binary_path: Option<String>,
        binary_arguments: Option<Vec<String>>,
    ) -> Result<(String, Vec<String>)> {
        match (binary_path, binary_arguments) {
            (Some(path), Some(arguments)) => Ok((path, arguments)),
            (None, None) => self.get_default_server_command(worktree),
            _ => Err(
                "When supplying binary.arguments, binary.path must be supplied (or vice-versa)."
                    .to_string(),
            ),
        }
    }

    fn get_default_server_command(&self, worktree: &Worktree) -> Result<(String, Vec<String>)> {
        if let Some((path, vite_plus)) = self.get_workspace_exe_path(worktree)? {
            if is_yarn_pnp(worktree) {
                debug!("Found Yarn PnP in worktree, using `yarn exec`");
                // Zed resolves a bare command name against the extension's directory, not `PATH`.
                let yarn = worktree.which("yarn").ok_or(
                    "This project uses Yarn Plug'n'Play, but `yarn` was not found in PATH.",
                )?;
                let mut args = vec!["exec".to_string()];
                if vite_plus {
                    args.push("vp".to_string());
                    args.push(self.get_vite_plus_subcommand().to_string());
                } else {
                    args.push(self.get_package_name());
                }
                args.push("--lsp".to_string());
                return Ok((yarn, args));
            }

            debug!("Found exe installation in worktree at path {path:?}");
            let mut args = vec![path.to_string_lossy().to_string()];
            if vite_plus {
                args.push(self.get_vite_plus_subcommand().to_string());
            }
            args.push("--lsp".to_string());
            return Ok((node_binary_path()?, args));
        }

        let package_name = self.get_package_name();
        let path = self.get_exe_path_from(
            env::current_dir().map_err(|err| err.to_string())?.as_path(),
            package_name.as_str(),
            package_name.as_str(),
        )?;
        debug!("Using exe installation from extension at path {path:?}");
        Ok((node_binary_path()?, vec![path.to_string_lossy().to_string(), "--lsp".to_string()]))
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

fn package_exists(package_json: &Value, package_name: &str) -> bool {
    !package_json["dependencies"][package_name].is_null()
        || !package_json["devDependencies"][package_name].is_null()
}

/// Yarn Plug'n'Play has no `node_modules`, so only Yarn can find the installed packages.
fn is_yarn_pnp(worktree: &Worktree) -> bool {
    // Older Yarn versions write `.pnp.js`.
    [".pnp.cjs", ".pnp.js"].iter().any(|file| worktree.read_text_file(file).is_ok())
        && !worktree
            .read_text_file("package.json")
            .is_ok_and(|package_json| declares_other_package_manager(&package_json))
}

/// Returns whether the project requires a package manager other than Yarn. Switching to one leaves
/// the `.pnp` file in place, and Corepack refuses to run `yarn` there. This follows its rules.
fn declares_other_package_manager(package_json: &str) -> bool {
    let Ok(package_json) = from_str::<Value>(package_json) else {
        return false;
    };
    if let Some(package_manager) = package_json["packageManager"].as_str() {
        return package_manager.split('@').next() != Some("yarn");
    }
    // Corepack ignores arrays, and only refuses to run `yarn` if `onFail` is `error`, the default.
    let dev_engine = &package_json["devEngines"]["packageManager"];
    dev_engine["name"].as_str().is_some_and(|name| name != "yarn")
        && dev_engine["onFail"].as_str().is_none_or(|on_fail| on_fail == "error")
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
    use super::{declares_other_package_manager, version_to_install};

    #[test]
    fn only_another_package_manager_disables_yarn_pnp() {
        for package_json in [
            r#"{"packageManager":"npm@11.0.0"}"#,
            r#"{"packageManager":"pnpm@10.0.0","devEngines":{"packageManager":{"name":"yarn"}}}"#,
            r#"{"devEngines":{"packageManager":{"name":"npm","version":"11"}}}"#,
            r#"{"devEngines":{"packageManager":{"name":"npm","onFail":"error"}}}"#,
        ] {
            assert!(declares_other_package_manager(package_json), "{package_json}");
        }
        for package_json in [
            "{}",
            r#"{"packageManager":"yarn@4.9.2+sha512.abc"}"#,
            r#"{"packageManager":"yarn@4.9.2","devEngines":{"packageManager":{"name":"npm"}}}"#,
            r#"{"devEngines":{"runtime":{"name":"node"}}}"#,
            r#"{"devEngines":{"packageManager":{"name":"yarn"}}}"#,
            r#"{"devEngines":{"packageManager":{"name":"npm","onFail":"warn"}}}"#,
            r#"{"devEngines":{"packageManager":{"name":"npm","onFail":"ignore"}}}"#,
            r#"{"devEngines":{"packageManager":[{"name":"npm"}]}}"#,
        ] {
            assert!(!declares_other_package_manager(package_json), "{package_json}");
        }
    }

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
