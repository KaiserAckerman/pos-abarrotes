//! Escáner (fase 2.6, D42 y D46). Escanea una hoja a la vez. Primero con el
//! sistema de escáneres de Windows (`winrt`, el mismo de la app Escáner de
//! Windows) y, si ahí no hay escáner o no se puede, con WIA (Windows Image
//! Acquisition) a través de PowerShell y el objeto COM `WIA.DeviceManager`.
//! No hay que instalar nada. Cada hoja queda como JPEG en una carpeta de
//! trabajo; al terminar, las hojas se juntan en un PDF que va a la carpeta de
//! impresiones y aparece en "Por imprimir".
//!
//! Solo funciona en Windows. En otros sistemas `scan_page` dice que no.

#[cfg(windows)]
mod winrt;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

/// Carpeta de trabajo con las hojas escaneadas que todavía no se guardan.
const WORK_FOLDER: &str = "escaneo-en-curso";

/// Resolución de cada hoja (puntos por pulgada). 300 es lo normal para
/// documentos y fotos que se van a imprimir.
pub const DPI: u32 = 300;

/// Cuántas hojas caben en un escaneo.
pub const MAX_PAGES: usize = 50;

/// A color o en grises ("blanco y negro" para la persona).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScanColor {
    Color,
    Gray,
}

impl ScanColor {
    /// Valor de `WIA_IPS_CUR_INTENT`: 1 color, 2 grises (4 sería texto a un
    /// bit, que se ve mal en fotos y sellos).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn wia_intent(self) -> u32 {
        match self {
            ScanColor::Color => 1,
            ScanColor::Gray => 2,
        }
    }
}

/// Una hoja escaneada que espera a guardarse.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedPage {
    /// Nombre del archivo en la carpeta de trabajo (`hoja-001.jpg`).
    pub id: String,
    pub width: u32,
    pub height: u32,
}

/// Un escáner que se puede elegir.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannerInfo {
    pub id: String,
    pub name: String,
    /// Windows lo tiene activado. Que conteste de verdad solo se sabe al
    /// escanear.
    pub ready: bool,
}

/// Los escáneres que Windows conoce. Si no se pueden leer, lista vacía (y
/// al escanear se intenta con WIA).
#[cfg(windows)]
pub fn scanners() -> Vec<ScannerInfo> {
    match winrt::list() {
        Ok(list) => list.into_iter().map(|f| ScannerInfo { id: f.id, name: f.name, ready: f.enabled }).collect(),
        Err(e) => {
            tracing::warn!(error = ?e, "no se pudo leer la lista de escáneres de Windows");
            Vec::new()
        }
    }
}

#[cfg(not(windows))]
pub fn scanners() -> Vec<ScannerInfo> {
    Vec::new()
}

/// El escáner que se va a usar: el elegido si sigue en la lista; si no, el
/// primero activado; si no, el primero.
pub fn pick_scanner<'a>(list: &'a [ScannerInfo], wanted: Option<&str>) -> Option<&'a ScannerInfo> {
    wanted
        .and_then(|w| list.iter().find(|s| s.id == w))
        .or_else(|| list.iter().find(|s| s.ready))
        .or_else(|| list.first())
}

/// Pasa la imagen que dejó el escáner a JPEG (si ya es JPEG, se deja igual).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn to_jpeg(bytes: &[u8]) -> AppResult<Vec<u8>> {
    if jpeg_info(bytes).is_some() {
        return Ok(bytes.to_vec());
    }
    let img = image::load_from_memory(bytes).map_err(|e| {
        tracing::warn!(error = %e, "no se pudo leer la imagen del escáner");
        AppError::User("El escáner regresó una imagen que no se pudo leer. Vuelve a intentarlo.".into())
    })?;
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
    let result = if img.color().has_color() {
        img.to_rgb8().write_with_encoder(encoder)
    } else {
        img.to_luma8().write_with_encoder(encoder)
    };
    result.map_err(|e| {
        tracing::warn!(error = %e, "no se pudo pasar la hoja a JPEG");
        AppError::User("No se pudo guardar la hoja escaneada.".into())
    })?;
    Ok(out)
}

/// Carpeta de trabajo (se crea si no existe).
pub fn work_dir(data_dir: &Path) -> AppResult<PathBuf> {
    let dir = data_dir.join(WORK_FOLDER);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Las hojas que ya están en la carpeta de trabajo, en orden.
pub fn pages(dir: &Path) -> AppResult<Vec<ScannedPage>> {
    let mut out = Vec::new();
    let mut names: Vec<String> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| is_page_name(n))
        .collect();
    names.sort();
    for name in names {
        let bytes = std::fs::read(dir.join(&name))?;
        if let Some(info) = jpeg_info(&bytes) {
            out.push(ScannedPage { id: name, width: info.width, height: info.height });
        }
    }
    Ok(out)
}

fn is_page_name(name: &str) -> bool {
    name.len() == "hoja-000.jpg".len()
        && name.starts_with("hoja-")
        && name.ends_with(".jpg")
        && name[5..8].chars().all(|c| c.is_ascii_digit())
}

