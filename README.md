<div align="center">
  <img src="app-icon.svg" width="88" alt="Logotipo de Columnia">
  <h1>Columnia</h1>
  <p><strong>Convierte archivos desordenados en datasets confiables, sin sacar los datos de tu equipo salvo que tú los envíes a una base de datos.</strong></p>
  <p>Una estación de trabajo local para revisar, limpiar, transformar, validar y exportar datos.</p>

  ![Versión](https://img.shields.io/badge/versión-1.26.0-176d62?style=flat-square)
  ![Plataforma](https://img.shields.io/badge/plataforma-Windows%20x64-0078D4?style=flat-square&logo=windows11&logoColor=white)
  ![Privacidad](https://img.shields.io/badge/privacidad-local--first-143239?style=flat-square)
  [![Licencia MIT](https://img.shields.io/badge/licencia-MIT-f2c94c?style=flat-square)](LICENSE)
</div>

> **Estado:** aplicación local de uso personal, con compilación y pruebas automatizadas verificadas en Windows x64. La beta con participantes, la prueba con lector de pantalla y la distribución están aparcadas (ver [`ROADMAP.md`](ROADMAP.md)). macOS/Linux no están validados. El [repositorio](https://github.com/BernieJimenez/Columnia) publica solo el código fuente: no hay instaladores oficiales ni updater.

## Qué hace Columnia

- Abre CSV, TSV, JSON, Parquet, Excel y ODS desde tu equipo, o trae una tabla o vista de SQL Server, PostgreSQL o MySQL, en solo lectura (Columnia solo consulta; para asegurarlo, usa un usuario con permiso de lectura).
- Detecta nulos, duplicados, tipos incompatibles y otras señales de calidad.
- Aplica correcciones y transformaciones reversibles.
- Permite explorar los datos con SQL local mediante Polars o DuckDB.
- Valida contratos de calidad antes de exportar una copia: a un archivo, a Power BI, a SQL Server (por conexión, script T-SQL o paquete BULK INSERT) o a otra base de datos.
- Guarda proyectos locales para continuar el trabajo después.

## Recorrido visual

Columnia tiene tres pasos: Cargar, Limpiar y Entregar. Lo demás se abre desde «Más».

### 1. Cargar

Elige un archivo o arrástralo a la ventana. Si no hay dudas sobre cómo leerlo, se abre solo.

![Paso Cargar, con el botón «Elegir archivo»](docs/images/gallery/01-cargar.png)

### 2. Limpiar

Columnia dice qué hay por corregir; tú decides qué aplicar, y siempre se puede deshacer.

![Paso Limpiar, con la lista de cambios propuestos](docs/images/gallery/02-limpiar.png)

### 3. Entregar

Elige destino y formato y guarda una copia; el original no se modifica.

![Paso Entregar, con destino, formato y calidad](docs/images/gallery/03-entregar.png)

### En «Más»: datos, gráficos y consulta SQL

![Tabla paginada con el resumen de cada columna](docs/images/gallery/05-vista-previa.png)

![Gráficos con indicadores, barras e histograma](docs/images/gallery/04-graficos.png)

![Consulta SQL de solo lectura y sus resultados dentro de Columnia](docs/images/gallery/06-sql-local.png)

Las capturas usan datos sintéticos y no contienen información personal ni datos de producción.

## Privacidad por diseño

Columnia funciona localmente: no requiere cuenta, inicio de sesión, telemetría ni sincronización remota. La interfaz está construida con **React y TypeScript**; el shell nativo usa **Tauri 2** y el motor de datos usa **Rust, Polars y DuckDB**.

Consulta el [modelo de amenazas](THREAT_MODEL.md), la [privacidad de red](docs/reference/network-privacy.md) y la [política de seguridad](SECURITY.md) para conocer los controles técnicos.

## Compatibilidad

| Elemento | Estado |
| --- | --- |
| Windows 11 x64 | Validado: es donde se compila y se prueba. |
| Windows 10 x64 | Debería funcionar con WebView2 instalado; sin validar. |
| Windows ARM64, macOS y Linux | Sin validar. |
| Microsoft Edge WebView2 | Necesario. Windows 11 lo incluye; en Windows 10 se instala «WebView2 Runtime». |
| Memoria | Depende del archivo: Columnia estima la RAM antes de cargar y lee por bloques los CSV, TSV, TXT, JSON, Parquet y Excel (.xlsx, .xlsb) de 512 MiB o más. |

## Ejecutar desde el código fuente

Requisitos: Node.js `>=24.14.0 <25`, npm `>=11.10.1 <12`, Bun `>=1.5.0 <2`, Rust `1.98.1` (lo instala `rustup` al leer `rust-toolchain.toml`), las Build Tools de Visual Studio 2022 con la carga «Desarrollo para el escritorio con C++» y WebView2 (ya incluido en Windows 11).

```bash
npm install
npm run tauri dev
```

### Reconstruir en una máquina nueva

1. Instala Git, Node.js 24 (incluye npm 11), [rustup](https://rustup.rs) y las
   Build Tools de Visual Studio 2022 con la carga «Desarrollo para el escritorio
   con C++». En Windows 10, instala también WebView2 Runtime.
2. Instala Bun con `npm install -g bun@1.5.0`: ejecuta las pruebas, el lint y la
   comprobación de tipos.
3. Clona el repositorio y ejecuta `npm install`. Al compilar, rustup instala
   solo la versión de Rust de `rust-toolchain.toml`.
4. Ejecuta `npm run tauri dev` para abrir la aplicación.
5. Para llevarte tus proyectos, copia la carpeta de datos como explica
   [Respaldar y restaurar proyectos](docs/how-to/respaldar-proyectos.md).

La clave privada del updater no está en el repositorio: hoy no se publican
instaladores ni actualizaciones. Si algún día se distribuye, guárdala fuera del
equipo de trabajo (por ejemplo, en un gestor de contraseñas) con su
contraseña; sin ella no se pueden firmar actualizaciones para las
instalaciones existentes (ver [publicar un release](docs/how-to/publish-release.md)).

Para validar el proyecto:

```bash
npm run check
npm run lint
npm test
npm run build
npm run docs:check
npm run legal:check
```

Validación local completa: `.\tools\check.ps1 -Profile Fast`; para cambios en Rust, `-Profile Full` y `cargo test --manifest-path src-tauri/Cargo.toml --lib`. El detalle está en [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Documentación

- [Primer dataset: tutorial paso a paso](docs/tutorials/first-dataset.md)
- [Usar Columnia de principio a fin](docs/how-to/usar-columnia.md), con problemas frecuentes
- [Respaldar y restaurar proyectos](docs/how-to/respaldar-proyectos.md)
- [Glosario](docs/reference/glosario.md)
- [Documentación completa](docs/README.md)
- [Sistema de diseño y contrato de interfaz](DESIGN.md)
- [Alcance de V1](docs/reference/v1-scope.md)
- [Arquitectura local-first](docs/explanation/local-first-architecture.md)
- [Referencia de la CLI](docs/reference/cli.md)
- [Decisión legal de publicación](docs/reference/legal-distribution-review.md)

Aparcado (uso personal): [guía de la sesión beta con participantes](docs/how-to/run-beta-validation.md).

## Contribuir

Columnia es un proyecto personal de su autor: se aceptan reportes de errores en los formularios del [repositorio](https://github.com/BernieJimenez/Columnia), no se aceptan pull requests externos y las vulnerabilidades se reportan por el canal privado de [SECURITY.md](SECURITY.md). Los detalles están en [CONTRIBUTING.md](CONTRIBUTING.md); no incluyas datasets, rutas locales, credenciales ni información personal en un reporte.

## Licencia

Código fuente disponible bajo la [Licencia MIT](LICENSE). Las dependencias de terceros conservan sus propias licencias; consulta [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
