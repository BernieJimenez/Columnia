# Diseño de Columnia

Esta guía documenta el lenguaje visual que ya existe en la aplicación: sirve
para que cambios y contribuciones nuevas conserven la misma jerarquía, claridad
y accesibilidad. El shell actual (barra lateral flotante, barra
superior con el dataset y trabajo a todo el ancho) es del 2026-10-30 y su
acabado actual, inspirado en macOS, del 2026-12-25; sus
estilos viven en `src/shell.css`.

## Personalidad

Columnia es una estación de trabajo local para datos: sobria, precisa y calmada.
La interfaz prioriza orientación, estado y acción. Evita decoración que compita
con tablas, formularios o evidencia de calidad.

## Jerarquía del shell

```text
Producto
└── Espacio de trabajo
    └── Etapa o herramienta actual
        └── Estado del dataset
            └── Acción principal
```

- La marca orienta, pero no domina el trabajo.
- El logo es una tabla con su columna central en ámbar, igual en el icono del
  sistema y en la barra lateral. El icono sale de `app-icon.svg` con
  `npx tauri icon app-icon.svg`; en la barra lateral las celdas usan `--accent`.
- El espacio responde “¿en qué área estoy?”.
- La etapa responde “¿qué estoy haciendo ahora y qué sigue?”.
- Cada vista de contenido tiene una sola acción primaria visible.
- Estado del runtime, dataset, preferencias y asuntos legales son contexto
  secundario y no compiten con la etapa.

```text
┌──────────────┬──────────────────────────────────────────────┐
│ Columnia     │ archivo · filas · columnas · tamaño   estado │  barra superior
│ ✓ Cargar     ├──────────────────────────────────────────────┤
│ ▌2 Limpiar   │ Título, sin párrafo debajo                   │
│  3 Entregar  │ Una propuesta y una acción principal         │
│ ──────────── │                                              │
│ Preferencias │                                              │
│ Licencia     │                                              │
└──────────────┴──────────────────────────────────────────────┘
```

- Todo lo que los tres pasos no necesitan vive en «Más» (`MoreMenu.tsx`), en la
  barra superior: Datos y análisis, Gráficos, Consulta SQL (panel lateral modal,
  `ModalDialog` con `variant="drawer"`) y las herramientas de Limpiar, que se
  abren de una en una. Una función nueva entra ahí, no en la pantalla del paso.
- «Diseñar el informe» solo aparece en Entregar con el destino Power BI. Es el
  único diálogo a pantalla completa (`variant="fullscreen"`): controles a la
  izquierda y la página del informe a escala a la derecha; por debajo de 860 px,
  una sola columna con los gráficos uno debajo de otro.
  Cada variante es una tarjeta con la miniatura de su página, sin descripción a
  la vista. A 1280 × 800 todos los controles caben sin desplazarse; los avisos
  sobre columnas van bajo la página, no entre los controles. Mientras no hay
  página, un marco con su misma forma dice por qué.
  La página es siempre clara, como en Power BI. Tiene cuatro paletas (verde,
  azul, grafito y cálida), que se eligen en la cabecera y salen todas de
  `PALETTES`, en `power_bi_report.rs`; la vista previa las recibe de ahí.
  Una paleta nueva pasa antes por una comprobación de contraste y daltonismo
  entre colores vecinos.
  El título y los gráficos se cambian pulsándolos: las opciones se abren al
  lado, sin tapar el gráfico, y Escape solo cierra esas opciones. El panel de
  la izquierda ofrece lo mismo. El lápiz sale al señalar una tarjeta; el del
  título está siempre a la vista.
  Una cifra se compara con el periodo anterior solo si los dos están completos,
  y dice cuáles son («nov 2025: +12 % vs oct»). Subir o bajar no lleva color:
  no siempre es bueno o malo.
  Un título dice qué se ve («Total por ciudad»), sin «Suma de», y el subtítulo
  dice cómo se calcula. El tiempo es un área desde cero; las categorías, barras
  con su valor, de claro a oscuro; un anillo solo si un total tiene de 3 a 6
  partes, nunca con un promedio.
  Si los promedios se separan menos de un 5 %, un gráfico no dice nada y cortar
  el eje mentiría: en «Resumen», cada categoría pasa a una tabla con todas las
  medidas (la primera, a un anillo de filas), el sitio grande enseña las filas de
  cada periodo y el promedio queda en una línea fina que dice «Casi igual».
  «(En blanco)» no es una categoría: esas filas quedan fuera y la segunda línea
  dice cuántas son. Un último mes a medias también se dice.
  Las tarjetas son blancas, con sombra y sin borde; la de la medida de la página
  va sobre el color de la paleta, y solo esa.
  «Resumen» enseña todo lo importante en una sola página: hasta cinco cifras
  arriba y dos filas de gráficos, con hasta cuatro categorías. Sus títulos van
  en una línea; debajo solo va lo que dicen los datos, nunca cómo se calcula. Hay
  como mucho un anillo. Si una columna no cabe, el diálogo la nombra.
  En los títulos de las cuatro variantes, los nombres de columna frecuentes en
  inglés salen en español y con tildes («region», «región»).
- La barra superior es la única que nombra el dataset activo; las etapas no
  repiten el archivo en su cabecera, salvo Cargar, donde es lo que se elige.
- Los estados de la barra superior (motor, guardado) son texto con un punto de
  color al lado; el punto nunca es la única señal y el texto nunca usa
  `--warning` como color, porque no llega a 4,5:1 en el tema claro.

## Color y superficies

Los tokens de `src/styles.css` son la fuente de verdad:

| Uso | Token principal |
| --- | --- |
| Fondo de aplicación | `--canvas` |
| Barra lateral flotante | `--sidebar-surface` y los tokens de `.app-sidebar` |
| Contenido | `--surface`, `--surface-subtle`, `--surface-raised` |
| Texto | `--text-primary`, `--text-secondary` |
| Separación | `--border-subtle` |
| Estado actual y acción | `--accent`, `--action-fill`, `--action-hover` |
| Teclado | `--focus-ring` |
| Estados | `--success`, `--warning`, `--danger`, `--info` |

No se crean colores por funcionalidad ni por espacio de trabajo. El acento se
reserva para selección actual, foco y acción principal. El color nunca es la
única señal de estado.

### Barra lateral

La barra flota sobre el fondo, con las esquinas a 20 px y un borde fino. Es
clara en los temas claros y oscura en el oscuro. `.app-sidebar` define sus
propios tokens, que el resto de la aplicación no ve:

