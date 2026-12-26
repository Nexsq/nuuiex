use super::ast::FunctionDef;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

pub const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode_base64(data: &[u8]) -> String {
    let mut result = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut i = 0;
    while i < data.len() {
        let b1 = data[i];
        let b2 = if i + 1 < data.len() { data[i + 1] } else { 0 };
        let b3 = if i + 2 < data.len() { data[i + 2] } else { 0 };

        let idx1 = b1 >> 2;
        let idx2 = ((b1 & 0b00000011) << 4) | (b2 >> 4);
        let idx3 = ((b2 & 0b00001111) << 2) | (b3 >> 6);
        let idx4 = b3 & 0b00111111;

        result.push(BASE64_ALPHABET[idx1 as usize] as char);
        result.push(BASE64_ALPHABET[idx2 as usize] as char);

        if i + 1 < data.len() {
            result.push(BASE64_ALPHABET[idx3 as usize] as char);
        } else {
            result.push('=');
        }

        if i + 2 < data.len() {
            result.push(BASE64_ALPHABET[idx4 as usize] as char);
        } else {
            result.push('=');
        }
        i += 3;
    }
    result
}

pub fn decode_base64(encoded: &str) -> Result<Vec<u8>, String> {
    let mut result = Vec::with_capacity(encoded.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits_in_buffer = 0;

    for c in encoded.chars() {
        if c == '=' {
            break;
        }
        if c.is_whitespace() {
            continue;
        }
        let val = match c {
            'A'..='Z' => c as u32 - 'A' as u32,
            'a'..='z' => c as u32 - 'a' as u32 + 26,
            '0'..='9' => c as u32 - '0' as u32 + 52,
            '+' => 62,
            '/' => 63,
            _ => return Err(format!("Invalid base64 character: {}", c)),
        };
        buffer = (buffer << 6) | val;
        bits_in_buffer += 6;
        if bits_in_buffer >= 8 {
            bits_in_buffer -= 8;
            result.push((buffer >> bits_in_buffer) as u8);
        }
    }
    Ok(result)
}

pub fn encode_rgba_png(rgba_data: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    use image::ImageEncoder;
    let encoder = image::codecs::png::PngEncoder::new_with_quality(
        &mut cursor,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::NoFilter,
    );

    encoder
        .write_image(rgba_data, w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("Failed to encode image: {}", e))?;

    Ok(cursor.into_inner())
}

pub struct CachedImage {
    pub rgba: image::RgbaImage,
    ordered_t_pixels: OnceLock<Vec<(i32, i32, u8, u8, u8)>>,
}

impl fmt::Debug for CachedImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CachedImage({}x{})",
            self.rgba.width(),
            self.rgba.height()
        )
    }
}

impl CachedImage {
    pub fn from_rgba(rgba: image::RgbaImage) -> Self {
        Self {
            rgba,
            ordered_t_pixels: OnceLock::new(),
        }
    }

    pub fn ordered_template_pixels(&self) -> &[(i32, i32, u8, u8, u8)] {
        self.ordered_t_pixels.get_or_init(|| {
            let img_w = self.rgba.width() as i32;
            let img_h = self.rgba.height() as i32;
            let img_rgba = self.rgba.as_raw();
            let mut t_pixels = Vec::with_capacity((img_w * img_h) as usize);
            for r in 0..img_h {
                for c in 0..img_w {
                    let i_idx = ((r * img_w + c) * 4) as usize;
                    if img_rgba[i_idx + 3] > 128 {
                        t_pixels.push((
                            c,
                            r,
                            img_rgba[i_idx],
                            img_rgba[i_idx + 1],
                            img_rgba[i_idx + 2],
                        ));
                    }
                }
            }
            if t_pixels.len() > 20 {
                let mut ordered = Vec::with_capacity(t_pixels.len());
                let step = t_pixels.len() / 20;
                for i in 0..20 {
                    ordered.push(t_pixels[i * step]);
                }
                for (i, p) in t_pixels.into_iter().enumerate() {
                    if i % step != 0 || i >= 20 * step {
                        ordered.push(p);
                    }
                }
                ordered
            } else {
                t_pixels
            }
        })
    }
}