/// Ruta de una hoja a partir de su nombre, sin salir de la carpeta.
pub fn page_path(dir: &Path, id: &str) -> AppResult<PathBuf> {
    if !is_page_name(id) {
        return Err(AppError::User("Esa hoja ya no está.".into()));
    }
    let path = dir.join(id);
    if !path.is_file() {
        return Err(AppError::User("Esa hoja ya no está.".into()));
    }
    Ok(path)
}

/// Nombre para la siguiente hoja.
pub fn next_page_path(dir: &Path) -> AppResult<PathBuf> {
    let last = pages(dir)?.last().and_then(|p| p.id[5..8].parse::<u32>().ok()).unwrap_or(0);
    if last as usize >= MAX_PAGES {
        return Err(AppError::User(format!("Un escaneo puede tener hasta {MAX_PAGES} hojas. Guarda este y empieza otro.")));
    }
    Ok(dir.join(format!("hoja-{:03}.jpg", last + 1)))
}

/// Borra las hojas de la carpeta de trabajo (todas, o solo una).
pub fn discard(dir: &Path, only: Option<&str>) -> AppResult<()> {
    match only {
        Some(id) => std::fs::remove_file(page_path(dir, id)?)?,
        None => {
            for p in pages(dir)? {
                let _ = std::fs::remove_file(dir.join(&p.id));
            }
        }
    }
    Ok(())
}

/// Mueve una hoja antes (`delta` negativo) o después en el orden del PDF.
/// El orden es el de los nombres, así que se intercambian los archivos.
pub fn move_page(dir: &Path, id: &str, delta: i32) -> AppResult<()> {
    let list = pages(dir)?;
    let Some(from) = list.iter().position(|p| p.id == id) else {
        return Err(AppError::User("Esa hoja ya no está.".into()));
    };
    let to = (from as i64 + delta as i64).clamp(0, list.len() as i64 - 1) as usize;
    if to == from {
        return Ok(());
    }
    // Se va recorriendo de una en una para que las demás conserven su orden.
    let step: i64 = if to > from { 1 } else { -1 };
    let mut at = from;
    while at != to {
        let next = (at as i64 + step) as usize;
        let (a, b) = (dir.join(&list[at].id), dir.join(&list[next].id));
        let tmp = dir.join("cambiando.tmp");
        std::fs::rename(&a, &tmp)?;
        std::fs::rename(&b, &a)?;
        std::fs::rename(&tmp, &b)?;
        at = next;
    }
    Ok(())
}

/// Recorte de una hoja, en fracciones de su ancho y alto (0 a 1).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Recorta (si se pide) y gira `turns` cuartos de vuelta a la derecha una
/// hoja escaneada, y la vuelve a guardar como JPEG.
pub fn edit_page(path: &Path, turns: u8, crop: Option<Crop>) -> AppResult<()> {
    let bytes = std::fs::read(path)?;
    let mut img = image::load_from_memory(&bytes).map_err(|e| {
        tracing::warn!(error = %e, "no se pudo leer la hoja para cambiarla");
        AppError::User("No se pudo cambiar esta hoja.".into())
    })?;
    if let Some(c) = crop {
        let (w, h) = (img.width() as f64, img.height() as f64);
        let x0 = (c.x.clamp(0.0, 1.0) * w).round() as u32;
        let y0 = (c.y.clamp(0.0, 1.0) * h).round() as u32;
        let x1 = ((c.x + c.w).clamp(0.0, 1.0) * w).round() as u32;
        let y1 = ((c.y + c.h).clamp(0.0, 1.0) * h).round() as u32;
        if x1 <= x0 + 20 || y1 <= y0 + 20 {
            return Err(AppError::User("El recorte es demasiado chico.".into()));
        }
        img = img.crop_imm(x0, y0, x1 - x0, y1 - y0);
    }
    img = match turns % 4 {
        1 => img.rotate90(),
        2 => img.rotate180(),
        3 => img.rotate270(),
        _ => img,
    };
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92);
    let written = if img.color().has_color() { img.to_rgb8().write_with_encoder(encoder) } else { img.to_luma8().write_with_encoder(encoder) };
    written.map_err(|e| {
        tracing::warn!(error = %e, "no se pudo guardar la hoja cambiada");
        AppError::User("No se pudo cambiar esta hoja.".into())
    })?;
    std::fs::write(path, out)?;
    Ok(())
}

/// Archivo donde se escanea la vuelta de una credencial antes de juntarla
/// con el frente (no es una hoja: `pages` no lo lista).
pub const BACK_FILE: &str = "vuelta.jpg";

