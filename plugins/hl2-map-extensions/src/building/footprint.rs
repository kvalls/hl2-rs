//! A room's footprint, which may bend both ways: checked, and split into the convex parts that
//! cuts, floors, ceilings and slabs are made of.

use glam::Vec2;

fn edges(p: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}

/// Whether a counterclockwise polygon turns left, or goes straight, at every corner.
pub(crate) fn convex(p: &[Vec2]) -> bool {
    let n = p.len();
    (0..n).all(|i| {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        (b - a).perp_dot(c - b) >= -1e-3
    })
}

fn cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    side(a, b, c) * side(a, b, d) <= 0. && side(c, d, a) * side(c, d, b) <= 0.
}

pub(crate) fn checked(room: &crate::layout::Room) -> Result<Vec<Vec2>, String> {
    let p: Vec<_> = room.outline.iter().copied().map(Vec2::from).collect();
    if p.is_empty() {
        return Ok(p);
    }
    if !(3..=64).contains(&p.len())
        || p.iter().copied().reduce(Vec2::min) != Some(room.min.into())
        || p.iter().copied().reduce(Vec2::max) != Some(room.max.into())
    {
        return Err("outline needs 3 to 64 points spanning min and max".into());
    }
    let n = p.len();
    let lines: Vec<_> = edges(&p).collect();
    let area: f32 = lines
        .iter()
        .map(|&(a, b)| (a - p[0]).perp_dot(b - p[0]))
        .sum();
    let short = lines.iter().any(|(a, b)| a.distance(*b) < 1.);
    // A corner that folds back has no room for the walls at it.
    let spike = (0..n).any(|i| {
        let into = (p[(i + 1) % n] - p[i]).normalize_or_zero();
        let on = (p[(i + 2) % n] - p[(i + 1) % n]).normalize_or_zero();
        into.dot(on) < -0.9
    });
    let meets = (0..n).any(|i| {
        let others = (i + 2..n).filter(|&j| (j + 1) % n != i);
        others.into_iter().any(|j| {
            let ((a, b), (c, d)) = (lines[i], lines[j]);
            cross(a, b, c, d)
        })
    });
    if area <= 0. || short || spike || meets {
        return Err(
            "outline must go counterclockwise round distinct corners without crossing or folding back"
                .into(),
        );
    }
    Ok(p)
}

/// Whether `a b c` is an ear of the polygon left: a left turn with no other corner inside.
fn ear(p: &[Vec2], left: &[usize], [a, b, c]: [usize; 3]) -> bool {
    let (x, y, z) = (p[a], p[b], p[c]);
    let turn = |from: Vec2, to: Vec2, at: Vec2| (to - from).perp_dot(at - from);
    turn(x, y, z) > 0.
        && left.iter().all(|&i| {
            [a, b, c].contains(&i)
                || turn(x, y, p[i]) < 0.
                || turn(y, z, p[i]) < 0.
                || turn(z, x, p[i]) < 0.
        })
}

/// Two parts as one, if they share an edge and stay convex.
fn merged(p: &[Vec2], a: &[usize], b: &[usize]) -> Option<Vec<usize>> {
    for i in 0..a.len() {
        let (from, to) = (a[i], a[(i + 1) % a.len()]);
        let Some(j) = (0..b.len()).find(|&j| b[j] == to && b[(j + 1) % b.len()] == from) else {
            continue;
        };
        let one = (1..=a.len()).map(|k| a[(i + k) % a.len()]);
        let two = (2..b.len()).map(|k| b[(j + k) % b.len()]);
        let all: Vec<usize> = one.chain(two).collect();
        let points: Vec<Vec2> = all.iter().map(|&i| p[i]).collect();
        return convex(&points).then_some(all);
    }
    None
}

/// Convex parts that fill the polygon; a convex one is its own.
pub(crate) fn parts(p: &[Vec2]) -> Vec<Vec<Vec2>> {
    if p.len() < 4 || convex(p) {
        return vec![p.to_vec()];
    }
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut parts: Vec<Vec<usize>> = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let at = |i: usize| [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
        let Some(i) = (0..n).find(|&i| ear(p, &left, at(i))) else {
            break;
        };
        parts.push(at(i).to_vec());
        left.remove(i);
    }
    parts.push(left);
    let mut i = 0;
    while i < parts.len() {
        let next = (i + 1..parts.len()).find_map(|j| Some((j, merged(p, &parts[i], &parts[j])?)));
        match next {
            Some((j, all)) => {
                parts[i] = all;
                parts.remove(j);
            }
            None => i += 1,
        }
    }
    let points = |part: Vec<usize>| part.into_iter().map(|i| p[i]).collect();
    parts.into_iter().map(points).collect()
}

#[cfg(test)]
mod tests {
    use super::{convex, parts};
    use glam::Vec2;

    fn area(p: &[Vec2]) -> f32 {
        let pairs = p.iter().zip(p.iter().cycle().skip(1));
        pairs.map(|(a, b)| a.perp_dot(*b)).sum::<f32>() / 2.
    }

    #[test]
    fn a_bent_footprint_splits_into_convex_parts_of_the_same_area() {
        let s = [
            [0., 0.],
            [100., 0.],
            [80., 50.],
            [100., 100.],
            [0., 100.],
            [20., 50.],
        ];
        let s: Vec<Vec2> = s.into_iter().map(Vec2::from).collect();
        let split = parts(&s);
        assert!(split.len() > 1 && split.iter().all(|p| convex(p)));
        assert!((split.iter().map(|p| area(p)).sum::<f32>() - area(&s)).abs() < 0.1);
    }
}
