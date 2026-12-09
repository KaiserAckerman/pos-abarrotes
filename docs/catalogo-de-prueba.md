# Catálogo de prueba

Productos **inventados** para probar la pantalla de venta sin lector ni catálogo real (D23). Los precios no son reales.

- Se cargan en **Configuración → Productos de prueba → Cargar productos de prueba**, y se quitan con el botón de al lado. Hay que quitarlos antes de usar el programa en la tienda (etapa 1.9).
- Los códigos son EAN-13 válidos con el prefijo GS1 **200**, reservado para uso interno de las tiendas: ningún producto real los trae, así que no chocan con el catálogo real.
- Para probar sin lector: escribe el código y da Enter, o escribe parte del nombre (por ejemplo "refresco" o "azucar") y toca el producto.
- La lista vive en `src-tauri/src/modules/inventory/demo.rs`.
- Para probar **Productos → Cargar desde Excel** hay archivos de ejemplo aparte en [`docs/ejemplos/`](ejemplos/README.md).

| Código | Producto | Categoría | Precio |
|---|---|---|---:|
| `2000000000015` | Refresco de cola 600 ml | Bebidas | $22.00 |
| `2000000000022` | Refresco de cola 2 L | Bebidas | $45.00 |
| `2000000000039` | Agua natural 600 ml | Bebidas | $12.00 |
| `2000000000046` | Agua natural 1.5 L | Bebidas | $18.00 |
| `2000000000053` | Jugo de naranja 1 L | Bebidas | $32.00 |
| `2000000000060` | Leche entera 1 L | Bebidas | $30.00 |
| `2000000000077` | Bebida de sabor 500 ml | Bebidas | $18.00 |
| `2000000000084` | Arroz 1 kg | Abarrotes | $32.00 |
| `2000000000091` | Frijol negro 1 kg | Abarrotes | $40.00 |
| `2000000000107` | Azúcar 1 kg | Abarrotes | $35.00 |
| `2000000000114` | Aceite vegetal 1 L | Abarrotes | $48.00 |
| `2000000000121` | Atún en agua 140 g | Abarrotes | $24.00 |
| `2000000000138` | Sopa de pasta 200 g | Abarrotes | $10.00 |
| `2000000000145` | Huevo 12 piezas | Abarrotes | $45.00 |
| `2000000000152` | Pan de caja grande | Abarrotes | $55.00 |
| `2000000000169` | Café soluble 100 g | Abarrotes | $75.00 |
| `2000000000176` | Sal de mesa 1 kg | Abarrotes | $14.00 |
| `2000000000183` | Papel higiénico 4 rollos | Abarrotes | $38.00 |
| `2000000000190` | Jabón de barra | Abarrotes | $20.00 |
| `2000000000206` | Galletas marías | Abarrotes | $18.00 |
| `2000000000213` | Paleta de caramelo | Dulces | $3.00 |
| `2000000000220` | Chocolate en barra | Dulces | $18.00 |
| `2000000000237` | Papas fritas 45 g | Dulces | $20.00 |
| `2000000000244` | Cacahuates salados 100 g | Dulces | $15.00 |
| `2000000000251` | Gomitas 100 g | Dulces | $16.00 |
| `2000000000268` | Cuaderno profesional 100 hojas | Papelería | $45.00 |
| `2000000000275` | Lápiz del número 2 | Papelería | $6.00 |
| `2000000000282` | Pluma azul | Papelería | $8.00 |
| `2000000000299` | Goma de borrar | Papelería | $5.00 |
| `2000000000305` | Pegamento en barra | Papelería | $18.00 |
| `2000000000312` | Folder tamaño carta | Papelería | $4.00 |
| `2000000000329` | Hojas blancas 100 piezas | Papelería | $35.00 |
