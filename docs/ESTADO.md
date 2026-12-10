# Estado del desarrollo

> Este archivo dice **en qué va el proyecto**. Se actualiza al final de cada sesión de trabajo, en el mismo PR (regla de `CLAUDE.md`). Las fases vienen de `01-vision-y-alcance.md`; la fase 1 se dividió en etapas para poder avanzar una por PR.

**Última actualización:** 2026-12-10
**Versión del código:** 0.1.2 (lista para publicar con la etiqueta `v0.1.2`). Publicada: 0.1.1 (Windows y Mac). La `v0.1.0` se etiquetó pero su Release no se pudo crear.
**Etapa actual:** Fase 1, etapa **1.8 · Actualizaciones** en revisión: el código y la llave pública están listos; falta publicar la primera versión (etiqueta `v0.1.0`) y probar una actualización real (pasos en `06-despliegue-y-soporte.md`). Las etapas 1.6 y 1.7 ya se probaron en Windows y quedaron bien. Sigue la **1.9 · Puesta en marcha**.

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
- [ ] Prueba técnica: WhatsApp Web dentro de Tauri, con descargas atrapadas en la carpeta de impresiones y sesión persistente.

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
- [ ] **1.9 Puesta en marcha.** Prueba con los usuarios, instalador en la PC de la tienda, carga del catálogo real (fuera del repo), **quitar los productos de prueba** desde Configuración. Versión 1.0.0.

### Fase 2 · Impresiones
- [ ] Pestaña de WhatsApp Web (ventana sin acceso a comandos, D20).
- [ ] Bandeja "Por imprimir" con vista previa.
- [ ] Imprimir PDF e imágenes (pendiente decidir SumatraPDF o `pdfium-render`).
- [ ] Cobro de impresiones en la venta. *Bloqueada por la pregunta de precios.*
- [ ] Escáner a PDF (pendiente decidir WIA o NAPS2).

### Fase 3 · Mercado Pago
- [ ] Enviar el cobro a la terminal Point por la API de Orders, consultando el estado (sin webhooks).
- [ ] Cierre automático de la venta al aprobarse el pago; "Tarjeta (manual)" si no hay internet.
- [ ] Conciliación.

### Fase 4 · Reportes
- [ ] Ventas por periodo, productos más vendidos, márgenes, efectivo contra tarjeta.

### Fase 5 · Módulos opcionales
- [ ] Sin definir: depende de la plática con el dueño (ver "Ideas reservadas" en `07`).

## Siguientes pasos

