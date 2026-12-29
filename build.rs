use std::{env, fs, path::PathBuf, process::Command};

fn save_sound() -> Vec<u8> {
    const RATE: u32 = 24_000;
    const FRAMES: u32 = 4_320;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + 2 * FRAMES).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]); // PCM, mono
    wav.extend(RATE.to_le_bytes());
    wav.extend((2 * RATE).to_le_bytes());
    wav.extend([2, 0, 16, 0]); // Block alignment, bits per sample
    wav.extend(b"data");
    wav.extend((2 * FRAMES).to_le_bytes());
    for frame in 0..FRAMES {
        let t = f64::from(frame) / f64::from(RATE);
        let u = f64::from(frame) / f64::from(FRAMES);
        let envelope = (t / 0.012).min(1.0).powi(2) * (1.0 - u).powi(3);
        let phase = std::f64::consts::TAU * (t * 660.0 + 710.0 * t * t);
        let pcm = (7000.0 * envelope * phase.sin()).round() as i16;
        wav.extend(pcm.to_le_bytes());
    }
    wav
}
// 32-bit BGRA icon stored as an uncompressed Windows DIB.
fn icon(n: i32) -> Vec<u8> {
    let mut bytes = vec![];
    for v in [40, n, n * 2, 0x200001, 0, n * n * 4, 0, 0, 0, 0] {
        bytes.extend(v.to_le_bytes());
    }
    for y in (0..n).rev() {
        for x in 0..n {
            let a = (2 * x + 1 - n) as f64 / n as f64;
            let b = (2 * y + 1 - n) as f64 / n as f64;
            let bg = (a.abs() - 0.52).max(0.).hypot((b.abs() - 0.52).max(0.)) <= 0.47;
            let mark = (0.48..0.63).contains(&a.abs()) && b.abs()<0.64
                || (0.49..0.64).contains(&b.abs()) && (0.20..0.63).contains(&a.abs());
            let play = a > -0.19 && a < 0.31 - b.abs() * 1.75;
            bytes.extend(if !bg {
                [0, 0, 0, 0]
            } else if mark || play {
                [189, 227, 145, 255]
            } else {
                [30, 27, 25, 255]
            });
        }
    }
    bytes.resize(bytes.len() + (n * n / 8) as usize, 0);
    bytes
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-link-arg-bin=AstraClip=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bin=AstraClip=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("saved.wav"), save_sound()).unwrap();
    let mut ico = vec![0u8, 0, 1, 0, 3, 0];
    let mut data = Vec::new();
    for n in [32, 64, 128] {
        let frame = icon(n);
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((frame.len() as u32).to_le_bytes());
        ico.extend((54 + data.len() as u32).to_le_bytes());
        data.extend(frame);
    }
    ico.extend(data);
    fs::write(out.join("astra.ico"), ico).unwrap();
    fs::write(out.join("astra.rc"), "1 ICON \"astra.ico\"\n").unwrap();
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join("Windows Kits/10/bin");
    let rc = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    if Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "astra.rc"])
        .status()
        .is_ok_and(|x| x.success())
    {
        println!("cargo:rustc-link-arg-bin=AstraClip={}", out.join("astra.res").display());
    } else {
        println!("cargo:warning=Windows SDK rc.exe unavailable, skipping icon")
    }
}