/// "Credencial de dos lados" (D51): junta en una sola hoja el escaneo del
/// frente (`base`, que se reemplaza) y el de la vuelta (`back`), como cuando
/// se vuelve a meter la misma hoja a la copiadora: de cada punto se queda el
/// más oscuro de los dos. Como la tapa del escáner es blanca, quedan las dos
/// caras, cada una donde se puso en el vidrio.
///
/// Si en la vuelta no se ve nada, o quedó encima del frente, no se junta y
/// se explica qué hacer.
pub fn overlay_page(base: &Path, back: &Path) -> AppResult<()> {
    let read = |path: &Path| {
        image::open(path).map_err(|e| {
            tracing::warn!(error = %e, "no se pudo leer la hoja para juntar las dos caras");
            AppError::User("No se pudo juntar el frente con la vuelta. Vuelve a escanear la vuelta.".into())
        })
    };
    let front = read(base)?;
    let back = read(back)?;
    let color = front.color().has_color() || back.color().has_color();
    let (w, h) = (front.width().max(back.width()), front.height().max(back.height()));
    let a = front.to_rgb8();
    let b = back.to_rgb8();
    let white = image::Rgb([255u8, 255, 255]);
    let at = |img: &image::RgbImage, x: u32, y: u32| if x < img.width() && y < img.height() { *img.get_pixel(x, y) } else { white };
    let luma = |p: image::Rgb<u8>| (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000;

    // Cuánto de la vuelta se ve y cuánto cae encima de lo oscuro del frente.
    // Las orillas del vidrio (a veces salen con una raya oscura) no cuentan.
    const DARK: u32 = 150;
    let (mx, my) = (w / 50, h / 50);
    let (mut dark_a, mut dark_b, mut both) = (0u64, 0u64, 0u64);
    let mut out = image::RgbImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let (pa, pb) = (at(&a, x, y), at(&b, x, y));
            out.put_pixel(x, y, image::Rgb([pa[0].min(pb[0]), pa[1].min(pb[1]), pa[2].min(pb[2])]));
            if x < mx || y < my || x >= w - mx || y >= h - my {
                continue;
            }
            let (da, db) = (luma(pa) < DARK, luma(pb) < DARK);
            dark_a += da as u64;
            dark_b += db as u64;
            both += (da && db) as u64;
        }
    }
    let area = (w as u64) * (h as u64);
    if dark_b * 2000 < area {
        return Err(AppError::User(
            "En la vuelta no se ve nada. Revisa que la credencial esté boca abajo en el vidrio y vuelve a escanear la vuelta.".into(),
        ));
    }
    let smaller = dark_a.min(dark_b).max(1);
    if both * 10 > smaller * 3 {
        return Err(AppError::User(
            "La vuelta quedó encima del frente. Pon la credencial en la otra mitad del vidrio y vuelve a escanear la vuelta.".into(),
        ));
    }

    let mut bytes = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 92);
    let written = if color {
        out.write_with_encoder(encoder)
    } else {
        image::DynamicImage::ImageRgb8(out).to_luma8().write_with_encoder(encoder)
    };
    written.map_err(|e| {
        tracing::warn!(error = %e, "no se pudo guardar la hoja con las dos caras");
        AppError::User("No se pudo juntar el frente con la vuelta.".into())
    })?;
    std::fs::write(base, bytes)?;
    Ok(())
}

/// Lo que se necesita de un JPEG para meterlo a un PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JpegInfo {
    pub width: u32,
    pub height: u32,
    /// 1 = grises, 3 = color (RGB), 4 = CMYK.
    pub components: u8,
}

/// Lee ancho, alto y canales de un JPEG (marcador SOF). `None` si no es JPEG.
pub fn jpeg_info(bytes: &[u8]) -> Option<JpegInfo> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = bytes[i + 1];
        // Rellenos y marcadores sin tamaño.
        if marker == 0xFF || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            i += if marker == 0xFF { 1 } else { 2 };
            continue;
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        let is_sof = matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if is_sof {
            if i + 9 >= bytes.len() {
                return None;
            }
            let height = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            let width = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]) as u32;
            let components = bytes[i + 9];
            return (width > 0 && height > 0).then_some(JpegInfo { width, height, components });
        }
        if marker == 0xDA {
            return None;
        }
        i += 2 + len;
    }
    None
}

