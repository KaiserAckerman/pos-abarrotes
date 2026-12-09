# 05 · Integraciones y hardware

## Lector de código de barras

- **Modelo recomendado:** Zebra DS2208 en kit con base (SKU terminado en `SR6U2100SGW`). Lee en 2D, en cualquier ángulo y en pantallas de celular, y con la base funciona en modo manos libres.
- Funciona como **teclado USB (HID)**: "escribe" el código y manda Enter. No requiere drivers.
- **Implementación:**
  - En la pantalla de venta hay un listener global de teclado. No depende de que un campo tenga el foco.
  - Se distingue al lector de una persona tecleando por la velocidad: caracteres con menos de ~30 ms entre sí y terminados en Enter.
  - Código encontrado → se agrega a la venta con un bip. Si el producto ya está en la venta, se suma una unidad.
  - Código no encontrado → sonido de error y modal "¿Agregar producto nuevo?" con el código ya llenado.
- **Alta rápida opcional con internet:** consultar Open Food Facts para sugerir el nombre del producto. Si no hay internet o no lo encuentra, se captura a mano.

## Impresión

- La multifuncional está conectada por **USB** y ya tiene su driver de Windows.
- **Carpeta de impresiones:** `%APPDATA%\<app>\impresiones\`. Ahí caen los archivos de WhatsApp y los escaneos.
- Formatos:
  - **PDF:** vista previa e impresión directa. Opciones: SumatraPDF por línea de comandos (`-print-to "<impresora>" -silent`) o renderizar con pdfium. Decisión pendiente.
  - **Imágenes** (JPG/PNG): vista previa e impresión ajustada a la hoja.
  - **Word/Excel:** requieren Office o LibreOffice instalado para convertir o imprimir. Si no hay, el programa avisa y ofrece abrirlo con la aplicación predeterminada.
- **Conteo de páginas** para ofrecer el botón "Agregar N impresiones a la venta", que agrega el servicio de impresión a la venta actual (liga `print_jobs` con `sale_items`).
- **Limpieza automática** de archivos con más de 15 días (configurable), porque el disco es de 128 GB.
- Fase futura (reservada): impresora térmica de tickets ESC/POS (crate `escpos`) y cajón de dinero conectado a ella.

## Escáner

- La multifuncional tiene escáner. El botón **"Escanear"** genera un PDF en la carpeta de impresiones y lo agrega a la bandeja.
- Opciones técnicas: WIA (Windows Image Acquisition) desde Rust con el crate `windows`, o NAPS2 (open source) por línea de comandos. Decisión pendiente.

## WhatsApp (opción A: WhatsApp Web embebido)

**Objetivo:** que el dueño vea los mensajes en una pestaña del programa y que, al tocar un archivo, este aparezca listo para imprimir. El volumen es bajo, así que **no se automatiza nada**: ni bots ni respuestas automáticas.

- Se abre `https://web.whatsapp.com` en un webview de Tauri (ventana o pestaña propia).
- Ese webview **no tiene acceso al IPC de Tauri** (capabilities solo para la ventana principal).
- Se usa el manejador de descargas del webview para guardar los archivos en la carpeta de impresiones y crear un `print_job` con `source = whatsapp`.
- La sesión de WhatsApp Web se vincula una vez escaneando el QR con el celular del dueño y persiste en el perfil del webview.
- **Riesgos a validar en la prueba de concepto (fase 0.5):**
  - Que WhatsApp Web acepte el WebView2 (es Chromium; si hace falta, ajustar el user agent).
  - Que el manejador de descargas de Tauri capture los archivos correctamente.
  - Que la sesión persista entre reinicios.
- **Descartado:** librerías no oficiales (Baileys, whatsapp-web.js) por riesgo de bloqueo del número. API oficial (Cloud API) por complejidad y por necesitar un servidor público.
- **Plan B** si el embebido falla: vigilar la carpeta de descargas de WhatsApp Desktop y mostrar los archivos nuevos en la bandeja.

## Mercado Pago Point Smart 2

- La Point Smart 2 es compatible con la integración para puntos de venta mediante la **API de Orders** de Mercado Pago.
- Documentación: https://www.mercadopago.com.mx/developers/es/docs/mp-point/overview
- **Flujo:**
  1. El usuario toca **Tarjeta** → el backend crea una orden `POST /v1/orders` con `type: point`, el `terminal_id`, el monto, un `external_reference` ligado a la venta y un encabezado `X-Idempotency-Key` único.
  2. La terminal carga la orden automáticamente y el cliente paga.
  3. El backend **consulta el estado de la orden cada ~2 segundos** (no se usan webhooks porque no hay servidor público), con un tiempo límite.
  4. Aprobada → se registra el pago `card_mp` y se cierra la venta. Rechazada o expirada → se avisa en pantalla y se permite reintentar o cambiar de método.
  5. Botón para **cancelar** la orden desde el POS si el cliente se arrepiente.
- **Configuración previa:** crear una aplicación en "Tus integraciones" con la cuenta del dueño, obtener credenciales (de prueba y de producción) y poner la terminal en modo integrado (PDV). Esto se hace con él presente.
- **Sin internet:** se cobra directo en la terminal y se registra como `card_manual`. Hay que confirmar si en modo integrado la terminal permite cobrar a mano.
- El access token se guarda en el Administrador de credenciales de Windows.

## Respaldos

- **Cuándo:** diario (al abrir el programa, si no hay respaldo del día), al cerrar caja y antes de cada actualización o migración. Ya están el de antes de migrar (1.0) y el de al cerrar caja (1.5, `backups/pos-corte-*.db`); falta el diario, la copia a la carpeta sincronizada y la retención.
- **Cómo:** `VACUUM INTO` o la API de backup de SQLite hacia un archivo con fecha.
- **Dónde:** carpeta local de respaldos y una carpeta sincronizada por Google Drive para escritorio, así la copia sube a la nube sin programar OAuth.
- **Retención:** últimos 30 diarios más uno mensual (configurable).
- Botón en Configuración: "Hacer respaldo ahora" y "Restaurar respaldo" (con confirmación doble).
