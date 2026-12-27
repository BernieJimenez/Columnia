import assert from "node:assert/strict";
import test from "node:test";

import { summarizeTestFailures } from "./summarize-test-failures.mjs";

// Shape written by `bun test --reporter=junit` 1.5.0.
const report = (cases) => `<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="bun test"><testsuite name="src\\App.test.tsx" file="src\\App.test.tsx">${cases}</testsuite></testsuites>`;

test("nombra la prueba fallida con su archivo y la primera línea del error (AUD-082)", () => {
  const failures = summarizeTestFailures(report(`
    <testcase name="abre" classname="App" time="0" file="src\\App.test.tsx" />
    <testcase name="avisa de &quot;x&quot; &amp; &lt;y&gt;" classname="App" time="0" file="src\\App.test.tsx">
      <failure type="AssertionError" message="no se encontró">AssertionError: no se encontró el aviso&#10;&#10;    at src/App.test.tsx:1&#10;</failure>
    </testcase>
    <testcase name="cierra" classname="App" time="0" file="src\\App.test.tsx" />`));
  assert.deepEqual(failures, [{
    file: "src/App.test.tsx",
    test: 'App > avisa de "x" & <y>',
    message: "AssertionError: no se encontró el aviso | at src/App.test.tsx:1",
  }]);
});

test("un fallo sin cuerpo conserva el mensaje del atributo", () => {
  const failures = summarizeTestFailures(report(
    '<testcase name="tarda" classname="App" file="src\\App.test.tsx"><failure type="TimeoutError" message="timed out" /></testcase>',
  ));
  assert.equal(failures[0].message, "timed out");
});

test("una suite que no carga se informa sin nombre de prueba, y sin fallos devuelve vacío", () => {
  const crashed = report('<testcase name="(unhandled error)" classname="" file="src\\App.test.tsx"><failure type="ResolveMessage" message="x">error: Cannot find module</failure></testcase>');
  assert.deepEqual(summarizeTestFailures(crashed), [{ file: "src/App.test.tsx", test: null, message: "error: Cannot find module" }]);
  assert.deepEqual(summarizeTestFailures(report('<testcase name="ok" classname="" file="a" />')), []);
  assert.deepEqual(summarizeTestFailures(null), []);
});
