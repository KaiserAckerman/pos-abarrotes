# Estado del desarrollo

> Este archivo dice **en qué va el proyecto**. Se actualiza al final de cada sesión de trabajo, en el mismo PR (regla de `CLAUDE.md`). Las fases vienen de `01-vision-y-alcance.md`; la fase 1 se dividió en etapas para poder avanzar una por PR.

**Última actualización:** 2026-12-08
**Versión del código:** 0.1.0 (sin publicar)
**Etapa actual:** Fase 1, etapa **1.1 · Venta en curso** (siguiente por construir)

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
- [ ] **1.1 Venta en curso.** Módulo `sales` en Rust: agregar partidas escaneando, `+ / −`, quitar, total calculado en Rust. Campo de escaneo siempre activo. Producto no registrado: aviso claro.
- [ ] **1.2 Cobro en efectivo y cierre de venta.** Teclado numérico con atajos de billetes y "Exacto", cambio en grande, "Terminar venta" en una sola transacción (venta + partidas + pago + movimientos de inventario). Cancelar venta en curso con confirmación. Sonidos de escaneo y de venta terminada.
- [ ] **1.3 Productos.** Pantalla Productos: buscar, alta, edición, "Alta rápida" con el lector, cambio de precio con confirmación. Botones rápidos de productos sin código en la pantalla de venta.
- [ ] **1.4 Inventario.** Movimientos de stock y ajustes con motivo. Cancelar una venta cerrada (con confirmación; regresa el inventario, no borra nada).
- [ ] **1.5 Corte de caja.** Abrir y cerrar caja, efectivo esperado contra contado, respaldo al cerrar. *Bloqueada por la pregunta: ¿corte por turno, por día o ambos?*
- [ ] **1.6 Carga inicial.** Importar el catálogo desde CSV/Excel (código, nombre, categoría, precio, costo, existencia).
- [~] **1.7 Respaldos automáticos.** Ya hay respaldo antes de migrar (1.0). Falta: respaldo diario, al cerrar caja, copia a la carpeta sincronizada y restaurar desde Configuración (confirmación doble).
- [ ] **1.8 Actualizaciones.** `tauri-plugin-updater` firmado, GitHub Actions que publica el instalador al crear una etiqueta `vX.Y.Z`, botón "Buscar actualizaciones" (nunca con una venta abierta).
- [ ] **1.9 Puesta en marcha.** Prueba con los usuarios, instalador en la PC de la tienda, carga del catálogo real (fuera del repo). Versión 1.0.0.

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

1. **Etapa 1.1:** crear `src-tauri/src/modules/sales/`, los comandos para la venta en curso y conectar `SaleScreen.svelte`. Pruebas de Rust para el cálculo de totales.
2. **Etapa 1.2:** cobro en efectivo y cierre de venta en una transacción.
3. En paralelo, fuera del código: prueba de tareas con la maqueta y la decisión de tú o usted, antes de escribir muchos textos nuevos.

## Preguntas abiertas que frenan etapas

| Pregunta | Frena |
|---|---|
| ¿Tú o usted en los textos de la interfaz? | Textos de 1.1 en adelante (se puede avanzar y ajustar después) |
| ¿Corte de caja por turno, por día o ambos? | 1.5 |
| Precios de impresiones y copias (B/N, color, por hoja) | Fase 2 (hoy los servicios están en $0) |
| ¿Basta la confirmación o conviene un PIN solo para Configuración? | 1.3 y 1.4 (cambiar precios, cancelar ventas cerradas) |

La lista completa de preguntas está en `07-decisiones-y-pendientes.md`.

## Historial

| Fecha | PR | Qué se hizo |
|---|---|---|
| 2026-12-08 | #1 | Proyecto base: Tauri 2 + Svelte 5 + Rust + SQLite, migraciones, búsqueda por código, CI (etapa 1.0). |
| 2026-12-08 | #2 | `CLAUDE.md`, este archivo de estado y corrección de un aviso de CSS (`:global` en `app.css`). |