- La regla base de `src/workflow-styles.css` sirve al tema claro.
- `:root[data-resolved-theme="dark"] .app-sidebar` y los bloques
  `:root[data-theme="…"] .app-sidebar` de `src/styles.css` la cambian en
  Oscuro, Papel, Océano y Slate.
- El paso actual va relleno (`--action-top` a `--action-fill`, texto
  `--on-action`). Los pasos terminados llevan ✓.
- Con `forced-colors` la barra usa colores del sistema (`Canvas`, `CanvasText`,
  `Highlight`; `src/workflow-styles.css`, bloque `forced-colors`).

La tabla de contraste incluye, por tema, texto principal y secundario sobre la
barra y sobre sus paneles (`--surface` dentro de la barra), el
acento y el anillo de foco.

## Tipografía

- Títulos y rótulos de navegación: `--font-display`, actualmente Segoe UI Variable Display
  con fallbacks Aptos Display y Segoe UI.
- Cuerpo, formularios y tablas: `--font-body`, actualmente Aptos con fallbacks
  Segoe UI Variable Text y Segoe UI.
- El texto base es de 16 CSS px. Las notas, tablas, rótulos y metadatos usan
  una escala secundaria de 12 a 15 CSS px; ningún texto baja de 12 CSS px
  (ACC-04).
- Los eyebrow labels son secundarios; nunca sustituyen un encabezado claro.

## Componentes y superficies

- Usa layout, proximidad y encabezados antes de añadir contenedores.
- Una tarjeta solo se justifica cuando representa una unidad seleccionable,
  repetible o con estado propio.
- El área de trabajo es el lienzo (`--canvas`); cada unidad de trabajo es una
  tarjeta (`--surface`, `--radius-card`, `--shadow-card`) y nunca hay una
  tarjeta dentro de otra: los grupos de dentro usan `--surface-subtle` y
  `--radius-control`. La lista de tarjetas está en «Surfaces and controls» de
  `src/shell.css`; una pantalla nueva se añade ahí.
- Radios: botones en cápsula (`--radius-button`), `--radius-control` 10 px y
  `--radius-card` 16 px. Tres sombras (`--shadow-control`, `--shadow-card`,
  `--shadow-overlay`). Sin franjas laterales de color en avisos o tarjetas.
- El fondo (`body`) lleva dos luces suaves con el tono del tema; el velo de la
  barra superior repite el mismo fondo para que no se note el corte.
- Los iconos salen de una sola familia (`src/components/Icon.tsx`: 24 px, trazo
  de 1,75) y siempre acompañan a su texto; `.icon-tile` es su ficha teñida.
- Botones: uno relleno por vista (`.primary-action`), los demás elevados sobre
  blanco con un borde fino (`--hairline`) y las acciones menores como enlace.
  El borde fino no llega a 3:1 a propósito: el texto identifica el botón. Los
  campos sí conservan `--control-border`. Una sola regla de `src/shell.css` les
  da forma a todos y miden al menos 44 px de alto.
- El menú «Más» es translúcido y rellena la entrada señalada; con
  `prefers-reduced-transparency` es opaco.
- Cada tipo de cambio de la propuesta tiene su color (`.icon-tile[data-tone]`),
  siempre junto a su texto.
- Los botones primarios representan la siguiente acción segura; las acciones
  destructivas conservan texto explícito y confirmación.
- Los controles deshabilitados explican el requisito faltante de forma visible,
  no solo mediante tooltip. Un botón deshabilitado conserva
  su forma, apagado y sin sombra (`--disabled-surface`, `--disabled-text`).
- Una elección que cambia todo lo que sigue (de dónde vienen los datos en
  Cargar, a dónde va la copia en Entregar) se hace con tarjetas de opción
  (radio, icono y nombre) y debajo solo
  aparece lo de la opción elegida. Los formatos de esa opción van en un
  selector con la descripción del elegido debajo.
- Antes de una acción que saca datos del equipo, un resumen en pocas líneas
  (`.delivery-summary`) dice qué va a pasar junto al botón. En Entregar el
  resumen completo («Vas a exportar», `.delivery-summary-block`) va en flujo e
  incluye destino, servidor, base de datos y autenticación (nunca la
  contraseña), tabla y política. Justo debajo va `.delivery-commit` (el único
  botón de exportar y el motivo del bloqueo), también en flujo: nada queda
  fijo, así que no se puede exportar sin el resumen a la vista y ningún
  control con foco queda tapado (WCAG 2.4.11).
- Una acción destructiva lleva texto explícito, una confirmación propia ligada
  al objeto exacto («Entiendo que se borrará el contenido actual de <tabla>»)
  y un botón con verbo y objeto («Reemplazar <tabla> en <servidor>»). Una
  configuración guardada nunca reaplica «Reemplazar».
- El resultado de una acción larga (exportar, aplicar cambios) recibe el foco
  en su encabezado (`tabIndex=-1`) y se desplaza a la vista; se anuncia con una
  sola frase, no con una sección `aria-live` entera, y se presenta como una
  lista `dl` de pocas líneas, nunca como un mosaico de tarjetas de cifras.
  Mientras se muestra, el botón que lo produjo pasa a secundario.
- Un error de conexión, de campo o de análisis aparece cuando la persona
  intenta usar el formulario o la acción, no en un formulario sin tocar, y
  lleva dentro el botón que permite reintentar.
- Una conexión a SQL Server se pide con campos (servidor, base de datos,
  autenticación), no con una cadena ODBC: la interfaz manda campos y Rust arma la cadena; no hay cadena libre ni DSN.
  Al cambiar de motor en Cargar se conservan servidor, base de datos y usuario
  (y el puerto si no era el predeterminado); la contraseña no se traslada y una
  línea de estado lo dice. Los motivos de campo («Indica el servidor.») salen
  al salir del campo o cambiarlo, o cuando Entregar intenta usar la conexión;
  un formulario sin tocar solo muestra la guía general.
- Con el foco de teclado, el anillo `--focus-ring` rodea la opción
  entera (`:has(input:focus-visible)`), no solo el radio; en forced-colors es
  `Highlight`.
- Las etiquetas y leyendas de los diálogos van en escala secundaria (.875rem,
  peso 650, sin mayúsculas forzadas) para no pesar más que el contenido.
- Una lista de problemas se ordena por lo que le hace al análisis (altera
  resultados, afecta a coincidencias, solo formato, opcional) y cada elemento
  lo dice con texto; la forma del marcador repite el nivel, no lo sustituye.

## Densidad

