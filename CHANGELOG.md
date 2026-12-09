# Cambios

Notas de cada versión en español sencillo.

## 0.1.0 (sin publicar)

- Proyecto base: ventana del programa con pestañas Vender, Productos y Configuración.
- Base de datos local creada automáticamente, con respaldo antes de cada actualización de su estructura.
- Búsqueda de productos por código de barras (primer paso de la pantalla de venta).
- Pantalla Vender: se arma la venta escaneando el código (o tecleándolo y dando Enter) o escribiendo el nombre del producto y tocándolo en la lista. Cada producto tiene botones − y + para la cantidad y "Quitar", que se puede deshacer. El total se ve en grande y se actualiza solo.
- Si un código no está registrado, aparece un aviso amarillo y la venta no cambia.
- La venta en curso no se pierde al cambiar de pestaña.
- Configuración: botones para cargar y quitar 32 productos de prueba (precios inventados) para practicar sin el catálogo real.
- Cobro en efectivo: botón Efectivo con teclado numérico grande, atajos de billetes ($20 a $500) y "Exacto". Si no alcanza, avisa cuánto falta. Luego muestra el cambio en grande y "Terminar venta" guarda la venta.
- Al terminar una venta suena una confirmación, aparece "Venta terminada" y el cambio se queda a la vista hasta la siguiente venta.
- Botón "Cancelar venta", que pide confirmar antes de quitar todo.
- Si se va la luz o se cierra el programa a media venta, al volver a abrirlo los productos aparecen como estaban.
- Sonidos: bip al escanear, sonido grave si el código no está registrado y sonido de venta terminada.
- Configuración muestra la caja del día: cuántas ventas van y cuánto se ha cobrado. El corte de caja llega en una versión próxima.
- Servicios precargados: Impresión B/N, Impresión color, Copia y Escaneo (precio por definir).
