# 04 · Guía de interfaz (UI/UX)

**Quién usa el programa:** el dueño y el personal de la tienda. Todos son adultos mayores con poca experiencia en computadoras. **Todas las reglas de este documento son obligatorias** para cualquier pantalla nueva.

## Principios

1. **Una pantalla principal: Vender.** El programa abre ahí y siempre se puede volver con un botón grande "Volver a vender". Inventario, impresiones, reportes y configuración quedan a un clic, nunca anidados en submenús.
2. **Ver antes que recordar.** Todo lo que se puede hacer está visible como botón. Nada de clic derecho, doble clic, gestos, atajos obligatorios ni menús de hamburguesa.
3. **Escribir lo menos posible.** Escanear, tocar botones y usar un teclado numérico grande en pantalla para cantidades, precios y efectivo recibido.
4. **Un paso a la vez.** En los flujos de varios pasos (cobrar, dar de alta un producto) se muestra solo lo necesario en cada paso.
5. **Perdonar errores.** Confirmar antes de cancelar o borrar, permitir deshacer la última acción y no perder la venta en curso si se cambia de pantalla.
6. **Retroalimentación inmediata.** Cada acción tiene una respuesta visible y, cuando aplique, un sonido.

## Tamaños y colores (tokens de diseño)

- **Texto base:** mínimo 20 px. Etiquetas secundarias: mínimo 16 px. Nunca menos.
- **Total a cobrar:** 64 px o más, en negritas, siempre visible en la pantalla de venta.
- **Botones:** al menos 64 px de alto, con ícono SVG de Phosphor y texto (por ejemplo, ícono `printer` + "Imprimir"). Nunca emojis. Botones principales a todo lo ancho de su zona.
- **Separación** de al menos 12 px entre botones para no tocar el equivocado.
- **Contraste alto:** texto oscuro sobre fondo claro. Nada de gris claro sobre blanco.
- **Colores con significado fijo:**
  - Verde: acción principal o positiva (Cobrar, Guardar, Imprimir).
  - Rojo: cancelar o eliminar (siempre con confirmación).
  - Azul/neutro: navegación y acciones secundarias.
  - Amarillo/ámbar: avisos (stock bajo, sin internet).
- El color nunca es la única señal: siempre va acompañado de texto o ícono.
- Ventana en pantalla completa o maximizada, pensada para 1366×768 como mínimo.
- **Pantallas chicas (D55):** con menos de 740 px de alto disponibles (como en 1366×768) los tokens cambian solos a una versión compacta: texto base de 18 px, etiquetas de 15 px, botones de 48 px y total de 56 px. Es la única excepción a los mínimos de arriba. Por eso los tamaños se ponen siempre con tokens, y toda pantalla nueva se revisa también a **1366×690**.

## Textos

- Español de México, frases cortas y **de tú** en todo el programa ("Toca", "Escribe", "Revisa"; D52).
- **Sin jerga técnica.** "Este producto no está registrado. ¿Quieres agregarlo?" y no "Error: SKU not found".
- Los botones dicen lo que hacen: "Cobrar $85.00", no "Aceptar".
- Los errores dicen qué pasó y qué hacer: "No hay internet. Puedes cobrar con tarjeta directamente en la terminal y marcarlo aquí como 'Tarjeta (manual)'".

## Sonidos

- "Bip" corto al escanear un producto correctamente.
- Sonido distinto (más grave) si el código no existe.
- Sonido de confirmación al completar una venta.
- Volumen configurable desde Configuración.

## Pantalla de venta (referencia)

- **Izquierda / centro:** lista de productos de la venta actual, con letra grande y botones **+ / −** y **quitar** en cada renglón.
- **Derecha:** total enorme y, debajo, botones grandes **Efectivo** y **Tarjeta**, más **Cancelar venta** (rojo, con confirmación).
- **Abajo o en una franja:** botones rápidos de productos sin código (dulces, pan, impresiones) agrupados por categoría con color.
- **Arriba:** usuario actual y botones de navegación (Vender · Productos · Impresiones · Reportes · Configuración), más un indicador de internet.
- El campo de escaneo está **siempre activo** mientras la pantalla de venta está abierta. El usuario no tiene que hacer clic en ningún campo para escanear.

## Flujo de cobro en efectivo

1. Botón **Efectivo** → diálogo "¿Con cuánto te pagaron?" con teclado numérico en pantalla y atajos de billetes ($20, $50, $100, $200, $500) y "Exacto". Tocar un billete pone esa cantidad (no la suma). Si no alcanza, dice en rojo "Falta $X" y "Ver cambio" queda apagado.
2. **Ver cambio** → "Entrega de cambio" en grande (96 px), con lo recibido y el total abajo. "Corregir" regresa al paso 1.
3. Botón **Terminar venta** → sonido de confirmación → aviso grande "Venta terminada" un momento → la pantalla queda lista para la siguiente venta, y el cambio de la venta anterior se queda a la vista en el panel derecho hasta escanear el siguiente producto.

