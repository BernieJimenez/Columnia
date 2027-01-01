# Changelog

Todos los cambios visibles de Columnia se registran aquí. Las versiones siguen
SemVer y el estado real del prototipo se contrasta con el código, los tests y
los artefactos de validación locales. En las entradas antiguas, «sistema
anterior» designa el nombre retirado del proyecto (ver 0.114.0). La versión
vigente del proyecto es 1.26.0; sus cambios permanecen bajo `[Unreleased]`
hasta el corte, y los perfiles de publicación exigen crear antes la sección
`## [1.26.0]`.

## [Unreleased]

### Añadido

- Limpiar propone quitar las filas «Total» y «Subtotal» que traen los extractos y
  la contabilidad: contaban como una venta más y doblaban las cifras. Vienen
  marcadas solo si suman exactamente las filas de arriba.
- Limpiar propone también quitar las columnas vacías y corregir los acentos rotos
  («MedellÃ­n»), que antes solo estaban en «Más cambios». Todo se aplica con el
  mismo botón y se deshace de una vez.
- Un CSV con un título encima de la tabla, como los extractos de los bancos, se
  abre por su encabezado de verdad, y Columnia dice desde qué línea leyó.
- Al abrir un archivo con las columnas de una tarea guardada, Limpiar ofrece
  repetirla con un clic.
- Combinar lee el otro archivo como tus datos: con lo tuyo ya limpio, sus fechas,
  importes y nombres de columna se convierten al comparar. Ahora se puede añadir el
  mes nuevo a lo ya limpio; antes todo salía en conflicto. Dice qué leyó de otra
  forma y, si algo no encaja, qué columna es.
- La consulta SQL admite `ORDER BY`, por nombre, alias o posición. Ordena todo el
  resultado, y el texto sin separar mayúsculas ni tildes.
- Las tareas reutilizables repiten también la limpieza y el informe de Power BI.
  Con otro archivo, Limpiar trae la propuesta marcada como la dejaste, incluido
  lo que no quisiste, y Entregar trae el diseño del informe. Nada cambia hasta
  pulsar «Aplicar». Un cambio que inventa o pierde valores solo viene marcado en
  las columnas donde ya lo aceptaste, y una fecha dudosa se lee como la leíste.
  La tarea guarda decisiones y nombres de columnas, nunca valores de tus datos.
- La receta de una tarea es un cambio más de la propuesta: dice qué hace y se
  aplica con el mismo botón, sin pasar por el editor. «Deshacer» quita la
  limpieza y la receta a la vez.
- Al guardar una tarea, Columnia dice qué cambios sueltos no se repetirán, como
  quitar columnas a mano.
- Gráficos recuerda la medida y los gráficos que elegiste al limpiar, al cambiar
  de pantalla, al reabrir el proyecto y al cargar otro archivo con las mismas
  columnas. Si una ya no está en los datos, quita solo esa y lo dice.
- El diseño del informe se conserva al salir de Entregar y con el proyecto. Si
  los datos cambian, Columnia comprueba que siga encajando y, si no, dice por qué.
- Limpiar propone añadir la columna «Importe» cuando hay una cantidad y un precio
  pero ningún importe: así Gráficos y el informe miden dinero. Viene marcada si
  el nombre dice que el precio es de una unidad y sin marcar con «precio» a
  secas. «Ver» enseña la cuenta con tres filas.
- «Ver» de los duplicados enseña hasta tres filas repetidas y cuántas veces
  salen. Vienen sin marcar si pueden ser ventas repetidas de verdad: hay cantidad
  o importe y ninguna columna distingue cada fila.
- Dos avisos nuevos sobre los datos: unos pocos negativos en una columna casi
  siempre positiva, y valores que parecen de otra columna («74 min» en la
  clasificación). Las medias de pocas filas salen juntas en un solo aviso.
- Gráficos dice bajo la tendencia si el último periodo está incompleto y qué
  parte de las filas no tiene fecha. Si es más de la mitad, no compara periodos.
- Gráficos y el informe de Power BI revisan los datos que miden y avisan si algo
  en ellos puede engañar: unos pocos valores muy por encima de lo normal, muchos
  ceros que quizá son «sin dato», códigos como 99999, filas negativas, un total
  repetido en cada línea de su pedido, una media que sale de muy pocas filas o
  filas duplicadas. Cada aviso dice cuánto
  sería la cifra sin eso, y solo sale si la cambia. Si no hay nada, lo dice en
  una línea.
- Gráficos suma lo que elijas, no solo cuenta filas. Arriba se elige qué medir
  («Suma de ventas», «Número de filas» y, en «Más», cualquier otra suma o media)
  y cambia todo el panel: el total con su comparación («nov 2025: -7 % vs oct»),
  una línea por mes y barras con su cifra y su parte del total. Columnia propone
  la medida como en el informe de Power BI: primero el dinero. Pulsar un mes o
  una barra sigue filtrando el resto, y la distribución queda plegada.
- «Crear informe de Power BI», en Gráficos, abre el diseñador con la misma
  medida, fecha y categorías que estés viendo. El informe usa todas las filas:
  si hay filtros puestos, Gráficos lo avisa.
- Limpiar convierte a número las columnas escritas para leerse: moneda
  («RD$ 5,374.50», «1.234,50 €»), miles, coma decimal, porcentajes y negativos
  entre paréntesis. Antes se quedaban como texto y no llegaban como cifras a los
  gráficos ni a Power BI. «Ver» enseña un valor real y el número que será; un
  porcentaje queda como fracción («26.9%» es 0,269). Sigue siendo texto lo que
  se puede leer de dos formas («1,234» sin nada que lo aclare), lo que mezcla
  dos monedas y los códigos.
- Limpiar propone, sin marcar, convertir a número las columnas con unos pocos
  textos entre los números, como «ver nota»: dice qué textos pasarían a ser
  nulos y en cuántas celdas. Aparece si al menos el 90 % de los valores son
  números.
- Limpiar convierte a fecha las columnas con el mes en letra, en español o en
  inglés: «9 jul 2025», «28-ENE-25», «1 de septiembre de 2025» o «Jul 9, 2025».
- Limpiar propone unir los valores escritos de varias formas, como «Medellín»,
  «MEDELLÍN» y «medellin», que antes contaban como valores distintos en los
  gráficos y al agrupar. Solo une los que se distinguen por mayúsculas, tildes o
  espacios, y deja la forma más repetida; «año» y «ano» no se unen. Viene sin
  marcar, «Ver» enseña cada valor con su destino y sus celdas, y se deshace como
  cualquier cambio. No mira claves, datos personales, números ni fechas, ni
  columnas con más de 2.000 valores distintos.
- Limpiar enseña «Así quedarán tus datos» junto a los cambios propuestos: hasta
  12 filas reales con las celdas que cambian marcadas, calculadas con la misma
  cadena que aplica los cambios. Se actualiza al marcar o quitar un cambio. En
  archivos muy grandes no aparece.
- Entregar crea informes de Power BI ya montados. Con el destino «Power BI»,
  «Diseñar el informe» abre a pantalla completa cuatro variantes con los datos
  preparados: resumen, evolución en el tiempo, comparación de categorías y
  tabla de detalle. Columnia propone la medida, la fecha y las columnas, y todo
  se puede cambiar viendo el resultado. Al exportar, crea junto a la copia
  Parquet una carpeta `<nombre>-informe` con un proyecto de Power BI
  (`.pbip`) y una plantilla (`.pbit`) con esa página, sus gráficos y sus
  medidas, y abre la plantilla. Las columnas con datos
  personales no se ofrecen para los gráficos, y una carpeta que ya existe no se
  toca.
  Cada variante se elige por la miniatura de su página, y todos los controles
  se ven a la vez en un portátil. El título y los gráficos se cambian
  pulsándolos en la propia página, y el informe puede ser verde, azul, grafito
  o cálido. Las cifras del resumen dicen cuánto cambian entre los dos últimos
  periodos completos («nov 2025: +12 % vs oct»).
- El informe de Power BI se abre ya con sus datos y sin avisos. Antes salían dos:
  «Una o varias columnas calculadas deben actualizarse manualmente», porque el
  mes o el año de cada fila era una columna calculada, y ahora se lee con los
  datos; y «Algunas de las tablas tienen datos incompletos», que Power BI
  enseña siempre al abrir un proyecto `.pbip` sin datos guardados. Por eso
  Columnia abre una plantilla `.pbit`, que los carga sola, y deja también el
  proyecto en la carpeta. Comprobado en Power BI Desktop 2.160 con 2 millones de
  filas; Microsoft no documenta cómo crear una plantilla desde fuera, así que una
  versión futura podría no aceptarla.
- El «Resumen» del informe dice algo también cuando los promedios casi no
  cambian (menos de un 5 % entre el mayor y el menor). En lugar de barras iguales
  y bloques planos, enseña las filas de cada periodo, un anillo con el reparto,
  una tabla por categoría con todos los promedios y una línea fina con su nota
  («Casi igual todos los meses: de 49.94 a 50.01»). El eje sigue partiendo de
  cero: no exagera diferencias que no lo son.
- Los gráficos del informe ya no tienen una categoría «(En blanco)»: dejan fuera
  las filas sin ese dato y dicen cuántas son. También avisan si el último mes está
  a medias («jul 2023 solo llega al día 1»).
- Acabado nuevo del informe: tarjetas con sombra, la cifra principal sobre el
  color de la página, cifras alineadas con su título y, bajo un promedio que no
  cambia, entre qué valores se mueve. Más nombres de columna salen en español
  («cpu_usage», «Uso de CPU»), y la vista previa escribe los números con el
  formato regional de Windows, como Power BI.
- Entregar avisa si la clave elegida para «Actualizar por clave» no sirve:
  al marcar una columna con nulos dice cuántos tiene, y con una sola columna
  clave, cuántas filas repiten un valor. El script se detendría sin tocar la
  tabla, así que el aviso llega antes de generarlo; no bloquea la exportación
  y solo aparece cuando el perfil de calidad ya está calculado (AUD-098).
- Cargar trae tablas también desde PostgreSQL y MySQL, no solo desde SQL Server.
  La tarjeta pasa a llamarse «Base de datos» y se elige el motor. Cada motor
  tiene un formulario (servidor, puerto, base de datos, usuario y contraseña)
  con el controlador ODBC instalado ya elegido, y si falta, dice cuál
  instalar. La lectura sigue siendo de solo lectura: Columnia lista las tablas
  que el servidor permite leer, sin las propias del motor, y solo consulta la
  elegida. Pide cifrado salvo que se marque conectar sin él. Probado con
  pruebas automáticas; todavía no contra un servidor PostgreSQL o MySQL real.
- Entregar usa el mismo formulario para exportar directo a PostgreSQL y MySQL
  en lugar de pedir la cadena ODBC.
  Al cambiar de motor o aplicar un preset, la conexión se vacía en lugar de
  quedarse con la anterior.
- Los presets de entrega guardan también la tabla de SQL Server del script
  T-SQL y del paquete BULK INSERT: esquema, tabla, si se crea, se añaden filas
  o se actualiza por clave, las columnas clave y el largo del texto. Una carga
  semanal se repite eligiendo el preset. Si los datos ya no tienen alguna
  columna de la clave, la clave queda vacía y Entregar pide elegirla de nuevo:
  actualizar con solo parte de una clave compuesta tocaría filas equivocadas.
- El script T-SQL y el paquete BULK INSERT ya no solo crean tablas: también
  añaden filas a una tabla que existe o la actualizan por clave (actualizan las
  filas cuya clave ya está y añaden las nuevas). Antes de tocar nada, el script
  comprueba que la tabla exista y tenga todas las columnas, y que la clave no
  esté vacía ni repetida en los datos; si algo falla, se detiene sin cambiar la
  tabla. Al terminar dice cuántas filas actualizó y cuántas añadió. El esquema
  y el nombre de la tabla se eligen en Entregar (por defecto, `dbo` y el nombre
  del archivo). Probado contra un SQL Server local en `tempdb`, dentro de
  transacciones que se deshicieron.
- Las columnas de texto de una tabla nueva toman el largo de sus datos con
  margen (por ejemplo `NVARCHAR(100)`) en lugar de `NVARCHAR(MAX)`: la tabla
  ocupa menos y admite índices. Se puede volver a «Sin límite».
- Entregar exporta a SQL Server de dos formas más, sin que Columnia se
  conecte al servidor: «Script T-SQL» genera un `.sql` para SSMS o
  `sqlcmd` (`CREATE TABLE` con tipos de SQL Server e `INSERT` de hasta 1.000
  filas, en una sola transacción y sin `DROP`: si la tabla ya existe, el
  script se detiene sin tocar nada), y «Paquete BULK INSERT» genera un ZIP con
  el CSV en UTF-8, el `cargar.sql` que crea la tabla y la carga con
  `BULK INSERT`, y un `LEEME.txt` con los pasos. La tabla se llama como el
  archivo elegido al guardar, en el esquema `dbo`. También desde la línea de
  comandos (`--format sqlserver-script|sqlserver-bulk`). Probado contra un
  SQL Server local sin dejar objetos creados.
- La conexión a SQL Server, al cargar y al entregar, se rellena con un
  formulario (servidor, base de datos, Windows o usuario y contraseña,
  confiar en el certificado) en lugar de escribir la cadena ODBC; el
  controlador instalado se detecta solo y la conexión siempre pide cifrado.
  Nada se guarda.
- Cargar › «Base de datos» trae una tabla o vista a este equipo.
  Se pega la cadena de conexión ODBC (no se guarda), Windows pide confirmar la
  conexión en un diálogo propio de lectura, se elige una de las tablas y vistas
  que el servidor lista y cuántas filas traer (hasta 5.000.000), y la tabla
  sigue el flujo normal: se revisan sus columnas, se carga y se prepara como
  cualquier archivo. Columnia solo lee: genera un único `SELECT` sobre un
  objeto listado y no acepta SQL libre, así que no puede modificar el
  servidor. El texto llega en UTF-16, con tildes y eñes intactas; si la tabla
  tenía más filas que el límite, o textos de más de 8.000 caracteres, lo dice.
  Probado contra un SQL Server local con autenticación de Windows.
- Aplicar la propuesta de Preparar a un archivo grande muestra en qué paso va
  (revisar el archivo, contar los cambios, escribir la versión corregida,
  convertir números, fechas y huecos, guardar la versión), su porcentaje y el
  tiempo transcurrido, y se puede cancelar desde ahí; antes solo decía
  «Aplicando…» durante varios minutos. La lista de marcadores «sin dato» se
  compara con `list_contains`: con `IN (...)` DuckDB dejaba de informar el
  avance de toda la escritura (REN-14).
- Al comparar con otro dataset, «Qué cuenta como igual» deja tolerar el redondeo
  de los decimales (0,1 + 0,2 = 0,3 y 1 = 1,0), ignorar mayúsculas e ignorar los
  espacios al principio y al final, en claves y valores; vale para archivos de
  cualquier tamaño, también al resolver conflictos y consolidar, y el resultado
  dice qué opciones se usaron. Los conflictos siguen mostrando los valores
  originales (PROD-21).
- Al elegir la hoja de un libro, Cargar marca las hojas ocultas como «(oculta)»
  y elige una visible por defecto, avisa de cuántos rangos de celdas combinadas
  tiene la hoja (solo la primera celda conserva el valor) y salta solo las filas
  de título que haya encima de la tabla, diciendo en qué fila encontró los
  encabezados; «Generar encabezados» sigue leyendo todas las filas como datos
  (PROD-19).
- Si Columnia tuvo un fallo interno desde la sesión anterior, Cargar lo avisa
  una vez con cuántos informes de fallo se guardaron y dónde están (carpeta de
  datos, crash-reports); los informes no incluyen datos y nombran la biblioteca
  y el archivo donde ocurrió (PROD-14).
- Revisar avisa cuando una columna usa coma decimal (1,5 o 1.234,56) y explica
  cómo volver a cargarla como número con la convención «Decimal coma · miles
  punto».
- En el diálogo de importación de un CSV o TXT, «¿Columnas o acentos mal
  leídos?» deja elegir el separador (coma, punto y coma, tabulador o barra
  vertical) y la codificación (UTF-8, Windows-1252, ISO-8859-15, UTF-16) y
  vuelve a leer el archivo; Columnia trabaja con una copia UTF-8 separada por
  comas y el original no cambia. Nuevo comando IPC
  `reinterpret_dataset_selection` (92 comandos) (PROD-02).
- Columnia avisa antes de perder cambios que ningún proyecto guarda: al cargar
  otro archivo, un ejemplo o uno arrastrado, o al abrir otro proyecto, pide
  confirmar y «Cancelar» conserva el dataset; al cerrar la ventana pregunta con
  un diálogo de Windows. Con un proyecto que se guarda solo no pregunta una vez
  guardado el último cambio. Nuevo
  comando IPC `set_unsaved_work` (91 comandos) (FUN-09).
- «Personalizar» en Explorar: un botón abre la elección de los gráficos de
  barras (hasta seis columnas), la medida del histograma y de los indicadores y,
  si hay varias, la columna de fecha. «Volver a lo automático» recupera el panel
  que elige Columnia. `get_explore_panel` recibe esa elección (`layout`) y
  devuelve las columnas que admite cada gráfico (`options`); nunca ofrece datos
  personales ni identificadores.
- En Explorar, «Ver todos» junto a «Otros N valores» muestra hasta 60 valores de
  ese gráfico; pulsar un periodo de la tendencia filtra todo el panel, igual que
  las barras; y el histograma lleva cinco marcas en el eje y dice cuántas filas
  tiene el tramo más alto.
- EX01 — Fase «Explorar» entre Preparar y Entregar: un panel que Columnia elige
  solo a partir del perfil, con los datos ya limpios. Muestra el número de filas,
  la mediana y la media de las medidas principales, barras de hasta seis columnas
  de categorías (las de texto primero; nunca datos personales ni
  identificadores), el histograma de la primera medida y la tendencia en el
  tiempo si hay una columna de fecha. Pulsar una barra o un tramo del histograma
  filtra todo el panel; cada gráfico ignora su propio filtro para que se pueda
  cambiar la selección. Nuevo comando IPC `get_explore_panel` (90 comandos, 84
  estructuras), que agrega en Rust sobre todas las filas: con 1 000 000 de filas
  tarda 131 ms y 47 ms con un filtro; con ALL2.csv (368 428 filas), 61 ms.
- «Abrir en Power BI» y «Exportar y abrir en Power BI» también con Parquet,
  que conserva los tipos de cada columna y no tiene el problema de los saltos de
  línea del CSV. Comprobado con Power BI Desktop: el `.pbids` abre el Parquet
  con sus columnas.
- «Abrir en Power BI» en el resultado de Entregar para exportaciones CSV y
  Excel: Columnia escribe un archivo `.pbids` junto a la copia y abre Power BI
  Desktop con ella. Si Power BI Desktop no está instalado, lo dice y deja el
  `.pbids` para usarlo después. Nuevo comando IPC `open_last_export_in_power_bi`
  (89 comandos).
- «Exportar y abrir en Power BI» junto al botón de exportar cuando el formato es
  CSV o Excel: hace la misma exportación (validación, confirmaciones y diálogo de
  guardar) y, si termina bien, abre Power BI Desktop sin otro clic. Si la
  exportación se cancela o falla, no abre nada.
- Al abrir en Power BI un CSV con saltos de línea dentro de alguna celda,
  Entregar avisa en una línea de cómo leerlo en Power BI (tener en cuenta los
  saltos entre comillas en el paso Origen) o de exportar a Excel o Parquet; por defecto
  Power BI parte esas filas en dos. El comando devuelve si el CSV los tiene.
- Entregar propone comprobaciones de calidad que los datos ya cumplen (sin nulos
  y valores únicos en columnas identificadoras, sin nulos en columnas completas;
  hasta 6). Se marcan o desmarcan y «Usar estas comprobaciones» las activa: la
  entrega pasa a «Validar y exportar» sin escribir reglas a mano.
- Preparar muestra una sola tabla «Ver antes y después» con ejemplos de los
  cambios marcados, en lugar de un botón «Ver ejemplos» por cambio. Desmarcar un
  cambio lo quita de la tabla.
- Entregar es un recorrido en una sola columna con cuatro pasos numerados y
  visibles a la vez: «1. Destino», «2. Reglas de calidad», «3. Formato y
  protección» (o «Formato y conexión» con una base de datos) y «4. Confirmar y
  exportar». Desaparecen las dos columnas a partir de 1180 px, que dejaban un
  hueco grande junto al bloque de exportar, y la caja que lo envolvía; la
  conexión y el script ya no van en otra caja dentro. El resumen «Vas a
  exportar» y el único botón de exportar quedan al final del paso 4, en flujo:
  ya no hay barra fija abajo, así que no se exporta sin ver el resumen y ningún
  control con foco queda tapado. El progreso de la validación y su error salen
  junto al botón que la lanza. Las configuraciones guardadas pasan arriba,
  plegadas, porque rellenan los pasos que siguen. Esquema y tabla comparten
  fila a medias. Bloqueos, confirmaciones, comprobación previa y foco al
  resultado no cambian.
- Preparar tiene un solo nivel de plegables bajo la propuesta. El plegable
  «Diagnóstico y herramientas avanzadas», las pestañas Correcciones y
  Transformaciones y los envoltorios «Revisar señales individuales» y «Más
  herramientas» dejan paso a «Más cambios» con cinco plegables hermanos:
  «Corregir columna por columna», «Limpiar texto y filas», «Transformar
  columnas», «Combinar con otro archivo» y «Medir el efecto de los cambios».
  «Otras señales detectadas» ya no se pliega y el editor de receta deja de
  envolver sus operaciones en otro plegable. Las acciones, confirmaciones y la
  edición a medias de la receta siguen igual.
- Guía «Probar con NVDA» (recorrido de 30 minutos para RV09) e invitación para
  participantes de la beta; la guía de la beta describe la interfaz actual.
- Entregar y el diálogo de importación muestran menos a la vez. Entregar pone
  filas, columnas y tamaño en una línea, deja las dos opciones de validación sin
  explicaciones repetidas y coloca la confirmación de exportar sin validar junto
  al botón; se quitan las notas «confirma arriba» y los presets pasan debajo del
  botón. El diálogo de importación deja de repetir qué archivo es, resume formato,
  tamaño y separador en una línea y guarda la tabla de tipos tras «Ver columnas y
  tipos»: ya cabe sin desplazarse. Las confirmaciones siguen siendo las mismas.
- Revisar y Preparar muestran menos a la vez. Revisar dice el resultado una sola
  vez («Encontramos 2 cosas para arreglar»), con una fila por problema y un botón;
  filas, columnas y tamaño pasan a una línea bajo el nombre del archivo. «Ver
  cambios propuestos» ya no abre Preparar sobre el diagnóstico avanzado (antes
  desplegaba el historial, el catálogo de señales y más herramientas debajo de la
  propuesta): ahora se ve solo la propuesta y lo avanzado queda plegado.
- Revisión de diseño: el contenido dentro de un desplegable va sangrado para que
  se vea qué está dentro de qué; «Seleccionar otro dataset» pasa a acción
  secundaria; Preferencias muestra primero el tema y oculta el panel de
  actualizaciones cuando no hay actualizador; el editor de reglas no repite la
  lista; los diálogos pierden la sombra ámbar desplazada; y se cambia jerga por
  lenguaje llano («conjunto multivaluado», «el contrato se comprobará»).
- Las acciones para avanzar usan un solo nombre: «Ver cambios propuestos» para
  pasar de Revisar a Preparar (antes también «Ver plan de preparación») y
  «Continuar a Entregar» (antes «Revisar opciones de entrega»).
- En Entregar, el bloque de exportar va en una columna: formato y protección,
  el aviso de datos personales, los presets y el botón, en ese orden.
- El diálogo de importación empieza por la decisión: hoja, encabezados y una
  muestra de los datos. Las opciones de fechas y números y el perfil guardado van
  después, y la estimación de memoria y disco queda en «Detalles técnicos».
- La cabecera ya no repite dónde estás: se quitan la fila «Paso N de 4 · Fase ·
  Después: …» con su barra de progreso y los rótulos pequeños sobre cada título. La
  barra lateral marca el paso actual.
- Cargar muestra menos texto: sin subtítulos repetidos, los formatos admitidos
  en una sola línea y sin el pie «Siguiente paso» cuando todavía no hay dataset.
- El pie «Siguiente paso» solo añade una explicación cuando aporta algo: sin
  dataset cargado o con el análisis en curso, cancelado o con error.
- Entregar muestra menos texto: la advertencia sobre SHA-256 aparece solo al
  elegir el hash y se quitan explicaciones repetidas. Las confirmaciones de
  exportar sin validar y de datos personales siguen igual.
- Revisar muestra solo el resumen del análisis y una acción, «Ver cambios
  propuestos». Las cifras ya no se repiten tres veces; el análisis detallado,
  el perfil por columna, la configuración y el SQL local están en «Más
  análisis y herramientas».
- Preparar muestra una sola propuesta: «Columnia propone N cambios», con una
  casilla por cambio, «Ver ejemplos» (antes → después) y un botón «Aplicar N
  cambios». Nada se aplica sin tu clic. Después se ve cómo quedaron los datos y
  se puede deshacer todo de una vez. «Personalizar paso a paso» hace una
  pregunta por pantalla. El diagnóstico completo, el historial y las
  transformaciones quedan en «Diagnóstico y herramientas avanzadas».
- Las correcciones recomendadas de Preparar pueden incluir la imputación
  conservadora (mediana en números, valor más frecuente en texto) en la misma
  revisión: un solo «Deshacer» revierte todo el plan.

### Seguridad

- `zbus` 5.19.3 y `zvariant` 5.15.3 corrigen tres avisos de finales de diciembre de
  2026. Solo se compilan en Linux: el ejecutable de Windows no los lleva.
- `zbus` 5.19.1, con el arreglo de RUSTSEC-2026-0724 (solo se usa en Linux), y
  arrow-data 58.4.1 y rustix 1.1.7, sin los fallos de RUSTSEC-2026-0442 y -0486.
  serde y otros crates retirados de crates.io pasan a su versión vigente. Las
  excepciones de `deny.toml` se revisaron: salen seis que ya no hacían falta y
  entran, con su motivo, los avisos sin versión corregida compatible (`chrono`,
  `chrono-tz`, `humantime` y los de la familia `zbus`).
- calamine 0.41.0: un .xls, .xlsb u .ods manipulado podía cerrar Columnia o
  agotar la memoria (RUSTSEC-2026-0628). Suben también zip 9.10.1, duckdb
  1.10506.1, tauri 2.13.1, tauri-plugin-updater 2.14.1, serde_json, url, rustls
  y otros crates indirectos con avisos publicados desde noviembre.
- vite 8.4.6 y parse5 8.1.1 en el lockfile, con los arreglos de
  GHSA-p4f5-76q4-ffq7 y GHSA-wp8c-jm64-5g84 (solo herramientas de desarrollo;
  no llegan al instalador).
- `rusqlite` 0.41.1, que trae SQLite 3.54.1, sin el fallo de RUSTSEC-2026-0459
  al abrir una base junto a un `-wal` preparado (AUD-114).
- La casilla «Conectar sin cifrado si el servidor no lo ofrece» y el aviso de
  la confirmación ya no prometen que se cifre siempre que el servidor lo
  ofrezca: el cifrado es oportunista y alguien con acceso a la red puede
  forzar una conexión sin cifrar (AUD-115).
- La copia de la última tabla importada desde una base de datos ya no se queda
  en la carpeta de datos de la aplicación: se borra al arrancar, junto con los
  restos de una importación que se cortó a medias (AUD-020).
- Al conectar con un servidor remoto para leer una tabla, si se permitió
  conectar sin cifrado, o si SQL Server acepta cualquier certificado, la
  confirmación nativa lo avisa con el mismo texto que la entrega (AUD-008).
- Los campos de conexión (controlador, servidor, puerto, base y usuario)
  rechazan los caracteres invisibles que cambian la dirección del texto, que
  podían hacer que la confirmación mostrara un servidor distinto del real
  (AUD-100).
- `zstd` 0.13.4, `zstd-safe` 7.4.0 y `zstd-sys` 2.1.2, para leer Parquet
  comprimido con ZSTD sin los fallos de RUSTSEC-2026-0391, -0398, -0403 y
  -0410 (AUD-007).
- La confirmación nativa de una conexión dice, una cosa por línea, servidor,
  puerto, base de datos, usuario (o «tu usuario de Windows»), cifrado,
  certificado y controlador. Cada valor se corta a 100 caracteres y la
  contraseña nunca aparece. En PostgreSQL y MySQL avisa de que el certificado
  no se verifica. Al leer de SQL Server, Columnia pide una conexión de solo
  lectura (`ApplicationIntent=ReadOnly`), y el diálogo recomienda usar un
  usuario que solo pueda leer, que es la garantía real (AUD-003).
- Las conexiones con SQL Server, PostgreSQL y MySQL, en Cargar y en Entregar,
  solo se hacen con el formulario: desaparecen «Escribir la cadena ODBC» y los
  DSN. Columnia arma la cadena a partir de los campos, así que un usuario, una
  contraseña o un servidor con llaves o punto y coma ya no pueden añadir ni
  cambiar atributos, ni hacer que la confirmación muestre un servidor distinto
  del que se usa (AUD-002).
- Exportar a SQL Server (script T-SQL o paquete BULK INSERT) se detiene con un
  mensaje claro si una columna tiene un nombre vacío, de más de 128 caracteres
  o con un salto de línea; antes, un salto de línea en el nombre de una columna
  clave podía añadir una línea de SQL al comentario del script (AUD-001).
- DuckDB ya no instala ni carga extensiones por su cuenta en ninguna consulta,
  y el script T-SQL pasa a UTC las fechas con zona horaria sin la extensión ICU
  ni conexión a internet (AUD-005).
- calamine 0.38.0: un .xls o .xlsb malformado ya no puede cerrar Columnia ni
  agotar la memoria (RUSTSEC-2026-0436, AUD-004).
- vite 8.3.6, vitest 5.0.5 y undici 7.30.2 en el lockfile, con los arreglos de
  sus avisos (solo herramientas de desarrollo; no llegan al instalador)
  (AUD-006).
- .gitignore deja fuera los secretos típicos y los artefactos de publicación
  (.env, *.pem, *.key, *.pfx, *.p12, .tauri/ y *.sha256); .gitattributes ya
  fijaba LF desde OPS-03 (OPS-23).
- La comparación de dos revisiones en Preparar ya no muestra por nombre las
  columnas con datos personales: aparecen como «Columna personal 1», «Columna
  personal 2»…, también en sus reglas de calidad (LIM-16).
- La confirmación nativa de una conexión remota muestra el controlador ODBC y el
  usuario; Columnia rechaza un controlador con ruta de archivo y solo acepta
  controladores instalados en Windows (PROD-15).
- Verificado: abrir un preset de entrega que proponía reemplazar la tabla carga
  «Crear sin reemplazar» y pide elegir Reemplazar de nuevo en esa sesión
  (cubierto por la prueba de DeliveryPhase); el comentario de
  delivery_presets.rs sigue siendo cierto.
- source-map-js 1.2.2 en el lockfile (GHSA-68fv-2mgg-jv7q, solo herramientas
  de desarrollo: Vite, jsdom y la cobertura; no llega al instalador).
- El escaneo de secretos falla si git no puede listar los archivos (en vez de
  aprobar con cero archivos) y revisa los archivos con tildes en el nombre.
- La política «sin red oculta» detecta más vías de salida (sendBeacon,
  WebTransport, WebRTC, imágenes, importaciones remotas, accesos calculados y
  sockets de Rust), revisa index.html, build.rs y las dependencias de
  Cargo.toml, solo admite 'unsafe-inline' en estilos y limita la excepción del
  actualizador a su módulo.
- Los gates del actualizador exigen que el manifiesto anuncie la versión que se
  publica (sin downgrades), que el instalador esté en un host permitido y que la
  descarga no supere un tamaño máximo; la clave pública alternativa solo se
  admite en la prueba de contrato.
- El escaneo de secretos reconoce tokens con guion (Slack, Anthropic, OpenAI),
  la clave privada de firma del actualizador, claves cifradas y archivos .env,
  revisa cualquier archivo de texto (no solo una lista de extensiones) y tiene
  pruebas con un ejemplo de cada formato.
- La protección «hash» de Entregar usa una sal aleatoria nueva en cada
  exportación: el hash de un teléfono o un correo ya no se puede adivinar
  probando valores. Las dos rutas de exportación dan el mismo resultado con la
  misma sal, y la interfaz la presenta como seudonimización (SEG-02).
- T10-14: una entrega ODBC en modo «Añadir filas» ya no duplica datos sin
  avisar. Si el mismo dataset ya se añadió a esa tabla, o si una entrega
  anterior no llegó a confirmar si se guardó, Columnia lo dice en un diálogo de
  Windows y solo continúa si lo confirmas. El registro local guarda únicamente
  huellas SHA-256, sin la cadena de conexión. Además, las filas se envían en
  lotes de hasta 500 en lugar de una por una.
- T10-05 (seguimiento): el smoke nativo comprueba en la app real que cancelar la
  confirmación de una conexión remota impide llegar al controlador ODBC y que
  confirmarla sí llega. El dispatcher del probe lee sus peticiones como UTF-8;
  antes corrompía textos como «conexión».
- RV10: la entrega a SQL Server 2022 conserva booleanos, nulos, Unicode y
  saltos de línea desde un dataset en memoria y desde una fuente incremental.
  La prueba de round-trip ya no pasa a minúsculas el texto que devuelve SQL
  Server.
- T10-15: si una operación falla de forma inesperada, Columnia ya no queda
  bloqueada hasta reiniciar: recupera el último estado publicado y guarda un
  informe local mínimo en `crash-reports/` sin datos ni rutas.
- T10-22: el estado vigente de `CONTEXTO.md` pasa de 4.190 a 432 palabras con las
  cifras del último gate Full, y ninguna celda de la cola vigente supera 80
  palabras. El texto completo se trasladó sin cambios a
  `docs/archive/2026-09/historial-verificacion.md`, con tabla de traslado.
- T10-30: el perfil Full de `tools/check.ps1` ejecuta también el escaneo de
  secretos, la política de red y los E2E (Release y Package ya cubrían los
  escaneos en la auditoría de cadena de suministro y ahora también los E2E). Las
  pruebas Rust siguen en `cargo test --lib`: los binarios no tienen pruebas y
  `--all-targets` duplica el manifiesto de Windows al enlazarlos.
- Presupuesto del bundle frontend: el total raw sube de 800 a 832 KiB en
  `tools/check-bundle.mjs` por decisión explícita, para «Personalizar» en
  Explorar (el margen previo era de 479 bytes). El límite gzip de 240 KiB no
  cambia.
- Presupuesto del bundle frontend: el total raw sube de 768 a 800 KiB en
  `tools/check-bundle.mjs` y en la línea base de rendimiento. Los cambios del
  Tier 10 lo llevaron a 788.352 bytes (el margen previo era de 824 bytes); el
  límite gzip de 240 KiB no cambia y el total queda en 194.082 bytes.
- T10-12 (seguimiento): la detección de columnas personales de Entregar vive en
  `personalDataColumnNames` (`deliveryModel.ts`) con prueba propia; el cálculo en
  línea de `App.tsx` había bajado su cobertura de ramas a 74,53 %, bajo el umbral
  de 75 % del gate Full.
- T10-33: los mensajes de error ODBC ocultan también las contraseñas entre
  llaves que contienen `;` y los tokens de acceso de la cadena de conexión.
- T10-05: antes de conectarse a una base de datos remota, Columnia pide confirmar
  el destino (tipo de base, servidor, tabla y política) en un diálogo de Windows.
  La interfaz no puede saltarse esa confirmación, y se recuerda durante la sesión
  para el mismo destino.
- T10-06: el preflight ODBC bloquea la entrega a un servidor remoto si la
  cadena de conexión no exige cifrado (`Encrypt=yes`, `sslmode=require` o
  `SSLMODE=REQUIRED`); si se desactiva expresamente o se acepta cualquier
  certificado, lo muestra como advertencia. El texto está pendiente de
  revisión legal.
- T10-04: la conexión DuckDB que ejecuta las consultas escritas en Revisar solo
  puede leer los archivos del dataset activo, del comparado y su carpeta
  temporal; queda sin acceso a otros archivos locales ni a la red, sin
  instalar ni cargar extensiones, y con la configuración bloqueada.
- T10-03: la consulta SQL local con DuckDB ya no reenvía el texto original del
  filtro ni de la agrupación: Columnia los reconstruye a partir de lo validado,
  con identificadores entre comillas y literales re-escapados. Un literal debe
  ser un único valor entre comillas, un número o un booleano; cualquier otra
  cosa se rechaza con un mensaje claro.

### Cambiado

- Entregar empieza en «CSV para Excel», el que Excel en español abre bien.
- Las tablas escriben los decimales con coma, y «Así quedarán tus datos» ya no
  marca como cambio que «4,25» pase a ser el número 4,25.
- Limpiar trae marcado unir valores que solo cambian en mayúsculas o espacios. Si
  hay una tilde de por medio, sigue sin marcar.
- Gráficos junta en una barra «Cali» y «cali», como ya hacían el informe y Power BI.
- Guardar un proyecto sin cambios en los datos ya no crea otra versión: cambiar de
  pantalla o de filtro expulsaba las versiones útiles.
- «Convertir y continuar» abre el archivo de Excel para Windows sin un segundo
  diálogo, si no hay otra duda. Unos acentos rotos en las celdas tampoco paran ya
  la carga, porque Limpiar los corrige.
- La tabla y las claves escritas en los formatos SQL siguen ahí al volver a
  Entregar. La conexión no: lleva contraseña.
- Recortar espacios quita también los caracteres invisibles que copian algunas webs.
- Gráficos y el informe ofrecen solo medidas con sentido: sin sumar años, códigos,
  números de factura ni edades, y sin comparar por números continuos. Empiezan
  por el dinero y los sueldos, y «Más» enseña las seis primeras, con «Ver todas».
- La vista previa del informe escribe los números como el resto de Columnia
  (5.162.502), y los años van sin punto de miles. En Power BI el formato sigue la
  región de Windows.
