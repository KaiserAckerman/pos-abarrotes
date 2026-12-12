# CLAUDE.md

Guía para Claude Code (y para cualquier persona) que trabaje en este repositorio.

## Qué es

**POS Abarrotes**: punto de venta de escritorio para Windows, offline-first, para una tienda pequeña de abarrotes, papelería e impresiones. Una sola caja, sin internet para lo esencial, y pensado para **adultos mayores** (botones grandes, texto claro, pocas pantallas).

## Antes de empezar cualquier tarea

1. Lee **[docs/ESTADO.md](docs/ESTADO.md)**: dice en qué etapa va el desarrollo, qué sigue y qué preguntas siguen abiertas.
2. Lee los documentos de `docs/` que toquen la tarea. Son la fuente de verdad:

| Archivo | Para qué |
|---|---|
| `docs/ESTADO.md` | Etapas, etapa actual, lo hecho, siguientes pasos. **Se actualiza en cada sesión.** |
| `docs/01-vision-y-alcance.md` | Qué es, usuarios, fases del proyecto, fuera de alcance |
| `docs/02-arquitectura.md` | Stack, reglas técnicas, estructura de carpetas, módulos del backend |
| `docs/03-modelo-de-datos.md` | Tablas y reglas de la base de datos |
| `docs/04-guia-ui-ux.md` | Guía de interfaz para adultos mayores, flujos de venta y cobro |
| `docs/05-integraciones.md` | Lector, impresión, escáner, WhatsApp Web, Mercado Pago, respaldos |
| `docs/06-despliegue-y-soporte.md` | Releases, actualizador, soporte remoto, carga inicial |
| `docs/07-decisiones-y-pendientes.md` | Bitácora de decisiones (D1, D2…), ideas reservadas, preguntas abiertas |
| `docs/que-hace-el-programa.md` | Recorrido por cada pestaña con capturas (para quien quiera conocer el programa) |
| `docs/puesta-en-marcha.md` | Lista para instalar el programa en la tienda (etapa 1.9) |
| `docs/mercado-pago.md` | Cómo conectar y probar la terminal Point de Mercado Pago (D50) |
| `docs/catalogo-de-prueba.md` | Productos de prueba (códigos y precios inventados) para probar sin catálogo real |
| `design-system/pos-abarrotes/` | `MASTER.md` y `tokens.css` del estilo Fluent 2 |

## Stack

- **Tauri 2** (programa de escritorio) + **Svelte 5** con TypeScript y Vite, **sin router** (D17).
- **Rust** para toda la lógica de negocio.
- **SQLite** con `rusqlite` (feature `bundled`) y migraciones con **`rusqlite_migration`** (D18), archivos en `src-tauri/migrations/`.

## Cómo correrlo

Requisitos (una vez): Rust, Node.js LTS y Git. **En Windows además hacen falta las Build Tools for Visual Studio con la carga de trabajo "Desarrollo para el escritorio con C++" (*Desktop development with C++*)**; sin ellas Rust falla con `linker 'link.exe' not found`. El README tiene la guía paso a paso.

En Linux (CI o nube) hacen falta: `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev`.

```bash
npm install
npm run tauri dev                                  # abre el programa en modo desarrollo
npm run check                                      # tipos de la interfaz (svelte-check)
npm run build                                      # compila la interfaz
cargo test --manifest-path src-tauri/Cargo.toml    # pruebas de Rust (base de datos y migraciones)
npm run tauri build                                # instalador de Windows
```

Antes de abrir un PR, `npm run check`, `npm run build` y `cargo test` deben pasar (es lo mismo que revisa la CI).

## Reglas

**Código e idioma**
- Código (nombres de variables, funciones, tablas, columnas) en **inglés**.
- Comentarios, documentos, mensajes de commit y textos de la interfaz en **español de México**.
- Textos de la interfaz sin jerga técnica; los botones dicen lo que hacen ("Cobrar $85.00", no "Aceptar").

**Producto**
- Estilo visual **Fluent 2** (D14): usa los tokens de `design-system/pos-abarrotes/tokens.css`. Segoe UI con respaldo Noto Sans, íconos Phosphor regular, radios 4/8 px, sombras mínimas. Fuentes e íconos empaquetados, nunca desde CDN (D16).
- **Sin usuarios, roles ni PIN** (D15). El programa abre directo en Vender; las acciones delicadas se protegen con confirmación.
- Nada de emojis en la interfaz.

**Técnicas** (detalle en `docs/02-arquitectura.md`)
- La lógica de negocio vive en **Rust**; el frontend solo muestra y captura.
- **Dinero en centavos (`i64`)**, cantidades en milésimas. Nunca flotantes para importes.
- Cerrar una venta es **una sola transacción** de SQLite.
- **Nada se borra físicamente** en ventas, pagos ni movimientos de inventario: se cancelan o se ajustan.
- Para cambiar la base de datos se agrega una **migración nueva** al final de la lista en `src-tauri/src/db/mod.rs`. Nunca se edita una migración ya publicada.
- Cada comando de Rust nuevo se declara en `build.rs` y se le da permiso solo a la ventana principal en `capabilities/` (D20).
- Módulos opcionales detrás de **feature flags** en `settings` (D10).

**Datos y decisiones**
- **No inventes datos del negocio** (precios, productos, horarios, cómo se hace el corte, etc.). Si hacen falta, pregunta y deja el valor en 0 o como pendiente.
- El repositorio es **público** (D19): sin secretos, sin datos reales de la tienda ni datos personales.
- Toda decisión nueva se registra en `docs/07-decisiones-y-pendientes.md` con número y fecha. Si reemplaza otra, se marca la anterior como reemplazada (no se borra) y se corrigen los demás documentos que la mencionen.
- Cambios visibles para el usuario se anotan en `CHANGELOG.md` en español sencillo.

## Al terminar cada sesión de trabajo

**Actualiza `docs/ESTADO.md`** en el mismo PR:
- Marca las casillas de lo que se terminó y cambia la etapa actual si avanzó.
- Agrega una línea en "Historial" con la fecha, el PR y qué se hizo.
- Reescribe "Siguientes pasos" para que la próxima sesión sepa por dónde seguir.
- Agrega o cierra preguntas abiertas.

Ese archivo es la forma en que el dueño del proyecto (y otras sesiones de Claude) se enteran de en qué va el desarrollo, así que debe reflejar el estado real del código en `main`.
