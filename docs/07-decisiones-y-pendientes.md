# 07 · Decisiones, ideas reservadas y pendientes

> Este archivo es la bitácora del proyecto. Cada decisión nueva se agrega aquí con fecha. Si algo cambia, no se borra la decisión anterior: se marca como reemplazada y se agrega la nueva.

## Decisiones tomadas

| # | Fecha | Decisión | Motivo |
|---|---|---|---|
| D1 | 2026-12-07 | Programa de **escritorio offline-first**, no web ni en la nube | Lo esencial debe funcionar sin internet; una sola caja |
| D2 | 2026-12-07 | Stack: **Tauri 2 + Svelte 5 + TypeScript + Rust + SQLite** | Ligero para una PC modesta; interfaz fácil de personalizar; Rust para hardware y lógica |
| D3 | 2026-12-07 | Construir desde cero en lugar de adaptar un POS open source | Los existentes son pesados, anticuados o no traen las integraciones; la personalización es la prioridad |
| D4 | 2026-12-07 | Interfaz diseñada para **adultos mayores** (ver `04-guia-ui-ux.md`) | Los tres usuarios de la tienda son de edad avanzada |
| D5 | 2026-12-07 | WhatsApp: **WhatsApp Web embebido** en un webview, sin automatización | Volumen bajo; sin riesgo de bloqueo; sin servidor público |
| D6 | 2026-12-07 | Mercado Pago: integración por **API de Orders** con la Point Smart 2, consultando el estado periódicamente (sin webhooks) | La terminal es compatible; evita depender de un servidor público |
| D7 | 2026-12-07 | Soporte remoto con **RustDesk**; actualizaciones con **tauri-plugin-updater** y GitHub Releases | Gratis, open source, actualizable sin estar presente |
| D8 | 2026-12-07 | La PC de la tienda solo recibe instaladores; el desarrollo ocurre en la máquina del desarrollador | Disco de 128 GB; menos cosas que puedan romperse |
| D9 | 2026-12-07 | Dinero en centavos y cantidades en milésimas (enteros) | Evitar errores de redondeo; granel soportado desde el esquema |
| D10 | 2026-12-07 | Módulos opcionales con **feature flags** | Agregar funciones sin afectar lo que ya funciona |
| D11 | 2026-12-07 | Código en inglés; comentarios, docs e interfaz en español de México | Convención del proyecto |
| D12 | 2026-12-07 | Fase 1 **sin impresora de tickets, cajón, báscula ni pantalla táctil**; quedan reservados en la arquitectura | No se usan hoy; se agregan si se necesitan |
| D13 | 2026-12-07 | Lector recomendado: **Zebra DS2208 en kit con base** | Lee en 2D en cualquier ángulo, modo manos libres, marca confiable |
| D14 | 2026-12-08 | Estilo visual **Fluent 2** (dirección A): Segoe UI con respaldo Noto Sans, íconos Phosphor, radios de 4/8 px, sombras mínimas. Tokens en `design-system/pos-abarrotes/` | Los usuarios finales la prefirieron entre tres direcciones; se siente parte de Windows y es ligera para la PC |
| D15 | 2026-12-08 | **Sin usuarios, roles ni PIN** en la fase 1. El programa abre directo en Vender; las acciones delicadas se protegen con confirmación | Simplicidad para los usuarios; una sola caja de confianza familiar. Reemplaza lo que decían 01, 02, 03 y 04 sobre usuarios con PIN y rol admin |
| D16 | 2026-12-08 | Fuentes e íconos **empaquetados** dentro del instalador (woff2 + SVG), nunca desde CDN | Offline-first |
| D17 | 2026-12-08 | Frontend con **Svelte 5 + Vite sin router**: las pantallas se cambian con una variable de estado en `App.svelte` | Son cinco pantallas fijas en pestañas; SvelteKit y los routers agregan dependencias y conceptos que no se usan |
| D18 | 2026-12-08 | Migraciones con **`rusqlite_migration`** (archivos SQL en `src-tauri/migrations/`, versión en `PRAGMA user_version`) | Más ligera que `refinery`, sin tabla extra; las migraciones se prueban en `cargo test` |
| D19 | 2026-12-08 | Repositorio **público** con licencia MIT, sin secretos ni datos reales | Sirve de portafolio y permite que el actualizador descargue los releases del mismo repo |
| D20 | 2026-12-08 | Los comandos de Rust se declaran en `build.rs` y cada ventana necesita permiso explícito en `capabilities/` | La futura ventana de WhatsApp Web no tendrá acceso a ningún comando |
| D21 | 2026-12-08 | El avance se lleva en **`docs/ESTADO.md`** (fases, etapa actual, siguientes pasos, historial) y se actualiza al final de cada sesión de trabajo. `CLAUDE.md` en la raíz resume reglas y comandos para Claude Code | Saber en qué va el desarrollo sin leer todo el código ni el historial de PRs |
| D22 | 2026-12-09 | *(Reemplazada en parte por D24: la venta en curso ahora también se guarda en la base.)* La **venta en curso vive en memoria, dentro de Rust**, y se guarda en la base de una sola vez al cobrar (1.2). Si el producto ya está en la venta, escanearlo otra vez le suma uno. El − no baja de 1; para quitar está "Quitar", que se puede deshacer | Las partidas guardadas no se borran nunca, y mientras se arma el ticket se agrega y quita todo el tiempo. Cambiar de pestaña no pierde la venta. Si se cierra el programa con una venta a medias, esa venta se pierde (ver pregunta abierta) |
| D23 | 2026-12-09 | **Productos de prueba** (32 genéricos, precios inventados) que se cargan y se quitan desde Configuración, no con una migración. Usan códigos EAN-13 con prefijo GS1 **200** (uso interno de tiendas) | Probar la venta sin lector ni catálogo real, sin meter datos falsos en la base de la tienda. Ningún producto real trae el prefijo 200, así que no chocan con el catálogo real |
| D24 | 2026-12-09 | La **venta en curso se copia a la base en cada cambio** (tabla de trabajo `draft_sale_lines`) y al abrir el programa se recupera tal como estaba, con un aviso. Se vacía en la misma transacción que guarda la venta cobrada, o al cancelarla. La base usa `synchronous = FULL` para que cada cambio quede en el disco aunque se vaya la luz justo después. Reemplaza la parte de D22 que decía que una venta a medias se perdía | El dueño pidió que, si se va la luz con productos escaneados, al volver aparezcan como estaban. Tabla aparte porque `sale_items` nunca se borra. Con `NORMAL`, un apagón podía perder la última transacción |
| D25 | 2026-12-09 | *(El fondo en $0 lo amplía D28: ahora se puede poner fondo de cada día.)* **Corte de caja uno por día**, lo hace el dueño antes de cerrar la tienda. Cada venta pertenece a la caja abierta (`cash_sessions` sin `closed_at`); la primera venta la abre sola, con fondo en $0. Solo una caja abierta a la vez. El corte (etapa 1.5) la cierra y la siguiente venta abre la del día siguiente. Si un día no se hace el corte, las ventas siguen en la misma caja hasta hacerlo. Folio de venta consecutivo (1, 2, 3…) que no se reinicia | Decisión del dueño: un corte diario en la noche. Abrir la caja sola evita un paso más antes de vender; el fondo y el conteo se capturan en el corte |
| D26 | 2026-12-09 | **Productos (etapa 1.3).** "Quitar producto" no lo borra: lo desactiva (`active = 0`), le quita el código de barras para que se pueda reusar y deja de ser botón rápido. La existencia solo se captura al dar de alta (movimiento `initial`); después cambia con las ventas y con los ajustes de inventario (1.4). Cambiar el precio de un producto existente y quitarlo piden confirmación (sin PIN, D15). Escanear un código en Productos abre su edición, o el alta con el código ya puesto si no existe ("Alta rápida"); en Vender, un código no registrado ofrece "Dar de alta". Los productos marcados como botón rápido aparecen abajo de la venta, con la franja de color de su categoría | Las ventas pasadas y los movimientos apuntan al producto, así que no puede desaparecer. Capturar la existencia en la edición rompería la regla de que `stock_milli` es la suma de los movimientos. El lector es la forma más rápida de cargar el catálogo en la tienda |
| D27 | 2026-12-09 | **Inventario y cancelación de ventas cobradas (etapa 1.4).** La existencia cambia solo con movimientos: **Llegó mercancía** suma (`purchase`) y **Corregir existencia** captura cuántos hay de verdad; Rust calcula la diferencia y la guarda como `adjustment` con un motivo obligatorio elegido con botones. Los movimientos nunca se borran ni se editan; un error se corrige con otro movimiento. **Cancelar una venta cobrada** se hace desde "Ventas de hoy" en Vender, con confirmación y motivo (sin PIN, D15): la venta pasa a `cancelled` con fecha y motivo, sus partidas y su pago se quedan, y el inventario regresa con un `sale_cancel` por cada movimiento `sale` de esa venta, todo en una transacción. Solo se cancelan ventas de la caja abierta (antes del corte), y la caja deja de contarlas. En Productos, el botón **Se están acabando (N)** filtra los que llegaron a su mínimo | `stock_milli` sigue siendo la suma de los movimientos y queda rastro de cada cambio. Capturar lo contado en lugar de la diferencia evita cuentas a mano. Limitar la cancelación a la caja abierta evita que cambie un corte ya hecho |
| D28 | 2026-12-09 | **Corte de caja (etapa 1.5).** Nueva pestaña **Caja** con lo que debe haber en la caja de hoy y el botón **Hacer corte de caja**. **Efectivo esperado = fondo + efectivo de las ventas cobradas (sin el cambio ni las canceladas) + dinero que se metió − dinero que se sacó**, calculado en Rust. El corte va en pasos: se ve cuánto debe haber, se captura lo contado con el teclado numérico, se ve la diferencia ("La caja cuadra", "Sobran $X" o "Faltan $X") con una nota opcional, y se confirma (sin PIN, D15). Cerrar la caja guarda `expected_cash_cents`, `counted_cash_cents`, `note` y `closed_at` en una transacción y luego hace un respaldo de la base (`backups/pos-corte-*.db`); si el respaldo falla, el corte se queda hecho y se avisa. No se puede hacer el corte con una venta en curso en Vender. Un corte hecho no cambia (la base lo impide) ni se borra. **Fondo y entradas/salidas son opcionales** mientras no se sepa cómo lo hace el dueño: el fondo arranca en $0, se cambia para hoy o "todos los días" (`settings.cash.default_float_cents`, con el que empieza cada caja nueva); "Meter dinero" y "Sacar dinero" se anotan en `cash_movements` con nota opcional, y un error se cancela (no se borra) mientras la caja siga abierta. Abajo se ven los últimos 10 cortes | Lo pidió el dueño: un corte diario donde se vea si cuadra. Como aún no se sabe si deja fondo ni si saca dinero durante el día, esas partes no estorban si no se usan (todo en $0) y se ajustan sin cambiar la base. Pestaña propia porque el corte es la tarea de cada noche y no debe quedar escondido en Configuración |
| D29 | 2026-12-09 | **Cargar el catálogo desde Excel o CSV (etapa 1.6).** Botón **Cargar desde Excel** en Productos. Se elige el archivo con el selector de archivos normal (sin plugin nuevo); sus bytes van a Rust, que lo lee con `calamine` (.xlsx, .xls, .ods) o `csv` (coma, punto y coma o tabulador; UTF-8 o Windows-1252). Las columnas se reconocen por su nombre en el primer renglón, en cualquier orden y sin importar acentos: **Nombre** y **Precio** obligatorias; Código, Categoría, Costo, Existencia, Unidad (pieza, kilo o servicio) y Mínimo opcionales. Se lee la primera hoja con encabezados reconocibles. En dos pasos: **revisar** (todo se hace en una transacción que se deshace, así la vista previa dice exactamente cuántos son nuevos, cuántos ya estaban y qué renglones tienen problemas y por qué) y **cargar** (respaldo `backups/pos-antes-de-cargar-catalogo-*.db`, luego los renglones buenos en una sola transacción). Cada renglón va en su savepoint: uno malo no se carga y no detiene a los demás. Si el código ya existe (o, sin código, el mismo nombre), se **actualiza** ese producto con el nombre, precio y lo que traiga el archivo, pero **su existencia no cambia** (para eso está Corregir existencia, D27). En productos nuevos la existencia entra como movimiento `initial`. Las categorías que no existen se crean. Las mismas validaciones que el alta a mano (D26) | Preparar el catálogo desde casa en Excel es más rápido que dar de alta uno por uno. Revisar antes de guardar evita sorpresas a un usuario no técnico. No tocar la existencia de los productos que ya estaban mantiene la regla de que `stock_milli` es la suma de los movimientos con su motivo. Leer en Rust mantiene la lógica fuera de la interfaz |