Mientras el diálogo está abierto, el lector no agrega productos y el teclado de la PC no captura dinero (para que un escaneo accidental no cobre). Escape cierra el diálogo.

**Cancelar venta** (rojo) pide confirmar: "¿Seguro que quieres cancelar esta venta de $X? Se quitarán todos los productos."

**Productos por kilo (D34):** al agregarlos se abre "¿Cuánto pesó?" con el nombre y el precio por kilo, el peso en grande ("0.750 kg"), atajos **1/4 kg · 1/2 kg · 3/4 kg · 1 kg** y teclado numérico; el botón dice lo que hace ("Poner 0.750 kg"). En el ticket el renglón dice "$120.00 el kilo" y, en lugar de `− / +`, un botón con la báscula y el peso que vuelve a abrir el diálogo. Cuenta como un artículo.

**Venta a medias:** si se fue la luz o se cerró el programa con productos en la venta, al abrir aparecen como estaban, con un aviso azul "Se recuperó la venta que había quedado a medias" (D24).

## Pantalla Productos

- Arriba: campo "Escanea un producto o escribe su nombre" y botón verde **Nuevo producto**. Abajo, la lista con nombre, categoría, código, precio, existencia y botón **Editar** en cada renglón. Los productos con precio en $0 dicen "Sin precio" en ámbar, igual que los que llegaron a su mínimo.
- **Alta rápida:** escanear un código en esta pantalla abre su edición; si no está registrado, abre "Nuevo producto" con el código ya puesto. En Vender, el aviso de código no registrado tiene el botón **Dar de alta**, que lleva aquí con el código puesto y, al guardar, ofrece **Regresar a Vender**.
- El formulario muestra todo en una sola pantalla: código, nombre, precio, costo (opcional), cómo se vende (pieza, kilo o servicio), categoría (botones con su color, nada de listas desplegables), existencia inicial (solo al dar de alta), mínimo para avisar y "Mostrar como botón rápido en Vender". En el campo de código, el Enter del lector pasa al nombre en lugar de guardar.
- **Cambiar el precio** pide confirmar con el precio de antes y el nuevo ("Sí, cambiar a $25.00"). **Quitar producto** pide confirmar y aclara que las ventas pasadas no cambian (D26).
- **Botones rápidos en Vender:** franja "Productos sin código" abajo de la venta, con el nombre, el precio y la franja de color de la categoría. Tocar uno lo agrega a la venta.
- **Inventario (D27):** al editar un producto, junto a la existencia están **Llegó mercancía** ("¿Cuántos llegaron?", suma) y **Corregir existencia** ("¿Cuántos hay de verdad?" y el motivo con botones: "Conté y no cuadraba", "Se echó a perder o caducó", "Se rompió o se perdió", "Otro motivo"). El diálogo muestra el antes y el después, y el botón dice lo que hace ("Sumar 24 piezas", "Sí, dejar en 20 piezas"). Abajo, "Movimientos recientes" con fecha, qué fue (venta, venta cancelada, llegó mercancía, corrección y su motivo) y la cantidad.
- **Revisar inventario (D54):** en Vender, el renglón que lleva más de lo registrado muestra una marca ámbar "Revisar inventario" junto al precio; no abre ventanas, no suena y no detiene la venta. En Productos, el botón "Revisar inventario (N)" (solo si hay) filtra los que quedaron abajo de cero y dice qué hacer.
- **Etiquetas (D56):** botón **Etiquetas** arriba de la lista. Se crea una y se pasa directo a elegir sus productos: buscar, "Marcar los N que salen" y "Guardar cambios". Si el nombre ya existe o se parece a otro, un aviso ámbar ofrece "Usar Coca-Cola". En el formulario de producto son botones que se tocan, igual que la categoría, y "Nueva etiqueta".
- **Se están acabando:** si algún producto llegó a su mínimo, arriba de la lista aparece el botón ámbar **Se están acabando (N)**, que deja solo esos productos; **Ver todos los productos** regresa a la lista completa.

## Ventas de hoy (cancelar una venta cobrada)

