import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const guardPath = fileURLToPath(new URL("./app-data-guard.ps1", import.meta.url));

// Runs the guard with APPDATA and TEMP inside a scratch folder: the real
// %APPDATA%\app.columnia.desktop is never touched. Only a Columnia inside that
// folder counts as open, not one that another session is running.
function runGuard(root, script) {
  const result = spawnSync("powershell.exe", [
    "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command",
    `[Console]::OutputEncoding = [Text.Encoding]::UTF8; $ErrorActionPreference = 'Stop'; . '${guardPath}'; $ColumniaSmokeExecutables = '${root}\\src-tauri\\target\\*'; ${script}`,
  ], {
    encoding: "utf8",
    env: { ...process.env, APPDATA: join(root, "appdata"), TEMP: join(root, "temp"), TMP: join(root, "temp") },
  });
  return { ok: result.status === 0, output: `${result.stdout}${result.stderr}` };
}

function scratch() {
  const root = mkdtempSync(join(tmpdir(), "columnia-guard-test-"));
  mkdirSync(join(root, "temp"));
  mkdirSync(join(root, "appdata", "app.columnia.desktop"), { recursive: true });
  writeFileSync(join(root, "appdata", "app.columnia.desktop", "catalog.json"), "original");
  return root;
}

const store = (root) => join(root, "appdata", "app.columnia.desktop", "catalog.json");

