# Puesta en marcha en la tienda (etapa 1.9)

Lista para dejar el programa funcionando en la PC de la tienda, en orden. Se puede hacer casi todo a distancia con RustDesk (ver `06-despliegue-y-soporte.md`, "Qué se puede hacer a distancia"). Marca cada paso al terminarlo.

> Este archivo es genérico a propósito (el repositorio es público, D19): no lleva precios, productos ni datos de la tienda. El catálogo real se prepara **fuera del repositorio**.

## 1. Antes de ir (desde casa)

- [ ] **Catálogo real en Excel.** En el programa: Productos → Cargar desde Excel → **Descargar plantilla**. Se guarda `plantilla-productos.csv` en Descargas, con las columnas Código, Nombre, Categoría, Precio, Costo, Existencia, Unidad y Mínimo. Llenar un renglón por producto (Nombre y Precio son obligatorios). Unidad: `pieza`, `kilo` o `servicio`. Guardarlo en la computadora del desarrollador o en la nube personal, **nunca en el repositorio**.
- [ ] Probar la carga del catálogo en tu propia computadora (Cargar desde Excel → revisar → Cargar) y corregir los renglones con problemas antes de llevarlo a la tienda.
- [ ] Preguntar al dueño los precios de los servicios (Copia, Impresión, Escaneo). Mientras no los tengan, se quedan en "Sin precio" y no se pueden cobrar.
- [ ] Tener la versión más nueva publicada en Releases (pasos en `06`, "Cómo publicar una versión").

## 2. Preparar la PC de la tienda (fase 0)

- [ ] Windows al día: inscribir Windows 10 a las actualizaciones extendidas (ESU) o confirmar que tiene Windows 11.
- [ ] RustDesk instalado como servicio, con contraseña permanente y la suspensión de Windows desactivada.
- [ ] Google Drive para escritorio con la cuenta de la tienda (para la copia de los respaldos).
- [ ] Lector de código de barras conectado al USB. Probarlo en el Bloc de notas: al escanear debe escribir los números y bajar de renglón (Enter).

## 3. Instalar el programa

- [ ] En la PC de la tienda, abrir la página de Releases del repositorio (enlace en el README) y bajar el archivo que termina en `-setup.exe`.
- [ ] Abrirlo. La primera vez Windows SmartScreen avisa que no reconoce el programa: **Más información → Ejecutar de todas formas**. No pide permisos de administrador.
- [ ] Revisar que el programa abre en **Vender** y que Configuración dice la versión correcta.
- [ ] **Configuración → Abrir al encender la computadora:** encenderlo, reiniciar la PC y ver que el programa abre solo.
- [ ] Dejar el programa a la mano: acceso directo en el escritorio o anclado a la barra de tareas.

## 4. Dejar listos los datos

- [ ] **Configuración → Productos de prueba → Quitar los productos de prueba.** Ningún producto de prueba debe quedar en la tienda.
- [ ] **Productos → Cargar desde Excel** con el catálogo real. Revisar el resumen antes de tocar "Cargar".
- [ ] Poner precio a los servicios desde Productos (si ya se saben).
- [ ] Marcar como "botón rápido" los productos sin código que se venden mucho (Productos → Editar).
- [ ] **Configuración → Respaldos:** elegir la carpeta de Google Drive y tocar "Hacer respaldo ahora". Revisar en drive.google.com que apareció `Respaldos POS` con un archivo.
- [ ] **Caja:** si el dueño deja fondo de caja, ponerlo ("Usar este fondo todos los días"). Si no, dejarlo en $0.00.

## 5. Prueba con los usuarios

Con el dueño frente a la PC, que lo haga él (tú solo miras y anotas dónde duda):

- [ ] Vender 3 productos escaneando y uno buscando por nombre; cobrar en efectivo y dar el cambio.
- [ ] Vender un producto por kilo: poner el peso en "¿Cuánto pesó?".
- [ ] Quitar un producto de la venta y deshacerlo; cancelar una venta completa.
- [ ] Escanear un código que no está registrado y darlo de alta.
- [ ] Ver "Ventas de hoy" y cancelar una venta cobrada (con motivo).
- [ ] Hacer el corte de caja al final.
- [ ] Anotar lo que costó trabajo y las preguntas abiertas (por ejemplo, cómo hace hoy el corte) en `07-decisiones-y-pendientes.md`.

Después de la prueba: cancelar las ventas de práctica que no sean reales **antes** del corte (después del corte ya no se pueden cancelar, D27).

## 6. Versión 1.0.0

Cuando la prueba salga bien y el catálogo real ya esté cargado:

- [ ] `node scripts/version.mjs 1.0.0`, sección `## 1.0.0 (fecha)` en `CHANGELOG.md`, PR, merge y etiqueta `v1.0.0` (pasos en `06`).
- [ ] Ver que la PC de la tienda se actualiza sola al abrir el programa (D32).

## Si algo sale mal

- **El programa dice "El programa no pudo abrir sus datos":** las ventas guardadas no se borraron. Cerrarlo y abrirlo otra vez; si sigue, entrar por RustDesk y revisar el registro de errores (la ruta sale en esa pantalla). Si fue por una versión nueva, publicar una corrección; la base sigue intacta porque las migraciones van en una sola transacción.
- **Se perdieron datos o hay que regresar a un día anterior:** Configuración → Respaldos → Restaurar (pide confirmar dos veces y guarda antes un respaldo del estado actual).
- **El lector no agrega productos:** revisar que el cursor esté en Vender y que el lector mande Enter al final.