- `html[data-density="compact"]` (preferencia en Apariencia, guardada en
  `columnia.density` y aplicada en `main.tsx` antes del primer pintado) reduce
  márgenes, celdas de tabla y tamaños de título. Nunca reduce objetivos
  táctiles por debajo de 44 CSS px ni texto por debajo de 12 CSS px.
- La densidad no se aplica desde el script en línea de `index.html`: su hash
  forma parte de la CSP.

## Tablas de datos

- Una tabla del dataset activo resume cada columna en su cabecera cuando el
  perfil de calidad está listo (`ColumnProfileHeader`, estilos en
  `src/data-views.css`): completitud, valores distintos, rango, mini
  distribución y señales de calidad. Las cifras son de todas las filas y la
  tabla lo dice encima.
- La barra de completitud y el histograma son `aria-hidden`: la línea de texto
  ya dice cada cifra y un texto oculto (`visually-hidden`) describe la forma
  («Distribución: de x a y, la mayoría entre a y b»). El nombre accesible de la
  cabecera sigue siendo nombre y tipo, corto, porque los lectores lo repiten en
  las celdas; el perfil entero es su descripción (`aria-describedby` hacia el
  bloque `.col-profile`, con un id por posición de columna), que se oye una vez
  al situarse en la cabecera. El relleno del histograma usa el acento al 80 %
  (3,3-3,6:1 sobre la cabecera en los temas claros, 5,7:1 en el oscuro).
- Un identificador (todos los valores distintos) no muestra histograma: siempre
  sería plano.
- Mientras el perfil llega, cada cabecera reserva su hueco con un esqueleto
  `aria-hidden` (`.col-profile--pending`, sin animación) y la nota de encima
  conserva su sitio invisible, para que la tabla no salte al llegar el perfil.

## Navegación y espacios de trabajo

La barra lateral muestra solo los tres pasos: Cargar → Limpiar → Entregar. El
paso actual añade una descripción corta y una marca de acento a la izquierda; un
paso terminado cambia el número por ✓ y se anuncia como «Completada» con
`aria-description`. Bajo 700 CSS px los números desaparecen y el ✓ queda como
marca en la esquina, también a 320 px. Las vistas de «Más» pertenecen a Limpiar:
ese paso sigue marcado y su pie solo ofrece «Volver a Limpiar». No hay botones
«Volver» entre pasos: para eso está la barra lateral. El motor solo se nombra a
la vista cuando algo va mal; «Motor local listo» se anuncia sin dibujarse.

Automatizar y Preparar para BI no aparecen hasta que tengan interfaz.

## Pantallas del flujo

**Cargar** (`src/features/load/LoadPhase.tsx`, `load.css`), «Abre tus datos»,
pregunta de dónde vienen con un selector de segmentos (radios, `.load-sources`): Archivo, Base de datos y
Proyecto guardado. Una opción solo aparece si su panel existe y, con una sola, no
se muestran. Los ejemplos van en un plegable «Datos de ejemplo».

Un archivo sin dudas se abre sin preguntar (`directLoadDecision` en
`loadModel.ts`) y Limpiar lo dice en una línea discreta (`DirectLoadNotice`) con
«Corregir la lectura», que se retira con el primer cambio. El diálogo se abre
solo si hay algo que decidir: varias hojas o una oculta, encabezados vacíos,
repetidos o que parecen un dato, fila de título, una sola columna, comas que pueden ser de miles o decimales,
texto mal decodificado, tipos que no convierten, esquema distinto del guardado o
un archivo que necesita aviso de recursos.

Debajo va lo de la opción elegida: para Archivo, la zona de selección
(`.load-brief`, con el botón «Elegir archivo», el aviso de que también se
puede arrastrar un archivo y los formatos admitidos) y, en un plegable
`.load-secondary`, los archivos recientes; «Elegir archivo» se abre también con
Ctrl+O (`aria-keyshortcuts`) mientras Archivo está activo, salvo con el foco en un
campo de texto o en un diálogo. `.load-brief` va centrada y lleva borde
`--control-border` discontinuo, el único de la app, aunque el archivo se puede soltar
en toda la ventana.
Con un dataset ya cargado, la cabecera lleva el nombre, sus cifras y a la derecha
la única acción primaria, «Continuar a Limpiar»; el pie de navegación no se
dibuja en Cargar para no repetirla. Debajo, un h3 «Cambiar de datos» precede a
las tarjetas y, con Archivo elegido, aparecen «Elegir otro archivo»
(secundaria) y la pista de arrastrar como texto plano. Los ejemplos se listan
como filas iguales a las de los recientes («Cargar el ejemplo …»). Los paneles
perezosos (Proyecto, Base de datos) muestran mientras cargan un texto
`role="status"` («Cargando proyectos guardados…»). «Reutilizar una
tarea» (`ReusableTaskPanel.tsx`) es otro plegable `.load-secondary` bajo la
opción elegida; sin tareas ni dataset no se dibuja. Borrar una
tarea se confirma en línea (`role="group"` etiquetado por la pregunta): el foco
va a «Conservar», Esc cancela y el foco vuelve a «Eliminar tarea». Los recientes solo recuerdan nombre y formato: cada uno ofrece
«Buscar en el equipo», que abre el selector, y nunca promete reabrir el archivo.
El error de elegir un archivo va junto al botón (dentro de `.load-brief`, o en
`.load-change` si ya hay dataset), dice el siguiente paso, se retira al cambiar
de fuente y recibe el foco solo si este estaba en el botón o en `<body>`. El
diálogo de revisión mide `min(960px, 100%)` y deja sus acciones fijas al pie
(`.sheet-dialog__actions--sticky`); dentro no hay una región viva dentro de
otra. Si las fechas están en «Sin definir» y una columna de texto tiene nombre
de fecha (`dateLikeTextColumns` en `loadModel.ts`), una nota avisa de que se
cargará como texto y dónde elegir su formato. Una tabla de base de datos se revisa por su nombre y su origen, no como
el archivo Parquet en que se guarda. Los avisos son bloques `.notice` encima de las tarjetas: motor
sin respuesta, cierre inesperado de la sesión anterior, informes de fallo y
catálogos apartados, estos tres con «Entendido». Las decisiones de importación
(hoja y encabezados, perfil guardado, coste estimado, esquema distinto) se
toman en un diálogo modal (`ModalDialog`) que no cambia el dataset hasta
confirmar.