test("restaura el almacén original y retira copia y puntero", () => {
  const root = scratch();
  try {
    const run = runGuard(root, `$g = Backup-ColumniaAppData; Set-Content -LiteralPath '${store(root)}' 'sintetico'; [void](Restore-ColumniaAppData -Guard $g); $g.Backup`);
    assert.ok(run.ok, run.output);
    assert.equal(readFileSync(store(root), "utf8"), "original");
    assert.equal(existsSync(run.output.trim()), false);
    assert.equal(existsSync(join(root, "temp", "columnia-appdata-guard.pending.json")), false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("un fallo de copia deja el almacén intacto y nombra la copia (OPS-06)", () => {
  const root = scratch();
  try {
    // The backup disappears before restoring: the copy fails.
    const run = runGuard(root, `$g = Backup-ColumniaAppData; Remove-Item -LiteralPath $g.Backup -Recurse -Force; Restore-ColumniaAppData -Guard $g`);
    assert.equal(run.ok, false);
    assert.match(run.output.replace(/\s+/g, " "), /La copia original sigue en/);
    assert.equal(readFileSync(store(root), "utf8"), "original");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

// Holds a file of the store open, as Windows does for a moment after a close.
const lockStore = (root) => `$lock = [IO.File]::Open('${store(root)}', 'Open', 'Read', 'ReadWrite')`;

test("espera a que se suelte un archivo en uso y restaura", () => {
  const root = scratch();
  try {
    const run = runGuard(root, `
      $g = Backup-ColumniaAppData
      Set-Content -LiteralPath '${store(root)}' 'sintetico'
      ${lockStore(root)}
      $release = [powershell]::Create().AddScript('param($file) Start-Sleep -Milliseconds 1500; $file.Dispose()').AddArgument($lock)
      [void]$release.BeginInvoke()
      $timer = [Diagnostics.Stopwatch]::StartNew()
      [void](Restore-ColumniaAppData -Guard $g)
      $timer.ElapsedMilliseconds`);
    assert.ok(run.ok, run.output);
    assert.ok(Number(run.output.trim()) >= 1000, `no esperó: ${run.output}`);
    assert.equal(readFileSync(store(root), "utf8"), "original");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("si el archivo sigue en uso, falla y conserva la copia y el aviso pendiente", () => {
  const root = scratch();
  try {
    const run = runGuard(root, `
      $g = Backup-ColumniaAppData
      ${lockStore(root)}
      try { Restore-ColumniaAppData -Guard $g -TimeoutSeconds 1 } catch { "$($_.Exception.Message)|$(Test-Path -LiteralPath $g.Backup)" }`);
    assert.ok(run.ok, run.output);
    assert.match(run.output, /sigue en uso tras 1 segundos.*La copia original sigue en.*\|True/s);
    assert.ok(existsSync(join(root, "temp", "columnia-appdata-guard.pending.json")));
    assert.equal(readFileSync(store(root), "utf8"), "original");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("restaura aunque la carpeta reaparezca al apartarla, sin anidar la copia ni borrar la otra", () => {
  const root = scratch();
  try {
    // Inside a packaged app, %APPDATA% has two layers: moving the private folder
    // uncovers the real one, left by a Columnia opened outside.
    const run = runGuard(root, `
      $g = Backup-ColumniaAppData
      Set-Content -LiteralPath '${store(root)}' 'sintetico'
      function Rename-Item {
        Microsoft.PowerShell.Management\\Rename-Item @args
        if (-not (Test-Path -LiteralPath $g.Source)) {
          [void](New-Item -ItemType Directory -Path $g.Source)
          Set-Content -LiteralPath (Join-Path $g.Source 'de-fuera.txt') 'real'
        }
        $script:uncovered = $true
      }
      [void](Restore-ColumniaAppData -Guard $g -TimeoutSeconds 5)
      "descubierta=$([bool]$script:uncovered)"`);
    assert.ok(run.ok, run.output);
    // The folder itself is never moved, so the other layer is never exposed.
    assert.match(run.output, /descubierta=False/);
    assert.equal(readFileSync(store(root), "utf8"), "original");
    assert.deepEqual(readdirSync(join(root, "appdata")), ["app.columnia.desktop"]);
    assert.deepEqual(readdirSync(join(root, "appdata", "app.columnia.desktop")), ["catalog.json"]);
    assert.deepEqual(readdirSync(join(root, "temp")), []);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("reintenta si algo escribe durante la restauración", () => {
  const root = scratch();
  try {
    const run = runGuard(root, `
      $g = Backup-ColumniaAppData
      $writer = [powershell]::Create().AddScript('param($folder) $end = [DateTime]::UtcNow.AddMilliseconds(1500); while ([DateTime]::UtcNow -lt $end) { [void][IO.Directory]::CreateDirectory($folder); try { [IO.File]::WriteAllText("$folder\\session.active", "x") } catch { }; Start-Sleep -Milliseconds 10 }').AddArgument($g.Source)
      $writing = $writer.BeginInvoke()
      Start-Sleep -Milliseconds 300
      [void](Restore-ColumniaAppData -Guard $g)
      "terminado=$($writing.IsCompleted)"`);
    assert.ok(run.ok, run.output);
    assert.match(run.output, /terminado=True/);
    assert.equal(readFileSync(store(root), "utf8"), "original");
    assert.deepEqual(readdirSync(join(root, "appdata", "app.columnia.desktop")), ["catalog.json"]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("no restaura mientras quede viva una Columnia de src-tauri\\target", () => {
  const root = scratch();
  const debug = join(root, "src-tauri", "target", "debug");
  mkdirSync(debug, { recursive: true });
  copyFileSync(join(process.env.SystemRoot, "System32", "PING.EXE"), join(debug, "columnia.exe"));
  try {
    const run = runGuard(root, `
      $g = Backup-ColumniaAppData
      Set-Content -LiteralPath '${store(root)}' 'sintetico'
      $app = Start-Process '${join(debug, "columnia.exe")}' -ArgumentList '-n','60','127.0.0.1' -PassThru -WindowStyle Hidden
      try {
        try { [void](Restore-ColumniaAppData -Guard $g -TimeoutSeconds 1); 'restaurado' } catch { $_.Exception.Message }
        "copia=$(Test-Path -LiteralPath $g.Backup) dato=$(Get-Content -LiteralPath '${store(root)}')"
      }
      finally { Stop-Process -Id $app.Id -Force; $app.WaitForExit() }
      [void](Restore-ColumniaAppData -Guard $g)`);
    assert.ok(run.ok, run.output);
    assert.match(run.output, /sigue abierta.*La copia original sigue en.*copia=True dato=sintetico/s);
    assert.equal(readFileSync(store(root), "utf8"), "original");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
test("una ejecución sin restaurar bloquea la siguiente copia (OPS-06)", () => {
  const root = scratch();
  try {
    assert.ok(runGuard(root, "[void](Backup-ColumniaAppData)").ok);
    const second = runGuard(root, "[void](Backup-ColumniaAppData)");
    assert.equal(second.ok, false);
    assert.match(second.output.replace(/\s+/g, " "), /no restauró los datos/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("compara la máquina al terminar: un cambio en APPDATA aunque mida lo mismo (OPS-25)", () => {
  const root = scratch();
  try {
    const run = runGuard(root, `
      $before = Get-ColumniaMachineState
      $same = @(Compare-ColumniaMachineState -Before $before -After (Get-ColumniaMachineState))
      Start-Sleep -Milliseconds 50
      Set-Content -LiteralPath '${store(root)}' 'cambiado' -NoNewline
      $changed = @(Compare-ColumniaMachineState -Before $before -After (Get-ColumniaMachineState))
      [ordered]@{ same = $same.Count; changed = ($changed -join ' | ') } | ConvertTo-Json -Compress
    `);
    assert.ok(run.ok, run.output);
    const result = JSON.parse(run.output.trim().split(/\r?\n/).at(-1));
    assert.equal(result.same, 0);
    assert.match(result.changed, /catalog\.json/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
