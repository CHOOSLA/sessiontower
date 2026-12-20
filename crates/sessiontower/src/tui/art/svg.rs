//! A user-supplied `.svg` outline (contracts/config.md `agents.<id>.art`): the `d` of its
//! first `<path>`, filled even-odd, becomes the mask the renderer extrudes.

/// Pixels on the longer side of the rasterised outline.
const SIZE: usize = 48;

/// Polygons (curves flattened) of an SVG path's `d` attribute.
pub fn parse(d: &str) -> Option<Vec<Vec<(f32, f32)>>> {
    let mut tokens = Vec::new();
    let mut num = String::new();
    let flush = |num: &mut String, tokens: &mut Vec<Token>| -> Option<()> {
        if !num.is_empty() {
            tokens.push(Token::Num(num.parse().ok()?));
            num.clear();
        }
        Some(())
    };
    for c in d.chars() {
        match c {
            c if c.is_ascii_alphabetic() && c != 'e' && c != 'E' => {
                flush(&mut num, &mut tokens)?;
                tokens.push(Token::Cmd(c));
            }
            '-' if !num.is_empty() && !num.ends_with(['e', 'E']) => {
                flush(&mut num, &mut tokens)?;
                num.push(c);
            }
            '.' if num.contains('.') && !num.contains(['e', 'E']) => {
                flush(&mut num, &mut tokens)?;
                num.push(c);
            }
            c if c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E') => num.push(c),
            _ => flush(&mut num, &mut tokens)?,
        }
    }
    flush(&mut num, &mut tokens)?;

    let mut polys: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut current: Vec<(f32, f32)> = Vec::new();
    let (mut x, mut y, mut sx, mut sy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut i = 0;
    let mut cmd = 'M';
    while i < tokens.len() {
        if let Token::Cmd(c) = tokens[i] {
            cmd = c;
            i += 1;
            if matches!(c, 'Z' | 'z') {
                if !current.is_empty() {
                    polys.push(std::mem::take(&mut current));
                }
                x = sx;
                y = sy;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let mut take = |n: usize| -> Option<Vec<f32>> {
            let mut out = Vec::with_capacity(n);
            for _ in 0..n {
                match tokens.get(i)? {
                    Token::Num(v) => out.push(*v),
                    Token::Cmd(_) => return None,
                }
                i += 1;
            }
            Some(out)
        };
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            'M' => {
                let v = take(2)?;
                if current.len() > 1 {
                    polys.push(std::mem::take(&mut current));
                }
                current.clear();
                x = ox + v[0];
                y = oy + v[1];
                sx = x;
                sy = y;
                current.push((x, y));
                // Further pairs after M are line-tos.
                cmd = if rel { 'l' } else { 'L' };
            }
            'L' => {
                let v = take(2)?;
                x = ox + v[0];
                y = oy + v[1];
                current.push((x, y));
            }
            'H' => {
                let v = take(1)?;
                x = if rel { x + v[0] } else { v[0] };
                current.push((x, y));
            }
            'V' => {
                let v = take(1)?;
                y = if rel { y + v[0] } else { v[0] };
                current.push((x, y));
            }
            'C' => {
                let v = take(6)?;
                let p0 = (x, y);
                let (a, b, e) = (
                    (ox + v[0], oy + v[1]),
                    (ox + v[2], oy + v[3]),
                    (ox + v[4], oy + v[5]),
                );
                for step in 1..=12 {
                    let t = step as f32 / 12.0;
                    let u = 1.0 - t;
                    let f = |p0: f32, a: f32, b: f32, e: f32| {
                        u * u * u * p0 + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * e
                    };
                    current.push((f(p0.0, a.0, b.0, e.0), f(p0.1, a.1, b.1, e.1)));
                }
                x = e.0;
                y = e.1;
            }
            'Q' => {
                let v = take(4)?;
                let p0 = (x, y);
                let (a, e) = ((ox + v[0], oy + v[1]), (ox + v[2], oy + v[3]));
                for step in 1..=10 {
                    let t = step as f32 / 10.0;
                    let u = 1.0 - t;
                    let f = |p0: f32, a: f32, e: f32| u * u * p0 + 2.0 * u * t * a + t * t * e;
                    current.push((f(p0.0, a.0, e.0), f(p0.1, a.1, e.1)));
                }
                x = e.0;
                y = e.1;
            }
            _ => return None,
        }
    }
    if current.len() > 1 {
        polys.push(current);
    }
    (!polys.is_empty()).then_some(polys)
}

#[derive(Clone, Copy)]
enum Token {
    Cmd(char),
    Num(f32),
}

/// The even-odd filled mask of the polygons, `SIZE` pixels on the longer side.
pub fn rasterize(polys: &[Vec<(f32, f32)>]) -> Vec<Vec<bool>> {
    let points = polys.iter().flatten();
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in points {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let span = (x1 - x0).max(y1 - y0).max(1e-6);
    let w = (((x1 - x0) / span) * SIZE as f32).ceil().max(1.0) as usize;
    let h = (((y1 - y0) / span) * SIZE as f32).ceil().max(1.0) as usize;
    (0..h)
        .map(|py| {
            let y = y0 + (py as f32 + 0.5) / SIZE as f32 * span;
            (0..w)
                .map(|px| {
                    let x = x0 + (px as f32 + 0.5) / SIZE as f32 * span;
                    let mut inside = false;
                    for poly in polys {
                        for j in 0..poly.len() {
                            let (ax, ay) = poly[j];
                            let (bx, by) = poly[(j + 1) % poly.len()];
                            if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
                                inside = !inside;
                            }
                        }
                    }
                    inside
                })
                .collect()
        })
        .collect()
}

/// The `d` attribute of the first `<path>` in an SVG document.
pub fn first_path(svg: &str) -> Option<&str> {
    let start = svg.find("<path")?;
    let rest = &svg[start..];
    let end = rest.find('>')?;
    let tag = &rest[..end];
    for quote in ['"', '\''] {
        let key = format!(" d={quote}");
        if let Some(i) = tag.find(&key) {
            let value = &tag[i + key.len()..];
            return value.find(quote).map(|j| &value[..j]);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_with_a_hole_rasterises_even_odd() {
        let svg = r#"<svg><path fill="x" d="M0 0H10V10H0Z m3 3 h4 v4 h-4 z"/></svg>"#;
        let polys = parse(first_path(svg).unwrap()).unwrap();
        assert_eq!(polys.len(), 2);
        let mask = rasterize(&polys);
        assert_eq!(mask.len(), 48);
        assert!(mask[2][2]);
        assert!(!mask[24][24], "the hole is empty");
        let curve = parse("M0,0 C5,-5 10,5 10,0 Q5,10 0,0z").unwrap();
        assert!(curve[0].len() > 20);
        assert!(parse("M0 0 X 1").is_none());
    }
}