/// Junta varios JPEG en un PDF, una hoja por imagen, del tamaño en que se
/// escaneó (`dpi`). Las imágenes van tal cual (DCTDecode), sin volver a
/// comprimir.
pub fn pdf_from_jpegs(images: &[Vec<u8>], dpi: u32) -> AppResult<Vec<u8>> {
    if images.is_empty() {
        return Err(AppError::User("No hay hojas escaneadas.".into()));
    }
    let mut out: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    // Objetos: 1 catálogo, 2 páginas, y por hoja: página, contenido, imagen.
    let n = images.len();
    let page_id = |k: usize| 3 + 3 * k;
    let push_obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
        offsets.push(out.len());
        let id = offsets.len();
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };

    push_obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: Vec<String> = (0..n).map(|k| format!("{} 0 R", page_id(k))).collect();
    push_obj(&mut out, &mut offsets, format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).as_bytes());

    for (k, jpeg) in images.iter().enumerate() {
        let info = jpeg_info(jpeg).ok_or_else(|| AppError::User("Una de las hojas escaneadas está dañada.".into()))?;
        let w = info.width as f64 * 72.0 / dpi as f64;
        let h = info.height as f64 * 72.0 / dpi as f64;
        let (content_id, image_id) = (page_id(k) + 1, page_id(k) + 2);
        push_obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Resources << /XObject << /Im{k} {image_id} 0 R >> >> /Contents {content_id} 0 R >>"
            )
            .as_bytes(),
        );
        let draw = format!("q {w:.2} 0 0 {h:.2} 0 0 cm /Im{k} Do Q");
        push_obj(&mut out, &mut offsets, format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()).as_bytes());
        let (space, decode) = match info.components {
            1 => ("/DeviceGray", ""),
            4 => ("/DeviceCMYK", " /Decode [1 0 1 0 1 0 1 0]"),
            _ => ("/DeviceRGB", ""),
        };
        let mut body = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace {space} /BitsPerComponent 8 /Filter /DCTDecode{decode} /Length {} >>\nstream\n",
            info.width,
            info.height,
            jpeg.len()
        )
        .into_bytes();
        body.extend_from_slice(jpeg);
        body.extend_from_slice(b"\nendstream");
        push_obj(&mut out, &mut offsets, &body);
    }

    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for off in &offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).as_bytes());
    Ok(out)
}

/// Script de PowerShell que escanea una hoja con WIA. Los datos llegan por
/// variables de entorno (nada se arma dentro del texto del script). Escribe
/// `OK` y con qué intento salió, `NODEVICE`, o `ERR:<código>` y el mensaje.
///
/// Hay controladores que no aceptan todo lo que se les pide (por ejemplo, el
/// controlador de Windows para multifuncionales en red o con "Impresión
/// protegida", que no da JPEG ni deja fijar el tamaño). Por eso se intenta
/// de lo más completo a lo más sencillo, con cada parte del escáner (vidrio
/// y alimentador):
/// 1. `full`: color o grises, 300 ppp, tamaño carta y JPEG.
/// 2. `basic`: solo color o grises y 300 ppp, en el formato que dé el escáner.
/// 3. `plain`: como venga, sin cambiar nada (lo que hace la app Escáner de
///    Windows con "Configuración automática").
///
/// Si no sale JPEG se convierte con `WIA.ImageProcess`. Si todo falla se
/// reporta el error del primer intento, que es el más claro. El código se
/// saca de la excepción más interna: PowerShell envuelve el error de COM en
/// otro (0x80131501) y antes eso tapaba el código real de WIA.
#[cfg_attr(not(windows), allow(dead_code))]
const SCAN_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$jpeg = '{B96B3CAE-0728-11D3-9D7B-0000F81EF32E}'
# PowerShell envuelve los errores de COM: el código de WIA está en la
# excepción más interna.
function Get-Code($err) {
  $e = $err.Exception
  while ($e.InnerException) { $e = $e.InnerException }
  return @(('{0:X8}' -f $e.HResult), $e.Message)
}
function Set-WiaProp($item, $id, $value) {
  foreach ($p in $item.Properties) {
    if ($p.PropertyID -eq $id) { try { $p.Value = $value } catch {} ; return }
  }
}
try {
  $dm = New-Object -ComObject WIA.DeviceManager
  $info = $null
  foreach ($d in $dm.DeviceInfos) { if ($d.Type -eq 1) { $info = $d; break } }
  if (-not $info) { Write-Output 'NODEVICE'; exit 0 }
  $dev = $info.Connect()
  $items = @()
  foreach ($it in $dev.Items) { $items += $it }
  if ($items.Count -eq 0) { Write-Output 'NODEVICE'; exit 0 }
  $dpi = [int]$env:POS_SCAN_DPI
  $first = $null
  foreach ($mode in @('full', 'basic', 'plain')) {
    $n = 0
    foreach ($item in $items) {
      $n++
      try {
        if ($mode -ne 'plain') {
          Set-WiaProp $item 6146 ([int]$env:POS_SCAN_INTENT)
          Set-WiaProp $item 6147 $dpi
          Set-WiaProp $item 6148 $dpi
        }
        if ($mode -eq 'full') {
          Set-WiaProp $item 6149 0
          Set-WiaProp $item 6150 0
          Set-WiaProp $item 6151 ([int](8.5 * $dpi))
          Set-WiaProp $item 6152 ([int](11 * $dpi))
          $img = $item.Transfer($jpeg)
        } else {
          $img = $item.Transfer()
        }
        if ($img.FormatID -ne $jpeg) {
          $ip = New-Object -ComObject WIA.ImageProcess
          $ip.Filters.Add($ip.FilterInfos.Item('Convert').FilterID)
          $ip.Filters.Item(1).Properties.Item('FormatID').Value = $jpeg
          $ip.Filters.Item(1).Properties.Item('Quality').Value = 90
          $img = $ip.Apply($img)
        }
        if (Test-Path -LiteralPath $env:POS_SCAN_OUT) { Remove-Item -LiteralPath $env:POS_SCAN_OUT }
        $img.SaveFile($env:POS_SCAN_OUT)
        Write-Output 'OK'
        Write-Output ('intento ' + $mode + ', parte ' + $n + ' de ' + $items.Count)
        exit 0
      } catch {
        $code = Get-Code $_
        if (-not $first) { $first = $code }
        [Console]::Error.WriteLine('intento ' + $mode + ', parte ' + $n + ': ' + $code[0] + ' ' + $code[1])
      }
    }
  }
  Write-Output ('ERR:' + $first[0])
  Write-Output $first[1]
} catch {
  $code = Get-Code $_
  Write-Output ('ERR:' + $code[0])
  Write-Output $code[1]
}
"#;

