# Qué hace el programa

Recorrido por cada pestaña de **POS Abarrotes** con capturas de la versión 1.0.0. Las capturas usan los [productos de prueba](catalogo-de-prueba.md) y el mes de ventas inventadas del **modo de prueba**: ningún dato es de una tienda real, y los archivos de Impresiones son ejemplos hechos para estas capturas.

El programa abre directo en **Vender**, sin usuarios ni contraseñas. Arriba siempre están las mismas pestañas: Vender, Productos, Caja, Impresiones, WhatsApp, Reportes y Configuración. Todo funciona sin internet, menos WhatsApp, el cobro con la terminal de Mercado Pago, la copia de los respaldos a la nube y las actualizaciones.

## Vender

![Venta en curso](img/pantalla-vender.png)

- **Escanear o escribir.** El campo de arriba siempre está listo para el lector de código de barras. También se puede escribir el nombre (sin importar acentos) y elegirlo de la lista. Suena un "bip" al encontrarlo y otro sonido si el código no está registrado; en ese caso hay un botón para darlo de alta ahí mismo.
- **Cantidades.** Botones grandes de `−` y `+`, y "Quitar" con **Deshacer** por si fue un error.
- **Productos por kilo.** Al agregarlos se pregunta "¿Cuánto pesó?" con un teclado de kilos y atajos de 1/4, 1/2, 3/4 y 1 kg. El peso se corrige tocándolo.
- **Productos sin código** (copias, impresiones, escaneos o lo que se quiera) aparecen como botones abajo.
- **Si se va la luz** o se cierra el programa a media venta, la venta se recupera tal cual al volver a abrir.

### Cobrar en efectivo

| ¿Con cuánto te pagaron? | Cambio |
|---|---|
| ![Cobro en efectivo](img/cobro-efectivo.png) | ![Cambio](img/cambio.png) |

Primero se escribe con cuánto pagaron (teclado numérico, billetes de $20 a $500 o "Exacto") y luego el programa muestra el cambio en grande. "Terminar venta" guarda todo de una sola vez: la venta, el pago y lo que salió del inventario.

### Cobrar con tarjeta (Mercado Pago)

Si se conecta una terminal Point de Mercado Pago en Configuración, en Vender aparece el botón **Tarjeta**: manda el total a la terminal, el cliente paga ahí y la venta se cierra sola cuando sale aprobada. Si la tarjeta se rechaza o el cliente se arrepiente, se cancela el cobro y la venta sigue abierta. Sin internet, se cobra directo en la terminal y se marca como **Tarjeta (manual)**. Cómo conectarla: [mercado-pago.md](mercado-pago.md).

### Ventas de hoy

![Ventas de hoy](img/ventas-de-hoy.png)

Lista de las ventas del día con sus productos, con qué se pagó y el cambio. Una venta cobrada se puede **cancelar** (con confirmación y motivo) mientras no se haya hecho el corte: no se borra, queda marcada como cancelada y los productos regresan al inventario.

## Productos

![Lista de productos](img/productos.png)

- Lista con búsqueda por nombre o escaneando el código. Si el código no está registrado, se abre el alta con el código ya puesto.
- **Nuevo producto**: código, nombre, precio, costo (opcional), existencia, aviso cuando queden pocos, si se vende por pieza, por kilo o es un servicio, y su categoría.
- **Etiquetas**: grupos como "Refrescos" o "Coca-Cola" para ver en Reportes cuánto se vende de cada uno. Un producto puede llevar varias, y se ponen a muchos productos de una vez.
- Cambiar el precio o quitar un producto pide confirmación. Quitar no lo borra: deja de aparecer, pero sus ventas pasadas se quedan.
- **Inventario**: "Llegó mercancía" suma piezas; "Corregir existencia" pone lo que se contó y guarda la diferencia con su motivo. El filtro "Se están acabando" muestra lo que hay que pedir, y "Revisar inventario" lo que se vendió sin tener existencia registrada (la venta nunca se detiene por eso; en Vender solo sale una marca en el renglón).
- **Cargar desde Excel**: carga el catálogo completo desde un archivo de Excel o CSV. Primero muestra qué va a pasar (nuevos, los que ya estaban y renglones con problemas) sin guardar nada; al confirmar hace un respaldo y carga. Tiene "Descargar plantilla" con las columnas correctas.

![Nuevo producto](img/producto-nuevo.png)

## Caja

![Caja del día](img/caja.png)

- Cuánto **debe haber en la caja**: fondo + ventas en efectivo + dinero que se metió − dinero que se sacó. Lo cobrado con tarjeta va aparte.
- **Hacer corte de caja** una vez al día: se cuenta el dinero con un teclado numérico, el programa dice si cuadró, sobró o faltó, se puede dejar una nota y se confirma. Al cerrar hace un respaldo. Un corte hecho ya no se puede cambiar.
- Fondo de caja, "Meter dinero" y "Sacar dinero" son opcionales.
- Abajo salen los últimos cortes; los de cualquier fecha están en Reportes.

