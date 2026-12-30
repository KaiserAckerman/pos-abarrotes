# Cambios

Notas de cada versión en español sencillo.

## 1.2.0 (2026-12-30)

- Productos: botón **Etiquetas** para armar grupos como "Refrescos", "Coca-Cola" o "Sabritas". Se crean una vez y luego solo se eligen; un producto puede llevar varias. Si se escribe una que ya existe o muy parecida, el programa ofrece usar esa.
- Etiquetas, **Elegir productos**: se busca, por ejemplo, "coca", se marcan todos los que salen y se guardan de una vez. También se pueden escanear uno tras otro. Al editar un producto se tocan las que lleva.
- Reportes: pestaña **Etiquetas** con el dinero y las piezas que se vendieron de cada una y, al tocarla, qué productos fueron. También cuentan las ventas de antes de poner la etiqueta. "Descargar en Excel" trae una hoja de etiquetas.

## 1.1.1 (2026-12-29)

- **Pantallas chicas:** en computadoras con pantalla de 1366 × 768 el programa se acomoda solo. Letras, botones y márgenes un poco más chicos para que quepan más productos en la venta, se vean completos los botones rápidos y los cuadros como "Sacar dinero" quepan sin bajar. En pantallas más grandes todo sigue igual y no hay nada que encender.

## 1.1.0 (2026-12-28)

- Configuración: interruptor **Abrir al encender la computadora**. Encendido, el programa se abre solo al entrar a Windows. Empieza apagado y se elige en cada computadora.
- Vender: si se vende más de lo que hay registrado de un producto, su renglón dice **Revisar inventario**. Solo avisa: la venta sigue y se cobra igual. No sale en productos a los que nunca se les ha puesto existencia.
- Productos: botón **Revisar inventario** con los productos que quedaron abajo de cero, para contarlos y tocar "Corregir existencia".
- Si el programa ya está abierto y se vuelve a abrir, se muestra la ventana que ya estaba en lugar de abrir otra.

## 1.0.1 (2026-12-12)

- WhatsApp: el aviso de arriba ahora se oculta con la flechita que sale a la derecha de las pestañas (solo en WhatsApp). Se quita todo ese renglón y WhatsApp usa el espacio; la misma flechita lo regresa. El programa se acuerda de la elección. Ya no está el botón "Ocultar aviso".
- WhatsApp en Mac: ya no sale corrido hacia arriba encima del aviso ni cortado abajo.

## 1.0.0 (2026-12-12)

Primera versión completa: vender y cobrar, productos e inventario, corte de caja, impresiones y escáner, reportes, respaldos y actualizaciones. Lo nuevo desde la 0.4.0:

- WhatsApp: el aviso de arriba se puede **ocultar** con el botón "Ocultar aviso" para que WhatsApp tenga más espacio. "Mostrar aviso" lo regresa. El programa se acuerda de la elección.
- Escanear: opción **Credencial (frente y vuelta)** para la INE y otras credenciales. Se escanea el frente en la mitad de arriba del vidrio y luego la vuelta en la mitad de abajo, y las dos caras quedan en la misma hoja, como en una copia. Si la vuelta quedó encima del frente o no se ve, el programa avisa y deja volver a escanearla.
- **Cobro con tarjeta (Mercado Pago).** En Vender hay un botón **Tarjeta**: manda el total a la terminal, el cliente paga ahí y la venta se cierra sola cuando sale aprobado. Si la tarjeta se rechaza o el cliente se arrepiente, se puede cancelar desde el programa y la venta sigue abierta. Sin internet, se cobra directo en la terminal y se marca como **Tarjeta (manual)**.
- Configuración, **Mercado Pago**: cada computadora pone su propia credencial de Mercado Pago y elige su terminal. También se puede probar sin terminal.
- Caja, corte y Reportes muestran aparte lo que se cobró con tarjeta (no entra en el efectivo que debe haber en la caja). En "Ventas de hoy" se ve con qué tarjeta se pagó.
- Escanear: al ver una hoja en grande, "Girar a la izquierda" y "Girar a la derecha" giran la hoja al instante (antes tardaba unos segundos).
- Impresiones, Caja, Reportes y Configuración son un poco más anchas, y el botón "Regresar a Por imprimir" cabe en una sola línea.
- Escanear: arreglado el error 80000019. El programa daba la hoja por fallada antes de que el escáner terminara, y entonces el escáner se quedaba ocupado.
- Impresiones: los documentos de Word y Excel se preparan solos en cuanto llegan (dice "Preparando para imprimir…" y luego sale la miniatura de la primera hoja), así que al tocar "Imprimir" ya no hay que esperar.
- Escanear: mientras escanea, una barra dice cuánto falta (calculado con lo que tardaron las hojas anteriores). Si la multifuncional no está lista para la siguiente hoja, el programa lo vuelve a intentar solo un par de veces.
- Escanear: cada hoja tiene **Antes** y **Después** para cambiar su orden en el PDF, y se puede ver en grande para **girarla** o **recortarla**.
- Impresiones: el botón "Imprimir" de cada archivo ahora es verde.
- Escanear: el escáner ya no se queda "ocupado" después de la primera hoja (antes había que cerrar el programa para volver a escanear, también con la app Escáner de Windows). Si de verdad está ocupado, el programa espera un momento y lo intenta otra vez.
- Impresiones: los documentos de **Word** y **Excel** ya se pueden ver, elegir e imprimir como los PDF (hace falta tener Word, Excel o LibreOffice en la computadora; la primera vez tardan unos segundos en prepararse).
- Impresiones: cada archivo tiene una sola fila de botones: **Ver**, **Abrir** e **Imprimir** (imprime solo ese archivo sin tener que elegirlo). "Ya se imprimió" y "Quitar" están en la barra de abajo al elegir archivos.
- Escanear: ahora usa el mismo sistema que la app Escáner de Windows, así que funciona con las multifuncionales en red que antes marcaban el código 80004002. Arriba se elige el escáner, y el programa recuerda cuál se usó.
- Imprimir: el botón **Imprimir** de "Acomodar e imprimir" ya imprime directo, sin abrir otra ventana. Abajo se elige la impresora en una lista que dice si está lista, sin papel o no responde, y cuántas copias. Si todas las hojas van en blanco y negro, se imprime en blanco y negro solo. El enlace **Opciones avanzadas** abre la ventana de impresión de siempre.
- Reportes: pestaña **Cortes de caja**. Muestra los cortes de cualquier fecha (en Caja solo salen los últimos 10), cuántos cuadraron y en cuántos faltó o sobró dinero. Tocando un corte se ven sus cuentas: fondo, efectivo de las ventas, dinero que se metió o se sacó.
- Escanear: funciona con más multifuncionales. Si el escáner no acepta el tamaño o el formato que pide el programa, lo vuelve a intentar de forma más sencilla, y usa el vidrio aunque la multifuncional tenga alimentador de hojas. Si aun así falla, el aviso muestra un código para soporte.
- Reportes: botón **Descargar en Excel**. Guarda en Descargas un archivo de Excel del periodo con hojas de resumen, ventas por día, cada venta, productos y cortes, y lo abre.

## 0.4.0 (2026-12-11)

- Impresiones: dos listas, **Por imprimir** y **Ya impresos o quitados**. Al terminar de imprimir, el programa pregunta "¿Salieron bien las hojas?" y, si sí, los archivos pasan a "Ya impresos".
- Impresiones: cada archivo tiene "Ya se imprimió" y "Quitar" (con "Deshacer"). Los de "Ya impresos o quitados" se pueden regresar a "Por imprimir". También se pueden quitar varios elegidos a la vez.
- Impresiones: botón **Escanear**. Escanea una hoja a la vez (a color o en blanco y negro), deja ver y quitar hojas, y "Guardar PDF" junta todas en un PDF que aparece en "Por imprimir". Solo en Windows.
- Pestaña nueva **Reportes**: eliges el periodo (hoy, ayer, esta semana, este mes, mes pasado, últimos 30 días u otras fechas) y dice cuánto se vendió, cuántas ventas hubo, el promedio por venta y por día, cuánto fue en efectivo y cuántas ventas se cancelaron. También dice si se vendió más o menos que antes, y trae gráficas de ventas por día y por hora (con "Ver como tabla" para leer los números exactos).
- Reportes: pestaña **Productos**. Dice qué se vende más (por dinero o por cantidad), en cuántas ventas salió cada producto, cuánto se vendió de cada categoría y una **ganancia aproximada** con el costo de los productos que lo tienen capturado.
- Configuración: **Modo de prueba**. El programa cambia a una copia con un mes de ventas inventadas para ver los reportes y practicar, con una barra amarilla arriba que lo avisa. Los datos reales no se tocan, y con "Salir del modo de prueba" todo vuelve a como estaba.
- Impresiones: para no llenar la computadora, los archivos impresos o quitados se borran solos una semana después, y cualquier archivo a los 15 días de haber llegado.

