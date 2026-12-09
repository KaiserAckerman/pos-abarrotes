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
3. **GitHub Actions** compila el instalador de Windows (MSI/NSIS) al crear una etiqueta de versión (`v0.3.0`) y lo publica como Release, junto con el archivo de actualización firmado (`latest.json`).
4. La PC de la tienda detecta la versión nueva con `tauri-plugin-updater`.

### Versionado
- SemVer: `MAJOR.MINOR.PATCH`. PATCH para correcciones, MINOR para funciones nuevas y MAJOR para cambios grandes.
- Mantener un `CHANGELOG.md` en español simple. Las notas de la versión se muestran en el aviso de actualización.

### Repositorio y actualizaciones
- El actualizador necesita descargar los instaladores desde una URL accesible. Si el repo de código es **privado**, opciones:
  - Repo de código privado más un segundo repo **público** solo con los releases (recomendado).
  - Hacer público el proyecto completo.
- Las actualizaciones se firman con un par de llaves de Tauri. La llave privada vive solo en los secrets de GitHub Actions y en un respaldo seguro del desarrollador.
- Sin certificado de firma de código de Windows, SmartScreen mostrará una advertencia en la **primera** instalación. Las actualizaciones posteriores no la muestran.

### Comportamiento del actualizador
- Botón **"Buscar actualizaciones"** en Configuración, más una revisión discreta al abrir el programa.
- **Nunca** se actualiza con una venta abierta.
- Antes de instalar: respaldo automático de la base de datos.
- Tras reiniciar: se aplican las migraciones pendientes. Si una falla, se restaura el respaldo y se avisa.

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
- Alternativa: el modo **"Alta rápida"** con el lector, producto por producto, en la tienda.