**Limpiar** (`src/features/prepare/`, `prepare.css`), «Limpia tus datos», es la
pantalla donde se abre un archivo. Muestra una sola cosa: la propuesta
(`PrepareProposal.tsx`), «N cosas por corregir», una fila con casilla por cambio
y «Ver» para su explicación y su antes y después. Hay una acción primaria
(«Aplicar N cambios») y «Personalizar paso a paso», que pregunta de uno en uno.
Al lado, «Así quedarán tus datos» (`CleanedPreview.tsx`) enseña hasta 12 filas
reales que el motor simula con la misma cadena que «Aplicar»: marca con
`--changed` y negrita las celdas que cambian, dice en la cabecera el cambio de
tipo y el valor de antes en el título y para lectores de pantalla. Son filas de
ejemplo y lo dice. En un archivo muy grande no hay simulación y la lista ocupa
todo el ancho; en una columna estrecha la tabla pasa debajo.
Lo que Columnia no corrige sola (nulos sin rellenar, datos personales, coma
decimal, valores no finitos) va en un plegable, «N cosas que decides tú». Al
aplicar, la propuesta se sustituye por el resultado, con las cifras que
cambiaron y «Deshacer estos cambios».

Las demás herramientas se abren desde «Más» → «Cambiar», de una en una, bajo la
propuesta y con «Cerrar» (`.prepare-tool`). Si el historial se queda sin espacio
y no se puede deshacer, el aviso se ve aunque el historial esté cerrado. Son:
«Corregir columna por columna» (`columnFixes.ts`: una frase de
nulos con la misma cifra que la propuesta, una fila por columna con algo que
corregir —nombre y tipo, qué le pasa con cifras de todas las filas y una sola
acción recomendada; las alternativas en «Otras opciones»— y un grupo «En varias
columnas» para las acciones del motor que tocan varias a la vez; prioridad:
retirar si está vacía, con 80 % o más de nulos o constante —y entonces nunca se
ofrece rellenarla—, convertir o apartar tipos incompatibles, ocultar o retirar
datos personales, atípicos, acentos y sí/no, y al final rellenar; rellenar
siempre pide confirmación con cifra y columnas, y «Desconocido» nunca toca
columnas vacías ni las que se ofrecen para convertir; sin análisis el plegable
sigue y dice por qué está vacío; las filas van de lo más grave a lo menos bajo
subtítulos cortos —«Columnas sin datos útiles», «Tipos que no cuadran», «Datos
personales», «Valores atípicos», «Texto», «Huecos que rellenar» e
«Identificadores»—; un identificador nunca se recomienda eliminar, solo se
señala como probable clave, y las fechas que se leen de dos formas remiten a la
pregunta de la propuesta en lugar de ofrecer convertir; el `<li>` se nombra con
`aria-labelledby`, el texto guarda 26rem–68ch y el botón baja debajo cuando no
cabe), «Limpiar
texto y filas» (normalizar texto, filas vacías y `_cambios`), «Transformar
columnas» (`TransformRecipeEditor.tsx`, el editor de receta: varias operaciones
que se aplican juntas y se pueden guardar y cargar como archivo; se monta al
abrirlo y la edición a medias se conserva al cerrarlo), «Combinar con otro
archivo» (solo con comparación) y «Medir el efecto de los cambios», al final
porque comprueba, no cambia. Dentro solo se pliegan la ayuda («Cómo decide
Columnia») y los grupos de operaciones del formulario de receta. El historial
(`HistoryBar.tsx`, `<aside>` «Historial de cambios») lleva «Deshacer» y
«Rehacer» bajo el título y la lista de versiones. El historial nunca retira
«Origen» por sus límites (12 estados, 1 GiB): retira los cambios intermedios
más antiguos, numera los que quedan por su posición real y avisa con una línea
discreta de cuántos se retiraron (`retiredCount`); solo si el origen y el
estado actual juntos superan el espacio, se retira el origen. El resultado de un cambio con «Deshacer» (`.change-result`) queda fijo arriba
mientras se usan las herramientas. «Combinar con otro archivo» (`CombineWithFileSection.tsx`) reutiliza la comparación de
«Datos y análisis», o permite hacerla allí, y ofrece unir por clave, añadir las filas
nuevas y resolver conflictos. Los tipos de unión van en español con el término
SQL entre paréntesis («Solo coincidencias (inner)», «Todas las filas del activo
(left)», «Todas las filas de ambos (full)»). Cada acción dice antes qué quedará
(filas y columnas), qué se descarta y si «Deshacer» lo devuelve; los conflictos
se deciden con una fila por celda y el botón al pie, nunca deshabilitado. El
resultado es un paso del historial y se anuncia en `.change-result`; «Deshacer»
devuelve las filas y lo que la combinación había descartado (contrato,
receta, perfil de importación, origen, historial SQL y vínculo con el
proyecto) si no se ha vuelto a configurar, y «Rehacer» lo vuelve a apartar. Una
corrección o un «Deshacer» conservan la comparación, recalculada, mientras
existan sus columnas clave; si no, se dice qué columna cambió.

La columna de trabajo es un contenedor (`container: prepare-main /
inline-size`): sus filas responden a su propio ancho con `@container`. Tras
aplicar, el resultado («Listo:
cambios aplicados») toma el foco y «Continuar a Entregar» es la primaria;
mientras se aplica, la primaria dice el progreso en su propio texto
(«Aplicando la propuesta… 40 %») con `aria-busy` y conserva su color; tras
«Deshacer», el foco va a «Rehacer». Los botones ocupados usan `aria-disabled`
con su motivo, nunca `disabled`, para no perder el foco. Cada corrección
destructiva dice cuántas y cuáles en el botón o junto a él («Eliminar 2
columnas vacías», «Rellenar hasta 812 nulos en 3 columnas»).

**Datos y análisis** (`src/features/review/`, `review.css`), en «Más» → «Ver»,
solo mira. Abre en «Vista previa» (la tabla paginada) y tiene otra pestaña,
«Diagnóstico», en tres partes. «Estado de los datos» da una sola cifra, las
celdas con dato (un marcador «N/A» cuenta como hueco), su barra y solo los
problemas que hay. «Columnas» es la única tabla por columna: con dato, sin dato,
a revisar, distintos, rango y promedio; las cifras estadísticas quedan plegadas.
«Cómo se reparten» dibuja lo que una tabla no muestra: tendencia, histogramas,
«Filas por <columna>» y relación entre números. Ningún gráfico repite una cifra
de la tabla. Una columna de pocos números enteros tiene una barra por número. No
repite la lista de correcciones: está en Limpiar. Con la
comparación abierta, «Comparar con otro archivo» es secundaria; su resultado
son cifras en línea y el paginador de conflictos solo aparece si no caben.
Un error del perfil y un análisis cancelado llevan dentro «Reintentar
análisis», y el pie no repite el botón.
«Comparar con otro archivo» (`DatasetComparisonSection.tsx`) es un plegable en
dos pasos: la clave, qué cuenta como igual y una sola primaria; después el
resultado (filas nuevas, filas que faltan, conflictos, coinciden, claves
repetidas) en solo lectura, con «Combinar en Limpiar» y «Descartar
comparación». Es el único nombre de la comparación en toda la aplicación. Las
regiones de tabla (`.table-region`, `.profile-region`, `.quality-chart__table`)
llevan `position: relative` para que sus textos ocultos no ensanchen la página.

