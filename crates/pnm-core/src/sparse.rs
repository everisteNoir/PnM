//! Sparse linear algebra for the constraint solver: a constraint names a few points, so nearly every entry of the
//! Jacobian of a large figure is zero, and the work stays in step with the size of the figure.

use std::collections::BTreeSet;

/// One row of a Jacobian: the unknowns with an entry, each once, and their entries.
pub(crate) type Row = Vec<(usize, f64)>;

const NONE: usize = usize::MAX;

/// The normal equations `(JᵀJ + λI) δ = b` of a Jacobian whose rows always name the same unknowns. With `each` unknowns to a
/// point, point `i` owns those from `each · i` on.
pub(crate) struct Normal {
    /// Where each unknown stands in the order of elimination.
    place: Vec<usize>,
    /// The upper triangle of `JᵀJ` in that order, column by column, the entries of a column by row.
    starts: Vec<usize>,
    rows: Vec<usize>,
    values: Vec<f64>,
    /// The next unknown whose elimination each one's reaches, and where its column of the factor begins.
    parent: Vec<usize>,
    factor_starts: Vec<usize>,
}

impl Normal {
    /// `joined` lists the points that each constraint names.
    pub(crate) fn new(points: usize, each: usize, joined: &[Vec<usize>]) -> Self {
        let of = |point: usize| each * point..each * (point + 1);
        let mut near = vec![BTreeSet::new(); points];
        for group in joined {
            for a in group {
                near[*a].extend(group.iter().copied().filter(|b| b != a));
            }
        }
        let place: Vec<usize> = least_first(near.clone()).into_iter().flat_map(of).collect();
        let n = each * points;
        let mut columns: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (a, others) in near.iter().enumerate() {
            for p in of(a) {
                for q in others.iter().chain([&a]).flat_map(|b| of(*b)) {
                    if place[q] <= place[p] {
                        columns[place[p]].push(place[q]);
                    }
                }
            }
        }
        let mut starts = vec![0];
        for column in &mut columns {
            column.sort_unstable();
            starts.push(starts[starts.len() - 1] + column.len());
        }
        let rows = columns.concat();
        let (mut parent, mut seen, mut counts) = (vec![NONE; n], vec![NONE; n], vec![0; n]);
        for k in 0..n {
            seen[k] = k;
            for row in &rows[starts[k]..starts[k + 1]] {
                let mut i = *row;
                while seen[i] != k {
                    if parent[i] == NONE {
                        parent[i] = k;
                    }
                    counts[i] += 1;
                    seen[i] = k;
                    i = parent[i];
                }
            }
        }
        let mut factor_starts = vec![0];
        for count in counts {
            factor_starts.push(factor_starts[factor_starts.len() - 1] + count);
        }
        Self {
            place,
            values: vec![0.0; rows.len()],
            starts,
            rows,
            parent,
            factor_starts,
        }
    }

