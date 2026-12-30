# 03 · Modelo de datos (propuesta inicial)

Base de datos **SQLite**, un solo archivo en la carpeta de datos de la app (`%APPDATA%\<identificador-de-la-app>\pos.db`). En el modo de prueba (D43) el programa abre otra base, `pos-prueba.db`, con el mismo esquema y un mes de ventas inventadas; la real no se toca. Este esquema es la propuesta inicial; se ajusta en la fase 1 y cualquier cambio se hace con una migración nueva.

## Reglas generales

- **Dinero en centavos** (`INTEGER`). `$15.50` se guarda como `1550`.
- **Cantidades en milésimas** (`INTEGER`, `qty_milli`). Una pieza es `1000` y medio kilo es `500`. Así la venta a granel ya está soportada sin cambiar el esquema.
- **Fechas** en texto ISO 8601 UTC (`2026-12-07T19:30:00Z`). La interfaz las muestra en la zona horaria configurada de la tienda (por ejemplo `America/Cancun`, UTC-5 todo el año).
- **IDs** `INTEGER PRIMARY KEY` autoincrementales (una sola caja, sin sincronización).
- **Sin borrado físico** en ventas, pagos, movimientos ni órdenes de Mercado Pago.
- Cada partida de venta guarda **copia del nombre y precio** del producto al momento de la venta, para que cambiar un precio no altere las ventas pasadas.

## Tablas

### `categories`
| Columna | Tipo | Notas |
|---|---|---|
| id | INTEGER PK | |
| name | TEXT | Abarrotes, Bebidas, Papelería, Servicios… |
| color | TEXT | Para los botones rápidos |
| sort_order | INTEGER | |

### `products`
| Columna | Tipo | Notas |
|---|---|---|
| id | INTEGER PK | |
| barcode | TEXT UNIQUE NULL | NULL para productos sin código |
| name | TEXT | |
| category_id | INTEGER FK NULL | |
| price_cents | INTEGER | Precio de venta |
| cost_cents | INTEGER NULL | Costo, para márgenes |
| unit | TEXT | `piece` \| `kg` \| `service` (reservado: granel) |
| stock_milli | INTEGER | Existencia actual (caché de `stock_movements`) |
| min_stock_milli | INTEGER NULL | Para alertas de "se está acabando" |
| track_stock | INTEGER | 0 para servicios como impresiones |
| quick_button | INTEGER | 1 si aparece como botón rápido en la pantalla de venta |
| active | INTEGER | 0 = quitado del catálogo. Los productos no se borran; al quitarlo se le quita el código para poder reusarlo (D26) |
| created_at / updated_at | TEXT | |

### `tags` y `product_tags` (D56, migración 0011)
Etiquetas para ver ventas por grupo. Un producto puede llevar varias.
| Tabla | Columna | Notas |
|---|---|---|
| tags | id, name, created_at | Nombre como se escribió, máximo 30 letras |
| tags | match_key UNIQUE | El nombre sin mayúsculas, acentos, espacios ni signos: "Coca-Cola" y "coca cola" chocan |
| product_tags | product_id, tag_id (PK) | Se borran solos si se borra el producto o la etiqueta. Al quitar un producto del catálogo se quedan, para que sus ventas sigan contando |

Productos de servicio precargados: "Impresión B/N", "Impresión color", "Copia", "Escaneo" (`unit = service`, `track_stock = 0`).

### `stock_movements`
Bitácora de todo cambio de inventario. `products.stock_milli` es la suma de estos movimientos.
| Columna | Tipo | Notas |
|---|---|---|
| id | INTEGER PK | |
| product_id | INTEGER FK | |
| qty_milli | INTEGER | Positivo = entrada, negativo = salida |
| reason | TEXT | `sale` \| `sale_cancel` \| `purchase` \| `adjustment` \| `initial` |
| ref_sale_id | INTEGER NULL | |
| note | TEXT NULL | Motivo de la corrección (`adjustment`) o de la cancelación (`sale_cancel`) |
| created_at | TEXT | |

