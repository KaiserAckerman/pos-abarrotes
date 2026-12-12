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
  - **PDF:** vista previa con pdf.js e impresión con el diálogo del navegador interno, una página por hoja (D37).
  - **Imágenes** (JPG/PNG): vista previa e impresión ajustada a la hoja, girando las acostadas (D37). Se eligen varios archivos y se imprimen juntos.
  - **.zip** de "Descargar todo" de WhatsApp: se abren solos y sus archivos quedan sueltos en la carpeta (D37).
  - **Acomodar e imprimir** (D38): 1, 2, 4, 6 o 9 por hoja, completas o llenando su espacio, mover, girar y quitar, con vista previa; todo sale en un solo envío a la impresora.
  - En Mac el navegador de WhatsApp se presenta como Safari 18 para que WhatsApp Web no pida "actualizar Safari"; en Windows WhatsApp lo ve como Microsoft Edge, que es el motor de WebView2 (D40).
  - Ajustes (D39): completas o llenar, y a color o blanco y negro (vista previa en gris), para todas o una sola foto; "Ver en grande" para cambiar el tamaño y arrastrar la foto dentro de su espacio.
  - Cada archivo de WhatsApp guarda el chat del que llegó (nombre y número si se ve), leído de la página al descargar (D38).
  - **Elegir impresora e imprimir directo** (D46): abajo de "Acomodar e imprimir" se elige la impresora en una lista con su estado según Windows (Lista, Sin papel, No responde…) y cuántas copias. "Imprimir" manda las hojas sin abrir el cuadro de impresión (WebView2 `Print`), en blanco y negro si todas las hojas lo son. "Opciones avanzadas" abre el cuadro de siempre (tamaño de papel, calidad, etc.). Se recuerda la última impresora elegida. En Mac solo hay cuadro.
  - **Word/Excel** (D47): se pasan a PDF con Word o Excel de la computadora (o LibreOffice si no hay Office) y se ven e imprimen como cualquier PDF. El PDF se guarda en `convertidos/` 15 días. Si no hay ninguno de esos programas, el programa lo dice y queda "Abrir".
- **Conteo de páginas** para ofrecer el botón "Agregar N impresiones a la venta", que agrega el servicio de impresión a la venta actual (liga `print_jobs` con `sale_items`).
- **Bandeja** (D41): "Por imprimir" y "Ya impresos o quitados". Al terminar de imprimir se pregunta "¿Salieron bien las hojas?" y, si sí, los archivos pasan a "Ya impresos". Cada archivo tiene Ver, Abrir e Imprimir en una sola fila; "Ya se imprimió" y "Quitar" (con "Deshacer") están en la barra que sale al elegir archivos (D47), y los de la otra lista tienen "Regresar a Por imprimir".
- **Limpieza automática** (D41): los archivos impresos o quitados se borran de la carpeta 7 días después de marcarlos, y cualquier archivo a los 15 días de llegar, porque el disco es de 128 GB. Por ahora no se configura. El renglón de `print_jobs` se queda.
- Fase futura (reservada): impresora térmica de tickets ESC/POS (crate `escpos`) y cajón de dinero conectado a ella.

## Escáner

- La multifuncional tiene escáner. El botón **"Escanear"** de Impresiones escanea una hoja a la vez (a color o en blanco y negro, 300 ppp, tamaño carta), con una barra de cuánto falta, deja ver las hojas, quitar alguna, cambiar su orden y abrirla en grande para girarla o recortarla (D48), y "Guardar PDF" las junta en un PDF en la carpeta de impresiones, que aparece en "Por imprimir" (D42).
- Cómo (D46): primero con el **sistema de escáneres de Windows** (`Windows.Devices.Scanners`, el mismo que usa la app Escáner de Windows) desde Rust: vidrio, color o grises, 300 ppp y JPEG si el escáner lo acepta, si no "Configuración automática"; PNG o BMP se pasan a JPEG. Se elige el escáner en una lista arriba de "Escanear" y se recuerda. Cada hoja se escanea en un proceso aparte (el programa con `--escanear`) para que Windows suelte el escáner al terminar; si falla se intenta hasta tres veces (al momento, a los 4 s con "Configuración automática" primero y a los 8 s), salvo errores de papel o tapa. Si Windows no encuentra escáner o falla por algo que no es del escáner, se intenta con el método anterior.
- Método anterior, de respaldo (D42): **WIA** (Windows Image Acquisition, viene con Windows) a través de PowerShell y el objeto COM `WIA.DeviceManager`, con el controlador del fabricante. No se instala nada más (NAPS2 pesa unos 47 MB y habría que instalarlo en la tienda). Las hojas son JPEG en `escaneo-en-curso/` dentro de la carpeta de datos, y el PDF se arma en Rust sin volver a comprimir (`scanner::pdf_from_jpegs`). Los errores de WIA (sin papel, ocupado, apagado) se explican en español.
- Con WIA usa el primer escáner que encuentra. Con algunas multifuncionales en red WIA marca el código 80004002; por eso el sistema de Windows va primero. Solo funciona en Windows.

## WhatsApp (opción A: WhatsApp Web embebido)

> **Primera parte hecha (D35, D36):** pestaña WhatsApp (segundo navegador `whatsapp` dentro de la ventana principal) sin permisos, solo dominios de WhatsApp (los demás enlaces van al navegador de la PC), descargas a `impresiones/` sin reemplazar archivos y aviso `print-file-arrived` a la interfaz, que las lista en la pestaña Impresiones. Todavía no se crea el `print_job` en la base. Falta confirmar en Windows los tres riesgos de abajo.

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
- El access token se guarda en el Administrador de credenciales de Windows (D50).
- **Así quedó programado (D50):** ver `docs/mercado-pago.md` para configurarlo y probarlo. Cada computadora tiene su propia cuenta y terminal. Mientras la terminal espera, la venta no se puede cambiar. Con la terminal virtual de Mercado Pago (`SBX0000001`) y credenciales de prueba se puede probar sin aparato.

## Respaldos

Hecho en la etapa 1.7 (D30), módulo `backup`.

- **Cuándo:** diario (al abrir el programa si no hay respaldo del día, y cada media hora mientras siga abierto por si cambia el día), al cerrar caja, antes de migrar, antes de cargar el catálogo desde Excel, antes de restaurar y cuando se toca "Hacer respaldo ahora".
- **Cómo:** `VACUUM INTO` hacia `backups/pos-<motivo>-AAAA-MM-DD-HHMMSS.db` (hora de la PC).
- **Dónde:** carpeta local `backups/` junto a la base y, si se eligió en Configuración, una copia en `<carpeta de Google Drive>\Respaldos POS`. Google Drive para escritorio la sube a la nube sin que el programa use OAuth ni internet. Configuración sugiere las carpetas de Google Drive ("Mi unidad" en cualquier letra) u OneDrive que encuentre.
- **Retención:** últimos 30 diarios y 30 de corte, más el último de cada mes (`settings.backup.keep_daily`); de los demás motivos, los últimos 10. Se aplica en las dos carpetas.
- **Configuración → Respaldos:** último respaldo, aviso si no hay carpeta en la nube o si no se encuentra, "Hacer respaldo ahora", "Elegir carpeta en la nube" y la lista de respaldos (de esta PC y de la nube) con "Restaurar" y confirmación doble.
- **Si la PC se descompone:** se instala el programa en otra PC, se elige la misma carpeta de Google Drive en Configuración y se restaura el respaldo más nuevo de la lista (aparece como "Solo en la nube").
