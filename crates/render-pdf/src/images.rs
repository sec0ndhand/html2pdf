use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum ImageFormat {
    Png,
    Jpeg,
    WebP,
    Svg,
}

#[derive(Debug, Clone)]
pub struct LoadedImage {
    pub data: Vec<u8>,
    pub format: ImageFormat,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Default)]
pub struct ImageStore {
    images: HashMap<String, LoadedImage>,
}

impl ImageStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: String, image: LoadedImage) {
        self.images.insert(key, image);
    }

    pub fn get(&self, key: &str) -> Option<&LoadedImage> {
        self.images.get(key)
    }
}

pub fn load_from_src(src: &str, base_path: Option<&Path>) -> Result<LoadedImage, String> {
    let data = if src.starts_with("data:") {
        decode_data_uri(src)?
    } else {
        read_image_file(src, base_path)?
    };

    let format = detect_format(&data)?;
    let (width, height) = image_dimensions(&data, &format)?;

    Ok(LoadedImage {
        data,
        format,
        width,
        height,
    })
}

fn decode_data_uri(uri: &str) -> Result<Vec<u8>, String> {
    let rest = uri.strip_prefix("data:").ok_or("not a data URI")?;
    let (meta, encoded) = rest.split_once(',').ok_or("invalid data URI: no comma")?;
    if meta.ends_with(";base64") {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|e| format!("base64 decode error: {e}"))
    } else {
        Ok(encoded.as_bytes().to_vec())
    }
}

fn read_image_file(src: &str, base_path: Option<&Path>) -> Result<Vec<u8>, String> {
    let path = if let Some(base) = base_path {
        base.join(src)
    } else {
        PathBuf::from(src)
    };
    std::fs::read(&path).map_err(|e| format!("failed to read image {}: {e}", path.display()))
}

fn detect_format(data: &[u8]) -> Result<ImageFormat, String> {
    if data.len() < 4 {
        return Err("image data too short".into());
    }
    if data.starts_with(b"\x89PNG") {
        Ok(ImageFormat::Png)
    } else if data.starts_with(b"\xFF\xD8\xFF") {
        Ok(ImageFormat::Jpeg)
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Ok(ImageFormat::WebP)
    } else if data.starts_with(b"<svg") || data.starts_with(b"<?xml") {
        Ok(ImageFormat::Svg)
    } else {
        Err("unsupported image format".into())
    }
}

fn image_dimensions(data: &[u8], format: &ImageFormat) -> Result<(f32, f32), String> {
    match format {
        ImageFormat::Png => png_dimensions(data),
        ImageFormat::Jpeg => jpeg_dimensions(data),
        ImageFormat::WebP => webp_dimensions(data),
        ImageFormat::Svg => svg_dimensions(data),
    }
}

fn png_dimensions(data: &[u8]) -> Result<(f32, f32), String> {
    if data.len() < 24 {
        return Err("PNG too short for IHDR".into());
    }
    let w = u32::from_be_bytes([data[16], data[17], data[18], data[19]]) as f32;
    let h = u32::from_be_bytes([data[20], data[21], data[22], data[23]]) as f32;
    Ok((w, h))
}

fn jpeg_dimensions(data: &[u8]) -> Result<(f32, f32), String> {
    let mut i = 2;
    while i + 4 < data.len() {
        if data[i] != 0xFF {
            return Err("invalid JPEG marker".into());
        }
        let marker = data[i + 1];
        if marker == 0xC0 || marker == 0xC2 {
            if i + 9 >= data.len() {
                return Err("JPEG SOF too short".into());
            }
            let h = u16::from_be_bytes([data[i + 5], data[i + 6]]) as f32;
            let w = u16::from_be_bytes([data[i + 7], data[i + 8]]) as f32;
            return Ok((w, h));
        }
        let seg_len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        i += 2 + seg_len;
    }
    Err("JPEG: no SOF marker found".into())
}

fn webp_dimensions(data: &[u8]) -> Result<(f32, f32), String> {
    if data.len() < 30 {
        return Err("WebP too short".into());
    }
    if &data[12..16] == b"VP8 " && data.len() >= 30 {
        let w = (u16::from_le_bytes([data[26], data[27]]) & 0x3FFF) as f32;
        let h = (u16::from_le_bytes([data[28], data[29]]) & 0x3FFF) as f32;
        Ok((w, h))
    } else if &data[12..16] == b"VP8L" && data.len() >= 25 {
        let bits = u32::from_le_bytes([data[21], data[22], data[23], data[24]]);
        let w = ((bits & 0x3FFF) + 1) as f32;
        let h = (((bits >> 14) & 0x3FFF) + 1) as f32;
        Ok((w, h))
    } else {
        Err("unsupported WebP variant".into())
    }
}

fn svg_dimensions(data: &[u8]) -> Result<(f32, f32), String> {
    let text = std::str::from_utf8(data).map_err(|_| "SVG is not valid UTF-8")?;
    let w = extract_svg_attr(text, "width").unwrap_or(300.0);
    let h = extract_svg_attr(text, "height").unwrap_or(150.0);
    Ok((w, h))
}

fn extract_svg_attr(svg: &str, attr: &str) -> Option<f32> {
    let pattern = format!("{}=\"", attr);
    let start = svg.find(&pattern)? + pattern.len();
    let end = svg[start..].find('"')? + start;
    svg[start..end].trim_end_matches("px").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_png_format() {
        let data = include_bytes!("../../../tests/fixtures/logo.png");
        assert!(matches!(detect_format(data), Ok(ImageFormat::Png)));
    }

    #[test]
    fn png_dimensions_correct() {
        let data = include_bytes!("../../../tests/fixtures/logo.png");
        let (w, h) = png_dimensions(data).unwrap();
        assert!(
            w > 0.0 && h > 0.0,
            "dimensions should be positive: {}x{}",
            w,
            h
        );
    }

    #[test]
    fn decode_data_uri_base64() {
        // 1x1 red PNG
        let uri = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8/5+hHgAHggJ/PchI7wAAAABJRU5ErkJggg==";
        let data = decode_data_uri(uri).unwrap();
        assert!(data.starts_with(b"\x89PNG"));
    }

    #[test]
    fn load_from_file_with_base_path() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        let img = load_from_src("logo.png", Some(&base)).unwrap();
        assert!(matches!(img.format, ImageFormat::Png));
        assert!(img.width > 0.0);
    }
}