**Gráficos** (`src/features/explore/ExplorePhase.tsx`, `explore.css`), en «Más» →
«Ver», es opcional. Muestra un
panel que Columnia arma con todas las filas. Junto al título se elige qué medir
(`.explore__metric`): la cantidad propuesta, «Número de filas» y, en «Más», una
lista nativa con las demás sumas y medias; todo el panel la sigue. Debajo van
las cifras, una tarjeta cada una (`.explore__kpis`), con la medida primero sobre
el acento, y una cuadrícula de gráficos (`.explore__grid`) de dos columnas. La
tendencia (`.explore__curve`) abre la cuadrícula: una línea con un botón por
periodo encima, el punto y su cifra al señalarlo, y un hueco donde no hay cifra.
Siguen las barras por categoría, cada una un botón que filtra todo el panel, con
su cifra y su parte del total; sin partes si son medias o hay negativos, que van
rayados. Con una medida, el histograma queda en un plegable («Distribución
de…»); contando filas, va a la vista. La tendencia, el histograma y un gráfico
de barras que queda solo ocupan la fila entera (`.explore__panel--wide`). Entre
las cifras y los gráficos, «N avisos sobre los datos» (`DataChecks`) es una línea
que se abre; sin avisos, una línea discreta lo dice. El diseñador del informe la
lleva abierta bajo la página. Al
final, «Crear informe de Power BI» lleva al diseñador con lo que se ve. Los filtros activos son botones junto a un resumen («N filas de T
cumplen los filtros»), que es la única región `role="status"` y anuncia también
«Filtro quitado», «Filtros quitados» y el filtro que se pierde al cambiar de
medida, fecha o gráfico. Al quitar un filtro el foco va al siguiente, al
anterior o al gráfico que lo creó, y tras «Quitar filtros» a «Personalizar». Con
filtros, la cabecera dice «sobre N de M filas (filtradas)», el pie «todas las
filas que cumplen los filtros» y el filtro de rango se escribe como el tramo
(«100 a 149»). Las barras se recorren con flechas como el histograma y la
tendencia (una parada de Tab por gráfico) y se nombran «Norte: 18.200 filas».
La columna seleccionada se marca con un contorno de 2 px alrededor del relleno
(`CanvasText` en colores forzados), no solo con la intensidad. Las columnas
miden al menos 24 px; con muchas, columnas y eje se desplazan juntos y aparece
«Desliza para ver todos los tramos»; fuera de la zona que se desplaza quedan
siempre el rango completo («De 0 a 700») y una línea de lectura con las filas
del tramo enfocado, apuntado o seleccionado. Las marcas del eje caen en bordes
reales de tramo, la tendencia dice su periodo con más filas y cambiar la medida
o la fecha que quita un filtro ofrece «Deshacer», igual que «Quitar filtros» y
«Volver a lo automático»; mientras hay un anuncio con «Deshacer» se oculta la
pista y «Personalizar» no cambia de fila. Cada gráfico dice lo que cuenta en su
encabezado («Filas por valor», «Distribución», «Filas en el tiempo»). Las marcas
del eje usan pasos iguales y redondos (1, 2, 2,5 o 5 × 10^n), y la línea de
lectura sigue al foco de teclado mientras está dentro del gráfico. Sin gráficos hay un único aviso neutro con
el motivo y, si una fecha está guardada como texto, «Interpretar fechas en
Limpiar»; se ocultan «Personalizar», la pista y el pie. El valor nulo se llama
«nulo». «Ver como tabla» tiene tope de alto con scroll. Por debajo de 760 CSS px
la cuadrícula pasa a una columna.

**Entregar** (`src/features/delivery/`, `delivery.css`), «Guarda una copia»,
cabe en una pantalla y va en una columna de hasta 60 rem: destino y formato
en una fila; «Calidad», una línea que dice qué se comprobará y se despliega con
«Cambiar» (validar o exportar sin validar, reglas e «Importar o guardar
reglas»); los datos personales, solo si se detectan, con su protección o su
confirmación; «Más opciones», plegado, con lo que casi nadie cambia y las
configuraciones guardadas; y una frase con filas, columnas y formato sobre el
único botón. Con una base de datos aparecen además la conexión, la tabla y la
política. Una escritura en base de datos gasta el análisis y la
confirmación que la autorizaron: al terminar, el botón conserva su verbo y
objeto pero queda bloqueado hasta volver a analizar y, con «Reemplazar»,
volver a confirmar; «Exportar otra copia» existe solo para archivos. La
confirmación de «Reemplazar» solo se da tras el análisis, está atada a la
tabla tal como la dejó (incluido si existe) y el aviso dice cuántas filas se
borrarán. El resultado de una escritura dice si se reemplazó, se añadió o se
creó la tabla y, con «Reemplazar», cuántas filas se borraron; mientras se
muestra, el aviso del borrado desaparece y el motivo dice «Ya se escribió la
tabla. Para escribir de nuevo, vuelve a analizar la compatibilidad.».
«Analizar compatibilidad» tiene ancho propio junto a su estado. Con
«Reemplazar» el botón es una variante de peligro sobria (contorno en
`--danger`), no el primario verde de las acciones seguras. La línea de «Calidad»
dice la verdad del contrato («N reglas, se comprueban al exportar», «N reglas
cumplidas» o «N reglas incumplidas: corrige los datos o las reglas antes de
exportar»), y mientras el título de un contrato fallido tiene el foco el motivo
junto al botón no repite el anuncio. «Conectar y escribir la
tabla» propone el esquema del motor (`dbo`, `public` o la base en MySQL) y una
tabla con el nombre del archivo saneado, como el script T-SQL; la política de
tabla son opciones con descripción. Un contrato fallido no se vuelve a validar
sin cambios: el motivo dice «corrige los datos en Limpiar o ajusta la regla
N», la regla queda marcada con texto y borde completo y «Qué se exige» va
numerado. El término es «incumplimientos»; también «comprobación previa»,
«configuraciones guardadas» y «Paquete Columnia».

