# Contexto de Columnia

> Punto de entrada técnico para personas y agentes que trabajen en este
> repositorio. Describe el sistema tal como es hoy. Lo pendiente está en
> [`ROADMAP.md`](ROADMAP.md) y lo entregado en [`CHANGELOG.md`](CHANGELOG.md).
> Los términos internos (gate, tier, source-backed, T10-xx…) están en el
> [glosario](docs/reference/glosario.md).

`CONTEXTO.md` es el nombre español histórico del `CONTEXT.md` que pide el proceso
de revisión. El registro de sesiones, reauditorías y estados anteriores (hasta el
Tier 10, cerrado el 2026-09-25) está archivado sin cambios en
[`docs/archive/2026-09/CONTEXTO.md`](docs/archive/2026-09/CONTEXTO.md).

## Ficha

| Campo | Valor |
| --- | --- |
| Producto | Estación de escritorio local para revisar, limpiar, transformar y entregar datasets confiables |
| Versión | `1.26.0`, sincronizada en npm, Cargo y Tauri; la app lee `CARGO_PKG_VERSION` |
| Arquitectura | Tauri 2 + Rust + Polars + DuckDB + React 19 + TypeScript + Vite |
| Plataforma verificada | Windows x64; macOS y Linux son objetivos de diseño sin validar |
| Licencia y distribución | MIT; hoy solo se publica el código fuente |
| Red | No se necesita para trabajar con datos locales; la entrega ODBC opcional sale solo por acción explícita y confirmación nativa |
| Validación | Local con `tools/check.ps1` (perfiles Fast, Full, Release, Package); sin CI por decisión del proyecto |
| Memoria | Asignador mimalloc con purga inmediata y páginas confirmadas a medida que se llenan (en Windows cuenta como privada la memoria confirmada, se use o no) en la app y la CLI (`configure_allocator` en `src-tauri/src/lib.rs`, REN-02) |
| Última revisión completa | 2026-10-01 a 2026-10-03, aplicada el 2026-10-08; sus objetivos RV23–RV119 están archivados en `docs/archive/2026-10/ROADMAP.md` y los pocos abiertos siguen en `ROADMAP.md`. Los informes de revisión se guardan solo en local, en `docs/auditorias/`, que git ignora porque el repositorio es público |

## Modelo mental del sistema

```text
Persona
  |
  v
React / App.tsx
  |  estados de UI, formularios, navegación y confirmaciones
  v
bridge.ts
  |  contratos TypeScript + invoke() + Channel de progreso
  v
Comandos Tauri / lib.rs
  |  superficie permitida y estado administrado
  v
dataset.rs
|  validación, carga, perfil, recetas, historial y exportación
v
Polars + Calamine + filesystem local

projects.rs
|  catálogo, migración, snapshots y recuperación
v
SQLite + app_data_dir privado
```

No existe un servidor HTTP de aplicación. React pide casos de uso concretos mediante IPC de Tauri. Rust conserva la autoridad sobre rutas, archivos y datasets. El frontend recibe nombres, metadatos, filas de vista previa e identificadores opacos, no rutas locales.

La automatización sin interfaz entra por `columnia-cli`, que llama directamente al mismo motor Rust sin pasar por React ni IPC. Sus comandos de datasets `inspect`, `transform`, `validate` y `batch`, y sus comandos de proyectos `project-list`, `project-save`, `project-inspect`, `project-export` y `project-delete`, emiten contratos JSON versión 1, conservan los límites y la escritura atómica del escritorio y nunca incluyen rutas, filas ni muestras en la salida. Acepta CSV, TSV, JSON, Parquet, XLSX, XLS, XLSB y ODS; los libros exigen siempre una hoja por nombre exacto y un modo de encabezado explícito. El código 0 indica éxito, el 2 una validación de calidad reprobada o un trabajo batch fallido, y el 1 un error de uso, carga o almacenamiento.

`batch` admite de 1 a 64 transformaciones en un manifiesto JSON v1 estricto. Resuelve rutas relativas desde la carpeta canonicalizada del manifiesto, aplica presupuestos de texto, comprueba todos los inputs, recetas, formatos, hojas, destinos y colisiones antes de escribir, y publica cada salida de forma atómica. No es una transacción global: un fallo dependiente de los datos detiene el lote con código 2 y conserva las salidas anteriores; el JSON informa solo conteos y el ordinal 1-based del trabajo fallido. Un manifiesto o preflight inválido termina con código 1, sin stdout ni outputs.

Los cinco comandos CLI de proyectos exigen siempre `--store <directorio>`: no infieren ni reutilizan el `app_data_dir` del escritorio. Rust canonicaliza ese almacén explícito y mantiene allí el catálogo y los artefactos administrados. `project-save` crea o actualiza por ID un snapshot materializado desde una entrada y puede adjuntar receta, reglas y perfil; `project-list` devuelve resúmenes; `project-inspect` devuelve metadatos, presencia de perfil/receta, cantidad de reglas y estado agregado del historial; `project-export` valida el proyecto completo sin activarlo ni alterar su candidato de recuperación; y `project-delete` exige que `--confirm` coincida exactamente con `--id`. Las reglas guardadas deben aprobar siempre: `--allow-unvalidated` habilita únicamente proyectos sin reglas y nunca omite una validación reprobada. La exportación publica los destinos soportados de forma atómica y los contratos informan solo nombre de archivo, tamaño, formato, calidad y metadatos agregados de privacidad, nunca la ruta ni datos del dataset.

## Flujo de producto

La interfaz sigue tres pasos (Cargar, Limpiar, Entregar) y dos vistas que se abren desde «Más» (Datos y análisis, Gráficos). Los cinco identificadores (`load`, `review`, `prepare`, `explore`, `deliver`) se conservan porque los proyectos los guardan; `openingPhase` abre en Limpiar los que quedaron en `review`. Están declarados en `src/features/workspaces/workspaceModel.ts`:

1. **Cargar**: inspecciona una fuente local desde el selector nativo o el arrastre a la ventana, permite seleccionar una hoja cuando corresponde, muestra hasta cinco archivos recientes sin persistir rutas y materializa el dataset activo.
2. **Datos y análisis** (`review`, vista): calcula el perfil de calidad automáticamente al cargar, resume lo que hay que arreglar y pagina la vista previa.
3. **Limpiar** (`prepare`): propone correcciones con su antes y después, aplica las elegidas o una receta estructural atómica y ofrece Deshacer/Rehacer.
4. **Gráficos** (`explore`, vista): muestra un panel que Columnia elige a partir del perfil (cifras de una medida que se puede cambiar, tendencia si hay fecha, barras de categorías e histograma) con filtro cruzado: cada gráfico aplica todos los filtros menos el suyo, incluida la tendencia (filtro por periodo). «Personalizar» deja elegir las columnas de las barras (hasta seis), la medida y la fecha, y «Ver todos» amplía un gráfico a 60 valores; sin elección, el panel es automático y omite una columna que repite a otra valor por valor. `get_explore_panel` agrega en Rust con Polars *lazy* sobre todas las filas, del frame en memoria o, si el dataset se lee desde disco, del archivo o su snapshot Parquet en streaming (`src-tauri/src/dataset/explore.rs`, `src/features/explore/`).
5. **Entregar**: propone comprobaciones de calidad, valida el contrato y exporta a CSV, JSON, Parquet, SQL, Excel, SQLite, un paquete ZIP o una base de datos por ODBC.

Las fases distintas de Cargar se deshabilitan mientras no exista un dataset. Una operación activa bloquea la navegación que pueda competir con ella. Si el dataset cambia, cualquier validación de entrega previa queda obsoleta y debe ejecutarse de nuevo.

Falsos positivos verificados en la auditoría del 2026-11-05 (no se vuelven a
reportar salvo que el código cambie): de 640 a 1180 px de ancho ninguna fase desborda en horizontal; con
`forced-colors: active` la pestaña activa de «Datos y análisis» conserva su subrayado; y
`npm test` es `bun test`, la misma suite que `test:coverage` mide con Vitest. Desde el
2026-11-14 Entregar no tiene resumen fijo: el botón va en flujo tras «Vas a
exportar».

## Arquitectura por archivo

