use std::{env, path::PathBuf};

fn parse_xy(s: &str) -> Result<(u32, u32), String> {
    let (x_str, y_str) = s
        .split_once(',')
        .ok_or_else(|| format!("expected coord as x,y; got {s:?}"))?;
    let x: u32 = x_str
        .trim()
        .parse()
        .map_err(|e| format!("invalid x in {s:?}: {e}"))?;
    let y: u32 = y_str
        .trim()
        .parse()
        .map_err(|e| format!("invalid y in {s:?}: {e}"))?;
    Ok((x, y))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let path: PathBuf = args
        .next()
        .ok_or("usage: png_sample <image.png> [x,y ...]")?
        .into();

    let coords: Vec<(u32, u32)> = args
        .map(|s| parse_xy(&s.to_string_lossy()))
        .collect::<Result<_, _>>()
        .map_err(|e| format!("error parsing coords: {e}"))?;

    let img = image::open(&path)
        .map_err(|e| format!("failed to open {}: {e}", path.display()))?
        .to_rgb8();

    let (w, h) = img.dimensions();
    println!("{}: {}x{}", path.display(), w, h);

    let default_coords = [
        (w / 2, 0),
        (w / 2, 1),
        (w / 2, h / 2),
        (w / 2, h.saturating_sub(1)),
        (0, 0),
        (0, h.saturating_sub(1)),
        (w.saturating_sub(1), 0),
        (w.saturating_sub(1), h.saturating_sub(1)),
    ];

    let to_print: Vec<(u32, u32)> = if coords.is_empty() {
        default_coords.to_vec()
    } else {
        coords
    };

    for (x, y) in to_print {
        if x >= w || y >= h {
            println!("({x},{y}) -> out of bounds");
            continue;
        }
        let p = img.get_pixel(x, y);
        println!("({x},{y}) -> rgb=({}, {}, {})", p[0], p[1], p[2]);
    }

    Ok(())
}
