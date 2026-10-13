//! `cargo xtask ico <out.ico> <in.png>…` and `cargo xtask icns <out.icns> <in.png>…`: pack PNG
//! images into a Windows `.ico` or a macOS `.icns` (run by `packaging/icons.sh`).
//!
//! Both containers store PNG data as is (Windows Vista and macOS 10.7 onwards read it), so no
//! image code is needed: the size comes from each PNG's IHDR chunk.

/// Width and height from a PNG's IHDR chunk; the image must be square.
fn png_size(png: &[u8]) -> Result<u32, String> {
    let header = png.get(..24).filter(|h| h.starts_with(b"\x89PNG\r\n\x1a\n") && &h[12..16] == b"IHDR").ok_or("not a PNG file")?;
    let (w, h) = (u32::from_be_bytes([header[16], header[17], header[18], header[19]]), u32::from_be_bytes([header[20], header[21], header[22], header[23]]));
    if w == h && w > 0 { Ok(w) } else { Err(format!("icon images must be square, got {w}x{h}")) }
}

/// An ICO file: a directory of entries, then the PNGs. 256 px is written as 0.
fn ico(pngs: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let count = u16::try_from(pngs.len()).map_err(|_| "too many images")?;
    let mut out = vec![0, 0, 1, 0];
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * pngs.len();
    for png in pngs {
        let size = png_size(png)?;
        let dim = match size {
            256 => 0,
            s => u8::try_from(s).map_err(|_| format!(".ico images are at most 256 px, got {s}"))?,
        };
        out.extend_from_slice(&[dim, dim, 0, 0, 1, 0, 32, 0]); // size, palette, reserved, planes, bits per pixel
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += png.len();
    }
    pngs.iter().for_each(|png| out.extend_from_slice(png));
    Ok(out)
}

/// An ICNS file: `icns`, the total length, then one `type, length, PNG` element per size.
/// The type says the pixel size; retina variants (`icon_16x16@2x`) are the same pixels as the
/// next size up, so each size is stored once.
fn icns(pngs: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    for png in pngs {
        let kind: &[u8; 4] = match png_size(png)? {
            16 => b"icp4",
            32 => b"icp5",
            64 => b"icp6",
            128 => b"ic07",
            256 => b"ic08",
            512 => b"ic09",
            1024 => b"ic10",
            s => return Err(format!(".icns has no {s} px slot (use 16, 32, 64, 128, 256, 512, 1024)")),
        };
        body.extend_from_slice(kind);
        body.extend_from_slice(&(png.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(png);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// `args` is `<out> <in.png>…`; the container follows `format` (`ico` or `icns`).
pub fn run(format: &str, args: &[String]) -> Result<(), String> {
    let [out, inputs @ ..] = args else {
        return Err(format!("usage: cargo xtask {format} <out.{format}> <in.png>…"));
    };
    if inputs.is_empty() {
        return Err("need at least one PNG".into());
    }
    let pngs = inputs.iter().map(|p| std::fs::read(p).map_err(|e| format!("{p}: {e}"))).collect::<Result<Vec<_>, _>>()?;
    let bytes = if format == "icns" { icns(&pngs)? } else { ico(&pngs)? };
    std::fs::write(out, &bytes).map_err(|e| format!("{out}: {e}"))?;
    println!("{out}: {} images, {} bytes", pngs.len(), bytes.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_png(size: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        v.extend_from_slice(&size.to_be_bytes());
        v.extend_from_slice(&size.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0]);
        v
    }

    #[test]
    fn ico_has_a_directory_then_the_payloads() {
        let (a, b) = (fake_png(16), fake_png(256));
        let file = ico(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(&file[..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(&file[6..8], &[16, 16]);
        assert_eq!(u32::from_le_bytes(file[18..22].try_into().unwrap()), 38);
        assert_eq!(&file[22..24], &[0, 0], "256 px is stored as 0");
        assert_eq!(&file[38..], [a, b].concat());
        assert!(ico(&[fake_png(512)]).is_err());
    }

    #[test]
    fn icns_lengths_cover_the_file() {
        let png = fake_png(128);
        let file = icns(std::slice::from_ref(&png)).unwrap();
        assert_eq!(&file[..4], b"icns");
        assert_eq!(u32::from_be_bytes(file[4..8].try_into().unwrap()) as usize, file.len());
        assert_eq!(&file[8..12], b"ic07");
        assert_eq!(u32::from_be_bytes(file[12..16].try_into().unwrap()) as usize, png.len() + 8);
        assert!(icns(&[fake_png(48)]).is_err());
        assert!(icns(&[b"GIF89a".to_vec()]).is_err());
    }
}
