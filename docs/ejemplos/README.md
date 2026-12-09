# Archivos de ejemplo para "Cargar desde Excel"

Archivos **inventados** para probar la carga del catálogo (etapa 1.6, D29) sin el catálogo real. Ni los productos ni los precios son de ninguna tienda.

| Archivo | Para qué |
|---|---|
| `catalogo-de-prueba.xlsx` | 45 productos en 7 categorías (2 nuevas: Lácteos y Limpieza), con productos por pieza, por kilo y 2 servicios. Debe cargar todo sin problemas. La hoja "Instrucciones" explica las columnas y sirve de plantilla. |
| `catalogo-con-errores.xlsx` | 10 renglones, 7 con errores a propósito (sin precio, precio con letras, código repetido, piezas con decimales, unidad desconocida, sin nombre y existencia negativa). Sirve para ver los avisos. Solo 3 se cargan. |
| `catalogo-de-prueba.csv` | Los primeros 12 productos del Excel, guardados como lo hace Excel en Windows (punto y coma y acentos en Windows-1252). Si ya cargaste el Excel, estos salen como "ya estaban". |

- Los códigos son EAN-13 con prefijos de uso interno de las tiendas (**201** y **020**), así que no chocan con productos reales ni con los productos de prueba de Configuración (prefijo 200, D23). El primero (`0201000000018`) empieza con cero para comprobar que no se pierde.
- Úsalos solo en la PC de pruebas. Estos productos **no** se quitan con "Quitar productos de prueba" de Configuración.
- Las pruebas de Rust (`inventory/import.rs`) leen estos archivos; si se cambian, hay que revisar esas pruebas.
