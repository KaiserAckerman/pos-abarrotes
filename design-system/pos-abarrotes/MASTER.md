# POS Abarrotes · Sistema de diseño (MASTER)

> Dirección A, **Fluent 2**, elegida el 2026-12-08 con los usuarios finales.
> Tokens en `tokens.css`. Referencia: el prototipo v2 que se probó con los usuarios.
> Este archivo manda sobre cualquier sugerencia genérica. Las reglas de `04-guia-ui-ux.md` siguen siendo obligatorias.

**Por qué está escrito a mano:** `search.py --design-system` (con `-p "POS Abarrotes"` y la consulta "Fluent 2 Windows desktop point of sale") devolvió un sistema oscuro con Inter + Playfair Display que no tiene nada que ver con Fluent 2. La skill dice que no se guarde un resultado sin verificar, así que este MASTER y `tokens.css` usan la misma estructura y los mismos nombres de variables del generador, con los valores de la dirección elegida. La fila `fluent-2` de `--domain style` es la base.

## Idea central
Que el programa se sienta parte de Windows: superficies claras y planas, jerarquía tranquila, esquinas pequeñas iguales para todos y profundidad sutil. **Un solo botón con color de relleno por zona**, y el resto en segundo nivel.

## Color
| Rol | Hex | Uso |
|---|---|---|
| Fondo | #F3F3F3 | Ventana |
| Superficie | #FFFFFF | Tarjetas, lista de venta, diálogos |
| Texto | #1B1B1B | Principal |
| Texto secundario | #5C5C5C | Etiquetas y precio unitario |
| Borde | #D1D1D1 | Controles |
| Verde acción | #0F7B0F | Efectivo, Guardar, Terminar venta, Imprimir (relleno) |
| Rojo cancelar | #C42B1C | Texto e íconos de Cancelar o Quitar. Relleno solo en el botón de confirmar |
| Azul navegación | #0F6CBD | Íconos de pestañas, indicador de la pestaña activa, selección |
| Ámbar aviso | #FFF4CE / #5C3D00 | InfoBar de aviso (sin internet, se está acabando) |

## Tipografía
- **Segoe UI** (viene con Windows 10, no se empaqueta). El respaldo es **Noto Sans** (SIL OFL), que va dentro del instalador como woff2.
- Pesos: 400 normal, 600 semibold para títulos, botones y nombres de producto.
- Números con `font-variant-numeric: tabular-nums`.
- Tamaños: 16 px (solo etiquetas), 20 base, 22 producto, 24 títulos, 32 pantalla, 72 total, 96 cambio.
- **Pantallas chicas (D55):** con menos de 740 px de alto disponibles, `tokens.css` cambia solo a tamaños compactos (15 etiquetas, 18 base, 19 producto, 20 títulos, 25 pantalla, 56 total, 76 cambio; botones de 48 px, íconos de 24 px). Usa siempre los tokens, nunca píxeles sueltos.

## Íconos
- **Phosphor, peso regular**, como SVG dentro de la app (MIT). Tamaño de 28 px y color heredado (`currentColor`).
- Siempre van acompañados de texto. Nunca emojis.
- Mapa base: Vender `shopping-cart`, Productos `package`, Impresiones `printer`, Reportes `chart-bar`, Configuración `gear`, Efectivo `money`, Tarjeta `credit-card`, Cancelar `x-circle`, Quitar `trash`, Deshacer `arrow-counter-clockwise`, Lector `barcode`, Aviso `warning`, Internet `wifi-high` / `wifi-slash`.

## Forma y profundidad
- Radios: 4 px en controles y 8 px en tarjetas y diálogos.
- Sombras: solo `--shadow-card` (2 capas de 1 a 2 px) y `--shadow-dialog`. Sin blur de fondo, sin acrílico ni mica, sin gradientes.
- Sin animaciones decorativas. Los cambios de estado son inmediatos.

## Componentes
- **Pestañas (SelectorBar):** ícono azul + texto, con subrayado azul de 3 px en la activa. Arriba, siempre visibles.
- **Botón primario:** relleno verde y texto blanco. Uno por zona.
- **Botón estándar:** blanco con borde #D1D1D1. El ícono puede ir en verde o azul según el significado.
- **Botón de peligro:** blanco con texto rojo. El relleno rojo solo aparece en el diálogo de confirmación.
- **Stepper de cantidad:** un solo control con borde (− cantidad +) de 64 px.
- **InfoBar de aviso:** fondo ámbar claro, borde #F2D893 e ícono `warning`.
- **Botón rápido:** blanco con borde, punto de color de la categoría, nombre y precio.
- **Entrada y pantalla del teclado:** borde de 1 px con borde inferior de 2 px (azul al tener el foco).

## Anti-patrones (no usar)
Emojis como íconos · Inter, Atkinson Hyperlegible o fuentes por defecto · todos los botones saturados con el mismo peso · cajas idénticas sin jerarquía · caja negra para el total · textos unidos con " · " en la interfaz · blur o glassmorphism · sombras pesadas · animaciones decorativas · cargar fuentes o íconos desde internet.