    /// Takes the Jacobian whose normal equations are to be solved.
    pub(crate) fn set<'a>(&mut self, jacobian: impl Iterator<Item = &'a Row>) {
        self.values.fill(0.0);
        for row in jacobian {
            for (p, a) in row {
                let column = self.place[*p];
                let (from, to) = (self.starts[column], self.starts[column + 1]);
                for (q, b) in row {
                    if self.place[*q] <= column {
                        if let Ok(at) = self.rows[from..to].binary_search(&self.place[*q]) {
                            self.values[from + at] += a * b;
                        }
                    }
                }
            }
        }
    }

    /// `δ`, by an `LDLᵀ` factorization; `None` where rounding has left no positive pivot.
    pub(crate) fn solve(&self, lambda: f64, b: &[f64]) -> Option<Vec<f64>> {
        let n = b.len();
        let size = self.factor_starts[n];
        let (mut l_rows, mut l) = (vec![0; size], vec![0.0; size]);
        let mut ends = self.factor_starts[..n].to_vec();
        let (mut d, mut y) = (vec![0.0; n], vec![0.0; n]);
        let (mut seen, mut path, mut order) = (vec![NONE; n], Vec::new(), Vec::new());
        for k in 0..n {
            // The unknowns before this one that its row of the factor reaches, each after those it depends on.
            seen[k] = k;
            order.clear();
            for at in self.starts[k]..self.starts[k + 1] {
                let mut i = self.rows[at];
                y[i] += self.values[at];
                while seen[i] != k {
                    path.push(i);
                    seen[i] = k;
                    i = self.parent[i];
                }
                order.extend(path.drain(..).rev());
            }
            let mut pivot = y[k] + lambda;
            y[k] = 0.0;
            for i in order.iter().rev().copied() {
                let value = std::mem::take(&mut y[i]);
                for at in self.factor_starts[i]..ends[i] {
                    y[l_rows[at]] -= l[at] * value;
                }
                let entry = value / d[i];
                pivot -= entry * value;
                l_rows[ends[i]] = k;
                l[ends[i]] = entry;
                ends[i] += 1;
            }
            if pivot.is_nan() || pivot <= 0.0 {
                return None;
            }
            d[k] = pivot;
        }
        let mut x = vec![0.0; n];
        for (p, value) in b.iter().enumerate() {
            x[self.place[p]] = *value;
        }
        for k in 0..n {
            for at in self.factor_starts[k]..ends[k] {
                x[l_rows[at]] -= l[at] * x[k];
            }
        }
        for k in (0..n).rev() {
            x[k] /= d[k];
            for at in self.factor_starts[k]..ends[k] {
                x[k] -= l[at] * x[l_rows[at]];
            }
        }
        x.iter()
            .all(|v| v.is_finite())
            .then(|| self.place.iter().map(|at| x[*at]).collect())
    }
}

/// Where each point stands when the point with the fewest neighbours left is always the next to be eliminated, which
/// joins its neighbours to each other: this keeps the factor sparse.
fn least_first(mut near: Vec<BTreeSet<usize>>) -> Vec<usize> {
    let mut place = vec![0; near.len()];
    let mut left: BTreeSet<(usize, usize)> =
        near.iter().enumerate().map(|(i, s)| (s.len(), i)).collect();
    for at in 0..near.len() {
        let Some((_, point)) = left.pop_first() else {
            break;
        };
        place[point] = at;
        let around = std::mem::take(&mut near[point]);
        for a in &around {
            left.remove(&(near[*a].len(), *a));
            near[*a].remove(&point);
            near[*a].extend(around.iter().copied().filter(|b| b != a));
            left.insert((near[*a].len(), *a));
        }
    }
    place
}

/// What must be left of a row of length 1, less the ones before it, for it to add something.
pub(crate) const REST: f64 = 1.0e-6;