- Los meses, días de la semana, trimestres, años y horas salen en su orden en
  Gráficos. En el informe, solo si caben todas las barras.
- «Ver» nombra todas las columnas que cambian y los textos que cuentan como «sin
  dato», con sus celdas.
- Los mensajes dejan de usar términos técnicos como «source-backed», «snapshot» o
  «dataset».
- Un CSV con coma decimal se abre sin preguntar, porque Limpiar ya sabe leerla.
  Cargar solo pregunta si todas las comas de una columna podrían ser también de
  miles, como «1,234».
- Un proyecto guardado con un análisis anterior a esta versión lo vuelve a
  calcular al abrirse, y así Limpiar propone también lo que ha aprendido desde
  entonces.
- Logo nuevo: una tabla con su columna central en ámbar. El icono de Windows y
  la barra lateral usan ahora el mismo dibujo; antes eran dos distintos.
- Limpiar reconoce más formas de decir «sin dato»: «sin información», «no aplica»,
  «no informado», «no especificado», «n.d.», «s.d.» y los errores de Excel como
  «#N/D», «#¡VALOR!» o «#¡DIV/0!».
- «Diagnóstico» se lee de un vistazo: qué parte de las celdas tiene dato de verdad
  (los «N/A» cuentan como huecos), qué problemas hay, una sola tabla por columna
  y solo los gráficos que añaden algo. Desaparecen los que repetían las cifras de
  la tabla, y los títulos son más cortos («Filas por ciudad»).
- Textos más breves en «Corregir columna por columna», la consulta SQL y las
  confirmaciones; el resultado de aplicar y la versión actual del historial
  destacan más.
- El «Resumen» del informe de Power BI enseña lo importante en una sola
  página: hasta cinco cifras, escritas enteras, la evolución por fecha y hasta cuatro
  comparaciones. Cada gráfico lleva un título de una línea, hay como mucho un
  anillo y el diálogo dice qué columnas no salen.
- En los títulos de los informes, los nombres de columna frecuentes en inglés
  salen en español, y con sus tildes.
- Los informes de Power BI tienen gráficos más trabajados y nombres más cortos.
  Cada título dice lo que se ve («Total por ciudad») y, salvo en «Resumen»,
  debajo dice cómo se calcula («Suma, de mayor a menor»). La página lleva
  cabecera, fondo y tarjetas; el tiempo se dibuja como área con su escala; las
  barras muestran su valor y se oscurecen con él, y de 3 a 6 partes de un total
  se ven como un anillo. La vista previa y Power BI usan los mismos colores.
- La interfaz tiene un acabado nuevo, inspirado en macOS, en todas las pantallas
  y temas: barra lateral flotante y clara, botones en cápsula, menú «Más»
  translúcido con iconos, trabajo en tarjetas, un color por tipo de cambio,
  desplegables con flecha propia y tablas más limpias. Las funciones y los
  textos no cambian.

### Corregido

- La consulta SQL daba los valores de otra columna si dos nombres solo se
  distinguían por las mayúsculas («total» y «Total», o «ciudad» y «Ciudad» al unir
  dos archivos): DuckDB las confunde. Ahora la resuelve el otro motor si puede; si
  no, como con `ORDER BY`, dice qué nombre hay que cambiar.
- `ORDER BY total` con `SUM(total) AS Total` decía que la columna no estaba en el
  resultado.
- Lo que Limpiar iba a rellenar se calculaba contando las filas de total que también
  iba a quitar: enseñaba otra mediana y más nulos de los que después rellenaba.
- Una tarea guardada tras quitar solo totales, acentos rotos o columnas vacías
  olvidaba lo que dejaste sin marcar y volvía a traerlo marcado.
- En Gráficos, con «Cali» filtrada, la barra dejaba de verse marcada si otro filtro
  hacía que se llamara «cali», y pulsarla no quitaba el filtro.
- Al añadir el mes nuevo con Combinar, su fila «Total» entraba como una venta más y
  doblaba ese mes sin avisar. Ahora, si tus datos ya no llevan totales, se deja
  fuera la que suma exactamente las demás, y Combinar lo dice antes de añadir.
- Tras combinar archivos pequeños, Limpiar dejaba de buscar totales y de enseñar
  «Así quedarán tus datos»: trataba el resultado como un archivo enorme.
- «Así quedarán tus datos» enseña también los acentos corregidos.
- Limpiar ya no cuenta los nulos de una columna vacía, que la propuesta quita,
  entre los que decides tú.
- La consulta SQL encuentra las columnas aunque no escribas igual las mayúsculas o
  las tildes («poblacion» por «Población») y admite nombres con tilde sin comillas.
  Si dos columnas solo se distinguen en eso, pide el nombre exacto.
- El resultado de una consulta dice qué filas se ven de cuántas, en vez de
  «truncado por LIMIT».
- Gráficos escribe con coma los valores decimales de las barras y los filtros
  («0,105»), como las tablas.
- Escape cierra siempre los diálogos: en Consulta SQL dejaba de funcionar después
  de ejecutar una consulta.
- Combinar no dejaba añadir filas, unir ni resolver conflictos con un CSV o un
  Excel: siempre decía «El archivo comparado cambió». Solo funcionaba con Parquet.
- «CSV para Excel» escribía punto decimal en cualquier archivo con cambios («4.25»
  con separador «;»), y Excel en español lo leía como texto o como fecha. También
  escribe las fechas de un Excel sin «T00:00:00.000».
- «Deshacer» desde el resultado de una tarea quita la limpieza y la receta;
  antes solo la receta. «Rehacer» devuelve las dos, y «Cancelar» entre una y otra
  ya no aplica la receta.
- Las fechas de un Excel se cargan como fechas y las horas como «08:30:00», no como
  «1899-12-31 08:30:00».