## 0.3.1 (2026-12-10)

- Mac: WhatsApp ya no pide "actualizar Safari"; la pestaña WhatsApp abre normal.
- Si se instala una versión más vieja del programa encima de una más nueva, ya no se queda sin abrir: busca la versión más reciente y se instala sola (si hay internet).

## 0.3.0 (2026-12-10)

- Pestaña nueva **WhatsApp**, dentro del mismo programa (sin ventana aparte). La primera vez se escanea el código con el celular y después ya no lo vuelve a pedir. Tiene un botón "Volver a cargar WhatsApp" por si se traba.
- Pestaña **Impresiones**: lo que se descarga en WhatsApp (documentos y fotos) llega solo a la lista "Archivos que llegaron", con botón "Abrir" para verlo e imprimirlo con el programa de la computadora. La pestaña avisa cuántos archivos nuevos llegaron.
- Impresiones y WhatsApp siempre están; no hay que encenderlos.
- Impresiones: cada archivo muestra su miniatura (fotos y primera hoja de los PDF, con cuántas hojas tiene) y "Ver" lo abre en grande.
- Impresiones: se pueden elegir varios archivos (o "Elegir los de hoy") e imprimirlos juntos con "Imprimir". Cada foto u hoja sale ajustada a la hoja, y las fotos acostadas se giran solas. Se abre la ventana de impresión para elegir impresora, copias y color.
- WhatsApp: "Descargar todo" en un grupo de fotos manda un .zip; ahora el programa lo abre solo y las fotos aparecen sueltas en Impresiones.
- Impresiones: cada archivo que llega de WhatsApp dice de qué chat vino (el nombre del contacto o grupo, y el número cuando WhatsApp lo deja ver).
- Impresiones: "Imprimir" abre **Acomodar e imprimir**: cuántas fotos van por hoja (1, 2, 4, 6 o 9), si se ven completas o llenan su espacio, y tocando una foto se puede mover antes o después, girar o quitar. Se ven las hojas antes de imprimir y todo sale de una vez, aunque sean varios documentos.
- Acomodar e imprimir: "Completas" o "Llenar el espacio" cambia todas las fotos, o solo la que tocaste si hay una elegida.
- Acomodar e imprimir: nuevo "Impresión: A color o Blanco y negro", también para todas o para una sola foto. En blanco y negro la vista previa se ve en gris, cada hoja dice si va a color o en blanco y negro, y abajo se cuentan las hojas de cada una.
- Acomodar e imprimir: cada hoja tiene un botón para verla en grande. Ahí se puede hacer la foto más grande o más chica, arrastrarla con el mouse para escoger qué parte se corta, centrarla y girarla.
- Los enlaces que mandan por WhatsApp se abren en el navegador, no dentro del programa.

## 0.2.0 (2026-12-10)

- Productos por kilo: al agregarlos a la venta se pregunta "¿Cuánto pesó?" con teclado numérico y atajos de 1/4, 1/2, 3/4 y 1 kg. En la venta se ve el peso y se puede corregir tocándolo.
- Productos → Cargar desde Excel: botón "Descargar plantilla", que guarda en Descargas un archivo con las columnas listas para llenar.
- Si el programa no puede abrir sus datos, ya no se cierra sin avisar: explica que no se borró nada y qué hacer.

## 0.1.2 (2026-12-10)

- Después de actualizarse, el programa avisa arriba "Se actualizó el programa a la versión…" para saber que todo salió bien.

## 0.1.1 (2026-12-10)

- Instalador para Mac (`.dmg`), para probar y mostrar el programa.
- Mejoras internas en la forma de publicar versiones nuevas.

