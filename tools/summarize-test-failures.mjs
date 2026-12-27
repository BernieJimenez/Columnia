// AUD-082: resumes the JUnit report of `bun test` (--reporter=junit) into the
// failed tests, so the validation report names which test failed instead of
// only "Frontend tests falló con código 1". Usage:
//   node tools/summarize-test-failures.mjs <report.xml>
// Prints a JSON array: [{ file, test, message }]. Empty array when nothing failed.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const MAX_FAILURES = 20;
const MAX_MESSAGE_CHARS = 400;
const ANSI_PATTERN = new RegExp(`${String.fromCharCode(27)}\\[[0-9;]*m`, "g");
const ENTITIES = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'" };
// Name Bun gives to an error outside any test, such as a file that cannot load.
const UNHANDLED = "(unhandled error)";

function decode(text) {
  return text.replace(/&(?:#x([0-9a-f]+)|#(\d+)|(amp|lt|gt|quot|apos));/gi, (_match, hex, decimal, name) => {
    if (name) return ENTITIES[name.toLowerCase()];
    return String.fromCodePoint(hex ? Number.parseInt(hex, 16) : Number(decimal));
  });
}

function attribute(tag, name) {
  const value = new RegExp(`\\s${name}="([^"]*)"`).exec(tag)?.[1];
  return value === undefined ? null : decode(value);
}

function firstLines(text, maxChars) {
  const clean = String(text ?? "")
    .replace(ANSI_PATTERN, "")
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean)
    .slice(0, 2)
    .join(" | ");
  return clean.length > maxChars ? `${clean.slice(0, maxChars - 1)}…` : clean;
}

export function summarizeTestFailures(xml) {
  const failures = [];
  const source = String(xml ?? "");
  // Bun escapes < and > in attributes, so a tag ends at its first ">".
  for (const [, tag, body = ""] of source.matchAll(/<testcase\b([^>]*?)(?:\/>|>([\s\S]*?)<\/testcase>)/g)) {
    const failure = /<(?:failure|error)\b([^>]*?)(?:\/>|>([\s\S]*?)<\/(?:failure|error)>)/.exec(body);
    if (!failure) continue;
    const name = attribute(tag, "name");
    const message = decode(failure[2] ?? "").trim() || attribute(failure[1], "message");
    failures.push({
      file: attribute(tag, "file")?.replaceAll("\\", "/") ?? null,
      test: name === UNHANDLED ? null : [attribute(tag, "classname"), name].filter(Boolean).join(" > ") || null,
      message: firstLines(message, MAX_MESSAGE_CHARS),
    });
  }
  return failures.slice(0, MAX_FAILURES);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  let failures = [];
  try {
    failures = summarizeTestFailures(readFileSync(process.argv[2], "utf8"));
  } catch {
    process.exitCode = 2;
  }
  process.stdout.write(JSON.stringify(failures));
}
