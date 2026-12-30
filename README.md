# POS Abarrotes

Punto de venta de escritorio para una tienda pequeña de abarrotes, papelería e impresiones. Funciona **sin internet**, guarda todo en una base de datos local y está pensado para personas mayores: botones grandes, texto claro y pocas pantallas.

![Pantalla de venta](docs/img/pantalla-vender.png)

> **Versión 1.0.0.** Ya hace todo lo de una tienda de una sola caja: vender y cobrar, productos e inventario, corte de caja, impresiones que llegan por WhatsApp, escáner, reportes, respaldos y actualizaciones automáticas. El avance etapa por etapa está en [docs/ESTADO.md](docs/ESTADO.md).

## Qué hace

| | |
|---|---|
| **Vender** | Escanear con el lector o escribir el nombre, botones grandes de `−` y `+`, productos por kilo ("¿Cuánto pesó?"), botones para lo que no tiene código, y la venta se recupera si se va la luz. |
| **Cobrar** | Efectivo con teclado numérico y el cambio en grande. Tarjeta con la terminal Point de Mercado Pago (opcional) o marcada a mano. "Ventas de hoy" para ver o cancelar una venta. |
| **Productos e inventario** | Alta y edición, cambio de precio con confirmación, "Llegó mercancía", "Corregir existencia", "Se están acabando" y **Cargar desde Excel** para todo el catálogo de una vez. |
| **Caja** | Cuánto debe haber, corte de caja una vez al día (cuadró, sobró o faltó), fondo y meter o sacar dinero opcionales. |
| **Impresiones y WhatsApp** | WhatsApp Web dentro del programa; lo que se descarga llega a "Por imprimir" con su miniatura y de qué chat vino. Fotos, PDF, Word y Excel; varias fotos por hoja, a color o en blanco y negro, e impresión directa a la impresora elegida. |
| **Escáner** | Hojas sueltas a un PDF (girar, recortar y ordenar) y **credencial de frente y vuelta en una sola hoja** (INE). |
| **Reportes** | Ventas por periodo con gráficas, lo que más se vende, ganancia aproximada, ventas por etiqueta (Refrescos, Coca-Cola…), cortes de cualquier fecha y "Descargar en Excel". |
| **Respaldos y actualizaciones** | Respaldo diario con copia a Google Drive y "Restaurar". Las versiones nuevas se instalan solas al abrir, nunca a media venta. |

| Cobro en efectivo | Impresiones |
|---|---|
| ![Cambio](docs/img/cambio.png) | ![Impresiones](docs/img/impresiones.png) |
| **Caja** | **Reportes** |
| ![Caja](docs/img/caja.png) | ![Reportes](docs/img/reportes.png) |

El recorrido completo, pestaña por pestaña y con más capturas, está en **[docs/que-hace-el-programa.md](docs/que-hace-el-programa.md)**. Para probarlo sin catálogo real hay [productos de prueba](docs/catalogo-de-prueba.md) y un **modo de prueba** con un mes de ventas inventadas, los dos en Configuración (las capturas salen de ahí: ningún dato es de una tienda real).

## Descargar el programa

