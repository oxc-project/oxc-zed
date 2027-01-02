use std::path::{Component, Path, PathBuf};
use zed_extension_api::Result;
use zed_extension_api::serde_json::{Value, json};
use zed_extension_api::settings::LspSettings;

/// Returns the folder that holds the project's `package.json` and `node_modules`, relative to the
/// worktree, from `initialization_options.settings.packageRoot`. It is ignored if `binary.path`
/// replaces the command.
pub fn package_root(settings: &LspSettings) -> Result<Option<PathBuf>> {
    if settings.binary.as_ref().is_some_and(|binary| binary.path.is_some()) {
        return Ok(None);
    }

    let value = settings
        .initialization_options
        .as_ref()
        .and_then(|options| options.get("settings")?.get("packageRoot"));
    let path = match value {
        None | Some(Value::Null) => return Ok(None),
        // Zed only finds files by paths with `/`, also on Windows.
        Some(Value::String(path)) => PathBuf::from(path.replace('\\', "/")),
        Some(value) => return Err(format!("`packageRoot` must be a string, got {value}.")),
    };

    // Zed can only read files inside the worktree, and aborts the call for other paths.
    // The extension runs as WebAssembly, where `Path` doesn't know Windows drives.
    let has_drive = path.to_string_lossy().chars().nth(1) == Some(':');
    if has_drive
        || !path.components().all(|part| matches!(part, Component::CurDir | Component::Normal(_)))
    {
        return Err(format!(
            "`packageRoot` must be a folder inside the worktree, relative to its root, got {path:?}."
        ));
    }

    Ok(Some(path))
}

/// Returns the arguments that make `vp` run in `package_root`. Zed starts it in the worktree root,
/// where `vp` fails if there is no `package.json`.
pub fn vite_plus_dir_args(worktree_root: &Path, package_root: Option<&Path>) -> Vec<String> {
    package_root.map_or_else(Vec::new, |root| {
        vec!["-C".to_string(), worktree_root.join(root).to_string_lossy().to_string()]
    })
}

/// Returns the Node.js arguments that set `OXLINT_TSGOLINT_PATH` before oxlint starts.
///
/// The extension can't do this itself: it can't see which files are in `node_modules`, and Zed
/// overrides the environment it returns with `binary.env` from the settings.
pub fn tsgolint_path_args(worktree_root: &str, package_root: &Path) -> [String; 2] {
    let script = format!(
        "const worktreeRoot = {}, packageRoot = {};\n{}",
        json!(worktree_root),
        json!(package_root.to_string_lossy()),
        include_str!("tsgolint_path.js"),
    );
    [
        "--import".to_string(),
        format!("data:text/javascript;charset=utf-8,{}", percent_encode(&script)),
    ]
}

fn percent_encode(text: &str) -> String {
    text.bytes().fold(String::new(), |mut encoded, byte| {
        if byte.is_ascii_alphanumeric() {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
        encoded
    })
}

#[cfg(test)]
mod tests {
    use super::{package_root, percent_encode, tsgolint_path_args, vite_plus_dir_args};
    use std::path::{Path, PathBuf};
    use zed_extension_api::serde_json::{Value, json};
    use zed_extension_api::settings::{CommandSettings, LspSettings};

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
    fn package_root_is_ignored_with_binary_path() {
        for path in ["web", "../web"] {
            let mut settings = with_package_root(json!(path));
            settings.binary = Some(CommandSettings {
                path: Some("/bin/oxlint".to_string()),
                arguments: Some(vec![]),
                env: None,
            });
            assert_eq!(package_root(&settings), Ok(None));
        }
    }

    #[test]
    fn vite_plus_runs_in_package_root() {
        let root = Path::new("/repo");
        assert!(vite_plus_dir_args(root, None).is_empty());
        assert_eq!(vite_plus_dir_args(root, Some(Path::new("web"))), ["-C", "/repo/web"]);
    }

    #[test]
    fn tsgolint_path_script_is_a_data_url() {
        let [flag, url] = tsgolint_path_args(r"C:\my repo", Path::new("web"));
        assert_eq!(flag, "--import");
        let script = url.strip_prefix("data:text/javascript;charset=utf-8,").unwrap();
        assert!(script.starts_with(&percent_encode(
            r#"const worktreeRoot = "C:\\my repo", packageRoot = "web";"#
        )));
        assert!(script.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'%'));
    }

    #[test]
    fn percent_encodes_utf8() {
        assert_eq!(percent_encode("a é\n"), "a%20%C3%A9%0A");
    }

    #[test]
    fn package_root_with_backslashes() {
        let root = package_root(&with_package_root(json!(r"apps\web"))).unwrap().unwrap();
        assert_eq!(root.to_str(), Some("apps/web"));
    }

    #[test]
    fn invalid_package_root_is_an_error() {
        for path in ["/web", "../web", "web/../..", r"..\web", r"\web", r"C:\web", "C:/web"] {
            assert!(package_root(&with_package_root(json!(path))).is_err(), "{path}");
        }
        assert!(package_root(&with_package_root(json!(1))).is_err());
    }
}
