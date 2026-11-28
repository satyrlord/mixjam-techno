//! Native screenshot writer. It has no access to projects, sources, or devices.
use eframe::egui;
use std::{io::Write, path::Path};

/// Write a screenshot for an agent. Agents read PNG, not BMP.
pub(super) fn write_png(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    image::save_buffer(
        path,
        image.as_raw(),
        image.width() as u32,
        image.height() as u32,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|error| format!("Cannot save the screenshot: {error}"))
}

pub(super) fn write_bmp(path: &Path, image: &egui::ColorImage) -> std::io::Result<()> {
    let width = image.width() as u32;
    let height = image.height() as u32;
    let bytes = width * height * 4;
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
    // BITMAPFILEHEADER followed by a top-down, uncompressed 32-bit BITMAPINFOHEADER.
    let mut header = [0_u8; 54];
    header[..2].copy_from_slice(b"BM");
    header[2..6].copy_from_slice(&(54 + bytes).to_le_bytes());
    header[10..14].copy_from_slice(&54_u32.to_le_bytes());
    header[14..18].copy_from_slice(&40_u32.to_le_bytes());
    header[18..22].copy_from_slice(&width.to_le_bytes());
    header[22..26].copy_from_slice(&(-(height as i32)).to_le_bytes());
    header[26..28].copy_from_slice(&1_u16.to_le_bytes());
    header[28..30].copy_from_slice(&32_u16.to_le_bytes());
    header[34..38].copy_from_slice(&bytes.to_le_bytes());
    file.write_all(&header)?;
    for color in &image.pixels {
        file.write_all(&[color.b(), color.g(), color.r(), 255])?;
    }
    file.flush()
}