#[derive(Debug)]
pub struct ImageData {
    pub rgba: OnceLock<Arc<CachedImage>>,
    pub b64: OnceLock<String>,
}

impl ImageData {
    pub fn from_rgba(rgba: image::RgbaImage) -> Self {
        let cell = OnceLock::new();
        let _ = cell.set(Arc::new(CachedImage::from_rgba(rgba)));
        Self {
            rgba: cell,
            b64: OnceLock::new(),
        }
    }

    pub fn from_b64(b64: String) -> Self {
        let cell = OnceLock::new();
        let _ = cell.set(b64);
        Self {
            rgba: OnceLock::new(),
            b64: cell,
        }
    }

    pub fn from_rgba_and_b64(rgba: image::RgbaImage, b64: String) -> Self {
        let rgba_cell = OnceLock::new();
        let _ = rgba_cell.set(Arc::new(CachedImage::from_rgba(rgba)));
        let b64_cell = OnceLock::new();
        let _ = b64_cell.set(b64);
        Self {
            rgba: rgba_cell,
            b64: b64_cell,
        }
    }

    pub fn get_b64(&self) -> &str {
        self.b64
            .get_or_init(|| {
                if let Some(cached) = self.rgba.get() {
                    let w = cached.rgba.width();
                    let h = cached.rgba.height();
                    if let Ok(png) = encode_rgba_png(cached.rgba.as_raw(), w, h) {
                        return encode_base64(&png);
                    }
                }
                String::new()
            })
            .as_str()
    }
}

#[derive(Debug, Clone)]
pub enum Value {
    Number(f64),
    String(String),
    Bool(bool),
    List(Arc<Mutex<Vec<Value>>>),
    Dict(Arc<Mutex<HashMap<Value, Value>>>),
    Function(Arc<FunctionDef>),
    BuiltinEnum(String),
    EnumVariant(String, String, Option<Box<Value>>),
    Image(Arc<ImageData>),
    Nil,
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::List(a), Value::List(b)) => {
                if Arc::ptr_eq(a, b) {
                    return true;
                }
                if let (Ok(a_lock), Ok(b_lock)) = (a.try_lock(), b.try_lock()) {
                    *a_lock == *b_lock
                } else {
                    false
                }
            }
            (Value::Dict(a), Value::Dict(b)) => {
                if Arc::ptr_eq(a, b) {
                    return true;
                }
                if let (Ok(a_lock), Ok(b_lock)) = (a.try_lock(), b.try_lock()) {
                    *a_lock == *b_lock
                } else {
                    false
                }
            }
            (Value::Function(a), Value::Function(b)) => Arc::ptr_eq(a, b),
            (Value::BuiltinEnum(a), Value::BuiltinEnum(b)) => a == b,
            (Value::EnumVariant(e1, v1, i1), Value::EnumVariant(e2, v2, i2)) => {
                e1 == e2 && v1 == v2 && i1 == i2
            }
            (Value::Image(a), Value::Image(b)) => Arc::ptr_eq(a, b) || a.get_b64() == b.get_b64(),
            (Value::Nil, Value::Nil) => true,
            _ => false,
        }
    }
}

impl Eq for Value {}

