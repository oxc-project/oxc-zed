use std::path::{Component, Path, PathBuf};
use zed_extension_api::Result;
use zed_extension_api::serde_json::Value;
use zed_extension_api::settings::LspSettings;

/// Returns the folder that holds the project's `package.json` and `node_modules`, relative to the
/// worktree, from `initialization_options.settings.packageRoot`.
pub fn package_root(settings: &LspSettings) -> Result<Option<PathBuf>> {
    let value = settings
        .initialization_options
        .as_ref()
        .and_then(|options| options.get("settings")?.get("packageRoot"));
    let path = match value {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(path)) => Path::new(path),
        Some(value) => return Err(format!("`packageRoot` must be a string, got {value}.")),
    };

    // Zed can only read files inside the worktree, and aborts the call for other paths.
    if !path.components().all(|part| matches!(part, Component::CurDir | Component::Normal(_))) {
        return Err(format!(
            "`packageRoot` must be a folder inside the worktree, relative to its root, got {path:?}."
        ));
    }

    Ok(Some(path.to_path_buf()))
}

/// Returns the arguments that make `vp` run in `package_root`. Zed starts it in the worktree root,
/// where `vp` fails if there is no `package.json`.
pub fn vite_plus_dir_args(worktree_root: &Path, package_root: Option<&Path>) -> Vec<String> {
    package_root.map_or_else(Vec::new, |root| {
        vec!["-C".to_string(), worktree_root.join(root).to_string_lossy().to_string()]
    })
}

#[cfg(test)]
mod tests {
    use super::{package_root, vite_plus_dir_args};
    use std::path::{Path, PathBuf};
    use zed_extension_api::serde_json::{Value, json};
    use zed_extension_api::settings::LspSettings;

    fn settings(initialization_options: Option<Value>) -> LspSettings {
        LspSettings { binary: None, initialization_options, settings: None }
    }

    fn with_package_root(value: Value) -> LspSettings {
        settings(Some(json!({ "settings": { "packageRoot": value } })))
    }

    #[test]
    fn package_root_is_optional() {
        assert_eq!(package_root(&settings(None)), Ok(None));
        assert_eq!(package_root(&settings(Some(json!({ "settings": {} })))), Ok(None));
        assert_eq!(package_root(&with_package_root(Value::Null)), Ok(None));
    }

    #[test]
    fn package_root_inside_worktree() {
        for path in ["web", "./apps/web/", "."] {
            assert_eq!(
                package_root(&with_package_root(json!(path))),
                Ok(Some(PathBuf::from(path)))
            );
        }
    }

    #[test]
    fn vite_plus_runs_in_package_root() {
        let root = Path::new("/repo");
        assert!(vite_plus_dir_args(root, None).is_empty());
        assert_eq!(vite_plus_dir_args(root, Some(Path::new("web"))), ["-C", "/repo/web"]);
    }

    #[test]
    fn invalid_package_root_is_an_error() {
        for value in [json!("/web"), json!("../web"), json!("web/../.."), json!(1)] {
            assert!(package_root(&with_package_root(value)).is_err());
        }
    }
}
