# Estado del desarrollo

> Este archivo dice **en qué va el proyecto**. Se actualiza al final de cada sesión de trabajo, en el mismo PR (regla de `CLAUDE.md`). Las fases vienen de `01-vision-y-alcance.md`; la fase 1 se dividió en etapas para poder avanzar una por PR.

**Última actualización:** 2026-12-11
**Versión del código:** 0.3.1 más la bandeja de impresiones y el escáner (PR #28 y #29, en `CHANGELOG.md` como "0.4.0 (sin publicar)"). Publicada: la 0.3.1 (Windows y Mac).
**Etapa actual:** Fase 1, etapa **1.9 · Puesta en marcha**. La parte de código ya está (PR #18: peso de productos por kilo, plantilla de Excel, pantalla si la base no abre, guía `docs/puesta-en-marcha.md`, D34). El dueño del proyecto la probó y quedó bien; va en la versión 0.2.0 (PR #19). Falta hacerla en la tienda siguiendo esa guía y publicar la 1.0.0. La 1.8 se probó de verdad: la 0.1.1 se actualizó sola a la 0.1.2.

**En paralelo: Fase 2 · Impresiones.** El dueño del proyecto decidió seguir desarrollando antes de la puesta en marcha. Primera parte hecha (PR #20 y #21, D35 y D36): pestaña WhatsApp dentro del programa, descargas a la carpeta de impresiones y pestaña Impresiones con la lista de archivos. En la primera prueba (PR #20, ventana aparte) WhatsApp se quedó en blanco; el PR #21 lo pasa a pestaña y corrige la causa probable. El dueño del proyecto lo probó y funciona. Segunda parte (PR #22, D37): miniaturas, ver en grande, elegir varios e imprimir, y .zip que se abren solos; probada y funciona. Tercera parte (PR #23, D38): de qué chat llegó cada archivo y "Acomodar e imprimir" (varias fotos por hoja); probada y funciona. Ajustes (PR #24, D39): completas o llenar, y color o blanco y negro, para todas o para una sola foto, y hoja en grande para acercar y recorrer la foto; probados y funcionan. Todo esto va en la versión 0.3.0 (PR #25). Bandeja "Por imprimir" (PR #28, D41) y escáner (PR #29, D42); sigue el cobro de impresiones, luego Reportes y al final Mercado Pago.

## Fases y etapas

Leyenda: `[x]` hecho · `[~]` en curso o a medias · `[ ]` pendiente

### Fase 0 · Preparación (fuera del código, en la tienda)
- [ ] Inscribir la PC de la tienda a las actualizaciones extendidas de Windows 10 (ESU), o confirmar que tiene Windows 11.
- [ ] Instalar RustDesk como servicio, con acceso sin supervisión.
- [ ] Carpeta de respaldos sincronizada con la nube: instalar Google Drive para escritorio con la cuenta de la tienda y elegir su carpeta en Configuración → Respaldos (1.7).
- [ ] Comprar el lector de código de barras.

### Fase 0.5 · Validación
- [x] Elegir estilo visual con los usuarios: Fluent 2 (D14).
- [ ] Prueba de tareas con la maqueta de la pantalla de venta frente a los usuarios reales (ver `04-guia-ui-ux.md`, "Validación con los usuarios").
- [ ] Decidir tú o usted para los textos de la interfaz.
- [x] Prueba técnica: WhatsApp Web dentro de Tauri, con descargas atrapadas en la carpeta de impresiones y sesión persistente. Ya está en el programa (D35); falta confirmar en Windows que WhatsApp acepta el navegador interno, que las descargas llegan y que la sesión se queda al cerrar y abrir.

### Fase 1 · POS básico
- [x] **1.0 Proyecto base.** Ventana con pestañas, base de datos SQLite con migraciones y respaldo antes de migrar, búsqueda por código de barras, pantalla de Configuración con la ruta de la base, servicios sembrados con precio 0, CI. (PR #1)
- [x] **1.1 Venta en curso.** Módulo `sales` en Rust (venta en memoria, D22): agregar partidas por código (lector o tecleado + Enter) o buscando por nombre sin importar acentos, `− / +`, quitar con "Deshacer", total calculado en Rust. Campo de escaneo siempre activo. Producto no registrado: aviso ámbar. Productos de prueba que se cargan y quitan desde Configuración (D23, lista en `docs/catalogo-de-prueba.md`). (PR #3)
- [x] **1.2 Cobro en efectivo y cierre de venta.** Diálogo de efectivo en dos pasos (cuánto pagaron con teclado numérico, billetes y "Exacto"; luego el cambio en grande). "Terminar venta" guarda venta + partidas + pago + movimientos de inventario y vacía el ticket guardado en **una** transacción. Caja del día que se abre sola con la primera venta (D25) y resumen en Configuración. La venta en curso se guarda en la base en cada cambio y se recupera al abrir tras un apagón (D24). Cancelar venta con confirmación. Sonidos de escaneo, código no registrado y venta terminada. (PR #5)
- [x] **1.3 Productos.** Pantalla Productos (módulo `inventory/catalog.rs`): lista con búsqueda, alta, edición, "Alta rápida" con el lector (y "Dar de alta" desde el aviso de Vender), cambio de precio con confirmación, quitar producto con confirmación (se desactiva, no se borra) y botones rápidos de productos sin código en Vender (D26). Existencia inicial solo al dar de alta. (PR #6)
- [x] **1.4 Inventario.** Módulo `inventory/stock.rs`: "Llegó mercancía" (`purchase`) y "Corregir existencia" (se captura lo contado, Rust guarda la diferencia como `adjustment` con motivo), movimientos recientes en el formulario de producto y filtro "Se están acabando" en Productos. Módulo `sales/history.rs`: "Ventas de hoy" en Vender con detalle de cada venta y "Cancelar esta venta" con confirmación y motivo (regresa el inventario con `sale_cancel`, no borra nada, solo ventas de la caja abierta). La caja del día ya no cuenta las canceladas (D27). Migración 0004 (índice). (PR #7)
- [x] **1.5 Corte de caja.** Pestaña **Caja** (módulo `sales/closing.rs`): cuánto debe haber (fondo + ventas en efectivo + dinero que se metió − dinero que se sacó), botón "Hacer corte de caja" en pasos (contar con teclado numérico, ver si cuadra, sobra o falta, nota opcional, confirmar), cierre de la caja en una transacción y respaldo de la base al cerrar. Fondo de caja (solo hoy o todos los días) y "Meter dinero" / "Sacar dinero" opcionales, con cancelación sin borrar. Cortes anteriores. Un corte hecho no se puede cambiar. Migración 0005 (D28). (PR #8)
- [x] **1.6 Carga inicial.** Botón **Cargar desde Excel** en Productos (módulo `inventory/import.rs`): lee .xlsx/.xls/.ods con `calamine` y CSV con `csv` (coma o punto y coma, UTF-8 o Windows-1252). Columnas por nombre: Nombre y Precio obligatorias; Código, Categoría, Costo, Existencia, Unidad y Mínimo opcionales. Primero revisa sin guardar (nuevos, ya estaban, renglones con problemas y por qué, primeros productos leídos); al confirmar respalda la base y carga los buenos en una transacción. Los que ya estaban se actualizan sin tocar su existencia; las categorías nuevas se crean. Archivos de ejemplo en `docs/ejemplos/` (D29). (PR #9)
- [x] **1.7 Respaldos automáticos.** Módulo `backup`: respaldo diario (al abrir y cada media hora si sigue abierto), nombres con fecha y hora de la PC, copia a la carpeta de Google Drive que se elige en Configuración (subcarpeta `Respaldos POS`), retención (30 diarios y 30 de corte más el último de cada mes; 10 de los demás) en las dos carpetas, "Hacer respaldo ahora" y "Restaurar" con confirmación doble (respaldo `antes-de-restaurar` primero, migra respaldos viejos, se deshace si falla). Sin migración nueva: los ajustes van en `settings` (D30). (PR #10)
- [x] **1.8 Actualizaciones.** Módulo `updates` con `tauri-plugin-updater` usado solo desde Rust: al abrir el programa la versión nueva se instala sola si no hay venta en curso (D32); con el programa abierto revisa cada 6 horas y solo avisa ("Versión nueva" en la pestaña Configuración); botón "Buscar actualizaciones" en Configuración con las notas de la versión; "Instalar" pide confirmar, no deja con una venta en curso, hace respaldo `antes-de-actualizar`, descarga revisando la firma y abre el instalador en modo pasivo, que vuelve a abrir el programa. Un solo instalador NSIS por usuario. GitHub Action `release.yml` que publica el Release firmado con `latest.json` al subir una etiqueta `vX.Y.Z`, y `scripts/version.mjs` para cambiar y revisar la versión (D31). Llave pública puesta en el PR #13. (PR #11)
- [~] **1.9 Puesta en marcha.** Código listo (PR #18, D34): "¿Cuánto pesó?" para productos por kilo (teclado de kilos con atajos 1/4 a 1 kg, peso en el ticket que se corrige tocándolo, comando `sale_set_qty`), "Descargar plantilla" en Cargar desde Excel, pantalla "El programa no pudo abrir sus datos" si la base no abre (comando `startup_problem`) y guía `docs/puesta-en-marcha.md`. Falta, en la tienda: prueba con los usuarios, instalador en la PC, carga del catálogo real (fuera del repo), **quitar los productos de prueba**, precio de los servicios y versión 1.0.0.

### Fase 2 · Impresiones
- [x] **2.1 WhatsApp Web y carpeta de impresiones.** Pestañas **Impresiones** y **WhatsApp** siempre visibles (D36, migración 0006). WhatsApp Web es un segundo navegador sin permisos dentro de la ventana principal, que se acomoda en el recuadro de la pestaña y se esconde al salir (`whatsapp_show` / `whatsapp_hide` / `whatsapp_reload`, `async`); solo dominios de WhatsApp, otros enlaces al navegador. Descargas guardadas en `impresiones/` sin reemplazar archivos, aviso `print-file-arrived` con contador en la pestaña Impresiones, lista "Archivos que llegaron" y "Abrir" / "Abrir carpeta" con el programa de la PC (D35). (PR #20, #21) Probado en Windows.
- [x] **2.2 Vista previa e imprimir varios.** Miniaturas de fotos y de la primera hoja de los PDF (con número de hojas), "Ver" en grande, elegir varios o "Elegir los de hoy" y "Imprimir N archivos": una hoja por foto o página, ajustada, girando las acostadas, con el diálogo de impresión del navegador interno (pdf.js, `print_file_bytes`, D37). Los .zip de "Descargar todo" se abren solos. (PR #22) Probado en Windows.
- [x] **2.3 Chat de cada archivo y Acomodar e imprimir.** Al descargar se lee el chat abierto en WhatsApp (nombre y número) y se guarda en `print_jobs` (migración 0007); Impresiones dice "De Juan Pérez, +52 998 123 4567". "Imprimir" abre Acomodar e imprimir: 1, 2, 4, 6 o 9 por hoja, completas o llenando el espacio, mover antes o después, girar y quitar, con vista previa de las hojas y un solo envío (D38). (PR #23) Probado en Windows.
- [x] **2.4 Ajustes de Acomodar e imprimir.** "Cómo se ven" y la nueva "Impresión" (a color o blanco y negro, con vista previa en gris y aviso en cada hoja) cambian todas las fotos, o solo la elegida si hay una. Botón "Ver en grande" en cada hoja: tamaño de la foto entre completa y llenar (y más cerca), arrastrar para escoger qué parte se corta, centrar y girar (D39). (PR #24) Probado en Windows.
- [x] **2.5 Bandeja "Por imprimir".** Listas "Por imprimir" y "Ya impresos o quitados", "¿Salieron bien las hojas?" al terminar de imprimir, "Ya se imprimió", "Quitar" con "Deshacer" y "Regresar a Por imprimir" (`print_mark`). Los archivos impresos o quitados se borran de la carpeta a los 7 días y cualquiera a los 15 (`cleanup_print_folder`, migración 0008) (D41). (PR #28)
- [~] **2.6 Escáner.** "Escanear" en Impresiones: una hoja a la vez con WIA por PowerShell (sin instalar nada), a color o en blanco y negro, ver y quitar hojas, "Guardar PDF" a la carpeta de impresiones (`scan_page`, `scan_save`, módulo `scanner`, D42). (PR #29) Falta probarlo con la multifuncional en Windows.
- [ ] Tamaños fijos de foto (infantil, credencial, postal) en Acomodar e imprimir, si el dueño los usa.
- [ ] Cobro de impresiones en la venta. *Bloqueada por la pregunta de precios.*

> Orden acordado (D41): termina la fase 2, luego la fase 4 (Reportes) y al final la fase 3 (Mercado Pago).

### Fase 3 · Mercado Pago (se hace al final)
- [ ] Enviar el cobro a la terminal Point por la API de Orders, consultando el estado (sin webhooks).
- [ ] Cierre automático de la venta al aprobarse el pago; "Tarjeta (manual)" si no hay internet.
- [ ] Conciliación.

### Fase 4 · Reportes
- [ ] Ventas por periodo, productos más vendidos, márgenes, efectivo contra tarjeta.

### Fase 5 · Módulos opcionales
- [ ] Sin definir: depende de la plática con el dueño (ver "Ideas reservadas" en `07`).

## Siguientes pasos

1. **Probar el escáner en Windows** (PR #29): "Escanear", una hoja a color y otra en blanco y negro, quitar una, "Guardar PDF" y ver que aparece en "Por imprimir" y se imprime bien. Si dice que no encuentra el escáner, revisar que Windows lo vea en "Escáneres y cámaras" o en la app Escáner de Windows; el detalle del error queda en el registro (`logs`). La bandeja (2.5) también falta probarla con calma.
2. **Si el escáner falla** con el controlador de la tienda: probar el alimentador o otro modo, o pasar a NAPS2 (D42 dice por qué no se eligió).
3. **Cobro de impresiones (2.7):** "Agregar N impresiones a la venta" desde la bandeja (liga `print_jobs` con `sale_items`, estado `charged`). Necesita los precios (ya se pidieron al dueño).
4. **Reportes (fase 4)** y al final **Mercado Pago (fase 3)** (D41). La 0.3.1 ya se publicó (Windows y Mac) y WhatsApp en Mac funciona.
5. **Probar en la tienda** la 0.3.0 con archivos reales de clientes y la impresora de la tienda (blanco y negro, varias por hoja).
6. **Puesta en marcha en la tienda** con la lista de `docs/puesta-en-marcha.md`: fase 0 (ESU, RustDesk, Google Drive, lector), instalar desde el Release, quitar los productos de prueba, cargar el catálogo real (preparado fuera del repo con la plantilla), elegir la carpeta de respaldos y la prueba con los usuarios.
7. **Versión 1.0.0** cuando la prueba en la tienda salga bien. Con eso se cierra la fase 1.
8. **Preguntar al dueño:** precios de los servicios (Copia, Impresión, Escaneo; hoy "Sin precio" y con total $0 no se puede cobrar) y cómo hace hoy el corte (fondo, si saca dinero, qué anota; el programa ya lo permite como opcional, D28).
9. En paralelo, fuera del código: la decisión de tú o usted (los textos están en tú).
10. Pendientes menores: el corte no imprime nada (D12). Ver cortes de más de 10 días atrás queda para Reportes (fase 4). La carpeta en la nube no tiene selector de carpetas. Restaurar no muestra cuántas ventas o productos trae el respaldo antes de confirmar. Cuando todas las versiones publicadas estén firmadas con la CLI actual, se puede encender `requireSignedVersion` del actualizador (protege contra regresar a una versión vieja). "Ventas de hoy" todavía suma los kilos como artículos (en la venta en curso ya cuentan como uno). Las etiquetas de báscula con código de barras (precio o peso dentro del código) no se leen.

Notas técnicas para quien siga:
- Todo comando que cambie la venta en curso pasa por `update_sale()` en `commands.rs`: cambia una copia, la guarda en `draft_sale_lines` y solo entonces la da por hecha. Orden de candados: primero la venta, luego la base.
- Las existencias pueden quedar negativas mientras no haya inventario real (se descuentan igual al vender). "Corregir existencia" las arregla.
- Todo cambio de existencia pasa por `stock::record()` (movimiento + `stock_milli` en la misma transacción). El cobro (`checkout.rs`) todavía escribe su movimiento `sale` directo; si se toca, conviene usar `record()`.
- Caja y corte (D28): el esperado lo calcula `closing::totals()` y se guarda al cerrar en `expected_cash_cents`; los cortes viejos muestran lo guardado, no lo recalculado. La migración 0005 tiene triggers que impiden cambiar o borrar una caja cerrada. `cash_close` en `commands.rs` revisa que no haya venta en curso (candado de la venta primero) y hace el respaldo después del commit. El fondo de cada caja nueva sale de `settings.cash.default_float_cents` (en `ensure_open_session`).
- El teclado numérico de dinero está en `components/MoneyPad.svelte` (lo usan Caja y el corte). `CashDialog.svelte` todavía tiene su propia copia; se puede pasar a `MoneyPad` cuando se toque.
- Carga desde Excel (D29): `import::run(conn, nombre, bytes, commit)` hace todo dentro de una transacción; con `commit = false` se deshace al final (vista previa exacta). Reusa `catalog::create_in` / `update_in` (las mismas validaciones del alta a mano) dentro de un savepoint por renglón. El archivo viaja como arreglo de bytes por `invoke` (tope 5 MB); se elige con `<input type="file">`, sin plugin de diálogos.
- Respaldos (D30): todo respaldo nuevo pasa por `db::backup_to` (nombre con fecha) y, si debe copiarse a la nube, por `backup::create(db, motivo)`, que suelta el candado de la base antes de copiar. `backup::after_backup` copia y aplica la retención. El hilo del respaldo diario se arranca en `lib.rs`. Restaurar usa `Connection::restore` (feature `backup` de `rusqlite`) sobre la misma conexión, así que no hay que cerrar ni reemplazar `pos.db`; después la interfaz hace `location.reload()`. La carpeta en la nube elegida se conserva al restaurar.
- Actualizaciones (D31): `update_check` guarda la versión encontrada en `PendingUpdate`; `update_install` la toma, revisa la venta (`ensure_no_sale`, que suelta el candado antes de cualquier `await`), respalda con `backup::create(db, "antes-de-actualizar")`, descarga con avance por un `Channel` y revisa la venta otra vez antes de `install`. Sin `plugins.updater.pubkey` no se busca nada (`updates::is_configured`). La versión se cambia siempre con `node scripts/version.mjs X.Y.Z`; la Action de publicar falla si algo no coincide.
- Productos por kilo (D34): `CurrentSale::set_qty` pone la cantidad exacta; `add_product` de un producto por kilo que ya está en la venta no suma, solo lo marca como `last_line_id`, y la interfaz (`askWeight` en `SaleScreen.svelte`) abre `WeightDialog` cuando el último renglón tocado es `kg`.
- Arranque (D34): `lib.rs` siempre registra `StartupProblem`; si `db::open` falla no registra `Db` ni `SaleState`, así que la interfaz pregunta `startup_problem` antes de dibujar nada (App.svelte) y no llama a ningún otro comando.
- Acomodar e imprimir (D38, D39): cada espacio (`.print-cell`) es un contenedor (`container-type: size`) y la foto se coloca con `placeStyle` de `printing.ts` en unidades `cqw`/`cqh` (tamaño 0 = completa, 1 = llenar, `panX`/`panY` de -1 a 1, `grayscale` para blanco y negro), así sale igual en la vista chica, en grande y en papel. Lo que se cambia en una sola foto vive en `adjust` (lo que falta sale de lo de todas). `PrintLayoutDialog.svelte` usa `prepareItems` (una imagen por foto o página), `gridOf` / `turnsFor` / `turnedUrl` de `printing.ts`; la vista previa y `.print-area` usan las mismas clases `.print-grid` / `.print-cell` de `app.css`. El chat se lee con `CHAT_SCRIPT` en `modules/whatsapp` al empezar cada descarga; la respuesta puede llegar después de que termina y entonces completa el renglón (`jobs::fill_sender`).
- Impresión (D37): `src/lib/printing.ts` hace miniaturas (`createImageBitmap` para fotos, pdf.js para PDF, guardadas en memoria), la vista en grande y `preparePages` (una imagen por hoja, girada si es acostada). La hoja de impresión (`.print-area` en `PrintingScreen.svelte`) se mueve a `<body>` y `app.css` esconde todo lo demás con `@media print`. pdf.js se carga solo al usarlo; sus archivos de apoyo los sirve y empaqueta el plugin `pdfjsAssets` de `vite.config.ts`. Los .zip se abren en `printing::extract_zip`, llamado desde la descarga de WhatsApp en otro hilo.
- WhatsApp (D35, D36): el navegador se crea en `modules/whatsapp::ensure` con `Window::add_child` (feature `unstable` de Tauri), siempre desde comandos `async`, con `on_navigation` (solo `is_whatsapp`), `on_new_window` (siempre `Deny` y abre en el navegador) y `on_download` (pone el destino con `printing::unique_path` y aparta el nombre en `Downloads` hasta que termina; en Mac `Finished` no trae la ruta, por eso se usa la apartada). La posición la manda `WhatsAppScreen.svelte` (mide `.slot` con `getBoundingClientRect` y `ResizeObserver`); al desmontarse lo esconde. Todo lo que se dibuje en la interfaz encima de ese recuadro (diálogos) queda debajo de WhatsApp: por eso solo se muestra en su pestaña. `capabilities/main.json` usa `webviews: ["main"]`; nunca `windows: ["main"]`, que también le daría permisos a `whatsapp`.
- Los productos nunca se borran desde Productos: `catalog::deactivate` pone `active = 0` y `barcode = NULL` (D26). Los estilos de diálogo de confirmación (`.overlay`, `.dialog`, `.btn-danger-filled`) están en `app.css`.

## Preguntas abiertas que frenan etapas

| Pregunta | Frena |
|---|---|
| ¿Tú o usted en los textos de la interfaz? | Textos de 1.1 en adelante (se puede avanzar y ajustar después) |
| ¿Cómo hace hoy el corte el dueño? (fondo de caja, retiros durante el día, qué anota) | Nada: el corte de 1.5 ya los permite como opcionales (D28). La respuesta solo ajusta textos y sugerencias |
| Precios de impresiones y copias (B/N, color, por hoja) | Fase 2 (hoy los servicios están en $0) |
| ¿Basta la confirmación o conviene un PIN solo para Configuración? | Nada por ahora: en 1.3 y 1.4 se usó solo confirmación (cambiar precios, quitar productos, corregir existencia, cancelar ventas cobradas). Si se decide PIN, se agrega encima |

La lista completa de preguntas está en `07-decisiones-y-pendientes.md`.

## Historial

| Fecha | PR | Qué se hizo |
|---|---|---|
| 2026-12-08 | #1 | Proyecto base: Tauri 2 + Svelte 5 + Rust + SQLite, migraciones, búsqueda por código, CI (etapa 1.0). |
| 2026-12-08 | #2 | `CLAUDE.md`, este archivo de estado y corrección de un aviso de CSS (`:global` en `app.css`). |
| 2026-12-09 | #3 | Etapa 1.1: venta en curso (módulo `sales`), búsqueda por nombre, quitar con deshacer, productos de prueba en Configuración (D22, D23). |
| 2026-12-09 | #4 | `git pull` ya no se traba en Windows: los permisos autogenerados de Tauri dejan de subirse al repo y `.gitattributes` fija saltos de línea LF. |
| 2026-12-09 | #5 | Etapa 1.2: cobro en efectivo en una transacción, caja del día (D25), venta en curso guardada en la base y recuperada tras un apagón (D24), cancelar venta, sonidos. |
| 2026-12-09 | #6 | Etapa 1.3: pantalla Productos (lista, búsqueda, alta, edición, alta rápida con el lector, cambio de precio y quitar con confirmación) y botones rápidos en Vender (D26). |
| 2026-12-09 | #7 | Etapa 1.4: inventario (llegó mercancía, corregir existencia con motivo, movimientos recientes, "Se están acabando") y "Ventas de hoy" con cancelación de ventas cobradas que regresa el inventario sin borrar nada (D27). |
| 2026-12-09 | #8 | Etapa 1.5: pestaña Caja con corte de caja (debe haber, contado, diferencia y confirmación), fondo y entradas/salidas de efectivo opcionales, cortes anteriores y respaldo al cerrar caja (D28). |
| 2026-12-09 | #9 | Etapa 1.6: "Cargar desde Excel" en Productos (Excel o CSV, revisión antes de guardar, actualiza los que ya estaban sin tocar su existencia, respaldo antes de cargar) y archivos de ejemplo en `docs/ejemplos/` (D29). |
| 2026-12-09 | #10 | Etapa 1.7: respaldos automáticos (diario, copia a la carpeta de Google Drive, retención de 30 días más uno por mes) y "Restaurar" desde Configuración con confirmación doble (D30). |
| 2026-12-10 | #11 | Etapa 1.8: actualizaciones firmadas (buscar e instalar desde Configuración, revisión discreta al abrir, respaldo antes de actualizar, nunca con venta en curso), un solo instalador NSIS, Action que publica el Release al subir una etiqueta y `scripts/version.mjs` (D31). |
| 2026-12-10 | #12 | Las actualizaciones se instalan solas al abrir el programa si no hay venta en curso; con el programa abierto solo se avisa en Configuración (D32). Comando de la llave de firma corregido para PowerShell. |
| 2026-12-10 | #13 | Llave pública de las actualizaciones en `tauri.conf.json` y CHANGELOG de la 0.1.0 con fecha: lista para publicar con la etiqueta `v0.1.0`. |
| 2026-12-10 | #14 | README con enlace para descargar el instalador y cómo publicar versiones. |
| 2026-12-10 | #15 | La Action de publicar también compila un `.dmg` universal para Mac y el README dice qué archivo bajar en cada sistema (D33). |
| 2026-12-10 | #16 | Versión 0.1.1 (primera con `.dmg` de Mac) y acciones de checkout y setup-node en v6 (las v4 usaban Node 20, ya obsoleto). |
| 2026-12-10 | #17 | Versión 0.1.2: aviso "Se actualizó el programa a la versión…" al abrir después de una actualización (para probar el actualizador). |
| 2026-12-10 | #18 | Etapa 1.9 (parte de código): "¿Cuánto pesó?" para productos por kilo, "Descargar plantilla" en Cargar desde Excel, pantalla si la base no abre y guía `docs/puesta-en-marcha.md` (D34). La 1.8 queda probada (0.1.1 → 0.1.2 se actualizó sola). |
| 2026-12-10 | #19 | Versión 0.2.0 (peso por kilo, plantilla de Excel y aviso si no abre), lista para la etiqueta `v0.2.0`. |
| 2026-12-10 | #20 | Fase 2.1 (primera versión): WhatsApp Web en su propia ventana sin permisos, descargas a la carpeta de impresiones, pestaña Impresiones con la lista de archivos y botones para encender módulos en Configuración (D35). |
| 2026-12-10 | #21 | WhatsApp pasa a ser una pestaña dentro del programa (ya no ventana aparte, que se quedaba en blanco), con "Volver a cargar"; Impresiones y WhatsApp siempre encendidos (migración 0006); permisos por navegador y no por ventana (D36). |
| 2026-12-10 | #22 | Fase 2.2: miniaturas, ver en grande, elegir varios e imprimir con el diálogo de impresión (pdf.js), y los .zip de "Descargar todo" se abren solos (D37). |
| 2026-12-10 | #23 | Fase 2.3: chat del que llegó cada archivo (migración 0007) y "Acomodar e imprimir" con 1, 2, 4, 6 o 9 por hoja, mover, girar y quitar, con vista previa (D38). |
| 2026-12-10 | #24 | Fase 2.4: completas o llenar y color o blanco y negro, para todas o una sola foto; "Ver en grande" con tamaño, arrastrar, centrar y girar (D39). La 2.3 queda probada. |
| 2026-12-10 | #25 | Versión 0.3.0 (WhatsApp e Impresiones: vista previa, varios a la vez, chat de cada archivo, Acomodar e imprimir), lista para la etiqueta `v0.3.0`. La 2.4 queda probada. |
| 2026-12-10 | #26 | Si los datos son de una versión más nueva que el programa, la pantalla de aviso busca e instala la versión más reciente; prueba de restaurar respaldos viejos y nuevos; WhatsApp en Mac ya no pide actualizar Safari (D40). |
| 2026-12-10 | #27 | Versión 0.3.1 (WhatsApp en Mac y la pantalla que instala la versión más reciente si los datos son más nuevos), lista para la etiqueta `v0.3.1`. |
| 2026-12-11 | #28 | Fase 2.5: bandeja "Por imprimir" (impreso, quitado, deshacer, pregunta al terminar de imprimir) y limpieza de archivos viejos (migración 0008); nuevo orden de fases: Reportes antes que Mercado Pago (D41). |
| 2026-12-11 | #29 | Fase 2.6: botón "Escanear" (WIA por PowerShell, una hoja a la vez, PDF en la carpeta de impresiones, D42). |