- En Vender, arriba del total, el botón **Ventas de hoy** abre la lista de ventas de la caja del día (folio, hora, artículos y total; las canceladas dicen "Cancelada" y su total va tachado). Al tocar una se ven sus productos, el pago y el cambio.
- **Cancelar esta venta** pide confirmar con el folio y el total, y el motivo con botones ("Me equivoqué al cobrar", "El cliente regresó los productos", "Otro motivo"). Al cancelar avisa que los productos regresaron al inventario y cuánto hay que devolver si aplica. Nada se borra (D27).
- Mientras está abierta esta pantalla, el lector no agrega nada a la venta en curso. **Regresar a Vender** (o Esc) vuelve a la venta tal como estaba.

## Pantalla Caja (corte de caja)

- Pestaña **Caja** (D28). Arriba dice desde cuándo está abierta la caja y la cuenta de lo que **debe haber**: fondo de caja (con botón **Cambiar**), ventas en efectivo, dinero que se metió y dinero que se sacó; abajo, en grande, **Debe haber en la caja**. Las ventas canceladas no cuentan y se dice cuántas hay.
- A la derecha, el botón verde grande **Hacer corte de caja** y los botones **Meter dinero** y **Sacar dinero** (cantidad con el teclado numérico y "¿Para qué?" opcional con botones de sugerencia o una nota). Lo que se metió o sacó se lista abajo con su hora y **Cancelar** (con confirmación; queda tachado, no se borra).
- **Fondo de caja:** teclado numérico y un botón que alterna entre "Solo para hoy" y "Usar este fondo todos los días". Si no se deja fondo, se queda en $0.00.
- **Corte:** 1) se ve la cuenta de lo que debe haber y "Cuenta el efectivo de la caja. ¿Cuánto hay?" con el teclado numérico; 2) **Ver diferencia** muestra lo que debía haber, lo contado y, en grande, "La caja cuadra" (verde), "Sobran $X" (azul) o "Faltan $X" (rojo), con una nota opcional; 3) **Hacer corte** pide confirmar y aclara que después ya no se pueden cancelar las ventas de esa caja; 4) "Corte hecho" con el resumen y el aviso de que se guardó el respaldo.
- Si hay una venta en curso en Vender, el corte no se hace y se pide terminarla o cancelarla primero.
- Abajo, **Cortes anteriores** (los últimos 10): día, ventas, lo que debía haber, lo que se contó y si cuadró, sobró o faltó.

## Acceso

- El programa abre directo en la pantalla **Vender**. No hay selección de usuario ni PIN, tampoco para Configuración (D15, D52).
- No hay roles: todos pueden usar todas las pantallas.
- Las acciones delicadas (cancelar una venta cerrada, cambiar precios, ajustar inventario, restaurar un respaldo, corte de caja) se protegen con **confirmación**, no con permisos. Restaurar respaldo pide confirmar dos veces.

## Validación con los usuarios

Antes de construir una pantalla importante, se prueba con una maqueta frente a los usuarios reales: se les pide hacer una tarea ("vende dos refrescos y cobra con $100") sin ayudarles, y se anota dónde dudan. Lo que confunda se rediseña.

## Estilo visual (Dirección A · Fluent 2)

Elegido el 2026-12-08 con los usuarios. Detalle completo en `design-system/pos-abarrotes/MASTER.md` y valores en `design-system/pos-abarrotes/tokens.css` (fuente de verdad para el CSS de la app).

- **Idea:** que el programa se sienta parte de Windows. Superficies claras y planas, jerarquía tranquila y un solo botón con relleno de color por zona.
- **Colores:** fondo #F3F3F3 · superficie #FFFFFF · texto #1B1B1B · texto secundario #5C5C5C · borde #D1D1D1 · verde acción #0F7B0F · rojo cancelar #C42B1C · azul navegación #0F6CBD · ámbar aviso #FFF4CE con texto #5C3D00.
- **Fuente:** Segoe UI (viene con Windows). Respaldo: Noto Sans (SIL OFL), empaquetada como woff2. Pesos 400 y 600. Números tabulares.
- **Íconos:** Phosphor, peso regular, SVG incluidos en la app (licencia MIT), de 28 px y siempre con texto.
- **Radios:** 4 px en controles y 8 px en tarjetas y diálogos.
- **Sombras:** solo dos, muy ligeras (`--shadow-card` y `--shadow-dialog`). Sin blur, acrílico, mica ni gradientes.
- **Movimiento:** sin animaciones decorativas.
- **Componentes clave:** pestañas arriba con subrayado azul; botón primario verde relleno; botones estándar blancos con borde; peligro en texto rojo (relleno rojo solo al confirmar); stepper − cantidad + en un solo control; InfoBar ámbar para avisos.
- **No usar:** emojis, Inter, Atkinson Hyperlegible, botones saturados del mismo peso, cajas idénticas sin jerarquía, caja negra para el total, textos unidos con " · ", fuentes o íconos cargados desde internet.