/// El código de una respuesta `ERR:<código>`.
#[cfg_attr(not(windows), allow(dead_code))]
fn error_code(text: &str) -> Option<u32> {
    text.lines().next()?.trim().strip_prefix("ERR:").and_then(|h| u32::from_str_radix(h.trim(), 16).ok())
}

/// Qué decirle a la persona según lo que contestó el script.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn explain(output: &str) -> Result<(), String> {
    let first = output.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    if first == "OK" {
        return Ok(());
    }
    if first == "NODEVICE" {
        return Err("No se encontró el escáner. Revisa que la multifuncional esté prendida y conectada a la computadora.".into());
    }
    let code = first.strip_prefix("ERR:").and_then(|h| u32::from_str_radix(h, 16).ok());
    Err(match code {
        // Errores de WIA (facilidad 0x21): el número bajo dice qué pasó.
        Some(c) if c >> 16 == 0x8021 => match c & 0xFFFF {
            2 => "Se atoró el papel en el escáner.".into(),
            3 => "No hay hojas en la bandeja del escáner.".into(),
            5 => "El escáner está apagado o desconectado.".into(),
            6 | 13 => "El escáner está ocupado. Si la app Escáner de Windows u otro programa está abierto, ciérralo, espera un momento y vuelve a intentarlo.".into(),
            7 => "El escáner se está calentando. Espera un momento e inténtalo otra vez.".into(),
            8 => "El escáner necesita que alguien lo revise (tapa abierta, papel, etc.).".into(),
            0x21 => "No se encontró el escáner. Revisa que esté prendido y conectado.".into(),
            _ => "El escáner marcó un error. Apágalo, préndelo y vuelve a intentarlo.".into(),
        },
        // El usuario canceló en el cuadro del controlador.
        Some(0x8021_0064) | Some(0x8000_4004) => "Se canceló el escaneo.".into(),
        // Otro error: se muestra el código para que soporte sepa qué pasó.
        Some(0x8007_05B4) => "El escáner tardó demasiado en contestar. Revisa que esté prendido y vuelve a intentarlo.".into(),
        Some(c) => format!(
            "No se pudo escanear (código {c:08X}). Apaga y prende la multifuncional y vuelve a intentarlo; si sigue, avísale a quien te da soporte con este código."
        ),
        None => "No se pudo escanear. Revisa que la multifuncional esté prendida y conectada, y vuelve a intentarlo.".into(),
    })
}

/// Escanea una hoja y la guarda como JPEG en `out`. Tarda (de 10 segundos a
/// un minuto): se llama desde otro hilo. `device` es el escáner elegido en la
/// lista (si no hay, el primero).
///
/// Primero con el sistema de Windows, en un proceso aparte (`helper`), hasta
/// tres veces con unos segundos entre una y otra.
/// Si ahí no hay escáner, o falla con un error que no es del escáner
/// (papel, tapa, ocupado), se intenta con WIA. Si los dos fallan se explica
/// el primer error.
#[cfg(windows)]
pub fn scan_page(out: &Path, color: ScanColor, device: Option<&str>) -> AppResult<()> {
    let list = scanners();
    let mut winrt_error: Option<String> = None;
    if let Some(dev) = pick_scanner(&list, device) {
        let tmp = out.with_extension("tmp");
        // Hasta tres intentos: la multifuncional a veces no está lista para la
        // siguiente hoja justo después de terminar una. Entre intentos se
        // espera un poco y se cambia la forma: vidrio con los ajustes, luego
        // como venga (sin tocar ajustes) y al final el vidrio en PNG, que es
        // lo que hace la app Escáner de Windows.
        let plan = [(0, "vidrio"), (3, "simple"), (5, "png")];
        let mut answer = Err(String::new());
        for (n, (wait, order)) in plan.iter().enumerate() {
            if n > 0 {
                let code = answer.as_ref().err().and_then(|t: &String| error_code(t));
                // Papel, tapa, cancelado: otro intento no lo arregla (ocupado sí).
                if code.is_some_and(|c| winrt::is_device_error(c) && c != 0x8021_0006 && c != 0x8021_000D) {
                    break;
                }
                tracing::info!(intento = n + 1, "se intenta escanear otra vez en {wait} segundos");
                std::thread::sleep(std::time::Duration::from_secs(*wait));
            }
            answer = scan_in_helper(&dev.id, color, &tmp, order);
            match &answer {
                Ok(_) => break,
                Err(text) => tracing::warn!(intento = n + 1, scanner = %dev.name, answer = %text, "falló el escaneo con Windows"),
            }
        }
        let saved = match answer {
            Ok(file) => std::fs::read(&file).map_err(AppError::from).and_then(|b| to_jpeg(&b)).and_then(|jpeg| {
                std::fs::write(out, jpeg)?;
                Ok(())
            }),
            Err(text) => {
                let code = error_code(&text);
                // Errores del escáner (papel, tapa, ocupado, cancelado): WIA
                // no lo arreglaría.
                let first_line = text.lines().next().unwrap_or("").to_string();
                if code.is_some_and(winrt::is_device_error) {
                    let _ = std::fs::remove_dir_all(&tmp);
                    return Err(AppError::User(explain(&first_line).unwrap_err()));
                }
                winrt_error = Some(first_line);
                Ok(())
            }
        };
        let _ = std::fs::remove_dir_all(&tmp);
        saved?;
        if winrt_error.is_none() {
            return Ok(());
        }
    }
    match scan_wia(out, color) {
        Ok(()) => Ok(()),
        Err(wia) => Err(match winrt_error {
            Some(text) => AppError::User(explain(&text).unwrap_err()),
            None => wia,
        }),
    }
}