- Un CSV con «sep=;» en la primera línea o con una comilla suelta («5" tubo») se abre
  bien. Los JSON conservan el orden de sus columnas.
- Un encabezado repetido se llama «total_2» y no «total_duplicated_0».
- El informe compara también el último mes si a los datos les falta algún día, y
  acepta series con un dato al mes.
- El aviso «se suma varias veces» cuenta bien cuando hay filas sin identificador, y
  se avisa de unos pocos importes enormes aunque sean más de uno de cada mil.
- El informe de Power BI se guarda con el proyecto aunque el formato elegido sea otro.
- Limpiar reconoce negativos como «$(1,250.00)» y repara también los acentos rotos en
  mayúsculas, «º», «¿» y «€».
- Diagnóstico lee «01-02-26» como 2026 y no como el año 1.
- El script T-SQL avisa si dos columnas solo se distinguen en mayúsculas: SQL Server
  las rechaza.
- Limpiar ya no ofrece «Ver qué más se puede mejorar» cuando no queda nada.
- Entregar rechazaba las reglas de calidad que volvían de una tarea reutilizable o
  de un proyecto («el operador solo aplica a column_compare») y no dejaba
  exportar.
- Los filtros del informe de Power BI ya no ofrecen «(En blanco)»: los gráficos
  dejan fuera esas filas, así que elegirlo los vaciaba. El gráfico sigue diciendo
  cuántas filas no tienen el dato.
- Limpiar convierte a número las cantidades cuyo nombre empieza por «num», como
  «num_executed_instructions» o «NumCompaniesWorked», que tomaba por códigos.
  «num_factura» y parecidos siguen como texto.
- El informe de Power BI ya no enseña el total de lo que se promedia: «Total de
  precio», sumando el precio de cada coche, salía en miles de millones sin
  significar nada. Tampoco suma los años de cada empleado, ni promedia distritos
  o columnas con un solo valor.
- Cargar ya no enseña un instante «Reutilizar una tarea» cuando no hay ninguna
  tarea guardada.
- `supply-chain:check` ya no cuenta un aviso «sin mantenimiento» y otro de
  memoria cuando no hay ninguno.
- En Limpiar, la tabla de «Ver» ya no se sale de su tarjeta ni queda debajo de
  «Así quedarán tus datos».
- Una columna con cifras como «1.234» o «12.500» ya no se convierte sola en 1,234
  y 12,5. Si ninguna cifra aclara si el punto separa miles o decimales, se queda
  como texto y Columnia pregunta cómo leerla al volver a cargar.
- Entregar ya no propone la regla «sin nulos» en una columna con marcadores como
  «N/A»: la regla se cumplía aunque faltaran datos.
- Los histogramas de columnas con pocos números enteros (1 a 9) dibujan una barra
  por número y ya no muestran huecos que no existen.
- En el informe de Power BI, la cifra de la barra más larga ya no queda dentro de
  la barra, donde no se leía.
- En la consulta SQL, la nota de DuckDB solo aparece al elegir ese motor.
- Las reglas de calidad que propone Entregar se recalculan cada vez que cambian
  los datos. Antes se quedaban las de antes de limpiar: si la limpieza
  convertía «sin dato» en vacíos, la regla «sin vacíos» fallaba y bloqueaba la
  exportación. Las reglas que edita la persona, y las guardadas en un proyecto
  o una tarea, no cambian.
- Un libro de Excel se carga entero aunque el programa que lo creó declare mal
  el rango de la hoja o no lo declare. Antes se perdían sin aviso las filas y
  columnas de fuera de ese rango (por ejemplo, 99 filas de 4999).
- Columnia ya no da por guardado un cambio que el guardado automático todavía no
  guardó: si se cierra la ventana o se cambia de dataset mientras espera, guarda
  o se canceló, pregunta antes. La barra dice «Guardado pendiente» o «Guardado
  cancelado», y en ese último caso ofrece «Guardar proyecto». Un cambio hecho al
  terminar un guardado automático ya no se queda sin el suyo.
- Restaurar una versión de un proyecto pregunta antes si hay cambios sin guardar.
- Al eliminar el proyecto abierto, sus datos siguen en pantalla y ahora cuentan
  como trabajo sin guardar: Columnia avisa antes de perderlos.
- Un proyecto de 512 MiB o más sin historial se lee desde su propia versión
  guardada, y Columnia ya no borra ese archivo mientras está en uso: ni al
  retirar versiones antiguas ni al eliminar el proyecto. Se limpia en un
  arranque posterior.
- Si el último cambio no cabe en el historial, exportar, entregar a una base de
  datos, consultar, comparar, combinar y pasar de página usan ese cambio. Antes
  usaban la versión anterior, distinta de la que estaba en pantalla.
- La entrega directa a una base de datos envía los decimales completos. Antes,
  con los datos en memoria, los redondeaba a unas siete cifras (1234567,89
  llegaba como 1234600).
- Preparar ya no llama «Origen» a la versión más antigua que conserva el
  historial: con archivos grandes se retiran las primeras versiones para no
  pasar de 12 ni de 1 GiB, y entonces la lista numera «Versión N» y dice que el
  origen se retiró. «Rellenar nulos» de una columna nombra la columna
  («Rellenar nulos de cpu_usage»), así varias versiones seguidas se distinguen.
- Un cambio de Preparar que no toca ninguna celda ya no ofrece «Deshacer» (que
  deshacía el cambio anterior), no repite el resumen del cambio anterior en
  «Último resultado» y no marca Revisar ni Entregar como pendientes.
- Revisar dice, dentro de la página, que sus cifras son de la versión actual
  cuando Preparar cambió los datos, y qué versión es.
- El histograma de Explorar ya no muestra una barra de desplazamiento vertical.
- Entregar no da por elegido «Exportar sin validar» mientras propone
  comprobaciones: queda sin elegir hasta que se marca, y al marcarlo la
  propuesta desaparece.
- Las cifras salen siempre en formato español («12.400», «50,0%»), también en
  un Windows en inglés, donde antes aparecían «12,400» o «50.0%» dentro de una
  interfaz solo en español (tercera crítica de diseño del 2026-11-14).
- Preparar: las columnas con fechas que se leen de dos formas ya no recomiendan
  «Convertir a fecha», que el motor no aplicaba, y las columnas identificadoras
  ya no recomiendan eliminarse: se señalan como probable clave de la tabla.
  «Corregir columna por columna» ordena las filas por gravedad bajo subtítulos,
  el botón «Aplicar» muestra el progreso sin apagarse, un solo verbo
  («Eliminar») para quitar columnas y rellenar confirma sin estilo de peligro.
- Revisar: «Distribución numérica» ya no desborda a 320 px ni recorta el nombre
  de la columna; las cifras de nulos coinciden con las de la propuesta y dicen
  cuántas son marcadores; un aviso nuevo señala las columnas que se rellenan
  con valores como -999. La comparación abierta ya no compite con «Ver cambios
  propuestos» y «Completitud por columna» solo muestra las columnas
  incompletas.
- Entregar: con un contrato fallido, «Vas a exportar» dice «N reglas
  incumplidas» y no se oyen dos anuncios a la vez; tras reemplazar una tabla,
  el resultado dice cuántas filas se borraron y el motivo explica que ya se
  escribió. «Reemplazar» usa un botón de peligro sobrio y «Validar calidad» solo
  dice «Recomendado» si Columnia propone comprobaciones.
- Explorar: «Quitar filtros» y «Volver a lo automático» se pueden deshacer, el
  anuncio con «Deshacer» ya no mueve «Personalizar», cada gráfico de barras
  dice que cuenta filas por valor y las marcas del eje usan pasos redondos.
- Cargar: el apartado de fechas aparece justo bajo su aviso, el diálogo dice
  «Nada se carga hasta que confirmes» si no hay dataset, «Traer tabla» pasa a
  «Leer tabla» y, con un dataset cargado, «Cambiar de datos» va plegado.
- Entregar ya no repite un reemplazo de un clic (segunda crítica de diseño del
  2026-11-14): tras escribir en una base de datos el botón conserva su verbo y
  objeto pero queda bloqueado hasta volver a analizar y, con «Reemplazar»,
  volver a confirmar; «Exportar otra copia» queda solo para archivos. La
  confirmación de reemplazo solo se da tras el análisis, que ahora cuenta las
  filas de la tabla existente («se borrarán sus N filas»), y el resultado dice
  si se reemplazó, se añadió o se creó la tabla. Un contrato fallido lleva el
  foco a su título y ofrece «Corregir en Preparar»; plurales y porcentajes
  correctos, «Exportar a PostgreSQL/MySQL» y el nombre real de la tabla en el
  resumen del script.
- Preparar: «Corregir columna por columna» muestra una fila por columna con
  algo que corregir y una sola acción recomendada; las alternativas se pliegan
  en «Otras opciones» y lo que toca varias columnas va en «En varias columnas».
  Una columna vacía o con 80 % o más de nulos solo se ofrece para eliminar, y
  «Desconocido» ya no rellena esas columnas ni las de números, fechas o sí/no
  guardados como texto (también en el motor, en memoria y por bloques).
  Rellenar pide confirmación con cifra y columnas, la cifra de nulos coincide
  con la de la propuesta, la propuesta se llama siempre «propuesta» y nombra la
  columna cuando es una sola, hay un solo «Deshacer» por zona, el primario
  bloqueado es un contorno discontinuo y, en una columna estrecha, el texto ya
  no reserva huecos de cientos de píxeles. Las etiquetas del historial dicen
  «Marcadores «sin dato» a nulo» y «Rellenar nulos».
- Revisar: «No se corrige solo» ya no cuenta los nulos que la propuesta
  rellena y sus acciones son enlaces de texto bajo la única primaria. «Más
  análisis y herramientas» tiene un solo nivel, sin la Consulta SQL duplicada
  de la barra superior; las columnas con marcadores «sin dato» lo indican en
  completitud, cobertura temporal y perfil. El análisis cancelado lleva
  «Reintentar análisis» dentro, y las tablas de cobertura temporal ya no
  provocan scroll horizontal a 320 px.
- Explorar: el histograma y la tendencia muestran siempre el rango completo y
  una línea con las filas del tramo enfocado o tocado; las marcas del eje caen
  en bordes de tramo, la tendencia dice su periodo con más filas y cambiar la
  medida o la fecha que quita un filtro ofrece «Deshacer».
- Cargar: el apartado de fechas del diálogo se abre solo si hay una columna con
  nombre de fecha, la zona vacía pierde la ilustración decorativa y la frase de
  los formatos se parte en dos.
- Cargar ya no dice cosas que no son verdad (crítica de diseño del
  2026-11-12). «Archivos recientes» cuenta «nombres recordados» y cada uno
  ofrece «Buscar en el equipo», con el nombre del archivo para los lectores de
  pantalla, en lugar de un «Elegir de nuevo» que prometía reabrirlo. El error
  al elegir un archivo aparece junto al botón, dice qué hacer y se retira al
  cambiar de fuente. Una tabla de base de datos se revisa por su nombre
  («Revisar la tabla dbo.Ventas», origen, filas leídas y «Cargar tabla») y no
  como un archivo Parquet; antes de traerla, una línea dice cuántas filas se
  leerán y de dónde, y el aviso de filas leídas ya no queda en pantalla si se
  cancela. El texto explica qué confirma el diálogo de Windows al conectar.
- Cargar habla con las palabras del oficio y sin jerga interna (crítica de
  diseño del 2026-11-12). El botón de la tarjeta «Archivo» se llama «Elegir
  archivo» («Elegir otro archivo» con un dataset cargado) y la pantalla se
  titula «Carga un dataset»; la zona de selección dice qué hacer y que el
  original no se modifica, y concreta qué archivos se leen por bloques (CSV,
  TSV, TXT y Parquet de 512 MiB o más). La estimación de memoria y disco deja
  de decir «source-backed», «snapshot», «materializar» y «admisión nativa»;
  los diálogos pierden «Preflight local», «cast ni mapeo» y el rótulo de
  encima del título, y el perfil guardado se llama siempre «perfil de
  importación». En «Reutilizar una tarea», la lista vacía explica qué guarda
  una tarea y «Preparar próxima importación» pasa a «Usar en la próxima
  importación», para no confundirse con la etapa Preparar. La barra lateral y
  la barra superior ya no hablan de «fuente local» ni de «un archivo» cuando
  también se puede cargar desde una base de datos.
- Cargar con un dataset ya cargado tiene una sola acción primaria,
  «Continuar a Revisar», con las cifras pegadas a la cabecera y debajo
  «Cambiar de datos»; «Elegir otro archivo» solo aparece con la tarjeta
  Archivo. Ctrl+O abre el selector. El error de elegir un archivo recibe el
  foco, el diálogo de revisión es más ancho y deja sus botones al pie, y una
  nota avisa si una columna con nombre de fecha va a cargarse como texto. Los
  ejemplos se listan como los recientes, los paneles que tardan en abrir dicen
  qué cargan y la tarjeta de opción enseña el foco entera, también en
  Entregar.
- Cambiar de motor en Cargar > Base de datos ya no borra la conexión: se
  conservan servidor, base de datos y usuario (y el puerto si no era el
  predeterminado) y se avisa de que la contraseña no se traslada. «Indica el
  servidor.» ya no aparece en un formulario sin tocar junto a «Completa la
  conexión para ver las tablas.».
- «Reutilizar una tarea» dice cuántas tareas hay, no enseña un formulario
  deshabilitado cuando aún no hay nada que guardar, y la confirmación de
  borrar lleva el foco a «Conservar» y se cancela con Esc.
- La lectura por bloques de 512 MiB o más incluye también JSON y Excel
  (.xlsx, .xlsb), no solo CSV, TSV y Parquet; lo dicen Cargar, el README y el
  glosario.
- Revisar ya no cambia el dataset (crítica de diseño del 2026-11-13). «Comparar
  con otro archivo» compara y enseña el resultado en solo lectura; unir,
  añadir las filas nuevas y resolver conflictos pasan a «Combinar con otro
  archivo», en Preparar, donde dicen antes qué quedará y qué se descarta y
  quedan como un paso del historial con «Deshacer». Unir reutiliza el archivo
  ya comparado (`join_dataset` acepta `fromComparison`) y los tipos de unión
  van en español con el término SQL entre paréntesis.
- Revisar tiene una sola lista de problemas y un bloque «No se corrige solo»
  (nulos, valores incompatibles, datos personales, coma decimal, valores no
  finitos), cada uno con su cifra y su acción; desaparecen el plan de
  prioridades y la vista rápida, que repetían el titular con otras cifras. El
  error del perfil lleva «Reintentar análisis» dentro, la hora ya no sale con
  doble punto, la completitud es texto, se quitan los rótulos sobre los
  títulos y «Valores atípicos (regla IQR)» sustituye a «outliers». Las tablas
  anchas ya no provocan scroll horizontal a 320 px.
- Explorar: el foco ya no se pierde al quitar filtros y se anuncia qué se
  quitó. Con filtros, la cabecera, el resumen y el pie dicen sobre cuántas
  filas cuentan, y el filtro de rango se lee como el tramo. La selección del
  histograma y la tendencia se marca con un contorno, las barras se recorren
  con flechas y en pantallas estrechas el eje se desplaza con las columnas.
  El estado vacío es un solo aviso con «Interpretar fechas en Preparar»;
  «Sin dato» pasa a «nulo» y el título es «Explora los datos».
- Entregar: antes de escribir en una base de datos, el resumen dice servidor,
  base de datos y autenticación; «Reemplazar la tabla» avisa de que borrará sus
  filas, pide su propia confirmación y su botón nombra la tabla y el servidor.
  El resumen completo va en flujo y solo el botón queda fijo, con un margen
  medido para que el foco no quede tapado. Al exportar, el foco va al
  resultado, que es una lista corta, y el botón pasa a «Exportar otra copia».
  «Conectar y escribir la tabla» propone el esquema del motor y una tabla con
  el nombre del archivo; un contrato fallido explica qué hacer y no repite la
  validación sin cambios. Textos: «Comprobación previa», «Configuraciones
  guardadas», «Paquete Columnia» e «incumplimientos».
- Preparar: con el historial al lado, las señales ya no se parten a una
  palabra por línea (la columna responde a su propio ancho). «Deshacer» una
  combinación recupera también el contrato, la receta, el perfil de
  importación, el origen, el historial SQL y el vínculo con el proyecto que se
  habían descartado, y las correcciones ya no borran la comparación: se
  recalcula sin volver a pedir el archivo (nuevo comando
  `refresh_dataset_comparison`). El foco va al resultado al aplicar y a
  «Rehacer» al deshacer; las correcciones destructivas dicen cuántas y cuáles;
  tras aplicar, «Continuar a Explorar» es la acción principal; se quitan los
  rótulos sobre los títulos y se explican IQR, acentos mal leídos y
  `[REDACTED]`.
- La mediana para rellenar vacíos de una columna entera con valores mayores que
  2^53 ya no se redondea al pasar por coma flotante: coincide con la de un dataset en
  memoria (AUD-111).
- Importar desde SQL Server una tabla con un texto mal codificado (un
  carácter UTF-16 incompleto) ya no termina con «La importación se interrumpió
  inesperadamente»: se traen todas las filas, el carácter se sustituye por �
  y el aviso dice en qué columnas pasó (AUD-104).
- Si un bloque de la comparación no trae las filas esperadas, el error lo dice
  así en lugar de afirmar que el snapshot cambió durante la lectura (AUD-106).
- La barra «Contando valores distintos» avanza también cuando el conteo se
  queda sin memoria y sigue columna a columna; antes se quedaba quieta
  (AUD-107).
- Si Columnia no puede comprobar qué controladores ODBC hay instalados, el
  formulario de conexión dice por qué, en lugar de pedir que instales un
  controlador que quizá ya tienes (AUD-027).
- Si escribes la conexión antes de que termine de cargarse la lista de
  controladores, la conexión ya queda lista al llegar el controlador; antes
  había que tocar otro campo (AUD-028).
- La cabecera de una columna decimal con todos los valores distintos (un
  importe, una medida) vuelve a mostrar su histograma; solo se oculta en los
  identificadores enteros o de texto (AUD-029).
- La leyenda de la conexión en Entregar dice «Conexión · SQL Server» (AUD-031).
- Cancelar el recuento de valores distintos o una consulta justo al empezar
  vuelve enseguida: la interrupción se repite hasta que DuckDB la atiende
  (AUD-032).
- Preparar un archivo grande ya no añade al historial una versión idéntica
  cuando la conversión de tipos, fechas y huecos no cambia nada (AUD-016).
- Una columna numérica con espacios Unicode en los bordes (por ejemplo, un
  espacio de no separación) se convierte y rellena igual en un archivo grande
  que en uno pequeño; antes, en el grande, la mediana fallaba (AUD-018).
- Si preparar un archivo grande falla por falta de espacio en disco o de
  memoria, se dice así en lugar de intentarlo en memoria sin avisar, y queda
  en el diagnóstico. Antes de empezar se comprueba que haya libre unas tres
  veces el tamaño del archivo (AUD-019).
- Cancelar una importación desde una base de datos devuelve el control enseguida
  aunque el servidor no responda, y la importación cancelada no guarda ni borra
  nada cuando por fin termina (AUD-103).
- Exportar a T-SQL o BULK INSERT con actualización por clave avisa, antes de
  elegir dónde guardar, si una columna clave está enmascarada o seudonimizada:
  sus valores ya no coincidirían con los del destino (AUD-021).
- Abrir un proyecto descarta la comparación y las copias de trabajo del archivo
  anterior, y las copias de una comparación se borran al arrancar si la
  aplicación se cerró de golpe (AUD-102).
- El script T-SQL escribe con exponente (`1e-40`, `1.5e300`) los números
  decimales muy grandes o muy pequeños. Antes salían con todas sus cifras y
  SQL Server rechazaba los de más de 38 dígitos (AUD-015).
- El perfil y «Validar contrato» de un CSV grande sin fila de encabezado
  usan los nombres generados (`column_1`, `column_2`…) y ya no fallan al
  final con «el snapshot Parquet cambió durante la lectura». Antes leían la
  primera fila de datos como encabezado (AUD-022).
- Cancelar el perfil mientras cuenta valores distintos responde enseguida
  también cuando el conteo se queda sin memoria y pasa a contar columna a
  columna. Antes esperaba a que terminara la cuenta entera (AUD-026).
- La tendencia numérica de un CSV grande sin fila de encabezado usa los
  nombres generados (`column_1`, `column_2`…). Antes leía la primera fila de
  datos como encabezado y fallaba (AUD-105).
- Exportar un CSV grande sin fila de encabezado conserva los nombres
  generados (`column_1`, `column_2`…) y todas las filas. Antes la primera fila
  de datos podía salir como encabezado (AUD-108).
- La vista previa con el perfil por columna deja ver filas también en ventanas
  bajas y con zoom: a 640 × 370 (zoom 200 %) se ven tres filas bajo la cabecera,
  donde antes no se veía ninguna, y a 1280 × 800, seis (AUD-044).
- El anillo de foco de la barra lateral se distingue también en los temas
  Papel, Océano y Pizarra: ahora contrasta más de 7:1 con la barra en los
  cinco temas (AUD-045).
- En Cargar › Base de datos, el foco ya no se pierde al pulsar «Ver tablas» o
  «Traer …»: se queda en el botón mientras trabaja y después pasa a la lista
  de tablas, al resultado o al error, que además se anuncian (AUD-046).
- En Entregar, el editor de reglas de calidad se reparte en varias líneas y ya
  no se mete bajo el panel de exportación en ventanas de 1180 px o más
  (AUD-047).
- En la consulta SQL, el encabezado fijo del panel ya no tapa el control que
  recibe el foco al recorrerlo con el teclado (AUD-048).
- Exportar con privacidad («Enmascarar» o «Seudonimizar») un CSV grande sin
  fila de encabezado conserva los nombres generados (`column_1`, `column_2`…)
  y la primera fila de datos. Antes esa fila podía tomarse como encabezado
  (AUD-112).
- En la vista previa, una columna de textos largos ya no ensancha la tabla
  hasta hacerla ilegible: cada celda se corta a unos 36 caracteres, muestra el
  valor completo al pasar el ratón y se despliega al recibir el foco. Lo mismo
  en la muestra importada y en el resultado de la consulta SQL (AUD-056).
- En Preparar, Deshacer y Rehacer están arriba del historial y se ven aunque
  haya muchas versiones, y tras aplicar un cambio aparece arriba una línea con
  el resultado y «Deshacer», también en ventanas estrechas donde el historial
  queda al final de la página (AUD-057).
- Importar una tabla grande desde una base de datos ya no carga la tabla entera
  en memoria: las filas se guardan por lotes según llegan. 5.000.000 de filas
  por 20 columnas se importan sin superar unos 110 MB, y el límite de 2 GiB de
  texto desaparece. Una tabla de más de 2.000 columnas, o un servidor que
  lista más de 100.000 tablas, se rechazan con un mensaje claro (AUD-012).
- Las tablas y esquemas con tildes, `ñ` u otros caracteres fuera del alfabeto
  inglés (`Año`, `Ventas_ñ.Pedidos`) aparecen en «Ver tablas» con su nombre
  exacto y se pueden importar. Antes podían desaparecer de la lista o quedar
  sin esquema (AUD-024).
- En Entregar, si rellenas la conexión de una base de datos, pasas a un formato
  de archivo y vuelves, la conexión anterior ya no sigue guardada a escondidas
  con el formulario vacío: hay que volver a escribirla antes de analizar
  (AUD-023).
- Importar otra tabla desde una base de datos ya no borra el archivo del
  dataset que estás usando antes de que confirmes. Las importaciones anteriores
  solo se borran cuando la nueva está guardada, así que un fallo al escribir no
  hace perder nada (AUD-011).
- «Ver tablas» falla con un mensaje a los 45 s como mucho si el servidor no
  responde a la lista de tablas, y Cancelar devuelve el formulario al momento,
  aunque el controlador siga esperando (AUD-013).
- La copia de trabajo del perfil y la del índice de conflictos ya no se quedan
  en la carpeta temporal de Windows después de cerrar Columnia: se borran al
  salir y al cargar otro archivo, y si el proceso se cierra de golpe, el
  siguiente arranque las limpia (AUD-010).
- Explorar un CSV grande ya analizado lee la copia de trabajo que hizo el
  perfil en lugar de volver a interpretar el CSV (2019-Oct: de unos 55 s a
  pocos segundos), y un segundo perfil del mismo archivo se ahorra la copia.
  Si el archivo cambia, se vuelve a leer. El primer cambio guarda en el
  historial esa misma copia como versión de partida en lugar de convertir el
  CSV otra vez, y los marcadores que aparecen una sola vez se buscan en todas
  las columnas con una sola lectura del archivo, no una por columna (2019-Oct:
  «Revisando el archivo» de 47 s a 20 s). Aplicar la propuesta también lee
  esa copia en lugar del CSV: con 6 millones de filas, de unos 26 s a unos
  15 s; en 2019-Nov, de 427 s a 387 s. Si otro análisis reemplaza la copia
  mientras se usa, la operación en curso conserva la suya (REN-14).
- La propuesta de Preparar se aplica entera en disco a un archivo grande:
  convertir a número, convertir a fecha y rellenar huecos siguen las mismas
  reglas que en memoria y se hacen bloque a bloque después de las correcciones
  de DuckDB; antes las fechas y los rellenos obligaban a cargar el archivo
  (REN-14).
- «Convertir a número» convierte un decimal largo que un `f64` guarda exacto
  (`54.88135039273247`); antes exigía 15 cifras como máximo y en vmCloud la
  propuesta anunciaba 6 columnas y no convertía ninguna. Un código de 20
  dígitos o una fracción más larga siguen como texto (FUN-57, REN-14).
- En un archivo grande, «Convertir a número» de la propuesta de Preparar se
  hace en disco con DuckDB, con las mismas reglas que en memoria (enteros,
  enteros escritos como decimal, decimales de hasta 15 cifras; los códigos con
  cero inicial y las columnas mezcladas siguen como texto). Antes obligaba a
  cargar el archivo entero y fallaba por falta de RAM (2019-Oct pedía 21,9 GB).
  La simulación de la propuesta ya no intenta cargar un archivo grande en
  memoria. Quitar duplicados de un archivo grande puede usar como disco
  temporal la mitad del espacio libre (entre 8 y 64 GiB) y 1 GB de memoria en
  DuckDB: con el límite fijo de 8 GB fallaba. La propuesta completa de
  2019-Oct (marcadores, número y 30.220 duplicados) ya se aplica, en 262 s:
  las columnas que las correcciones no cambian se leen tal cual y los
  duplicados se quitan agrupando por todas las columnas (REN-14).

- Cuando una operación sobre un archivo grande abandona la ruta que lee desde
  disco y pasa a la de memoria, Columnia anota la operación y el tipo de error
  del motor (por ejemplo «conversion» u «out-of-memory»), nunca el mensaje ni
  valores; las últimas veinte anotaciones se incluyen al guardar el informe de
  diagnóstico.
- Catálogos locales: antes de actualizar el catálogo de proyectos a un esquema
  nuevo, Columnia guarda una copia (projects.sqlite3.v<N>.bak) que la versión
  anterior puede abrir; dos tareas reutilizables ya no pueden llamarse igual
  (sin distinguir mayúsculas), como ya pasaba con los presets, y un fallo al
  guardar un preset ya no se presenta como nombre duplicado.
- Galería del README regenerada con la app real y datos sintéticos (2026-10-07):
  Cargar, Revisar, Preparar, Explorar y Entregar tienen captura nueva y el GIF
  recorre las cinco etapas; las plantillas Beta ya no miden un «Gate 2» activo
  ni prometen trabajar sobre una copia. Las capturas de vista previa y SQL local
  conservan su fecha anterior.
- Documentación al día: el README y el tutorial piden Rust 1.98.1, Node, npm y
  las Build Tools con su carga, presentan las cinco etapas (con Explorar) y
  dejan la beta como aparcada; CONTEXTO ya no cita scripts que no existen; las
  guías usan <versión> en los ejemplos y no hablan de Tier 8 ni de Gate 2 fuera
  de un bloque archivado; la guía de NVDA y el checklist cubren Explorar y
  Proyectos; el gate de documentación comprueba la versión de Rust, los npm run
  citados, las rutas entre backticks, las versiones de ejemplo y esas etiquetas
  retiradas.
- Compilación de release y política de dependencias: el perfil release usa LTO
  thin, una sola unidad de código y binarios sin símbolos (panic sigue en unwind
  para que los bloqueos envenenados se recuperen); columnia.exe pasa de 135,9 a
  122,1 MB y columnia-cli.exe de 118,7 a 105,6 MB, con una compilación completa
  de unos 22 minutos; deny.toml ya no ignora diez avisos que no corresponden a
  ningún crate del grafo.
- Pruebas del motor: los archivos temporales de las pruebas Rust se borran solos
  aunque una aserción falle (ya no quedan miles de CSV en %TEMP%), y la carpeta
  de historial que dejaba una apertura de proyecto fallida, con las copias de
  sus versiones, se borra al instante; las seis pruebas con datos del tamaño de
  un límite tardan menos de 0,05 s cada una (medido y documentado); las fechas
  se comprueban por valor, incluida 03/04/2025 con día/mes y mes/día, y el
  resultado de una receta tiene campos con nombre en lugar de una tupla de 21
  posiciones.
- Robustez y textos de Cargar, Revisar y Preparar: si el renderer de WebView2
  cae, Columnia deja un informe en crash-reports y vuelve a mostrar la interfaz;
  si cae el proceso del navegador, también deja el informe y cierra la
  instancia, de modo que un nuevo arranque no queda atrapado en una ventana
  inexistente (verificado matando ambos procesos en la app real); un CSV pequeño
  ya no avisa de muestra truncada, un CSV vacío da un mensaje en español, los
  años se leen «2013» también en las tablas de Revisar y no aparece «-0»; la
  consola SQL y las vistas previas muestran los decimales completos; Parquet y
  JSON se cargan con un solo clic; los contadores concuerdan en singular («1
  fila», «1 columna»); un archivo con «;» y una fila corta ya no se lee como una
  sola columna, una fila con campos de más se explica como tal en vez de ofrecer
  una conversión de codificación, y un archivo UTF-16 ya no recibe esa oferta.
- Documentación y gates de distribución: una fase de reinicio de la sonda de
  proyectos ya no arranca sin el respaldo del appdata que hace
  probe-webview2-restart.ps1; README, CONTRIBUTING y SECURITY dicen lo mismo
  (proyecto personal, reportes en el repositorio, sin pull requests externos,
  vulnerabilidades por el canal privado) y el gate de documentación lo
  comprueba; el CHANGELOG explica qué es «sistema anterior», ya no afirma una
  política de símbolos de release que no existe y sus dos líneas con barras
  invertidas se leen bien; el gate legal trata «ninguno», «por definir», «-» y
  listas como ["pending"] como decisiones sin resolver, exige una fecha de
  revisión real y no futura, y funciona fuera de Windows.
- Instalador y scripts de publicación: solo se genera el instalador NSIS por
  usuario y en español (el MSI instalaba por máquina y en inglés), y el contrato
  del instalador lo exige; las excepciones de cargo audit salen de deny.toml con
  su motivo y el resumen de supply chain dice «aprobado con omisiones» cuando
  falta una herramienta; release.ps1 documenta que -DryRun no es una simulación,
  al fallar imprime «Reporte: …» y sale con 1, parte cada paso de un código de
  salida limpio y comprueba el generador del manifiesto; el reporte de check.ps1
  vuelve a leer git al terminar y marca dirty si el árbol o el commit cambiaron
  durante el gate, y avisa de que el smoke del instalador escribe en HKCU; los
  benchmarks terminan todo el árbol de procesos al vencer el tiempo, informan
  primero del código de salida, leen las fechas sin desplazarlas en PowerShell 7
  y nombran la evidencia ilegible.
- Sondas y scripts de publicación: el filtro de privacidad del resumen Beta
  detecta rutas UNC con cualquier host y ya no confunde una URL con una ruta; la
  matriz incremental solo acepta pruebas #[test] activas y ejecuta cada una por
  su nombre exacto exigiendo «1 passed»; el test de fixtures Beta se llama por
  lo que comprueba (npm run beta:fixtures:check); la sonda de selectores nativos
  sale con código 1 si el resultado no es passed y admite datasets de cualquier
  número de columnas; los scripts de PowerShell con tildes llevan BOM y leen sus
  archivos como UTF-8, de modo que Windows PowerShell 5.1 muestra «está» en
  lugar de «estÃ¡»; release.ps1 vuelve a leer tauri.conf.json (la ruta tenía un
  tabulador); el manifiesto del updater toma las notas de la sección ##
  [versión] del CHANGELOG y falla si no existe.
- Gates y SBOM: el SBOM vuelve a incluir los paquetes npm (en Windows PowerShell
  5.1 el JSON del extractor llegaba anidado y se descartaban todos) y marca con
  scope required lo que lleva el instalador de Windows y con excluded lo de
  desarrollo y otras plataformas; la batería de ida y vuelta cuenta como fallida
  una sonda que solo sale con código distinto de cero; la preparación de la RC
  Beta escribe UTF-8 sin BOM y cuenta los archivos sin seguimiento; el gate de
  documentación comprueba la estructura de los documentos Beta y no su
  redacción; el contrato del updater cubre otra clave pública y un SHA distinto
  con firma válida, y se ejecuta también con node --test.
- Gates y herramientas más estrictos: el updater verifica la firma del
  comentario de confianza y la política de claves exige textos no vacíos; el
  probe de selectores ya no deja capturas ni Parquet con datos del usuario en
  %TEMP%; check-bundle mide todos los recursos, rechaza source maps, nombra la
  opción que falta y no cuenta como producido un artefacto que solo cambió de
  fecha; la cobertura Rust agrupa solo directorios que son módulos y distingue
  un módulo sin líneas; la ficha de dependencias lee tablas, workspace y
  git/path; la evidencia de red conserva las últimas cinco ejecuciones; la vista
  previa de accesibilidad usa --strictPort; pub_date toma la fecha del
  artefacto; check-retired-brand informa la línea real; mensaje de gobernanza y
  plantillas de GitHub al día.
- Pruebas de Cargar: las de LoadPhase vuelven a estar todas dentro de su
  `describe`; cada función exportada del modelo de Cargar tiene prueba propia,
  una de ellas fija que el prefijo de codificación heredada coincide con el de
  Rust, y los recientes prueban la fecha sin `Intl` y los nombres con otras
  mayúsculas (QA-37, QA-38).
- Cargar: una tarea reutilizable se puede eliminar desde el panel tras
  confirmarlo; su privacidad se lee en palabras («columnas personales
  enmascaradas»); la vista previa con encabezados repetidos ya no duplica claves
  de React; el texto de formatos y el aviso de lectura por bloques citan el
  umbral real de carga en memoria; los errores de tareas ocultan rutas UNC y
  conservan el motivo (ya cubierto por TXT-02); se quitan 92 exportaciones sin
  uso y un paso del check las vigila (COD-10, LIM-03, PROD-07, SEG-07, TXT-04,
  TXT-13).
- `npm run build` comprueba también los tipos de los E2E y de
  `playwright.config.ts`: un error de tipos en un spec rompe el build (QA-31).
- Calidad del frontend: el indicador dice «Motor local listo» solo cuando el
  motor respondió y los catálogos esperan a esa respuesta; `npm run lint` falla
  con cualquier aviso, revisa dependencias de efectos, refs leídos al renderizar
  y la categoría `suspicious` (los casos intencionados quedan justificados en
  línea y los valores «último» usan `useLatest`); el código de la app compila
  con `noUncheckedIndexedAccess`; los E2E y su instalador declaran el mismo
  navegador (Edge, el motor de WebView2) sin rama de CI; el contrato IPC compara
  las variantes de los enums compartidos y el puente de datasets tiene el 100 %
  de cobertura (COD-05, COD-06, COD-07, LIM-04, QA-29, QA-30).
- App y puente: Vite solo expone al código de la interfaz las variables `VITE_`
  y `TAURI_ENV_`, así que la contraseña de firma del updater nunca puede acabar
  en el bundle; abrir un proyecto, una receta o una tarea reutilizable con un
  campo ausente da un error que lo nombra; el aviso «Carga un dataset…» vive
  dentro de la navegación y solo cuando aplica; el panel legal ya no muestra una
  nota interna y una prueba impide usar tokens CSS no definidos; los tipos
  categóricos y binarios se ven en español y los tamaños no muestran «NaN B» ni
  «1024 KiB» (ACC-11, COD-04, SEG-06, TXT-03, TXT-08, TXT-09).
- Proyectos: una versión de respaldo ilegible ya no oculta las demás; una página
  de vista previa obsoleta vuelve a la primera en vez de hacer fallar el
  guardado o el autoguardado; en Windows el directorio de cada generación se
  sincroniza de verdad antes de confirmar el catálogo; listar proyectos y
  versiones ya no espera a un autoguardado (medido: 443 listados durante un
  autoguardado de 4 M filas, el más lento 19 ms); el archivo arrastrado y la
  última exportación se guardan aunque su lock esté envenenado; nuevas pruebas
  de migración desde v3, v4, v5, v12, v14 y v15, y los tests de enlaces usan
  uniones de directorio para comprobar siempre (DAT-15, DAT-16, DAT-17, REN-10,
  COD-12, QA-46).
- Comparación: el resumen cuenta las filas que una clave repetida deja sin
  comparar y lo explica; una clave inexistente da su mensaje sin repetir la
  comparación en memoria, y si el reintento falla se ven las dos causas; «Elegir
  fuente y unir» se desactiva mientras se lee la otra fuente; en los conflictos
  un valor nulo se ve «(nulo)», uno vacío «(vacío)» y el texto «null» tal cual,
  y el aviso de página dice si faltan decisiones; los `.jsonl`/`.ndjson`
  comparados van por la misma ruta en disco y con los mismos tipos que `.json`;
  las pruebas de privacidad revisan todas las celdas y rutas y deshacen con la
  API pública (FUN-82, ARQ-08, UX-16, TXT-12, LIM-11, QA-45).
- Pruebas: `cargo mutants` sobre la protección de fórmulas CSV y el analizador
  de fechas ya no deja mutantes sin detectar (62 probados: 60 detectados, 2
  inviables); se añadieron casos para la etiqueta `iso`, partes con signo, días
  o meses de tres cifras y el pivote del año 30 (QA-55).
- Importación: la vista previa de encabezados acepta CSV con fin de línea `\r`;
  con una convención de fecha o número, la vista previa lista las columnas que
  se quedan como texto, cuántos valores no la siguen y un ejemplo (`N/A`, `-`),
  y el espacio duro cuenta como separador de miles; un JSON que guarda sus
  registros en un campo (`{"items":[...]}`) se explica en vez de cargarse como
  una fila; una página de una fuente que cambió da el error en vez de cargar el
  archivo entero, y la lectura de la página ya no bloquea el resto de la app;
  una carga JSON en disco crea un solo directorio temporal (FUN-79, FUN-80,
  FUN-81, ARQ-07, COD-18).
- Explorar: un filtro con lista vacía o con más de 61 valores se rechaza en vez
  de ignorarse; la mediana, la media y el histograma dicen cuántas filas sin
  número dejaron fuera; los años y los números enteros tienen tramos enteros
  (`1925 a 1929`) y se escriben sin separador de millares, también en el mínimo
  y el máximo de Revisar para años y códigos; el primer panel muestra
  «Preparando el panel…»; un panel sin gráficos explica por qué y una fecha
  guardada como texto sugiere «Interpretar fechas»; los filtros de Explorar se
  guardan con el proyecto y vuelven al abrirlo (catálogo v16); el botón «Abrir
  esta copia en Power BI» se distingue de «Exportar y abrir en Power BI» y avisa
  del `.pbids` que deja junto a la copia (FUN-77, FUN-78, UX-09, UX-11, TXT-06).
- Recetas: los mensajes de error ya no usan nombres internos (`keepColumns`,
  `split`, `merge`, «source-backed», «payload»): dicen «columnas conservadas»,
  «la división», «la unión» o «el archivo de origen», y los límites de texto
  nombran el campo en español; el nombre sugerido para guardar una receta
  llamada `CON`, `NUL` o `COM1` lleva `_` delante para que Windows lo acepte; se
  quita una rama de lectura que nunca podía ejecutarse (TXT-14, LIM-09).
- Motor de recetas: el tabulador vertical cuenta como espacio también en textos
  ASCII al comparar filas parecidas; «Quitar columnas constantes» ya no elimina
  una columna con un valor y huecos, ni cuenta `_cambios` como la columna que
  debe quedar; una prueba fija que cada campo de texto de cada operación tiene
  límite (`export_options` se sigue admitiendo en v1 porque ya existía
  entonces); el mínimo y el máximo de texto coinciden entre caminos; «celdas
  reemplazadas» solo cuenta las columnas que se conservan; una celda de fecha
  con solo espacios es inválida también en el camino source-backed, y una prueba
  con 400 000 filas fija el orden de los grupos (FUN-70, FUN-71, FUN-72, FUN-73,
  FUN-74, FUN-75).
- CLI: `--opción=valor` permite valores que empiezan por `--` (`--sheet=--x`);
  `project-list`, `project-inspect`, `project-export` y `project-delete` ya no
  crean un almacén inexistente y el listado marca con `snapshotAvailable` los
  proyectos cuyos datos ya no se leen; los errores de stderr ocultan rutas
  (también relativas), correos y secretos sin perder el resto del mensaje; los
  errores de receta, identificador y salida dicen su causa; `cli.md` documenta
  TXT/JSONL/NDJSON, el significado de `dataType` por formato y que `--release`
  no hace falta, y el gate de documentación compara sus subcomandos con la CLI;
  `feature-parity.md` pasa a `capabilities.md` con la fila de Escala como lista
  (FUN-69, DAT-13, SEG-10, UX-07, DOC-14, DOC-18).
- Exportación: un XLSX con más de 16.384 columnas se rechaza con un mensaje
  claro antes de escribir; el paquete ZIP lista exactamente los archivos que
  lleva (`recipe.json` solo con una receta activa, `quality-report.json` solo
  con reglas) en la opción, el aviso y el resultado; el script SQL se escribe
  con búfer (1 M filas × 10 columnas: de 104 s a 2,8 s), las exportaciones
  source-backed ya no hacen una copia intermedia y el instalador descargado ya
  no se clona en memoria (FUN-68, TXT-07, COD-15).
- Arranque y servicios: la descarga de actualización informa al terminar o
  cancelar los bytes realmente recibidos; `reusable-tasks.sqlite3` ya no se
  reescribe en cada arranque; la CSP de producción quita `style-src
  'unsafe-inline'` (la suite E2E corre ahora con esa CSP) y el plugin del
  updater solo se carga si la compilación tiene endpoint; la lectura de
  rendimiento y de memoria se recupera de un bloqueo envenenado (FUN-67, DAT-19,
  SEG-08, COD-11).
- Entrega a bases de datos: una columna de hora se crea como TIME y una fecha
  con zona viaja en UTC (probado contra SQL Server); el libro de entregas dañado
  o de otra versión se guarda como `remote-deliveries.json.bak` y se escribe con
  bloqueo entre instancias; `localhost.example.com` ya no cuenta como servidor
  local y un `;Encrypt=yes` entre llaves no activa el cifrado; nueva tabla única
  de variables de entorno, comprobada por el gate de documentación (FUN-66,
  DAT-18, SEG-09, DOC-10).
- Consultas: `'AB--12'` o `"Precio;USD"` ya no se rechazan como separadores; los
  JOIN aceptan claves con punto (`dataset."Precio.USD"`); las columnas JSON
  anidadas se ven como texto JSON en vez de fallar; un solo detector de JOIN y
  patrones SQL compilados una vez; el rango de años plausibles (1900–2100) es
  una constante compartida (FUN-63, FUN-64, FUN-65, COD-13, COD-14, LIM-08).
- «Abrir en Power BI» ya no reemplaza un `.pbids` propio con el mismo nombre
  (escribe `<nombre>-columnia.pbids`) y lo escribe por un temporal; se eliminó
  código muerto del JOIN (DAT-14, LIM-07).
- La cifra de filas afectadas de la propuesta de Preparar suma las filas
  recortadas y las rellenadas (contando una vez las que están en ambos grupos),
  en lugar de quedarse con el mayor de los dos conjuntos (FUN-62).
- Una consulta SQL aceptada por DuckDB que falla al ejecutarse (disco, memoria,
  comparación borrada) muestra el error en lugar de repetirse en silencio con
  otro motor que podía dar otro resultado (FUN-61).
- La detección del separador elige el más coherente cuando una fila es irregular
  y usa «;» en un archivo que solo tiene encabezado separado por «;» (antes caía
  en «,» y se abría como una sola columna) (FUN-60).
- Un CSV en UTF-16 (el «texto Unicode» de Excel) o un archivo binario recibe un
  mensaje claro con cómo guardarlo en UTF-8, en lugar de ofrecer una conversión
  desde Windows-1252 que saldría ilegible (FUN-59).
- «Quitar acentos» ya no altera texto japonés, coreano, devanagari u otras
  escrituras no latinas (antes が pasaba a か) y recompone lo que conserva; la
  ruta de archivos grandes aplica la misma regla (FUN-58).
- «Convertir a número» deja como texto las columnas con códigos o decimales de
  más de 15 cifras significativas, que un número decimal no puede guardar sin
  redondear (FUN-57).
- Entregar: con un preset seleccionado el botón dice «Actualizar preset» y hay
  «Guardar como nuevo»; el texto de presets ya no promete guardar columnas; los
  campos de tolerancia se pueden vaciar sin volver a 0 y una comprobación
  agregada nueva pide su valor esperado; los botones Abrir, Eliminar y Restaurar
  de proyectos y el «Deshacer» de la propuesta nombran su objeto (UX-18, UX-19,
  ACC-12, PROD-06).
- Si el dataset cambia mientras se exporta, Entregar explica que la exportación
  anterior sigue terminando al intentar otra y, al acabar, que ese archivo ya no
  corresponde a los datos actuales, en lugar de no responder (FUN-56).
- Las fechas de una regla de periodo se leen en la interfaz con los mismos
  formatos que el motor (ISO, dd/mm/aaaa y aaaa/mm/dd); «1/2/2024» ya no se
  interpreta como 2 de enero y los formatos ajenos se rechazan (FUN-55).
- Validar `allowed_values` e integridad referencial de una columna ya no recorre
  la lista por cada fila: con 2 M de filas y 120 valores pasa de 1,8 s a 0,15 s
  con los mismos resultados (REN-11).
- El límite de texto de un contrato de calidad cuenta también `baseline`,
  `dtype`, las fechas y todos los campos de la subregla `then` (COD-16).
- Reglas de calidad entre filas con una semántica única y documentada:
  `monotonic` ya no reinicia el orden tras un nulo, `column_compare` trata −0,0
  y 0,0 como iguales y NaN como distinto de todo; tests de borde con nulos, −0,0
  y NaN (FUN-76).
- El editor de reglas marca en la propia regla los patrones regex que el motor
  no admite (búsquedas hacia delante o atrás, referencias a grupos, grupos
  atómicos) en lugar de fallar al exportar (FUN-54).
- Proyectos: pulsar guardar, abrir, restaurar o eliminar mientras hay otra
  operación muestra «Hay otra operación en curso» en lugar de no hacer nada; el
  formulario explica por qué no se puede guardar y ofrece «Guardar como copia»
  sin renombrar el proyecto abierto; más pruebas de estados del panel y de
  errores con motivo (FUN-53, UX-17, QA-35).
- Revisar: el calendario diario rellena los días sin filas para que cada día
  caiga en su día de la semana; cambiar las filas de muestra vuelve a analizar
  con ellas; la suite de frontend se ejecuta también con coma decimal (`npm run
  test:locale`, incluido en check.ps1) y hay pruebas de concurrencia del
  controlador de Revisar (FUN-52, UX-15, QA-34, QA-36).
- Revisar: un porcentaje con nulos ya no se redondea a «100,0 %» (se muestra
  «>99,9 %»), una página sin filas no muestra un rango invertido, las medias
  usan el formato común y la columna de auditoría «_cambios» se trata igual en
  el resumen y en el perfil (FUN-49, FUN-50, FUN-51).
- Abrir un proyecto ya no cambia la preferencia global de motor SQL ni de filas
  de muestra; el proyecto usa los suyos y la preferencia solo cambia desde el
  selector (FUN-48).
- La propuesta de Preparar se prueba también con identificadores en español
  (id_cliente, codigo_postal, num_factura) y, sin cambios elegidos, el botón
  dice «Elige un cambio» en lugar de «Aplicar 0 cambios» (QA-33).
- Preparar ya no declara props sin uso y no muestra botones cuya acción no está
  conectada (antes no hacían nada en silencio) (LIM-06).
- Preparar: reemplazar valores atípicos por la mediana pide confirmación como
  limitar y eliminar; el foco pasa al título de cada paso de la propuesta;
  textos sin marcas de código ni anglicismos («valores atípicos», «fecha y
  hora», «1,5»); el umbral de columnas casi vacías lo informa el motor; la
  revisión de recetas no ofrece columnas numéricas para interpretar fechas y
  trata los enteros sin signo como enteros (UX-14, ACC-17, TXT-11, COD-08,
  COD-09, LIM-05).
- Comparar revisiones: cancelar ya no se muestra como error, el botón se
  desbloquea si la cancelación falla y los textos hablan de revisiones y
  describen cada regla en lugar de mostrar su identificador interno; una edición
  de receta a medias (inválida) se conserva al cambiar de pestaña o de fase sin
  publicarse como borrador del proyecto (UX-12, UX-13).
- «Listo: cambios aplicados» y «Deshacer» aparecen en cuanto termina de
  aplicarse la propuesta; las cifras de antes y después se completan cuando
  acaba el nuevo análisis, en lugar de esperar 10 s en archivos grandes (UX-10).
- «Completar categorías desconocidas» e «Intentar imputación conservadora» ya no
  rellenan correos, nombres, teléfonos, direcciones ni identificadores: el motor
  los salta en memoria y en archivos grandes, y Preparar no ofrece esas columnas
  (FUN-47).
- La vista previa de una receta con resumen agrupado muestra exactamente las
  columnas de agrupación y las agregaciones; que un plan no cambiara nada se
  indica con un campo y ya no se deduce del texto del mensaje (FUN-45, FUN-46).
- En tema oscuro los avisos de advertencia son ámbar y ya no comparten el verde
  de éxito; «1 espacio» en singular; una descarga de actualización cancelada se
  reconoce por la acción y no por el texto del error, el lector de pantalla oye
  el progreso por cuartos y la frase de firma solo aparece si el updater está
  configurado; el tamaño de los botones de receta y el color de los avisos se
  comprueban en el navegador, no con patrones sobre el CSS (UI-01, TXT-10,
  QA-32).
- El cronómetro de una operación sigue contando al pedir la cancelación y el
  porcentaje se redondea; el monitor de recursos nunca acumula lecturas, no
  sondea con la ventana oculta y conserva las cifras ante un fallo; el informe
  de diagnóstico ofrece Explorar; el error del actualizador, las celdas de
  correlación en oscuro y el acento del tema Océano alcanzan 4,5:1 (FUN-44,
  REN-09, ACC-13 a ACC-16).
- Nuevo test que carga un CSV con coma decimal y fechas día/mes, aplica las
  convenciones de un perfil de importación guardado y comprueba valores y
  esquema (QA-44).
- Contar filas casi duplicadas lee cada cubo en trozos ordenados y sin
  repetidos, así que la memoria depende de los valores distintos y no de las
  filas: un archivo con millones de filas iguales ya no carga un cubo entero; el
  perfil usa la misma función que la comparación (REN-12).
- El perfilado en paralelo corta la cola al primer error, devuelve ese mensaje y
  ya no puede entrar en pánico si falta el perfil de una columna (COD-17).
- La señal de datos personales de una columna ya no salta por fragmentos:
  «hotel», «filename» o «sheet_name» no se marcan; las palabras cortas (tel,
  mail, name) cuentan solo como palabras completas y se entienden nombres en
  camelCase como «clientEmail» (LIM-10).
- Un dataset de ejemplo truncado o editado se restaura: solo se reutiliza si
  coincide con el original, y se escribe por un temporal para que un cierre a
  medias no deje una copia parcial (DAT-20).
- Revisar indica cuántos valores NaN o infinitos de cada columna decimal quedan
  fuera del mínimo, el máximo, la media y los gráficos; el recuento coincide en
  memoria y en archivos grandes (FUN-43).
- Nuevo ADR-0002 con las decisiones ya aplicadas (Polars y DuckDB, entrega ODBC,
  updater desactivado sin endpoint, catálogos SQLite, informes de fallo locales,
  distribución solo como código fuente y uso personal); ADR-0001 queda marcado
  como reemplazado en parte (DOC-06).
- CONTEXTO.md y THREAT_MODEL.md ya no repiten cifras de comandos, estructuras,
  líneas o pruebas (remiten al inventario generado) y `docs:check` rechaza que
  vuelvan; la tabla de auditorías de AUDITORIA.md tiene fecha y commit, con
  resultados de hoy (DOC-01, DOC-03).
- Nuevo test de exportación sin cargar en memoria (CSV, CSV para Excel y SQL)
  que falla si se pierden ceros a la izquierda, códigos largos o decimales como
  `1.50`; el perfil con NaN e infinitos queda cubierto por el test de RV48
  (QA-17, QA-19).
- Un número entero de un libro XLSX (que Excel guarda como decimal) se lee como
  entero: exportar e importar un xlsx conserva `1` y no `1.0`, y comparar un
  xlsx exportado con su original ya no falla por tipo de clave; la equivalencia
  eager↔lazy de cada paso de receta sobre marcos en varios chunks queda cubierta
  por el test de QA-13 (QA-15, QA-16).
- La protección contra enlaces y puntos de reanálisis se prueba con una unión de
  directorio, que no requiere privilegios: el test ejecuta siempre sus
  aserciones y detecta si la comprobación desaparece (QA-04).
- «Apartar tipos incompatibles» informa de cuántas celdas vació por columna
  (antes las contaba como un cambio más); tests fijan el umbral de sugerencia de
  tipo en 89/90/91/100 % (QA-03).
- Los tests de publicación source-backed de JOIN y consolidación ejercen la
  función de producción (con sello y cancelación); se eliminó su copia de test
  (QA-02).
- El E2E de contraste ya pasa sin excepciones en los seis modos de tema,
  incluido el texto SVG de la tendencia temporal; los bordes de campos de los
  temas Papel, Océano y Pizarra usan el borde de control ≥ 3:1 (QA-07).
- Hojas de estilo sin tokens inexistentes ni reglas duplicadas (test de higiene
  CSS); los E2E usan un único mock IPC tipado con los contratos de `src/bridge`
  (`npm run typecheck:e2e`), sin lógica del motor reimplementada; el E2E de
  contraste cubre los cinco temas, Cargar, Explorar, texto SVG, bordes de campos
  y fondos semitransparentes (COD-02, QA-06).
- Tras guardar o eliminar un proyecto la lista no se vacía al refrescar y el
  foco pasa al mensaje de resultado en lugar de perderse; los errores de
  proyectos y tareas ocultan solo la ruta (también UNC) y conservan el motivo,
  p. ej. «acceso denegado» (ACC-05, TXT-02).
- Los botones «Eliminar» y las acciones destructivas usan el color de peligro de
  cada tema y alcanzan 4,5:1 en los cinco (ACC-08).
- Accesibilidad visual: entre 421 y 900 px la barra lateral se compacta (a 900 ×
  640 el trabajo ocupa ~80 % de la altura); nuevo token `--control-border` ≥ 3:1
  en los cinco temas para campos y botones; el enlace «Saltar al contenido» y
  las etiquetas del gráfico temporal se leen en oscuro; la pista de progreso en
  oscuro contrasta con su relleno; objetivos de 44 px y ningún texto por debajo
  de 12 px, con `DESIGN.md` alineado (UX-02, ACC-02, ACC-03, ACC-04, ACC-07).
- La página de red y privacidad ya no cita una versión vencida, aclara que el
  informe de fallo es solo local y lista cada archivo que Columnia escribe fuera
  de las exportaciones; el ejemplo de la ficha legal no fija una versión (DOC-05).
- Un catálogo de tareas reutilizables o de presets de entrega que no se puede
  abrir ya no impide arrancar: se aparta (`.unreadable-<segundos>`), se crea uno
  vacío y Cargar dice dónde quedó; si el arranque falla igualmente, un diálogo
  nativo explica el motivo y la carpeta de datos (ARQ-02).
- `--update-baseline` de la evidencia release exige evidencia del HEAD actual y
  `--reviewed-by=<nombre>`, recalcula los SHA-256 del binario y la fixture y
  deja en el sumario la lista de capturas cambiadas con hash anterior y nuevo
  (OPS-10).
- `docs:check` ignora los enlaces dentro de bloques y código en línea, entiende
  títulos y `%20`, distingue mayúsculas, no trata errores de permisos como
  enlaces rotos y no revisa los parciales de auditoría (OPS-09).
- `check-toolchains` compara Node y npm contra el rango de `engines` en lugar de
  exigir la versión mínima exacta (OPS-08).
- `tools/release.ps1` aborta antes de compilar si hay variables de pruebas
  `COLUMNIA_*` activas o si las versiones de `Cargo.toml` y `tauri.conf.json` no
  coinciden con `package.json` (OPS-07).
- La salvaguarda de datos de los smokes ya no borra el almacén antes de tener la
  copia restaurada: un fallo deja el original intacto y nombra la copia; un
  puntero detecta una ejecución anterior sin restaurar, la copia se verifica y
  se aborta si Columnia está abierta (OPS-06).
- El smoke del instalador aborta si la cuenta ya tiene una instalación
  registrada de Columnia, retira las claves de HKCU y los accesos que deja su
  instalación de prueba y comprueba que el registro queda idéntico (OPS-02).
- El baseline de evidencia release ya no fija la versión del proyecto: solo se
  exige que la evidencia coincida con `package.json`, y `--update-baseline` ya
  no queda bloqueado por la versión (OPS-04).
- `.gitattributes` fija LF en el checkout y `notices:check` compara sin tener en
  cuenta CRLF, así que los gates aprueban con cualquier `core.autocrlf`
  (OPS-03).
- El gate de supply chain falla si `npm audit` reporta vulnerabilidades o no se
  puede leer, y el estado global sale de los resultados parciales; el resumen se
  escribe también cuando falla (OPS-01).
- Comparación: una clave entera ya no falla porque un motor la guarde como Int32
  y el otro como Int64 (comparar un archivo con su copia preparada da 0
  conflictos); si los tipos sí difieren, el mensaje nombra la columna, los dos
  tipos y cómo convertirla en Preparar; y con un resultado visible la clave no
  se puede cambiar sin descartar antes la comparación.
- CLI: los archivos que no se pueden leer explican por qué (UTF-16, no UTF-8
  como el Windows-1252 de Excel, finales de línea mezclados, título antes de la
  cabecera o una fila con columnas de más) y el JSON guardado con BOM por el
  Bloc de notas se carga.
- Una receta sin pasos sobre un archivo muy grande (por ejemplo, para convertir
  un CSV de 5,6 GB a Parquet) ya no intenta cargarlo entero en memoria: se
  exporta directamente (42 millones de filas en 39 s).
- Si otro programa modifica el archivo de origen de un dataset grande después de
  cargarlo, aunque conserve el tamaño, Columnia lo detecta y no exporta, valida
  ni transforma datos mezclados.
- Al elegir una convención decimal al importar, las columnas de códigos con
  ceros a la izquierda («00123») o enteros muy largos se conservan como texto en
  lugar de convertirse en números.
- Perfil: una columna con infinitos o NaN ya no deja Revisar sin análisis, los
  números de texto con espacios entran en las estadísticas y los mínimos y
  máximos son iguales en archivos pequeños y grandes (también enteros por encima
  de 2^53).
- Si el resultado de un cambio es demasiado grande para guardarlo en el
  historial reversible, las versiones anteriores ya no se borran: el historial
  avisa de que ese paso no se guardó y deshacer vuelve a la última versión
  guardada.
- Un proyecto cuya carpeta de datos falta se puede eliminar desde la app en
  lugar de quedar como entrada fantasma.
- Al arrancar, Columnia borra los temporales que dejó un guardado de proyecto
  interrumpido y las copias del historial de Preparar de sesiones ya cerradas
  (también las de versiones anteriores en la carpeta temporal de Windows); el
  historial de la sesión en curso queda protegido mientras se usa.
- CLI: «project-save --id» sobre un proyecto existente conserva sus reglas,
  receta, historial SQL y ajustes, y vuelve a aplicar la receta guardada a los
  datos nuevos.
- Revisar: la consulta SQL escrita y su resultado se conservan al cambiar de
  pestaña o al volver a analizar (y una consulta en curso se cancela si el panel
  se cierra), las estadísticas muy pequeñas ya no se muestran como «0», el día
  con más filas del calendario se lee en todos los temas y las tablas «Ver datos
  exactos» se pueden recorrer con el teclado.
- Entrega ODBC: el análisis bloquea nombres de columna más largos de lo que
  admite el motor (128 en SQL Server, 64 en MySQL, 63 bytes en PostgreSQL) y
  nombra las columnas que solo difieren en mayúsculas en vez de decir que el
  archivo cambió; los errores del controlador se leen como frases (qué pasó,
  mensaje del servidor y SQLSTATE) en lugar del volcado «Diagnostics {…}»; si
  falla la confirmación final la pantalla dice «Resultado incierto: puede
  haberse guardado»; y en MySQL, si la entrega falla tras crear la tabla, se
  elimina la tabla vacía para poder reintentar (pendiente de probar con un
  servidor MySQL).
- «Marcadores sin dato» conserva una palabra como «Unknown» o «None» cuando
  aparece una sola vez en la columna (el título de la película «Unknown» ya no
  se borra) y nuevo formato «CSV para Excel» (UTF-8 con BOM y punto y coma) que
  Excel abre en columnas y con tildes correctas; al elegir CSV la pantalla lo
  sugiere.
- Revisar y Explorar leen las fechas de texto en formato mes/día
  (estadounidense) como mes/día cuando el perfil detecta ese orden: el rango de
  fechas y los meses de las tendencias ya no salen cambiados.
- Reglas de calidad: una condición con un valor que la columna no puede leer
  («1,5» en una columna numérica, «sí» en una booleana) se rechaza al definirla
  y la regla solo cuenta las filas donde se cumple; las reglas agregadas cuentan
  como fallo las celdas de texto que no son números y ya no fallan por redondeo
  de decimales (0,1 + 0,2 = 0,3); la regla de media («Cambio de la media») no
  aprueba una columna sin números; y la condicional con expresión regular la
  compila una sola vez.
- Recetas: los tres motores (en memoria, lazy y archivo grande) dan el mismo
  resultado o el mismo error: una columna calculada con el nombre que un
  renombrado da a otra se rechaza siempre (también en la CLI, que ya no lo
  confunde con un fallo de publicación), «filas filtradas» no incluye las
  atípicas eliminadas, los casts leen números y booleanos con espacios igual en
  todos los caminos (y el booleano desde texto ya no falla en lazy), las
  expresiones regulares y los tokens respetan acentos y espacios duros en
  archivos grandes, y los casts de archivos grandes rechazan 1.5→entero,
  5→booleano y nan/inf con el mismo mensaje de fila.
- Preparar: las recetas con conversiones de tipo o de fecha piden confirmación
  porque pueden dejar celdas vacías, un plan cancelado ya no se atribuye el
  cambio siguiente y los textos de duplicados, filtros y recetas concuerdan en
  número («1 fila adicional», «1 filtro»).
- Los mensajes de preparación concuerdan en número («Se eliminó 1 fila», «Se
  eliminaron 3 filas») gracias a un helper de plurales con pruebas, y las
  pruebas del controlador cubren el historial desactivado y todas las acciones
  sin dataset.
- Preparar ya no afirma que la imputación «nunca inventa valores» (dice que la
  mediana o la moda son una estimación) ni que todo se puede deshacer: la frase
  de reversibilidad solo aparece con el historial activo, y con el historial
  desactivado avisa de que el cambio no se podrá deshacer (TXT-01).
- El editor de recetas ya no trata como descartadas las columnas que el dataset
  gana mientras está abierto (una columna calculada, nombres normalizados):
  «Columnas a conservar» solo excluye las que la persona desmarcó (FUN-26).
- El asesor de recetas ya no califica de «bajo riesgo» las conversiones de tipo,
  la interpretación de fechas ni «buscar y reemplazar»: avisa de que cambian
  valores, explica que las conversiones son estrictas (si un valor no encaja, la
  receta no aplica nada) y pide confirmación antes de un reemplazo (FUN-25).
- La propuesta de fechas cuenta solo las columnas que convertirá y nombra aparte
  las que esperan que elijas el orden día/mes; el modo «paso a paso» también
  pregunta el orden y no deja aplicar sin respuesta (FUN-24).
- La estimación de filas de una receta con filtro entiende fechas ISO y números
  con coma decimal; si no puede comparar los valores, dice que no se puede
  estimar en vez de anunciar 0 filas. Una celda vacía ya no cuenta como
  «distinta de» un valor (FUN-23).
- La propuesta de Preparar anuncia los duplicados que de verdad se quitarán:
  cuando también se recortan espacios, el motor simula la cadena y la casilla
  dice, por ejemplo, «Quitar 3 filas duplicadas» en lugar de 1 (FUN-12).
- La propuesta de Preparar reconoce como identificadores las columnas con
  nombres en orden español (`id_cliente`, `codigo_postal`, `num_factura`) y ya
  no propone rellenarlas ni convertirlas (FUN-22).
- Tras «Deshacer» desde el historial, Preparar vuelve a la propuesta en lugar de
  seguir mostrando «Listo: cambios aplicados» con cifras que ya no eran ciertas
  (FUN-11).
- Si una etapa falla al dibujarse, Columnia muestra un aviso con «Reintentar» en
  lugar de dejar la ventana en blanco; la barra lateral y las demás etapas
  siguen funcionando y los datos cargados se conservan. Un fallo al arrancar
  también muestra un mensaje (ARQ-03).
- Pasar de página en la vista previa de Revisar ya no invalida la validación de
  Entregar: el «Contrato aprobado» sigue vigente mientras el dataset no cambie
  (FUN-10).
- Los diálogos toman el foco aunque se abran justo después del selector de
  archivos de Windows, y al cerrarse con Esc lo devuelven al botón que los
  abrió, también si ese botón tarda un instante en volver a estar disponible
  (ACC-10).
- «Limitar outliers» conserva las columnas enteras como enteras (límites
  redondeados hacia dentro) en archivos pequeños y grandes, y la imputación de
  una columna de enteros grandes solo rellena las celdas vacías sin redondear
  los demás valores (FUN-16).
- «Eliminar duplicados parecidos» deja cada grupo con una sola fila en una
  pasada: antes conservaba las copias exactas de una variante retirada y la
  señal seguía apareciendo hasta repetir la acción (FUN-08).
- El paquete Columnia y los libros Excel de datasets muy grandes usan ZIP64
  cuando una entrada puede pasar de 4 GiB, en lugar de fallar al final de la
  exportación (ARQ-05).
- La protección contra fórmulas del CSV ya no altera datos legítimos: los
  importes con separador de miles (`-1.234,56`), los teléfonos (`+34 600 000
  000`) y el `-` de «sin dato» salen sin apóstrofo; `=`, `@` y las expresiones
  siguen protegidos (FUN-07). Los encabezados que empiezan como una fórmula
  también se protegen al exportar a CSV (SEG-01). Un libro con encabezados `a,
  a, a_2` se abre con tres nombres distintos (FUN-15). Los enteros de más de 15
  cifras llegan a Excel como texto con todos sus dígitos (FUN-29). Una fecha de
  Excel en una columna mezclada con texto se lee como fecha (`2023-07-14
  12:00:00`), no como número de serie (FUN-31).
- En Explorar, la cifra de cada barra del histograma coincide con «Filas» al
  pulsarla: el filtro deja fuera el borde superior del tramo salvo en el último,
  igual que el recuento (FUN-06). Si el panel falla tras un filtro, los filtros
  siguen a la vista y un botón los quita y vuelve a lo automático; si falla la
  primera carga, «Reintentar» (UX-01).
- Una celda vacía entre comillas (`""`) se exporta como texto vacío y una celda
  sin nada como nulo, igual con archivos pequeños y grandes; antes los grandes
  convertían ambas en nulo (DAT-08). El script SQL exportado avisa en su
  cabecera de que borra y vuelve a crear la tabla `dataset` y de cómo ejecutarlo
  en MySQL, y conserva exactos los DECIMAL (`NUMERIC(p,s)`) y los enteros sin
  signo grandes (`NUMERIC(20,0)`); los intervalos van como texto (DAT-11).
- En la consola SQL de Revisar, los dos motores dan la misma cifra: un valor y
  un literal que parecen números se comparan como números en Polars y en DuckDB
  (`codigo > '5'` y `codigo > 5` daban 31 y 11 o un error), y el resultado dice
  qué motor lo calculó. Ya se pueden consultar columnas como `join_date` o
  `"Apellido, Nombre"`, y un filtro con OR explica que solo se admite AND
  (FUN-05, FUN-13).
- En el editor de reglas de Entregar, las listas (valores permitidos, columnas
  requeridas, orden, referencias, línea base) conservan el Intro y los espacios
  mientras se escribe: ya se pueden teclear varias líneas y columnas como
  «Nombre completo» (FUN-04). «Exportar y abrir en Power BI» con Parquet abre
  Power BI al terminar; antes exportaba y no abría nada (PROD-05).
- Abrir un libro Excel cuyo rango declarado es enorme (`A1:XFD1048576`, habitual
  al dar formato a filas o columnas enteras) ya no agota la memoria: Columnia
  usa la extensión de las celdas con datos. Un libro de 5 KB que antes superaba
  8 GB se inspecciona en 0,2 s con 1 MB. Las filas y columnas finales sin ningún
  valor ya no se cargan como vacías (ARQ-01).
- Exportar a CSV o SQL un archivo de 512 MiB o más ya da los mismos valores que
  con uno pequeño: `1.50`, `1e5`, `7.2500`, las fechas y el sufijo ` UTC` salen
  como estaban, y el script SQL declara las columnas como `TEXT` igual que en la
  ruta en memoria. Antes DuckDB volvía a inferir los tipos y reescribía la
  notación sin decirlo (DAT-02).
- Con la convención «día-mes-año» (o «mes-día-año») al importar, las fechas con
  año de 2 cifras siguen la regla de Excel, igual que en Preparar: `01/02/25` es
  2025-02-01 y `28/11/99` es 1999-11-28, no los años 0025 y 0099. Un año de 1 o
  3 cifras deja la columna como texto. Las recetas exigen el año con 4 cifras en
  sus tres motores y lo dicen con un mensaje claro (FUN-02).
- «Convertir números detectados» e «Interpretar fechas detectadas» piden
  confirmación cuando alguna celda que no encaja quedaría vacía, y dicen cuántas
  por columna; el mensaje final cuenta también las celdas que quedaron vacías.
  Antes solo anunciaban lo convertido (FUN-01).
- Exportar ya no puede escribir sobre el archivo de origen: la ventana lo
  rechaza con un mensaje aunque se elija en el diálogo de Windows, y la CLI
  (`transform` y `project-export`) también, incluso con `..`, otras mayúsculas o
  un enlace duro. Reemplazar cualquier otro archivo existente desde la CLI exige
  ahora `--force` (DAT-01).
- «Añadir a tabla existente» en Entregar ya acepta columnas de texto y
  decimales: la comprobación previa no reconocía los nombres de tipo de Polars
  (`str`, `f64`) y bloqueaba incluso reañadir a una tabla que había creado
  Columnia. Tampoco confunde ya `interval`, `image` o `point` con enteros
  (FUN-03).
- Exportar a Parquet (y cualquier lectura de DuckDB sobre la copia del
  historial) fallaba con «Out of Memory» cuando el dataset preparado tenía una
  columna de texto libre largo: la copia se escribía en grupos de 65 536 filas
  y DuckDB lee cada grupo de una columna entero dentro de su límite de 512 MB.
  Los grupos de las copias del historial, de los proyectos y de las consultas
  se dimensionan ahora por peso (unos 32 MiB), con menos filas si son anchas.
- Explorar ya no muestra dos gráficos para dos columnas que dicen lo mismo (un
  estado y su nombre completo): se queda con la primera.
- En Explorar, «Quitar filtros» solo tenía su estilo mientras el panel cargaba y
  los indicadores se veían siempre atenuados; ahora se atenúan solo al cargar.

- La primera propuesta de Preparar ya convierte a número las columnas cuyos
  únicos valores no numéricos son marcadores «sin dato» (`NA`, `N/A`…), junto
  con la conversión de esos marcadores; antes había que aplicar dos veces. El
  perfil cuenta esos marcadores como datos que faltan y no como valores de tipo
  incompatible. Si se desmarca «Convertir marcadores», la propuesta deja fuera
  esas columnas y lo dice, para que lo anunciado coincida con lo aplicado.
- Una columna de números enteros escritos en notación científica o con `.0`
  (`1e+05`, `55003.0`, como exporta R) se convierte a entero en lugar de a
  decimal, así que la copia muestra `55003` y no `55003.0`. Solo si todos los
  valores son enteros exactos y caben sin pérdida.
- Un CSV con una columna sin nombre en el encabezado (el índice que exportan R
  o pandas, `""`) ya no hace fallar el análisis con «zero-length delimited
  identifier». La columna se llama `column_N` por su posición, como al importar
  sin encabezados, y las consultas DuckDB leen el archivo con los mismos nombres
  que muestra Columnia, también cuando un encabezado se repite. Un encabezado
  con comillas escapadas (`"fecha ""pedido"""`) se muestra como `fecha "pedido"`
  en lugar de conservar las comillas dobladas.
- El análisis de un archivo grande que se lee desde disco ya no falla por
  memoria («Out of Memory Error») cuando tiene textos largos, como una columna de
  descripciones. Si el conteo exacto de filas y valores distintos no cabe en los
  512 MB de DuckDB, se repite comparando una huella MD5 de 128 bits de cada fila y
  de cada texto (la probabilidad de confundir dos valores es del orden de
  10⁻²⁸); los demás tipos se cuentan exactos.
- RV22 (UX-01): Entregar empieza en «Validar calidad» con las comprobaciones que
  los datos ya cumplen. Exportar sin validar sigue disponible y, si se elige, no
  vuelve a cambiarse sola para ese dataset.
- RV22 (UX-01): al elegir un CSV o TSV, el esquema se revisa solo en cuanto se
  leen los encabezados y otra vez si cambian las opciones: basta un clic en
  «Cargar archivo» (antes había que pulsar primero «Revisar esquema»). El aviso
  «El esquema no coincide con el perfil guardado» ya no aparece al elegir un
  archivo distinto: solo compara al recargar el mismo archivo o al reutilizar
  una tarea guardada.
- RV22 (UX-01): «Recortar espacios» dice cuántas celdas cambia («Recortar
  espacios en 113.452 celdas») y no aparece cuando no hay ninguna. Antes se
  proponía siempre, incluso justo después de aplicarlo.
- RV18 (FUN-07): las fechas de archivos grandes llegaban a SQL Server, a Excel y
  al script SQL como números sin sentido (`1291191960000ms` en lugar de
  `2010-12-01 08:26:00`, `14944` en lugar de `2010-12-01`), y SQL Server
  rechazaba la entrega. Ahora salen como fechas legibles. Verificado con un SQL
  Server real: `OnlineRetail` llega con `Quantity` como `bigint`, `UnitPrice`
  como `float` e `InvoiceDate` como `datetime2` (536.641 filas, del 1 de
  diciembre de 2010 al 9 de diciembre de 2011, 10.587 devoluciones negativas).
- RV18 (FUN-07): la propuesta de Preparar ofrece «Convertir N columnas a fecha»
  cuando todos los valores de una columna son fechas. El orden se decide con
  todos los datos: si algún valor tiene un día mayor que 12, queda claro si es
  día/mes o mes/día; si todos se pueden leer de las dos formas, pregunta una
  vez («¿Cómo se lee «01/02/2024»? Día/mes: 2024-02-01 · Mes/día: 2024-01-02»).
  Los años de dos cifras siguen la regla de Excel (00–29 es 20xx). El antes y
  después muestra cada fecha sin ambigüedad («12/1/10 8:26 → 2010-12-01 08:26»).
  Una columna con un solo valor que no sea fecha se deja como texto. Antes
  `InvoiceDate` llegaba como texto a CSV, Excel y SQL, y la herramienta
  «Fechas» elegía día/mes con solo 50 valores, lo que leía mal fechas de EE. UU.
- RV22 (DAT-01, UX-01): guardar ya no depende de acordarse. El lateral muestra en
  todas las fases si el trabajo está guardado y un botón «Guardar proyecto»: la
  primera vez guarda el dataset como proyecto con el nombre del archivo, y desde
  entonces cada cambio se guarda solo («Guardado a las 13:26»). Antes guardar
  exigía volver a Cargar y abrir dos desplegables, y el autoguardado venía
  desactivado. Se puede desactivar por proyecto.
- RV22 (UX-01): «Listo: cambios aplicados» dice qué se aplicó («5.268 filas
  duplicadas quitadas · 2 columnas convertidas a número») y solo muestra las
  cifras que cambiaron. Antes, tras convertir columnas o recortar espacios, las
  cuatro cifras quedaban igual y no se veía qué había pasado.
- RV17 (FUN-03, FUN-06): «Rellenar» anuncia el valor que recibirá cada columna
  y cuántas celdas («categoria: A · 7 celdas»). Al marcarlo, Columnia simula la
  propuesta completa sobre una copia, así que el recuento ya descuenta los
  huecos que caen en filas duplicadas y suma los marcadores «sin dato» que se
  vuelven vacíos. Antes el título salía del perfil: con 2 huecos en filas
  duplicadas anunciaba 9 y rellenaba 7. «Aplicar» espera a que termine la
  simulación.
- RV18 (FUN-07): «Convertir N columnas a número» se aplicaba en silencio sin
  convertir nada en dos casos: en archivos grandes (leídos sin cargar en
  memoria, como un CSV de 40 MiB) si no se marcaba también «Rellenar», y cuando
  era el único cambio marcado. Ahora `Quantity` y `UnitPrice` llegan como
  números en ambos casos, y el mensaje dice cuántas columnas se convirtieron.
- RV19 (FUN-05): Entregar avisa antes de exportar si el dataset no cabe en
  Excel (más de 1.048.575 filas o celdas de más de 32.767 caracteres), nombra
  las columnas, bloquea «Exportar Excel» y ofrece «Exportar como CSV». El
  resultado de una exportación a Excel dice cuántas celdas tenían caracteres de
  control y se cambiaron por «�».
- RV22 (DAT-01): el aviso de cierre inesperado dice la hora y el nombre del
  último proyecto guardado («Último guardado: 26 sept 2026, 15:40 (Ventas)»), o
  que no había ninguno.
- RV22 (UX-01, parcial): el historial nombra lo que hizo cada aplicación de la
  propuesta («Recortar espacios · Quitar duplicados») en lugar de repetir
  «Aplicar correcciones recomendadas»; Proyectos muestra las filas con el mismo
  formato que el resto de la app; la tabla «Ver antes y después» se desplaza
  dentro de su recuadro en ventanas estrechas en vez de ensanchar la página; y
  el resumen de entrega dice «1 cambio» en singular.
- RV22 (DAT-01): si Columnia se cerró de forma inesperada (cierre forzado,
  fallo o corte de luz), Cargar lo avisa al volver a abrir: los cambios que no
  estaban guardados en un proyecto no se conservaron, y «Continuar un proyecto»
  aparece abierto para recuperar el último guardado. Antes la pantalla era igual
  que en una sesión normal y la pérdida pasaba desapercibida.
- RV18 (FUN-07): la propuesta de Preparar ofrece «Convertir N columnas a
  número» para las columnas que solo contienen números (cantidades, precios),
  sin tocar identificadores, códigos con ceros a la izquierda ni datos
  personales. Antes todo llegaba como texto a CSV, Excel y bases de datos, y no
  se podía sumar ni indexar sin convertirlo después. Si una columna tiene un solo
  valor no numérico, se deja como está: ningún valor se pierde.
- RV20 (FUN-02): un CSV guardado por Excel para Windows (codificación
  Windows-1252, con tildes, «ñ» o «€») ya no se rechaza sin salida. Cargar muestra
  cómo se leerá una línea («Provincia;Población;Año;Importe (€)») y ofrece
  «Convertir y continuar»: Columnia lee una copia en UTF-8 y el original no
  cambia. También cubre archivos cuyo primer carácter especial aparece tarde,
  que antes fallaban con un mensaje técnico en inglés.
- RV20 (FUN-01): los CSV cuyas líneas terminan solo en retorno de carro
  («CSV (Macintosh)» de Excel y exportaciones antiguas) se cargan con las mismas
  filas que su equivalente con saltos de línea normales. Antes se leían como una
  sola fila gigante y la carga fallaba con un aviso de tamaño que no era la causa.
- RV19 (FUN-05): la exportación a Excel ya no produce libros que Excel no
  abre. Los caracteres de control que prohíbe XML (copiados de otros sistemas)
  se sustituyen por «�»; con más de 1.048.575 filas de datos o una celda de más
  de 32.767 caracteres, la exportación se detiene con un mensaje que nombra el
  límite (y la celda) y propone CSV o Parquet, sin dejar ningún archivo.
- RV17 (FUN-03, FUN-06): la propuesta de Preparar ya no inventa datos. Antes
  rellenaba con el valor más frecuente identificadores, nombres de persona y
  fechas (en un dataset de ventas, 135.037 compras sin cliente pasaban a un solo
  cliente) y venía marcada. Ahora solo propone rellenar huecos pequeños (hasta el
  5 %) en números y categorías cortas, llega desmarcada, muestra cuántas celdas
  recibe cada columna y el total anunciado es exactamente lo que se aplica.
- RV18 (FUN-04): exportar a CSV ya no antepone un apóstrofo a los números
  negativos guardados como texto. Antes, cada devolución (`-1`) o importe
  negativo salía como `'-1` y la columna dejaba de ser numérica al abrirla en
  otra herramienta. Las fórmulas (`=`, `@`, `+1+1`, `-2+3`) siguen neutralizadas.
- T10-11: los temas se ven igual sin depender del modo del sistema operativo.
  «Sistema» pinta exactamente como «Claro» u «Oscuro» (antes había 57 y 70
  diferencias), «Claro» y «Oscuro» ya no cambian si Windows está en modo oscuro,
  y Papel, Océano y Pizarra dejan de recibir estilos oscuros sueltos.
- T10-16: el análisis de calidad ya no retiene el dataset mientras calcula. Con
  un archivo grande, la app pasaba minutos en Cargar sin avanzar porque la
  lectura del historial esperaba a que terminara el análisis; ahora pasa a
  Revisar enseguida y muestra el progreso.
- La app real envía los tipos de columna con los nombres cortos del motor (`str`,
  `i64`, `f64`), pero el frontend comparaba con `String` e `Int64`. En la app real
  eso ocultaba sin aviso recortar y rellenar en la propuesta de Preparar,
  «Normalizar texto», las reglas de texto de Entregar y los cálculos numéricos
  del editor de transformaciones, y mostraba «i64» sin traducir. Todas las
  comprobaciones pasan ahora por `src/dataTypes.ts`, que reconoce ambas formas.
- Con un archivo grande, los botones para cambiar de fase ya no quedan
  deshabilitados sin explicación mientras corre el análisis de calidad o el
  autoguardado: se puede pasar a Revisar, que muestra el progreso y permite
  cancelarlo.
- T10-16 (parcial): leer el historial, limpiar la comparación y descartar una
  selección ya no se ejecutan en el hilo de la ventana, así que no pueden
  congelarla mientras otra operación larga usa el dataset.
- Cuando una operación falla por un error interno, el aviso ya no muestra el
  texto técnico del motor (por ejemplo «task 122 panicked with message…»): dice
  qué se interrumpió, que se puede reintentar y dónde está el informe local.
- Imputar nulos, aplicar las correcciones recomendadas y otras correcciones que
  reconstruyen columnas ya no fallan con «expected equal chunks» sobre datasets
  cargados por lotes (por ejemplo, un CSV grande). El historial y el snapshot de
  comparación alinean los bloques de cada lote antes de escribirlo, como ya hacía
  la exportación.
- T10-26: tamaños, decimales, porcentajes y tipos de columna se muestran igual en
  todas las pantallas: unidades binarias (KiB, MiB), el separador decimal del
  sistema y nombres de tipo en español (Entero, Decimal, Texto…). Antes el mismo
  archivo aparecía como «1 KiB» y «1.0 KB».
- T10-28: las vistas previas muestran con «·» los espacios al inicio o al final
  de un valor; antes el navegador los ocultaba y no se veía qué corregiría el
  recorte de espacios.
- T10-27: los lectores de pantalla anuncian «valor ausente» en lugar de «null»;
  el resumen de calidad de Revisar y los pasos del flujo tienen una estructura
  y nombres accesibles válidos.
- T10-12: Entregar muestra qué columnas contienen datos personales detectados
  (correo, teléfono, dirección o nombre) y pide confirmación antes de exportarlas
  sin enmascarar ni aplicar hash. Antes solo aparecía el selector de protección.
- T10-13: una entrega ODBC ya no puede quedarse esperando indefinidamente a un
  servidor que no responde: la conexión tiene 15 s de límite y cada sentencia
  300 s, y el error lo explica en lugar de mostrar solo el código del driver.
- T10-02: en los temas oscuros, «Aplicar plan seleccionado» y los días más
  intensos del calendario temporal ya no muestran texto blanco sobre menta
  (1,68:1); los valores ausentes y las etiquetas de tipo alcanzan también el
  contraste mínimo de WCAG AA en los temas claro, oscuro y Sistema.
- T10-10: al cerrar la revisión de encabezados con Escape o «Cancelar», el foco
  vuelve a «Seleccionar dataset». Antes quedaba al inicio del documento y quien
  navega con teclado o lector de pantalla perdía su posición.
- T10-01: el ejecutable de Windows ya no abre una ventana de consola junto a
  Columnia. Antes, cerrar esa consola terminaba la aplicación sin guardar. El
  perfil Release comprueba ahora el subsistema gráfico del binario.
- RV02/RV04: las regresiones de App y Playwright siguen el preflight unificado
  de esquema antes de cargar CSV, Excel, Parquet y tareas reutilizables. Se
  cubren incompatibilidad de perfil, reintentos y descarte seguro sin publicar
  un dataset parcial.
- RV04: las lecturas por bloques Parquet para consultas Polars, comparaciones/páginas de conflictos y apertura de proyectos consultan cancelación mientras se materializan. Las vistas previas source-backed de recetas también se pueden cancelar por lote; la cancelación conserva su error original y no publica el frame parcial.

- RV04: la vista previa source-backed de CSV/TSV/TXT/Parquet, JSON y Excel consulta cancelación durante la lectura Parquet por lotes. Deshacer/Rehacer también consulta cancelación entre validaciones y durante la restauración eager/source-backed Parquet por lotes. La comparación de revisiones puede cancelar la carga de ambas snapshots. Resolver conflictos/Consolidar y la consulta local con Polars también cancelan la lectura eager del snapshot comparado; si cancelar gana, conservan la revisión activa y no publican un resultado parcial. El helper Parquet sin token queda limitado a tests tras auditar sus llamadas productivas.
- RV04: si falla cancelar una importación pendiente o liberar su selección temporal, Columnia conserva el `selectionId`, identifica el paso pendiente y permite reintentarlo sin repetir el paso completado. Las nuevas inspecciones permanecen bloqueadas hasta completar la limpieza.

### Mejorado

- La aplicación pasa de cinco etapas a tres pasos: Cargar, Limpiar y Entregar.
  Revisar y Preparar mostraban la misma lista de correcciones; ahora está una
  sola vez, en Limpiar. Los datos y su análisis, los gráficos, la consulta SQL,
  el historial y las demás herramientas siguen disponibles en el menú «Más». Los
  proyectos y las tareas guardados se abren igual que antes.
- Un archivo sin dudas se abre directamente, sin diálogo. Una línea dice cómo se
  leyó y permite corregirlo. Columnia sigue preguntando si hay varias hojas,
  encabezados dudosos, coma decimal, texto mal decodificado, un esquema distinto
  del guardado o un archivo muy grande.
- Entregar cabe en una pantalla: destino, formato, una línea de calidad y un solo
  botón. Con datos personales sigue siendo obligatorio protegerlos o confirmarlo.
- El historial de Preparar ya no retira el dataset original al llegar a su
  límite de 12 versiones o 1 GiB: retira primero los cambios intermedios más
  antiguos, así que siempre se puede deshacer hasta el principio. El panel
  conserva la numeración real («Cambio 7») y dice cuántos cambios intermedios
  se retiraron; la cuenta empieza de nuevo si se deshace hasta el original y se
  hace otro cambio. Solo si el original y la versión actual no caben juntos en el
  espacio del historial se retira el original, como antes.
- El historial de Preparar dice cuántas filas tiene cada versión y, si cambian
  respecto a la anterior, la diferencia («1.998.796 filas · −1204 filas»); se
  lee del propio snapshot, también en proyectos guardados antes. Si justo antes
  se retiraron cambios intermedios, solo dice las filas: la diferencia con el
  original incluiría la de los cambios retirados.
- El resultado de un cambio se lee una sola vez: en la franja de arriba, con
  «Deshacer»; el historial ya no lo repite y solo conserva su resumen.
- Con la propuesta vacía, Preparar ya no parece contradecir a Revisar: dice
  cuántos nulos quedan que decide la persona y lleva a ellos en «Corregir
  columna por columna». El cálculo es el mismo que el de Revisar.
- El aviso de Revisar de que las cifras son de la versión actual es un bloque
  informativo neutro, no una advertencia ámbar.
- La ventana toma al abrir el fondo del tema del sistema (oscuro o claro); el
  destello claro en tema oscuro se acorta, aunque la ventana aún nace con el
  color de la configuración.
- Cargar un archivo grande es más rápido: el dataset aparece sin esperar la
  copia del original para el historial, que se escribe en segundo plano (con
  un CSV de 2.000.000 de filas y 338 MiB, «Dataset listo» pasa de unos 5 s a
  1 s, y el perfil se calcula a la vez que la copia). Deshacer, cambiar,
  guardar o cargar otro archivo esperan o cancelan esa copia, así que el
  historial queda igual que antes. El CSV ya no
  se lee dos veces (la vista de esquema y la carga comparten la lectura) y los
  datos se reagrupan al leerlos, lo que acelera el perfil.
- Cada cambio de Preparar guarda su versión del historial en menos de la mitad
  de tiempo (de unos 7 s a unos 3 s con ese archivo), con la misma compresión.
- Deshacer y rehacer ya no recalculan el perfil de calidad de una versión que
  ya se analizó (unos 2,75 s menos cada vez con ese archivo): el perfil se
  guarda en memoria con su versión y se suelta al retirarla del historial.
- El presupuesto del frontend mide por separado lo que se descarga al abrir la
  app (límite estricto, fijado en lo que pesa hoy) y el total de todas las
  fases (límite con un 10 % de margen); antes sumaba también lo que solo se
  carga al abrir una fase, y mover código fuera del arranque no lo bajaba.
- El arranque ya no espera a limpiar temporales de sesiones anteriores, abre
  a la vez los catálogos de tareas y de entregas, y lanza en paralelo sus
  primeras peticiones al motor. Tres paneles secundarios se cargan al usarse.
- En la vista previa de Revisar, las cabeceras reservan el sitio del perfil
  mientras se calcula, y la tabla ya no salta cuando llega; solo una columna
  estrecha con varias señales crece unos 9 píxeles (AUD-068).
- En Explorar, el nombre largo de una barra se lee en dos líneas y entero al
  pasar el cursor (AUD-070), y la franja de cifras ya no muestra bloques grises
  cuando la última fila no se llena (AUD-071).
- Mientras Columnia está ocupada, los controles de Cargar, de los proyectos, de
  las tareas reutilizables, de la conexión a la base de datos, de Preparar y de
  la comparación de Revisar indican a qué esperan, y los botones principales
  siguen recibiendo el foco para que un lector de pantalla lo lea (AUD-059).
- La barra superior ya no cambia de altura mientras dura un análisis: el estado
  dice «Sin guardar · en espera» y el motivo completo se ve al pasar el cursor
  (AUD-117).
- El selector de controladores de SQL Server ya no ofrece el antiguo «SQL
  Server» de Windows, que no puede cifrar la conexión; una conexión guardada
  con él explica por qué no conecta (AUD-101).
- Revisar y Preparar llaman siempre igual a las dos cosas: «marcador «sin
  dato»» al texto que significa ausencia (`N/A`, `-`…) y «nulo» a la celda
  sin valor. Antes se mezclaban «marcador de vacío», «de ausencia»,
  «centinela», «vacío» y «valor vacío» (AUD-084).
- La consulta SQL se llama «Consulta SQL» en Revisar, en su panel y en su
  editor, y «Explorar» queda solo como nombre de la fase; el desplegable de
  gráficos de Revisar pasa a «Ver análisis detallado» (AUD-085).
- La ayuda del campo «Base de datos» de los formularios de conexión se lee
  entera bajo el campo; antes era el texto de relleno y se cortaba. La ayuda
  de esquema y tabla del script de SQL Server y el LEEME del paquete BULK
  INSERT dicen con una frase completa qué pasa con lo que se deja vacío
  (AUD-086).
- El resumen de «Licencia y privacidad» dice las dos veces en que Columnia se
  conecta a un servidor: para leer una tabla en Cargar y para escribir en
  Entregar (AUD-087).
- El aviso de tiempo de espera de una base remota explica sus límites sin
  términos internos: 15 s para conectar, 30 s para listar las tablas, 30 s por
  bloque de filas y 300 s por consulta (AUD-088).
- Los errores de la entrega a una base de datos dicen «bloque de filas» y
  «consulta» también cuando falla una inserción o el servidor rechaza la
  consulta, no «lote» ni «sentencia» (AUD-119).
- Cargar llama «nulo» a la celda sin valor en sus avisos, y «Privacidad
  local» dice que elegir una base de datos en Cargar abre una conexión que
  solo lee y que las filas leídas se quedan en el equipo (AUD-120).
- La celda sin valor se llama «nulo» en toda la interfaz: las tablas pintan
  «∅ nulo», Preparar dice que las celdas que no encajan «quedarán nulas»
  («Convertir y dejar nulas») y la cabecera de columna, «sin nulos»
  (AUD-121).
- La ayuda de `columnia-cli` (`--help`, `transform` y `project-export`) lista
  también los formatos `sqlserver-script` y `sqlserver-bulk`, que ya
  aceptaba (AUD-095).
- Los paneles «Preferencias y recursos» y «Licencia y privacidad» se cierran
  con Esc (el foco vuelve a su botón) y con un clic fuera (AUD-063).
- Si el motor no arranca, Cargar lo dice con el motivo y qué hacer («Cierra y
  vuelve a abrir Columnia…»), en vez de pedir «la aplicación de escritorio»
  (AUD-066).
- En ventanas estrechas, la etapa Revisar marca con un punto y un subrayado
  discontinuo que hay que revisarla de nuevo, y las etapas terminadas conservan
  el ✓ (AUD-065).
- Una celda sin valor se muestra como «∅ nulo» dentro de un recuadro, y ya no
  se confunde con un texto escrito en el dato (AUD-067, AUD-121).
- Los avisos de recuperación de Cargar y las guías nombran la tarjeta
  «Proyecto», no la sección «Continuar un proyecto», que ya no existe
  (AUD-064).
- Un dataset traído de una base de datos con el límite de filas alcanzado, o
  con textos recortados o caracteres sustituidos, lo dice en la barra superior
  («Parte de la tabla: primeras 100.000 filas de dbo.Ventas») y en el resumen
  de Entregar, también tras reabrir el proyecto. El catálogo de proyectos pasa
  a la versión 17 (se hace una copia `.bak` antes de migrar; una versión
  anterior de Columnia ya no lo abre) (AUD-061).
- El motivo de «Exportar» bloqueado nombra todas sus causas: falta analizar la
  compatibilidad con el destino, el dataset no cabe en Excel o hay una
  operación en curso (AUD-060).
- Con «Guardar proyecto» desactivado, las etapas y los botones «Volver» y
  «Continuar» enlazan el motivo de la espera (AUD-059).
- Mientras se importa de una base de datos ya no aparece «Esperando la
  selección y verificando el formato local…», solo el progreso de la
  importación (AUD-062).
- A 320 píxeles de ancho, Preparar, Cargar › Base de datos y Entregar ya no se
  salen de la pantalla, los nombres de las etapas no se parten a media palabra
  y el campo Servidor ocupa su propia fila (AUD-055).
- Con una barra superior más alta (un nombre de archivo largo), el foco al
  tabular y el panel lateral de Preparar ya no quedan debajo de ella (AUD-058).
- Accesibilidad con lector de pantalla:
  - En Entregar, «Exportar» bloqueado sigue en el orden de tabulación y su
    motivo se anuncia y se lee como descripción del botón (AUD-049).
  - En los formularios de conexión, Servidor y Usuario se marcan como
    obligatorios, y el campo que falta lleva el motivo de por qué no se puede
    continuar (AUD-050).
  - Cada cabecera de columna de la vista previa se nombra con nombre y tipo, y
    su perfil (completitud, distintos, rango y la forma del histograma) se lee
    como descripción (AUD-051, AUD-052).
  - Preparar tiene un único bloque «Historial de cambios», y el cajón SQL
    ordena sus títulos sin saltos de nivel (AUD-053).
- El histograma de las cabeceras se ve con más contraste en los temas claros
  (AUD-052).
- El nombre del dataset y las columnas clave se parten en varias líneas en lugar
  de cortarse con «…», también en ventanas estrechas (AUD-054).
- Tras analizar la calidad de un CSV grande, todas las exportaciones (CSV, JSON,
  SQL, Parquet, Excel, SQLite y paquete) leen la copia que dejó el perfil en
  lugar de volver a leer el CSV; el archivo exportado sale igual (AUD-109).
- Con un CSV sin encabezado, las correcciones seguras, Explorar y la versión de
  partida del historial también reutilizan la copia del perfil (AUD-110).
- Rellenar vacíos con la mediana en un archivo grande calcula todas las
  medianas en una sola lectura (AUD-111).
- El paquete BULK INSERT de un archivo grande se prepara unas 3,5 veces más
  rápido: escribe el CSV con varios hilos y, desde 128 MiB, lo guarda en el ZIP
  sin comprimir, con la barra avanzando mientras se empaqueta. El ZIP de un CSV
  grande pesa ahora casi lo mismo que el CSV (AUD-041).
- Las copias de trabajo que escribe DuckDB guardan grupos de 65.536 filas, igual
  que el bloque con que las lee el perfil: cada trozo se descomprime una sola vez
  y la pasada de lectura tarda un tercio menos (AUD-043).
- La exportación a script T-SQL escribe cada valor directo al archivo, sin
  cadenas intermedias por celda ni por byte de un binario; el script sale
  idéntico (AUD-040).
- Detectar filas duplicadas exactas ya no convierte a texto cada celda no
  textual (AUD-039).
- Tras analizar la calidad de un CSV grande, «Validar contrato», ver y
  resolver conflictos, la tendencia numérica y el largo del texto del script
  T-SQL y del paquete BULK INSERT leen la copia que dejó el perfil en lugar de
  volver a leer el CSV entero. La tendencia ya no bloquea el resto de la app
  mientras se calcula (AUD-034).
- Preparar un archivo grande convierte números, fechas y huecos más rápido:
  comprueba todas las columnas en una sola lectura y en paralelo, deja de leer
  las que ya no pueden convertirse y calcula todas las medianas en una sola
  consulta, que además se puede cancelar (AUD-035, AUD-036).
- Con «Script T-SQL», Entregar avisa antes de exportar cuando el script puede
  ser demasiado grande para que SQL Server lo acepte en un solo lote (unos
  100 MB estimados; el límite es 256 MB), y ofrece cambiar al paquete BULK
  INSERT con un botón. El aviso no impide exportar (AUD-014).
- Las tablas importadas desde una base de datos se guardan en bloques del mismo
  tamaño que el resto de Columnia, así que se leen y exportan más rápido
  (AUD-037).
- Revisar dice cómo se calculó el perfil: de todas las filas, en memoria con
  Polars o por bloques con Polars y DuckDB, cuánto tardó y a qué hora. Los
  perfiles guardados antes en un proyecto no lo muestran.
- Entregar resume junto al botón lo que va a exportar: destino y formato, la
  tabla y qué se hará con ella, filas y columnas, la calidad validada y cómo
  salen los datos personales. En pantallas anchas queda fijo abajo mientras se
  recorren las opciones.
- Entregar empieza por el destino de la copia: Archivo, SQL Server, Power BI u
  Otra base de datos, cada uno con sus formatos y una línea que explica cada
  uno. Power BI pasa a ser un destino propio cuyo botón principal exporta y
  abre el archivo.
- Cargar empieza por la fuente de los datos: Archivo, Base de datos, Ejemplo o
  Proyecto, y muestra solo el panel de la elegida. Tras un cierre inesperado
  abre directamente en los proyectos guardados.
- En pantallas estrechas, los selectores de formato de Entregar ocupan todo el
  ancho.

- Nuevo shell de trabajo. La barra lateral queda en la marca, el espacio
  «Analizar» y las cinco etapas: solo la actual lleva descripción, una etapa
  terminada se marca con ✓ y la etiqueta «Revisar de nuevo» se conserva;
  desaparecen «Ahora», «Después» y «Hecho». Una barra superior muestra en
  todas las etapas el archivo activo con filas, columnas y tamaño, el estado
  de guardado, el estado del motor y «Guardar proyecto»; por eso Revisar,
  Preparar, Explorar y Entregar ya no repiten el nombre del archivo. El
  trabajo ocupa todo el ancho, sin tarjeta alrededor. En ventanas estrechas o
  al 200 % la barra lateral se convierte en una franja sobre el trabajo que
  deja más del 60 % de la altura libre (UX-02). El estado del motor y del
  guardado se nombran siempre con texto; el punto de color solo acompaña.
- En la vista previa de Revisar, cada columna resume bajo su nombre y tipo
  cuántas celdas tienen valor (con una barra), cuántos valores distintos hay
  («todos distintos» en un identificador), su rango y, si es numérica, una
  mini distribución; también avisa con texto de valores con otro tipo,
  espacios sobrantes, marcadores de vacío o acentos mal leídos. Las cifras son
  de todas las filas, no de la página visible, y aparecen en cuanto termina el
  análisis de calidad.
- Revisar ordena lo que hay que arreglar por lo que le hace al análisis y lo
  dice debajo de cada problema: primero lo que altera conteos y sumas
  (duplicados, marcadores de «sin dato»), luego lo que afecta a filtros y
  uniones (espacios), después lo que solo mejora el formato (números, fechas)
  y al final lo opcional (rellenar huecos).
- Entregar pone el contrato de calidad y la exportación lado a lado en
  ventanas anchas. Mientras exportar está deshabilitado, debajo de los botones
  se lee qué falta (confirmar que se exporta sin validar, decidir sobre los
  datos personales o corregir una regla), y «Las reglas se comprobarán antes
  de crear la copia» aparece junto a ellos.
- Los botones deshabilitados del área de trabajo se dibujan con un borde
  discontinuo en lugar de un bloque gris, para no pesar más que los activos.
- El historial de Preparar sale de «Diagnóstico y herramientas avanzadas» y
  queda a la vista en una columna a la derecha (debajo en ventanas estrechas).
  Es una línea de versiones del origen a la última: la actual va resaltada y
  las deshechas, atenuadas y marcadas «Deshecho · se puede rehacer». Deshacer
  y Rehacer están siempre ahí, y el uso de disco y la política de retención
  pasan a «Espacio del historial», plegado.
- Explorar muestra los indicadores en una sola franja en lugar de tarjetas
  sueltas, cada gráfico dice qué representa («Filas por valor»,
  «Distribución», «Filas en el tiempo») y las barras tienen más contraste.
- Nueva preferencia de densidad en Preferencias y recursos › Apariencia:
  «Compacta» estrecha tablas, títulos y márgenes para ver más filas y
  columnas; los botones conservan su tamaño de 44 px. Se recuerda entre
  sesiones.
- «Consulta SQL» en la barra superior abre la consulta local en un panel
  lateral desde cualquier etapa, sin tener que ir a Revisar › Más análisis.
  La consulta aparece abierta, comparte historial y motor (Polars o DuckDB)
  con la de Revisar, no modifica el dataset y se cierra con Esc devolviendo el
  foco al botón. Un resultado con muchas columnas se desplaza dentro de su
  tabla: antes ensanchaba el panel y dejaba «Cerrar» fuera de la ventana, y
  en Revisar › Más análisis ensanchaba toda la página.
- En una ventana de móvil, «Preferencias y recursos» y «Licencia y
  privacidad» van uno debajo de otro: lado a lado, los botones de tema
  quedaban por debajo de 24 px de ancho.
- En archivos grandes, la lectura de filas prepara el bloque siguiente mientras
  analiza el actual, calcula a la vez huellas y columnas, y la copia de trabajo
  y el conteo de valores distintos usan hasta 1 GB de memoria en DuckDB (con
  512 MB la copia tardaba el doble). 2019-Oct pasa de 80 s a 64 s con un pico
  de 1.159 MiB de memoria (REN-01, en curso).
- Al analizar la calidad, una fecha igual a la anterior no se vuelve a
  interpretar: con filas ordenadas por tiempo el mismo instante se repite
  muchas veces y leer uno probaba todos los formatos admitidos. 2019-Oct pasa
  de 92 s a 80 s (REN-01, en curso).
- Acabado visual del flujo:
  - el estado de cada paso de la barra lateral es una pastilla y «Revisar de
    nuevo» va contorneado;
  - la superficie de trabajo se eleva un poco en los temas claros;
  - el archivo activo lleva un icono de documento;
  - solo la pestaña activa se subraya, con el color de acento;
  - las celdas sin valor dicen «vacío» y los números de la vista previa se
    alinean a la derecha;
  - un gráfico de categorías suelto ocupa la fila entera en Explorar;
  - «Continuar» atenuado en Preparar ya no parece deshabilitado y un botón
    secundario deshabilitado sí lo parece.

  La galería de `docs/images/gallery/` se rehízo con la interfaz actual.
- Al final del análisis de calidad de un archivo grande, la tendencia temporal
  y las correlaciones se calculan a la vez, las fechas de cada bloque se leen
  en paralelo y la barra avanza con las filas leídas; el conteo de valores
  distintos muestra el progreso de DuckDB mientras lee. 2019-Oct: perfil en
  92 s y la etiqueta cambia como mucho cada 9,1 s (criterio ≤ 10 s). Con
  100 millones de filas, de 208 s a 170 s (REN-01, en curso).
- Medido el disco temporal del perfil con un CSV sintético de 100 millones de
  filas (4,8 GB): necesita 8,5 GiB, unas 1,8 veces el archivo, y tarda 208 s.
  Se mantiene la lectura en una sola pasada, porque leer por columna o por
  lotes ahorraría disco a costa de más tiempo. Sonda `perf_probe_generate_csv`
  (REN-13).
- Comparar por clave archivos de millones de filas es mucho más rápido. Con
  2 millones de filas y 200.000 conflictos, el resumen pasa de 42,6 s a 6,3 s
  y la primera página de conflictos de 47,7 s a 8,4 s (si el otro archivo
  guarda las filas en otro orden, de más de 20 minutos a 8,8 s). Esa primera
  página guarda un índice de los conflictos, y cada página siguiente tarda
  0,5 s en lugar de repetir todo el cruce. Los archivos temporales de la
  comparación ya no se abren de nuevo en cada bloque y las firmas de las filas
  se calculan en paralelo. Sonda `perf_probe_keyed_comparison` (REN-08).
- El análisis de calidad de archivos grandes revisa cada columna de texto en
  partes a la vez; el recuento de categorías y los números siguen en el orden
  de las filas, así que el resultado no cambia. Con 2019-Oct (5,6 GB, 42
  millones de filas) la lectura de filas y columnas pasa de 115 s a 56 s y el
  perfil completo de 223 s a 167 s (REN-01, en curso).
- El conteo de filas y valores distintos de archivos grandes se hace a la vez
  que la lectura de filas, no después: 2019-Oct pasa de 167 s a 139 s y la
  espera más larga sin cambiar la etiqueta, de 70 s a 44 s (REN-01, en curso).
- En archivos grandes, las filas repetidas se cuentan con huellas de 128 bits
  durante la misma lectura, como ya se hacía con las parecidas (la
  probabilidad de error es de una entre 10²³), y DuckDB solo cuenta los
  valores distintos de cada columna. 2019-Oct pasa de 139 s a 92 s y la espera
  tras leer las filas, de 44 s a 10 s (REN-01, en curso).
- Al analizar un CSV grande, «Preparando una copia de trabajo» avanza con el
  progreso real de DuckDB (del 0 al 9 %) en lugar de quedarse 27 s quieto, y
  esa copia se puede cancelar. En 2019-Oct la etiqueta cambia ahora como mucho
  cada 10 s; las filas repetidas siguen siendo 30.220, las mismas que contaba
  DuckDB (REN-01, en curso).
- El análisis de calidad de Revisar es más rápido en archivos medianos: una
  columna de valores distintos (fechas con hora, por ejemplo) se analiza en
  partes a la vez, y categorías, tendencia y correlaciones se calculan en
  paralelo. vmCloud (338 MB, 2 millones de filas) pasa de 4,8 s a 2,7 s
  (REN-01, en curso).
- Diseño más coherente: todos los desplegables usan el mismo indicador (una
  flecha que gira al abrirse) en lugar de mezclar «+», triángulos y cajas
  grises; las propuestas de Revisar son una lista y no parecen botones;
  «Personalizar paso a paso» y «Deshacer último cambio» son botones normales, y
  en Entregar los campos de formato y protección quedan alineados con una ayuda
  más legible.
- Si los datos cambian después de Revisar (por ejemplo, al aplicar un cambio en
  Preparar), la barra lateral marca Revisar como «Revisar de nuevo» en lugar de
  «Después».
- Columnia usa mimalloc como asignador de memoria, le pide devolver enseguida
  la memoria liberada y deja que cualquier hilo recupere las páginas que otros
  abandonan: al recargar 20 veces un CSV de 144 MB, la memoria del proceso pasa
  de crecer de 380 MB a 920 MB a quedarse entre 485 y 510 MB (+5 %), con la
  misma velocidad. La CLI usa la misma configuración (REN-02).
- Columnia reserva menos memoria: la pide a Windows a medida que la llena, no
  por páginas enteras. Al guardar un proyecto desde un CSV de 60 MB, el pico
  reservado baja de unos 1.000 a 530 MB, y con uno de 150 MB, de 1.450 a
  1.065 MB, con la misma velocidad.
- Volver a cargar archivos ya no acumula memoria: desde noviembre, cada CSV
  leído dejaba memoria sin devolver (unos 215 MB por recarga con uno de 150 MB,
  hasta 2.700 MB en 12 recargas). Ahora se queda estable en unos 600 MB.
- Documentación nueva: «Usar Columnia de principio a fin» con problemas
  frecuentes, «Respaldar y restaurar proyectos» (qué hay en
  %APPDATA%\app.columnia.desktop y cómo restaurarlo), un glosario de términos
  internos, y en el README una tabla de compatibilidad y cómo reconstruir el
  entorno en una máquina nueva; CONTRIBUTING fija el español en los commits
  (DOC-19, DOC-20, DOC-21).
- Las correlaciones de Revisar dicen si usan todas las filas o «una muestra de N
  de M filas»; la muestra se reparte por todo el archivo con un desplazamiento
  fijo dentro de cada tramo, así que una serie que se repite cada pocas filas ya
  no la engaña y el resultado es el mismo en cada análisis (PROD-20).
- Al exportar a Excel, las fechas y las fechas con hora se guardan como fechas
  de Excel (con el formato corto de tu configuración regional), así que se
  pueden ordenar y filtrar; las anteriores al 1 de marzo de 1900 y las que
  tienen zona horaria siguen como texto (PROD-18).
- «CSV para Excel» (UTF-8 con BOM y punto y coma) escribe además los números
  decimales con coma, como los espera Excel en español; en archivos grandes que
  se exportan desde el origen, los valores salen tal como estaban escritos
  (PROD-17).
- Una entrega ODBC con un lote INSERT bloqueado (por ejemplo, por un bloqueo de
  tabla) se detiene a los 30 s en lugar de a los 300 s, así que Cancelar y el
  error llegan antes; ODBC no permite interrumpir con seguridad una llamada ya
  en curso (PROD-16).
- El panel automático de Explorar deja fuera las columnas que parecen claves:
  texto con un valor distinto en casi cada fila y números de fila con huecos.
  «Personalizar» las sigue ofreciendo.
- El análisis de calidad de Revisar es unas 2,5 veces más rápido en archivos medianos (338 MB: de 12 s a 5 s) y en archivos grandes muestra qué paso está haciendo tras leer las filas (REN-01, en curso).
- Cada cambio de Preparar añade a su «Último resultado» un resumen común:
  cuántas celdas quedaron vacías, cuántas filas se quitaron y si se puede
  deshacer; el motor lo calcula al publicar el cambio y desaparece en cuanto el
  dataset cambia por otra vía.
- La consola SQL de Revisar lista las columnas del dataset; pulsar una la
  inserta donde está el cursor, entre comillas dobles si el nombre lleva
  espacios, comas, comillas o empieza por un número, de forma válida para Polars
  y DuckDB.
- La receta convierte a decimal textos con coma decimal: al elegir «Decimal»
  aparece «Separador decimal» con punto o coma, y con coma «1.234,5» pasa a
  1234,5 (el punto agrupa los miles); en archivos grandes esa conversión se hace
  en memoria.
- «Copia lista» dice ahora cuántas filas se exportaron, en qué carpeta (solo su
  nombre) y cuántas celdas de un CSV empezaban como una fórmula y se guardaron
  como texto. Verificado además que «Archivos recientes» explica que «Elegir de
  nuevo» abre el selector, porque Columnia no guarda rutas.
- Explorar es más accesible: el histograma y la tendencia tienen «Ver como
  tabla» con sus cifras exactas (la tendencia de más de 24 periodos se resume
  por año), y cada gráfico de columnas es una sola parada de Tab con flechas,
  Inicio y Fin para moverse entre sus columnas.
- Revisar y Entregar con menos clics: al resolver conflictos por clave hay
  botones para conservar el activo o usar el comparado en toda la página, y para
  aplicar esa elección a los demás conflictos, también los de páginas no
  abiertas; con un contrato de calidad incompleto, Entregar ofrece añadir solo
  las comprobaciones sugeridas que faltan.
- El baseline de accesibilidad visual solo acepta capturas del commit actual sin
  cambios pendientes y exige que la inspección mida el tamaño mínimo de los
  objetivos táctiles.
- El gate de cobertura rechaza un resumen anterior a los fuentes, exige un
  mínimo global y cubre también Cargar, Explorar y la comparación.
- El gate de inventario IPC cruza los comandos registrados en Rust con las
  llamadas invoke del puente TypeScript (falla con un comando huérfano en
  cualquier sentido), ignora comentarios y ya no exige un número fijo de
  comandos.
- Todas las suites de pruebas de las herramientas (tools/*.test.mjs) se ejecutan
  con «npm run test:tools» y forman parte de la comprobación completa.
- La automatización del diálogo nativo de archivos falla si el diálogo se cierra
  sin que el script elija el archivo (cancelación), exige que un guardado
  escriba un archivo nuevo y nunca envía teclas a otra ventana que tenga el
  foco.
- El smoke de escritorio solo aprueba si la ventana llega a verse, comprueba el
  panel de proyectos con sus pruebas reales en vez de buscar texto en el código
  y, como la captura de evidencia de release, restaura los datos reales de la
  app al terminar.
- El gate de rendimiento ya no acepta mediciones de otro commit o anteriores al
  commit actual: pide volver a medir.
- La sección de comparación de Revisar tiene pruebas para cada aviso de error,
  los bloqueos de consolidación, los estados de los botones y la paginación de
  conflictos (cobertura 95 %).
- Las pruebas de comparación ejercitan las mismas funciones de lectura que usa
  la app (sin copias de prueba) y comprueban que cada una se detiene al
  cancelar.
- El resultado de una comparación dice cómo se leyó el archivo comparado: qué
  hoja del libro (y si había más) y que la primera fila es el encabezado.

- Las pruebas del análisis ODBC usan los nombres de tipo que produce Polars y
  recorren el flujo «Añadir» con un dataset real.
- Los tres motores de recetas validan renombrados, filtros y el nombre de la
  columna calculada con las mismas funciones y mensajes, y una prueba ejecuta
  cada paso de receta en los tres y exige el mismo resultado.
- Recetas en memoria más rápidas: validar conversiones, filtros y cálculos ya no
  copia columnas enteras como texto (5 M filas: 10,9 s → 6,3 s; el pico de
  memoria queda en la carga más una copia del resultado) y los resúmenes por
  grupo buscan cada columna una sola vez.
- Las pruebas de recetas comparan de verdad el camino en memoria con el lazy y
  el de archivos grandes, también con datos partidos en varios bloques.
- «Abrir en Power BI» revisa el CSV exportado en segundo plano: la ventana sigue
  respondiendo aunque el archivo pese varios GB (REN-04).
- Explorar calcula el panel sin bloquear el dataset, así que paginar, deshacer o
  guardar no esperan a que termine (con 1 000 000 de filas tarda 50 ms, 33 ms
  con un filtro) (ARQ-04). Las barras de la tendencia y del histograma miden al
  menos 24 px de ancho: con muchos periodos la fila se desplaza en lugar de
  estrecharlas, y la barra elegida lleva una marca además de su intensidad
  (ACC-01).
- Paginar una consulta DuckDB sobre un dataset en memoria sin historial
  reversible ya no escribe todo el dataset a disco en cada página: la copia de
  consulta se escribe una vez por versión del dataset (REN-05).
- Los archivos grandes con columnas de texto libre (descripciones, comentarios)
  se analizan y se limpian mucho más rápido. Un valor de más de 64 bytes no
  puede ser un marcador «sin dato», un número ni una fecha, así que ya no se
  normaliza ni se intenta interpretar; sigue contando para longitudes,
  codificación rota y espacios sobrantes. Después de un cambio el análisis usa
  los datos en memoria en vez de releer la copia del historial, y rellenar huecos
  ya no copia cada texto. Con un CSV de 486 MiB (368 428 filas, 27 columnas) el
  análisis posterior a un cambio pasa de 12,3 s a 3,3 s y calcular el plan de la
  propuesta de 5,4 s a 1,5 s. Los resultados no cambian.
- El análisis de calidad, que se repite al cargar y después de cada cambio, es
  unas 2,5 veces más rápido: cada valor distinto de una columna con repeticiones
  se analiza una vez y se pondera por su frecuencia, y los duplicados parecidos se
  reparten entre todos los núcleos y se calculan recorriendo cada columna en
  orden. Con 300 000 filas pasa de 2,0 s a 0,7 s. Los resultados no cambian.
  En `npm run perf:benchmark` (880 000 filas, 100 MiB) guardar un proyecto con
  su perfil pasa de 28,2 s a 3,2 s.
- Aplicar las correcciones recomendadas es unas 3 veces más rápido (1,4 s a
  0,5 s con 300 000 filas): las columnas de texto se limpian en paralelo y solo
  se copian las celdas que cambian. «Recortar espacios» pasa de 174 ms a 16 ms.
- Exportar a Excel es unas 3,5 veces más rápido (4,2 s a 1,2 s con 300 000
  filas); el libro generado es el mismo.
- Guardar cada paso en el historial es unas 4 veces más rápido (340 ms a 90 ms):
  el snapshot Parquet se escribe en grupos de 65 536 filas en lugar de 4 096.
- `npm run tauri dev` y las pruebas Rust compilan optimizado el código
  (`opt-level = 2` para las dependencias y `1` para Columnia). Con un CSV de
  300 000 filas, cargar y analizar pasa de 30 s a 10 s y aplicar la propuesta de
  28 s a 4,5 s en la app de desarrollo; la compilación incremental pasa de 20 s a
  25 s.
- Revisar anuncia exactamente los cambios que Preparar va a proponer («Recortar
  espacios en 100 101 celdas», «Quitar 301 filas duplicadas»…), con el mismo
  modelo. Antes podía contar «valores vacíos» que la propuesta no rellena y
  callar los marcadores, espacios y tipos que sí cambia. Las cifras de vacíos y
  tipos siguen en «Más análisis y herramientas».
- El resultado de Preparar muestra «Valores sin dato» contando los vacíos y los
  marcadores como «N/A»: convertir marcadores en vacíos reales ya no aparece como
  si los datos empeoraran (antes, 83 418 → 158 334 «valores vacíos»).
- Mientras «Aplicar N cambios» espera (análisis en curso, simulación del relleno
  o una respuesta sobre fechas), «Continuar a Entregar» sigue como acción
  secundaria en lugar de pasar a principal durante un momento.
- RV06: la lista de cambios del historial en Preparar inicia plegada para dar espacio al dataset y al resultado reciente. Deshacer/Rehacer y el resumen accesible del historial permanecen visibles.

### Interno

- Las pruebas del frontend, el lint y la comprobación de tipos usan Bun 1.5
  (`bun test`, `bun lint` y `bun check`) en lugar de Vitest, oxlint y `tsc`;
  Vitest queda solo para la cobertura, porque Bun no mide ramas ni sentencias.
  `npm run fmt` formatea los archivos con cambios. El lockfile baja de 200 a 161
  paquetes; nada de esto llega al instalador.
- Pruebas más fiables: sin esperas fijas ni topes por prueba (reloj simulado en
  Vitest, mediciones reintentadas en Playwright y un tope global de 15 s); la
  higiene del CSS recorre todas las hojas de `src/`; la expulsión de la copia
  del perfil se prueba con la capacidad real; el simulador E2E usa los tipos
  del puente y hay un E2E de entrega a SQL Server por clave; el corte de 900 px
  y el zoom al 200 % del shell se miden en el navegador; y las estructuras de
  conexión y entrega a bases de datos entran en la paridad Rust↔TypeScript
  (AUD-078, AUD-080, AUD-081, AUD-083, AUD-113; AUD-082 en curso).
- Si fallan las pruebas de la interfaz, el reporte de `check.ps1` nombra la
  prueba, su archivo y el principio del error, y conserva el JSON completo de
  Vitest. Cancelar el conteo de valores distintos mientras se prepara da
  siempre el mensaje de cancelación, con lo que `cargo test --lib` deja de
  fallar a ratos con el equipo cargado (AUD-082, AUD-118).
- Documentación al día: el modelo de amenazas distingue la CSP de producción
  de la de desarrollo y dice que la importación avisa del canal sin cifrar en
  el diálogo nativo; el README nombra los tres motores de Cargar y su lema
  ya no promete que los datos nunca salen del equipo (AUD-089 a AUD-092).
- El README dice cómo validar Rust y frontend con `check.ps1`, `DESIGN.md`
  da la ventana mínima real (900 × 640), cada función de `reviewModel.ts`
  tiene su comentario y estas notas nombran la tarjeta «Base de datos» de
  una sola forma (AUD-093, AUD-094, AUD-096, AUD-097).
- Las tareas cerradas de la revisión del 2026-11-05 pasan de `ROADMAP.md` a
  `HISTORICO.md`; el ROADMAP queda solo con lo pendiente.
- El arranque de la interfaz carga unos 43 kB menos: el modelo de Entregar, los
  paneles «Base de datos» y «Proyecto» de Cargar y el diálogo de diagnóstico
  llegan cuando hacen falta (AUD-116).
- `DESIGN.md` describe la paleta real de la barra lateral (oscura en todos los
  temas), las pantallas Cargar, Preparar y Explorar y los puntos de corte del
  shell; la tabla de contraste mide cinco pares más de la barra (AUD-069,
  AUD-072).
- `node tools/check-bundle.mjs budget` avisa cuando el `dist` no se compiló
  con el target de Windows (un build manual sin `TAURI_ENV_PLATFORM` pesa unos
  28 kB más y puede dar un falso rojo). Revisado el contenido del bundle
  (AUD-079).
- El presupuesto del bundle de la interfaz sin comprimir sube de 896 a 928 KiB
  (comprimido sigue en 240 KiB); la revisión de su contenido se hizo en AUD-079.
- Las páginas de conflictos leen las filas comparadas por tramos ordenados y en
  paralelo, en vez de una lectura por fila (hasta 45 veces menos con filas
  cercanas; unas 3 con filas dispersas; AUD-038). Revisar
  reutiliza los formateadores de números y no vuelve a pintar la cabecera de una
  columna cuyo perfil no cambió (AUD-042).
- El comentario `SAFETY` de `NativeDuckDb` nombra la restricción de que solo
  un hilo a la vez ejecuta sentencias en la conexión (AUD-033).
- El error de memoria de DuckDB se reconoce en un solo sitio, con una prueba que
  lo provoca de verdad, y Entregar ya no decide nada por el texto de un mensaje
  (AUD-030).
- Pruebas nuevas de lo que podía romperse sin avisar: la importación desde
  bases de datos (tope de filas, recorte, cancelación y error a mitad), la
  entrega T-SQL y BULK INSERT ejecutada contra un SQL Server real con nombres
  y valores hostiles, la cancelación y el fallo a mitad en la etapa a disco y
  en esas dos exportaciones, y la paridad del IPC de importación y T-SQL. El
  perfil Full vuelve a pasar sin bajar umbrales, y los umbrales de cobertura de
  Rust, que nunca se habían versionado, entran en git (AUD-073 a AUD-077).
- La conversión de columnas a fecha y el relleno de huecos se escriben en un
  solo sitio (`dataset/column_typing.rs`), compartido por la ruta en memoria y
  la etapa en disco. Prueba nueva de la mediana de DuckDB contra la de la ruta
  en memoria (AUD-025).
- El roadmap solo lista lo pendiente: la revisión del 2026-10-01, aplicada, se
  archiva con sus casillas en docs/archive/2026-10/ y quedan seis hallazgos de
  rendimiento y de MySQL con lo hecho y lo que falta.
- Primera prueba de mutación (cargo mutants) sobre csv_formula_safety,
  date_inference, dataset_fingerprints y file_validation: 107 de 121 mutantes
  detectados; tres tests nuevos matan seis de los nueve supervivientes y el
  informe docs/reference/mutation-testing.md explica los tres restantes y cómo
  repetirla (QA-57).
- Los E2E ejecutan axe-core (@axe-core/playwright, reglas WCAG 2.2 A/AA) en las
  cinco etapas de los seis temas dentro del recorrido de contraste, y un test
  comprueba que una violación nueva, como un botón sin nombre, hace fallar
  (QA-56).
- La cobertura Rust tiene puerta: el perfil Full falla si un módulo baja de su
  mínimo en fixtures/coverage/rust-coverage-thresholds.json (la medida del
  2026-10-08 menos un punto) o si aparece un módulo sin umbral (QA-60).
- Un test fija que, en archivos grandes, 01/02/2025 se convierte en 1 de febrero
  con DMY y en 2 de enero con MDY, y que 1.234,50 y 1,5 se leen como 1234,5 y
  1,5 con coma decimal, igual que en memoria (QA-59).
- Un test fija que los JOIN por DuckDB emparejan las claves exactamente igual
  que Polars: «007» no es «7», mayúsculas y espacios cuentan, y una clave nula
  nunca empareja (QA-58).
- Comprobado que npm run test:tools ejecuta todos los node --test de tools/ y
  que tools/check.ps1 lo invoca (QA-61).
- Los smokes de escritorio y del instalador avisan si hay una Columnia instalada
  abierta y fallan si al terminar cambió el registro, los accesos directos o
  algún archivo de %APPDATA%\app.columnia.desktop (ruta, tamaño y fecha), aunque
  mida lo mismo (OPS-25).
- Todos los summary.json de smokes, benchmarks, probes y gates llevan una
  cabecera común (tools/evidence.psm1: commit, rama, árbol con cambios, versión
  y horas), y check-performance-baseline rechaza la evidencia de otro commit o
  medida con cambios sin commit (OPS-24).
- El inventario IPC ya no repite cifras en AUDITORIA.md: el recuento vive en
  docs/reference/ipc-inventory.json y el gate falla si un comando se añade o se
  quita sin regenerarlo, con un test que lo comprueba (QA-62).
- Las skills locales del agente (.agents/ y skills-lock.json) dejan de
  versionarse y quedan solo en local (LIM-15).
- Los errores del motor se reconocen en un solo sitio, src/bridge/errors.ts: un
  BridgeError con code (cancelled, legacyEncoding u other) e isCancellation();
  la cancelación y la codificación heredada se deciden por ese código y las 39
  copias de «error instanceof Error ? error.message : String(error)» usan
  errorMessage(). Rust sigue devolviendo texto con marcadores estables que una
  prueba compara a ambos lados.
- DESIGN.md incluye la tabla de contraste de cada tema, generada con node
  tools/contrast-table.mjs desde los tokens de src/styles.css (su única fuente,
  que el test de accesibilidad ya leía); una prueba falla si la tabla queda
  desfasada. El token --control-border ya existía.
- `DeliveryPhase.tsx` pasa de 2 209 a 1 116 líneas: el editor de reglas de
  calidad va a `QualityRulesEditor.tsx`, los presets de entrega a
  `DeliveryPresets.tsx` y el resultado de la exportación a `DeliveryResult.tsx`,
  que tiene su propio estado y lo reinicia en cada exportación. El
  comportamiento no cambia. Se quitan reglas CSS sin uso de `quality-overview`.
- Sonda de tiempos opt-in del camino interactivo (cargar, perfil, correcciones,
  historial, exportar) sobre un CSV sintético: `perf_probe_tests.rs`, con
  `COLUMNIA_PROBE_ROWS`. El flujo de Preparar de la sonda nativa guarda una
  captura por fase si se define `COLUMNIA_PROBE_SCREENSHOT_DIR`.
- `ReviewPhase.tsx` pasa de 2 759 a 894 líneas: los gráficos van a
  `ReviewCharts.tsx` y la comparación de datasets a
  `DatasetComparisonSection.tsx`. Se quitan unas 130 reglas CSS sin uso. Nuevas
  pruebas de la consulta SQL local (error, cancelación fallida o tardía, motor
  elegido, historial de un proyecto) y de la carga de página de la vista previa.
  La prueba de UX-01 que recarga el mismo archivo espera a que «Seleccionar otro
  dataset» esté habilitado antes de pulsarlo; con la máquina cargada fallaba de
  forma intermitente.
- `smoke:roundtrip` sigue con las demás fixtures cuando una falla, y el probe
  registra si Entregar empieza validando.
- RV21 (QA-02): `npm run smoke:roundtrip` pasa cada fixture de
  `fixtures/roundtrip/` por la app real (cargar, propuesta de Preparar,
  aplicar) y falla si lo anunciado no coincide con los datos resultantes: filas
  duplicadas quitadas, columnas convertidas a número y huecos que «Rellenar»
  rellenaría. La nueva fixture `categorias-con-huecos.csv` reproduce FUN-06. El
  probe también aprueba la conversión Windows-1252, registra la propuesta y los
  tipos finales y comprueba en Entregar si Excel queda bloqueado por sus límites. Nuevo comando IPC de solo lectura `preview_safe_corrections`
  (88 comandos, 73 estructuras compartidas).
- RV22 (CODE-01): los informes locales de fallo registran el crate y la ruta
  interna (`polars-core-0.55.2/src/frame/mod.rs:128`) en lugar de solo `mod.rs`,
  sin incluir carpetas del usuario, para poder localizar un fallo de la beta.
- Documentación reiniciada para una revisión nueva: el roadmap, el contexto, las
  auditorías, el historial de verificación y la cola anterior (hasta el Tier 10)
  pasan sin cambios a `docs/archive/2026-09/`. `ROADMAP.md` queda con los tres
  pendientes, `CONTEXTO.md` con la descripción del sistema (de 1.895 a 616
  líneas) y `AUDITORIA.md` con la ficha de dependencias y controles (de 261 a 97).
  El gate de documentación exige que los tres enlacen su archivo y ya no revisa
  los enlaces dentro de `docs/archive/`.
- Los 9 avisos de dependencias de `useEffect` quedan resueltos sin cambiar
  comportamiento: `useEffectEvent` donde el efecto debe leer el valor más
  reciente sin volver a ejecutarse, y la propuesta de Preparar se reinicia
  durante el render al cambiar. Las pruebas esperan hasta 3 s a los elementos
  asíncronos (antes 1 s, que fallaba de forma intermitente con la suite cargada).
- T10-23 y T10-24: el estado de Revisar (análisis, comparación, unión, SQL
  local y pestañas) vive en `useReviewController` y el de Entregar (formato,
  protección, contrato de calidad y exportación) en `useDeliveryController`.
  `App.tsx` pasa de 39 a 14 `useState` y `ReviewPhase` de 35 a 17 props. Los dos
  controladores tienen pruebas propias y umbral en el gate de cobertura.
- `probe-webview2-cdp.ps1 -RunPrepareFlow` recorre la interfaz real con un CSV
  grande (`tools/generate-prepare-probe-csv.mjs`): importa, aplica la propuesta
  de Preparar y mide la respuesta de `get_app_info` mientras tanto. El área de
  trabajo expone `data-busy-reasons` (solo nombres de estado) para diagnosticar
  qué mantiene ocupada la app.
- T10-25: `npm run lint` ejecuta oxlint (reglas de hooks de React y de
  corrección) en todos los perfiles de `check.ps1`, incluido Fast. `npm run build`
  comprueba el código de producción con `tsconfig.app.json`, sin tipos de Node
  ni de Vitest. Se corrigieron 15 errores (imports y variables sin uso, un
  escape innecesario) y `useConsolidatedDataset` pasa a llamarse
  `adoptConsolidatedDataset` porque no es un hook.
- T10-18: el perfil Full mide la cobertura Rust con `cargo llvm-cov` y guarda
  una línea base por módulo en `.local/validation` (sin umbral todavía). La
  cobertura crítica del frontend añade umbrales de no retroceso para
  `deliveryModel.ts` y `ReviewPhase.tsx`.
- Reauditoría del 2026-09-23 (código, seguridad, accesibilidad, UI/UX,
  arquitectura, QA, documentación y DevOps): abre el Tier 10 en
  [`ROADMAP.md`](ROADMAP.md) con 33 tareas (T10-01 a T10-33) y consolida el
  dictamen en [`AUDITORIA.md`](AUDITORIA.md). No cambia el producto. El
  motivo de cada decisión está en [`CONTEXTO.md`](CONTEXTO.md).
- T10-17: los smokes nativos respaldan y restauran los datos reales de Columnia,
  así una corrida interrumpida ya no deja proyectos ni tareas sintéticas en el
  catálogo de la persona.
- T10-19: los E2E comprueban el contraste WCAG AA de las fases cargadas en los
  temas claro, oscuro y sistema con SO oscuro.
- T10-32: hook opcional de pre-push (`.githooks/pre-push`) que ejecuta el perfil
  Fast y Clippy antes de publicar; no es CI y se activa por clon.
- T10-20: `THREAT_MODEL.md` cubre ahora la entrega ODBC, el SQL local con
  DuckDB y los catálogos locales, con cifras actuales del inventario IPC.
- T10-21: `CONTEXTO.md`, `README.md` y `ROADMAP.md` dejan de contradecirse en
  módulos RV16, cifras de pruebas, estado del harness Rust y versión publicada.
- T10-29: la evidencia JSON del smoke CDP conserva los objetos anidados en
  lugar de guardarlos como `System.Object[]` o `@{…}`.
- T10-31: `release.ps1 -DryRun` muestra el plan antes de ejecutarlo y documenta
  que recorre los mismos gates y builds que el corte real, porque el
  orquestador nunca publica y el dry-run del updater verifica artefactos firmados.
- T10-09: la ficha de dependencias de `AUDITORIA.md` se regenera desde
  `package.json` y `Cargo.toml` y `docs:check` falla ante cualquier
  diferencia; registra la subida de versiones mayores de `cb86ea5`.
- T10-08: el gate documental ya no acepta la versión mencionada en prosa:
  exige la cabecera `## [Unreleased]` o `## [x.y.z]`, y los perfiles Release y
  Package exigen la sección de la versión antes de publicar.
- T10-07: `network:check` valida por fin la CSP real (`app.security.csp` y
  `devCsp`, como objeto o texto) y exige que exista; desde su creación leía
  una ruta inexistente y nunca podía fallar. Además, el uso de ODBC y del
  updater queda limitado a sus módulos declarados.
- Verificación nativa: el smoke de selectores Win32 sigue el preflight
  unificado de esquema para tareas reutilizables; el benchmark sostenido
  reintenta la medición de disco si un archivo temporal desaparece durante el
  recorrido; el gate de rendimiento interpreta `observedAt` sin depender de la
  cultura de Windows cuando se ejecuta con PowerShell 7.
- El gate Full vuelve a pasar Clippy con `-D warnings`: se eliminan 20 helpers
  huérfanos tras la modularización de RV16, 42 helpers usados solo por pruebas
  quedan bajo `#[cfg(test)]` y se corrigen closures, préstamos y casts
  redundantes. No cambian rutas Tauri, contratos JSON ni comportamiento; el
  gate Full pasa con 457/457 pruebas frontend, 494 pruebas Rust (5 ignoradas)
  y 22/22 E2E.
- El inventario IPC incluye los módulos extraídos de historial y contratos de
  calidad. El corte completo pasa 457/457 pruebas frontend, cobertura crítica
  (86,17 % de sentencias y 81,34 % de ramas), 22/22 E2E, 494 pruebas Rust
  ejecutables con 5 ignoradas justificadas, build, formato, IPC y documentación.
- RV16 extrae los coordinadores de cancelación y publicación atómica de
  Preparar, Review, calidad y preflight de base de datos a
  `dataset/operation_cancellation.rs`; no cambia rutas Tauri, contratos JSON ni
  la semántica de cancelación. `cargo fmt --check`, `cargo check --lib` y la
  suite Rust pasan 494/494 ejecutables.
- RV16 extrae la coordinación de generaciones, locks de publicación y cancelación
  de `DatasetState` a `dataset/operation_state.rs`; las operaciones siguen
  rechazando resultados obsoletos y conservan sus contratos internos.
- RV02/RV04/RV16 separa el parseo cancelable de JSON/JSONL y la inspección de
  columnas en `dataset/json_reader.rs`; se conservan límites, callbacks,
  mensajes de error y rutas Tauri. `cargo fmt --manifest-path
  src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path
  src-tauri/Cargo.toml --lib` y `npm run ipc:check` pasan.
- RV16 separa validación, migración y persistencia atómica de recetas en
  `dataset/recipe_documents.rs`; se conservan el esquema v1/v2, límites,
  nombres de comandos y la validación reutilizable de tareas.
- RV16 mueve la implementación de `undo_last_change`, `redo_last_change` y `get_history_state`, junto con la restauración source-backed del cursor, a `dataset/history.rs`; los wrappers Tauri conservan sus rutas y firmas, y se preservan restauración eager/source-backed, invalidación de perfil y publicación protegida. `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y `npm run ipc:check` pasan. No se ejecutaron pruebas de producto.
- RV16 mueve la orquestación de `compare_history_snapshots` a `dataset/snapshot_comparison.rs`; el comando Tauri conserva nombre, firma y argumentos, junto con validación, progreso, cancelación y comprobación de vigencia. `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y `npm run ipc:check` pasan. No se ejecutaron pruebas de producto.
- RV02/RV04/RV16 separa en `dataset/import_source_inspection.rs` la selección nativa, el drag/drop, la inspección de hojas Excel y la revisión previa de encabezados CSV/TSV. Los comandos Tauri conservan nombres, parámetros y ruta; el trabajo cancelable conserva la generación de carga. `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib`, `npm run ipc:check` y el checker documental pasan. No se ejecutaron pruebas de producto.
- RV02/RV04/RV16 separa en `dataset/source_loading.rs` la carga source-backed, la materialización cancelable, los límites de recursos y los loaders por formato. Se conservan los contratos Tauri, los callbacks de progreso, la detección de cambios en la fuente y los errores de presupuesto; `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check` y `cargo check --manifest-path src-tauri/Cargo.toml --lib` pasan.
- RV02/RV04/RV16 separa en `dataset/spreadsheet_io.rs` la inspección de libros, la conversión tipada de rangos y la escritura/lectura de snapshots por bloques. Se conservan la selección de hojas, los modos de encabezado, los límites de recursos, la cancelación y los contratos Tauri; `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y la suite Rust (494/494 ejecutables) pasan.
- RV04/RV11/RV14/RV16 separa en `dataset/export_io.rs` los escritores y publicadores atómicos de CSV, JSON, Parquet, SQL, Excel, SQLite y Bundle, junto con privacidad y cancelación. Se conserva `copy_file_with_cancel` para proyectos, los contratos Tauri y la salida previa ante fallos; `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y la suite Rust (494/494 ejecutables) pasan.
- RV02/RV04/RV16 separa en `dataset/comparison_io.rs` la carga y persistencia temporal de fuentes comparadas, incluidos snapshots, CSV/JSON/Excel y cancelación. Se conservan los contratos de comparación, publicación atómica y errores; `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y la suite Rust (494/494 ejecutables) pasan.
- RV02/RV04/RV16 separa en `dataset/recipe_eager.rs` la validación, conversiones, filtros, resúmenes y aplicación de recetas sobre DataFrame eager. Se conservan excepciones, contratos y la selección lazy/source-backed; `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y la suite Rust (494/494 ejecutables) pasan.
- RV02/RV04/RV16 separa en `dataset/comparison_engine.rs` los índices derramados, la comparación por claves, los conflictos y JOIN con cancelación. Se conservan las rutas Tauri y los contratos de comparación; `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y la suite Rust (494/494 ejecutables) pasan.
- RV02/RV04/RV16 separa en `dataset/query_execution.rs` los planes source-backed, la lectura por bloques Parquet, las agregaciones, la paginación de consultas y el JOIN local con cancelación. Se conservan las rutas Tauri y los contratos de consulta; `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y la suite Rust (494/494 ejecutables) pasan.
- RV02/RV04/RV16 separa en `dataset/automation.rs` la carga, inspección, transformación, validación y exportación usadas por el CLI, incluidos los caminos source-backed. Se conservan los contratos de automatización y los publicadores atómicos; `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y la suite Rust (494/494 ejecutables) pasan.
- RV16 separa en `dataset/project_history.rs` la captura, restauración y los resúmenes de snapshots de proyectos. Se conservan los contratos de proyectos, validación de IDs, cancelación y restauración transaccional; `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y la suite Rust (494/494 ejecutables) pasan.
- RV16 separa en `dataset/profile_engine.rs` la inferencia de tipos, estadísticas de texto, perfilado eager/source-backed y agregaciones temporales. Se conservan límites, cancelación, contratos y paridad de la suite Rust (494/494 ejecutables; 5 ignoradas).





- RV02 reúne formatos, recursos y perfiles en una revisión previa. La inspección
  nativa muestra filas, columnas, tipos y diferencias con el perfil guardado antes
  de importar, sin activar el candidato ni reemplazar el dataset actual. Excel
  conserva hoja/encabezados y CSV/TSV conservan la muestra y convenciones; la carga
  final vuelve a leer el archivo. `npm run build`, `cargo check --manifest-path
  src-tauri/Cargo.toml --lib` e `npm run ipc:check` pasan; no se ejecutaron pruebas
  de producto en este corte.
- RV16 integra `get_dataset_page` en `dataset/page_reader.rs`; la ruta Tauri conserva su firma y delega la cancelación, snapshot y fallbacks en el lector correspondiente. `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y `npm run ipc:check` pasan. No se ejecutaron pruebas de producto.
- RV16 delega la orquestación de `get_dataset_profile` en `dataset/profile_reader.rs`; el wrapper conserva el comando Tauri y se mantienen cache, rutas eager/source-backed y cancelación. `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y `npm run ipc:check` pasan. No se ejecutaron pruebas de producto.
- RV16 delega `get_temporal_aggregation` en `dataset/profile_reader.rs`; conserva validación de columnas, snapshots/fallbacks source-backed y cancelación sin cambiar el comando Tauri. `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y `npm run ipc:check` pasan. No se ejecutaron pruebas de producto.
- RV16 delega `get_dataset_conflict_page` en `dataset/conflict_reader.rs`; conserva la ruta Tauri, cancelación, validación de comparación vigente y fallbacks. `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y `npm run ipc:check` pasan. No se ejecutaron pruebas de producto.
- RV16 reúne `compare_dataset` y `get_dataset_conflict_page` en `dataset/comparison_reader.rs`; conserva rutas Tauri, snapshots, cancelación y publicación atómica. `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y `npm run ipc:check` pasan. No se ejecutaron pruebas de producto.
- RV02/RV04/RV16: la carga final y el descarte de la selección pasan a `dataset/import_loading.rs`. Los comandos Tauri conservan nombres, parámetros y rutas; también se mantienen la validación de fuente y perfil, la cancelación por generación y la publicación atómica. `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo check --manifest-path src-tauri/Cargo.toml --lib` y `npm run ipc:check` pasan. No se ejecutaron pruebas de producto.
- RV16 mueve la lectura paginada en memoria y source-backed a
  `dataset/page_reader.rs`; conserva los límites de página, la cancelación,
  la lectura Parquet con slice pushdown y la detección de cambios en la fuente.
  `cargo fmt --manifest-path src-tauri/Cargo.toml --all` y `cargo check --manifest-path src-tauri/Cargo.toml --lib` pasan; las pruebas existentes
  no se ejecutaron en este corte.
- RV16 consolida `HistoryManager` y los contratos serializados del historial en
  `dataset/history.rs`. `dataset.rs` conserva las rutas de reexportación y los
  nombres JSON; no cambia la API Tauri. `cargo fmt --manifest-path
  src-tauri/Cargo.toml --all -- --check` y `cargo check --manifest-path
  src-tauri/Cargo.toml --lib` pasan; no se ejecutaron pruebas de producto.
- RV02/RV16 mueve el preflight de esquema de `preview_dataset_selection` a
  `dataset/import_schema_preview.rs`. El comando conserva nombre, parámetros y
  ruta Tauri; se mantienen la comparación del perfil, la cancelación y la
  detección de cambios en la fuente. `cargo check --manifest-path
  src-tauri/Cargo.toml --lib` y `npm run ipc:check` pasan. No se ejecutaron
  pruebas de producto.
- RV04 evita perder una operación activa cuando falla la orden de cancelación: mantiene progreso y dataset, informa el fallo y permite reintentar en carga, análisis, exportación y comparación. Una regresión App cubre la sustitución del dataset.
- RV01 liga «Hecho» de Cargar y Revisar a la revisión actual del dataset: una mutación conserva Cargar en la revisión nueva e invalida la finalización de Revisar. La regresión Revisar→Preparar→corrección queda cubierta y la suite App pasa 65/65. La regresión de Entregar tras exportación→consolidación sigue cubierta (1/1).
- RV02/RV16 aísla la revisión de encabezados CSV/TSV en
  `dataset/delimited_header_import.rs`; conserva el payload, las opciones
  first-row/generated, el límite de muestra y la cancelación existente. La
  regresión focalizada pasa 2/2 y la suite Rust 494/494 ejecutables.
- RV16 extrae la validación de extensiones y rutas seguras a
  `dataset/file_validation.rs`; conserva canonicalización, errores y rechazo de
  enlaces simbólicos/reparse points. `cargo fmt --all -- --check`,
  `cargo check --tests` y `cargo test --lib` pasan (494 aprobadas, 5 ignoradas).
- RV16 extrae la protección contra fórmulas en exportaciones CSV/Bundle a
  `dataset/csv_formula_safety.rs`; conserva valores nulos y no textuales,
  cancelación cooperativa y la salida Parquet original. La suite Rust completa
  registra 494 aprobadas y 5 ignoradas por benchmarks/ODBC.
- El probe nativo enumera las hojas Excel mediante `inspect_workbook_sheets`
  después de seleccionar el archivo, y vuelve a verificar los round-trips CSV,
  XLSX y Parquet con diálogos reales de Windows.
- `npm run smoke:restart` comprueba que una tarea reutilizable sintética se
  guarda, aparece en el catálogo, conserva su contenido al cerrar y reiniciar
  Columnia y se elimina con limpieza confirmada. El recorrido CDP también valida
  render, landmarks, foco, ProjectsPanel, receta, exportación y reapertura.
- `npm run smoke:native-selectors` también comprueba por UI el flujo de tarea
  reutilizable: el CSV incompatible exige confirmación y el compatible carga la
  receta como borrador en Preparar. Evidencia:
  `.local/validation/webview2-cdp/20260922T022017Z/native-selectors.stdout.log`;
  la tarea sintética se elimina. El pico privado del runtime debug excede el
  presupuesto diagnóstico no aplicado.
- El benchmark WebView2 de 100 MiB confirma carga, paginación, transformación,
  exportación, memoria dentro del presupuesto del benchmark y cleanup.
- Las regresiones de `App` quedan alineadas con la inspección Excel separada, la
  carga perezosa de Preparar, el análisis previo a Entregar y los nombres
  accesibles vigentes; la suite frontend pasa 449/449 y Playwright 22/22.
- `npm run test:coverage` pasa las 51 suites y los umbrales por capa crítica:
  86,51 % de sentencias y 81,49 % de ramas globales. Se amplían las regresiones
  de App, Delivery, preparación y proyectos sin reducir los umbrales acordados.
- El dry-run de release para `1.25.0` valida los gates técnicos y se detiene
  antes del empaquetado cuando falta el sign-off jurídico obligatorio; no se
  publican artefactos.
- El protocolo beta incorpora `npm run beta:check-summary`, que compara el
  resumen Gate 1 con sus tres sesiones y el gate Full, y bloquea alias,
  correos, rutas o credenciales en el resumen sanitizado.
- Los perfiles `check.ps1` de validación ejecutan Vitest con un worker para
  conservar una corrida reproducible en Windows y evitar procesos huérfanos al
  cancelar la verificación; también limitan a un worker la cobertura. El comando
  de producto no cambia.
- RV16 continúa la extracción gradual de `dataset.rs`: workspace/proyecto en
  `dataset/project_validation.rs`, perfiles y excepciones de importación en
  `dataset/import_profile_validation.rs`, comparación del historial en
  `dataset/snapshot_comparison.rs`, consultas en `dataset/local_query.rs`,
  estadísticas y correlaciones numéricas en `dataset/numeric_profile.rs`,
  contratos de reglas de calidad en `dataset/quality_contracts.rs`, migración,
  validación y persistencia en `dataset/quality_documents.rs`, evaluación y
  enforcement de reglas en `dataset/quality_evaluation.rs`, validación y
  ejecución lazy de recetas en `dataset/recipe_engine.rs`, proyección y
  ejecución source-backed en `dataset/recipe_source_projection.rs`, perfiles
  categóricos en `dataset/categorical_profile.rs` y tendencias temporales en
  `dataset/temporal_profile.rs`. Se conservan rutas públicas, JSON, cancelación,
  helpers DuckDB compartidos, fallback eager y límites de muestreo.
  `cargo fmt --check`, `cargo check --tests` y `cargo test --lib` pasan: 494
  aprobadas, 0 fallidas y 5 ignoradas (dos benchmarks opt-in y tres integraciones
  ODBC externas).
- `check.ps1` y `incremental:check` incorporan Common Controls v6 al harness
  Rust de Windows durante las pruebas. `cargo check --tests` y `cargo test --lib`
  pasan; la suite registra 494 aprobadas, 5 ignoradas por servicios/drivers
  externos y ninguna fallida. `npm run incremental:check` pasa 16/16.
- Se corrigen los fixtures de migración v6–v13 y el caso de versión futura; la
  referencia eager del FULL JOIN queda alineada con el orden de la ruta por
  bloques, que conserva primero las filas activas.

## [1.25.0] - 2026-09-21

### Añadido

- Al guardar una tarea reutilizable sobre el dataset activo, Columnia comprueba su esquema y habilita la aplicación si es compatible.
- En Revisar, la tendencia temporal ahora puede sumar o promediar una columna
  numérica por día, mes o año. El cálculo se ejecuta bajo demanda, conserva los
  periodos sin valores y muestra los conteos válidos; también admite cancelación
  y procesamiento source-backed para CSV/TSV/TXT y Parquet.

### Interno




- La importación eager comprueba cancelación entre bloques de CSV/TSV/TXT y
  Parquet, y entre registros JSON/JSONL. XLSX/XLSB recorre celdas por bloques;
  el JOIN eager de Review acumula el resultado por bloques cancelables y solo lo
  devuelve al completarse.

- La cancelación ya se propaga a los fallbacks eager source-backed de JOIN,
  resolución/consolidación de Review, mutaciones y recetas de Preparar, y
  exportaciones local/ODBC. CSV/TSV/TXT y Parquet interrumpen entre lotes;
  JSON/JSONL/NDJSON, entre registros. El dataset conserva el estado
  source-backed si se cancela la lectura.

- La comparación de archivos en Review acepta cancelación durante la copia,
  conversión y comparación por bloques. El snapshot comparado se publica solo si
  termina y la cancelación no gana la carrera de commit. El selector nativo sigue
  siendo modal; XLS/ODS conserva su lectura monolítica.

- La paginación de conflictos de Review también usa `datasetComparison` en las
  rutas source-backed y eager. El control «Cancelar carga» interrumpe la
  materialización y el recorrido por bloques/registros, y conserva la página
  anterior si la cancelación gana la carrera de respuesta.

- La comparación de archivos cuenta snapshots Parquet con DuckDB interruptible
  y escribe los snapshots eager por bloques, revisando el token entre bloques. El
  cierre final del escritor y `sync_all` siguen siendo síncronos.

- La validación local de reglas de calidad en Entregar tiene un token
  `qualityValidation` y un control «Cancelar validación». Al cancelar, recupera el
  gate anterior y descarta el resultado; la materialización source-backed,
  los bloques Parquet y los recorridos por filas revisan el token. Las operaciones
  vectorizadas lo comprueban al regresar.

- La inspección de libros devuelve primero la selección y enumera las hojas en
  una segunda llamada. Cargar permite cancelar esa etapa y descarta la selección
  pendiente; la lectura síncrona de nombres de hoja solo observa el token al
  terminar.

- El preflight de compatibilidad ODBC usa `databasePreflight` y permite cancelar
  la protección de privacidad y el análisis eager/source-backed del dataset desde
  Entregar. El análisis de columnas del exportador eager también observa el token;
  las llamadas síncronas al driver ODBC solo pueden descartar el resultado al
  regresar.

- Las seis auditorías fechadas se fusionan en `AUDITORIA.md`. Tier 9 y el índice
  `roadmap-current.md` reúnen 16 resultados pendientes con valor operativo,
  eliminan duplicados y dejan fuera ampliaciones sin demanda demostrada. El gate
  documental rechaza volver a crear auditorías paralelas en la raíz.

- `npm run beta:prepare` crea una RC local ligada a un commit limpio y a su gate
  `Full` aprobado, con manifiesto y tres plantillas prellenadas bajo `.local/beta/`.

- El probe WebView2 de proyectos abre el desplegable «Continuar un proyecto»
  antes de validar su contrato, y registra esa interacción en la evidencia. Esto
  evita confundir un panel montado pero colapsado con un fallo de persistencia.

- `smoke:native-selectors` exporta y vuelve a cargar CSV, XLSX y Parquet con los
  diálogos reales de Windows, y verifica bytes, filas, esquema y valores del
  dataset de prueba sin incluir rutas en el resumen.

- Tier 8 adopta un protocolo de beta auditable: tres participantes sobre el mismo
  release candidate, 30 tareas, dos casos reales por sesión, métricas de fricción,
  severidades P0–P3 y un resumen sanitizado versionado. Los reportes detallados
  permanecen fuera del repositorio bajo `.local/beta/`.

- `DESIGN.md` fija el lenguaje visual vigente y el contrato aprobado del futuro
  selector informativo de espacios, incluidos estados, responsive y accesibilidad.

- Se cierra el alcance de V1 como estación local de una sola persona, sin
  cuentas ni autenticación. Quedan definidos los formatos obligatorios, la
  persistencia segura, los destinos ODBC opcionales, el updater bajo acción
  explícita y los presupuestos de rendimiento; la paridad de sesión se cierra
  con el modelo durable propio de Columnia.

- El roadmap y la documentación registran los seis temas disponibles y su
  validación Playwright en escritorio y móvil.

- T7-04 actualiza la ficha de dependencias a `0.167.0`, rama
  `feat/diseno-integral`, 287 dependencias npm, 477 archivos inspeccionados y
  67/4/58 contratos IPC. `docs:check` rechaza divergencias de versión,
  `package-lock.json` o inventario IPC.

- T7-01 restaura el presupuesto CSS retirando declaraciones responsive
  redundantes sin cambiar los límites: 130.758 B raw y 19.939 B gzip. Build,
  E2E y la matriz visual de accesibilidad pasan.

- T7-02 sincroniza el inventario IPC con `dataset/samples` y los módulos de la
  fachada `src/bridge/*`. El checker valida ahora los archivos fuente declarados
  y la prueba de paridad consume esa lista única; quedan registrados 67 comandos
  de producción, 4 de debug y 58 estructuras.

- T7-03 corrige el gate de red para distinguir `fetch()` del cursor ODBC de
  APIs web y clientes HTTP reales. Se añaden tres pruebas de regresión;
  `network:check` y `supply-chain:check` vuelven a pasar.

- Reauditoría incremental del 2026-09-07 sobre el rediseño y la modularización:
  284 pruebas frontend, 399 Rust, 10 E2E y el smoke WebView2 real pasan. Se abre
  Tier 7 con cuatro tareas (`T7-01`–`T7-04`) para recuperar el presupuesto CSS,
  sincronizar el inventario IPC, eliminar un falso positivo del gate de red y
  actualizar la evidencia documental. No incluye todavía correcciones de producto
  ni de configuración. [Informe consolidado](AUDITORIA.md),
  [plan](ROADMAP.md) y [contexto](CONTEXTO.md).

- Reauditoría de escritorio del 2026-09-05: se documentan trece hallazgos,
  once tareas nuevas (`T6-01`–`T6-11`) y ampliaciones de `T5-18`/`T5-20`.
  Incluye evidencia de integridad de datasets, entrega ODBC, interfaz,
  accesibilidad, cobertura y memoria; CLI y workflows quedan fuera del alcance.
  En el momento del cierre de la auditoría todavía no se había modificado el
  comportamiento del producto.
  [Informe consolidado](AUDITORIA.md), [plan](ROADMAP.md) y [motivos/estado](CONTEXTO.md).

### Corregido

- Aplicación técnica de T6-01–T6-11: los resultados de JOIN conservan un cursor
  materializable, las consultas y conexiones descartan respuestas obsoletas, el
  destino ODBC sigue el motor seleccionado, los valores ODBC se envían
  parametrizados, MySQL no permite `replace` inseguro, el enlace de salto
  conserva legibilidad en colores forzados y la cobertura crítica de proyectos
  vuelve a superar su umbral. T6-03 tiene round-trip real en MariaDB por ambas
  rutas y ambos modos de escape; T6-05 tiene round-trip real en PostgreSQL y
  MariaDB, con SQL Server pendiente por falta de una instancia accesible.
- Actualización de las guías de escritorio para source-backed, ODBC opcional,
  updater condicionado por endpoint y las cinco variantes de evidencia visual.
- El monitor de recursos difiere el sondeo nativo hasta abrir el panel, mantiene
  la configuración de rendimiento disponible desde el arranque y no monta su
  árbol visual mientras permanece cerrado. T6-08 queda aceptada con tres
  recorridos aislados bajo 256 MiB privados y 512 MiB de working set, todos con
  cleanup confirmado.
- El panel de licencia y privacidad distingue el procesamiento local de la
  exportación ODBC explícita y explica el alcance temporal de sus credenciales;
  T5-18/T5-20 conservan la revisión legal y del canal como pendientes.
- Los diálogos de importación ya no atrapan el foco en controles ocultos dentro
  de secciones plegadas: Tab recorre los controles disponibles y el resumen del
  disclosure.


## [0.167.0] - 2026-09-04

### Mejorado

- El perfilado source-backed conserva los candidatos categóricos durante el
  recorrido inicial y solo vuelve a leer las columnas elegibles para contar
  sus grupos seleccionados. También acelera la clasificación de texto ASCII,
  evita parseos de fecha imposibles y procesa el Parquet por columnas en
  paralelo, manteniendo paridad, límites de memoria y cancelación.

## [0.166.0] - 2026-09-04

### Mejorado

- El perfilado source-backed procesa en paralelo las huellas de duplicados
  parecidos y los acumuladores independientes de cada columna por bloque,
  respetando el perfil de concurrencia configurado, la cancelación cooperativa
  y el orden final de las columnas. Esto evita que el análisis de datasets
  grandes quede limitado a un solo hilo.

## [0.165.0] - 2026-09-04

### Mejorado

- El perfilado source-backed ya no derrama una clave de fila completa por cada
  registro para contar duplicados exactos. DuckDB calcula en una sola pasada el
  número de filas distintas y los distintos no nulos por columna, reduciendo
  de forma importante la E/S temporal en datasets de varios gigabytes sin
  cambiar la semántica del perfil ni el recuento de duplicados parecidos.
- Se añade una regresión que verifica la agregación conjunta de filas y
  columnas distintas, incluidos valores nulos y filas repetidas.

## [0.164.0] - 2026-09-04

### Mejorado

- La CLI `inspect`, `transform`, `validate` y `project-save` reutiliza la ruta
  source-backed para datasets grandes, incluidos JSON/JSONL/NDJSON y XLSX/XLSB,
  evitando materializar todas las filas en RAM. Los perfiles solicitados al
  guardar proyectos también se calculan por bloques.
- La exportación de proyectos grandes conserva la validación de calidad y la
  publicación atómica, transmitiendo desde el snapshot Parquet durable.
- El perfil de columnas calcula los distintos de todas las columnas en una sola
  agregación DuckDB, eliminando índices temporales redundantes y reduciendo la
  E/S del análisis de datasets de varios gigabytes.
- La automatización reconoce TXT delimitado y las variantes JSONL/NDJSON de
  forma explícita.

## [0.163.0] - 2026-09-04

### Mejorado

- Deshacer y Rehacer en datasets source-backed restauran el cursor desde el
  snapshot Parquet leyendo solo esquema, conteo y primera página. El `DataFrame`
  activo permanece sin filas y la operación falla cerradamente si el snapshot
  no es válido, evitando cargar una revisión completa en RAM.

## [0.162.0] - 2026-09-03

### Mejorado

- El perfilado source-backed combina en un solo recorrido Parquet los
  duplicados exactos, los duplicados parecidos y el perfil de todas las
  columnas, manteniendo los resultados exactos y reduciendo reaperturas y
  lecturas repetidas del dataset grande. Ese recorrido usa bloques de 65.536
  filas; las consultas normales mantienen su límite de 16.384 filas.
- Las correlaciones source-backed leen todas las columnas numéricas de la
  muestra en un único recorrido y el progreso informa el avance del análisis
  conjunto de filas y columnas.

## [0.161.0] - 2026-09-03

### Validación

- Se añadieron pruebas de extremo a extremo para resolución de conflictos y
  consolidación desde snapshots Parquet durables de datasets materializados.
  Ambas verifican publicación reversible, orden y conservación de un frame
  activo sin filas materializadas.

## [0.160.0] - 2026-09-03

### Mejorado

- La paginación de conflictos, la resolución de decisiones y la consolidación
  reutilizan el snapshot Parquet durable del cursor actual de datasets
  materializados, evitando materializar de nuevo el `DataFrame` cuando el
  historial está disponible. La lectura comprueba que la fuente o el cursor
  sigan siendo los mismos antes de devolver resultados.

## [0.159.0] - 2026-09-02

### Corregido

- El updater comprueba que los bytes descargados coincidan con el tamaño
  declarado por el manifest antes de dejarlos disponibles para instalación.
  Las descargas truncadas o sobredimensionadas se rechazan y no se conservan
  como actualización preparada.

## [0.158.0] - 2026-09-02

### Corregido

- Las lecturas incrementales de página, comparación y consultas DuckDB validan
  el snapshot Parquet del cursor actual antes de usarlo, con fallback seguro a
  la fuente o al frame cuando el historial está degradado.
- La validación de calidad confirma que la fuente o snapshot usado siga siendo
  el dataset activo antes de devolver resultados, evitando publicar una
  validación obsoleta si el cursor cambia durante la operación.

## [0.157.0] - 2026-09-02

### Mejorado

- La entrega remota ODBC a PostgreSQL, MySQL y SQL Server también transmite por
  bloques los datasets materializados que conservan un snapshot Parquet durable
  en el cursor actual. Mantiene las validaciones incrementales de calidad,
  privacidad, cancelación y comprobación de que el cursor no cambió; las
  combinaciones incompatibles conservan el fallback eager.

## [0.156.0] - 2026-09-02

### Mejorado

- El perfilado y la validación de reglas incrementales pueden leer por bloques
  el snapshot Parquet durable del cursor actual de un dataset materializado.
- Las exportaciones locales compatibles reutilizan ese snapshot desde DuckDB,
  conservan privacidad, calidad y atomicidad, y verifican que el cursor no haya
  cambiado durante la operación; los casos no compatibles mantienen el fallback
  eager.

## [0.155.0] - 2026-09-02

### Mejorado

- Los JOIN mutadores `INNER`, `LEFT` y `FULL` pueden reutilizar desde DuckDB el
  snapshot Parquet durable del cursor actual cuando el dataset activo ya está
  materializado. El resultado se publica como una nueva revisión reversible sin
  volver a cargar todas las filas en el `DataFrame`; si no hay snapshot
  compatible, se conserva el fallback eager existente.

## [0.154.0] - 2026-09-02

### Mejorado

- La admisión de RAM se aplica a todas las lecturas eager indirectas: fuentes
  de comparación incompatibles, snapshots Parquet comparados, restauraciones
  de undo/redo y cargas de automatización. Una expansión grande que no cabe se
  rechaza antes de leer las filas y mantiene la sesión activa sin cambios.

## [0.153.0] - 2026-09-02

### Mejorado

- La apertura de proyectos durables grandes aplica la misma guardia de RAM
  antes de leer `current.parquet` completo. Si la expansión estimada no cabe,
  la apertura falla de forma segura sin reemplazar el dataset activo; las
  restauraciones pequeñas y las rutas source-backed compatibles se conservan.

## [0.152.0] - 2026-09-02

### Mejorado

- Los fallbacks eager que necesitan materializar una fuente source-backed grande
  ahora pasan por una guardia de admisión basada en la RAM disponible. La
  operación se detiene con un mensaje accionable cuando la expansión estimada
  y una reserva de seguridad no caben, mientras las rutas source-backed
  compatibles no cambian.

## [0.151.0] - 2026-09-02

### Mejorado

- `Corregir codificación UTF-8` puede ejecutarse source-backed sobre secuencias
  mojibake inequívocas, publica un snapshot Parquet reversible y conserva el
  frame activo sin filas en memoria.
- Las secuencias ambiguas o mezcladas con caracteres no demostrablemente
  seguros activan el fallback eager completo, manteniendo la paridad con la
  reparación UTF-8 existente en lugar de aplicar una sustitución parcial.

## [0.150.0] - 2026-09-02

### Mejorado

- La acción `Apartar tipos incompatibles` ahora infiere booleanos, enteros,
  decimales y fechas directamente sobre la fuente o snapshot Parquet efectivo
  mediante DuckDB, publica un snapshot reversible y conserva el frame activo
  sin filas en memoria.
- La inferencia source-backed reutiliza la regla eager del 90 %, excluye
  identificadores numéricos con ceros iniciales y mantiene los conteos exactos
  de filas, celdas y columnas modificadas; si DuckDB no puede garantizar la
  compatibilidad, se conserva el fallback materializado.

## [0.149.0] - 2026-09-02

### Corregido

- Las recetas ISO source-backed validan ahora la fuente efectiva: cuando la
  sesión ya tiene un snapshot Parquet privado, la comprobación usa ese
  snapshot y no el archivo original. Esto conserva la ejecución incremental
  cuando una etapa previa filtró valores incompatibles y evita decisiones
  basadas en datos que ya no forman parte del cursor actual.

## [0.148.0] - 2026-09-02

### Validación

- `perf:benchmark` completó el escenario CLI de 100 MiB con tres corridas
  sostenidas, dos actualizaciones durables y un máximo de guardado de
  50.287,90 ms.
- `perf:webview2` completó el escenario de 100 MiB con 819.137 filas,
  carga, paginación, transformación, exportación y cleanup; `perf:check`
  quedó aprobado con evidencia fresca.

## [0.147.0] - 2026-09-02

### Mejorado

- La entrega ODBC reutiliza fuentes source-backed compatibles y transmite sus
  filas por bloques sin materializar el `DataFrame` activo en memoria.
- La validación de calidad se ejecuta en la misma frontera source-backed antes
  de abrir la tabla remota; `mask`/`hash` usa únicamente un snapshot Parquet
  temporal cuando necesita proteger columnas.

## [0.146.0] - 2026-09-01

### Añadido

- Entrega directa a PostgreSQL, MySQL y SQL Server mediante el controlador
  ODBC instalado en el equipo.
- La entrega remota incluye prueba de conexión `SELECT 1`, creación exclusiva,
  anexado y reemplazo explícito de tabla, con inserciones por lotes y
  transacción ODBC.

### Seguridad

- Las cadenas de conexión, incluidas las contraseñas, solo se mantienen en
  memoria durante la prueba o entrega; no se guardan en proyectos ni se
  incluyen en errores sanitizados.
- Esquemas y tablas se validan antes de generar DDL para evitar inyección en
  identificadores; los valores se escapan por tipo antes de enviarse al
  controlador.

## [0.145.0] - 2026-09-01

### Mejorado

- El resumen de rendimiento deriva el tiempo entre proceso nativo listo y
  ventana visible para separar el arranque de la aplicación del coste de
  compilación debug.
- `perf:check` valida ahora ese hito desktop contra un presupuesto versionado
  de 1.000 ms y exige hitos completos, estado aprobado y cleanup confirmado.

## [0.144.1] - 2026-09-01

### Corregido

- Se normaliza la redacción visible del flujo de validación de release en
  español y la plantilla de notices genera la columna `Versión` con su
  ortografía correcta.
- `THIRD_PARTY_NOTICES.md` se regenera desde los lockfiles y conserva sus 995
  identidades verificadas sin licencias `UNKNOWN` ni duplicados.

## [0.144.0] - 2026-09-01

### Verificado

- El benchmark reproducible de JOIN source-backed procesa un CSV de
  537.286.551 bytes y 1.810.432 filas directamente desde DuckDB. `INNER`,
  `LEFT` y `FULL` conservan sus conteos y páginas esperados, el frame activo
  permanece sin filas, el working set máximo observado es 233.816.064 bytes y
  el cleanup queda confirmado.
- La evidencia queda registrada en
  `.local/validation/duckdb-join-benchmark/20260902T013642Z`; esta validación
  cierra la ruta concreta de consulta/JOIN source-backed, pero no declara
  completa la ejecución incremental de todas las operaciones ni el presupuesto
  global de la aplicación.

## [0.143.0] - 2026-09-01

### Mejorado

- La validación de decisiones source-backed recorre los conflictos por bloques
  y conserva solo su forma (índice y columnas divergentes), sin construir en
  memoria los valores de todos los conflictos. El límite seguro de la ruta
  source-backed sube a 8.192 conflictos; las decisiones siguen admitiendo
  selección por fila y por columna.
- La paginación reutiliza el mismo colector de formas y mantiene el orden,
  los valores visibles, la validación de duplicados y el fallback eager cuando
  la entrada supera el presupuesto.

### Verificado

- La suite Rust mantiene 377 pruebas aprobadas y 1 ignorada. Se añade una
  regresión que confirma que decisiones por encima del límite se difieren al
  camino eager sin intentar leer ni publicar una salida source-backed.

## [0.142.0] - 2026-09-01

### Mejorado

- La resolución de conflictos por clave para activos source-backed ahora puede
  ejecutarse directamente sobre snapshots Parquet en DuckDB cuando la página
  completa cabe en el límite seguro de 2.048 conflictos. Conserva decisiones
  por fila y por columna, el orden actual, las columnas tipadas y el frame
  activo esquema-only sin cargar ambos datasets completos en memoria.
- El resultado se publica como un snapshot Parquet reversible, limpia la
  comparación temporal solo después de publicar y valida tamaño, esquema,
  claves, conflictos y cambios de las fuentes. Fuentes incompatibles,
  materializaciones que superan el presupuesto o comparaciones demasiado
  grandes conservan el fallback eager existente.

### Verificado

- Una regresión end-to-end comprueba selección mixta por columna/fila, orden,
  valores publicados, historial reversible, fuente activa intacta y cleanup de
  la comparación.

## [0.141.0] - 2026-09-01

### Mejorado

- La página de conflictos por clave ya no materializa el dataset activo
  source-backed para inspeccionar diferencias. Para CSV, TSV, TXT delimitado y
  otras fuentes compatibles crea un snapshot Parquet temporal en disco y
  recorre conflictos por bloques; Parquet reutiliza la fuente administrada.
- El dataset activo conserva su estado esquema-only y source-backed después de
  abrir la página de conflictos; si la ruta no es compatible, mantiene el
  fallback eager existente y valida que las fuentes no cambien durante la
  lectura.

### Verificado

- Una regresión comprueba el conflicto paginado, sus valores agregados, el
  orden, la fuente intacta y la permanencia del frame activo diferido.

## [0.140.0] - 2026-09-01

### Mejorado

- La consolidación por claves entre un dataset source-backed activo y el
  snapshot Parquet de la comparación ahora calcula el anti-join directamente
  en DuckDB, sin cargar ambos datasets completos en el `DataFrame`.
- La ruta conserva el orden de entrada, valida duplicados y conflictos de
  payload antes de publicar, limita la salida a 2.000.000 de filas y publica
  únicamente un snapshot Parquet reversible; si la fuente no es compatible,
  mantiene el fallback eager existente.

### Verificado

- Regresiones dedicadas cubren claves nuevas, duplicados, conflictos, fuentes
  intactas, cursor reversible y nombre visible del resultado consolidado.

## [0.139.0] - 2026-09-01

### Mejorado

- Los JOINs `INNER`, `LEFT` y `FULL` entre un dataset source-backed activo y
  una fuente CSV, TSV, TXT delimitada o Parquet ya pueden ejecutarse
  directamente en DuckDB sin cargar las filas completas en el `DataFrame`.
- El resultado del JOIN se publica como un snapshot Parquet administrado,
  conserva el orden de entrada, limita la cardinalidad a 2.000.000 de filas,
  mantiene la vista previa y deja disponibles undo/redo; los formatos
  incompatibles conservan el fallback eager existente.

### Verificado

- Regresiones dedicadas cubren los tres tipos de JOIN, el resultado Parquet,
  la preservación de las dos fuentes, el rechazo antes de escribir cuando se
  supera el límite y la publicación reversible del cursor source-backed.

## [0.138.0] - 2026-09-01

### Mejorado

- Los Bundles source-backed con una receta activa conservan la ruta incremental:
  DuckDB transfiere el dataset y el Bundle incorpora `recipe.json` validado,
  su referencia y su hash en `manifest.json`, sin materializar el `DataFrame`
  activo.
- La combinación de privacidad `mask`/`hash`, contrato de calidad incremental y
  receta de Bundle mantiene atomicidad, cancelación, validación de cambios de
  la fuente y limpieza de snapshots temporales.

### Verificado

- Una regresión dedicada confirma que un Bundle source-backed con receta
  conserva la fuente original y publica `recipe.json` con hash verificable.

## [0.137.0] - 2026-09-01

### Mejorado

- Las exportaciones source-backed ya conservan la ruta incremental cuando se
  solicita protección `mask` o `hash`: DuckDB genera un snapshot Parquet
  privado con las columnas personales protegidas y luego lo transfiere a CSV,
  JSON, Parquet, SQL, Excel, SQLite o bundle sin materializar todo el dataset.
- La validación de calidad continúa ejecutándose sobre la fuente original y la
  protección se mantiene aislada, temporal y con comprobación de cambios de la
  fuente antes y después de exportar.

### Verificado

- La regresión existente de snapshots source-backed confirma máscara y hash,
  preservación de nulos, columnas no personales, fuente intacta y limpieza de
  artefactos temporales.

## [0.136.0] - 2026-09-01

### Mejorado

- `Eliminar filas duplicadas parecidas` ya puede calcular sus claves
  normalizadas y exactas directamente en DuckDB sobre fuentes source-backed,
  conservando la primera fila, las repeticiones exactas y el orden original
  sin materializar todas las filas en el `DataFrame` activo.
- `Aplicar correcciones recomendadas` ya combina el recorte de espacios y la
  normalización determinista de nombres en una sola proyección source-backed,
  con conteos exactos de celdas y publicación reversible.
- Ambas rutas conservan fallback eager para fuentes incompatibles y dejan el
  frame activo en modo esquema-only cuando publican un snapshot Parquet.

### Verificado

- Las regresiones comparan duplicados parecidos y correcciones recomendadas
  source-backed con eager, incluyendo repeticiones exactas, renombres, trim,
  conteos, orden y snapshot publicado.

## [0.135.0] - 2026-09-01

### Mejorado

- Las acciones directas `cap`, `impute` y `drop` de outliers ya pueden
  calcular IQR, límites y medianas directamente sobre datasets source-backed
  mediante DuckDB, sin materializar todas las filas en el `DataFrame` activo.
- Las tres acciones conservan nulos, tipos cuando corresponde, orden y
  fallback eager para fuentes incompatibles; `cap` mantiene la salida
  `Float64` de la semántica existente y `impute` conserva `Int64`/`Float64`.
- Los conteos de filas afectadas y celdas modificadas se calculan en disco,
  las mutaciones publican snapshots Parquet reversibles y actualizan
  `_cambios` cuando está activo.

### Verificado

- La regresión compara los tres modos directos source-backed con eager,
  incluyendo tipos, nulos, conteos y permanencia del frame activo en
  esquema-only.

## [0.134.0] - 2026-09-01

### Mejorado

- `Imputación conservadora` ya puede calcular modas de texto y medianas
  numéricas directamente sobre datasets source-backed mediante DuckDB, sin
  materializar todas las filas en el `DataFrame` activo.
- `Imputación categórica` ya rellena nulos source-backed con `Desconocido`
  directamente sobre la fuente, conservando tipos, orden y columnas no
  afectadas.
- Ambas operaciones cuentan filas y celdas afectadas en disco, actualizan
  `_cambios` cuando está activo, publican snapshots Parquet reversibles y
  mantienen fallback eager si la fuente no es compatible.

### Verificado

- La regresión cubre la imputación categórica, la mediana numérica inferior,
  snapshots sucesivos y permanencia del frame activo en modo esquema-only.

## [0.133.0] - 2026-09-01

### Mejorado

- `Convertir números detectados` ya puede analizar y convertir columnas
  numéricas source-backed directamente en DuckDB, sin materializar todas las
  filas en el `DataFrame` activo.
- `Interpretar fechas detectadas` ya puede inferir formatos fijos e ISO segura
  sobre fuentes source-backed, con el mismo umbral conservador de la ruta
  eager, tolerancia de nulos y validación de años 1900–2100.
- Ambas operaciones conservan identificadores y códigos con ceros iniciales,
  cuentan filas y celdas afectadas en disco, publican snapshots Parquet
  reversibles y mantienen fallback eager si la fuente no es compatible.

### Verificado

- La regresión cubre conversión numérica y temporal source-backed, tipos
  publicados, preservación de códigos con ceros iniciales y permanencia del
  frame activo en modo esquema-only.

## [0.132.0] - 2026-09-01

### Mejorado

- `Normalizar booleanos` ya puede detectar y transformar columnas candidatas
  directamente sobre datasets source-backed mediante DuckDB, sin materializar
  todas las filas en el `DataFrame` activo.
- La detección conserva el umbral eager del 90%, reconoce alias Unicode y de
  mayúsculas, mantiene los valores no reconocidos, actualiza `_cambios` y
  publica snapshots Parquet reversibles.

### Verificado

- La regresión cubre el umbral de candidatos, alias `Sí`, valores no
  booleanos, conteos exactos y permanencia del frame en modo esquema-only.

## [0.131.0] - 2026-09-01

### Mejorado

- `Recortar espacios`, `Normalizar texto` y `Normalizar valores centinela` ya
  pueden ejecutarse sobre datasets source-backed mediante DuckDB, sin
  materializar todas las filas en el `DataFrame` activo.
- Las tres limpiezas conservan nulos, orden y columnas no seleccionadas,
  calculan celdas y filas afectadas en disco, actualizan `_cambios` cuando está
  activo y publican snapshots Parquet reversibles.

### Verificado

- La regresión cubre recorte seleccionado, centinelas, normalización Unicode,
  eliminación de acentos, conteos exactos y permanencia del frame en modo
  esquema-only.

## [0.130.0] - 2026-09-01

### Mejorado

- `Normalizar nombres de columnas` y `Activar trazabilidad por fila` ya pueden
  ejecutarse sobre datasets source-backed mediante DuckDB, sin materializar
  todas las filas en el `DataFrame` activo.
- La normalización conserva el orden, resuelve colisiones de nombres con la
  misma regla eager y publica snapshots Parquet reversibles; la trazabilidad
  añade `_cambios` como columna de texto nula y mantiene fallback seguro.

### Verificado

- La regresión cubre nombres normalizados, colisiones, snapshot source-backed,
  activación de `_cambios` y ciclos undo/redo.

## [0.129.0] - 2026-09-01

### Mejorado

- `Proteger valores personales detectados` ya puede ejecutarse sobre datasets
  source-backed mediante DuckDB, sin cargar todas las filas en el `DataFrame`
  activo.
- La máscara conserva nulos, ignora valores ya `[REDACTED]`, actualiza
  `_cambios`, publica un snapshot Parquet reversible y mantiene el contrato IPC
  agregado de celdas y columnas modificadas.

### Verificado

- La regresión cubre conteo exacto, columnas personales, valores redactados,
  trazabilidad, snapshot legible y undo.

## [0.128.0] - 2026-09-01

### Mejorado

- `Retirar columnas identificadoras` y `Retirar datos personales detectados`
  ya pueden ejecutarse sobre datasets source-backed sin materializar todas las
  filas en el `DataFrame` activo.
- Ambas acciones publican snapshots Parquet privados, conservan `_cambios`,
  el límite de una columna utilizable y el historial reversible, y mantienen
  el fallback eager para fuentes no compatibles.

### Verificado

- La regresión cubre la detección por categorías, la eliminación de `customer_id`
  y `email`, la trazabilidad acumulada y undo sobre el snapshot publicado.

## [0.127.0] - 2026-09-01

### Mejorado

- `Eliminar filas duplicadas` y las limpiezas de columnas constantes,
  completamente vacías o con alta nulidad ya pueden ejecutarse sobre datasets
  source-backed mediante DuckDB, sin cargar todas las filas en el `DataFrame`
  activo.
- Las limpiezas publican snapshots Parquet privados, conservan el orden de
  aparición, `_cambios` y el límite de una columna utilizable, con fallback
  eager cuando la fuente o el presupuesto no son compatibles.

### Verificado

- La regresión cubre duplicados, las tres políticas de columnas, la etiqueta
  acumulada de `_cambios`, snapshots legibles y undo del último cambio.

## [0.126.0] - 2026-09-01

### Mejorado

- `Eliminar filas completamente vacías` ya puede ejecutarse sobre datasets
  source-backed desde DuckDB, publicando un snapshot Parquet sin cargar todas
  las filas en el `DataFrame` activo.
- La operación conserva la semántica de nulos, blancos y `_cambios`, y activa
  snapshots de historial para mantener undo/redo reversible incluso después
  de una apertura diferida.

### Verificado

- La regresión comprueba una fuente JSON, el snapshot limpio, el frame activo
  sin filas y los ciclos undo/redo.
- Si el snapshot no cabe en el presupuesto local, se mantiene el fallback
  eager existente.

## [0.125.0] - 2026-09-01

### Mejorado

- La apertura diferida de `JSON`, `JSONL` y `NDJSON` grandes crea un snapshot
  Parquet privado mediante DuckDB, conservando solo el esquema y la primera
  página en el `DataFrame` activo.
- El snapshot permite contar filas y reutilizar paginación, consultas,
  proyectos y recetas source-backed sin cargar todas las filas del archivo
  estructurado en memoria.

### Verificado

- Una regresión cubre los tres sufijos, preview, conteo, snapshot legible y
  cancelación sin residuos.
- La carga valida que el archivo original conserve su tamaño durante la
  creación del snapshot.

## [0.124.0] - 2026-09-01

### Mejorado

- Los filtros `Eq` y `Neq` sobre columnas `Date` y `Datetime` aceptan
  literales ISO 8601 y comparan el valor temporal real en eager, Polars lazy y
  DuckDB source-backed, sin depender de la representación textual o de la
  unidad interna del timestamp.

### Verificado

- La regresión cubre igualdad y desigualdad sobre una fecha parseada a
  `Datetime`, compara la salida source-backed con eager y confirma que el
  `DataFrame` activo permanece vacío.

## [0.123.0] - 2026-09-01

### Mejorado

- Las recetas lazy/streaming ya pueden parsear una fecha, filtrarla con
  límites ISO 8601 y extraer `year`, `month` o `day` en la misma ejecución.
  El filtro se aplica antes del cálculo y evita degradar innecesariamente a la
  ruta eager.

### Verificado

- Una regresión cubre parseo DMY, dos límites temporales, extracción de año,
  conteo de filas y tipos del resultado dentro del plan lazy.

## [0.122.0] - 2026-09-01

### Mejorado

- Los filtros ordenados sobre columnas `Date` y `Datetime` aceptan literales
  ISO 8601 y se ejecutan directamente en la ruta source-backed de DuckDB.
  La ruta eager y el plan lazy usan la misma semántica temporal, incluidos
  parseos de fecha previos y unidades de tiempo compatibles.
- Preparar ya documenta el formato esperado para filtrar fechas sin obligar a
  convertirlas previamente en columnas de año, mes o día.

### Verificado

- Una regresión compara filtros inclusivos y exclusivos de rango temporal,
  conteo, tipo `Date`, orden y snapshot Parquet contra la ruta eager.

## [0.121.0] - 2026-09-01

### Mejorado

- Las recetas source-backed ya pueden parsear fechas y extraer `year`, `month`
  o `day` después de aplicar filtros, manteniendo el orden de etapas de la ruta
  eager sin materializar las filas.

### Verificado

- La regresión compara la combinación de parseo, filtro y componente de fecha
  source-backed con eager, incluyendo conteo de filas y snapshot Parquet.

## [0.120.0] - 2026-09-01

### Mejorado

- Guardar proyectos source-backed ahora convierte CSV/TSV/TXT delimitado y
  Parquet directamente a un snapshot Parquet administrado con DuckDB, sin
  materializar todas las filas en el `DataFrame` activo.
- La validación conserva el conteo real de filas, la integridad del archivo y
  la sesión source-backed; los proyectos normales mantienen la ruta eager y su
  historial existente.

### Verificado

- La regresión comprueba que el snapshot contiene todas las filas mientras el
  estado activo conserva el esquema vacío y `source_backed`.

## [0.119.0] - 2026-09-01

### Mejorado

- Las recetas source-backed ya ejecutan divisiones calculadas con operandos
  literales o columnas directamente en DuckDB, incluyendo filtros y
  reemplazos previos.
- La división por cero se valida antes de publicar el snapshot; los nulos,
  el orden, el conteo de columnas y el `DataFrame` activo vacío se conservan.

### Verificado

- La regresión compara la división por columna source-backed con eager y
  confirma que una división por cero no publica ni materializa el dataset.

## [0.118.0] - 2026-09-01

### Mejorado

- Las recetas source-backed ya ejecutan reemplazos regex seguros en DuckDB
  usando la misma proyección por bloques que los reemplazos literales.
- Se conservan reemplazos globales, grupos de captura `$1`–`$9`, nulos,
  conteo de celdas modificadas y `DataFrame` activo vacío; las sustituciones
  con sintaxis no compatible mantienen fallback eager.

### Verificado

- La regresión compara regex source-backed y eager, comprueba captura,
  conteo, Parquet resultante y ausencia de materialización del frame activo.

## [0.117.0] - 2026-09-01

### Mejorado

- Las exportaciones source-backed con protección `mask` o `hash` ya generan
  un snapshot Parquet protegido mediante DuckDB y transmiten desde él a los
  siete destinos locales, sin materializar el `DataFrame` activo.
- La protección conserva nulos, devuelve las columnas protegidas y mantiene
  la misma semántica de detección que las exportaciones materializadas.
- Las exportaciones source-backed vuelven a comprobar la fuente original al
  terminar, incluso cuando el trabajo utiliza un snapshot derivado de un libro
  XLSX/XLSB.

### Verificado

- La regresión de privacidad source-backed cubre máscara, SHA-256, nulos,
  columnas no protegidas, snapshot Parquet y fuente original intacta.

## [0.116.0] - 2026-09-01

### Mejorado

- Los libros XLSX/XLSB grandes ahora se abren source-backed: Calamine detecta
  el esquema en streaming y escribe un snapshot Parquet temporal por bloques,
  dejando el `DataFrame` activo vacío mientras se conservan la hoja, los tipos
  y la primera página.
- Paginación, perfilado, consultas DuckDB y exportaciones compatibles reutilizan
  ese snapshot y vuelven a validar el tamaño del libro original; al materializar
  una operación se lee el snapshot administrado, no se vuelve a cargar la hoja
  completa de forma implícita.

### Verificado

- La regresión de XLSX comprueba snapshot legible, tipos, preview, acceso como
  fuente Parquet, perfilado, materialización posterior, fuente intacta y
  cleanup del almacenamiento temporal.

## [0.115.0] - 2026-09-01

### Mejorado

- La exportación source-backed compatible a Excel escribe `.xlsx` por filas
  desde DuckDB para fuentes CSV/TSV/TXT delimitadas o Parquet, conservando el
  esquema y los tipos tabulares sin materializar el `DataFrame` activo.
- La exportación source-backed compatible a SQLite crea la tabla y sus tipos
  desde el esquema detectado, inserta en una transacción y publica el archivo
  de forma atómica; ambas salidas conservan cancelación, validación de cambios
  de la fuente y cleanup ante errores.

### Verificado

- Las regresiones Rust reabren el `.xlsx` y el SQLite generados, comprueban
  tipos, filas, texto que parece fórmula, fuente intacta y ausencia de
  artefactos temporales.

## [0.114.0] - 2026-09-01

### Mejorado

- Se añade `npm run brand:check`, un gate reproducible que inspecciona el árbol
  activo y evita que reaparezcan referencias a la marca retirada en código,
  documentación o archivos no ignorados.
- La política distingue el árbol vigente del historial Git: los commits antiguos
  no se reescriben ni se alteran con este cambio.

### Verificado

- El gate pasa sobre todos los archivos activos del repositorio y queda incluido
  en la validación de esta versión.

## [0.113.0] - 2026-09-01

### Mejorado

- La exportación source-backed compatible a Bundle ZIP usa DuckDB para escribir
  `dataset.csv` directamente desde CSV/TSV/TXT delimitado o Parquet, sin
  materializar el `DataFrame` activo.
- El Bundle construye `dictionary.json` con tipos y conteos de nulos calculados
  por agregaciones en disco, conserva el reporte de calidad incremental cuando
  existe y publica hashes del dataset, diccionario y reporte en un manifest.

### Verificado

- La regresión Rust confirma dataset, diccionario, conteos de nulos, publicación
  atómica, fuente intacta y ausencia de artefactos temporales privados.

## [0.112.0] - 2026-09-01

### Mejorado

- Las consultas locales source-backed compatibles ya mantienen la ejecución en
  DuckDB cuando la fuente supera el umbral de apertura: `INNER`, `LEFT` y
  `FULL JOIN` leen desde disco y solo conservan la página solicitada y los
  acumuladores necesarios.
- El camino de Polars deja de materializar silenciosamente un dataset
  source-backed cuando la consulta DuckDB no puede ejecutarse; devuelve un
  error explícito para proteger el presupuesto de memoria y la integridad de
  la fuente.

### Verificado

- El benchmark reproducible de 512 MiB cubre los tres tipos de JOIN, conteos
  exactos, paginación, frame activo vacío, working set de 200.925.184 bytes y
  cleanup confirmado.

## [0.111.0] - 2026-09-01

### Mejorado

- La exportación source-backed a SQL usa DuckDB directamente sobre CSV, TSV,
  TXT delimitado o Parquet cuando no hay receta, privacidad adicional ni reglas
  de calidad no incrementales, sin materializar el `DataFrame` activo.
- El script SQL conserva el esquema inferido, escapa valores textuales,
  neutraliza tipos complejos mediante texto y publica `DROP`/`CREATE`/`INSERT`
  dentro de una transacción portable.

### Verificado

- La salida SQL se genera con cancelación cooperativa, validación de cambios de
  la fuente, scratch privado, copia temporal y publicación atómica; las rutas
  que necesitan transformaciones o protección adicional conservan el camino
  materializado.

## [0.110.0] - 2026-09-01

### Mejorado

- La exportación source-backed a CSV usa DuckDB directamente sobre CSV, TSV,
  TXT delimitado o Parquet, conserva la publicación atómica y evita cargar el
  `DataFrame` completo cuando no hay receta, privacidad adicional ni reglas no
  incrementales.

### Verificado

- La ruta CSV aplica cancelación cooperativa durante la conversión y copia
  temporal, valida que la fuente no cambie y neutraliza prefijos de fórmulas de
  hoja de cálculo antes de publicar el archivo.

## [0.109.0] - 2026-09-01

### Mejorado

- La apertura source-backed conserva el esquema y la primera página con Polars,
  pero calcula el conteo total directamente desde el archivo mediante DuckDB,
  con cancelación cooperativa y sin materializar las filas en el `DataFrame`
  activo.

### Verificado

- El benchmark end-to-end de `perf:duckdb:join` mantiene una fuente CSV temporal
  de al menos 512 MiB, comprueba el conteo exacto, un `LEFT JOIN`, la paginación,
  el frame source-backed vacío y el cleanup dentro del presupuesto de 512 MiB.

## [0.108.0] - 2026-09-01

### Verificado

- Se incorpora `perf:duckdb:join`, un benchmark opt-in que genera una fuente
  CSV temporal de al menos 512 MiB, ejecuta un `LEFT JOIN` source-backed desde
  DuckDB, conserva el frame activo sin filas y valida conteo, paginación,
  working set de 512 MiB y cleanup sin guardar datos del benchmark.

## [0.107.0] - 2026-09-01

### Mejorado

- Los `JOIN` DuckDB con una comparación Parquet activa pueden combinar el
  `DataFrame` actual con el snapshot en disco, evitando materializar de nuevo
  todas las filas comparadas.

### Verificado

- Polars promueve los `JOIN` compatibles cuando existe snapshot comparado y
  conserva el fallback seguro si el contrato o la fuente no son válidos.
- Una regresión comprueba paridad de filas, nulos y orden en un `LEFT JOIN`
  entre un frame activo y un snapshot Parquet.

## [0.106.0] - 2026-09-01

### Mejorado

- El workspace durable de cada proyecto conserva y restaura el formato de
  exportación, la protección de datos personales, las columnas clave de
  comparación y el tipo de `JOIN`.
- Las claves restauradas se filtran contra las columnas del snapshot activo,
  sin reactivar selecciones obsoletas ni guardar muestras o valores privados.

### Verificado

- SQLite migra el catálogo a v12 y Rust valida los cuatro contratos con listas
  cerradas antes de publicar snapshots o reemplazar el proyecto.
- Los catálogos anteriores usan los valores locales seguros y la reapertura
  conserva compatibilidad con sus workspaces existentes.

## [0.105.2] - 2026-09-01

### Corregido

- Las consultas DuckDB source-backed conservan el orden global de un `FULL
  JOIN` cuando el esquema activo se mantiene sin filas en memoria; las filas
  exclusivas del dataset comparado quedan después de las filas activas.

### Verificado

- La regresión ejecuta el `FULL JOIN` desde snapshots Parquet con esquemas
  vacíos y comprueba conteo, nulos, columnas y orden sin materializar el
  dataset activo para preparar la consulta.

## [0.105.1] - 2026-09-01

### Limpieza

- El componente interno de vista previa ahora usa el nombre neutral
  `DatasetPreviewPanel`, evitando coincidencias con la marca retirada en
  búsquedas del repositorio.

## [0.105.0] - 2026-09-01

### Mejorado

- El perfil de rendimiento (`Ahorro`, `Equilibrado` o `Máximo`) se guarda por
  proyecto y se restaura al abrirlo; los proyectos antiguos mantienen la
  preferencia local como fallback.

### Verificado

- SQLite migra el catálogo a v11 y Rust rechaza perfiles desconocidos antes de
  publicar snapshots o sustituir el proyecto activo.
- El cambio de dataset o el borrado del proyecto devuelve el monitor a la
  preferencia local, sin sobrescribirla desde un workspace ajeno.

## [0.104.0] - 2026-09-01

### Mejorado

- El motor SQL elegido en Revisar (`Polars` o `DuckDB`) se guarda por proyecto
  y se restaura al abrirlo, manteniendo la preferencia local como fallback para
  catálogos anteriores.

### Verificado

- SQLite migra el catálogo a v10 y Rust rechaza motores desconocidos antes de
  publicar snapshots o sustituir el proyecto activo.
- La reapertura conserva el motor junto con la pestaña, etapa, página y
  cobertura de correlaciones del workspace.

## [0.103.0] - 2026-09-01

### Mejorado

- La cobertura de filas usada por las correlaciones (`10.000`, `50.000` o
  `100.000`) se guarda y restaura dentro del workspace durable de cada proyecto.
- Los catálogos anteriores conservan compatibilidad: cuando no tienen esta
  preferencia, Columnia usa el valor local seguro y lo incorpora al guardar.

### Verificado

- SQLite migra el catálogo a v9 y rechaza valores de cobertura fuera del
  conjunto permitido sin sustituir el proyecto activo.
- La reapertura desde el catálogo restaura la preferencia junto con la pestaña,
  etapa y página visible de Revisar.

## [0.102.0] - 2026-09-01

### Mejorado

- Las recetas source-backed interpretan fechas ISO seguras (`YYYY-MM-DD`,
  fecha-hora sin offset y sufijo UTC `Z`) directamente sobre CSV, TSV, TXT
  delimitado o Parquet mediante DuckDB.
- Los valores con offsets distintos de UTC o ISO inválidos conservan el
  fallback eager para mantener la semántica estricta y no convertir errores en
  nulos.

### Verificado

- Regresiones comparan fechas ISO ingenuas/UTC con eager y comprueban el
  fallback para offsets no UTC.

## [0.101.0] - 2026-09-01

### Mejorado

- Los tratamientos IQR source-backed (`cap`, `drop` e `impute`) se ejecutan
  directamente sobre CSV, TSV, TXT delimitado o Parquet mediante DuckDB,
  después de filtros y etapas compatibles.
- La ruta calcula un baseline común, conserva nulos y tipos cuando corresponde,
  valida mínimo de valores, finitud, precisión y umbrales, y separa los
  contadores de celdas ajustadas, filas retiradas y filas eliminadas por filtros.

### Verificado

- Regresiones comparan los tres modos IQR con eager y comprueban el baseline
  posterior a filtros y la separación de contadores.

## [0.100.0] - 2026-09-01

### Mejorado

- Las recetas source-backed pueden agrupar y resumir directamente sobre CSV,
  TSV, TXT delimitado o Parquet mediante DuckDB, después de filtros y etapas
  estructurales compatibles.
- Los resúmenes conservan el primer orden de aparición, agrupan valores nulos
  juntos y soportan `sum`, `mean`, `min`, `max`, `count` y `count_unique`, con
  validación de precisión, overflow y valores numéricos no finitos.
- El resultado se publica como snapshot Parquet privado sin llenar el
  `DataFrame` activo y reporta grupos, agregaciones, filas eliminadas y filas
  colapsadas con contadores separados.

### Verificado

- Una regresión compara la salida source-backed con la ruta eager, incluyendo
  grupos estables, clave nula, agregaciones mixtas y contadores de resultado.

## [0.99.0] - 2026-08-31

### Mejorado

- Las recetas source-backed pueden normalizar correo, teléfono y dirección
  directamente en DuckDB, después de filtros y etapas estructurales compatibles,
  y publicar el snapshot Parquet resultante.
- La normalización conserva nulos, espacios Unicode, prefijos telefónicos,
  renombrados y `keepColumns`, y las extracciones textuales posteriores pueden
  consumir los valores normalizados.

### Verificado

- Una regresión compara los tres tipos de contacto y una extracción posterior
  con la ruta eager, incluyendo conteo exacto de celdas modificadas.

## [0.98.0] - 2026-08-31

### Mejorado

- Las recetas source-backed pueden extraer tokens, dígitos, letras y segmentos
  antes o después de un delimitador directamente en DuckDB, después de las
  etapas compatibles de la receta, y publicar el snapshot Parquet resultante.
- La extracción conserva la semántica eager para Unicode, nulos, coincidencias
  ausentes, delimitadores Unicode y resultados vacíos, además de renombrados y
  `keepColumns`.

### Verificado

- Una regresión compara las seis variantes de extracción source-backed con la
  ruta eager usando una fuente Parquet con texto Unicode, nulos y segmentos
  vacíos.

## [0.97.0] - 2026-08-31

### Mejorado

- Las recetas source-backed pueden dividir una columna de texto en entre dos y
  dieciséis destinos directamente en DuckDB, después de filtros, casts,
  reemplazos y cálculos compatibles, y publicar el snapshot Parquet resultante.
- La división conserva delimitadores Unicode, segmentos vacíos, nulos, el resto
  en el último destino, `keepColumns`, renombrados y `dropSource`; también puede
  alimentar una unión posterior dentro de la misma consulta.

### Verificado

- Una regresión compara la división y unión source-backed con la ruta eager
  usando una fuente Parquet con resto, valores nulos y segmentos vacíos.

## [0.96.0] - 2026-08-31

### Mejorado

- Las recetas source-backed pueden unir entre dos y dieciséis columnas de
  texto directamente en DuckDB, después de filtros, casts y reemplazos
  compatibles, y publican el resultado en un snapshot Parquet privado.
- La unión conserva el orden de las fuentes, nulos, cadenas vacías, separador,
  renombrados, `keepColumns` y el conteo de columnas eliminadas por
  `dropSources`.

### Verificado

- Una regresión compara la unión source-backed con la ruta eager usando una
  fuente Parquet con valores nulos, cadenas vacías y una columna numérica
  convertida a texto.

## [0.95.0] - 2026-08-31

### Mejorado

- Las recetas source-backed ejecutan búsqueda y reemplazo literal sobre la
  fuente mediante DuckDB después de aplicar filtros y antes de proyectar o
  calcular columnas.
- La ruta conserva renombrados, `keepColumns`, nulos y columnas convertidas a
  texto, y obtiene el conteo exacto de celdas modificadas con una consulta
  acotada adicional.

### Verificado

- Una regresión compara filtro, renombrado y reemplazo contra la receta eager,
  incluyendo un literal con apóstrofe y el orden de las operaciones.
- Las expresiones regulares y los literales con caracteres no válidos mantienen
  el fallback existente para no cambiar su semántica.

## [0.94.0] - 2026-08-31

### Mejorado

- Las recetas source-backed pueden extraer año, mes y día después de un
  parseo de fecha fijo (`YMD`, `DMY` o `MDY`) directamente en DuckDB.
- La ruta valida que la fuente sea una fecha compatible, conserve la
  dependencia en `keepColumns` y mantenga el fallback materializado para
  filtros, conversiones conflictivas o fechas no representables.

### Verificado

- Una regresión compara año, mes y día source-backed con la ruta eager y
  confirma que el resultado publicado mantiene el snapshot Parquet privado.

## [0.93.0] - 2026-08-31

### Mejorado

- Las recetas source-backed amplían su ejecución directa en DuckDB a casts,
  parseo de fechas `YMD`, `DMY` y `MDY`, y columnas calculadas de suma, resta,
  multiplicación y concatenación.
- La ruta conserva renombres, filtros, orden, `keepColumns`, nulos y la
  publicación atómica en un snapshot Parquet privado; las divisiones, partes
  de fecha y formatos ISO continúan en el fallback materializado para preservar
  sus validaciones estrictas.

### Verificado

- La regresión nueva compara la combinación de renombrado, cast, fecha y cálculo
  contra la receta eager sin materializar las filas del dataset source-backed.
- La suite Rust completa queda en 316 pruebas aprobadas.

## [0.92.0] - 2026-08-31

### Mejorado

- Las recetas source-backed pueden combinar hasta tres filtros con selección y
  renombrado de columnas. DuckDB ejecuta el plan directamente sobre CSV/TSV/TXT
  delimitado o Parquet y publica un snapshot Parquet privado sin materializar
  todas las filas en el `DataFrame` activo.
- La nueva ruta valida operadores, valores numéricos, nombres finales, columnas
  duplicadas y cambios de la fuente, y conserva el conteo exacto de filas
  eliminadas, el orden y la semántica de nulos.

### Verificado

- La regresión source-backed compara filtros numéricos, texto con apóstrofes y
  nulos contra la receta eager; la suite Rust completa queda en 314 pruebas.

## [0.91.0] - 2026-08-31

### Añadido

- Se incorpora una ficha estructurada de decisiones legales y de distribución,
  con un gate técnico que exige completar la aprobación antes de los perfiles
  `Release` y `Package`.
- El panel accesible de licencia y privacidad expone una región etiquetada para
  que el contenido sea descubrible por teclado y tecnologías de asistencia.

### Mejorado

- El inventario de avisos consolida paquetes repetidos por identidad y conserva
  todas sus fuentes, rechazando filas incompletas, licencias desconocidas y
  contradicciones.
- La auditoría documental queda alineada con 995 dependencias, 65 comandos de
  producción, 4 de depuración y 58 estructuras compartidas.

## [0.90.0] - 2026-08-31

### Eliminado

- Se retiró completamente la compatibilidad con sesiones, recetas, comandos,
  fixtures y documentación del sistema externo.
- El bridge IPC, la interfaz y el catálogo de proyectos ya exponen únicamente
  contratos nativos de Columnia.

### Mejorado

- El inventario IPC queda sincronizado en 65 comandos de producción, 4 de
  depuración y 58 estructuras compartidas.
- Se conserva la carga de contratos legacy de calidad sin mantener una
  integración de sesiones externa.

## [0.80.0] - 2026-08-31

### Mejorado

- Las recetas source-backed compuestas por renombres y selección/orden de
  columnas ahora se convierten directamente desde CSV, TSV, TXT delimitado o
  Parquet a un snapshot Parquet privado, sin materializar todas las filas en el
  `DataFrame` activo.
- El resultado conserva conteo, esquema, orden, preview y validación de la
  fuente; las recetas que requieren transformar valores mantienen el fallback
  eager explícito.
- La suite Rust queda en 363 pruebas aprobadas, incluida la regresión de
  paridad de la receta source-backed.

## [0.70.0] - 2026-08-31

### Mejorado

- La validación de calidad de fuentes source-backed ya no materializa el
  dataset completo para reglas globales de unicidad simple/compuesta,
  monotonicidad, agregación y deriva de distribución.
- Las claves y acumuladores se procesan por bloques con derrama temporal
  acotada, conservando la semántica de nulos, orden y cancelación cooperativa.
- La suite Rust queda en 362 pruebas aprobadas, incluida una regresión que
  verifica duplicados que cruzan el límite de un bloque.

## [0.69.0] - 2026-08-31

### Mejorado

- La exportación JSON de fuentes source-backed puede leer directamente CSV,
  TSV, TXT delimitado o Parquet desde disco cuando no se solicita receta,
  privacidad ni reglas globales, sin materializar el `DataFrame` activo.
- La salida conserva la conversión controlada por DuckDB, el orden de origen,
  la publicación atómica, la validación de cambios y el cleanup de temporales.
- La suite Rust queda en 361 pruebas aprobadas, incluida la regresión de
  exportación JSON source-backed.

## [0.68.0] - 2026-08-31

### Mejorado

- La exportación Parquet de fuentes source-backed puede leer directamente la
  fuente desde disco y publicar un archivo temporalmente aislado, sin
  materializar el `DataFrame` activo, cuando no se solicita receta ni
  protección adicional. La validación de calidad compatible se ejecuta antes
  por bloques y la conversión respeta la frontera de recursos de DuckDB.
- Se conserva la publicación atómica, la comprobación de cambios de la fuente,
  la cancelación cooperativa entre etapas y el cleanup del snapshot temporal.
- La suite Rust queda en 360 pruebas aprobadas, incluida la regresión de
  exportación Parquet source-backed.

## [0.67.0] - 2026-08-31

### Mejorado

- La validación de calidad de fuentes source-backed evalúa por bloques las
  reglas fila-a-fila y las comprobaciones de esquema/conteo, sin materializar
  el dataset completo ni mutar la sesión activa; comprueba el tamaño de la
  fuente antes y después y conserva el fallback materializado para reglas
  globales.
- La suite Rust queda en 359 pruebas aprobadas, incluyendo la regresión de
  paridad entre validación source-backed y validación en memoria.

## [0.66.0] - 2026-08-31

### Mejorado

- El perfilado de fuentes source-backed ya no materializa el dataset completo:
  las filas duplicadas se indexan por cubetas temporales, cada columna se
  procesa por bloques y las estadísticas numéricas usan corridas ordenadas en
  disco para cuantiles, histogramas y atípicos.
- Los resúmenes categóricos y temporales recorren solo la columna necesaria y
  las correlaciones leen una muestra acotada directamente desde Parquet; se
  conserva la semántica del perfil normal, cancelación cooperativa y validación
  del tamaño de la fuente.
- La suite Rust queda en 358 pruebas aprobadas, incluyendo la regresión de
  paridad entre perfil source-backed y perfil en memoria.

## [0.65.0] - 2026-08-31

### Mejorado

- Los CSV, TSV, TXT delimitados y Parquet de al menos 512 MiB abren ahora en
  modo source-backed: Columnia conserva el esquema y la primera página de 50
  filas, calcula el total sin retener el dataset completo y sirve la
  paginación directamente desde disco mientras la fuente permanece intacta.
- Perfilado, calidad, exportación, recetas, limpiezas, joins y demás operaciones
  que necesitan todas las filas materializan la fuente bajo demanda, validando
  que no haya cambiado; después de una mutación la referencia source-backed se
  invalida para no consultar datos obsoletos.
- La carga diferida mantiene un historial explícitamente degradado hasta la
  primera materialización y conserva el fallback seguro para formatos o rutas
  incompatibles. La suite Rust queda en 357 pruebas aprobadas.

## [0.64.0] - 2026-08-31

### Mejorado

- La conversión source-backed de CSV, TSV, TXT delimitado y JSON a snapshots
  Parquet reutiliza la frontera de recursos de DuckDB: 512 MB de memoria,
  hasta 8 GB de derrame temporal privado y cleanup automático. Así la
  preparación de snapshots no evade el presupuesto aplicado a las consultas.
- La suite Rust cubre también la publicación y reapertura de un snapshot creado
  desde una fuente delimitada bajo esa frontera.

## [0.63.0] - 2026-08-31

### Mejorado

- La ruta DuckDB de consultas locales configura por consulta un límite de
  memoria de 512 MB y un directorio privado de derrame temporal de hasta 8 GB.
  Esto permite que filtros, agregaciones y joins source-backed cedan memoria a
  disco cuando el plan lo necesita, manteniendo cancelación, aislamiento y
  cleanup automático.

## [0.62.0] - 2026-08-31

### Mejorado

- La comparación inicial reutiliza el snapshot Parquet administrado del dataset
  activo cuando existe y, si no, convierte una fuente original Parquet o
  CSV/TSV/TXT intacta a un snapshot temporal. Ambos lados se comparan por
  bloques e índices temporales sin clonar el `DataFrame` activo; si una fuente
  cambia o el camino source-backed falla, se conserva el fallback materializado
  seguro, incluido el soporte compatible de XLS/ODS.

## [0.61.0] - 2026-08-31

### Mejorado

- La vista previa de un dataset intacto con historial degradado puede leer
  únicamente la página solicitada desde la fuente original Parquet o CSV/TSV/TXT,
  validando el tamaño de la fuente y la cantidad esperada de filas de la página
  antes de responder; si la fuente no coincide o el formato no es compatible,
  conserva el fallback seguro al frame.

## [0.60.0] - 2026-08-31

### Mejorado

- Las consultas Polars con `JOIN` compatible usan automáticamente DuckDB cuando
  el activo y la comparación tienen snapshots o fuentes de disco válidas,
  incluso por debajo del umbral de datasets grandes. Se conserva el fallback
  local seguro si alguna fuente no puede registrarse.

## [0.59.0] - 2026-08-31

### Añadido

- Cuando el historial se degrada por presupuesto y la fuente original CSV, TSV,
  TXT delimitada o Parquet permanece intacta, una consulta compatible elegida
  como Polars intenta automáticamente DuckDB desde disco, incluidos los JOINs
  con snapshots comparados. Si la consulta o la fuente no son compatibles,
  conserva el fallback materializado seguro.

## [0.58.0] - 2026-08-31

### Añadido

- El benchmark `perf:webview2` valida carga, paginación, transformación y
  exportación de un dataset sintético de 100 MiB en WebView2, con memoria dentro
  del presupuesto contractual y cleanup confirmado; la ejecución general fuera
  de RAM continúa explícitamente pendiente.
- DuckDB puede consultar directamente desde disco la fuente original CSV, TSV,
  TXT delimitada o Parquet cuando el historial se degrada por presupuesto y el
  dataset sigue intacto; los JOINs grandes pueden combinarla con el snapshot
  comparado sin reserializar el activo. Una mutación invalida la referencia y
  conserva el fallback materializado seguro.
- La paginación de conflictos de Revisar lee el snapshot Parquet comparado en
  bloques de 16K: mantiene un índice temporal global de claves para respetar
  duplicados entre bloques y conserva solo el bloque de valores necesario para
  construir la página visible. También valida el conteo registrado y rechaza
  snapshots que cambien durante la lectura.
- Los perfiles Cargo `dev` y `test` omiten símbolos de depuración para que
  `npm run tauri dev` y las pruebas nativas puedan enlazar de forma reproducible
  en Windows sin alcanzar `LNK1140`; el perfil `release` tiene su propia
  política en `[profile.release]` (OPS-16).
- Revisar permite elegir el límite de filas usado por la matriz de correlaciones
  numéricas (10.000, 50.000 o 100.000) y conserva la preferencia localmente;
  Rust valida el rango de 1.000 a 100.000, invalida cachés con una cobertura
  distinta y mantiene el resto del perfil agregado sin cambios.
- Revisar recuerda localmente el motor SQL elegido (`Polars` o `DuckDB`) entre
  aperturas, valida cualquier valor persistido y vuelve a `Polars` si el
  almacenamiento no está disponible o contiene una opción desconocida.
- Revisar expone la cobertura agregada de análisis conservada al importar una
  sesión sistema anterior: indica si el análisis fue muestreado y sus conteos de filas
  cuando están disponibles. El perfil actual se recalcula sobre el dataset
  activo y la UI deja explícito que no se restauran filas, valores ni resultados
  originales.
- La migración de recetas sistema anterior reconoce el campo `selected` que emiten los
  pipelines persistidos, además de `selected_cleaning_operations` y su alias
  camelCase; las operaciones se normalizan al catálogo determinista canónico y
  no se pierden al importar un pipeline real.
- `project-save --recipe` reproduce ahora las limpiezas deterministas
  seleccionadas en un pipeline sistema anterior antes de aplicar su receta estructural,
  validando el resultado completo antes de publicar el snapshot del proyecto.
- El catálogo de limpieza sugerida queda alineado con las 22 operaciones
  registradas por `sistema anterior`; la lista canónica comparte el orden del replay
  de sesiones y una regresión evita que futuras operaciones queden sin mapping.
- La importación de sesiones sistema anterior reconoce también el campo real `filename`
  como referencia local reproducible cuando el manifiesto no incluye
  `source_path`, incluyendo su validación nativa y el nombre seguro del dataset.
- La actividad de sesiones sistema anterior acepta los estados reales `completed` y
  `failed`, además de sus aliases compatibles, y convierte `rows_out`/`rowsOut`
  en el conteo agregado de filas; las duraciones decimales se redondean de forma
  segura y nunca se conservan consultas, rutas ni valores.
- Se añade una fixture v3 con la forma emitida por `SessionRecipe` de sistema anterior
  y una regresión de proyecto que verifica metadatos agregados de muestreo,
  etapa, reglas y actividad `ExecutionHistory` tras reabrir; los resultados,
  cachés, consultas y rutas privadas siguen descartándose.
- Se añade una fixture de round-trip con historial Parquet explícito que verifica
  importación, cursor, etapa, actividad y Deshacer/Rehacer después de reabrir;
  resultados de análisis y cachés reanudables continúan marcados como no
  portables y no se copian al workspace.
- El replay de limpiezas sistema anterior dependientes del perfil (`drop_high_null_cols`
  y `drop_id_cols`) conserva las métricas del dataset inicial aunque antes se
  ejecute `drop_duplicates`; evita eliminar columnas solo porque la deduplicación
  cambió su cardinalidad o porcentaje de nulos.
- El replay de sesiones sistema anterior aplica la semántica de `normalize_text` del
  limpiador original: omite columnas de texto con más de 50% de valores
  distintos, conserva nulos y aplica título a columnas cuyo nombre sugiere
  nombres propios. La normalización directa de Columnia mantiene su contrato
  independiente, sin cambiar el comportamiento de la acción manual.
- La importación, guardado y apertura de historiales `history_snapshots` copia
  cada Parquet de forma secuencial y conserva sus bytes originales; las
  revisiones que no son el cursor validan solo footer/esquema y se leen bajo
  demanda al hacer undo/redo. Únicamente el cursor se materializa para
  comprobar igualdad con el dataset activo, reduciendo el pico de RAM sin
  relajar los límites de disco, ruta, etiqueta, cancelación y publicación
  atómica. La ejecución incremental del dataset activo y el presupuesto global
  de datasets grandes siguen fuera de este bloque.
- El bridge declara ahora `nonPortableArtifacts` y valida estrictamente los
  metadatos opcionales de sesión sistema anterior: contadores enteros seguros no
  negativos, banderas booleanas y listas de categorías sin valores arbitrarios.
  Los artefactos no portables siguen siendo señales sanitizadas y no se
  convierten en datos operativos.
- La consulta SQL local ofrece un motor DuckDB explícito además de Polars:
  ejecuta el contrato restringido de solo lectura sobre el snapshot Parquet
  administrado de la revisión actual cuando está disponible, evitando
  serializar otra vez el `DataFrame`; conserva conteo exacto, paginación de
  hasta 200 filas, orden estable, agregaciones y JOIN `INNER`/`LEFT`/`FULL` con
  el mismo esquema coalescido. La cancelación interrumpe la consulta nativa y
  las columnas auxiliares de orden nunca se publican; el fallback a snapshot
  temporal se mantiene para historiales degradados. Esta ruta aún no completa
  la carga inicial ni la ejecución incremental fuera de memoria.
- La ruta Polars de consultas simples sin comparación puede leer el snapshot
  Parquet del cursor actual por bloques de 16K filas: cuenta coincidencias sin
  materializar una segunda copia del dataset y solo relee los bloques que
  contienen la página solicitada o el estado agregado. Verifica que el
  snapshot conserve exactamente el conteo activo, respeta cancelación y hace
  fallback al `DataFrame` materializado ante un snapshot inválido; `JOIN`,
  comparación, historial degradado y ejecución integral fuera de RAM conservan
  sus límites explícitos.
- La comparación local conserva la segunda fuente en un snapshot Parquet
  temporal mientras está activa: conflictos y consolidación lo leen bajo
  demanda, DuckDB puede registrar directamente ambos snapshots en un JOIN y
  el directorio se elimina al descartar la comparación. Cuando la fuente
  comparada ya es Parquet, el archivo se copia secuencialmente y la comparación
  calcula conteos, claves y la primera página de conflictos por bloques de 16K,
  sin materializar otra copia completa; los formatos Excel sin lector secuencial
  conservan su camino materializado.
- La comparación inicial de fuentes CSV, TSV, TXT delimitadas y JSON usa el
  lector DuckDB bundled para crear el snapshot Parquet temporal de forma
  secuencial y después reutiliza la comparación por bloques; la proyección
  conserva el orden de columnas y serializa campos anidados con el mismo texto
  JSON que el lector nativo. No crea un `DataFrame` completo de la fuente
  secundaria; `.xls` y `.ods` mantienen el camino materializado compatible.
- La comparación inicial de libros `.xlsx` y `.xlsb` usa el lector secuencial
  de celdas de Calamine en dos pasadas: detecta el esquema y escribe el
  snapshot Parquet en bloques de 16K, sin crear un `DataFrame` completo de la
  fuente comparada. `.xls` y `.ods` conservan el fallback compatible porque
  Calamine no ofrece lectura lazy para esos formatos.
- La preparación de JOIN para DuckDB ya lee solo el esquema del snapshot
  comparado cuando existe un snapshot activo administrado, y no vuelve a
  materializar sus filas para validar el contrato. La ruta DuckDB tampoco
  hereda el límite de entradas del plan Polars; el `DataFrame` activo y la
  ejecución incremental completa fuera de RAM siguen siendo límites abiertos.
- Cuando Polars detecta un JOIN que supera el límite de entradas y existen los
  snapshots Parquet administrados del activo y la comparación, Revisar lo
  promueve automáticamente al camino DuckDB sobre esos archivos. Así se evita
  recargar la segunda fuente completa y se conserva el límite del resultado;
  sin ambos snapshots permanece el rechazo seguro de la ruta Polars.
- La paginación de la muestra activa reutiliza el snapshot Parquet del cursor
  actual con `slice` y colección streaming cuando el historial está disponible;
  los estados degradados conservan el fallback al `DataFrame` activo.
- Guardar un proyecto entrega la copia ya aislada del dataset directamente al
  escritor Parquet, eliminando una segunda clonación completa del `DataFrame`
  durante la publicación durable.
- Las recetas y la migración sistema anterior admiten `find_replace` con expresiones
  regulares seguras, grupos de captura en el reemplazo y validación nativa del
  patrón antes de modificar el dataset; los patrones inválidos siguen fallando
  cerrado sin perder la semántica del pipeline.
- El benchmark de datasets compila el CLI con el perfil debug sin símbolos y
  restaura la configuración del proceso, evitando el fallo de enlace MSVC
  `LNK1140` sin alterar las mediciones de runtime.
- Las recetas compatibles con Polars lazy/streaming también convierten fechas
  con formatos explícitos `Ymd`, `Dmy` y `Mdy`, respetando espacios exteriores,
  nulos y objetivos `Date`/`Datetime`; `Iso8601` sin offset o con sufijo UTC
  `Z` también usa streaming, mientras offsets distintos de UTC, zonas horarias
  y operaciones avanzadas conservan el fallback eager seguro.
- Los tratamientos IQR aislados de recetas (`cap`, `impute` y `drop`) ahora
  pueden ejecutarse en lazy/streaming con conteos exactos de celdas y filas,
  calculando sus umbrales después de filtros previos; las etapas que alteran
  valores antes del cálculo conservan fallback eager.
- Los tratamientos IQR lazy/streaming también pueden combinarse con
  `keepColumns` cuando la proyección conserva todas sus columnas tratadas; si
  una proyección elimina una dependencia, se conserva el fallback eager y la
  validación cerrada.
- Las recetas lazy pueden combinar parseos de fecha con conversiones en columnas
  distintas, y también dividir y combinar columnas en la misma ejecución; las
  dependencias incompatibles, como descartar antes una fuente que aún necesita
  un `merge`, conservan el fallback o rechazo explícito.
- La migración M1 de sesiones sistema anterior restaura un historial explícito de hasta
  doce snapshots Parquet locales mediante el contrato versionado
  `history_snapshots`: valida etiquetas, referencias regulares, presupuesto de
  disco y cursor contra el dataset actual, y publica las revisiones dentro de
  la generación durable del proyecto sin exponer rutas.
- La importación nativa de sesiones sistema anterior publica progreso por etapas de
  validación, carga, replay, restauración de historial, perfil y publicación;
  la operación `migration` admite cancelación cooperativa aislada y nunca
  publica un proyecto parcial cuando se cancela antes del commit atómico.
- Proyectos expone la importación de sesiones sistema anterior con progreso visible y
  cancelación desde la interfaz, además del selector nativo y la CLI existentes.
- Los `JOIN` locales `INNER` y `LEFT` sin agregación procesan el lado `dataset`
  por bloques y conservan el conteo, orden y `OFFSET`/`LIMIT` globales sin
  acumular el `DataFrame` unido completo.
- Las agregaciones sobre `JOIN` locales `INNER` y `LEFT` también procesan bloques
  y fusionan estados de `COUNT`/`SUM`/`AVG`/`MIN`/`MAX` y grupos sin acumular el
  `DataFrame` unido completo.
- Los `JOIN` locales `FULL` procesan el lado `dataset` por bloques y recorren las
  filas derechas no emparejadas por bloques de 16K usando un índice temporal de
  claves, sin materializar el anti-join derecho completo. La paginación y las
  agregaciones cubren ambos lados sin acumular el resultado unido completo,
  conservando `NULL` como no emparejado, duplicados y orden de entrada; los
  `DataFrame` fuente y la ejecución general fuera de RAM mantienen sus límites.
- El preflight de cardinalidad de los `JOIN` locales usa índices temporales de
  claves particionados y cuenta por cubeta los productos de duplicidad, con
  cancelación cooperativa y el mismo rechazo explícito de resultados excesivos.
- La comparación completa de filas calcula el multiconjunto de filas comunes por
  cubetas temporales, conservando los conteos exactos sin retener mapas globales
  de firmas de ambos datasets.
- La comparación por claves particiona su índice exacto en 256 cubetas temporales
  y procesa una cubeta a la vez para el resumen, las nuevas claves y los
  conflictos paginados, conservando orden, duplicados y resultados sin retener
  todos los índices de ambos datasets en memoria.
- Las agregaciones SQL locales procesan su segunda pasada por bloques y conservan
  solo estados de `COUNT`/`SUM`/`AVG`/`MIN`/`MAX` y grupos, sin retener índices de
  todas las filas coincidentes; el presupuesto explícito y los resultados exactos
  se mantienen.
- Los `JOIN` de la consulta SQL local admiten hasta ocho pares de columnas clave
  entre `dataset` y `compared`; rechazan claves repetidas, conservan el preflight
  de tipos/cardinalidad y mantienen el orden estable y los límites de materialización.
- La consulta SQL local admite `GROUP BY` compuesto de hasta ocho columnas, con
  orden estable de primera aparición, claves nulas, rechazo de claves duplicadas
  y el mismo presupuesto acotado de filas para agregaciones.
- Preparar detecta outliers numéricos mediante IQR y permite reemplazarlos de
  forma reversible por la mediana observada, conservando tipos `Int64`/`Float64`,
  `_cambios` y un impacto agregado. La misma regla está disponible en recetas
  como `impute`; el inventario IPC pasa a 60 comandos de producción.
- Preparar ofrece además una imputación categórica explícita y reversible que
  completa nulos textuales como `Desconocido`, sin tocar números ni `_cambios`,
  con impacto agregado; el inventario IPC actual pasa a 61 comandos de producción.
- Preparar ofrece acciones IQR confirmables para limitar valores atípicos o
  eliminar las filas que excedan los límites, con historial reversible, impacto
  agregado y sin mostrar celdas; el inventario IPC pasa a 63 comandos de producción.
- Preparar ofrece una acción confirmable para proteger valores no nulos de
  correo, teléfono, dirección y nombre detectados, sustituyéndolos por
  `[REDACTED]` sin tocar identificadores, números, nulos ni `_cambios`; conserva
  las columnas, reporta solo conteos agregados y permite deshacer desde el
  historial. El inventario IPC pasa a 64 comandos de producción y 58 estructuras.
- Preparar ofrece una acción reversible para interpretar columnas de texto con
  fechas detectadas: solo usa un formato dominante cerrado, omite columnas
  ambiguas y publica únicamente el impacto agregado. El inventario IPC pasa a
  65 comandos de producción.
- Preparar ofrece una acción reversible para convertir texto numérico con más
  de 90% de coincidencia: rechaza pérdida de precisión y conserva
  identificadores y códigos con ceros iniciales. El inventario IPC pasa a 66
  comandos de producción.
- La cobertura M1 añade un round-trip de sesión contra un libro `.xlsx` real:
  genera el libro con el exportador nativo, valida la hoja registrada, importa
  la receta, reabre el proyecto y comprueba esquema, conteos y etapa activa.
- La importación M1 conserva hasta cinco entradas de historial de ejecución solo
  cuando contienen estado, duración y filas agregadas; asigna IDs locales y no
  copia consultas, rutas, valores ni entradas inválidas.
- La importación de sesiones sistema anterior reproduce `drop_duplicates`,
   `drop_fuzzy_duplicates`,
   `drop_high_null_cols`, `drop_id_cols`, `drop_empty_cols`, `drop_constant_cols`,
   `drop_empty_rows`, `normalize_sentinels`, `impute_numeric`, `impute_categorical`, `parse_dates`, `trim_text`, `fix_encoding`, `cast_numeric`, `cap_outliers`, `impute_outliers` y `drop_outliers`,
   `normalize_text`, `normalize_booleans`, `mask_pii`, `normalize_columns` y `add_cambios_col` durante el fallback a la fuente
   cuando no hay snapshot compatible, respetando el orden fijo de limpieza; un snapshot disponible
   conserva prioridad para evitar reaplicar operaciones sobre un estado
   materializado.
- El replay M1 rechaza antes de publicar una sesión que combine las estrategias
  IQR incompatibles `cap_outliers`, `impute_outliers` y `drop_outliers`, igualando
  la exclusividad del catálogo sistema anterior.
- El catálogo sistema anterior `selected_cleaning_operations` se migra por aliases canónicos:
  las limpiezas deterministas, incluido `mask_pii` en su modo `mask` predeterminado,
  se reproducen desde la fuente y se conservan en el informe de sesión. Los modos
  hash/clave explícita no se inventan y las operaciones sin equivalente quedan como
  advertencias accionables, sin descartarse silenciosamente.
- La importación de sesiones sistema anterior convierte etiquetas de etapa conocidas
  (`Cargar`, `Revisar`, `Preparar`, `Entregar` y equivalentes de análisis,
  transformación o exportación) en la etapa activa del workspace; etiquetas
  desconocidas conservan el fallback seguro a Revisar.
- El preflight de sesiones sistema anterior clasifica bloques reconocibles de resultados,
  historial y cachés como artefactos no portables, conservando solo sus categorías
  sanitizadas y una acción manual; no copia contenido ni rutas de esos artefactos.
- El probe WebView2 atribuye memoria por proceso y fase, y limita el perfil y el
  cleanup a procesos pertenecientes al `Job Object`; así evita contar o terminar
  descendientes externos con un `ParentProcessId` coincidente.
- Benchmark reproducible de datasets grandes dentro de WebView2: `perf:webview2`
  genera un CSV temporal de 100 MiB y verifica selección nativa, carga,
  paginación, transformación y exportación con evidencia agregada de duración,
  memoria y cleanup. `perf:check` y `verify:tier` exigen este recorrido además
  del benchmark CLI.
- La migración de sesiones sistema anterior conserva en el artefacto de receta los
  identificadores estructurales acotados de operaciones aplicadas y comprobaciones
  de análisis, además de sus conteos; no guarda resultados, cachés ni rutas.
- Cargar ofrece dos datasets de ejemplo locales para explorar señales de calidad
  y series temporales sin descargar datos ni exponer rutas; la selección usa un
  identificador opaco y el inventario IPC queda en 68 comandos de producción y
  59 estructuras.
- La migración de sesiones sistema anterior conserva metadatos agregados de muestras de
  análisis —estado muestreado y conteos de filas— cuando están disponibles, sin
  copiar filas, valores ni resultados originales; el informe los muestra como
  contexto de compatibilidad.
- La ruta lazy de recetas compatibles y los lectores CSV/TSV/TXT delimitados y
  Parquet comparten una colección Polars con el motor `streaming`; así las
  operaciones de carga y transformación compatibles no vuelven a una
  colección eager silenciosa, mientras las recetas no compatibles conservan su
  fallback eager explícito.
- La apertura y validación de snapshots Parquet de proyectos y del historial
  temporal reutiliza la misma frontera streaming de baja memoria, sin cambiar
  el formato durable ni exponer rutas; el `DataFrame` activo continúa siendo
  materializado para preservar el contrato actual de sesión.
- La restauración del historial ya valida y copia cada snapshot de forma
  incremental: conserva en memoria solo el frame del cursor mientras procesa
  las entradas restantes una por una, reduciendo el pico de RAM al reabrir
  proyectos con varias revisiones.
- La comparación por filas y claves fusiona firmas en bloques acotados y evita
  conjuntos auxiliares duplicados durante el resumen de claves; conserva los
  conteos exactos, el orden estable de los conflictos y los límites actuales
  de JOIN/comparación.
- Los JOIN locales por claves ejecutan ahora el plan de unión de Polars con el
  motor `streaming` después del preflight de cardinalidad; se mantienen el
  límite de entradas, el límite de resultado y la comprobación posterior antes
  de publicar cualquier cambio.
- La selección y reordenación `keep_columns` se incorpora a la familia de
  recetas lazy: la proyección ocurre dentro del plan `streaming`, conserva el
  conteo de columnas descartadas y valida dependencias de columnas calculadas
  antes de materializar el candidato.
- La búsqueda y reemplazo literal sobre columnas de texto también usa el plan
  lazy/streaming, cuenta celdas modificadas con una agregación separada y
  conserva el comportamiento para nulos, renombres y casts a texto.
- La unión de columnas de texto puede ejecutarse dentro del plan lazy/streaming,
  conserva el orden de las fuentes, omite nulos como antes y vuelve a nulo una
  fila sin ningún valor; los casts numérico→texto se validan antes de publicar.
- La división de texto literal también puede ejecutarse de forma lazy: conserva
  el resto en la última columna, rellena destinos ausentes con nulos y mantiene
  las validaciones de nombres, colisiones, casts a texto y descarte reversible
  de la fuente.
- La agrupación y los resúmenes tipados pueden ejecutarse dentro del plan
  lazy/streaming incluso con filtros previos; la búsqueda/reemplazo literal se
  aplica antes de agrupar dentro del mismo plan y el preflight proyecta solo las
  columnas necesarias:
  conserva el orden estable de primera aparición, claves nulas, conteos de
  filas, `count_unique`, tipos numéricos/temporales y validaciones de finitos,
  precisión y desbordamiento antes de publicar el candidato.
- La normalización de contactos puede ejecutarse dentro del plan lazy/streaming:
  correo, teléfono y dirección conservan nulos, espacios Unicode, prefijos y
  conteos exactos de celdas modificadas; también puede ejecutarse antes de
  resumir grupos, con validación sobre los valores ya normalizados.
- Las extracciones textuales también pueden ejecutarse dentro del plan
  lazy/streaming y alimentar resúmenes agrupados: tokens, runs Unicode y
  búsquedas antes/después de delimitadores literales preservan nulos,
  coincidencias ausentes y el límite de 16 columnas.
- Las columnas calculadas numéricas y concatenadas también pueden alimentar
  claves y fuentes de agregación de resúmenes dentro del plan lazy/streaming;
  se conservan tipos, nulos, orden estable y validaciones previas.
- Las columnas derivadas por `split` y `merge` también pueden alimentar claves y
  fuentes de agregación de resúmenes dentro del plan lazy/streaming; el preflight
  valida la proyección posterior a las etapas estructurales y conserva nulos,
  orden estable y conteos de columnas descartadas.
- Las partes temporales calculadas de año, mes y día también pueden usarse como
  claves de agrupación lazy sobre `Date` y `Datetime` sin zona horaria; el
  preflight conserva nulos, orden estable y el fallback eager para filtros o
  zonas horarias.
- Las columnas calculadas de suma, resta, multiplicación, división, concatenación
  y extracción de año, mes o día sobre fechas sin zona horaria también pueden
  ejecutarse dentro del plan lazy/streaming; los operandos y rangos se validan
  antes de publicar, se preservan nulos y se rechazan división por cero, infinitos
  y fechas no representables. Fechas con zona horaria o filtros previos mantienen
  el fallback eager.
- La importación de sesiones sistema anterior prioriza un snapshot local compatible para
  conservar el estado materializado exacto; solo reaplica la receta sobre el
  origen cuando no existe snapshot, dejando explícito el límite de paridad de
  operaciones cuyos parámetros no están en el manifiesto.
- La fixture de round-trip de sesiones cubre fuente, hoja/etapa, operaciones
  deterministas, reglas y análisis/historial/caché no portables; la prueba importa
  y reabre el proyecto sin copiar valores privados ni artefactos operativos.
- Preparar detecta secuencias comunes de doble codificación UTF-8 (`Ã©`, `â€™`)
  por columna y ofrece una reparación reversible, limitada a valores de texto
  que pueden decodificarse inequívocamente sin tocar números, `_cambios` ni
  valores ambiguos.
- Preparar permite confirmar y apartar como nulos los valores de texto que no
  coincidan con una sugerencia semántica con al menos 90% de confianza; no muestra
  celdas, conserva tipos no textuales y ofrece reversión desde el historial.
- La importación de sesiones sistema anterior recalcula y persiste el perfil agregado
  del dataset importado antes de publicar el proyecto, para que Revisar abra
  con una caché de calidad válida sin conservar filas, celdas, rutas ni muestras.
- Los proyectos con perfil cacheado guardan la huella SHA-256 del
   `current.parquet` durable y descartan automáticamente solo ese perfil si el
   snapshot cambia al reabrir; los catálogos anteriores siguen siendo legibles y
   se actualizan al próximo guardado mediante la migración SQLite v6.
- El workspace durable conserva la última vista de Revisar (`diagnosis` o
  `preview`) y la restaura al abrir el proyecto; los catálogos anteriores usan
  Diagnóstico por defecto y las vistas inválidas se rechazan sin reemplazar la
  sesión activa. También conserva el desplazamiento de la página visible de la
  muestra, normaliza offsets inválidos y vuelve a la primera página si la página
  guardada ya no está disponible. La migración SQLite pasa a v7.
- La cobertura crítica por capa vuelve a pasar con `npm run test:coverage`:
  `App`, `DeliveryPhase`, `PreparePhase`, `usePrepareController` y
  `useProjectsController` mantienen sus umbrales propios, incluyendo las ramas
  de confirmación y desmarcado de correcciones de Preparar.
- El workspace durable conserva también la etapa activa del flujo (`load`,
  `review`, `prepare` o `deliver`) y la restaura al abrir proyectos; los
  catálogos anteriores vuelven a Revisar y las etapas desconocidas se rechazan
  sin sustituir la sesión activa. La migración SQLite pasa a v8.
- Updater autenticado de Tauri 2 con consulta explícita, metadatos visibles,
  descarga con progreso/cancelación, instalación nativa y clave pública
  embebida; la frontera Rust rechaza versiones semver iguales, anteriores o
  inválidas; el flujo firmado genera `.sig`, manifiesto estático e inventario
  SHA-256 sin guardar la clave privada en el repositorio.
- Contrato reproducible `updater:contract:test` para el gate Release/Package:
  genera una clave Ed25519 efímera, valida criptográficamente el par válido y
  confirma fallo cerrado ante artefacto truncado, firma alterada, manifiesto
  incompleto/corrupto y URL HTTP. Este fixture no reemplaza el ejercicio contra
  un canal real.
- `release:updater:dry-run` amplía el orquestador de release con configuración
  temporal de endpoint, firma local, SBOM, gates completos y verificación
  fail-closed de instalador/firma/manifiesto.
- El orquestador de release reutiliza el binario `Release/Package` para capturar
  la evidencia visual, evitando reconstruir un ejecutable distinto después del
  gate de empaquetado.
- Los gates de release, SBOM e instalador calculan sus fingerprints SHA-256 con
  la API criptográfica del runtime, manteniendo el flujo compatible con los
  hosts PowerShell usados por npm y por la ejecución directa.
- El perfil `Release` incorpora y aprueba el contrato updater junto con sus
  gates de documentación, IPC, toolchains, cobertura, supply chain, instalador,
  SBOM y binario Tauri sin bundle; la corrida local no implica un árbol limpio
  ni autoriza publicación.
- Cargar admite arrastrar un dataset a la ventana sin entregar su ruta a React
  y mantiene hasta cinco referencias recientes sanitizadas que vuelven a abrir
  el selector nativo.
- Revisar incorpora actividad SQL agregada para las últimas cinco ejecuciones y
  la conserva en el workspace del proyecto al guardarlo; se restauran estado,
  duración y filas, nunca la consulta, rutas ni valores. También mantiene la
  tendencia temporal diaria para rangos cortos, con días vacíos y tabla accesible
  equivalente.
- Entregar ofrece abrir la carpeta del último output local después de una
  exportación exitosa; Rust conserva y revalida temporalmente el destino, usa el
  explorador nativo y no expone la ruta a React.
- Preparar permite retirar columnas identificadoras de forma explícita,
  confirmada y reversible, sin publicar sus valores.
- La CLI sanitiza reportes, recetas y manifiestos en una frontera común, y las
  consultas/joins locales incorporan cancelación y preflight de cardinalidad.
- El smoke CLI valida la redacción de nombres de archivo en stdout sin dejar de
  comprobar que las salidas locales se publiquen completas y de forma atómica.
- Los manifiestos de sesión sistema anterior importados conservan un resumen estructural
  sanitizado en el informe de migración: hoja, etapa, conteos de operaciones,
  reglas y análisis, además de señales booleanas para referencias de origen y
  snapshot. No se restauran sesiones ni se escriben proyectos automáticamente.
- Contrato de calidad versionado `columnia-quality-rules` v1, con guardado
  atómico, importación de Columnia/sistema anterior v1–v3 y compatibilidad con el
  documento legado v1; versiones futuras y formatos ambiguos fallan cerrados.
- Selector nativo Win32 estabilizado para Abrir/Guardar como, con soporte de
  editores `1148`/`1001`, fallback de UI Automation/Win32/Unicode y entrada al
  gate `verify:tier` mediante `npm run smoke:native-selectors`; el driver filtra
  ventanas por PID/owner, espera el cierre del modal y corta procesos bloqueados.
- Entregar permite importar y guardar contratos mediante diálogos nativos,
  muestra el origen/versión y mantiene las rutas fuera de React; la CLI acepta
  el formato canónico y el legado.
- Fase I1 completa: recetas compatibles con renombres, casts, filtros y
  columnas calculadas ejecutadas mediante planes Polars lazy, con fallback eager
  atómico para operaciones que requieren validaciones específicas.
- Monitor compacto de consumo en el lateral, con CPU/RAM del proceso y del
  equipo, actualización nativa periódica y estado accesible para el shell web.
- Benchmark reproducible de 100 MiB contra `sistema anterior`, con comparación de
  duración, working set, conteos, fixture sintética y cleanup sin conservar datos.
- Gate de cobertura V8 global para `src` (80% statements/lines, 75% branches y
  functions), más umbrales por capa crítica para App, Entrega, Preparar y su
  controller; la suite frontend actual tiene 267 tests.
- Supply chain local con `npm audit`, `cargo-audit`, `cargo-deny`, secret scan,
  inventario reproducible de `THIRD_PARTY_NOTICES` y verificación de red sin
  telemetría.
- Contrato de instalador NSIS `currentUser`, recursos MIT/third-party notices y
  política WebView2 `downloadBootstrapper`; Polars actualizado a `0.55.2`.
- Primera entrega de paridad funcional: exportación JSON atómica en UI, Rust,
  CLI, batch y proyectos, con matriz comparativa frente a `sistema anterior`.
- Segunda entrega de paridad funcional: comparación local de dos datasets,
  diferencias multivaluadas de filas/columnas y consolidación opt-in con
  historial cuando el esquema es compatible.
- Tercera entrega de paridad funcional: exportación SQL como script portable y
  atómico en Entregar, CLI, batch y proyectos, con escape de identificadores,
  valores y transacción explícita.
- Cuarta entrega de paridad funcional: visualizaciones compactas y accesibles de
  completitud y posibles outliers en Diagnóstico, con valores exactos y tablas
  equivalentes para lector de pantalla.
- Quinta entrega de paridad funcional: comparación opcional por claves explícitas,
  detección de duplicados/conflictos y consolidación segura de claves nuevas,
  manteniendo el dataset activo hasta confirmar la operación.
- Sexta entrega de paridad funcional: joins locales `Inner`, `Left` y `Full` por
  claves explícitas, con validación de tipos, columnas compartidas sufijadas,
  historial e invalidación de perfil/entrega.
- Benchmark CLI de 256 MiB con 2,220,032 filas, tres transformaciones sostenidas
  y dos actualizaciones durables; el flujo pasa, pero su working set máximo es
  aproximadamente 1.12 GiB y queda fuera del presupuesto de 512 MiB.
- Tier 5 endurece la automatización batch: las salidas quedan confinadas al
  `outputRoot` del manifiesto por defecto y `--force` es obligatorio para
  destinos externos o existentes.
- Tier 5 añade inventario IPC generado desde `generate_handler!`, contrato de
  58 comandos de producción, 4 debug y 56 estructuras compartidas, toolchains
  exactas Node/npm/Rust, notices offline sin `UNKNOWN` y una revisión legal de
  distribución pendiente de completar por canal/jurisdicción.
- Tier 5 hace durable la recuperación del catálogo: los fallos de inicialización
  se pueden reintentar sin reiniciar y las generaciones huérfanas antiguas se
  reconcilian sin tocar las activas. El perfilado de duplicados normalizados
  incorpora un fast-path ASCII; la evidencia corta de 100 MiB registra
  `project-save` en 59.75 s y su actualización en 58.84 s.
- Tier 5 abre el primer límite modular del motor Rust en
  `dataset_fingerprints.rs`, con API interna acotada y cobertura equivalente
  para duplicados exactos y parecidos; quality/recipe/export/persistence
  conservan extracciones posteriores como trabajo incremental.
- Tier 5 incorpora `tools/release.ps1` y `npm run release:dry-run` para
  orquestar los gates locales con rama y árbol limpios; el flujo no etiqueta,
  publica ni contacta servicios remotos.
- Tier 5 liga la evidencia visual de release a un commit limpio: el baseline
  versionado conserva commit, rama, hashes de `package-lock.json` y `Cargo.lock`,
  además de los cinco escenarios desktop, móvil, zoom 125%, zoom 200% y
  forced-colors. El checker solo tolera el commit posterior que modifica
  exclusivamente el propio baseline.
- Smoke reproducible del instalador NSIS con usuario sin privilegios, ruta
  Unicode/con espacios, primera apertura, segunda invocación con instancia única,
  desinstalación y retención controlada de datos de usuario; `Package` lo ejecuta
  después de construir e inventariar el bundle.
- El smoke del instalador acepta un NSIS anterior explícito para probar un
  upgrade real en la misma ruta, con comprobación de versión y supervivencia de
  datos antes de la desinstalación.
- Política ejecutable de rotación/recuperación del updater con release puente
  firmada por la clave anterior, preservación de la versión instalada ante fallo
  y gate de fingerprint; `updater:verify-published` vuelve a descargar el
  manifiesto/instalador HTTPS y verifica tamaño, SHA-256 y firma minisign. Ante
  compromiso de la clave, el contrato congela el canal y prohíbe firmar otra
  release puente con la clave comprometida.

### Validación histórica de la reauditoría

- En la reauditoría del 2026-08-28 aprobaron 234 pruebas Rust, 248 frontend y 9
  E2E, además de build Vite, contratos IPC, cobertura y los perfiles Full,
  Release y Package; Package produjo MSI y NSIS para `137520b`.
- Las capturas visuales web y release frescas cumplieron sus contratos. Los
  recorridos CDP/selectores fueron funcionales, pero excedieron memoria; el gate
  de rendimiento y la comparación del baseline visual release quedaron fallidos
  y trazados en Tier 5.

### Validación de la implementación Tier 5

- `tools/check.ps1 -Profile Full` y `tools/check.ps1 -Profile Release` pasan:
  build, cobertura, clippy, supply chain, SBOM, instalador, 267 tests frontend
  y 244 tests Rust.
- El benchmark formal final de tres actualizaciones durables pasa en 100 MiB:
  `project-save` en 52.09 s y sus tres actualizaciones en 56.37–57.31 s, con
  reapertura, exportación y cleanup confirmados. Evidencia:
  `.local/validation/performance-benchmark/20260828T184531Z/summary.json`.
- La medición nativa de memoria privada WebView2 ya pasa en el smoke aislado:
  521.79 MiB de working set, 265.98 MiB privados y cleanup confirmado, con los
  cuatro diálogos Win32 aprobados. La captura release desde un commit limpio y
  la revisión visual del baseline ya están aprobadas; la revisión legal final
  y la validación del canal siguen siendo requisitos de publicación.
- El probe CDP funcional de ProjectsPanel midió 470.25 MiB de working set y
  253.48 MiB privados, dentro de presupuesto, ejecutó 3 ciclos sostenidos y
  confirmó cleanup. El smoke nativo aislado aprobó abrir dataset, guardar/cargar
  receta y exportar sin exponer rutas; Playwright y selectores se ejecutan como
  gates separados para no mezclar sus perfiles de memoria.
- La nueva corrida estricta de `smoke:cdp` aprobó Playwright, ProjectsPanel,
  mutaciones IPC, persistencia, reapertura y cleanup, con 501,563,392 bytes de
  working set dentro de 512 MiB, pero 272,379,904 bytes de memoria privada sobre
  el límite de 256 MiB. Las corridas diagnósticas previas quedaron en 256.06–258.06
  MiB sin crecimiento monotónico; el gate privado estable sigue pendiente y no se
  presenta esta señal como una fuga confirmada. Evidencia:
  `.local/validation/webview2-cdp/20260829T023923Z/summary.json`.
- Las pruebas Rust del updater cubren versiones estables, downgrade, igualdad,
  prerelease e inputs inválidos; el ejercicio contra un canal real sigue siendo
  una validación de I6 pendiente.
- `release:dry-run` valida el preflight de distribución y exige rama/árbol
  limpios; la captura release aprobada queda ligada al commit de evidencia y el
  baseline solo se guarda en un commit posterior exclusivo de ese archivo.
- El smoke NSIS local pasó desde un usuario no administrador: instalación en
  5.3 s, primera ventana en 711 ms, segunda invocación sin proceso duplicado,
  desinstalación en 1.3 s y sentinel de datos de usuario conservado durante la
  desinstalación y limpiado después. La VM limpia, el canal real y la
  aceptación legal siguen abiertos.
- La rotación de claves ya tiene contrato versionado y gate local; la descarga
  posterior a publicación tiene verificador criptográfico, pero no se ejecutó
  contra un canal real porque todavía no existe un canal público configurado.
- Accesibilidad visual (desktop/móvil, zoom 125%/200% y forced-colors) y
  `perf:check` pasan con la evidencia renovada.

### Interno




- Reauditoría profesional exhaustiva sobre `137520b`: se añadió
  `AUDITORIA.md` y se abrió Tier 5 con 20 tareas
  trazables (`T5-01`–`T5-20`). No se modificó comportamiento del producto.
- `Full`, `Release` y `Package` aprobaron; Package produjo MSI y NSIS ligados al
  commit auditado. Los gates de rendimiento y baseline visual release fallaron
  y se conservaron como fallos, sin elevar presupuestos ni aprobar hashes.
- El estado operativo posterior se documenta en la sección de validación de la
  implementación Tier 5; el texto de la reauditoría anterior se conserva como
  histórico del commit auditado.

## [0.57.0] - 2026-08-24

### Añadido

- Inventario y fixtures sintéticas para pipelines, sesiones, reglas de calidad
  y recetas legacy sistema anterior, declaradas en `fixtures/manifest.json`.
- La importación de manifiestos de sesión reconoce origen, snapshot, hoja,
  etapa, operaciones aplicadas, calidad y análisis, y los publica como warnings
  sanitizados sin afirmar una restauración automática.

### Validación

- 183 pruebas Rust, 211 pruebas frontend, build Vite, contrato IPC, formato
  Rust y Clippy estricto aprobados.
- Documentación, gobernanza y baseline de rendimiento aprobados; evidencia
  release desktop/móvil/zoom 125%/`forced-colors` en
  `.local/validation/release-evidence/20260825T023814Z` y puerta visual
  confirmada en `.local/validation/release-evidence-check/20260825T023954Z`.

## [0.56.0] - 2026-08-24

### Añadido

- La migración de pipelines sistema anterior v1–v3 conserva las opciones de entrega
  compatibles: formatos locales, columnas seleccionadas y privacidad.
- `xlsx` se normaliza a `excel`; reportes, CSV/ZIP y parámetros SQL sin
  equivalente generan warnings estructurados en el informe de migración.
- Preparar muestra el informe con conversiones, omisiones, acciones manuales y
  SHA-256 del artefacto, y conserva sus metadatos al guardar la receta.

### Validación

- 181 pruebas Rust, 211 pruebas frontend, build Vite, contrato IPC, formato
  Rust y Clippy estricto aprobados.
- Documentación, gobernanza y baseline de rendimiento aprobados; evidencia
  release desktop/móvil/zoom 125%/`forced-colors` en
  `.local/validation/release-evidence/20260825T022756Z` y puerta visual
  confirmada en `.local/validation/release-evidence-check/20260825T023005Z`.

## [0.55.0] - 2026-08-24

### Añadido

- La importación de contratos de calidad sistema anterior ahora entrega un informe
  estructurado con total de entradas, reglas convertidas, omisiones,
  advertencias, acciones manuales y SHA-256 del artefacto original.
- Entregar muestra el resumen del informe y las acciones recomendadas sin
  publicar rutas, filas ni valores del dataset.

### Validación

- 181 pruebas Rust, 209 frontend, build Vite, formato Rust, Clippy estricto,
  documentación y gobernanza aprobados para la vertical de migración.

## [0.54.0] - 2026-08-24

### Mejorado

- El arranque frontend carga inicialmente solo el shell, Cargar y Proyectos;
  Review, Preparar y Entregar se separan en chunks y se precargan al enfocar o
  pasar el cursor por su etapa.
- Tauri ya puede mostrar la ventana y el shell local sin esperar la consulta
  secundaria de información de versión/plataforma.
- La preparación del catálogo SQLite de proyectos se difiere hasta la primera
  operación de proyecto; se conservan la migración segura y la inicialización
  eager para CLI y automatizaciones.
- El monitor de consumo se inicia después del primer paint para no competir con
  la apertura de la interfaz.

### Validación

- 181 pruebas Rust, 209 frontend, build Vite, Clippy estricto, formato Rust,
  smoke desktop, smoke CDP, resumen y baseline de rendimiento aprobados.
- El bundle inicial bajó de 359.93 a 253.10 KB raw y de 100.26 a 77.31 KB gzip.
  El smoke debug continúa condicionado por la compilación nativa de desarrollo.

## [0.53.0] - 2026-08-24

### Añadido

- Importación segura de recetas JSON sistema anterior v1–v3 desde el selector nativo de
  Preparar: renombres, casts, fechas, filtros, reemplazos literales, columnas
  conservadas, cálculos, split/merge, outliers, grupos, contactos y extracciones
  se normalizan a una receta Columnia v1.
- Rechazo explícito de expresiones regulares, booleanos personalizados y
  operaciones sin equivalente para evitar perder semántica durante la
  migración.
- Inventario de migración documentado y anuncio accesible de la etapa activa.

### Validación

- 180 pruebas Rust, 209 frontend, build Vite, formato Rust, documentación y
  gobernanza aprobados.

## [0.52.0] - 2026-08-24

### Añadido

- Selector visible de apariencia en la barra lateral con los modos `Sistema`,
  `Claro` y `Oscuro`, botones con estado accesible y persistencia local segura.
- Aplicación temprana del tema antes de montar React para evitar saltos visuales,
  con overrides explícitos para que `Claro` y `Oscuro` funcionen aunque el modo
  del sistema sea el contrario.
- Refinamiento visual del shell: panel de apariencia, jerarquía de navegación,
  fondos con profundidad, tarjetas redondeadas y estados de interacción más
  distinguibles.

### Validación

- 209 pruebas frontend, build Vite y prueba de sincronización entre npm, Cargo,
  Cargo.lock, package-lock y Tauri.

## [0.51.0] - 2026-08-24

### Añadido

- Paginación de conflictos por clave en bloques de 50, con índices globales,
  navegación accesible y bloqueo de la resolución hasta completar todas las
  páginas.
- Resolución completa de conflictos fuera del primer preview mediante una
  validación backend del conjunto total, manteniendo historial reversible y
  rechazo de decisiones repetidas o incompletas.
- Versionado sincronizado `0.51.0` en npm, Cargo, Cargo.lock, package-lock y
  configuración Tauri.

### Validación

- 177 pruebas Rust y 204 Vitest, build Vite, Clippy estricto, formato,
  documentación, gobernanza, diff limpio, smoke CLI y smoke WebView2 con
  selectores nativos Win32 aprobados. Evidencia: `.local/validation/cli-smoke/20260825T002214Z`
  y `.local/validation/webview2-cdp/20260825T002400Z`.

## [0.50.0] - 2026-08-24

### Añadido

- Resolución independiente por columna/valor para conflictos visibles por clave,
  con cobertura obligatoria de cada celda, historial reversible y compatibilidad
  con decisiones legacy por fila.
- Privacidad visible en los seis destinos locales actuales: máscara/hash para
  señales de correo, teléfono, dirección, nombre e identificadores, incluidos
  identificadores numéricos, con conteo/nombres protegidos en el resultado sin
  exponer valores.
- Versionado sincronizado `0.50.0` en npm, Cargo, Cargo.lock, package-lock y
  configuración Tauri.

### Validación

- 177 pruebas Rust y 202 pruebas Vitest pasan, junto con build Vite, formato,
  Clippy estricto, documentación, gobernanza, diff limpio, smoke CLI y smoke
  WebView2 con selectores nativos Win32. Evidencia: `.local/validation/cli-smoke/20260825T000531Z`
  y `.local/validation/webview2-cdp/20260825T000531Z`.

## [0.49.0] - 2026-08-23

### Añadido

- Catálogo durable de proyectos SQLite v3 con snapshots Parquet, recuperación
  explícita, reglas de calidad, receta y cursor de historial.
- CLI local con `inspect`, `transform`, `validate`, `batch` y operaciones de
  proyectos con contratos JSON v1.
- Evidencia local de accesibilidad, rendimiento, SBOM y empaquetado Windows.
- Documentación Diátaxis, ADRs, política de contribución y política de fixtures
  sintéticas.

### Validación

- 132 pruebas frontend Vitest.
- 127 pruebas Rust.
- Gates locales `Fast`, `Full`, `Release` y `Package` disponibles; los smokes
  que necesitan Windows interactivo conservan evidencia bajo `.local/`.

### Corregido

- Los controles de la interfaz conservan texto legible y foco visible bajo
  `forced-colors: active`, incluidos los controles deshabilitados.

### Limitaciones conocidas

- El dataset se materializa en memoria y la ejecución de recetas todavía no es
  lazy/incremental.
- La auditoría manual con lector de pantalla y High Contrast sigue separada de
  los gates automáticos.
- El release actual es un prototipo local; updater, publicación y firma del
  artefacto son fases posteriores.
