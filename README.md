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

### Yarn Plug'n'Play

If the worktree root has a `.pnp.cjs` or `.pnp.js` file and its `package.json` lists `oxlint` or `oxfmt` in `dependencies` or `devDependencies`, the extension starts that tool with `yarn exec <tool> --lsp`. With `vite-plus`, it runs `yarn exec vp lint --lsp` and `yarn exec vp fmt --lsp`. This requires Yarn 3 or later, with `yarn` on your `PATH`.

Zed hides files that match `file_scan_exclusions` from extensions, so don't exclude the `.pnp` file.

The file is ignored if `package.json` requires another package manager, in `packageManager` or, without that field, in `devEngines.packageManager` (a single object whose `onFail` is unset or `error`). If the project no longer uses Yarn Plug'n'Play and doesn't declare this, delete the leftover file.

To use another command, set both `binary.path` and `binary.arguments` for the language server; they take precedence.

# [Sponsored By](https://oxc.rs/sponsor)

<p align="center">
  <a href="https://oxc.rs/sponsor">
    <img src="https://raw.githubusercontent.com/oxc-project/sponsors/main/sponsors.svg" alt="Our sponsors" />
  </a>
</p>