/// Which rows, taken in order, are not combinations of the ones before them: what is left of each is more than the
/// share of it given with it. A row no longer than `least` is zero.
pub(crate) fn independent<'a>(
    rows: impl Iterator<Item = (&'a Row, f64)>,
    unknowns: usize,
    least: f64,
) -> Vec<bool> {
    /// Entries below this are what rounding leaves of a zero.
    const NOTHING: f64 = 1.0e-13;
    // Each row that adds something, less the ones before it, scaled so that its largest entry is 1 and stands first.
    let mut kept: Vec<Row> = Vec::new();
    let mut led_by = vec![NONE; unknowns];
    let mut row = vec![0.0; unknowns];
    rows.map(|(entries, share)| {
        let length = entries.iter().map(|(_, v)| v * v).sum::<f64>().sqrt();
        if length <= least {
            return false;
        }
        let mut touched = BTreeSet::new();
        let mut due = BTreeSet::new();
        for (at, value) in entries {
            row[*at] = value / length;
            touched.insert(*at);
            due.extend((led_by[*at] != NONE).then_some(led_by[*at]));
        }
        while let Some(next) = due.pop_first() {
            let by = row[kept[next][0].0];
            for (at, value) in &kept[next] {
                row[*at] -= by * value;
                if touched.insert(*at) && led_by[*at] != NONE {
                    due.insert(led_by[*at]);
                }
            }
        }
        let mut rest: Row = touched
            .into_iter()
            .map(|at| (at, std::mem::take(&mut row[at])))
            .filter(|(at, value)| led_by[*at] == NONE && value.abs() > NOTHING)
            .collect();
        let largest = (0..rest.len()).max_by(|a, b| rest[*a].1.abs().total_cmp(&rest[*b].1.abs()));
        let Some(first) = largest.filter(|i| rest[*i].1.abs() > share) else {
            return false;
        };
        rest.swap(0, first);
        let scale = rest[0].1;
        rest.iter_mut().for_each(|(_, value)| *value /= scale);
        led_by[rest[0].0] = kept.len();
        kept.push(rest);
        true
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ring of points with a few chords: each row names two of them.
    fn rows(points: usize) -> (Vec<Vec<usize>>, Vec<Row>) {
        let pairs = (0..points)
            .map(|i| (i, (i + 1) % points))
            .chain((0..points / 3).map(|i| (i, i + points / 2)));
        pairs
            .enumerate()
            .map(|(n, (a, b))| {
                let angle = 0.7 + 1.3 * n as f64;
                let (x, y) = (angle.cos(), angle.sin());
                let row = vec![(2 * a, x), (2 * a + 1, y), (2 * b, -x), (2 * b + 1, -y)];
                (vec![a, b], row)
            })
            .unzip()
    }

    #[test]
    fn the_sparse_solution_satisfies_the_normal_equations() {
        let points = 24;
        let (joined, rows) = rows(points);
        let mut normal = Normal::new(points, 2, &joined);
        normal.set(rows.iter());
        let b: Vec<f64> = (0..2 * points).map(|i| (i as f64 * 0.9).sin()).collect();
        for lambda in [1.0, 1e-3] {
            let x = normal.solve(lambda, &b).unwrap();
            // JᵀJ x + λ x, one row after the other.
            let mut back: Vec<f64> = x.iter().map(|v| v * lambda).collect();
            for row in &rows {
                let along: f64 = row.iter().map(|(i, v)| v * x[*i]).sum();
                row.iter().for_each(|(i, v)| back[*i] += v * along);
            }
            for (got, wanted) in back.iter().zip(&b) {
                assert!((got - wanted).abs() < 1e-9, "{lambda}: {got} {wanted}");
            }
        }
        // Without damping the ring can still move as a whole, and there is no solution.
        assert!(normal.solve(-1.0, &b).is_none());
    }

    #[test]
    fn a_row_made_of_earlier_ones_adds_nothing() {
        let (_, mut rows) = rows(12);
        let mix: Row = (0..24)
            .map(|at| {
                let of = |row: &Row| row.iter().find(|(i, _)| *i == at).map_or(0.0, |(_, v)| *v);
                (at, 0.5 * of(&rows[2]) - 3.0 * of(&rows[3]) + of(&rows[7]))
            })
            .filter(|(_, v)| *v != 0.0)
            .collect();
        rows.insert(9, mix);
        rows.push(vec![(5, 1e-9)]);
        let adds = independent(rows.iter().map(|r| (r, REST)), 24, 1e-6);
        let not: Vec<usize> = (0..adds.len()).filter(|i| !adds[*i]).collect();
        assert_eq!(not, vec![9, rows.len() - 1]);
        // With a good part asked of it, a row that nearly follows is left out as well.
        let near = [vec![(0, 1.0)], vec![(0, 1.0), (1, 0.01)]];
        assert_eq!(
            independent(near.iter().map(|r| (r, REST)), 2, 0.0),
            [true, true]
        );
        assert_eq!(
            independent(near.iter().map(|r| (r, 0.1)), 2, 0.0),
            [true, false]
        );
    }
}
