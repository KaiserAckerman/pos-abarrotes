# 06 · Desarrollo, despliegue y soporte remoto

## Equipo de la tienda

| Componente | Detalle |
|---|---|
| CPU | Intel Core i5-3470 a 3.20 GHz (3ª generación, 2012) |
| RAM | 8 GB DDR3 |
| Disco | SSD de 128 GB |
| Sistema | Probablemente Windows 10 (Windows 11 no soporta oficialmente ese CPU) |
| Red | Cable al router, siempre conectada |
| Impresora | Multifuncional con escáner por USB |
| Terminal | Mercado Pago Point Smart 2 |

- **Windows 10:** inscribir la PC al programa ESU para consumidores, que da parches de seguridad gratuitos hasta el 12 de octubre de 2027.
- **WebView2** (motor de la interfaz) recibe actualizaciones en Windows 10 hasta al menos octubre de 2028, con o sin ESU.

## Flujo de desarrollo

1. **Se desarrolla y prueba en la computadora del desarrollador**, con una base de datos de prueba. La PC de la tienda **no** tiene el código, ni Rust, ni Node.
2. Los cambios se suben a GitHub.
3. **GitHub Actions** compila el instalador de Windows (NSIS) al crear una etiqueta de versión (`v0.3.0`) y lo publica como Release, junto con el archivo de actualización firmado (`latest.json`). Pasos en "Cómo publicar una versión".
4. La PC de la tienda detecta la versión nueva con `tauri-plugin-updater`.

### Versionado
- SemVer: `MAJOR.MINOR.PATCH`. PATCH para correcciones, MINOR para funciones nuevas y MAJOR para cambios grandes.
- Mantener un `CHANGELOG.md` en español simple. Las notas de la versión se muestran en el aviso de actualización.

### Repositorio y actualizaciones
- El repositorio es público (D19), así que el actualizador descarga directo de GitHub Releases: `https://github.com/KaiserAckerman/pos-abarrotes/releases/latest/download/latest.json`.
- Las actualizaciones se firman con un par de llaves de Tauri (D31). La **llave pública** va en `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) y no es secreta. La **llave privada** vive solo en los secretos de GitHub Actions y en un respaldo seguro del desarrollador (por ejemplo, un gestor de contraseñas). Si se pierde, la tienda ya no puede recibir actualizaciones y hay que reinstalar a mano con una llave nueva.
- Para Mac también se publica un `.dmg` universal (D33), solo para probar y mostrar el programa; sin cuenta de desarrollador de Apple, la primera vez hay que abrirlo desde Configuración del Sistema → Privacidad y seguridad → "Abrir igualmente".
- Un solo instalador NSIS (`...-setup.exe`), instalado para el usuario de Windows (sin pedir permisos de administrador). Sin certificado de firma de código de Windows, SmartScreen mostrará una advertencia en la **primera** instalación ("Más información" → "Ejecutar de todas formas"). Las actualizaciones posteriores no la muestran.

### Llave de firma (una sola vez)
En la computadora del desarrollador, en PowerShell, dentro de la carpeta del proyecto:

1. `mkdir "$HOME\.tauri" -Force; npx tauri signer generate -w "$HOME\.tauri\pos-abarrotes.key"` y escribir una contraseña (dos veces). Crea `pos-abarrotes.key` (privada) y `pos-abarrotes.key.pub` (pública). Con `npx`, no con `npm run tauri ... -- -w`: en PowerShell `npm` se queda con el `--` y toma `-w` como `--workspace`.
2. Guardar la llave privada y su contraseña en un lugar seguro, además de la PC.
3. En GitHub: repositorio → **Settings** → **Secrets and variables** → **Actions** → **New repository secret**, dos veces:
   - `TAURI_SIGNING_PRIVATE_KEY`: todo el contenido de `pos-abarrotes.key` (`Get-Content "$HOME\.tauri\pos-abarrotes.key" | Set-Clipboard` lo copia).
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: la contraseña.
4. Poner el contenido de `pos-abarrotes.key.pub` en `plugins.updater.pubkey` de `src-tauri/tauri.conf.json` (en un PR). Mientras esté vacío, "Buscar actualizaciones" dice que esta versión todavía no puede buscarlas y la publicación falla a propósito.

### Cómo publicar una versión
1. En una rama: `node scripts/version.mjs 0.2.0` (cambia la versión en `package.json`, `package-lock.json`, `tauri.conf.json`, `Cargo.toml` y `Cargo.lock`) y en `CHANGELOG.md` poner la sección `## 0.2.0 (AAAA-MM-DD)` con lo que cambió, en español sencillo. Esas notas son las que ve el usuario en Configuración.
2. PR y fusionar a `main`.
3. Crear la etiqueta sobre `main`: `git checkout main; git pull; git tag v0.2.0; git push origin v0.2.0`.
4. La Action **Publicar versión** (`.github/workflows/release.yml`) revisa que la etiqueta, la versión, la llave y el CHANGELOG coincidan (`node scripts/version.mjs --check`), corre las pruebas, compila los instaladores firmados de Windows y Mac (en paralelo) y publica el Release con `latest.json`. Tarda unos 15 a 25 minutos. Si algo no coincide, falla antes de compilar y dice qué falta.
5. Si hay que repetir una versión que falló: borrar la etiqueta (`git push --delete origin v0.2.0; git tag -d v0.2.0`) y el Release a medias si se creó, corregir y volver a etiquetar.