/// Corre `pos-abarrotes --escanear` y espera (hasta 3 minutos). Regresa el
/// archivo escaneado, o el texto `ERR:<código>`.
#[cfg(windows)]
fn scan_in_helper(id: &str, color: ScanColor, tmp: &Path, order: &str) -> Result<PathBuf, String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::fs::remove_dir_all(tmp);
    std::fs::create_dir_all(tmp).map_err(|e| format!("ERR:FFFFFFFF {e}"))?;
    let exe = std::env::current_exe().map_err(|e| format!("ERR:FFFFFFFF {e}"))?;
    let color_arg = match color {
        ScanColor::Color => "color",
        ScanColor::Gray => "gray",
    };
    let mut child = std::process::Command::new(exe)
        .arg(HELPER_FLAG)
        .args([id, color_arg, &DPI.to_string()])
        .arg(tmp)
        .arg(order)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| {
            tracing::error!(error = ?e, "no se pudo abrir el proceso para escanear");
            "ERR:FFFFFFFF".to_string()
        })?;
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > std::time::Duration::from_secs(180) => {
                let _ = child.kill();
                return Err("ERR:800705B4".into()); // se tardó demasiado
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(200)),
            Err(_) => break,
        }
    }
    let mut text = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut text);
    }
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    match lines.next() {
        Some("OK") => lines.next().map(PathBuf::from).ok_or_else(|| "ERR:80004005".to_string()),
        // Todo el texto (código, mensaje y notas de cada paso) para el registro.
        Some(err) if err.starts_with("ERR:") => Err(text.trim().to_string()),
        _ => Err(format!("ERR:80004005\nrespuesta inesperada: {}", text.trim())),
    }
}

/// Argumento con el que el programa se abre solo para escanear una hoja.
#[cfg_attr(not(windows), allow(dead_code))]
pub const HELPER_FLAG: &str = "--escanear";

/// Lo que hace el programa cuando se abre con `--escanear <id> <color> <ppp>
/// <carpeta>`: escanea una hoja con el sistema de Windows, escribe `OK` y la
/// ruta del archivo, o `ERR:<código>`, y termina. Regresa el código de
/// salida.
#[cfg(windows)]
pub fn helper(args: &[String]) -> i32 {
    let [id, color, dpi, folder, rest @ ..] = args else {
        println!("ERR:80070057");
        return 2;
    };
    let color = if color == "gray" { ScanColor::Gray } else { ScanColor::Color };
    let dpi = dpi.parse().unwrap_or(DPI);
    let order = match rest.first().map(String::as_str) {
        Some("auto") => winrt::Order::AutoFirst,
        Some("simple") => winrt::Order::Plain,
        Some("png") => winrt::Order::FlatbedPng,
        _ => winrt::Order::FlatbedFirst,
    };
    match winrt::scan(id, color, dpi, Path::new(folder), order) {
        Ok(path) => {
            println!("OK");
            println!("{}", path.display());
            0
        }
        Err(f) => {
            println!("ERR:{:08X}", f.error.code().0 as u32);
            println!("{}", f.error.message());
            for note in f.notes {
                println!("nota: {note}");
            }
            1
        }
    }
}