## 0.1.0 (2026-12-10)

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
- Configuración muestra la caja del día: cuántas ventas van y cuánto se ha cobrado.
- Servicios precargados: Impresión B/N, Impresión color, Copia y Escaneo (precio por definir).
- Pantalla Productos: lista de todos los productos con búsqueda por nombre o código, botón "Nuevo producto" y "Editar" en cada uno. Se captura código, nombre, precio, costo, si se vende por pieza, por kilo o es servicio, categoría, existencia inicial y cuándo avisar que se está acabando.
- Alta rápida: al escanear en Productos un código que no está registrado, se abre el alta con el código ya puesto. En Vender, el aviso de código no registrado tiene el botón "Dar de alta".
- Cambiar el precio de un producto pide confirmar, mostrando el precio de antes y el nuevo. Las ventas pasadas no cambian.
- "Quitar producto" pide confirmar; el producto deja de aparecer, pero las ventas pasadas lo siguen mostrando.
- Botones rápidos en Vender para productos sin código (por ejemplo copias o dulces sueltos). Se eligen en Productos con "Mostrar como botón rápido en Vender".
- Inventario: al editar un producto aparecen los botones "Llegó mercancía" (para sumar lo que llegó) y "Corregir existencia" (para dejarla en lo que se contó, eligiendo el motivo). Antes de guardar se ve cuánto había y cuánto quedará.
- El formulario de producto muestra los movimientos recientes: ventas, ventas canceladas, mercancía que llegó y correcciones.
- En Productos, el botón "Se están acabando" muestra solo los productos que llegaron al mínimo que se puso para avisar.
- En Vender, el botón "Ventas de hoy" muestra las ventas de la caja del día con sus productos, lo que pagaron y el cambio.
- "Cancelar esta venta" en una venta ya cobrada: pide confirmar y el motivo, regresa los productos al inventario y la venta deja de contar en la caja del día. La venta no se borra: queda marcada como cancelada.
- Configuración muestra cuántas ventas se cancelaron en la caja del día.
- Nueva pestaña Caja: muestra cuánto debe haber en la caja (fondo, ventas en efectivo, dinero que se metió y que se sacó).
- Corte de caja: botón "Hacer corte de caja". Se cuenta el efectivo, se escribe cuánto hay con el teclado numérico y el programa dice si la caja cuadra, si sobra o si falta, y cuánto. Pide confirmar antes de cerrar la caja y guarda un respaldo de la información.
- Después del corte, la siguiente venta abre la caja del día siguiente y las ventas de la caja cerrada ya no se pueden cancelar.
- Fondo de caja opcional: se puede poner solo para hoy o para todos los días.
- Botones "Meter dinero" y "Sacar dinero" para anotar el efectivo que entra o sale de la caja sin ser venta (por ejemplo, pagarle a un proveedor). Si uno se anotó por error, se cancela y queda tachado.
- La pestaña Caja muestra los últimos 10 cortes: cuánto debía haber, cuánto se contó y si cuadró.
- Productos: botón "Cargar desde Excel" para dar de alta muchos productos de una vez desde un archivo de Excel o CSV. Antes de guardar se ve cuántos productos son nuevos, cuántos ya estaban (a esos solo se les actualiza el nombre y el precio) y qué renglones tienen algún problema y por qué. Antes de cargar se guarda un respaldo de la información.
- Respaldos automáticos: el programa guarda una copia de toda la información cada día al abrirse, además de la del corte de caja. Los respaldos viejos se borran solos: quedan los últimos 30 días y uno de cada mes.
- Configuración → Respaldos: muestra cuándo fue el último respaldo, tiene el botón "Hacer respaldo ahora" y deja elegir la carpeta de Google Drive para que cada respaldo también se guarde en la nube. Si la carpeta no está elegida o no se encuentra, aparece un aviso.
- "Restaurar" un respaldo desde Configuración: pide confirmar dos veces y antes guarda un respaldo de cómo está todo, por si hay que regresar.
- Configuración → Actualizaciones: botón "Buscar actualizaciones". Si hay una versión nueva, muestra qué cambia y el botón "Instalar la versión…", que pide confirmar, guarda un respaldo, descarga la versión nueva y vuelve a abrir el programa ya actualizado. No se puede actualizar a media venta.
- Al abrir, si hay internet y una versión nueva, el programa se actualiza solo: guarda un respaldo, muestra el avance y se vuelve a abrir ya actualizado. Si había una venta a medias, no se actualiza.
- Si el programa ya estaba abierto, revisa cada 6 horas y solo avisa: la pestaña Configuración dice "Versión nueva".
- Un solo instalador (`...-setup.exe`), que no pide permisos de administrador.
