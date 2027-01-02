// Runs in Node.js before oxlint if `packageRoot` is set. The extension puts the values of
// `worktreeRoot` and `packageRoot` above this line.
import { existsSync } from "node:fs";
import { resolve } from "node:path";

const configured = process.env.OXLINT_TSGOLINT_PATH;
if (configured) {
  // Vite+ changes the directory, so a relative path must be resolved before that.
  process.env.OXLINT_TSGOLINT_PATH = resolve(worktreeRoot, configured);
} else if (configured === undefined) {
  // Oxlint only searches the worktree root and its ancestors, and doesn't search at all if the
  // variable is set. So only set it if the linter is there: it can also be hoisted.
  const bin = resolve(worktreeRoot, packageRoot, "node_modules/.bin");
  const names = ["tsrs-lint", "tsgolint"].flatMap((name) => [name, `${name}.cmd`, `${name}.exe`]);
  if (names.some((name) => existsSync(resolve(bin, name)))) {
    process.env.OXLINT_TSGOLINT_PATH = bin;
  }
}
