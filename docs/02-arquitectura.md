# 02 · Arquitectura

## Resumen

Aplicación de escritorio **offline-first** para Windows, hecha con **Tauri 2**:

- **Interfaz:** Svelte 5 + TypeScript + Vite, servida dentro de WebView2.
- **Backend:** Rust (comandos de Tauri), que maneja la base de datos, el hardware, los archivos y las APIs externas.
- **Base de datos:** SQLite local, en un solo archivo dentro de la carpeta de datos de la app.
- **Actualizaciones:** `tauri-plugin-updater` (usado solo desde Rust, módulo `updates`) con instaladores firmados publicados en GitHub Releases por `.github/workflows/release.yml` (D31).

```
┌──────────────────────────────────────────────────────────┐
│                 Ventana principal (Svelte)               │
│  Venta · Productos · Impresiones · Reportes · Config     │
└───────────────┬──────────────────────────────────────────┘
                │ invoke() / eventos de Tauri
┌───────────────▼──────────────────────────────────────────┐
│                     Backend Rust                         │
│  db · sales · inventory · printing · scanner · whatsapp  │
│  mercadopago · backup · updater · settings               │
└──────┬───────────┬────────────┬────────────┬─────────────┘
       │           │            │            │
   SQLite     Impresora /   Carpeta de    APIs externas
  (archivo)  escáner (USB)  impresiones   (MP, updates)

┌──────────────────────────────────────────────────────────┐
│ Ventana/webview WhatsApp Web (contenido remoto, SIN IPC)  │
│ → las descargas se redirigen a la carpeta de impresiones  │
└──────────────────────────────────────────────────────────┘
```

## Por qué este stack

- **Tauri y no Electron:** instaladores de pocos MB y arranque rápido. Usa el WebView2 que ya trae Windows, con soporte en Windows 10 hasta al menos octubre de 2028.
- **Tauri y no una GUI 100% Rust:** la interfaz en HTML/CSS es mucho más fácil de cambiar (colores, pantallas, botones), que es el valor principal del proyecto.
- **Svelte:** poco código repetitivo, fácil de leer y modificar, y genera una interfaz ligera para una PC modesta.
- **SQLite:** sin servidor, un archivo fácil de respaldar, ideal para una sola caja.

## Reglas técnicas

1. **Offline-first.** Ninguna función esencial (vender, cobrar en efectivo, inventario, corte, reportes) puede depender de internet. Las funciones en línea muestran un estado claro ("Sin internet, intenta de nuevo") y nunca bloquean la venta.
2. **La lógica de negocio vive en Rust**, no en el frontend. El frontend muestra y captura; el backend valida, calcula totales y guarda. Así los totales y el inventario no dependen de la interfaz.
3. **Dinero en centavos (`i64`).** Nunca `f32`/`f64` para importes.
4. **Transacciones.** Cerrar una venta (venta + partidas + pagos + movimientos de inventario) ocurre en una sola transacción de SQLite.
5. **Nada se borra físicamente** en ventas, pagos ni movimientos de inventario. Se usan estados (`cancelled`) y movimientos de ajuste.
6. **Feature flags.** Cada módulo opcional (Mercado Pago, granel, fiado, tickets…) se activa en `settings`; Impresiones y WhatsApp siempre están (D36). Si está apagado, su pestaña no aparece y su código no corre.
7. **Seguridad de webviews.** El webview de WhatsApp Web carga contenido remoto: **no** debe tener acceso a los comandos de Tauri. Las capabilities de Tauri 2 se asignan solo al navegador de la interfaz (`webviews: ["main"]`), no a la ventana, porque WhatsApp vive en la misma ventana (D36).
8. **Secretos fuera de la base de datos.** El token de Mercado Pago se guarda en el Administrador de credenciales de Windows (crate `windows`, `CredWriteW`; D50), no en SQLite, así que no viaja en los respaldos.
9. **Migraciones automáticas y no destructivas**, con un respaldo antes de aplicarlas.
10. **Ligero:** evitar librerías grandes de UI. Componentes propios y sencillos, sin animaciones costosas.
11. **Registro de errores:** log rotativo en la carpeta de datos (por ejemplo con `tracing` + `tracing-appender`) para revisarlo por soporte remoto.

## Estructura de carpetas