1. **Secretos de firma en GitHub** (`TAURI_SIGNING_PRIVATE_KEY` y `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`): los pone el dueño (pasos en `06`, "Llave de firma"). La llave pública ya está en `tauri.conf.json` (PR #13). Si faltan, la Action de publicar falla antes de compilar y lo dice.
2. **Probar el actualizador de verdad.** La 0.1.1 ya está publicada (la `v0.1.0` falló al crear el Release con "Resource not accessible by integration" en tres reintentos de la misma ejecución; la `v0.1.1`, ejecución nueva, salió bien. Si vuelve a pasar: probar con una etiqueta nueva y, si no, un token de grano fino como secreto `RELEASE_TOKEN`). Instalar la 0.1.1, publicar la 0.1.2 (PR #17, aviso "Se actualizó el programa a la versión…") y ver que al abrir la 0.1.1 se actualiza sola, que en Respaldos aparece "Antes de instalar una actualización" y que con una venta a medias no se actualiza. Con eso se cierra la 1.8. Las firmas ya traen la versión, así que se puede encender `requireSignedVersion`.
3. **Puesta en marcha (1.9):** prueba con los usuarios, instalador en la PC de la tienda (desde el Release), carga del catálogo real (fuera del repo, con `docs/ejemplos/catalogo-de-prueba.xlsx` como plantilla), **quitar los productos de prueba**, poner precio a los servicios y versión 1.0.0.
4. **Preguntar al dueño cómo hace hoy el corte** (fondo, si saca dinero durante el día y qué anota). El programa ya lo permite todo como opcional (D28); con la respuesta se ajustan textos y sugerencias.
5. **Poner precio a los servicios** (Copia, Impresión, Escaneo) desde Productos cuando el dueño diga sus precios. Hoy dicen "Sin precio" y con total $0 no se puede cobrar.
6. **Productos por kilo:** hoy `+ / −` suma o resta 1 kg. Hace falta capturar el peso con el teclado numérico; ya existe `components/MoneyPad.svelte` como base (para kilos haría falta una variante con 3 decimales).
7. En paralelo, fuera del código: prueba de tareas con la maqueta, la decisión de tú o usted (los textos nuevos están en tú) y, en la tienda, instalar Google Drive para escritorio (fase 0).
8. Pendientes menores: si una migración falla al abrir una versión nueva, la base queda intacta (una sola transacción) pero el programa no abre ni avisa; convendría un aviso visible (por ejemplo con el plugin de diálogos) y la salida hoy es reinstalar la versión anterior. El corte no imprime nada (D12). Ver cortes de más de 10 días atrás queda para Reportes (fase 4). La carga desde Excel no tiene botón para "descargar plantilla" y la carpeta en la nube no tiene selector de carpetas. Restaurar no muestra cuántas ventas o productos trae el respaldo antes de confirmar. Cuando todas las versiones publicadas estén firmadas con la CLI actual, se puede encender `requireSignedVersion` del actualizador (protege contra regresar a una versión vieja).

Notas técnicas para quien siga:
- Todo comando que cambie la venta en curso pasa por `update_sale()` en `commands.rs`: cambia una copia, la guarda en `draft_sale_lines` y solo entonces la da por hecha. Orden de candados: primero la venta, luego la base.
- Las existencias pueden quedar negativas mientras no haya inventario real (se descuentan igual al vender). "Corregir existencia" las arregla.
- Todo cambio de existencia pasa por `stock::record()` (movimiento + `stock_milli` en la misma transacción). El cobro (`checkout.rs`) todavía escribe su movimiento `sale` directo; si se toca, conviene usar `record()`.
- Caja y corte (D28): el esperado lo calcula `closing::totals()` y se guarda al cerrar en `expected_cash_cents`; los cortes viejos muestran lo guardado, no lo recalculado. La migración 0005 tiene triggers que impiden cambiar o borrar una caja cerrada. `cash_close` en `commands.rs` revisa que no haya venta en curso (candado de la venta primero) y hace el respaldo después del commit. El fondo de cada caja nueva sale de `settings.cash.default_float_cents` (en `ensure_open_session`).
- El teclado numérico de dinero está en `components/MoneyPad.svelte` (lo usan Caja y el corte). `CashDialog.svelte` todavía tiene su propia copia; se puede pasar a `MoneyPad` cuando se toque.
- Carga desde Excel (D29): `import::run(conn, nombre, bytes, commit)` hace todo dentro de una transacción; con `commit = false` se deshace al final (vista previa exacta). Reusa `catalog::create_in` / `update_in` (las mismas validaciones del alta a mano) dentro de un savepoint por renglón. El archivo viaja como arreglo de bytes por `invoke` (tope 5 MB); se elige con `<input type="file">`, sin plugin de diálogos.
- Respaldos (D30): todo respaldo nuevo pasa por `db::backup_to` (nombre con fecha) y, si debe copiarse a la nube, por `backup::create(db, motivo)`, que suelta el candado de la base antes de copiar. `backup::after_backup` copia y aplica la retención. El hilo del respaldo diario se arranca en `lib.rs`. Restaurar usa `Connection::restore` (feature `backup` de `rusqlite`) sobre la misma conexión, así que no hay que cerrar ni reemplazar `pos.db`; después la interfaz hace `location.reload()`. La carpeta en la nube elegida se conserva al restaurar.
- Actualizaciones (D31): `update_check` guarda la versión encontrada en `PendingUpdate`; `update_install` la toma, revisa la venta (`ensure_no_sale`, que suelta el candado antes de cualquier `await`), respalda con `backup::create(db, "antes-de-actualizar")`, descarga con avance por un `Channel` y revisa la venta otra vez antes de `install`. Sin `plugins.updater.pubkey` no se busca nada (`updates::is_configured`). La versión se cambia siempre con `node scripts/version.mjs X.Y.Z`; la Action de publicar falla si algo no coincide.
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
