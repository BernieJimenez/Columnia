import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const projectRoot = resolve(fileURLToPath(new URL("..", import.meta.url)));

/** Runs the project's lint, as `npm run lint` does, on one file. */
function lint(source) {
  const directory = mkdtempSync(join(tmpdir(), "columnia-lint-"));
  try {
    const file = join(directory, "Example.tsx");
    writeFileSync(file, source);
    // Same flags as the `lint` script. The shell finds the `bun.cmd` shim of a
    // global npm install on Windows.
    const command = `bun lint --no-script -c "${join(projectRoot, ".oxlintrc.json")}" --deny-warnings "${file}"`;
    return spawnSync(command, { encoding: "utf8", shell: true });
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

test("una dependencia ausente en un efecto rompe el lint (COD-06)", () => {
  const missing = lint(`import { useEffect, useState } from "react";
export function Example({ id }: { id: string }) {
  const [value, setValue] = useState("");
  useEffect(() => { setValue(id); }, []);
  return <p>{value}</p>;
}
`);
  assert.equal(missing.status, 1, missing.stderr);
  assert.match(missing.stdout + missing.stderr, /exhaustive-deps/);
  const complete = lint(`import { useEffect, useState } from "react";
export function Example({ id }: { id: string }) {
  const [value, setValue] = useState("");
  useEffect(() => { setValue(id); }, [id]);
  return <p>{value}</p>;
}
`);
  assert.equal(complete.status, 0, complete.stdout);
});