| Ruta | Responsabilidad |
| --- | --- |
| `src/main.tsx` | Monta `<App />` en modo estricto de React y publica la marca de bootstrap usada para separar compilación fría del primer render. |
| `src/App.tsx` | Coordina el flujo principal y los estados compartidos de la interfaz. |
| `src/components/` | Componentes accesibles extraídos para diálogos, tabs de revisión y progreso cancelable. |
| `src/components/ResourceMonitor.tsx` | Monitor compacto de consumo de CPU/RAM del proceso y del equipo, con polling nativo, selector persistente de concurrencia Rayon y estado degradado para el shell web. |
| `src/features/load/` | Fase Cargar: vista y modelo de inspección, selección de hojas, arrastre nativo sin rutas en React, archivos recientes sin rutas, progreso, cancelación y recuperación. |
| `src/features/review/` | Vista «Datos y análisis»: diagnóstico, perfil de calidad, tabs y vista previa paginada. Los gráficos del perfil viven en `ReviewCharts.tsx` y la comparación de datasets en `DatasetComparisonSection.tsx`. |
| `src/features/prepare/` | Paso Limpiar: vistas, editor de recetas, historial, modelo puro y controlador de IPC/invalidationes. |
| `src/features/projects/` | Catálogo, guardado, apertura, recuperación y eliminación accesible de proyectos locales. |
| `src/features/delivery/` | Fase Entregar: vista, métricas y modelo tipado de contrato, compuerta de calidad y exportación. El editor de reglas vive en `QualityRulesEditor.tsx`, los presets locales en `DeliveryPresets.tsx` y el resultado («Copia lista», abrir carpeta o Power BI) en `DeliveryResult.tsx`. «Diseñar el informe» (carga diferida) vive en `ReportDesigner.tsx` y `reportModel.ts`. |
| `src/bridge.ts` | Contrato TypeScript del IPC y única fachada de `invoke()` usada por la UI. |
| `src/styles.css` | Sistema visual y layout de la aplicación; incluye foco visible, targets mínimos, reducción de movimiento y una paleta explícita para `forced-colors: active`. |
| `playwright.config.ts` | Configuración de Playwright para E2E del shell web Vite, con Chromium/Edge local, preview de producción reutilizable, trazas y artefactos solo en fallos. |
| `e2e/` | Pruebas E2E del shell web, primer render, accesibilidad, preferencias responsive y ciclo de proyectos con IPC Tauri simulado; la ventana WebView2 nativa tiene un probe CDP opcional. |
| `src-tauri/src/main.rs` | Entrada mínima del ejecutable; delega en `columnia_lib::run()`. |
| `src-tauri/src/lib.rs` | Inicializa Tauri, instancia única, diálogo nativo, eventos nativos de arrastre, estados de dataset/proyectos y los comandos permitidos. |
| `src-tauri/src/resource.rs` | Obtiene CPU y memoria del proceso Columnia y del sistema mediante `sysinfo`, sin exponer rutas ni datos. |
| `src-tauri/src/dataset.rs` | Motor de datos principal. Contiene carga, tipos, perfiles, recetas, historial y exportación; el fingerprinting de duplicados parecidos vive en el módulo interno acotado `dataset_fingerprints.rs`. |
| `src-tauri/src/dataset_fingerprints.rs` | API interna para huellas exactas/normalizadas de filas, fast-path ASCII y normalización Unicode usada por perfilado y retiro de duplicados parecidos. |
| `src-tauri/src/projects.rs` | Catálogo SQLite v18 compatible con catálogos v1–v17; incluye snapshots Parquet durables, perfil, historial, actividad SQL agregada, vista/etapa de «Datos y análisis», página de muestra, motor SQL, cobertura de correlaciones, perfil de rendimiento y preferencias versionadas de Entregar y comparación. La migración v15 agrega un índice parcial para elegir el candidato de recuperación. |
| `src-tauri/src/automation.rs` | Parser estricto, contratos JSON y orquestación reutilizable de datasets, lotes y los cinco comandos CLI de proyectos. |
| `src-tauri/src/bin/columnia-cli.rs` | Ejecutable CLI mínimo que delega en el módulo de automatización. |
| `src-tauri/capabilities/main.json` | Capability mínima para la ventana `main`: solamente `core:default`. |
| `src-tauri/tauri.conf.json` | Ventana, build, bundle y CSP de producción/desarrollo. |
| `tools/check.ps1` | Entrada única para los gates locales Fast, Full y Release; genera evidencia JSON auditable en `.local/validation/` y en Release ejecuta supply chain/instalador. |
| `bunfig.toml` | Opciones de `bun test` (jsdom y `src/test/setup.ts`) y de `bun fmt`. `bun lint` lee sus reglas de `.oxlintrc.json`. |
| `vitest.config.ts` / `tools/check-coverage.mjs` | Único uso de Vitest, porque `bun test` no mide ramas ni sentencias. Cobertura V8 global y por capa crítica: App, Entrega, Limpiar y controller con umbrales 80% statements/lines y 75% branches/functions. |
| `tools/check-supply-chain.ps1` / `src-tauri/deny.toml` | npm audit, cargo audit, cargo-deny, secretos, avisos de terceros y política de red con excepciones upstream justificadas. |
| `tools/check-network-policy.mjs` / `docs/reference/network-privacy.md` | Inventario local de red, CSP productivo y política de telemetría desactivada por defecto. |
| `src-tauri/src/privacy.rs` | Serialización pública sanitizada para reportes, recetas y manifiestos: elimina rutas, valores, emails, secretos y referencias de filesystem, conservando identificadores, estados y conteos agregados. |
| `tools/check-installer-contract.ps1` / `tools/smoke-installed-artifact.ps1` | Contrato de NSIS currentUser, WebView2 bootstrapper, smoke del artefacto instalado y recursos legales reproducibles. |
| `tools/check-updater-key-policy.mjs` / `fixtures/updater/key-policy-v1.json` | Fingerprint de la clave pública embebida, release puente para rotación y recuperación fail-closed. |
| `tools/verify-published-assets.mjs` | Descarga posterior a publicación y verificación criptográfica local de manifiesto, tamaño, SHA-256 y firma minisign. |
| `tools/generate-sbom.ps1` / `tools/extract-package-lock-packages.mjs` | Generan offline un SBOM CycloneDX 1.6 reproducible desde ambos lockfiles, compatible con Windows PowerShell 5.1. |
| `docs/reference/capabilities.md` | Matriz de capacidades vigente, con entregas CSV/JSON/Parquet/SQL/Excel/SQLite, comparación por columna y visualizaciones accesibles documentadas. |
| `tools/check-bundle.mjs` | Mide presupuestos JS/CSS e inventaría bundles de distribución nuevos o actualizados. |
| `tools/smoke-tauri.ps1` | Arranca `npm run tauri dev`, comprueba Vite y el ejecutable debug, registra hitos monotónicos de Vite/proceso/ventana, ejecuta un preflight de contrato de `ProjectsPanel` y limpia solo su Job Object con reintento acotado. |
| `tools/probe-webview2-cdp.ps1` | Arranca el comando real con `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` de loopback, verifica `/json/version` y `/json/list`, conecta Playwright al WebView2, atribuye el perfil por proceso/fase y aplica presupuestos observables de 512 MiB de working set, 256 MiB de memoria privada y transformaciones nativas sostenidas solo a procesos de su Job Object; admite un CSV temporal configurable para medir el recorrido grande; restaura el entorno y limpia su Job Object. |
| `tools/probe-roundtrip.ps1` | Batería de ida y vuelta (RV21, `npm run smoke:roundtrip`): pasa cada CSV de `fixtures/roundtrip/` por el probe CDP con `-RunPrepareFlow` y falla si lo que anuncia la propuesta de Limpiar (filas duplicadas, columnas a número, celdas de «Rellenar») difiere de lo que muestran los datos resultantes, medidos con consultas y no con los contadores del motor. |
| `tools/probe-webview2-restart.ps1` | Ejecuta las fases aisladas prepare/verify del reinicio real y eleva al resumen de cada fase el estado del presupuesto y el conteo/duración IPC, delegando el cleanup al probe CDP. |
| `tools/probe-webview2-playwright.mjs` | Conecta al endpoint CDP con Playwright, espera el shell listo y separa estado funcional de presupuesto de primer render relativo al bootstrap; ambos son necesarios para aprobar el probe. |
| `tools/probe-webview2-projects.mjs` | Conecta al endpoint CDP y verifica el contrato accesible de `ProjectsPanel`, repite transformaciones/exportaciones nativas sostenidas, y en el smoke debug guarda/abre/consulta/elimina un proyecto sintético con cleanup; registra duración por comando y total, pero no rutas ni datos del catálogo. |
| `tools/summarize-performance.ps1` | Lee únicamente `summary.json` dentro de `.local/validation/`, clasifica señales web/CDP/desktop y separa `cdp-large-dataset` de la muestra CDP normal; conserva perfil de memoria, presupuestos y duraciones nativas, calcula deltas y el intervalo proceso-listo→ventana-visible, y genera `summary.json`/`summary.csv` sin rutas absolutas ni datos sensibles. |
| `tools/capture-accessibility-evidence.mjs` | Construye el preview local, captura desktop/móvil/zoom CSS 125% y 200%/forced-colors y publica capturas más un resumen sanitizado de landmarks, foco, targets y overflow bajo `.local/validation/`. |
| `tools/check-accessibility-baseline.mjs` | Compara la evidencia visual más reciente con el contrato versionado de `fixtures/accessibility/`, verificando escenarios, landmarks, targets, foco, overflow y SHA-256 de cada captura. |
| `tools/capture-release-evidence.ps1` / `tools/capture-release-evidence.mjs` | Construyen el binario Tauri sin bundle, exigen árbol limpio, registran commit/rama/lockfiles y capturan desktop/móvil/zoom CSS 125% y 200%/forced-colors desde el ejecutable optimizado. |
| `tools/check-release-evidence.mjs` | Comprueba el sumario release contra el baseline de escenarios, contrato, versiones, commit limpio, hashes de lockfiles y ownership; solo `--update-baseline` acepta una diferencia visual intencional. |
| `tools/release.ps1` | Orquesta el pre-release local con toolchains, documentación, IPC, perfil Release/Package, CLI, evidencia visual, baseline y rendimiento; exige rama/árbol limpio y nunca crea tags ni publica servicios remotos. |
| `tools/generate-updater-manifest.mjs` / `tools/check-updater-manifest.mjs` / `tools/test-updater-manifest.mjs` | Generan y verifican el par manifiesto/inventario del updater; el contrato reproducible muta un fixture local para probar truncado, firma alterada, manifiesto incompleto/corrupto y URL insegura sin contactar la red. |
| `tools/check-documentation.mjs` | Valida el mapa Diátaxis, ADR/CHANGELOG, enlaces locales, UTF-8 sin BOM, coherencia de versiones y ownership de imágenes. |
| `tools/benchmark-datasets.ps1` | Genera un CSV sintético cercano al objetivo indicado, mide iteraciones sostenidas de transform CSV/Parquet, actualiza el mismo proyecto el número indicado de veces y verifica reapertura/exportación durable; conserva solo tiempos, conteos, estados y cleanup sin datos después de borrar el almacén temporal. |
| `tools/benchmark-webview2-dataset.ps1` | Genera un CSV temporal cercano a 100 MiB, lo entrega al selector Win32 del probe y exige dentro de WebView2 carga, paginación, transformación, exportación, memoria agregada y cleanup; elimina el dataset al terminar y publica solo evidencia sanitizada. |
| `tools/check-performance-baseline.ps1` | Convierte el resumen CDP, el startup desktop, el benchmark de datasets, el recorrido WebView2 de dataset grande y el reporte Package en un gate contra `fixtures/performance/performance-baseline-v1.json`, incluyendo duración máxima por operación, con evidencia sanitizada y estado explícito. |
| `tools/verify-experience.ps1` | Ejecuta juntos `accessibility:check` y `perf:check` para verificar los contratos visual y de rendimiento después de generar evidencias. |
| `tools/verify-tier.ps1` | Orquesta el tier reproducible completo: tests, build, accesibilidad, benchmark sostenido, Package, smokes CLI/WebView2 y gates finales; permite omitir Package o native de forma explícita. |
| `tools/check-toolchains.mjs` / `rust-toolchain.toml` | Rechazan Node/npm/Rust fuera de las versiones exactas del entorno de release. |
| `tools/check-ipc-inventory.mjs` / `docs/reference/ipc-inventory.json` | Generan y verifican desde Rust el inventario de comandos de producción, comandos debug y estructuras compartidas (las cifras vigentes están solo en el JSON generado); los tests de contrato consumen el inventario. |
| `docs/reference/legal-distribution-review.md` / `src/App.tsx` | Hacen descubribles MIT, notices y privacidad local; la revisión legal de canal/jurisdicción/contacto sigue pendiente antes de publicar. |
| `ACCESSIBILITY_MANUAL_CHECKLIST.md` | Checklist operativa para teclado, lector de pantalla, High Contrast, zoom y evidencia manual; no declara completada la auditoría sin una sesión real. |
| `fixtures/accessibility/visual-baseline-v1.json` | Contrato versionado de escenarios y mínimos visuales; no contiene imágenes ni datos de usuario. |
| `fixtures/performance/performance-baseline-v1.json` | Presupuestos versionados de memoria CDP, startup desktop después de proceso nativo listo, transformaciones nativas sostenidas, benchmark sostenido de 100 MiB, duración por operación y bundle frontend. |
| `tools/smoke-cli.ps1` | Verifica la CLI real con fixtures deterministas, libros, calidad, lotes, atomicidad por trabajo y errores seguros. |
| `fixtures/automation/` | Entradas, receta y resultados esperados del smoke de automatización. |
| `README.md` | Descripción funcional y guía de uso/desarrollo. |
| `THREAT_MODEL.md` | Activos, fronteras de confianza, amenazas, controles implementados y riesgos residuales. |
| `ROADMAP.md` | Pendientes vigentes y criterio de salida de V1. Lo entregado está en `CHANGELOG.md`. |
| `CONTRIBUTING.md` | Ramas, commits, revisión local y límites de alcance. |
| `docs/` | Tutoriales, how-to, referencias, explicaciones, ADRs, gobierno del repositorio y política de fixtures. La ficha de dependencias y controles está en `AUDITORIA.md`; el historial de revisiones, en `docs/archive/`. |
| `CHANGELOG.md` | Registro de cambios publicados y limitaciones conocidas por versión. |
| `fixtures/accessibility/release-evidence-baseline-v1.json` | Casos, contrato, owner, propósito, fecha de aprobación y hashes de capturas generadas desde el binario release. |
| `.codegraph/` | Índice semántico local del repositorio. Úsalo antes de búsquedas textuales para entender símbolos y rutas de llamadas. |
| `.agents/skills/` | Skills locales para tareas especializadas. Solo en local: no se versionan, igual que `skills-lock.json` (LIM-15). |

## Estado y ciclo de vida de los datos

### Estado de React

`App` coordina estados separados para runtime, dataset, perfil, cambios, historial, exportación, reglas de calidad y fase activa. Los estados importantes son uniones discriminadas (`loading`, `ready`, `error`, etc.), lo que hace explícitas las transiciones visibles.

- La vista previa usa páginas de 50 filas.
- Carga, perfil y exportación reciben progreso mediante `Channel<OperationProgress>`.
- La cancelación es cooperativa y se identifica por operación: `load`, `profile` o `export`.
- Durante una carga de reemplazo se conserva el dataset anterior para recuperarlo si la nueva selección se cancela o falla.
- Un perfil se invalida después de cualquier mutación.
- La compuerta de entrega se invalida cuando cambian el dataset o sus reglas de calidad.
- Reglas que comparan filas o columnas (FUN-76), igual en memoria y en archivos grandes: `monotonic` salta los nulos sin reiniciar el orden (`5, nulo, 3` es una bajada); `column_compare` compara números por valor (−0,0 = 0,0 y NaN no es igual a nada); `unique_together` cuenta dos claves vacías como la misma combinación (para exigir valores usa `not_null`).

### Estado de Rust

`DatasetState` administra:

- `current`: dataset activo protegido por `Mutex`;
- `pending_selection`: selección pendiente con ID opaco, ruta privada y hojas detectadas;
- contadores atómicos de generación para cancelar carga, perfil y exportación sin mezclar operaciones.

`LoadedDataset` conserva una ruta fuente privada opcional, el nombre/tamaño visibles, el `DataFrame`, un perfil opcional en caché y el historial. Separar la identidad visible de la ruta permite restaurar un snapshot aunque el archivo original ya no exista. El dataset activo se materializa en memoria, pero las recetas compatibles de I1 construyen y ejecutan un plan Polars lazy antes de publicar el candidato; esa colección y los lectores `LazyCsvReader`/`scan_parquet` pasan por una única frontera con el motor `streaming`, baja memoria y `rechunk` desactivado. Dentro de las calculadas, suma, resta, multiplicación, división, concatenación y extracción de año, mes o día sobre `Date`/`Datetime` sin zona horaria ya comparten esa ruta cuando no hay filtros previos; el preflight conserva la validación de fechas no representables. Las operaciones no compatibles conservan el camino eager para mantener sus validaciones estrictas. La apertura y validación de snapshots durables de proyectos y del historial temporal también usa `scan_parquet` por esa frontera, aunque al final produce el frame materializado que exige el contrato de sesión. La restauración del historial procesa cada snapshot una sola vez y conserva únicamente el frame del cursor durante la comprobación, no todos los frames históricos a la vez. Columnia no impone un límite fijo al tamaño del dataset. La capacidad efectiva depende de la RAM, el espacio temporal en disco, la CPU y la expansión propia del formato durante la lectura, el perfilado y las transformaciones. La interfaz sigue recibiendo un `DataFrame` activo para preservar el contrato actual. La paginación de la muestra activa y las consultas Polars simples sin comparación pueden leer el snapshot Parquet del cursor con lectura acotada por bloques cuando el historial está sano; las consultas cuentan coincidencias sin materializar otra copia y solo retienen la página o los acumuladores, y vuelven al `DataFrame` ante historial degradado o snapshot inconsistente. Cuando el historial está degradado, el dataset no ha sido mutado y la fuente original es CSV, TSV, TXT delimitado o Parquet, las consultas DuckDB registran el archivo directamente desde disco, incluso al unirlo con el snapshot comparado; una mutación invalida la referencia para no consultar el archivo obsoleto. `JOIN`, comparación, operaciones generales y ejecución integral fuera de memoria mantienen sus límites explícitos. La detección exacta de duplicados proyecta solo el conteo mediante `unique` lazy en streaming, y la detección normalizada recorre bloques en paralelo y derrama huellas XXH3-128 en 256 cubetas temporales para ordenar una sola cubeta en RAM; el temporal contiene fingerprints, no valores del dataset, y se elimina al terminar o cancelar. El perfilado por columna usa una cola acotada de hasta cuatro trabajadores, conserva el orden original y reporta progreso agregado por sub-etapa sin construir vectores numéricos completos. Los `JOIN` locales `INNER`/`LEFT` sin agregación procesan el lado `dataset` por bloques y conservan solo la página global y un bloque unido temporal; sus agregaciones fusionan estados por bloques sin conservar el resultado unido completo. `FULL` recorre el lado `dataset` por bloques y añade bloques de filas derechas no emparejadas mediante anti-join estable, aunque el frame derecho anti-join todavía se materializa dentro de los límites explícitos; joins/comparaciones grandes y la ejecución fuera de memoria general aún requieren la siguiente expansión incremental. Las recetas source-backed ejecutan en DuckDB las seis extracciones textuales actuales —tokens, dígitos, letras y segmentos antes/después de delimitadores— y normalizaciones de correo, teléfono y dirección sobre CSV/TSV/TXT delimitado o Parquet, conservando Unicode, nulos, coincidencias ausentes, resultados vacíos y conteos exactos sin cargar las filas en el `DataFrame` activo.