## Impresiones

![Impresiones](img/impresiones.png)

- Lo que se descarga en la pestaña **WhatsApp** (documentos y fotos) llega solo a la lista **Por imprimir**, con su miniatura y de qué chat vino. Los .zip de "Descargar todo" se abren solos.
- Fotos, PDF, Word y Excel (estos últimos con Word, Excel o LibreOffice instalados) se ven en grande con **Ver** y se imprimen con **Imprimir**, uno solo o varios elegidos.
- Al terminar de imprimir pregunta "¿Salieron bien las hojas?" y los pasa a **Ya impresos o quitados**. Para no llenar la computadora, esos archivos se borran solos a la semana, y cualquiera a los 15 días.

### Acomodar e imprimir

![Acomodar e imprimir](img/acomodar-e-imprimir.png)

- 1, 2, 4, 6 o 9 fotos por hoja, completas o llenando el espacio, a color o en blanco y negro (para todas o solo para la foto elegida).
- Mover cada foto antes o después, girarla o quitarla, y verla en grande para acercarla y escoger qué parte se corta.
- Se elige la impresora en una lista que dice si está lista, sin papel o no responde, y cuántas copias. Imprime directo, sin otra ventana; "Opciones avanzadas" abre la ventana de impresión de siempre.

### Escanear

![Escanear una credencial](img/escanear-credencial.png)

- **Hojas**: una a la vez, a color o en blanco y negro, con una barra de cuánto falta. Cada hoja se puede mover antes o después, girar o recortar, y al final **Guardar PDF** junta todas en un archivo que aparece en "Por imprimir".
- **Credencial (frente y vuelta)**: para la INE y otras credenciales. Se escanea el frente en la mitad de arriba del vidrio y la vuelta en la de abajo, y las dos caras quedan en una sola hoja, como en una copia. Si la vuelta quedó encima del frente, el programa avisa.
- Usa el mismo sistema de escáneres que la app Escáner de Windows, sin instalar nada. Solo en Windows.

## WhatsApp

WhatsApp Web dentro del mismo programa, en su propia pestaña (no hace falta abrir el navegador). La primera vez se escanea el código con el celular y después la sesión se queda. Tiene "Volver a cargar WhatsApp" por si se traba y una flechita a la derecha de las pestañas que oculta el renglón de arriba para darle más espacio. Los enlaces que mandan por WhatsApp se abren en el navegador.

## Reportes

![Reportes de ventas](img/reportes.png)

- Periodo: hoy, ayer, esta semana, este mes, mes pasado, últimos 30 días u otras fechas.
- **Ventas**: total vendido, número de ventas, promedio por venta y por día, efectivo y tarjeta, ventas canceladas, comparación con el periodo anterior y gráficas por día y por hora ("Ver como tabla" para leer los números exactos).
- **Productos**: lo que más se vende (por dinero o por cantidad), ventas por categoría y una **ganancia aproximada** con el costo de los productos que lo tienen.
- **Cortes de caja**: los cortes de cualquier fecha, cuántos cuadraron y en cuántos faltó o sobró.
- **Etiquetas**: cuánto dinero y cuántas piezas se vendieron de cada etiqueta y, al tocarla, de qué productos.
- **Descargar en Excel**: un archivo con resumen, ventas por día, cada venta, productos, etiquetas y cortes.

| Productos | Cortes de caja |
|---|---|
| ![Reportes de productos](img/reportes-productos.png) | ![Reportes de cortes](img/reportes-cortes.png) |

## Configuración

![Respaldos en Configuración](img/configuracion-respaldos.png)

- **Respaldos**: el programa guarda una copia de todo al abrir cada día (y cada media hora si sigue abierto), al hacer el corte y antes de cambios grandes. Guarda los últimos 30 días y uno de cada mes. Si se elige la carpeta de **Google Drive**, también se copian a la nube. **Restaurar** regresa todo a como estaba en un respaldo, con doble confirmación.
- **Actualizaciones**: al abrir, si hay versión nueva, se instala sola (nunca a media venta y siempre con respaldo antes). Con el programa abierto solo avisa, y está el botón "Buscar actualizaciones".
- **Mercado Pago**: cada computadora pone su propia credencial y elige su terminal; también se puede probar sin terminal.
- **Productos de prueba** y **Modo de prueba**: para practicar y ver los reportes con datos inventados, sin tocar los datos reales.

**Abrir al encender la computadora** es un interruptor: encendido, el programa se abre solo al entrar a Windows.

No hay contraseña ni PIN para entrar a Configuración: las acciones delicadas (restaurar, cambiar precios, cancelar ventas, corte de caja) piden confirmación.
