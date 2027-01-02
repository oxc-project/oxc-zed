// Runs in Node.js before oxlint if `packageRoot` is set. The extension puts the values of
// `worktreeRoot` and `packageRoot` above this line.
import { existsSync, realpathSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";

const { env } = process;
const root = resolve(worktreeRoot);
if (env.OXLINT_TSGOLINT_PATH) {
  // Vite+ changes the directory, so a relative path must be resolved before that.
  env.OXLINT_TSGOLINT_PATH = resolve(root, env.OXLINT_TSGOLINT_PATH);
} else if (env.OXLINT_TSGOLINT_PATH === undefined) {
  const linter = findLinter();
  if (linter) env.OXLINT_TSGOLINT_PATH = linter;
}

// Searches from `packageRoot` up to the worktree root. Oxlint itself searches the worktree root and
// its ancestors, but only if the variable isn't set.
function findLinter() {
  const names = supportsTsrs() ? ["tsrs-lint", "tsgolint"] : ["tsgolint"];
  const extensions = process.platform === "win32" ? [".cmd", ".exe"] : [""];
  for (let dir = resolve(root, packageRoot); dir !== root; dir = dirname(dir)) {
    for (const name of names) {
      for (const extension of extensions) {
        const path = resolve(dir, "node_modules/.bin", name + extension);
        if (existsSync(path) && statSync(path).isFile()) return path;
      }
    }
  }
}

// Oxlint supports `tsrs` since 1.92.0, but not for Go profiling.
function supportsTsrs() {
  if (["TRACE", "CPU", "HEAP", "ALLOCS"].some((name) => `OXLINT_TSGOLINT_${name}` in env)) {
    return false;
  }
  try {
    // `argv[1]` is `oxlint`, or `vp`, which depends on it.
    const require = createRequire(realpathSync(process.argv[1]));
    const [major, minor] = require("oxlint/package.json").version.split(".").map(Number);
    return major > 1 || minor >= 92;
  } catch {
    return false;
  }
}
