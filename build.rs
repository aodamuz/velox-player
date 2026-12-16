use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=native/agc_mft.cpp");

    // Compile the native Media Foundation broadband 0dB AGC/limiter MFT
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .file("native/agc_mft.cpp")
        .flag_if_supported("/EHsc")
        .flag_if_supported("/O2")
        .compile("velox_agc_mft");

    println!("cargo:rustc-link-lib=mfplat");
    println!("cargo:rustc-link-lib=mfuuid");
    println!("cargo:rustc-link-lib=ole32");

    // Generate multi-resolution Windows .ico into OUT_DIR
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let ico_path = out_dir.join("velox.ico");
    let ico_bytes = generate_velox_ico();
    fs::write(&ico_path, ico_bytes).expect("write velox.ico");

    // Embed icon, VERSIONINFO metadata, and Windows 11 application manifest
    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico_path.to_str().unwrap());
    res.set_manifest_file("app.manifest");
    res.set("ProductName", "Velox Player");
    res.set("FileDescription", "Velox Player - Native Windows Media Player");
    res.set("CompanyName", "Velox Media");
    res.set("OriginalFilename", "velox-player.exe");
    res.set("InternalName", "velox-player");
    res.set("LegalCopyright", "MIT License");
    res.compile().expect("compile Windows resources");
}

/// Generates a crisp 32-bit RGBA Windows .ico with 16x16, 32x32, 48x48, and 64x64 sizes.
fn generate_velox_ico() -> Vec<u8> {
    let sizes: &[u32] = &[16, 32, 48, 64];
    let mut images: Vec<Vec<u8>> = Vec::with_capacity(sizes.len());

    for &sz in sizes {
        images.push(render_icon_dib(sz));
    }

    let count = sizes.len() as u16;
    let mut out = Vec::new();
    // ICONDIR header (6 bytes)
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type = 1 (ICO)
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (sizes.len() as u32) * 16u32;
    for (i, &sz) in sizes.iter().enumerate() {
        let dim = if sz >= 256 { 0u8 } else { sz as u8 };
        let byte_len = images[i].len() as u32;
        out.push(dim);
        out.push(dim);
        out.push(0); // color count
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bpp
        out.extend_from_slice(&byte_len.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += byte_len;
    }

    for img in images {
        out.extend_from_slice(&img);
    }
    out
}

fn render_icon_dib(size: u32) -> Vec<u8> {
    let w = size as i32;
    let h = size as i32;
    let and_stride = ((w + 31) / 32) * 4;
    let pixel_bytes = (w * h * 4) as usize;
    let and_bytes = (and_stride * h) as usize;

    let mut buf = Vec::with_capacity(40 + pixel_bytes + and_bytes);
    // BITMAPINFOHEADER (40 bytes)
    buf.extend_from_slice(&40u32.to_le_bytes());
    buf.extend_from_slice(&w.to_le_bytes());
    buf.extend_from_slice(&(h * 2).to_le_bytes()); // doubled height for XOR+AND masks
    buf.extend_from_slice(&1u16.to_le_bytes()); // planes
    buf.extend_from_slice(&32u16.to_le_bytes()); // bit count
    buf.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    buf.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());

    let fsize = size as f32;
    let pad = fsize * 0.08;
    let corner_r = fsize * 0.22;

    // DIBs are stored bottom-up
    for row_rev in 0..h {
        let y = (h - 1 - row_rev) as f32 + 0.5;
        for col in 0..w {
            let x = col as f32 + 0.5;

            // Signed distance to rounded square background
            let half = fsize * 0.5 - pad;
            let cx = (x - fsize * 0.5).abs() - (half - corner_r);
            let cy = (y - fsize * 0.5).abs() - (half - corner_r);
            let dist_bg = cx.max(0.0).hypot(cy.max(0.0)) + cx.max(cy).min(0.0) - corner_r;
            let bg_alpha = (0.5 - dist_bg).clamp(0.0, 1.0);

            // Play triangle inside
            let tx0 = fsize * 0.37;
            let tx1 = fsize * 0.71;
            let ty_mid = fsize * 0.50;
            let ty_half = fsize * 0.22;
            let nx = (x - tx0) / (tx1 - tx0);
            let in_tri = if nx >= 0.0 && nx <= 1.0 {
                let half_span = ty_half * (1.0 - nx);
                let d_vert = (y - ty_mid).abs() - half_span;
                let d_left = tx0 - x;
                d_vert.max(d_left)
            } else if nx < 0.0 {
                (tx0 - x).max((y - ty_mid).abs() - ty_half)
            } else {
                x - tx1
            };
            let tri_alpha = (0.65 - in_tri).clamp(0.0, 1.0);

            // Subtle slate background (#0F172A) with sky-400 border & bright sky-400 play prism
            let border_band = (1.0 - (dist_bg + 0.8).abs()).clamp(0.0, 1.0) * 0.55;
            let mut r = 13.0_f32 + border_band * 43.0;
            let mut g = 19.0_f32 + border_band * 170.0;
            let mut b = 33.0_f32 + border_band * 215.0;

            r = r * (1.0 - tri_alpha) + 56.0 * tri_alpha;
            g = g * (1.0 - tri_alpha) + 189.0 * tri_alpha;
            b = b * (1.0 - tri_alpha) + 248.0 * tri_alpha;

            let a = (bg_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            buf.push(b.round().clamp(0.0, 255.0) as u8);
            buf.push(g.round().clamp(0.0, 255.0) as u8);
            buf.push(r.round().clamp(0.0, 255.0) as u8);
            buf.push(a);
        }
    }

    // AND mask (all 0s since 32-bit alpha channel handles transparency)
    buf.resize(40 + pixel_bytes + and_bytes, 0);
    buf
}
