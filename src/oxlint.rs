use crate::lsp::ZedLspSupport;
use crate::settings::package_root;
use log::debug;
use std::path::{Path, PathBuf};
use zed_extension_api::serde_json::Value;
use zed_extension_api::settings::LspSettings;
use zed_extension_api::{Command, EnvVars, LanguageServerId, Result, Worktree, node_binary_path};

const TSGOLINT_PATH_ENV: &str = "OXLINT_TSGOLINT_PATH";

pub struct ZedOxlintLsp {}

impl ZedOxlintLsp {
    pub fn new() -> Self {
        ZedOxlintLsp {}
    }
}

impl ZedLspSupport for ZedOxlintLsp {
    fn get_package_name(&self) -> String {
        "oxlint".to_string()
    }

    fn get_vite_plus_subcommand(&self) -> &'static str {
        "lint"
    }

    fn language_server_command(
        &self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        let settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree)?;
        debug!("Oxlint language_server_command LspSettings: {settings:?}");

        let mut args = self.get_server_args(worktree)?;
        let mut command = node_binary_path()?;
        let package_root = package_root(&settings)?;
        let mut env_map = None;
        if let Some(binary) = settings.binary {
            if (binary.path.is_some() && binary.arguments.is_none())
                || (binary.path.is_none() && binary.arguments.is_some())
            {
                return Err(
                    "When supplying binary.arguments, binary.path must be supplied (or vice-versa).".to_string(),
                );
            }

            if let Some(arguments) = binary.arguments {
                args = arguments;
            }
            if let Some(path) = binary.path {
                command = path;
            }
            env_map = binary.env;
        }
        let env =
            resolve_env(env_map, Path::new(worktree.root_path().as_str()), package_root.as_deref());

        Ok(Command { command, args, env })
    }

    fn language_server_initialization_options(
        &self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Option<Value>> {
        let settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree)?;
        debug!("Oxlint language_server_initialization_options LspSettings: {settings:?}");

        Ok(settings.initialization_options)
    }

    fn language_server_workspace_configuration(
        &self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Option<Value>> {
        let settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree)?;
        debug!("Oxfmt language_server_workspace_configuration LspSettings: {settings:?}");

        Ok(settings.initialization_options.as_ref().and_then(|v| v.get("settings").cloned()))
    }
}

/// Resolves `OXLINT_TSGOLINT_PATH` relative to the worktree. If it isn't set, `package_root` decides
/// where oxlint looks for the type-aware linter, because oxlint only searches the worktree root and
/// its ancestors.
#[expect(clippy::disallowed_types, reason = "HashMap comes from Zed API")]
fn resolve_env(
    env_map: Option<std::collections::HashMap<String, String>>,
    worktree_root: &Path,
    package_root: Option<&Path>,
) -> EnvVars {
    let mut env = env_map.unwrap_or_default();
    let tsgolint_path = env
        .get(TSGOLINT_PATH_ENV)
        .map(PathBuf::from)
        // Oxlint picks `tsrs-lint` or `tsgolint` from a folder.
        .or_else(|| package_root.map(|root| root.join("node_modules").join(".bin")));
    if let Some(path) = tsgolint_path {
        // `join` keeps absolute paths as they are.
        let path = worktree_root.join(path).to_string_lossy().to_string();
        env.insert(TSGOLINT_PATH_ENV.to_string(), path);
    }

    env.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::{TSGOLINT_PATH_ENV, resolve_env};
    use std::path::Path;

    fn tsgolint_path(env: Option<&str>, package_root: Option<&str>) -> Option<String> {
        let env = env.map(|path| [(TSGOLINT_PATH_ENV.to_string(), path.to_string())].into());
        resolve_env(env, Path::new("/repo"), package_root.map(Path::new))
            .into_iter()
            .find_map(|(name, value)| (name == TSGOLINT_PATH_ENV).then_some(value))
    }

    #[test]
    fn no_tsgolint_path_by_default() {
        assert_eq!(tsgolint_path(None, None), None);
    }

    #[test]
    fn package_root_sets_tsgolint_path() {
        assert_eq!(
            tsgolint_path(None, Some("web")).as_deref(),
            Some("/repo/web/node_modules/.bin")
        );
    }

    #[test]
    fn configured_tsgolint_path_wins() {
        for root in [None, Some("web")] {
            assert_eq!(tsgolint_path(Some("bin/lint"), root).as_deref(), Some("/repo/bin/lint"));
            assert_eq!(tsgolint_path(Some("/bin/lint"), root).as_deref(), Some("/bin/lint"));
        }
    }
}
