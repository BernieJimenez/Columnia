# Contribuir a Columnia

Columnia es un proyecto personal de su autor: se aceptan reportes de errores en
los formularios del [repositorio](https://github.com/BernieJimenez/Columnia),
no se aceptan pull requests externos y las vulnerabilidades se reportan por el
canal privado de [SECURITY.md](SECURITY.md).

Es además un proyecto local-first: el trabajo con datasets no requiere red, el
repositorio no usa CI y los gates se ejecutan en la máquina de desarrollo. Esta
política describe cómo se preparan y validan los cambios.

## Ramas

- Se trabaja directamente en `master`, la única rama. El proyecto lo lleva una
  sola persona, así que no se usan ramas de trabajo (desde el 2026-11-10).
- No mezcles refactorizaciones no relacionadas con el cambio que estás
  validando.
- Antes de cada commit, revisa el diff, confirma que el árbol no contiene
  archivos ajenos y ejecuta el gate apropiado.

## Commits

Usa Conventional Commits en modo imperativo y escribe los mensajes en español
(los anteriores a octubre de 2026 están en inglés y se dejan así):

```text
feat: conserva tipos nativos al leer ODS
fix: rechaza destinos que son reparse points
docs: documenta la política de fixtures
```

El cuerpo del commit debe explicar el motivo cuando no sea evidente y debe
indicar la validación ejecutada. No incluyas rutas privadas, datasets reales,
PII, secretos, credenciales ni artefactos generados bajo `.local/`.

## Revisión local

Desde la raíz del repositorio:

```powershell
npm run governance:check
npm run check
npm run lint
.\tools\check.ps1 -Profile Fast
```

Si falla "Frontend tests" (o su variante es-ES), el paso del reporte
`.local/validation/*.json` incluye `failedTests` (archivo, nombre de la prueba y
primeras líneas del error) y `testReport`, la ruta del JUnit de `bun test`
que se conserva junto al reporte (se borra si el paso pasa).

`npm run fmt` formatea con `bun fmt` solo los archivos con cambios sin commit. El
resto del código no se ha formateado nunca: pásalo aparte del cambio funcional
si el archivo entero cambia de aspecto.

Para cambios Rust, IPC, persistencia o seguridad ejecuta también:

```powershell
.\tools\check.ps1 -Profile Full
```

Para ejecutar pruebas Rust sueltas (incluidas las `#[ignore]` que necesitan
hardware o servidores ODBC reales), define antes la variable que incrusta el
manifiesto de Common Controls en el binario de pruebas; sin ella, en Windows el
binario termina con `STATUS_ENTRYPOINT_NOT_FOUND` antes de ejecutar nada:

```powershell
$env:COLUMNIA_TEST_HARNESS_MANIFEST = "1"
cargo test --manifest-path src-tauri/Cargo.toml --lib <filtro>
cargo test --manifest-path src-tauri/Cargo.toml --lib <filtro> -- --ignored
```

`Full` también ejecuta los E2E, el escaneo de secretos, la política de red y la
cobertura Rust por módulo, que falla si un módulo baja de su mínimo en
`fixtures/coverage/rust-coverage-thresholds.json` (un módulo nuevo necesita su
umbral). Esta última necesita `cargo-llvm-cov`:

```powershell
cargo install cargo-llvm-cov
rustup component add llvm-tools-preview
```

Ejecuta `tools/check.ps1 -Profile Full` antes de cerrar cada bloque del roadmap.

Como no hay CI, puedes activar en tu clon un hook de pre-push que ejecuta el
perfil Fast y Clippy con `-D warnings` antes de publicar:

```powershell
git config core.hooksPath .githooks
```

El hook es opcional y local; `git push --no-verify` lo omite para un envío
concreto.

Para cambios en Preparar o en el manejo de archivos grandes, recorre la interfaz
real con un CSV sintético grande (Columnia debe estar cerrada):

```powershell
node tools/generate-prepare-probe-csv.mjs "$env:TEMP\columnia-prepare-probe.csv" 1800000
.\tools\probe-webview2-cdp.ps1 -RunNativeSelectors -RunPrepareFlow -NativeDatasetPath "$env:TEMP\columnia-prepare-probe.csv" -TimeoutSeconds 900
```

Importa el archivo, aplica la propuesta de Preparar y mide cuánto tarda
`get_app_info` en responder mientras tanto.

Para cambios de release o empaquetado ejecuta `Release` o `Package` según
corresponda. Los smokes de WebView2 y los recorridos que requieren un escritorio
interactivo se documentan junto con su evidencia; no se sustituyen por una
afirmación de que el gate pasó.

Para reportar errores, usa los formularios del
[repositorio](https://github.com/BernieJimenez/Columnia/issues). No publiques
vulnerabilidades en issues; sigue el canal privado indicado en
[SECURITY.md](SECURITY.md).

## Límites de alcance

- React recibe metadatos, filas de preview e identificadores opacos, nunca
  rutas locales ni autoridad sobre el filesystem.
- Rust conserva la autoridad sobre rutas, archivos, datasets y almacenamiento
  durable.
- Las fixtures deben ser sintéticas y deterministas. Consulta la
  [política de fixtures](docs/reference/fixtures-policy.md).
- No agregues telemetría, servicios remotos, CI, certificados de pago ni nuevas
  capacidades Tauri sin registrar primero una decisión duradera.

## Documentación

Las decisiones duraderas viven en [ADRs](docs/adr/0001-contratos-del-repositorio.md).
`AUDITORIA.md` incluye el inventario de dependencias y su cadencia de
revisión. El trabajo pendiente se mantiene en [`ROADMAP.md`](ROADMAP.md) y el
historial de revisiones anteriores, en [`docs/archive/`](docs/archive/README.md).
Si un cambio altera
arquitectura, contratos, límites, comandos o validación, actualiza también
`CONTEXTO.md` y `ROADMAP.md` en el mismo cambio.
