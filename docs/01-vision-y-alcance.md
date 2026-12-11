# 01 · Visión y alcance

## Qué es

**POS Abarrotes** es un programa de escritorio para Windows que funciona como punto de venta e inventario de una tienda pequeña de abarrotes, papelería e impresiones. Además de vender, junta en un solo lugar las herramientas que hoy están dispersas: los archivos que llegan por WhatsApp para imprimir, el escáner, la impresora y la terminal de Mercado Pago.

## Por qué existe

El objetivo principal es **hacerle la vida más fácil al dueño** en la tienda. Problemas concretos que resuelve:

- Hoy no hay control de inventario ni de precios con código de barras.
- No hay reportes para saber qué se vende, cuánto se gana y cuándo hay más movimiento.
- Imprimir un archivo que mandan por WhatsApp es laborioso: descargar, buscar en Descargas, abrir, imprimir. Debe bastar con un clic.
- Las ventas con la terminal de Mercado Pago no quedan ligadas a lo que se vendió.

El valor más importante del proyecto es **poder personalizarlo**: que cuando surja un problema o una necesidad nueva, se pueda cambiar fácil y actualizar a distancia.

## Usuarios

| Usuario | Notas |
|---|---|
| Dueño | Usuario principal |
| Personal de la tienda | Adultos mayores |
| Desarrollador | Soporte técnico: acceso remoto, actualiza y configura |

Todos usan el mismo programa sin iniciar sesión ni roles (D15).

Todos los usuarios de la tienda son **adultos mayores**, así que la usabilidad es un requisito central, no un detalle (ver `04-guia-ui-ux.md`).

## El negocio

- Vende abarrotes básicos, papelería y servicio de impresiones (le mandan archivos y él los imprime).
- Cobra con efectivo y con una terminal **Mercado Pago Point Smart 2**.
- Equipo actual: una PC con Windows (i5-3470, 8 GB de RAM, SSD de 128 GB) conectada por cable al router, y una impresora multifuncional con escáner conectada por USB.
- Hardware por comprar para la fase 1: un lector de código de barras (recomendado: Zebra DS2208 en kit con base).

## Principios del producto

1. **Simple primero.** Pocas pantallas, flujos cortos, lo esencial bien hecho.
2. **Funciona sin internet** para todo lo esencial.
3. **Personalizable y extensible.** Módulos que se activan cuando se necesitan.
4. **Soporte a distancia.** Todo lo que se pueda configurar o actualizar debe poder hacerse de forma remota.
5. **No perder datos nunca.** Respaldos automáticos y ventas que no se borran.

## Alcance por fases

| Fase | Contenido | Estado |
|---|---|---|
| 0. Preparación | Inscribir la PC al programa de actualizaciones extendidas de Windows 10, instalar RustDesk con acceso sin supervisión, carpeta de respaldos sincronizada con Google Drive, comprar el lector | Pendiente |
| 0.5 Validación | Maqueta de la pantalla de venta probada con los usuarios reales. Prueba técnica: WhatsApp Web dentro de Tauri atrapando descargas | Pendiente |
| 1. POS básico | Productos, escaneo, venta, cobro en efectivo, corte de caja, acceso directo sin usuarios, actualizaciones y respaldos automáticos | Pendiente |
| 2. Impresiones | Pestaña de WhatsApp Web, bandeja "Por imprimir", vista previa, cobro de impresiones, escáner a PDF | Pendiente |
| 3. Mercado Pago | Envío del cobro a la Point Smart 2, cierre automático de la venta, conciliación | Pendiente. Se hace al final, después de la fase 4 (D41) |
| 4. Reportes | Ventas por periodo, productos más vendidos, márgenes, efectivo contra tarjeta | Hecho: resumen y gráficas por día y hora (D43), productos más vendidos, categorías y ganancia aproximada (D44), cortes de cualquier fecha y Descargar en Excel (D45) |
| 5. Módulos opcionales | Lo que salga de la plática con el dueño (ver ideas reservadas) | Sin definir |

## Ideas reservadas (contempladas en el diseño, no se construyen todavía)

Se dejan las bases en la arquitectura y la base de datos para poder agregarlas sin rehacer nada:

- **Venta a granel** (por peso) y báscula conectada.
- **Fiado** (cuentas por cobrar de clientes).
- **Recargas y pago de servicios.**
- **Impresora térmica de tickets** (ESC/POS) y **cajón de dinero**.
- **Pantalla táctil.**
- Proveedores, compras y control de caducidades.

## Fuera de alcance

- Versión web o en la nube del punto de venta.
- Varias cajas o sucursales sincronizadas.
- Facturación electrónica (CFDI), salvo que se pida explícitamente más adelante.
- Automatizar WhatsApp (bots, respuestas automáticas, librerías no oficiales).