En v0.65.0, la apertura de CSV, TSV, TXT delimitado y Parquet de al menos
512 MiB es source-backed: conserva solo esquema y la primera página de 50 filas
en el `DataFrame`, calcula el total desde disco y materializa las filas completas
solo cuando una operación eager las necesita. Mientras la fuente no cambie,
la vista previa y las consultas compatibles pueden seguir leyendo directamente
desde disco; si cambia, desaparece o una operación no admite ese camino, se usa
el fallback materializado con validación de tamaño y conteo.

En v0.66.0, el perfilado de esas fuentes también conserva la frontera de
memoria: derrama firmas de duplicados por cubetas, procesa cada columna por
bloques, ordena estadísticas numéricas mediante corridas temporales y limita
las correlaciones a la muestra solicitada. Categorías y tendencias leen solo
la columna necesaria. El resultado mantiene los mismos campos del perfil
normal; el dataset solo se materializa cuando una operación posterior necesita
mutarlo o publicar todas sus filas.

En v0.67.0, la validación de calidad de reglas fila-a-fila y de esquema/conteo
recorre esos snapshots por bloques y acumula únicamente los conteos de cada
regla. La sesión source-backed conserva su esquema vacío, se comprueba el
tamaño de la fuente antes y después y las reglas globales que necesitan estado
completo mantienen el fallback materializado.

En v0.68.0, la exportación Parquet source-backed sin receta ni privacidad
adicional convierte la fuente directamente desde disco con DuckDB, publica
atómicamente y limpia el snapshot temporal sin materializar el `DataFrame`
activo. En v0.69.0, la misma ruta incorpora JSON para fuentes CSV, TSV, TXT
delimitado y Parquet, conservando orden, validación de cambios, publicación
atómica y cleanup. La validación compatible se ejecuta antes por bloques y los
demás formatos, recetas y protecciones mantienen su fallback materializado.

En v0.70.0, la validación de calidad source-backed amplía esa frontera a
`unique`, `unique_together`, `monotonic`, `aggregate_check`,
`aggregate_reconciliation` y `distribution_drift`: cada clave global se
derrama por cubetas o cada acumulador se fusiona por bloques, conservando
conteos, nulos, cancelación y comprobación del tamaño de la fuente. Las
recetas y transformaciones generales siguen materializando hasta completar
su ruta incremental.

En v0.80.0, las recetas source-backed que solo renombran y proyectan columnas
se convierten directamente desde la fuente a un Parquet privado administrado.
El dataset conserva esquema, conteo, orden y preview sin llenar el
`DataFrame`; una operación posterior que necesite valores completos todavía
materializa con validación de tamaño y conteo, y las recetas que transforman
valores mantienen el fallback eager.

En v0.92.0, esa ruta admitió hasta tres filtros combinados con selección y
renombrado. En v0.93.0, el mismo plan añade casts, fechas fijas `YMD`, `DMY` y
`MDY`, y columnas calculadas de suma, resta, multiplicación y concatenación.
En v0.94.0 también extrae año, mes y día tras un parseo de fecha fijo y sin
filtros previos. DuckDB conserva las etapas de renombrado, transformación,
filtro y proyección, publica solo el resultado Parquet y mantiene la paridad
eager; división, fechas ISO y conflictos de fecha siguen materializándose para
conservar sus validaciones estrictas.
En v0.95.0 el reemplazo literal también se ejecuta sobre la fuente después del
filtro, conserva nulos y calcula el conteo exacto de celdas cambiadas; las
expresiones regulares mantienen el fallback lazy/eager.

En v0.96.0 la unión de columnas de texto también se ejecuta sobre la fuente:
DuckDB conserva el orden de las fuentes, omite nulos sin crear separadores y
mantiene las cadenas vacías, permite casts numérico→texto validados y respeta
`keepColumns` y `dropSources` antes de publicar el snapshot.

En v0.97.0 la división literal también se ejecuta sobre la fuente: DuckDB
conserva delimitadores Unicode, segmentos vacíos, nulos y el resto en el último
destino, además de `keepColumns`, renombrados y `dropSource`; una unión posterior
puede consumir las columnas físicas dentro de la misma consulta.

En v0.98.0 las extracciones textuales también se ejecutan sobre la fuente:
DuckDB conserva tokens, dígitos ASCII, letras Unicode y segmentos antes/después
de delimitadores literales, incluidos nulos, coincidencias ausentes y resultados
vacíos; la regresión compara las seis variantes contra la ruta eager.

En v0.99.0 la normalización de contactos también se ejecuta sobre la fuente:
DuckDB conserva el recorte y minúsculas del correo, los prefijos y dígitos del
teléfono, los espacios Unicode de las direcciones y el conteo exacto de celdas;
las extracciones posteriores observan los valores ya normalizados.

En v0.100.0 los resúmenes por grupo también se ejecutan sobre la fuente:
DuckDB conserva el primer orden de aparición, agrupa claves nulas y publica
`sum`, `mean`, `min`, `max`, `count` y `count_unique` con validaciones de tipo,
precisión, overflow y finitud. El resultado source-backed mantiene separado el
conteo de grupos, filas colapsadas y filas eliminadas, y la regresión compara
salida y contadores contra eager.

En v0.101.0 los tratamientos IQR también se ejecutan sobre la fuente:
DuckDB calcula un baseline común de cuantiles por bloque lógico y soporta `cap`,
`drop` e `impute` sobre columnas numéricas, conservando nulos, tipos y el
baseline posterior a filtros. La ruta valida mínimo de valores, finitud,
precisión y umbrales, y separa celdas ajustadas, filas retiradas y filas
eliminadas por filtros.

En v0.102.0 las fechas ISO seguras también se ejecutan sobre la fuente:
DuckDB conserva fechas, horas sin offset y valores con sufijo UTC `Z`, mientras
los offsets distintos de UTC o valores inválidos vuelven al fallback eager
estricto.

Falsos positivos verificados en la auditoría del 2026-11-05 (no se vuelven a
reportar salvo que el código cambie):

- La copia de trabajo Parquet del perfil de un CSV grande y quienes la leen
  toman el delimitador de la misma función y del contenido del archivo
  (`detect_delimiter`); reinterpretar una selección escribe un archivo nuevo,
  con otra ruta y otra entrada de caché. Lo que sí puede divergir es el modo de
  encabezado (AUD-022 del ROADMAP).
- La fusión en paralelo del perfil de texto da el mismo resultado con cualquier
  número de hilos y de bloques: las fusiones son asociativas, las partes se
  combinan en el orden de las filas y repartir el presupuesto de fechas
  fallidas no cambia el tipo sugerido.
- La FFI nativa de DuckDB (`NativeDuckDb`) no tiene defectos de memoria:
  `Connection::open_from_raw` no cierra la base (`close_on_drop = false`), la
  base se cierra una sola vez en `Drop`, los `SET` de recursos son de la base y
  la vista es un objeto del catálogo, así que la conexión que ejecuta los ve; y
  `duckdb_interrupt` y `duckdb_query_progress` se pueden llamar desde otro hilo.
- Ninguna ruta de snapshot del historial se reutiliza con otro contenido
  (`next_snapshot_destination` salta las existentes y `next_id` solo crece), y
  la caché del perfil, de capacidad 1, solo la escribe el perfil del dataset
  activo: Gráficos, la propuesta y la comparación no la expulsan.

### Historial y atomicidad

Las recetas IQR compatibles con lazy/streaming también pueden usar
`keepColumns` cuando la proyección conserva todas las columnas tratadas. Si una
proyección elimina una dependencia, se mantiene el fallback eager y la
validación cerrada.

En la importación de sesiones y en el ciclo durable de proyectos, los snapshots
que no son el cursor se copian byte a byte y solo consultan su footer/esquema;
el cursor se materializa para comprobar igualdad con el frame activo. Las filas
de las demás revisiones se leen bajo demanda al hacer undo/redo, evitando cargar
todo el historial en RAM durante la apertura o el guardado.
El bridge declara y valida los metadatos opcionales de sesión con enteros seguros,
banderas booleanas y categorías no portables como listas de texto; esos nombres
siguen siendo señales sanitizadas, no resultados ni cachés reanudables.

Cada revisión reversible de la sesión se guarda como snapshot Parquet en un directorio temporal:

- máximo normal: 12 entradas;
- presupuesto total: 1 GiB;
- se elimina al cerrar o reemplazar la sesión;
- las carpetas usan el prefijo `columnia-history-` y un `en-uso.lock` abierto. Las copias de trabajo que viven en cachés `static`, como la copia del perfil y el índice de conflictos, usan lo mismo con `locked_directory` (`columnia-profile-` y `columnia-conflicts-`), porque un `TempDir` dentro de un `static` no se destruye al salir. `RunEvent::Exit` vacía esas cachés y `purge_finished_history_directories` borra al arrancar las carpetas cuyo bloqueo ya está libre. Una copia temporal nueva que pueda sobrevivir a la sesión debe usar `locked_directory` con su prefijo (AUD-010); las copias de comparación ya lo hacen (`columnia-comparison-`, AUD-102), y abrir un proyecto descarta, como cargar un archivo, la comparación, el índice de conflictos y la copia del perfil del dataset anterior (esta, por origen, para no vaciar la caché que comparten las pruebas). `database-imports/` en app-data se vacía al arrancar (`purge_database_imports`, AUD-020): la ruta del dataset solo vive en memoria. Cancelar una importación de base de datos vuelve sin esperar al controlador (`run_blocking_unless_cancelled`), y el escritor comprueba la cancelación antes de `persist` para que el hilo tardío no escriba ni borre (AUD-103);
- si un snapshot individual excede el presupuesto, el cambio puede aplicarse, pero la reversión se desactiva y se informa el motivo;
- una receta completa publica un solo candidato o no publica nada;
- `publish_candidate` prepara la vista previa y registra el historial antes de sustituir el `DataFrame` activo;
- la exportación escribe y sincroniza un temporal antes de reemplazar el destino.

Los proyectos guardan el frame materializado como una nueva generación Parquet y actualizan después el puntero SQLite dentro de una transacción. El esquema SQLite v18 conserva reglas de calidad, borrador opcional de receta, perfil cacheado, historial con su cursor, actividad SQL agregada, vista y etapa de «Datos y análisis», página visible de la muestra del workspace, motor SQL elegido, cobertura de filas de correlaciones, perfil de rendimiento, formato de exportación, protección de datos, claves de comparación y tipo de JOIN; migra catálogos v1–v17 y crea un índice parcial por `last_opened_at` para seleccionar el candidato de recuperación. El historial durable mantiene los mismos límites de 12 revisiones y 1 GiB; la actividad SQL conserva como máximo cinco estados, duraciones y conteos de filas, sin consultas, rutas ni valores; la vista solo admite `diagnosis` y `preview` y vuelve a Diagnóstico cuando falta; la etapa solo admite `load`, `review`, `prepare` y `deliver` y vuelve a Limpiar cuando falta; el motor SQL solo admite `polars` o `duckdb` y vuelve a la preferencia local cuando falta; el perfil de rendimiento solo admite `conservative`, `balanced` o `maximum` y vuelve a la preferencia local cuando falta; el formato, la protección y el JOIN usan listas cerradas y vuelven a sus valores locales cuando faltan; las claves se validan sin duplicados y se filtran contra el esquema restaurado; el offset de página se valida contra el snapshot y vuelve a cero si ya no representa una página real. Abrir valida todos los artefactos antes de sustituir el dataset activo y copia el perfil, historial y actividad guardados a estructuras temporales de sesión; una corrupción hace fallar la apertura completa. La recuperación es explícita desde Cargar y no abre datos silenciosamente. Al elegir un CSV o TSV el esquema se revisa solo tras leer los encabezados, y el perfil de importación del dataset activo solo se compara si se recarga el mismo archivo (o el de una tarea reutilizable). Entregar propone validar con las comprobaciones sugeridas salvo que la persona haya elegido exportar sin validar para ese dataset. El lateral muestra en todas las fases el estado del guardado y «Guardar proyecto», que la primera vez guarda el dataset como proyecto con el nombre del archivo; un proyecto guardado se autoguarda tras cada cambio salvo que la persona lo desactive (preferencia por proyecto en `localStorage`); hasta que ese guardado termina, el cambio cuenta como trabajo sin guardar. `session_guard.rs` escribe `session.active` en la carpeta de datos al arrancar y lo borra en la salida normal (`RunEvent::Exit`); si al arrancar sigue ahí, `get_session_status` informa de un cierre inesperado y Cargar lo avisa y abre la tarjeta «Proyecto».