impl std::hash::Hash for Value {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            Value::Number(n) => {
                state.write_u8(1);
                let bits = if *n == 0.0 {
                    0.0f64.to_bits()
                } else {
                    n.to_bits()
                };
                state.write_u64(bits);
            }
            Value::String(s) => {
                state.write_u8(2);
                s.hash(state);
            }
            Value::Bool(b) => {
                state.write_u8(3);
                b.hash(state);
            }
            Value::List(l) => {
                state.write_u8(4);
                if let Ok(l_lock) = l.try_lock() {
                    for item in l_lock.iter() {
                        item.hash(state);
                    }
                }
            }
            Value::Dict(d) => {
                state.write_u8(5);
                let mut dict_hash = 0u64;
                if let Ok(d_lock) = d.try_lock() {
                    for (k, v) in d_lock.iter() {
                        let mut hasher = std::collections::hash_map::DefaultHasher::new();
                        k.hash(&mut hasher);
                        v.hash(&mut hasher);
                        dict_hash ^= std::hash::Hasher::finish(&hasher);
                    }
                }
                state.write_u64(dict_hash);
            }
            Value::Function(f) => {
                state.write_u8(6);
                state.write_usize(Arc::as_ptr(f) as usize);
            }
            Value::BuiltinEnum(s) => {
                state.write_u8(8);
                s.hash(state);
            }
            Value::EnumVariant(e, v, inner) => {
                state.write_u8(9);
                e.hash(state);
                v.hash(state);
                inner.hash(state);
            }
            Value::Image(img) => {
                state.write_u8(10);
                img.get_b64().hash(state);
            }
            Value::Nil => {
                state.write_u8(7);
            }
        }
    }
}

impl Value {
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Number(n) => *n != 0.0,
            Value::String(s) => !s.is_empty(),
            Value::Bool(b) => *b,
            Value::List(l) => l.try_lock().map(|l| !l.is_empty()).unwrap_or(true),
            Value::Dict(d) => d.try_lock().map(|d| !d.is_empty()).unwrap_or(true),
            Value::Function(_) => true,
            Value::BuiltinEnum(_) | Value::EnumVariant(..) | Value::Image(_) => true,
            Value::Nil => false,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Number(n) => write!(f, "{}", n),
            Value::String(s) => write!(f, "{}", s),
            Value::Bool(b) => write!(f, "{}", if *b { "True" } else { "False" }),
            Value::List(l) => {
                write!(f, "[")?;
                if let Ok(l_lock) = l.try_lock() {
                    for (i, val) in l_lock.iter().enumerate() {
                        if i > 0 {
                            write!(f, ", ")?;
                        }
                        if let Value::String(s) = val {
                            write!(f, "\"{}\"", s)?;
                        } else {
                            write!(f, "{}", val)?;
                        }
                    }
                } else {
                    write!(f, "...")?;
                }
                write!(f, "]")
            }
            Value::Dict(d) => {
                write!(f, "{{")?;
                if let Ok(d_lock) = d.try_lock() {
                    for (i, (k, v)) in d_lock.iter().enumerate() {
                        if i > 0 {
                            write!(f, ", ")?;
                        }
                        if let Value::String(s) = k {
                            write!(f, "\"{}\": ", s)?;
                        } else {
                            write!(f, "{}: ", k)?;
                        }
                        if let Value::String(s) = v {
                            write!(f, "\"{}\"", s)?;
                        } else {
                            write!(f, "{}", v)?;
                        }
                    }
                } else {
                    write!(f, "...")?;
                }
                write!(f, "}}")
            }
            Value::Function(func) => write!(f, "<function {}>", func.name),
            Value::BuiltinEnum(s) => write!(f, "{}", s),
            Value::EnumVariant(e, v, inner) => {
                if e == "Color" {
                    write!(f, "{{Color:{}}}", v)
                } else if e == "Background" {
                    write!(f, "{{Background:{}}}", v)
                } else if e == "Modifier" {
                    write!(f, "{{Modifier:{}}}", v)
                } else if e == "Image" {
                    write!(f, "{}", v)
                } else if let Some(i) = inner {
                    write!(f, "{}::{}({})", e, v, i)
                } else {
                    write!(f, "{}::{}", e, v)
                }
            }
            Value::Image(img) => write!(f, "{}", img.get_b64()),
            Value::Nil => write!(f, "None"),
        }
    }
}