Movimientos de la etapa 1.4 (D27): "Llegó mercancía" escribe `purchase` (positivo); "Corregir existencia" escribe `adjustment` con la diferencia entre lo contado y lo que había; cancelar una venta cobrada escribe un `sale_cancel` por cada `sale` de esa venta, con la cantidad contraria. Nunca se borran ni se editan.

La existencia puede quedar **negativa**: vender nunca se detiene por falta de existencia. Un producto abajo de cero sale en "Revisar inventario" solo si tiene algún movimiento `initial`, `purchase` o `adjustment` (D54).

### `cash_sessions` (caja del día / corte de caja)
Un corte por día (D25). Solo puede haber una abierta (`closed_at` vacío): la primera venta la abre sola (con el fondo de cada día, `settings.cash.default_float_cents`) y el corte la cierra (D28). Una caja cerrada no se puede cambiar ni borrar (triggers de la migración 0005).
| Columna | Tipo | Notas |
|---|---|---|
| id | INTEGER PK | |
| opened_at / closed_at | TEXT | |
| opening_cash_cents | INTEGER | Fondo de caja (se puede cambiar mientras está abierta) |
| counted_cash_cents | INTEGER NULL | Lo que se contó al cerrar |
| expected_cash_cents | INTEGER NULL | Calculado al cerrar: fondo + ventas en efectivo + entradas − salidas |
| note | TEXT NULL | Nota opcional del corte |

### `cash_movements` (dinero que se mete o se saca de la caja)
Opcional (D28): si no se usa, el esperado es fondo + ventas en efectivo. No se borra: un error se cancela con `cancelled_at`, solo mientras su caja siga abierta.
| Columna | Tipo | Notas |
|---|---|---|
| id | INTEGER PK | |
| cash_session_id | INTEGER FK | |
| kind | TEXT | `in` (se metió) \| `out` (se sacó) |
| amount_cents | INTEGER | Mayor que 0 |
| note | TEXT NULL | Para qué (opcional) |
| created_at / cancelled_at | TEXT | |

### `sales`
| Columna | Tipo | Notas |
|---|---|---|
| id | INTEGER PK | |
| folio | TEXT | Consecutivo (1, 2, 3…), único, no se reinicia (D25) |
| cash_session_id | INTEGER FK | |
| status | TEXT | `open` \| `completed` \| `cancelled` |
| subtotal_cents / total_cents | INTEGER | |
| created_at / completed_at / cancelled_at | TEXT | |
| cancel_reason | TEXT NULL | Motivo elegido al cancelar una venta cobrada (D27) |
| customer_id | INTEGER NULL | Reservado para fiado |

### `sale_items`
| Columna | Tipo | Notas |
|---|---|---|
| id | INTEGER PK | |
| sale_id | INTEGER FK | |
| product_id | INTEGER FK NULL | NULL para "artículo varios" con precio libre |
| name_snapshot | TEXT | |
| unit_price_cents | INTEGER | |
| qty_milli | INTEGER | |
| line_total_cents | INTEGER | |
| print_job_id | INTEGER NULL | Si viene de la bandeja de impresión |

### `payments`
Una venta puede tener **varios pagos** (efectivo + tarjeta, y más adelante fiado).
| Columna | Tipo | Notas |
|---|---|---|
| id | INTEGER PK | |
| sale_id | INTEGER FK | |
| method | TEXT | `cash` \| `card_mp` \| `card_manual` \| `credit` (reservado: fiado) |
| amount_cents | INTEGER | |
| cash_received_cents | INTEGER NULL | Para calcular el cambio |
| change_cents | INTEGER NULL | |
| mp_order_id | INTEGER NULL FK | |
| created_at | TEXT | |

`card_manual` es para cuando no hay internet y se cobró directo en la terminal.

### `mp_orders` (Mercado Pago Point)

Un renglón por cada cobro mandado a la terminal (D50). Se crea **antes** de la venta (la venta en curso vive en memoria, D22), así que `sale_id` se llena hasta que se aprueba. Solo puede haber uno sin terminar (`finished = 0`).