## Estados y copy

- Las cifras usan siempre el formato español de España (`es-ES`: «12.400»,
  «50,0%»), sea cual sea el idioma del sistema, porque la interfaz solo está en
  español. `src/format.ts` y `src/plural.ts` lo fijan y toda llamada a
  `toLocaleString`, `Intl.NumberFormat` o `Intl.DateTimeFormat` pasa `"es-ES"`.
- Usa lenguaje de utilidad: qué ocurrió, qué está disponible y qué acción sigue.
- Evita promesas, slogans y texto sobre el propio diseño.
- Loading, vacío, error, éxito y parcial deben describir lo que la persona ve y
  cómo puede continuar.
- Los estados vacíos ofrecen contexto y una acción primaria; “No hay elementos”
  por sí solo no es suficiente.
- Los errores aparecen cerca de la acción y no eliminan el último estado válido.

## Responsive

- Escritorio: barra lateral vertical de 248 CSS px, utilidades al final de la
  barra y barra superior fija mientras la ventana mida más de 700 CSS px de alto.
- Vista compacta (900 CSS px o menos, o zoom 200 %): marca y utilidades forman
  la primera franja, las cinco etapas la segunda y la barra superior va debajo,
  sin quedar fija.
- A 320 CSS px y zoom 200 %, el contenido puede envolver texto pero nunca crear
  scroll horizontal global.
- No escondas acciones esenciales detrás de hover ni reduzcas objetivos táctiles
  por debajo de 44 CSS px de alto. Excepción: filas de gráficos y opciones de
  listas densas (barras de Gráficos, casillas de columnas), que miden al menos
  24 CSS px (WCAG 2.5.8) y tienen alternativa por teclado.
- En la vista compacta la barra lateral ocupa como mucho el 40 % de la altura,
  también en la ventana mínima de 900 × 640 (UX-02).
- Un panel que crece debe poder desplazarse sin volver inaccesibles dataset,
  preferencias o contenido principal.

Puntos de corte del shell (`src/shell.css`, salvo que se indique otro archivo):

- Limpiar y Entregar son siempre una columna; Entregar mide hasta 60 rem y no
  tiene nada fijo.
- 901 a 1100: `.load-brief` reduce la ilustración a 100 px
  (`src/workflow-styles.css`).
- 901 o más de ancho y 700 de alto o menos: barra lateral más ajustada y sin la
  descripción de las etapas. 901 de ancho y 701 de alto o más: barra superior
  fija.
- 900 o menos: vista compacta, barra lateral convertida en franjas sobre el
  trabajo (ver Navegación).
- 700 o menos: desaparecen los números de las etapas y queda el ✓ como marca en
  la esquina; formato y protección de Entregar pasan a una columna y el estado de la
  barra superior se alinea a la izquierda.
- 480 o menos: la fila servidor y puerto de la conexión a SQL Server se apila.
- 420 o menos: la barra lateral pasa a una columna (marca, utilidades, etapas),
  las utilidades van una por fila, «Motor local listo» se oculta a la vista y
  el margen lateral del trabajo baja a 12 px.
- 400 o menos: las etiquetas de las etapas bajan a .6875rem y su relleno se
  reduce para no partir ninguna palabra (AUD-055).
- Zoom al 200 % (`html[data-columnia-zoom="2"]`): imita la vista compacta con
  la barra lateral en una sola columna, sin números en las etapas, con la barra
  superior sin fijar y márgenes de 12 px. Es el modo que usa la evidencia de
  zoom, porque emula un viewport estrecho en una ventana ancha.
- Otros puntos de corte son de un componente, no del shell: 760 (cuadrícula de
  Gráficos, `src/features/explore/explore.css`) y 640 (selectores de la
  comparación de revisiones, `src/styles.css`).

## Accesibilidad

- Conserva skip link, landmarks, encabezados y orden de tabulación coherentes.
- Solo los elementos accionables reciben foco.
- `aria-current` identifica la etapa actual; el texto visible también comunica
  el estado.
- Todo texto normal cumple WCAG AA, al menos 4.5:1; controles y texto grande,
  al menos 3:1 cuando corresponda.
- La tabla siguiente se genera desde los tokens de `src/styles.css` con
  `node tools/contrast-table.mjs`; no se edita a mano.

