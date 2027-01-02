<p align="center">
  <br>
  <br>
  <a href="https://oxc.rs" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://oxc.rs/oxc-light.svg">
      <source media="(prefers-color-scheme: light)" srcset="https://oxc.rs/oxc-dark.svg">
      <img alt="Oxc logo" src="https://oxc.rs/oxc-dark.svg" height="60">
    </picture>
  </a>
  <br>
  <br>
  <br>
</p>

# Oxc extension for Zed

This extension adds support for [Oxc](https://github.com/oxc-project/oxc) in [Zed](https://zed.dev/).

The supported languages for Oxfmt and Oxlint can be seen within the [extension.toml](extension.toml) file.

## Installation

Requires Zed >= **v0.205.0** and oxlint >= **v1.35.0**.

This extension is available in the extensions view inside the Zed editor. Open `zed: extensions` and search for _Oxc_.

## Configuration

Configuration is managed in your `.zed/settings.json` file. Examples are available in the [examples](./examples) directory.

See https://github.com/oxc-project/oxc/tree/main/crates/oxc_language_server for the options that are supported by the language server.

### `node_modules` in a subfolder

By default, the extension looks for `package.json` and `node_modules` at the root of the folder you opened in Zed. If they
are in a subfolder, set `packageRoot` to that subfolder, relative to the root, for each tool you use:

```jsonc
{
  "lsp": {
    "oxlint": {
      "initialization_options": {
        "settings": {
          "packageRoot": "web",
          // Other paths stay relative to the root.
          "configPath": "web/oxlint.config.ts",
          "tsConfigPath": "web/tsconfig.json",
        },
      },
    },
    "oxfmt": {
      "initialization_options": {
        "settings": {
          "packageRoot": "web",
        },
      },
    },
  },
}
```

The extension then runs the `oxlint`, `oxfmt` or `vite-plus` that `web/package.json` lists. If it lists none of them, the
extension uses its own copy. If the type-aware linter (`tsrs` or
`oxlint-tsgolint`) is in `web/node_modules`, oxlint uses it. Otherwise oxlint searches from the root, as usual. If you set
`binary.path`, `packageRoot` has no effect.

With Vite+, this needs `vite-plus` 0.2.9 or later. If your options are in `web/vite.config.ts`, set `configPath` (oxlint)
and `fmt.configPath` (oxfmt) to that file.

To set only the location of the type-aware linter, use `OXLINT_TSGOLINT_PATH` instead. It takes priority over
`packageRoot`, and is a file or folder, absolute or relative to the root. On Windows, oxlint before 1.92.0 doesn't
find the linter in a folder, so set this to the file, such as `web/node_modules/.bin/tsgolint.cmd`:

```jsonc
{
  "lsp": {
    "oxlint": {
      "binary": {
        "env": {
          "OXLINT_TSGOLINT_PATH": "web/node_modules/.bin",
        },
      },
    },
  },
}
```

# [Sponsored By](https://oxc.rs/sponsor)

<p align="center">
  <a href="https://oxc.rs/sponsor">
    <img src="https://raw.githubusercontent.com/oxc-project/sponsors/main/sponsors.svg" alt="Our sponsors" />
  </a>
</p>