/// El método anterior (D42): WIA por PowerShell.
#[cfg(windows)]
fn scan_wia(out: &Path, color: ScanColor) -> AppResult<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", SCAN_SCRIPT])
        .env("POS_SCAN_OUT", out)
        .env("POS_SCAN_DPI", DPI.to_string())
        .env("POS_SCAN_INTENT", color.wia_intent().to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| {
            tracing::error!(error = ?e, "no se pudo abrir PowerShell para escanear");
            AppError::User("No se pudo usar el escáner en esta computadora.".into())
        })?;
    let text = String::from_utf8_lossy(&output.stdout);
    if let Err(message) = explain(&text) {
        tracing::warn!(output = %text.trim(), stderr = %String::from_utf8_lossy(&output.stderr).trim(), "falló el escaneo con WIA");
        let _ = std::fs::remove_file(out);
        return Err(AppError::User(message));
    }
    tracing::info!(output = %text.trim(), stderr = %String::from_utf8_lossy(&output.stderr).trim(), "hoja escaneada con WIA");
    let bytes = std::fs::read(out)?;
    if jpeg_info(&bytes).is_none() {
        let _ = std::fs::remove_file(out);
        return Err(AppError::User("El escáner no regresó una imagen. Vuelve a intentarlo.".into()));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn scan_page(_out: &Path, _color: ScanColor, _device: Option<&str>) -> AppResult<()> {
    Err(AppError::User("El escáner solo funciona en la computadora de la tienda (Windows).".into()))
}

/// Nombre del PDF: "Escaneo 2026-12-11 10.15.pdf" (fecha y hora de la PC).
pub fn pdf_name(local_stamp: &str) -> String {
    format!("Escaneo {local_stamp}.pdf")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// JPEG mínimo con un marcador SOF0 (no se decodifica, solo se lee).
    fn fake_jpeg(width: u16, height: u16, components: u8) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x0B, 0x08];
        v.extend_from_slice(&height.to_be_bytes());
        v.extend_from_slice(&width.to_be_bytes());
        v.push(components);
        v.extend_from_slice(&[1, 0x11, 0, 0xFF, 0xD9]);
        v
    }

    #[test]
    fn lee_el_tamano_del_jpeg() {
        assert_eq!(jpeg_info(&fake_jpeg(2550, 3300, 3)), Some(JpegInfo { width: 2550, height: 3300, components: 3 }));
        assert_eq!(jpeg_info(&fake_jpeg(10, 20, 1)).unwrap().components, 1);
        assert_eq!(jpeg_info(b"no es jpeg"), None);
    }

    #[test]
    fn junta_las_hojas_en_un_pdf() {
        let pdf = pdf_from_jpegs(&[fake_jpeg(2550, 3300, 3), fake_jpeg(2550, 3300, 1)], 300).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Count 2"));
        assert!(text.contains("/MediaBox [0 0 612.00 792.00]"));
        assert!(text.contains("/DeviceGray") && text.contains("/DeviceRGB"));
        assert!(text.trim_end().ends_with("%%EOF"));
        // La tabla xref apunta a donde empieza cada objeto (en bytes).
        let xref_at: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(pdf[xref_at..].starts_with(b"xref"));
        let table = String::from_utf8_lossy(&pdf[xref_at..]).to_string();
        for (k, line) in table.lines().skip(3).take(8).enumerate() {
            let at: usize = line[..10].parse().unwrap();
            assert!(pdf[at..].starts_with(format!("{} 0 obj", k + 1).as_bytes()));
        }
        assert!(pdf_from_jpegs(&[], 300).is_err());
    }

    #[test]
    fn hojas_en_orden_y_nombres_seguros() {
        let dir = std::env::temp_dir().join(format!("pos-escaneo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = next_page_path(&dir).unwrap();
        assert!(first.ends_with("hoja-001.jpg"));
        std::fs::write(&first, fake_jpeg(100, 200, 3)).unwrap();
        std::fs::write(next_page_path(&dir).unwrap(), fake_jpeg(100, 200, 1)).unwrap();
        std::fs::write(dir.join("otra-cosa.txt"), b"x").unwrap();
        let list = pages(&dir).unwrap();
        assert_eq!(list.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["hoja-001.jpg", "hoja-002.jpg"]);
        assert!(page_path(&dir, "../pos.db").is_err());
        discard(&dir, Some("hoja-001.jpg")).unwrap();
        assert_eq!(pages(&dir).unwrap().len(), 1);
        assert!(next_page_path(&dir).unwrap().ends_with("hoja-003.jpg"));
        discard(&dir, None).unwrap();
        assert!(pages(&dir).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pasa_png_a_jpeg_y_deja_el_jpeg_igual() {
        let mut png = Vec::new();
        image::RgbImage::from_pixel(40, 30, image::Rgb([200, 30, 30]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let jpeg = to_jpeg(&png).unwrap();
        assert_eq!(jpeg_info(&jpeg), Some(JpegInfo { width: 40, height: 30, components: 3 }));
        let mut gray = Vec::new();
        image::GrayImage::from_pixel(10, 20, image::Luma([90]))
            .write_to(&mut std::io::Cursor::new(&mut gray), image::ImageFormat::Png)
            .unwrap();
        assert_eq!(jpeg_info(&to_jpeg(&gray).unwrap()).unwrap().components, 1);
        let mut bmp = Vec::new();
        image::RgbImage::from_pixel(8, 8, image::Rgb([0, 0, 255]))
            .write_to(&mut std::io::Cursor::new(&mut bmp), image::ImageFormat::Bmp)
            .unwrap();
        assert!(jpeg_info(&to_jpeg(&bmp).unwrap()).is_some());
        let same = fake_jpeg(5, 5, 3);
        assert_eq!(to_jpeg(&same).unwrap(), same);
        assert!(to_jpeg(b"basura").is_err());
    }

    fn real_jpeg(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        image::RgbImage::from_pixel(w, h, image::Rgb([10, 200, 10]))
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg)
            .unwrap();
        out
    }

    #[test]
    fn mueve_gira_y_recorta_hojas() {
        let dir = std::env::temp_dir().join(format!("pos-escaneo-orden-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for w in [100u32, 200, 300] {
            std::fs::write(next_page_path(&dir).unwrap(), real_jpeg(w, 400)).unwrap();
        }
        let widths = |d: &Path| pages(d).unwrap().iter().map(|p| p.width).collect::<Vec<_>>();
        // La primera hasta el final.
        move_page(&dir, "hoja-001.jpg", 5).unwrap();
        assert_eq!(widths(&dir), [200, 300, 100]);
        move_page(&dir, "hoja-003.jpg", -1).unwrap();
        assert_eq!(widths(&dir), [200, 100, 300]);
        assert!(move_page(&dir, "hoja-009.jpg", 1).is_err());
        assert!(!dir.join("cambiando.tmp").exists());

        let first = dir.join("hoja-001.jpg");
        edit_page(&first, 1, None).unwrap();
        let p = &pages(&dir).unwrap()[0];
        assert_eq!((p.width, p.height), (400, 200));
        edit_page(&first, 0, Some(Crop { x: 0.25, y: 0.0, w: 0.5, h: 1.0 })).unwrap();
        let p = &pages(&dir).unwrap()[0];
        assert_eq!((p.width, p.height), (200, 200));
        assert!(edit_page(&first, 0, Some(Crop { x: 0.5, y: 0.5, w: 0.01, h: 0.01 })).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Hoja blanca con un rectángulo oscuro (la credencial) en `y0..y1`.
    fn sheet_with_card(y0: u32, y1: u32) -> Vec<u8> {
        let mut img = image::RgbImage::from_pixel(200, 260, image::Rgb([250, 250, 250]));
        for y in y0..y1 {
            for x in 40..160 {
                img.put_pixel(x, y, image::Rgb([30, 60, 120]));
            }
        }
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg).unwrap();
        out
    }

    #[test]
    fn junta_frente_y_vuelta_en_una_hoja() {
        let dir = std::env::temp_dir().join(format!("pos-escaneo-ine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (front, back) = (dir.join("hoja-001.jpg"), dir.join(BACK_FILE));

        // Frente arriba, vuelta abajo: quedan las dos.
        std::fs::write(&front, sheet_with_card(20, 100)).unwrap();
        std::fs::write(&back, sheet_with_card(150, 230)).unwrap();
        overlay_page(&front, &back).unwrap();
        let img = image::open(&front).unwrap().to_luma8();
        assert!(img.get_pixel(100, 60)[0] < 120, "el frente sigue");
        assert!(img.get_pixel(100, 190)[0] < 120, "la vuelta aparece");
        assert!(img.get_pixel(100, 125)[0] > 200, "entre las dos, blanco");
        assert_eq!(pages(&dir).unwrap().len(), 1, "la vuelta no cuenta como hoja");

        // Vuelta encima del frente: no se junta.
        std::fs::write(&front, sheet_with_card(20, 100)).unwrap();
        std::fs::write(&back, sheet_with_card(30, 110)).unwrap();
        assert!(overlay_page(&front, &back).unwrap_err().to_string().contains("encima"));
        // Vuelta en blanco: no se junta.
        std::fs::write(&back, sheet_with_card(0, 0)).unwrap();
        assert!(overlay_page(&front, &back).unwrap_err().to_string().contains("no se ve nada"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn elige_el_escaner() {
        let s = |id: &str, ready: bool| ScannerInfo { id: id.into(), name: id.into(), ready };
        let list = vec![s("apagado", false), s("bueno", true), s("otro", true)];
        assert_eq!(pick_scanner(&list, Some("otro")).unwrap().id, "otro");
        assert_eq!(pick_scanner(&list, Some("ya no")).unwrap().id, "bueno");
        assert_eq!(pick_scanner(&[s("solo", false)], None).unwrap().id, "solo");
        assert!(pick_scanner(&[], None).is_none());
    }

    #[test]
    fn explica_los_errores_del_escaner() {
        assert!(explain("OK\r\n").is_ok());
        assert!(explain("NODEVICE").unwrap_err().contains("No se encontró"));
        assert!(explain("ERR:80210003\nmensaje").unwrap_err().contains("No hay hojas"));
        assert!(explain("ERR:80210006").unwrap_err().contains("ocupado"));
        assert!(explain("").is_err());
        assert!(explain("OK\r\nintento plain, parte 1 de 1").is_ok());
        assert!(explain("ERR:80070057\nEl parámetro no es correcto").unwrap_err().contains("80070057"));
    }
}