<!-- contrast-table:start -->
| Tema | Color | Fondo | Contraste | Mínimo |
| --- | --- | --- | ---: | ---: |
| `:root` | `--text-primary` #202e31 | `--canvas` #eef2ef | 12.42:1 | 4.5:1 |
| `:root` | `--text-primary` #202e31 | `--surface` #ffffff | 14.03:1 | 4.5:1 |
| `:root` | `--text-secondary` #536469 | `--surface` #ffffff | 6.19:1 | 4.5:1 |
| `:root` | `--accent` #176d62 | `--surface` #ffffff | 6.18:1 | 4.5:1 |
| `:root` | `--danger` #b5463c | `--surface` #ffffff | 5.38:1 | 4.5:1 |
| `:root` | `--on-action` #ffffff | `--action-fill` #176d62 | 6.18:1 | 4.5:1 |
| `:root` | `--on-action` #ffffff | `--action-top` #21796d | 5.22:1 | 4.5:1 |
| `:root` | `--control-border` #7d8b8e | `--surface` #ffffff | 3.53:1 | 3:1 |
| `:root` | `--control-border` #7d8b8e | `--canvas` #eef2ef | 3.12:1 | 3:1 |
| `:root[data-resolved-theme="dark"]` | `--text-primary` #e5edeb | `--canvas` #10171a | 15.22:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"]` | `--text-primary` #e5edeb | `--surface` #1b262a | 13.00:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"]` | `--text-secondary` #b3c3c1 | `--surface` #1b262a | 8.47:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"]` | `--accent` #84d7bd | `--surface` #1b262a | 9.16:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"]` | `--danger` #f08a82 | `--surface` #1b262a | 6.38:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"]` | `--on-action` #ffffff | `--action-fill` #226e61 | 6.05:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"]` | `--on-action` #ffffff | `--action-top` #2a7d6f | 4.93:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"]` | `--control-border` #718385 | `--surface` #1b262a | 3.90:1 | 3:1 |
| `:root[data-resolved-theme="dark"]` | `--control-border` #718385 | `--canvas` #10171a | 4.56:1 | 3:1 |
| `:root[data-theme="paper"]` | `--text-primary` #342b24 | `--canvas` #f3ecdf | 11.78:1 | 4.5:1 |
| `:root[data-theme="paper"]` | `--text-primary` #342b24 | `--surface` #fffaf0 | 13.31:1 | 4.5:1 |
| `:root[data-theme="paper"]` | `--text-secondary` #67574a | `--surface` #fffaf0 | 6.64:1 | 4.5:1 |
| `:root[data-theme="paper"]` | `--accent` #9a4f2e | `--surface` #fffaf0 | 5.71:1 | 4.5:1 |
| `:root[data-theme="paper"]` | `--danger` #ad3f38 | `--surface` #fffaf0 | 5.69:1 | 4.5:1 |
| `:root[data-theme="paper"]` | `--on-action` #ffffff | `--action-fill` #9a4f2e | 5.95:1 | 4.5:1 |
| `:root[data-theme="paper"]` | `--on-action` #ffffff | `--action-top` #a45736 | 5.26:1 | 4.5:1 |
| `:root[data-theme="paper"]` | `--control-border` #8f7f6e | `--surface` #fffaf0 | 3.72:1 | 3:1 |
| `:root[data-theme="paper"]` | `--control-border` #8f7f6e | `--canvas` #f3ecdf | 3.29:1 | 3:1 |
| `:root[data-theme="ocean"]` | `--text-primary` #17313a | `--canvas` #edf4f6 | 12.28:1 | 4.5:1 |
| `:root[data-theme="ocean"]` | `--text-primary` #17313a | `--surface` #fbfeff | 13.48:1 | 4.5:1 |
| `:root[data-theme="ocean"]` | `--text-secondary` #496772 | `--surface` #fbfeff | 5.98:1 | 4.5:1 |
| `:root[data-theme="ocean"]` | `--accent` #076f85 | `--surface` #fbfeff | 5.72:1 | 4.5:1 |
| `:root[data-theme="ocean"]` | `--danger` #b74343 | `--surface` #fbfeff | 5.32:1 | 4.5:1 |
| `:root[data-theme="ocean"]` | `--on-action` #ffffff | `--action-fill` #087b91 | 4.94:1 | 4.5:1 |
| `:root[data-theme="ocean"]` | `--on-action` #ffffff | `--action-top` #0a7d94 | 4.80:1 | 4.5:1 |
| `:root[data-theme="ocean"]` | `--control-border` #708a94 | `--surface` #fbfeff | 3.60:1 | 3:1 |
| `:root[data-theme="ocean"]` | `--control-border` #708a94 | `--canvas` #edf4f6 | 3.28:1 | 3:1 |
| `:root[data-theme="slate"]` | `--text-primary` #202a33 | `--canvas` #eef0f2 | 12.76:1 | 4.5:1 |
| `:root[data-theme="slate"]` | `--text-primary` #202a33 | `--surface` #fcfdfe | 14.32:1 | 4.5:1 |
| `:root[data-theme="slate"]` | `--text-secondary` #56636e | `--surface` #fcfdfe | 6.05:1 | 4.5:1 |
| `:root[data-theme="slate"]` | `--accent` #426c8a | `--surface` #fcfdfe | 5.51:1 | 4.5:1 |
| `:root[data-theme="slate"]` | `--danger` #aa4646 | `--surface` #fcfdfe | 5.61:1 | 4.5:1 |
| `:root[data-theme="slate"]` | `--on-action` #ffffff | `--action-fill` #426c8a | 5.61:1 | 4.5:1 |
| `:root[data-theme="slate"]` | `--on-action` #ffffff | `--action-top` #4a7492 | 4.99:1 | 4.5:1 |
| `:root[data-theme="slate"]` | `--control-border` #7c8790 | `--surface` #fcfdfe | 3.60:1 | 3:1 |
| `:root[data-theme="slate"]` | `--control-border` #7c8790 | `--canvas` #eef0f2 | 3.21:1 | 3:1 |
| `:root[data-resolved-theme="dark"] .app-sidebar` | `--text-primary` #e5edeb | `--surface` #1b262a | 13.00:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"] .app-sidebar` | `--text-secondary` #b3c3c1 | `--surface` #1b262a | 8.47:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"] .app-sidebar` | `--accent` #84d7bd | `--surface` #1b262a | 9.16:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"] .app-sidebar` | `--danger` #f4a39b | `--surface` #1b262a | 7.78:1 | 4.5:1 |
| `:root[data-resolved-theme="dark"] .app-sidebar` | `--control-border` #7d8f91 | `--surface` #1b262a | 4.58:1 | 3:1 |
| `:root[data-theme="paper"] .app-sidebar` | `--text-primary` #342b24 | `--surface` #fffaf0 | 13.31:1 | 4.5:1 |
| `:root[data-theme="paper"] .app-sidebar` | `--text-secondary` #5f4f43 | `--surface` #fffaf0 | 7.51:1 | 4.5:1 |
| `:root[data-theme="paper"] .app-sidebar` | `--accent` #94491f | `--surface` #fffaf0 | 6.25:1 | 4.5:1 |
| `:root[data-theme="paper"] .app-sidebar` | `--danger` #a83a33 | `--surface` #fffaf0 | 6.08:1 | 4.5:1 |
| `:root[data-theme="paper"] .app-sidebar` | `--control-border` #8a7a69 | `--surface` #fffaf0 | 3.98:1 | 3:1 |
| `:root[data-theme="ocean"] .app-sidebar` | `--text-primary` #17313a | `--surface` #fbfeff | 13.48:1 | 4.5:1 |
| `:root[data-theme="ocean"] .app-sidebar` | `--text-secondary` #42606b | `--surface` #fbfeff | 6.65:1 | 4.5:1 |
| `:root[data-theme="ocean"] .app-sidebar` | `--accent` #076f85 | `--surface` #fbfeff | 5.72:1 | 4.5:1 |
| `:root[data-theme="ocean"] .app-sidebar` | `--danger` #b03c3c | `--surface` #fbfeff | 5.82:1 | 4.5:1 |
| `:root[data-theme="ocean"] .app-sidebar` | `--control-border` #6b858f | `--surface` #fbfeff | 3.85:1 | 3:1 |
| `:root[data-theme="slate"] .app-sidebar` | `--text-primary` #202a33 | `--surface` #fcfdfe | 14.32:1 | 4.5:1 |
| `:root[data-theme="slate"] .app-sidebar` | `--text-secondary` #4f5c67 | `--surface` #fcfdfe | 6.74:1 | 4.5:1 |
| `:root[data-theme="slate"] .app-sidebar` | `--accent` #3f6885 | `--surface` #fcfdfe | 5.84:1 | 4.5:1 |
| `:root[data-theme="slate"] .app-sidebar` | `--danger` #a34040 | `--surface` #fcfdfe | 6.13:1 | 4.5:1 |
| `:root[data-theme="slate"] .app-sidebar` | `--control-border` #78838c | `--surface` #fcfdfe | 3.80:1 | 3:1 |
| `.app-sidebar (light)` | `--text-primary` #17272a | `--sidebar-surface` #f4faf8 | 14.61:1 | 4.5:1 |
| `.app-sidebar (light)` | `--text-secondary` #46575b | `--sidebar-surface` #f4faf8 | 7.16:1 | 4.5:1 |
| `.app-sidebar (light)` | `--accent` #176d62 | `--sidebar-surface` #f4faf8 | 5.85:1 | 4.5:1 |
| `.app-sidebar (light)` | `--danger` #a93e35 | `--surface` #ffffff | 6.13:1 | 4.5:1 |
| `.app-sidebar (light)` | `--text-primary` #17272a | `--surface` #ffffff | 15.44:1 | 4.5:1 |
| `.app-sidebar (light)` | `--text-secondary` #46575b | `--surface` #ffffff | 7.57:1 | 4.5:1 |
| `.app-sidebar (light)` | `--focus-ring` #a35f10 | `--sidebar-surface` #f4faf8 | 4.73:1 | 3:1 |
| `.app-sidebar (dark)` | `--text-primary` #e5edeb | `--sidebar-surface` #1a2529 | 13.16:1 | 4.5:1 |
| `.app-sidebar (dark)` | `--text-secondary` #b3c3c1 | `--sidebar-surface` #1a2529 | 8.57:1 | 4.5:1 |
| `.app-sidebar (dark)` | `--accent` #84d7bd | `--sidebar-surface` #1a2529 | 9.28:1 | 4.5:1 |
| `.app-sidebar (dark)` | `--danger` #f4a39b | `--surface` #1b262a | 7.78:1 | 4.5:1 |
| `.app-sidebar (dark)` | `--text-primary` #e5edeb | `--surface` #1b262a | 13.00:1 | 4.5:1 |
| `.app-sidebar (dark)` | `--text-secondary` #b3c3c1 | `--surface` #1b262a | 8.47:1 | 4.5:1 |
| `.app-sidebar (dark)` | `--focus-ring` #efba70 | `--sidebar-surface` #1a2529 | 8.90:1 | 3:1 |
| `.app-sidebar (paper)` | `--text-primary` #342b24 | `--sidebar-surface` #fbf4e8 | 12.66:1 | 4.5:1 |
| `.app-sidebar (paper)` | `--text-secondary` #5f4f43 | `--sidebar-surface` #fbf4e8 | 7.15:1 | 4.5:1 |
| `.app-sidebar (paper)` | `--accent` #94491f | `--sidebar-surface` #fbf4e8 | 5.94:1 | 4.5:1 |
| `.app-sidebar (paper)` | `--danger` #a83a33 | `--surface` #fffaf0 | 6.08:1 | 4.5:1 |
| `.app-sidebar (paper)` | `--text-primary` #342b24 | `--surface` #fffaf0 | 13.31:1 | 4.5:1 |
| `.app-sidebar (paper)` | `--text-secondary` #5f4f43 | `--surface` #fffaf0 | 7.51:1 | 4.5:1 |
| `.app-sidebar (paper)` | `--focus-ring` #176b73 | `--sidebar-surface` #fbf4e8 | 5.67:1 | 3:1 |
| `.app-sidebar (ocean)` | `--text-primary` #17313a | `--sidebar-surface` #f0f8fa | 12.70:1 | 4.5:1 |
| `.app-sidebar (ocean)` | `--text-secondary` #42606b | `--sidebar-surface` #f0f8fa | 6.26:1 | 4.5:1 |
| `.app-sidebar (ocean)` | `--accent` #076f85 | `--sidebar-surface` #f0f8fa | 5.39:1 | 4.5:1 |
| `.app-sidebar (ocean)` | `--danger` #b03c3c | `--surface` #fbfeff | 5.82:1 | 4.5:1 |
| `.app-sidebar (ocean)` | `--text-primary` #17313a | `--surface` #fbfeff | 13.48:1 | 4.5:1 |
| `.app-sidebar (ocean)` | `--text-secondary` #42606b | `--surface` #fbfeff | 6.65:1 | 4.5:1 |
| `.app-sidebar (ocean)` | `--focus-ring` #a95718 | `--sidebar-surface` #f0f8fa | 4.80:1 | 3:1 |
| `.app-sidebar (slate)` | `--text-primary` #202a33 | `--sidebar-surface` #f4f6f8 | 13.46:1 | 4.5:1 |
| `.app-sidebar (slate)` | `--text-secondary` #4f5c67 | `--sidebar-surface` #f4f6f8 | 6.34:1 | 4.5:1 |
| `.app-sidebar (slate)` | `--accent` #3f6885 | `--sidebar-surface` #f4f6f8 | 5.49:1 | 4.5:1 |
| `.app-sidebar (slate)` | `--danger` #a34040 | `--surface` #fcfdfe | 6.13:1 | 4.5:1 |
| `.app-sidebar (slate)` | `--text-primary` #202a33 | `--surface` #fcfdfe | 14.32:1 | 4.5:1 |
| `.app-sidebar (slate)` | `--text-secondary` #4f5c67 | `--surface` #fcfdfe | 6.74:1 | 4.5:1 |
| `.app-sidebar (slate)` | `--focus-ring` #9b5d19 | `--sidebar-surface` #f4f6f8 | 4.88:1 | 3:1 |
<!-- contrast-table:end -->

- `forced-colors` usa colores del sistema y mantiene bordes, foco y estado.
- El movimiento respeta `prefers-reduced-motion` y solo se añade cuando explica
  una transición o progreso.

## Lista de revisión

Antes de integrar una interfaz nueva, confirma:

- La primera acción y el estado actual se entienden en tres segundos.
- Cada sección tiene un solo trabajo.
- Los controles parecen controles y el contenido informativo no parece clicable.
- Teclado, lector de pantalla, 320 CSS px, zoom 200 % y forced-colors funcionan.
- No se duplicaron tokens ni patrones que ya existen.
- El cambio sigue siendo claro al retirar sombras, iconos y color decorativo.