**[Descargar la versión más nueva](https://github.com/KaiserAckerman/pos-abarrotes/releases/latest)**. En esa página, en "Assets", baja el archivo de tu computadora:

| Computadora | Archivo |
|---|---|
| Windows 10 u 11 | el que termina en **`_x64-setup.exe`** |
| Mac (chip Apple o Intel, macOS 11 o más nuevo) | el que termina en **`_universal.dmg`** |

### Windows

- Abre el `.exe`. No hace falta instalar nada más ni tener permisos de administrador.
- La primera vez Windows puede mostrar un aviso azul ("Windows protegió su PC") porque el programa no está firmado con un certificado de Microsoft. Toca **Más información** y luego **Ejecutar de todas formas**.
- Después ya no hay que descargar nada: el programa se actualiza solo al abrirse cuando hay una versión nueva.

### Mac

- Abre el `.dmg` y arrastra **POS Abarrotes** a la carpeta Aplicaciones.
- La primera vez macOS no lo deja abrir porque el programa no está registrado con Apple (eso cuesta una cuenta de pago). Ábrelo una vez, cierra el aviso, ve a **Configuración del Sistema → Privacidad y seguridad**, baja hasta el aviso de "POS Abarrotes" y toca **Abrir igualmente**. Solo pasa la primera vez.
- También se actualiza solo. El programa está pensado para la tienda con Windows; en Mac sirve para probarlo y mostrarlo (por ejemplo, no sugiere la carpeta de Google Drive para los respaldos: se escribe a mano).

Todas las versiones y sus cambios están en [Releases](https://github.com/KaiserAckerman/pos-abarrotes/releases) y en [CHANGELOG.md](CHANGELOG.md).

Lo de abajo es para quien quiera modificar el programa.

## Con qué está hecho

| Pieza | Qué hace |
|---|---|
| [Tauri 2](https://v2.tauri.app/) | Convierte la app en un programa de Windows ligero (pocos MB). |
| [Svelte 5](https://svelte.dev/) + TypeScript + Vite | La interfaz: pantallas, botones y textos. |
| Rust | El "motor": guarda las ventas, calcula totales y habla con la base de datos. |
| SQLite | La base de datos. Es un solo archivo, sin servidor. |

---

## Cómo instalar lo necesario en Windows (una sola vez)

Necesitas instalar **cuatro programas**. Tómalo con calma: la primera vez tarda entre 30 y 60 minutos, casi todo es esperar a que se descarguen.

### 1. Herramientas de C++ de Microsoft

Rust las necesita para compilar en Windows.

1. Entra a <https://visualstudio.microsoft.com/es/visual-cpp-build-tools/> y descarga **Build Tools**.
2. Abre el archivo descargado.
3. Cuando aparezca la lista de opciones, marca la casilla **"Desarrollo para el escritorio con C++"** (en inglés: *Desktop development with C++*).
4. Da clic en **Instalar** y espera (pesa varios GB).
5. Reinicia la computadora al terminar.

### 2. Rust

1. Entra a <https://www.rust-lang.org/es/tools/install> y descarga **rustup-init.exe** (64 bits).
2. Ábrelo. Se abre una ventana negra con preguntas en inglés.
3. Escribe `1` y presiona **Enter** (instalación normal).
4. Cuando termine, cierra esa ventana.

### 3. Node.js

1. Entra a <https://nodejs.org/es> y descarga la versión **LTS** (la recomendada).
2. Instálala con las opciones que trae (Siguiente, Siguiente, Instalar).

### 4. Git

1. Entra a <https://git-scm.com/download/win> y descarga el instalador.
2. Instálalo con las opciones que trae.

> **Atajo opcional:** si ya conoces la terminal, los pasos 2 a 4 se pueden hacer en PowerShell con:
> ```powershell
> winget install Rustlang.Rustup
> winget install OpenJS.NodeJS.LTS
> winget install Git.Git
> ```

### Revisa que todo quedó instalado

Abre **PowerShell** (búscalo en el menú Inicio) y escribe cada línea, presionando Enter después de cada una:

```powershell
rustc --version
cargo --version
node --version
npm --version
git --version
```

Cada una debe mostrar un número de versión. Si alguna dice *"no se reconoce como un comando"*, cierra PowerShell, ábrelo de nuevo y vuelve a intentar. Si sigue fallando, reinicia la computadora.

> **WebView2:** es lo que dibuja la ventana del programa. Ya viene incluido en Windows 10 y 11, no tienes que instalar nada.

---

## Cómo descargar el proyecto y abrir el programa

### La primera vez

En PowerShell:

```powershell
# 1. Ve a tu carpeta de Documentos
cd $HOME\Documents

# 2. Descarga el código
git clone https://github.com/KaiserAckerman/pos-abarrotes.git

# 3. Entra a la carpeta del proyecto
cd pos-abarrotes

# 4. Descarga las librerías de la interfaz (tarda un par de minutos)
npm install

# 5. Abre el programa en modo desarrollo
npm run tauri dev
```

La **primera vez** que corres `npm run tauri dev` tarda varios minutos (puede ser más de 5) porque compila todo Rust desde cero. Las siguientes veces abre en segundos.

Cuando termine, se abre la ventana **Punto de venta** en la pantalla Vender. Mientras la ventana esté abierta:

- Si cambias algo en la carpeta `src/` (la interfaz), la ventana se actualiza sola.
- Si cambias algo en `src-tauri/` (Rust), el programa se vuelve a compilar y se reabre solo.
- Para cerrarlo, cierra la ventana o presiona `Ctrl + C` en PowerShell.

### Las siguientes veces

```powershell
cd $HOME\Documents\pos-abarrotes
git pull          # trae los cambios más nuevos
npm install       # por si se agregó alguna librería
npm run tauri dev
```

### Crear el instalador (.exe)

```powershell
npm run tauri build
```

El instalador queda en `src-tauri\target\release\bundle\nsis\`. Sirve para probar en tu computadora; en la PC de la tienda (donde **no** hace falta Rust ni Node) se instala el de [Releases](https://github.com/KaiserAckerman/pos-abarrotes/releases/latest), que es el que trae las actualizaciones automáticas.

### Publicar una versión nueva

Se sube una etiqueta `vX.Y.Z` y GitHub compila, firma y publica el instalador solo. Los pasos están en [docs/06-despliegue-y-soporte.md](docs/06-despliegue-y-soporte.md#cómo-publicar-una-versión).

---

## Dónde guarda sus datos el programa

| Qué | Dónde (en Windows) |
|---|---|
| Base de datos | `%APPDATA%\mx.posabarrotes.desktop\pos.db` |
| Respaldos automáticos | `%APPDATA%\mx.posabarrotes.desktop\backups\` |
| Archivos para imprimir (WhatsApp y escáner) | `%APPDATA%\mx.posabarrotes.desktop\impresiones\` |
| Registro de errores | `%LOCALAPPDATA%\mx.posabarrotes.desktop\logs\` |

Para abrir esas carpetas, pega la ruta en la barra de direcciones del Explorador de archivos. En la pantalla **Configuración** del programa también se ve la ruta exacta de la base de datos.

La base de datos de tu computadora es **de prueba**. Nunca se sube a GitHub (está en `.gitignore`).

---

## Comandos útiles

| Comando | Para qué sirve |
|---|---|
| `npm run tauri dev` | Abre el programa en modo desarrollo. |
| `npm run tauri build` | Crea el instalador de Windows. |
| `npm run check` | Revisa que la interfaz no tenga errores de tipos. |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Corre las pruebas de Rust (base de datos y migraciones). |

## Cómo está organizado

```
pos-abarrotes/
├─ docs/                 Documentos del proyecto (visión, arquitectura, datos, diseño…)
├─ design-system/        Colores, tamaños y reglas visuales (estilo Fluent 2)
├─ src/                  Interfaz (Svelte)
│  ├─ App.svelte         Pestañas y cambio de pantalla
│  └─ lib/
│     ├─ screens/        Pantallas: Vender, Productos, Caja, Impresiones, WhatsApp, Reportes, Configuración
│     ├─ components/     Diálogos y piezas reutilizables (cobro, escáner, acomodar e imprimir…)
│     ├─ api/            Funciones para hablar con Rust
│     └─ utils/          Formato de dinero, etc.
└─ src-tauri/            Programa de escritorio (Rust)
   ├─ src/
   │  ├─ lib.rs          Arranque: registro de errores, base de datos, comandos
   │  ├─ commands.rs     Lo que la interfaz le puede pedir a Rust
   │  ├─ db/             Conexión a SQLite, migraciones y respaldos
   │  └─ modules/        Lógica de negocio (ventas, inventario, respaldos, impresiones, escáner, reportes, Mercado Pago…)
   ├─ migrations/        Archivos SQL que crean y actualizan la base de datos
   ├─ capabilities/      Permisos de cada ventana
   └─ tauri.conf.json    Configuración del programa (nombre, ventana, instalador)
```

### Reglas importantes del código

- **El dinero se guarda en centavos** (números enteros): `$15.50` es `1550`.
- **Las ventas no se borran**, se cancelan. La base de datos lo impide.
- **Para cambiar la base de datos se agrega una migración nueva** (`0003_algo.sql`) al final de la lista en `src-tauri/src/db/mod.rs`. Nunca se edita una migración que ya se usó. Antes de aplicar migraciones pendientes, el programa hace un respaldo solo.
- Código en inglés; comentarios, documentos y textos de la interfaz en español de México.

Todas las decisiones están en [docs/07-decisiones-y-pendientes.md](docs/07-decisiones-y-pendientes.md).

## Si algo falla

| Mensaje | Qué hacer |
|---|---|
| `linker 'link.exe' not found` | Faltan las herramientas de C++ (paso 1). Instálalas y reinicia. |
| `npm` o `cargo` *no se reconoce como un comando* | Cierra y vuelve a abrir PowerShell. Si sigue, reinicia la computadora. |
| `Port 1420 is already in use` | Ya hay otra copia abierta. Ciérrala, o cierra todas las ventanas de PowerShell y vuelve a intentar. |
| La primera compilación tarda mucho | Es normal. Las siguientes son rápidas. |
| `git pull` dice *Your local changes to the following files would be overwritten* | Si no cambiaste esos archivos a mano, descarta esos cambios con `git restore .` y vuelve a correr `git pull`. |

## Licencia

[MIT](LICENSE).
