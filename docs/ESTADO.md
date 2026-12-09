# Estado del desarrollo

> Este archivo dice **en qué va el proyecto**. Se actualiza al final de cada sesión de trabajo, en el mismo PR (regla de `CLAUDE.md`). Las fases vienen de `01-vision-y-alcance.md`; la fase 1 se dividió en etapas para poder avanzar una por PR.

**Última actualización:** 2026-12-09
**Versión del código:** 0.1.0 (sin publicar)
**Etapa actual:** Fase 1, etapa **1.5 · Corte de caja** (siguiente por construir). La 1.4 (Inventario) está en revisión: falta que el dueño la pruebe en Windows.

## Fases y etapas

Leyenda: `[x]` hecho · `[~]` en curso o a medias · `[ ]` pendiente

### Fase 0 · Preparación (fuera del código, en la tienda)
- [ ] Inscribir la PC de la tienda a las actualizaciones extendidas de Windows 10 (ESU), o confirmar que tiene Windows 11.
- [ ] Instalar RustDesk como servicio, con acceso sin supervisión.
- [ ] Carpeta de respaldos sincronizada con la nube.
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
- [ ] **1.5 Corte de caja.** Uno por día, en la noche (D25). Ya existe la caja del día (se abre sola con la primera venta; ver `sales/checkout.rs`). Falta: botón "Hacer corte" con confirmación, capturar el efectivo contado, comparar con el esperado (fondo + efectivo cobrado), cerrar la caja (`closed_at`) y respaldo al cerrar. Antes, preguntar al dueño cómo lo hace hoy: fondo de caja, retiros durante el día y qué anota.
- [ ] **1.6 Carga inicial.** Importar el catálogo desde CSV/Excel (código, nombre, categoría, precio, costo, existencia).
- [~] **1.7 Respaldos automáticos.** Ya hay respaldo antes de migrar (1.0). Falta: respaldo diario, al cerrar caja, copia a la carpeta sincronizada y restaurar desde Configuración (confirmación doble).
- [ ] **1.8 Actualizaciones.** `tauri-plugin-updater` firmado, GitHub Actions que publica el instalador al crear una etiqueta `vX.Y.Z`, botón "Buscar actualizaciones" (nunca con una venta abierta).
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

1. **Probar la 1.4 en Windows** con la lista de pruebas del PR #7 (llegó mercancía, corregir existencia, movimientos, "Se están acabando", "Ventas de hoy" y cancelar una venta cobrada). Lo que salga se corrige antes de seguir.
2. **Corte de caja (1.5):** antes de programarlo, preguntar al dueño cómo hace hoy el corte: fondo de caja, si saca dinero durante el día (retiros) y qué anota. Ya existe la caja del día y `day_summary` (ventas, total, efectivo y canceladas). Falta: botón "Hacer corte" con confirmación, capturar el efectivo contado, compararlo con el esperado, cerrar la caja (`closed_at`, `counted_cash_cents`, `expected_cash_cents`) y respaldo al cerrar. Al cerrar la caja, sus ventas ya no se pueden cancelar (D27); eso ya está programado.
3. **Poner precio a los servicios** (Copia, Impresión, Escaneo) desde Productos cuando el dueño diga sus precios. Hoy dicen "Sin precio" y con total $0 no se puede cobrar.
4. **Productos por kilo:** hoy `+ / −` suma o resta 1 kg. Hace falta capturar el peso con el teclado numérico (se puede reusar el de `CashDialog.svelte`). El cálculo en Rust ya redondea al centavo.
5. En paralelo, fuera del código: prueba de tareas con la maqueta y la decisión de tú o usted (los textos nuevos están en tú).
6. Pendientes menores de interfaz: el precio y las cantidades de inventario se escriben con el teclado de la PC; si a los usuarios se les dificulta, usar el teclado numérico en pantalla. "Ventas de hoy" muestra solo la caja abierta; ver ventas de días anteriores queda para Reportes (fase 4).

Notas técnicas para quien siga:
- Todo comando que cambie la venta en curso pasa por `update_sale()` en `commands.rs`: cambia una copia, la guarda en `draft_sale_lines` y solo entonces la da por hecha. Orden de candados: primero la venta, luego la base.
- Las existencias pueden quedar negativas mientras no haya inventario real (se descuentan igual al vender). "Corregir existencia" las arregla.
- Todo cambio de existencia pasa por `stock::record()` (movimiento + `stock_milli` en la misma transacción). El cobro (`checkout.rs`) todavía escribe su movimiento `sale` directo; si se toca, conviene usar `record()`.
- Los productos nunca se borran desde Productos: `catalog::deactivate` pone `active = 0` y `barcode = NULL` (D26). Los estilos de diálogo de confirmación (`.overlay`, `.dialog`, `.btn-danger-filled`) están en `app.css`.

## Preguntas abiertas que frenan etapas

| Pregunta | Frena |
|---|---|
| ¿Tú o usted en los textos de la interfaz? | Textos de 1.1 en adelante (se puede avanzar y ajustar después) |
| ¿Cómo hace hoy el corte el dueño? (fondo de caja, retiros durante el día, qué anota) | Detalles de 1.5 (ya se sabe que es uno por día, D25) |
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