### Comportamiento del actualizador (D31, D32)
- **Al abrir el programa** (3 segundos después) busca versión nueva y, si la hay, **se instala sola** con una pantalla de avance que tapa todo (D32). Si hay una venta recuperada de un apagón, no hay internet o algo falla, no instala y deja el aviso en Configuración.
- **Con el programa ya abierto** revisa cada 6 horas y solo avisa: la pestaña Configuración muestra "Versión nueva" y en Configuración → Actualizaciones está el botón "Instalar la versión X", que explica qué va a pasar y pide confirmar. También está el botón **"Buscar actualizaciones"**.
- **Nunca** se actualiza con una venta abierta (se revisa antes de empezar y otra vez antes de abrir el instalador).
- Antes de descargar: respaldo `antes-de-actualizar` (se copia a la nube como los demás, D30).
- La descarga se revisa contra la llave pública; un instalador sin la firma correcta no se instala.
- El instalador corre en modo pasivo (solo una barra de avance), cierra el programa y lo vuelve a abrir actualizado.
- Al abrir la versión nueva se aplican las migraciones pendientes, con respaldo `antes-de-migrar` primero. Todas van en una sola transacción: si una falla, la base queda como estaba. **Pendiente:** hoy, si eso pasa, el programa no abre y no avisa; la salida es reinstalar la versión anterior desde Releases (por RustDesk) mientras se corrige.

### Si el programa no abre sus datos
Si la base no se puede abrir al arrancar (por ejemplo, una migración que falla en una versión nueva, o una base de una versión más nueva que el programa), el programa muestra "El programa no pudo abrir sus datos" con las rutas de los datos y del registro de errores, en lugar de cerrarse (D34). Las migraciones van en una sola transacción, así que la base queda como estaba: la salida es publicar una versión corregida (o reinstalar la anterior, si la base no se migró).

Si la base es **más nueva** que el programa (se instaló encima un instalador viejo, o en la PC de desarrollo, donde `npm run tauri dev` y el programa instalado usan la misma base), esa pantalla busca la versión más reciente publicada y la instala sola, sin tocar la base (D40). Sin internet, lo dice y deja un botón para reintentar. Esto funciona desde la 0.3.1; con un instalador anterior hay que instalar a mano el más reciente desde Releases.

## Soporte remoto

**Herramienta:** RustDesk (open source y gratuito).

Configuración en la PC de la tienda:
- Instalado como **servicio** (no la versión portable), para que arranque con Windows.
- **Contraseña permanente** para acceso sin supervisión.
- **Suspensión de Windows desactivada.**
- Opcional (requiere estar ahí): activar en el BIOS que la PC encienda sola al regresar la luz.

### Qué se puede hacer a distancia

| Tarea | ¿A distancia? | Nota |
|---|---|---|
| Instalar RustDesk por primera vez | No | Alguien en la tienda, guiado por teléfono o en una visita |
| Conectar el lector de código de barras | No | Solo conectarlo al USB |
| Vincular WhatsApp Web | Parcial | El QR se escanea con el celular del dueño; el desarrollador guía por RustDesk |
| Mercado Pago: credenciales y modo integrado | Parcial | Requiere la cuenta y los códigos de verificación del dueño, y reiniciar la terminal a mano |
| Instalar el programa | Sí | |
| Impresora, escáner, settings | Sí | |
| Carga inicial de productos | Sí | Importación desde Excel/CSV o alta con el lector |
| Actualizaciones | Sí | |
| Revisar logs, bajar una copia de la base de datos | Sí | Transferencia de archivos de RustDesk o el respaldo en Drive |
| Inscribir Windows al ESU | Sí | |

## Carga inicial de datos

- **Productos → Cargar desde Excel** (etapa 1.6, D29): lee un archivo de Excel (.xlsx) o CSV con las columnas Nombre y Precio (obligatorias) y Código, Categoría, Costo, Existencia, Unidad y Mínimo (opcionales). Primero muestra qué productos son nuevos, cuáles ya estaban y qué renglones tienen problemas; solo guarda al confirmar, con respaldo antes. Así el catálogo se prepara desde casa. Archivos de ejemplo en `docs/ejemplos/`.
- **Descargar plantilla** (D34), en la misma pantalla, guarda en Descargas `plantilla-productos.csv` con los encabezados y ningún producto, para llenarla en Excel.
- La lista completa para instalar en la tienda (catálogo, quitar productos de prueba, respaldos, prueba con los usuarios y versión 1.0.0) está en `docs/puesta-en-marcha.md`.
- Alternativa: el modo **"Alta rápida"** con el lector, producto por producto, en la tienda.