| Columna | Tipo | Notas |
|---|---|---|
| id | INTEGER PK | |
| sale_id | INTEGER FK NULL | Venta que se cerró con este cobro; vacío si no se pagó (migración 0010) |
| external_reference | TEXT UNIQUE | `pos-<uuid>`; también es la llave de idempotencia |
| mp_order_id | TEXT NULL | ID devuelto por la API (`ORD…`); vacío si no se llegó a crear |
| terminal_id | TEXT | |
| amount_cents | INTEGER | |
| status | TEXT | Estado de la API (`created`, `at_terminal`, `processed`, `canceled`, `expired`, `failed`…) o del programa (`sending`, `not_sent`, `error`, `abandoned`) |
| status_detail | TEXT NULL | Por ejemplo, por qué se rechazó la tarjeta |
| finished | INTEGER 0/1 | Ya terminó (pagado y ligado a la venta, o sin pagar) |
| cancel_requested | INTEGER 0/1 | Se pidió cancelar desde el programa |
| payment_id, card_brand, card_type, card_last_digits | TEXT NULL | Datos del pago aprobado |
| raw_response | TEXT NULL | Último JSON recibido, para depurar |
| created_at / updated_at | TEXT | |

### `print_jobs` (bandeja de impresiones)
| Columna | Tipo | Notas |
|---|---|---|
| id | INTEGER PK | |
| source | TEXT | `whatsapp` \| `scan` \| `manual` |
| file_path | TEXT | Ruta en la carpeta de impresiones |
| original_name | TEXT | |
| mime_type | TEXT | |
| pages | INTEGER NULL | |
| status | TEXT | `pending` \| `printed` \| `charged` \| `dismissed` |
| copies | INTEGER | |
| color | INTEGER | 0/1 |
| received_at / printed_at | TEXT | |
| sender_name / sender_phone | TEXT NULL | Chat de WhatsApp del que llegó (nombre y número con formato), si se supo (D38, migración 0007) |
| status_at | TEXT NULL | Cuándo se marcó como impreso o quitado; con eso se borra el archivo de la carpeta 7 días después (D41, migración 0008) |

### `draft_sale_lines` (venta en curso, tabla de trabajo)
Copia del ticket que se está armando, para recuperarlo si se va la luz (D24). Se reescribe completa en cada cambio y se vacía al cobrar (en la misma transacción) o al cancelar. **Es la única tabla de ventas cuyos renglones sí se borran**, porque no es un registro: lo que se cobra queda en `sales` y `sale_items`.
| Columna | Tipo | Notas |
|---|---|---|
| line_id | INTEGER PK | Id del renglón dentro de la venta en curso |
| position | INTEGER | Orden en el ticket |
| product_id | INTEGER FK | |
| name / unit | TEXT | Copia al momento de agregarlo |
| unit_price_cents | INTEGER | Precio al momento de agregarlo |
| qty_milli | INTEGER | |

### `settings`
Clave-valor para configuración y feature flags.
| Columna | Tipo | Notas |
|---|---|---|
| key | TEXT PK | ej. `feature.whatsapp`, `feature.mercadopago`, `printer.default`, `store.name`, `cash.default_float_cents` (fondo de cada caja nueva, D28), `backup.sync_dir` (carpeta en la nube, D30), `backup.keep_daily` (respaldos diarios que se guardan; 30 si falta, D30), `whatsapp.user_agent` (opcional: cómo se presenta la ventana de WhatsApp si algún día rechaza el navegador interno; vacío o sin fila = el normal, D35) |
| value | TEXT | JSON o texto |

### Reservadas (no se crean hasta que se active el módulo)
- `users` (nombre, PIN con hash, rol) si se activa el módulo de usuarios (D15). Se agregaría junto con columnas `user_id` nulas en `sales` y `stock_movements`, y `opened_by` / `closed_by` en `cash_sessions`, con una migración no destructiva.
- `customers` y `credit_movements` para fiado.
- `suppliers` y `purchases` para proveedores y compras.
- `product_lots` para caducidades.

## Índices sugeridos
- `products(barcode)` único.
- `sales(created_at)`, `sales(status)`.
- `sale_items(sale_id)`, `sale_items(product_id)`.
- `stock_movements(product_id, created_at)` y `stock_movements(ref_sale_id)` (para cancelar ventas, migración 0004).
- `print_jobs(status, received_at)`.
- `product_tags(tag_id)`.