Guardar (o autoguardar) sin cambios en los datos, el nombre, las reglas ni la receta reutiliza la generación guardada y no crea versión (`same_data` en `projects.rs`, 2026-12-30): cambiar de pantalla o de filtro expulsaba las versiones útiles.

## Contrato React ↔ Rust

La superficie pública está centralizada en `src/bridge/` y registrada en `generate_handler!` de `src-tauri/src/lib.rs`. La lista completa y vigente de comandos y estructuras compartidas es [`docs/reference/ipc-inventory.json`](docs/reference/ipc-inventory.json), generada desde Rust por `npm run ipc:check -- --write`; este documento no repite cifras ni listas que puedan quedar viejas (DOC-01).

Detalle que no está en el inventario: `open_last_export_in_power_bi` escribe `<nombre>.pbids` (protocolo `file` y la ruta, sin el prefijo `\\?\`) junto a la última exportación CSV, Excel o Parquet y lo abre con `explorer.exe`; si la extensión `.pbids` no está registrada, explica que falta Power BI Desktop. No recibe rutas desde React y avisa si el CSV tiene saltos de línea dentro de celdas entre comillas.

«Diseñar el informe» (`src-tauri/src/dataset/power_bi_report.rs`): `get_report_preview` resuelve el diseño y calcula sus cifras sobre los datos preparados; `create_power_bi_report` recibe ese mismo diseño y escribe, junto a la última exportación Parquet, la carpeta `<nombre>-informe` con un proyecto `.pbip` (informe PBIR y modelo TMDL) y el mismo informe como plantilla `.pbit`, que es lo que se abre: un proyecto sin `cache.abf` se abre sin datos y una plantilla los carga sola. `ModelTable` escribe el modelo de los dos (TMDL y TMSL); `template_file` arma el paquete, cuyo formato no documenta Microsoft. El modelo no lleva columnas calculadas: los periodos se añaden en Power Query, porque Power BI pide actualizar a mano las calculadas. La vista previa y el proyecto salen de `plan_visuals`, así que un gráfico nuevo se añade ahí, en la vista previa y en `visual_document`. «Resumen» reparte la página con `summary_cards`, `summary_charts` y `shared_row`; las medidas que acompañan a la principal viajan en `otherMetrics`, y `leftOut` (solo de la vista previa) nombra las columnas que no salen. `title` y `palette` no cambian ninguna cifra: el diálogo los pone en la página sin pedir otra vista previa y viajan en el diseño final. `Change` compara los dos últimos periodos completos; el proyecto lo escribe como medida DAX con esas fechas fijas y la muestra como subtítulo de la tarjeta. `Note` es la segunda línea de un gráfico (rango, «Casi igual», filas sin dato, mes a medias): texto en la vista previa y medida DAX en Power BI. `EVEN` decide cuándo unos promedios son casi iguales. En una tabla (`tableEx`), marcar un campo como `active` esconde las medidas. Los nombres de columna en español de los títulos están en `report_words.rs`. El esquema se lee del Parquet exportado, no del dataset, para respetar la protección aplicada. Los nombres se escapan aparte para TMDL, DAX y Power Query. Para comprobar un cambio en Power BI Desktop, la prueba ignorada `report_projects_to_open_in_power_bi` escribe un informe por variante, uno de ventas y otro de promedios casi iguales en `COLUMNIA_REPORT_PROBE_DIR`.

Regla de mantenimiento: cualquier cambio de nombre, argumentos, serialización o respuesta en Rust debe reflejarse en el bridge y en el inventario generado. `src/ipc-contract.test.ts` verifica automáticamente comandos registrados, argumentos serializados, tipos de retorno superiores y todas las estructuras compartidas del inventario. Las subestructuras de `TransformRecipe` tienen interfaces nominales equivalentes a Rust; los alias públicos históricos se conservan para no romper consumidores. Las estructuras compartidas se declaran en `sharedStructures` y `sourceFiles` de `tools/check-ipc-inventory.mjs` y el JSON se regenera desde ahí: añadirlas solo al JSON hace fallar `ipc:check`. Un enum que cruce el IPC va además en `SHARED_ENUMS` de `src/ipc-contract.test.ts`, con un alias de tipo con nombre en TypeScript (una unión en línea no se puede comparar).

## Capacidades implementadas

### Entrada

- CSV, TSV y TXT delimitado.
- JSON como arreglo de objetos y JSON Lines (`.jsonl`/`.ndjson`).
- Parquet.
- Excel y ODS mediante XLSX, XLS, XLSB y ODS.
- Selección de hoja y modo de encabezado para libros.
- UTF-8 estricto con BOM opcional; los fines de línea solo-CR se detectan en la muestra y se leen con `eol_char = \r` sin reescribir el archivo. Si el archivo no es UTF-8, Rust devuelve `LEGACY_ENCODING_PREFIX` con una línea de ejemplo decodificada como Windows-1252 y Cargar propone «Convertir y continuar»; solo tras ese clic `convert_dataset_selection_encoding` escribe una copia UTF-8 privada con el mismo nombre, la selección pasa a apuntarla y el original no se toca. Las copias viven en `DatasetState::converted_sources` mientras el dataset activo o la selección las usen; al arrancar se borran las carpetas `columnia-utf8-*` que dejó un cierre forzado.
- Detección conservadora de coma, punto y coma, tabulador o `|`; TSV fuerza tabulador.
- Un CSV que una persona lee bien y los motores no (línea «sep=;», comilla suelta dentro de un valor, líneas de título encima de la tabla) se reescribe al inspeccionarlo en una copia privada regular (`irregular_file` en `dataset.rs`, `regular_copy` en `import_source_inspection.rs`), guardada como las copias UTF-8. Así ninguna ruta posterior necesita conocer el caso. El título solo se salta si la tabla que sigue es regular y tiene tres columnas o más (2026-12-30).

La importación desde una base de datos (`remote_databases.rs`) escribe cada lote ODBC al Parquet temporal en cuanto llega (`read_cursor_to_parquet` → `ImportParquetWriter`), sin tener la tabla en memoria; los lotes se juntan en grupos de `parquet_row_group_rows`, y solo `ImportParquetWriter::finish` hace `persist` y borra las importaciones anteriores. Topes: 5.000.000 de filas, 2.000 columnas (antes de reservar búferes) y 100.000 filas de catálogo (AUD-012, AUD-037). El catálogo y las filas se leen en ancho (`TextColumn::<u16>`): con `TablesRow` (SQL_C_CHAR) el controlador entrega la página de códigos de Windows y los nombres con `ñ` se perdían (AUD-024). Las celdas se decodifican con `get(row)` y `decode_wide_cell`, no con `TextColumnView::iter()`, que hace `expect` ante un sustituto UTF-16 suelto (SQL Server lo admite en `nvarchar`): el valor pasa a U+FFFD y la columna va en `replacedColumns` (AUD-104). `inspect_destination` sigue con `TablesRow` porque los destinos de Entregar solo admiten nombres ASCII.

CSV y otros formatos delimitados se conservan físicamente como texto para no inventar un esquema. El perfil puede detectar semántica numérica segura sin convertir identificadores con ceros iniciales o enteros que perderían precisión. Parquet conserva su esquema nativo compatible.

### Revisión

- esquema, dimensiones y vista previa paginada;
- nulos, completitud y cardinalidad;
- duplicados adicionales;
- métricas de texto y sugerencias conservadoras de tipos;
- mínimo, máximo, media, desviación muestral, cuartiles, mediana y outliers IQR para números compatibles;
- resumen acotado de grupos por columnas categóricas no sensibles, con top 8 y “Resto”, sin categorías raras;
- caché del perfil durante la sesión hasta que el dataset cambia.
- copia de trabajo del perfil (Parquet de un CSV grande, REN-14): guarda el `DuckDbFileFormat` con que se leyó (delimitador y decisión de encabezado), y `cached_profile_snapshot(source, format)` solo la devuelve para ese mismo formato. Es el único sitio que decide si la copia vale para quien la pide; el formato se toma siempre de `current_duckdb_file_source(dataset)`, nunca de la extensión del archivo, porque un CSV sin encabezado tiene nombres `column_N` (AUD-022, 2026-11-08).
- quien quiera leer esa copia en lugar del CSV usa `reusable_profile_copy(source, format)` y guarda el `WorkingCopyHold` que acompaña a la ruta mientras lee: si otro perfil sustituye la copia en la caché, el archivo sigue vivo hasta que se suelta (AUD-034, 2026-11-08). Las exportaciones source-backed pasan todas por `export_read_of(source)` (`export_io.rs`, AUD-109), y las correcciones seguras, Gráficos y la versión de partida del historial llaman directamente a `reusable_profile_copy` (AUD-110, 2026-11-11): ninguna ruta debe volver a filtrar por `Delimited` o por encabezado.
- etapa a disco de Limpiar: las columnas candidatas se comprueban en una sola lectura (`check_candidate_columns`); una columna solo se da por decidida cuando queda rechazada, porque una válida puede fallar en el último bloque, así que la lectura solo se corta antes de tiempo si todas se rechazan (AUD-036, 2026-11-08). El SQL de la etapa recorta los textos como `str::trim` de Rust (`trimmed_text_sql`, con `[\s\x0B\x{85}\p{Z}]`), porque `\s` de RE2 es solo ASCII y la ruta en memoria recorta todo el espacio Unicode (AUD-018). La etapa solo publica versión si tipó, fechó o rellenó algo (AUD-016), y un fallo de DuckDB por espacio o memoria llega a la interfaz en lugar de caer en silencio a la ruta en memoria; antes de escribir se exige libre el origen × 3 (AUD-019, 2026-11-11).

### Preparación

- eliminación de duplicados;
- normalización determinista de encabezados;
- recorte y normalización de texto;
- correcciones recomendadas agrupadas; su propuesta de un clic solo rellena huecos de hasta el 5 % en columnas numéricas o categóricas cortas, nunca identificadores, datos personales, fechas ni texto libre, llega desmarcada y envía a Rust la lista exacta de columnas (`imputeColumns`); al marcarla, `preview_safe_corrections` ejecuta la misma cadena sobre una copia (con `fixEncoding`, también los acentos; sin publicar ni tomar la generación de Limpiar, para no cancelar una aplicación en curso) y la propuesta muestra el valor y las celdas exactas por columna, así que lo anunciado coincide con lo aplicado aunque «Quitar duplicados» elimine filas con huecos; también propone, marcada, tipar como número las columnas de texto 100 % numéricas que no son claves ni datos personales (`castColumns`), y Rust solo las convierte si ningún valor se pierde (sin inválidos ni códigos con ceros a la izquierda); un plan que tipa o rellena no usa el atajo source-backed de DuckDB, que no sabe hacerlo; el perfil anota en `dateOrder` si todos los valores de una columna de texto son fechas en un mismo orden (`iso`, `dmy`, `mdy`) o en los dos (`ambiguous`), con años de dos cifras según la regla de Excel (00–29 es 20xx), y la propuesta ofrece «Convertir N columnas a fecha» (`dateColumns`), marcada si el orden es conocido y con una sola pregunta para las ambiguas; Rust solo convierte si ningún valor se pierde, a fecha o a fecha con hora; «Recortar espacios» solo aparece si el perfil cuenta celdas con espacios sobrantes (`untrimmedCount`) y dice cuántas; las lecturas por DuckDB (vista previa, entrega ODBC, Excel y script SQL de archivos grandes) escriben fechas como `2010-12-01` y marcas de tiempo como `2010-12-01 08:26:00`;
- el perfil lleva la versión de sus reglas (`rulesVersion`, `PROFILE_RULES_VERSION` en `dataset.rs`): al abrir un proyecto, uno con otra versión se descarta y la interfaz lo calcula de nuevo; hay que subirla cuando el perfil aprenda a detectar algo que la propuesta ofrece;
- números escritos para leerse (`written_numbers.rs`): el perfil, el plan en memoria y la etapa en disco leen moneda, miles, coma decimal, porcentaje (÷ 100) y negativos contables con el mismo módulo, y decide la columna entera: sin un valor que aclare «1,234», con dos monedas, con porcentajes mezclados con cifras o con un código, se queda como texto; el perfil lo anota en `writtenNumber`, sin cambiar `suggestedType`. Las columnas sin textos van en `castColumns`; las que tienen hasta un 10 % se proponen desmarcadas y van en `nullifyColumns`, que deja esos textos como nulos. Los huecos de una columna así no se rellenan en el mismo plan, porque DuckDB no sabe calcular su mediana en disco. `date_inference.rs` lee además el mes en letra, en español e inglés;
- importe calculado (`line_amount.rs`): cantidad × precio, después de convertir y rellenar, con el mismo código en memoria y por bloques en disco; `proposalModel.ts` decide por el nombre si se ofrece y si viene marcado. `duplicate_examples.rs` lee filas repetidas solo al abrir «Ver»;
- tareas reutilizables: `usePrepareController` anota cada cambio con la versión del historial que produjo (`appliedSteps.ts`), así que lo deshecho no se guarda; `TaskCleaning` lleva cambios aceptados con sus columnas, rechazados, orden de fechas y si la receta fue primero, nunca `SafeCorrectionOptions`, porque `mergeValues` contiene valores. Con otro archivo la propuesta se calcula de nuevo y `savedProposalSelection` solo la marca. Limpieza y receta se aplican con un clic pero son dos versiones del historial, que «Deshacer» del resultado revierte juntas. El informe (`SavedReport` en `App`) se comprueba en Entregar con `get_report_preview`, no al aplicar la tarea: sus columnas pueden no existir hasta limpiar;
- cambios que van antes del plan (`FIRST_CHANGES` en `proposalModel.ts`: totales, acentos rotos, columnas vacías): cada uno usa su comando y crea su versión del historial, y el resultado los deshace juntos (`resultVersions`). Van fuera de `apply_safe_corrections` porque cambian qué columnas y filas ve el plan. La vista previa los simula con `fixEncoding` y `removeTotals`. `total_rows.rs` solo busca en memoria: un archivo leído desde disco no los propone. Una tarea quita columnas vacías solo si son las mismas que quitó: la vacía de este mes puede venir llena al siguiente (2026-12-30);
- el archivo comparado se lee con los tipos de los datos activos (`comparison_types.rs`), columna entera o nada, y también con sus nombres normalizados y su orden. La copia original `compared.parquet` se conserva junto a la igualada `matched-N.parquet`, porque tras «Deshacer» los datos vuelven a ser texto y hay que igualar otra vez desde el original. `PendingComparison::file_size_bytes` es el tamaño de esa copia, no el del archivo elegido (`use_copy`): con el del CSV, combinar fallaba siempre y ninguna prueba lo veía porque todas usaban Parquet (2026-12-30);
- las filas de total del archivo comparado se dejan fuera (`without_totals`) solo si todas suman exactamente y los datos activos no tienen ninguna; por eso `MatchedCopy::row_count`, y no el conteo del archivo leído, es el que guarda `PendingComparison`. Una dudosa se queda y la enseña Limpiar. El resultado de unir, añadir o resolver vuelve a memoria si los datos estaban en ella y pesa hasta 128 MiB (`keep_combined_in_memory`): leído de disco, el perfil no busca totales ni hay vista previa (2027-01-01).
- unión de valores escritos de otra forma (`value_variants.rs`): el perfil agrupa en `valueVariants` los valores de una columna de texto que solo se distinguen por mayúsculas, tildes o espacios («ñ» es otra letra), con los mismos recuentos exactos en memoria y en disco; la propuesta llega desmarcada y envía a Rust la lista exacta de reemplazos (`mergeValues`), que se aplica después de recortar y antes de quitar duplicados;
- renombres, casts estrictos y parseo de fechas;
- hasta tres filtros AND y una columna calculada;
- buscar/reemplazar literal y selección/reordenamiento de columnas;
- división y combinación de columnas;
- tratamiento IQR por límite o eliminación;
- imputación IQR reversible por mediana, con preservación de tipos numéricos y `_cambios`;
- imputación categórica explícita de nulos textuales como `Desconocido`, sin tocar números ni `_cambios`;
- protección confirmable de valores no nulos en columnas personales detectadas mediante `[REDACTED]`, conservando columnas, números, nulos e `_cambios` y con reversión desde el historial;
- agrupación con agregaciones tipadas;
- consulta SQL local de solo lectura con motor Polars predeterminado o DuckDB opcional sobre snapshots Parquet temporales; ambos conservan filtros, agregaciones por bloques, `GROUP BY` compuesto de hasta ocho columnas y `JOIN` de hasta ocho pares de claves, con conteo exacto, paginación, orden estable, claves nulas, límites de cardinalidad y esquema de claves coalescidas;
- `ORDER BY` solo lo ejecuta DuckDB: `query_dataset` envía allí la consulta aunque se haya elegido Polars, que no ordena por bloques (2026-12-30). DuckDB no distingue «total» de «Total» y leía la primera por las dos: `ensure_told_apart` rechaza esa consulta antes de ejecutarla, y el motor Polars, que sí las distingue, la resuelve si los datos caben en memoria (2027-01-01);
- comparación completa de filas y por claves con índices temporales particionados, conflictos paginados y consolidación de nuevas claves sin retener mapas globales de firmas en memoria;
- normalización de correos, teléfonos y direcciones;
- extracciones textuales Unicode;
- recetas JSON versión 1 guardables y cargables;
- historial multinivel Deshacer/Rehacer.
- ejecución Polars lazy para renombres, casts, filtros, búsqueda/reemplazo
  literal, selección, unión y división de columnas, columnas calculadas
  numéricas compatibles, partes temporales lazy sin filtros previos y como claves
  de agrupación, resúmenes
  agrupados incluso con filtros previos (la búsqueda y reemplazo literal o regex
  segura se
  aplica antes dentro del plan y el preflight proyecta solo las columnas
  necesarias), normalizaciones de contactos y extracciones textuales incluso
  antes de resumir grupos; las columnas calculadas numéricas y concatenadas
  también pueden alimentar sus claves y fuentes de agregación; las columnas
  derivadas por split y merge también pueden alimentar la agrupación, con
  preflight posterior a las etapas estructurales; las operaciones restantes
  usan fallback eager atómico. Las recetas pueden combinar parseos de fecha con
  conversiones en columnas distintas y ejecutar split y merge juntos si ninguna
  etapa descarta una fuente todavía necesaria.

Las recetas se validan y ejecutan en orden determinista. Una entrada inválida, pérdida de precisión, división por cero o conflicto entre pasos revierte el lote completo.

### Entrega

- exportación atómica a CSV, JSON, Parquet, SQL, Excel y SQLite, con neutralización de fórmulas de texto en CSV (sin tocar números completos); el XLSX sustituye por `U+FFFD` los caracteres prohibidos en XML 1.0 y rechaza más de 1.048.575 filas de datos o celdas de más de 32.767 caracteres, e informa cuántas celdas cambió (`replacedControlCellCount`); Entregar avisa de esos límites antes de exportar con la fila y la longitud máxima del perfil, bloquea Excel y ofrece CSV; el bundle ZIP auditable añade `recipe.json` validada cuando existe un borrador y la referencia/hash correspondiente en `manifest.json`;
- «Script T-SQL» es un solo lote, sin `GO`, y SQL Server acepta como mucho 65.536 × el paquete de red (256 MB con el de 4 KB, en UTF-16). Entregar estima el tamaño (`estimateTsqlScriptBytes` en `deliveryModel.ts`) y, a partir de 100 MiB, avisa y ofrece el paquete BULK INSERT. Decisión del 2026-11-06 (AUD-014): no se parte el script con `GO`, porque habría que repetir `XACT_ABORT` y las variables en cada lote, y el paquete ya existe para las cargas grandes;
- el formato por defecto es «CSV para Excel» (`csv_excel`): «;», coma decimal y BOM, tanto en memoria como por DuckDB (`csv_export_projection`). El actualizador solo entra en el paquete si se compila con `COLUMNIA_UPDATER_ENDPOINT` (`VITE_UPDATER` en `vite.config.ts`), porque sin él nunca aparece y ocupa sitio en el presupuesto de peso (2026-12-30);
- el informe de Power BI da un periodo por completo aunque le falten unos días al final o al principio (`is_whole`: 3 en un mes, 5 en un trimestre, 7 en un año), así que los fines de semana no quitan el último mes de la comparación. Los meses sin filas no se rellenan en la vista previa, porque Power BI tampoco los pinta (2026-12-30);
- contratos de hasta 16 reglas base y avanzadas: `allowed_values`, `regex`, `dtype`,
  unicidad compuesta, comparación, referencias, monotonía, agregados, drift,
  fechas, condiciones, esquema y conteo de filas;
- tolerancias por cantidad y/o porcentaje, resultados con conteos y confirmación
  explícita para exportar sin reglas;
- importación de reglas en el formato del nombre anterior del proyecto (retirado en
  0.114.0) y guardado como `columnia-quality-rules` v1, con diálogos nativos y rutas
  privadas en Rust.
- las exportaciones `source_backed` reciben el formato de lectura de `current_duckdb_file_source(dataset)`, igual que el perfil: rehacerlo desde la extensión toma la primera fila de un CSV sin encabezado como nombres (AUD-108, 2026-11-09). El snapshot de privacidad también lo recibe y lee el esquema con o sin encabezado según ese formato (AUD-112, 2026-11-09).

## Invariantes de seguridad y privacidad

No rompas estas reglas sin una decisión explícita documentada:

- El procesamiento de datasets ocurre localmente.
- React no recibe rutas de archivos ni autoridad general sobre el filesystem.
- Los diálogos nativos y las operaciones de archivos viven en Rust.
- Toda ruta de lectura elegida se canonicaliza, debe resolver a un archivo regular y rechaza enlaces simbólicos. Para escrituras se canonicaliza la carpeta, se exige un nombre de archivo y se rechazan destinos existentes, incluso enlaces colgantes, que no sean archivos regulares.
- La ventana principal conserva permisos mínimos; no habilites filesystem, shell, HTTP u opener por comodidad.
- La CSP de producción no permite CDN, navegación remota, objetos, frames ni conexiones web externas.
- Los errores y contratos de calidad no deben filtrar muestras de datos.
- Un fallo o cancelación de exportación no debe destruir un archivo previo.
- Una transformación compuesta debe ser atómica.
- No añadas CI, GitHub Actions, telemetría o servicios de pago como requisito sin revertir expresamente las decisiones vigentes.
- Una conexión ODBC (Cargar y Entregar) viaja por IPC como campos (`DatabaseConnection` en `remote_databases.rs`), y Rust es el único que arma la cadena tras validar cada campo. Decisión del 2026-11-06 (AUD-002): no se vuelve a aceptar una cadena libre ni un DSN desde la interfaz, porque un valor con llaves podía añadir o repetir atributos y hacer que la confirmación nativa mostrara un servidor distinto del usado. `remote_target_identity` sale de esos mismos pares, así que cambiar su orden o su escapado deja de reconocer las entregas ya registradas en `remote-deliveries.json`.
- Los campos de conexión que la confirmación nativa muestra (controlador, servidor, puerto, base y usuario) rechazan, además de los caracteres de control, los de formato bidireccional, porque podían invertir lo que se lee en el diálogo (AUD-100, 2026-11-10). La contraseña no se filtra porque ningún diálogo la enseña. Conectar sin cifrado es una casilla explícita de la interfaz, no un bloqueo de Rust (AUD-008): el diálogo de importación repite el aviso de `transport_encryption_issue`. Con PostgreSQL y MySQL esa casilla da cifrado oportunista (`prefer`/`PREFERRED`), que alguien en la red puede degradar; la casilla y el aviso lo dicen desde la tanda 10 (AUD-115, 2026-11-11).
- «Solo leerá» es lo que hace Columnia al importar, no una garantía del servidor. La importación de SQL Server añade `ApplicationIntent=ReadOnly` (`ConnectionPurpose::Import`), pero un servidor sin grupo de disponibilidad lo ignora, y PostgreSQL y MySQL no tienen equivalente. La garantía es el permiso del usuario, y el diálogo nativo lo recomienda. El atributo va solo en la cadena de importación: la de entrega y `remote_target_identity` no lo llevan (AUD-003).
- DuckDB no instala ni carga extensiones: `configure_duckdb_resources_with_limits` lo apaga para toda la base (el ajuste es de la base, así que lo heredan las conexiones `open_from_raw` que la comparten), y la consola además lo bloquea con `lock_configuration`. Solo están `json` y `parquet`, compiladas dentro; ICU no, así que el SQL que arma Rust no usa `timezone()`, `AT TIME ZONE` ni otras funciones de ICU (el UTC sale de `make_timestamp(epoch_us(..))`; como `epoch_us` da NULL con ±infinity, esos valores se escriben aparte con `isinf`) (AUD-005).

La canonicalización cubre todos los puntos actuales de entrada por diálogo para datasets, recetas y exportaciones, con pruebas de segmentos `..`, directorios, symlinks en Unix y reparse points válidos o colgantes en Windows. La prueba Windows se omite limpiamente si el sistema no concede permiso para crear symlinks. Rust limita los payloads semánticos de receta a 4.096 caracteres por campo y 65.536 acumulados; las reglas de calidad conservan el máximo de 16 y admiten hasta 256 caracteres por columna y 2.048 acumulados. Estos presupuestos se aplican antes de validar/exportar o aplicar/guardar, pero no sustituyen un límite de memoria del transporte IPC.

Falsos positivos verificados en la auditoría del 2026-11-05 (no se vuelven a
reportar salvo que el código cambie):

- El script en línea de `index.html` no necesita un hash escrito en
  `tauri.conf.json`: `tauri-codegen` añade el `sha256` de cada script en línea a
  `script-src` al compilar, salvo con `dangerousDisableAssetCspModification`.
- El SQL de DuckDB que arma Rust escapa literales y rutas (comilla duplicada) e
  identificadores (`quote_identifier`); salvo la consola, endurecida con
  `restrict_external_access`, ninguna conexión recibe SQL escrito por la
  persona.
- La protección de datos personales (`mask` o `hash`) se aplica antes de
  escribir el script T-SQL y el paquete BULK INSERT, tanto con el dataset en
  disco como en memoria. Por eso la actualización por clave rechaza, antes del
  selector, una clave que `privacy_signal` protege (`id` o `codigo` incluidas):
  llegaría con otros valores y no encontraría sus filas (AUD-021).

## Desarrollo y validación

### Arranque local

```powershell
npm install
npm run tauri dev
```

`npm run dev` abre solamente el frontend Vite. En ese modo la interfaz muestra que el motor Rust no está conectado; los casos de uso de datos requieren Tauri.

Para ejecutar el E2E reproducible del shell web (sin IPC nativo) instala una vez el navegador y ejecuta:

```powershell
npm run test:e2e:install
npm run test:e2e
```

Playwright construye y sirve un preview Vite local en `http://127.0.0.1:4173` (en Windows usa el canal Edge instalado y en otros sistemas el Chromium de Playwright); las trazas, capturas y vídeos de fallos se guardan en directorios ignorados por Git. Esta cobertura no sustituye todavía el E2E de la ventana Tauri ni los flujos que dependen de comandos Rust.

### Gates locales

```powershell
.\tools\check-governance.ps1
.\tools\check.ps1 -Profile Fast
.\tools\check.ps1 -Profile Full
.\tools\check.ps1 -Profile Release
.\tools\check.ps1 -Profile Package
npm run smoke:desktop -- -TimeoutSeconds 120
npm run smoke:cli
npm run smoke:installer
npm run smoke:cdp
npm run smoke:roundtrip
npm run updater:key:check
npm run updater:verify-published -- --manifest-url <https-url> --output-dir <evidence-dir> --target windows-x86_64 --expected-version <version>
npm run perf:summary
npm run perf:benchmark
npm run accessibility:visual
npm run accessibility:check
npm run docs:check
npm run accessibility:release
npm run accessibility:release:check
npm run perf:check
npm run verify:experience
npm run verify:tier
```

| Perfil | Incluye |
| --- | --- |
| Fast | `cargo fmt --check`, `cargo check`, `bun lint`, `bun test`, `bun check`, build de Vite y presupuesto frontend |
| Full | Fast + Clippy con warnings como errores + pruebas Rust de biblioteca |
| Release | Full + SBOM CycloneDX reproducible + build Tauri optimizado sin bundle |
| Package | Release + instalador NSIS por usuario en Windows + inventario diferencial con tamaño y SHA-256 + smoke del instalador NSIS |

Después de generar evidencia, `npm run accessibility:check` valida el contrato
visual versionado y el SHA-256 de cada captura. `npm run perf:check` compara la
última evidencia CDP, el benchmark y el reporte Package contra los presupuestos
versionados. `npm run verify:experience` ejecuta ambos gates juntos; requiere
que esas evidencias ya existan y no abre la aplicación ni conserva datos.

La evidencia de producto de I8 usa un flujo separado para que el contrato visual
también se pruebe contra el ejecutable Tauri optimizado: `npm run
accessibility:release` compila sin bundle, captura desktop, móvil, escala 125% y
`forced-colors` mediante CDP de loopback y deja únicamente artefactos sanitizados
en `.local/validation/release-evidence/`. `npm run
accessibility:release:check` compara el resultado con
`fixtures/accessibility/release-evidence-baseline-v1.json`; una actualización
intencional exige inspección y el comando explícito
`npm run accessibility:release:update-baseline`. El baseline no sustituye la
auditoría manual con lector de pantalla ni la validación de hardware real.

Cada ejecución escribe un reporte JSON en `.local/validation/` con perfil, estado, tiempos, commit, rama, indicador de árbol sucio, sistema operativo, arquitectura y versiones de PowerShell, Node, npm, Rust y Cargo. También registra SHA-256 de `package-lock.json` y `src-tauri/Cargo.lock`, sin incluir rutas absolutas ni contenido; un lockfile ausente queda marcado como `unavailable`. El directorio es local y está ignorado por Git. Usa `-ReportPath <ruta>` para elegir otro destino; las rutas relativas se resuelven desde la raíz del proyecto. El reporte también se intenta escribir si falla una etapa, conservando el último resultado y su error. Todos los perfiles registran métricas raw/gzip del frontend; Release añade el SBOM y Package añade únicamente instaladores producidos o actualizados en esa ejecución.

`check-governance.ps1` comprueba la licencia MIT, el ADR de contratos, las
políticas de ramas/commits, el inventario de dependencias incluido en
`AUDITORIA.md` y el manifest de fixtures sintéticas. Estos contratos son
independientes de la cobertura manual de accesibilidad, los benchmarks grandes y
la automatización Win32 pendientes en fases posteriores.

`npm run smoke:installer` ejecuta el instalador NSIS real como usuario sin
privilegios en una ruta temporal con espacios y Unicode. Mide instalación y
primera apertura, comprueba que la segunda invocación respete la instancia única,
desinstala, verifica que los datos de usuario sobrevivan y elimina únicamente
su sentinel temporal. Este smoke no sustituye una VM Windows limpia ni el
ejercicio de actualización contra un canal publicado.

Para probar además un upgrade local entre dos versiones, se puede pasar un
artefacto NSIS anterior explícito: `powershell -File
tools/smoke-installed-artifact.ps1 -InstallerPath
src-tauri/target/release/bundle/nsis/Columnia_0.57.0_x64-setup.exe
-PreviousInstallerPath <artefacto-anterior>`. El escenario instala la versión
anterior, instala la objetivo en la misma ruta, comprueba la versión del
ejecutable y verifica que el sentinel de datos sobreviva al upgrade y a la
desinstalación. No se ejecuta automáticamente en `Package` porque requiere
proporcionar un artefacto histórico compatible.

El presupuesto actual admite por archivo hasta 512 KiB raw/160 KiB gzip para JavaScript y 128 KiB raw/40 KiB gzip para CSS; el total JS+CSS no puede superar 896 KiB raw/240 KiB gzip (subió de 832 KiB el 2026-10-07, al aplicar la revisión: las acciones masivas de conflictos y las reglas sugeridas lo llevaron a 854.205 bytes raw y 217.048 gzip; antes había subido de 800 KiB el 2026-10-01 por decisión explícita, para «Personalizar» en Explorar). El límite raw subió de 768 KiB el 2026-09-23 por decisión explícita: el Tier 10 llevó el total a 788.352 bytes raw (194.082 gzip) y el margen previo era de 824 bytes; el gzip, que es lo que mide el coste real, sigue en el 81 % de su límite. El total verificado el 2026-09-23 antes de ese cambio fue 785.993 bytes raw y 193.427 gzip.

`npm run perf:benchmark` usa tres iteraciones sostenidas de transformaciones
CSV/Parquet y después mide `project-save`, `project-inspect`, `project-export`,
`project-list` y `project-delete` sobre un almacén temporal. Después actualiza dos
veces el mismo ID, inspecciona la reapertura durable y vuelve a exportar. La receta
cambia `amount` a `total`; las reglas, el perfil cacheado, el historial y el cleanup
se verifican antes de eliminar el almacén. El gate también limita la duración de
transformaciones, guardado, inspección y exportación. El resumen nunca conserva el
ID del proyecto, filas, rutas ni contenido de los archivos.

Para medir el camino interactivo que no cubre el benchmark de la CLI (cargar,
perfil, correcciones recomendadas, snapshot del historial, deshacer y exportar),
existe una sonda opt-in que solo imprime duraciones:

```powershell
$env:COLUMNIA_TEST_HARNESS_MANIFEST = "1"
$env:COLUMNIA_PROBE_ROWS = "300000"
cargo test --release --lib perf_probe -- --ignored --nocapture
```

Todas las variables de entorno que leen el código y las herramientas están en
[docs/reference/environment-variables.md](docs/reference/environment-variables.md).

El perfil `dev` compila optimizado (`opt-level = 2` para las dependencias de
terceros y `1` para Columnia): Polars, DuckDB y el perfilado propio sin optimizar
hacían que `npm run tauri dev` y las pruebas Rust no representaran el uso real.

La app tiene tres pasos (Cargar, Limpiar, Entregar); «Datos y análisis»,
«Gráficos», la consulta SQL y las herramientas de limpieza se abren desde «Más»
(`MORE_GROUPS` en `src/App.tsx`, `src/components/MoreMenu.tsx`). Las fases
internas y las guardadas en un proyecto siguen siendo `load`, `review`,
`prepare`, `explore` y `deliver`; `src/features/workspaces/workspaceModel.ts`
dice a qué paso pertenece cada una y cuál se abre al recuperar un proyecto.

Las pruebas frontend verifican además que `package-lock.json` refleje exactamente la versión y las dependencias raíz de `package.json`, y que el paquete local de `Cargo.lock` coincida con `Cargo.toml`. No requieren red ni reescriben lockfiles.

Los gates estáticos verifican que la CSP de producción permanezca local, que desarrollo solo añada el servidor loopback configurado y que la ventana `main` conserve exclusivamente `core:default`, sin permisos de filesystem, shell, HTTP u opener.

Los gates de supply chain rechazan paquetes npm sin SRI fuerte o fuera del registro oficial, crates sin checksum o fuera de crates.io, fuentes Git e identidades contradictorias. Release genera el SBOM sin red, timestamps, UUID, rutas locales ni URLs de descarga.

Al subir dependencias: `vitest` y `@vitest/coverage-v8` comparten versión exacta (una es dependencia par de la otra), así que `npm update` sin nombres no las sube y hay que nombrar las dos; `THIRD_PARTY_NOTICES.md` se regenera con `tools/generate-third-party-notices.ps1` y `notices:check` exige su texto exacto; y `docs:check` compara el recuento de dependencias del lockfile que cita `AUDITORIA.md` (fila de `npm audit`), que hay que actualizar a mano si el lockfile gana o pierde paquetes. `docs:check` compara también la ficha de versiones de Cargo de `AUDITORIA.md` con `Cargo.toml` (AUD-114 tuvo que cambiar la de `rusqlite`). `cargo update` sin versión lleva `duckdb` a la rama 1.20, otro motor: se fija con `-p duckdb --precise 1.10506.1` hasta probarla aparte. Tauri y `@tauri-apps/api` deben compartir versión menor, y `webview2-com`, la que usa `wry`. Desde AUD-099 (2026-11-11) el generador ordena las filas con `[string]::CompareOrdinal` (ecosistema, nombre, versión y fuente, las versiones como texto), igual en Windows PowerShell 5.1 y en 7, y `src/supply-chain.test.ts` exige ese orden: subir un paquete solo cambia sus filas. `Sort-Object` sobre `[ordered]@{}` no ordenaba por clave.

Los umbrales de cobertura de Rust por módulo están versionados en `fixtures/coverage/rust-coverage-thresholds.json` (`.gitignore` solo ignora `/coverage/` en la raíz, que es donde escribe Vitest); un módulo nuevo sin umbral hace fallar el paso de cobertura de Full.

`bun test` solo busca pruebas en `src/` (`root` en `bunfig.toml`); Vitest, que solo mide la cobertura, recoge cualquier `*.spec.ts` fuera de `e2e/`: una prueba de Playwright guardada en otro sitio hace fallar `test:coverage` al cargarla.

Herramientas de Bun (2026-12-27): `bun test`, `bun lint` y `bun check` sustituyen a Vitest, oxlint y `tsc`; npm sigue instalando, porque el SBOM, los avisos y `npm audit` leen `package-lock.json`. Los scripts `check`, `lint` y `fmt` llevan `--no-script`: sin él, `bun lint` volvería a ejecutar el script. `bunfig.toml` no tiene clave para el tope por prueba (ignora `timeout` sin avisar). Las pruebas de `tools/` siguen en `node --test`: con Bun tardan lo mismo. `src/test/setup.ts` da una vuelta más a `setImmediate` tras cada `findBy` o `waitFor`: sin ella, con la máquina cargada, una prueba podía mirar la pantalla antes de que React terminara sus efectos. Un botón con `aria-disabled` ignora el clic: en `App.test.tsx`, el archivo se elige con `chooseFile`, que espera a que esté activo.

Dos trampas de dependencias en la importación ODBC. En odbc-api 29.1.0, `TextColumnView::<u16>::iter()` hace `expect` y entra en pánico con UTF-16 inválido (un sustituto suelto, que SQL Server admite en `nvarchar`); `get(row)` devuelve `&[u16]` sin pánico (AUD-104 sigue abierta para las filas). En polars 0.55.2, `BatchedWriter::write_batch` escribe un grupo de filas por chunk e ignora `with_row_group_size`, así que hay que juntar y hacer `rechunk` antes de escribir. El bucle de la importación (`stream_batches_to_parquet`: tope de filas, fila extra, recorte y cancelación por lote) no depende del driver y se prueba con lotes de texto; el lector ODBC solo lo alimenta. Las pruebas externas (`--ignored`) se miden contra una base de pruebas propia: las de importación solo leen, y las de entrega T-SQL (`dataset/sqlserver_export_tests.rs`, con `COLUMNIA_ODBC_SQLSERVER`) crean, rellenan y borran su tabla; con `Trusted_Connection` SQL Server lee el CSV del `BULK INSERT` con el permiso del usuario, y `COLUMNIA_BULK_DIR` cambia la carpeta si el servidor no puede leer la temporal; `COLUMNIA_ODBC_IMPORT_ROWS` por encima de 25 lee solo el pie del Parquet para que el pico de memoria sea el de la importación.

Las ramas específicas de symlinks/reparse points dependen de la plataforma; en Windows se prueban con una unión de directorio, que no requiere privilegios.

Errores que cambian lo que hace la interfaz: los errores del IPC son texto, así que se reconocen **una sola vez** en `toBridgeError` (`src/bridge/errors.ts`, PROD-08) por una constante espejo de Rust: cancelación, codificación heredada y, desde AUD-030, el commit remoto incierto (`UNCERTAIN_COMMIT_MESSAGE`, con una prueba que lee la constante de `remote_databases.rs`). Los componentes deciden por el código o por un campo con tipo (`exportState.uncertain`, `databaseTargetIssue().field`, `invalidQualityRuleIndex`), nunca por `includes` o `startsWith` sobre un mensaje. En Rust, el error de memoria de DuckDB solo lo clasifica `is_duckdb_out_of_memory` (`duckdb_query.rs`), con una prueba que lo provoca con `memory_limit='1MB'`; `diagnostics.rs` (`fallback_error_kind`) sigue clasificando por texto para el diagnóstico. DuckDB borra la marca de interrupción al empezar cada sentencia, así que los vigilantes de cancelación repiten `interrupt()` cada 10 ms hasta que la operación termina (AUD-032); una sola interrupción se perdía en ~1 de cada 13 cancelaciones inmediatas. Si el conteo de distintos cae al respaldo por memoria, la conexión nativa deja de informar: el avance sale de `FallbackProgress` (columnas terminadas) y `NativeProgress::fraction` nunca devuelve menos de lo ya mostrado (AUD-107). `NativeDuckDb` es `Sync` solo para `progress` e `interrupt`; `execute` lo llama un único hilo (AUD-033).

Lectura y escritura de copias (tanda 14, 2026-11-11): las copias de trabajo que escribe DuckDB usan `PARQUET_COPY_OPTIONS` (`ROW_GROUP_SIZE 65536`, `duckdb_query.rs`), igual al bloque del perfil y múltiplo del de 16.384 de la vista; las de Polars usan `parquet_row_group_rows` (AUD-037). Una copia nueva debe usar una de las dos (AUD-043). El paquete BULK INSERT ya no fija `threads = 1`: el orden de las filas lo conserva `preserve_insertion_order`, y desde 128 MiB el CSV va al ZIP sin comprimir (`BULK_CSV_STORED_THRESHOLD_BYTES`; si se prefiere un ZIP pequeño, se sube el umbral) (AUD-041). Las páginas de conflictos leen las filas comparadas en tramos de hasta 1.024 filas (`COMPARED_RUN_MAX_ROWS`), no de un bloque entero, para no tener decenas de bloques en memoria (AUD-038). Límite aceptado: una página con filas comparadas dispersas tarda más que una con filas contiguas (0,75 s frente a 0,05 s con 3 M × 40), porque cada fila dispersa descomprime su grupo; igualarlas exigiría un mapa de grupos en el índice de conflictos, y se decidió que no compensa. El paquete BULK se queda con el umbral `Stored` de 128 MiB: lo que se nota al usarlo es el tiempo, y el ZIP se descomprime de todos modos para dárselo al servidor. **Trampa:** el repositorio guarda LF (`.gitattributes`) y algunas herramientas de edición dejan el archivo entero en CRLF; `src/ipc-contract.test.ts` lee los enums de Rust con una expresión que no quita los comentarios terminados en `\r` y falla con «no se pudo leer (Rust)». Antes de dar por buena una tarea, comprobar que los archivos tocados no tienen `\r\n`.

## Riesgos y deuda técnica visibles

1. **Motor monolítico**: `dataset.rs` concentra casi todo el dominio. Un cambio puede afectar carga, receta, historial y exportación; usa CodeGraph y ejecuta pruebas Rust completas.
2. **Editor de recetas amplio**: las cinco fases viven en módulos feature y el estado de «Datos y análisis» y Entregar está en `useReviewController` y `useDeliveryController` (T10-23 y T10-24). `App.tsx` conserva la carga, la navegación y la coordinación entre fases. `TransformRecipeEditor.tsx` reúne muchos subdominios de receta. Cualquier división futura debe preservar el orden, dependencias y confirmaciones destructivas.
3. **Contratos duplicados con gate**: Rust y TypeScript todavía declaran contratos por separado, pero las estructuras compartidas del inventario tienen comparación automática de campos y tipos. Al añadir una estructura compartida nueva, debe incorporarse explícitamente a las listas del gate IPC.
4. **Memoria**: los datasets no tienen un tope fijo de tamaño. Polars materializa el dataset y algunas operaciones crean candidatos completos, por lo que la capacidad efectiva depende de la RAM, el espacio disponible y los demás recursos del equipo.
5. **Consumo de disco durable**: cada proyecto puede conservar generaciones e historial Parquet de hasta 12 revisiones/1 GiB; los límites por proyecto no forman un presupuesto global para todos los proyectos.
6. **Cobertura de plataforma**: arranque y empaquetado están verificados en Windows; macOS y Linux aún requieren validación local real.
7. **Sin CI por política**: la calidad depende de ejecutar y registrar correctamente los gates locales.
8. **Gates de publicación condicionados**: cobertura por capa, primer render,
   `SkipPackage`, zoom 125% y evidencia release ya tienen contratos ejecutables;
   la evidencia release aún exige un commit limpio y la revisión legal final.
9. **Rendimiento con alcance acotado**: el benchmark durable de 100 MiB y tres
    ciclos WebView2 cumplen sus presupuestos actuales, pero la capacidad global
    para datasets mayores y la interacción nativa requieren validación adicional.
    Medido el 2026-10-01 con un CSV real de 486 MiB (368 428 filas, texto libre
    largo) en la app de desarrollo: cargar y analizar 10,9 s, aplicar la
    propuesta 6,5 s. El perfil y la limpieza no interpretan valores de más de
    64 bytes (`SHORT_VALUE_BYTES`): no pueden ser marcador, número ni fecha.
10. **Persistencia recuperable en evolución**: los reintentos de inicialización y
    la reconciliación de generaciones ya están implementados; deben conservarse
    las pruebas de fallo y el margen de seguridad al ampliar el esquema.
11. **Distribución no promovible aún**: Package, notices, updater firmado y el
    orquestador local existen; instalación en VM, canal, rotación de clave y
    decisiones legales siguen abiertos.
12. **Estado envenenable** (2026-09-23, mitigado en T10-15): los mutex de estado
    se toman con `lock_recovering()` (`crash_report.rs`), que recupera el último
    valor publicado tras un pánico, y un hook escribe en `crash-reports/` un
    informe mínimo (versión, fecha, `crate-versión/ruta:línea` sin carpetas del usuario; nunca el mensaje). Decisión:
    se prefiere recuperar el último estado publicado a bloquear la sesión, porque
    las operaciones publican de forma atómica; la alternativa descartada era
    invalidar el dataset activo y perder el trabajo en memoria.

## Cómo trabajar en este repositorio

1. Comprueba `git status` y conserva cambios ajenos.
2. Si existe `.codegraph/`, usa primero `codegraph explore "<pregunta o símbolos>"` para localizar código, llamadas y radio de impacto.
3. Si tienes skills locales en `.agents/skills/`, lee la pertinente antes de aplicarla.
4. Traza el cambio desde `App.tsx` hacia `bridge.ts`, `lib.rs` y `dataset.rs` cuando cruce IPC.
5. Mantén las rutas y datos sensibles exclusivamente en Rust.
6. Añade o actualiza pruebas en la capa donde vive el comportamiento.
7. Ejecuta al menos el perfil Fast; usa Full para cambios Rust o de contratos y Release para trabajo de distribución.
8. Actualiza este archivo si el cambio altera arquitectura, contratos, comandos, límites, invariantes o forma de validar.

Accesibilidad, decisiones de la tanda 6 de la auditoría (2026-11-09):
- un botón que tiene el foco y lanza una operación larga no se desactiva con `disabled` (el foco caería a `body`): usa `aria-disabled` e ignora el clic, y al terminar el foco pasa al resultado si seguía en el botón (`DatabaseImportPanel.tsx`, AUD-046). La regla de botones desactivados de `shell.css` cubre los dos casos.
- todas las barras laterales son oscuras: su `--focus-ring` (#efba70) se define una vez en la regla base `.app-sidebar` de `workflow-styles.css`. `tools/contrast-table.mjs` mide la barra con esa regla más el bloque del tema; un par dentro de un bloque `:root[...]` compararía colores que no se pintan juntos (AUD-045).
- un botón bloqueado que tiene que explicar por qué (Exportar en Entregar) usa `aria-disabled`, `aria-describedby` hacia un `role="status"` siempre montado que solo cambia de texto, y un `onClick` que ignora el clic. Una regla `:hover:not(:disabled)` de botón debe excluir también `[aria-disabled="true"]`; las pruebas comprueban `aria-disabled`, porque `toBeEnabled()` pasa siempre con él (AUD-049, 2026-11-11).
- los formularios de conexión tienen un único `role="status"` con el motivo y lo enlazan desde el campo que falta; `aria-invalid` solo tras tocar el formulario. La marca «(obligatorio)» es CSS con texto alternativo vacío, para no cambiar el nombre accesible. Con varias regiones `status` en pantalla, las pruebas de Entregar usan `getStateStatus()` (AUD-050).
- la cabecera de columna se nombra con nombre y tipo (lo que el lector repite en cada celda) y describe su perfil con `aria-describedby` (AUD-051, AUD-052).
- **Trampas de las pruebas:** `tsconfig.app.json` (el de la build y de Playwright) es más estricto que `tsconfig.json` con los índices de arrays; y si Vitest (`test:coverage`) falla en todos los archivos con «reading 'config'», es la letra de unidad de la consola Bash: ejecutarlo desde PowerShell (2026-11-11).

Interfaz y proyectos, decisiones de la tanda 17 de la auditoría (2026-11-11):
- **catálogo de proyectos v17** (aprobado por el usuario): `import_origin_json` guarda el `ImportOrigin` de una importación desde base de datos que fue parcial (`moreRowsAvailable`) o recortó o sustituyó textos. Cada campo del workspace tiene su columna en `projects`, no hay un JSON genérico: un campo nuevo pide columna, migración idempotente (`pragma_table_info` antes del `ALTER TABLE`, como UX-09), renumerar los parámetros de los tres SQL de guardado, restauración e inserción, y ampliar `every_intermediate_catalog_version_migrates_and_still_opens`. Un origen dañado se descarta al leer sin impedir abrir el proyecto. El origen se borra al cargar otro dataset y al unir, consolidar o resolver conflictos; los cambios de Limpiar lo conservan (AUD-061).
- **catálogo de proyectos v18** (2026-12-30): `explore_layout_json` guarda la medida y los gráficos elegidos en Gráficos, `applied_steps_json` los pasos de Limpiar (`AppliedStep`, ligados al `id` de cada versión del historial) y `report_design_json` el informe, para que una tarea guardada tras reabrir el proyecto repita lo mismo. Uno dañado se descarta al leer. El motor sigue rechazando una columna que no ofrece: es `ExplorePhase` quien, con una elección heredada, pide el panel automático y conserva lo que aún se puede dibujar (`offeredLayout`).
- los bloqueos de «Exportar» salen de `exportBlockers()` y el `aria-disabled` se deriva de esa lista: un bloqueo nuevo se añade ahí, con su frase. El botón de Power BI sigue con su propia condición, que es un subconjunto (AUD-060).
- `#busy-reason` es el único motivo de «ocupado» (`src/busyReasons.ts`, derivado de las mismas banderas que `data-busy-reasons`). No lleva `role="status"`: cambia con cada carga de página y cada guardado automático, y se anunciaría sin parar; solo se usa como destino de `aria-describedby` (AUD-059).
- `--topbar-height` lo publica `useTopbarHeight()` con `ResizeObserver` (88 px de reserva). Lo que se coloque bajo la barra pegajosa usa la variable, no un número fijo (AUD-058).
- las etiquetas de las etapas no se parten (`overflow-wrap: normal`); por debajo de 400 px encogen la letra. Con un nombre de etapa nuevo más largo, comprobar 320 px (AUD-055).
- presupuesto del bundle sin comprimir subido de 896 a 928 KiB por decisión del dueño (la tanda medía 920.940 bytes; comprimido 234.189 de 240 KiB, sin cambio). Antes de otro aumento, AUD-079 revisa qué pesa en `index-*.js`.
- **Trampa de las pruebas:** el Playwright local va en en-US, así que los números salen con «,» de miles; las aserciones de cifras deben aceptar los dos separadores (2026-11-11).

Interfaz y bundle, decisiones de la tanda 18 de la auditoría (2026-11-12):
- los paneles flotantes de la barra lateral siguen siendo `<details>` y se cierran con `useDismissablePanel` (Esc y clic fuera); se descartó pasarlos a `ModalDialog`. El bloqueo del scroll con el panel abierto es intencionado (AUD-063).
- `LoadRuntimeState` no tiene un estado nuevo para el motor en error: es `unavailable` con `error`; «desde la aplicación de escritorio» solo sale con `browser` (AUD-066).
- en compacto, el ✓ es una marca de esquina con `position: absolute`, para no añadir anchura a 320 px; el estado lo anuncia `aria-description` (AUD-065).
- `vite build` escribe `.local/validation/frontend-build-target.json` y `check-bundle.mjs budget` lo lee para avisar del target; el aviso no cambia el veredicto. Un build exploratorio con otro `--outDir` sobrescribe la marca: recompilar antes de medir (AUD-079).
- peso de `index-*.js` (medido con sourcemap el 2026-11-12, aproximado): `react-dom` 207 kB de 429 kB; lo reducible es código propio cargado de entrada (AUD-116).

Interfaz, decisiones de la tanda 19 de la auditoría (2026-11-12):
- un control bloqueado por «ocupado» enlaza el motivo con `busyDescribedBy(busy, ...ids)` (`src/busyReasons.ts`), no con un texto propio. Solo el botón principal de cada grupo pasa a `aria-disabled` con guardia en el manejador; los campos y los secundarios siguen con `disabled`. Un botón nuevo con `aria-disabled` necesita su regla de estilo: las de `shell.css` cubren `.primary-action`, `.secondary-action`, la paginación y el historial, y `styles.css` los de la lista de proyectos (AUD-059).
- los «Aplicar» de la propuesta de Limpiar no pueden pasar a `aria-disabled` sin tocar `.prepare-proposal__primary:is(:not(:disabled), [data-waiting])` de `workflow-styles.css`, que decide cuál es la acción primaria del pie (AUD-059, abierta).
- la cabecera de columna reserva la altura del perfil con `min-height` en `.col-profile` (barra, histograma y tres líneas) y un esqueleto sin animación; un bloque más alto que eso (varias señales en una columna estrecha) todavía crece al llegar; el dueño aceptó ese residuo de 9 px antes que cabeceras 16 px más altas (AUD-068).
- cada cifra de Gráficos es una tarjeta con su propio borde (AUD-071);
- qué se puede medir lo decide el nombre y los valores (`number_kind`, `by_importance` y `natural_order` en `power_bi_report.rs`), igual para Gráficos y el informe: las etiquetas y los códigos de pocos valores son categorías, y los niveles (edad, precio unitario, nota) solo se promedian; un nombre desconocido conserva la suma;
- la revisión de lo que se mide (`data_checks.rs`) lee todas las filas y solo avisa si el cambio llega al 0,5 % de la cifra; busca valores a más de 5 veces el percentil 99 (hasta una fila de cada mil), ceros en el 20 % o más de un promedio, códigos de «sin dato» en un extremo, negativos en una suma y un importe que depende solo de un identificador que se repite (hasta 5 millones de filas). Gráficos la pide sin filtros; el informe, para todas sus medidas;
- la medida de Gráficos (`metric` en `ExploreLayout`) usa `ReportMetric`, el tipo del informe de Power BI, y se propone y se compara entre periodos con su mismo código (`proposed_metric`, `metric_changes`), para que los dos enseñen las mismas cifras.
- **Trampa de las pruebas:** para ver en Playwright un estado «análisis en curso», envolver `__TAURI_INTERNALS__.invoke` en un `addInitScript` posterior al del mock y retener `get_dataset_profile` con una promesa que la prueba suelta.

Interfaz, bundle y bases de datos, decisiones de la tanda 20 de la auditoría (2026-11-12):
- `deliveryModel.ts` está dividido para que `App.tsx` no lo arrastre al arranque: `deliverySignals.ts` (datos personales, límites de Excel, reglas sugeridas; lo importa App), `deliveryContract.ts` (contrato y estado de exportación; lo importa `useDeliveryController`) y el resto. Un import nuevo de `deliveryModel` desde App o desde un controlador que App use lo devuelve entero a `index-*.js` (AUD-116).
- `DatabaseImportPanel` y `ProjectsPanel` son `lazy` (`src/features/load/secondaryPanels.ts`) y se precargan al pasar el ratón o enfocar su tarjeta y en reposo; `ReusableTaskPanel`, `ResourceMonitor` y `UpdatePanel` no, porque se montan siempre. Tras un cierre inesperado, «Proyecto» se abre al arrancar y puede verse el hueco de 260 px un instante (AUD-116).
- el estado de «Guardar proyecto» nunca lleva el motivo de la espera en el texto visible («· en espera»), para no cambiar la altura de la barra; va en `title` y en `#busy-reason` (AUD-117).
- un botón que también cancela su operación (comparación de «Datos y análisis») o que decide la acción primaria del pie (propuesta de Limpiar) usa `aria-disabled` con guardia en el manejador; las reglas que miraban `:disabled` deben mirar también `[aria-disabled="true"]` (AUD-059).
- el controlador ODBC «SQL Server» de Windows (`sqlsrv32`) no se ofrece ni se acepta: no admite `TrustServerCertificate` ni el cifrado obligatorio. «SQL Server Native Client» sí (AUD-101).

Pruebas, decisiones de la tanda 21 de la auditoría (2026-11-12):
- ninguna prueba lleva espera fija ni tope propio: `testTimeout` global de 15 s y `asyncUtilTimeout` de 5 s, los dos en `src/test/setup.ts`. Un temporizador de producción se atraviesa con `vi.useFakeTimers({ shouldAdvanceTime: true })` y `vi.advanceTimersByTimeAsync` dentro de `act`, restaurando en `afterEach` (AUD-082).
- en Playwright, una medida que depende de un repintado espera dos `requestAnimationFrame` (`settleFrames` en `e2e/theme-contrast.spec.ts`); una que depende de una transición de color se reintenta con `expect(async () => …).toPass()`. **Trampa:** tras `emulateMedia({ forcedColors })`, `matchMedia` ya dice `active` mientras el botón sigue a media transición de color (AUD-082).
- el simulador E2E corre dentro de la página: sus respuestas solo quedan tipadas si se construyen en `fixtures()` (lado Node) con los tipos de `src/bridge` (AUD-081).
- `insert_profile_snapshot` y `find_profile_snapshot` reciben la lista: la caché global de pruebas sigue en 64 porque la comparten pruebas en paralelo, y la expulsión se prueba con una lista propia de capacidad 1 (AUD-080).
- un enum nuevo del IPC se inscribe en dos listas de `src/ipc-contract.test.ts`: `SHARED_ENUMS` y la de `normalizeRustFieldType`; una estructura, en `sharedStructures` de `tools/check-ipc-inventory.mjs`, y el JSON se regenera con `--write` (AUD-113).
Redacción y pruebas, decisiones de la tanda 22 de la auditoría (2026-11-12):
- vocabulario de la ausencia: «marcador «sin dato»» es el texto que significa ausencia y «nulo» la celda sin valor; «texto vacío» es la cadena sin caracteres. «Valores sin dato» (métrica que suma nulos y marcadores) y «valor ausente» (nombre accesible del ∅) se conservan a propósito. Definido en `docs/reference/glosario.md` (AUD-084).
- «Gráficos» es solo el nombre de la vista; la consulta se llama «Consulta SQL» en todas partes (AUD-085).
- la ayuda de un campo de conexión va en un párrafo `.connection-form__hint` bajo el campo, con `aria-describedby`, no en `placeholder`: una frase no cabe (350 px en un hueco de 332 px) y desaparece al escribir. El `placeholder` queda para ejemplos cortos («localhost», «5432»). `.connection-form__field` lleva `align-content: start` para que dos campos de una fila no se estiren distinto cuando solo uno tiene ayuda (AUD-086).
- el resumen legal dice «conexión que solo lee», no «de solo lectura»: es lo que hace Columnia, no una garantía del servidor (`THREAT_MODEL.md`) (AUD-087).
- en el hilo del conteo de distintos, cualquier paso previo que falle con la bandera de cancelación puesta devuelve `OPERATION_CANCELLED_MESSAGE` (`distinct_count_preparation_error`): la interrupción puede caer en un `SET` y DuckDB la devuelve como «INTERRUPT Error» (AUD-118).
- `check.ps1` pasa a `bun test` `--reporter=junit` y, si el paso falla, resume las pruebas fallidas en `failedTests`; el informe se borra si el paso pasa. Los pasos de Rust solo guardan el código de salida. El reporte lleva rutas absolutas del equipo: no compartirlo sin mirarlo (AUD-082).
- las tareas `AUD-NNN` cerradas viven en `HISTORICO.md` (solo se añade); al cerrar una se mueve entera allí con su *Cierre* y una línea en el *Registro*.

Redacción y documentación, decisiones de la tanda 23 de la auditoría (2026-11-12):
- los mensajes de `remote_databases.rs` que llegan a la persona dicen «bloque de filas» y «consulta»; «lote» y «sentencia» quedan para comentarios y nombres internos (AUD-119).
- la importación no rechaza una conexión sin cifrar: avisa en el diálogo nativo (AUD-008). `THREAT_MODEL.md` lo dice así; el texto que proponía AUD-090 era anterior a ese cierre y no se usó.
- **Trampa:** en este equipo `cargo test --lib` termina con `STATUS_ENTRYPOINT_NOT_FOUND` (0xc0000139) sin `COLUMNIA_TEST_HARNESS_MANIFEST=1` (ver `CONTRIBUTING.md`); un subagente lo dio por fallo del entorno. Los tipos se comprueban con `npm run check`.
- commits: local en `master`, uno por tanda, sin subir.

Redacción y documentación, decisiones de la tanda 24 de la auditoría (2026-11-12):
- la celda nula se pinta «∅ nulo» (`MissingValue`, compartido por Cargar, «Datos y análisis» y Limpiar) y las conversiones dicen «quedará nula». Se conservan a propósito «filas vacías», «columnas vacías», «texto vacío», la columna «Vacíos» de la tabla de texto de «Datos y análisis» (cuenta también cadenas en blanco) y la etiqueta de tipo «Vacío» de `src/format.ts` para una columna sin ningún valor (AUD-121).
- las ayudas de la CLI son `const &str` sin origen común con el parser: la lista de `--format` se repite en `GENERAL_HELP`, `TRANSFORM_HELP`, `PROJECT_EXPORT_HELP`, el mensaje de error de `parse_format` y `docs/reference/cli.md`, y la prueba `help_and_docs_list_the_formats_the_parser_accepts` falla si alguna se queda atrás. Un formato nuevo se añade en los cinco sitios (AUD-095).
- con las tandas 24 y 25 la revisión del 2026-11-05 queda aplicada entera: 121 tareas cerradas en `HISTORICO.md` y ninguna abierta.
- al cerrarla, el ROADMAP se archivó en `docs/archive/2026-11/` y el vigente conserva el resumen y el índice de la revisión (lo lee el validador de la auditoría), sin las secciones «Tier» vacías.
- el aviso de la clave de «Actualizar por clave» sale del perfil (`keyColumnWarnings` en `deliverySignals.ts`): los nulos se saben por columna; los repetidos, solo con una clave de una columna (`rowCount - nullCount - uniqueCount`). Con clave compuesta no se afirma nada, y sin perfil no hay aviso; nunca bloquea, porque el script ya se detiene solo (AUD-098).
- **Trampa:** la suite completa a la vez que `cargo test` puede dar un tiempo de espera suelto en `src/App.test.tsx`; pasa al repetirlo sin carga.

Interfaz, decisiones de la tanda 7 de la auditoría (2026-11-09):
- las celdas de las tablas de datos pasan por `renderCellValue`: un texto de más de 36 caracteres va en `span.cell-clip` (tope de 36ch en el elemento interior, porque `max-width` en un `td` no limita una tabla con `table-layout: auto`), con `title` y expansión al recibir el foco (AUD-056).
- en Limpiar, el resultado del último cambio se muestra dos veces: en el historial (`role="status"`, el que se anuncia) y en la línea fija `ChangeResultLine` arriba de las herramientas (sin región viva, para no anunciarlo dos veces). Las pruebas que buscan el mensaje deben acotarse a una de las dos (AUD-057).

## Protocolo para mantener vivo `CONTEXTO.md`

Actualiza el documento en el mismo cambio cuando ocurra cualquiera de estos eventos:

- se agrega, elimina o renombra un comando Tauri;
- cambia un formato, límite, operación, regla de calidad o garantía de atomicidad;
- se incorpora una dependencia arquitectónica;
- cambia la persistencia, seguridad, permisos, CSP, red o manejo de rutas;
- cambia la forma oficial de ejecutar, probar, empaquetar o publicar;
- se toma una decisión duradera que condicionará trabajo futuro.

Al actualizarlo:

1. Verifica primero el comportamiento en código y pruebas.
2. Describe cómo es el sistema, no cómo llegó a serlo: sin registro de sesiones,
   cifras de pruebas ni estados de tareas. Lo entregado va en `CHANGELOG.md` y lo
   pendiente en `ROADMAP.md`.
3. Registra una decisión duradera con una frase concreta junto a la sección que
   afecta, y enlaza el commit o ADR cuando exista.

## Documentos relacionados

- [AUDITORIA.md](AUDITORIA.md): ficha de dependencias y controles verificados por los gates.
- [README.md](README.md): visión funcional y uso actual.
- [THREAT_MODEL.md](THREAT_MODEL.md): fronteras de confianza, amenazas, controles y riesgos residuales.
- [ROADMAP.md](ROADMAP.md): pendientes vigentes y criterio de salida de V1.
- [HISTORICO.md](HISTORICO.md): tareas `AUD-NNN` cerradas de la revisión del 2026-11-05.
- [CHANGELOG.md](CHANGELOG.md): lo entregado, versión a versión.
- [docs/archive/2026-09/](docs/archive/2026-09/CONTEXTO.md): este documento, el roadmap y las auditorías hasta el Tier 10, sin cambios.
- [CONTRIBUTING.md](CONTRIBUTING.md): ramas, commits y revisión local.
- [docs/README.md](docs/README.md): ADRs, gobierno, dependencias y fixtures.
- [LICENSE](LICENSE): licencia MIT del proyecto.
- [package.json](package.json): scripts y dependencias frontend.
- [src-tauri/Cargo.toml](src-tauri/Cargo.toml): dependencias del motor nativo.
- [src-tauri/tauri.conf.json](src-tauri/tauri.conf.json): configuración de escritorio y CSP.