## Ideas reservadas (no se construyen hasta hablarlo con el dueño)

- Venta a granel y báscula.
- Fiado (cuentas de clientes).
- Recargas y pago de servicios.
- Impresora térmica de tickets y cajón de dinero.
- Pantalla táctil.
- Proveedores, compras y caducidades.
- Facturación electrónica (CFDI).
- Usuarios y PIN (opcional): si más adelante hace falta saber quién vendió o proteger Configuración, se agrega con una migración que crea `users` y columnas `user_id` nulas, sin tocar datos existentes.

## Decisiones técnicas pendientes

- [x] Router del frontend: Svelte + Vite sin router (D17).
- [x] Librería de migraciones: `rusqlite_migration` (D18).
- [ ] Impresión de PDF: SumatraPDF por CLI o `pdfium-render` + API de Windows.
- [ ] Escaneo: WIA directo o NAPS2 por CLI.
- [x] Repositorio: todo público (D19).
- [ ] Tutear o usar "usted" en los textos de la interfaz.

## Preguntas abiertas del negocio

- [ ] Modelo exacto de la impresora multifuncional de la tienda.
- [ ] ¿Vende a granel? ¿Maneja fiado? ¿Vende recargas o cobra servicios?
- [ ] ¿Cuántos productos tiene aproximadamente la tienda?
- [ ] Precios actuales de impresiones y copias (B/N, color, por hoja).
- [x] ¿Se hace corte de caja por turno, por día o ambos? Uno por día, en la noche (D25).
- [ ] ¿Cómo hace hoy el corte el dueño? ¿Deja fondo de caja (y de cuánto)? ¿Saca dinero durante el día (pagos a proveedores, gastos, retiros)? ¿Qué anota al cerrar? El corte de 1.5 ya los permite como opcionales (D28); con la respuesta se ajustan los textos, el fondo de cada día y las sugerencias de "Sacar dinero".
- [ ] ¿En modo integrado, la Point Smart 2 permite seguir cobrando a mano sin el POS?
- [ ] Confirmar si la PC tiene Windows 10 o 11.
- [x] Si se va la luz o se cierra el programa con una venta a medias, ¿hay que recuperarla? Sí (D24).
- [ ] Sin roles, cualquiera puede cambiar precios o cancelar ventas cerradas. ¿Basta con la confirmación o conviene un PIN solo para Configuración? (En 1.3 y 1.4 se usó solo confirmación; si se decide PIN, se agrega sin cambiar lo demás.)

## Próximos pasos

1. Fase 0: preparar la PC (ESU, RustDesk, carpeta de respaldos) y comprar el lector.
2. Fase 0.5: prueba de tareas con el prototipo v2 frente a los usuarios, y decidir tú o usted.
3. Fase 0.5: prueba de concepto de WhatsApp Web dentro de Tauri (descargas a la carpeta de impresiones, sesión persistente).
4. ~~Crear el repositorio con la estructura de `02-arquitectura.md`~~ Hecho: proyecto base con base de datos y migraciones iniciales.
5. Fase 1: seguir las etapas de `ESTADO.md`. Ya están la 1.3 (productos), la 1.4 (inventario) y la 1.5 (corte de caja); sigue la 1.6 (carga inicial).