```
pos-abarrotes/
├─ docs/                      # estos documentos de contexto (fuente de verdad)
├─ src/                       # frontend Svelte
│  ├─ lib/
│  │  ├─ components/          # botones grandes, teclado numérico, modales…
│  │  ├─ stores/              # estado (venta actual, settings)
│  │  ├─ api/                 # wrappers tipados de invoke()
│  │  ├─ utils/               # formateo de dinero, fechas, sonidos
│  │  └─ screens/             # Venta, Productos, Caja, Impresiones, Reportes, Config
│  └─ app.css                 # importa design-system/pos-abarrotes/tokens.css
├─ src-tauri/
│  ├─ src/
│  │  ├─ main.rs / lib.rs     # arranque, plugins, registro de comandos
│  │  ├─ db/                  # conexión, migraciones, repositorios
│  │  ├─ modules/
│  │  │  ├─ sales/
│  │  │  ├─ inventory/
│  │  │  ├─ printing/
│  │  │  ├─ scanner/
│  │  │  ├─ whatsapp/         # ventana WhatsApp Web + manejo de descargas
│  │  │  ├─ mercadopago/
│  │  │  ├─ autostart/        # abrir al encender la computadora (D54)
│  │  │  ├─ backup/
│  │  │  ├─ updates/          # buscar e instalar versiones nuevas (D31)
│  │  │  └─ reports/
│  │  ├─ commands.rs          # capa delgada: comandos de Tauri → módulos
│  │  └─ error.rs             # tipo de error común, mensajes en español
│  ├─ migrations/             # archivos SQL numerados
│  ├─ capabilities/           # permisos de Tauri por ventana
│  └─ tauri.conf.json
├─ scripts/version.mjs       # cambia y revisa la versión en todos los archivos (D31)
└─ .github/workflows/         # ci.yml (revisión de PRs) y release.yml (publica el instalador firmado con cada etiqueta vX.Y.Z)
```

## Componentes del backend

| Módulo | Responsabilidad |
|---|---|
| `db` | Conexión SQLite (`rusqlite` con feature `bundled`), modo WAL con `synchronous = FULL` (nada se pierde en un apagón, D24), migraciones al arrancar |
| `inventory` | Productos y búsqueda (`catalog`), productos de prueba (`demo`), movimientos de stock: entradas, correcciones con motivo e historial (`stock`, D27), etiquetas (`tags`, D56) |
| `sales` | Venta en curso (copiada a la base en cada cambio, D24), cálculo de totales, cobro y cierre en una transacción, caja del día (D25), ventas del día y cancelación de ventas cobradas (`history`, D27), fondo, entradas/salidas de efectivo y corte de caja (`closing`, D28) |
| `printing` | Carpeta de impresiones, lista de sus archivos, bytes para la vista previa e impresión (que se hacen en la interfaz con pdf.js, D37), lista de impresoras con su estado e impresión directa desde el navegador interno (`printers`, D46), y Word y Excel a PDF (`convert`, D47) y abrir los .zip de WhatsApp (hecho, D35 y D37). Pendiente: limpieza de archivos viejos y cobro |
| `scanner` | Escanear a PDF desde la multifuncional, una hoja a la vez: sistema de escáneres de Windows (`winrt`, crate `windows`) con WIA por PowerShell de respaldo; la lista de escáneres; el PDF se arma en Rust (D42, D46) |
| `whatsapp` | WhatsApp Web como pestaña (segundo navegador dentro de la ventana principal, sin permisos) y sus descargas a la carpeta de impresiones (hecho, D35 y D36) |
| `mercadopago` | Credencial y terminal de cada PC, crear órdenes en la terminal, consultar su estado y cancelar (D50; reembolsar queda para después) |
| `autostart` | "Abrir al encender la computadora": pregunta y cambia el arranque automático de Windows (D54) |
| `backup` | Respaldo diario, al cerrar caja, antes de migrar o cargar el catálogo y a mano; copia a la carpeta de Google Drive, retención y restaurar (D30) |
| `updates` | Buscar versión nueva en GitHub Releases, respaldo antes de actualizar, descarga con firma revisada e instalador (D31) |
| `reports` | Consultas agregadas para los reportes (solo lectura) y el mes de ventas inventadas del modo de prueba (`sample`, D43) |
| `settings` | Configuración y feature flags |

## Decisiones técnicas por confirmar al iniciar el código

- ~~Router del frontend~~: Svelte + Vite sin router (D17).
- ~~Migraciones~~: `rusqlite_migration` (D18).
- ~~Impresión de PDF~~: pdf.js y el navegador interno (D37, D46).
- ~~Escaneo~~: sistema de escáneres de Windows con el crate `windows`, y WIA de respaldo (D42, D46).

Cuando se decidan, se registran en `07-decisiones-y-pendientes.md`.
