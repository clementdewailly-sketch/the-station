//! Chargement d'une image PNG pour les essais.

use std::path::Path;

use station_ocr::Image;

pub fn load(path: &Path) -> Image {
    let mut dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).expect("fichier")));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().expect("PNG");
    let mut buf = vec![0; reader.output_buffer_size().expect("taille")];
    let info = reader.next_frame(&mut buf).expect("image");
    let ch = info.color_type.samples();
    let rgb = buf[..info.buffer_size()].chunks(ch).flat_map(|p| if ch < 3 { [p[0]; 3] } else { [p[0], p[1], p[2]] }).collect();
    Image::new(info.width as usize, info.height as usize, rgb)
}

/// Icône avec sa transparence.
#[allow(dead_code)]
pub fn load_rgba(path: &Path) -> (usize, usize, Vec<u8>) {
    let mut dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).expect("fichier")));
    dec.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = dec.read_info().expect("PNG");
    let mut buf = vec![0; reader.output_buffer_size().expect("taille")];
    let info = reader.next_frame(&mut buf).expect("image");
    assert_eq!(info.color_type.samples(), 4, "icône en gris");
    buf.truncate(info.buffer_size());
    (info.width as usize, info.height as usize, buf)
}
