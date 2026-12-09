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
- Servicios precargados: Impresión B/N, Impresión color, Copia y Escaneo (precio por definir).
