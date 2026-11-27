//! MNA matrix with row simplification and Crout LU factorization,
//! faithful port of CirSim.java's matrix code.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RowKind {
    Normal,
    Const,
}

// Java RowInfo
#[derive(Clone, Debug)]
pub struct RowInfo {
    pub kind: RowKind,
    pub map_col: isize,
    pub map_row: isize,
    pub value: f64,
    pub drop_row: bool,
    pub rs_changes: bool,
    pub ls_changes: bool,
}

impl RowInfo {
    pub fn new() -> Self {
        RowInfo {
            kind: RowKind::Normal,
            map_col: 0,
            map_row: 0,
            value: 0.0,
            drop_row: false,
            rs_changes: false,
            ls_changes: false,
        }
    }
}

pub struct MatrixState {
    // current (possibly simplified) matrix size
    pub size: usize,
    // original full size (nodes-1 + vs count)
    pub full_size: usize,
    pub a: Vec<f64>, // size*size row-major
    pub rhs: Vec<f64>,
    pub orig: Vec<f64>,
    pub orig_rhs: Vec<f64>,
    pub row_info: Vec<RowInfo>, // full_size entries
    pub perm: Vec<usize>,
    pub needs_map: bool,
}

impl MatrixState {
    pub fn new(full_size: usize) -> Self {
        MatrixState {
            size: full_size,
            full_size,
            a: vec![0.0; full_size * full_size],
            rhs: vec![0.0; full_size],
            orig: vec![0.0; full_size * full_size],
            orig_rhs: vec![0.0; full_size],
            row_info: vec![RowInfo::new(); full_size],
            perm: vec![0; full_size],
            needs_map: false,
        }
    }

    // Java stampMatrix: i,j are 1-based full indices (0 = ground, skipped)
    pub fn stamp_matrix(&mut self, i: usize, j: usize, x: f64) {
        if x.is_infinite() {
            return;
        }
        if i > 0 && j > 0 {
            let (i, j) = if self.needs_map {
                let ri = self.row_info[i - 1].map_row;
                if ri < 0 {
                    return; // dropped row
                }
                let rj = &self.row_info[j - 1];
                if rj.kind == RowKind::Const {
                    self.rhs[ri as usize] -= x * rj.value;
                    return;
                }
                (ri as usize, rj.map_col as usize)
            } else {
                (i - 1, j - 1)
            };
            self.a[i * self.size + j] += x;
        }
    }

    pub fn stamp_right_side(&mut self, i: usize, x: f64) {
        if i > 0 {
            let i = if self.needs_map {
                let r = self.row_info[i - 1].map_row;
                if r < 0 {
                    return;
                }
                r as usize
            } else {
                i - 1
            };
            self.rhs[i] += x;
        }
    }

    pub fn stamp_right_side_changes(&mut self, i: usize) {
        if i > 0 {
            self.row_info[i - 1].rs_changes = true;
        }
    }

    pub fn stamp_non_linear(&mut self, i: usize) {
        if i > 0 {
            self.row_info[i - 1].ls_changes = true;
        }
    }

    // Java simplifyMatrix. Returns Err("Matrix error") on singular-looking rows.
    pub fn simplify(&mut self) -> Result<(), String> {
        let full = self.full_size;
        let mut i: isize = 0;
        while i < full as isize {
            let ii = i as usize;
            let mut qp: isize = -1;
            let mut qv = 0.0f64;
            let re = &self.row_info[ii];
            if re.ls_changes || re.drop_row || re.rs_changes {
                i += 1;
                continue;
            }
            let mut rsadd = 0.0;
            let mut j = 0usize;
            let mut multi = false;
            while j < full {
                let q = self.a[ii * full + j];
                if self.row_info[j].kind == RowKind::Const {
                    rsadd -= self.row_info[j].value * q;
                    j += 1;
                    continue;
                }
                if q == 0.0 {
                    j += 1;
                    continue;
                }
                if qp == -1 {
                    qp = j as isize;
                    qv = q;
                    j += 1;
                    continue;
                }
                multi = true;
                break;
            }
            if !multi {
                if qp == -1 {
                    return Err("Matrix error".to_string());
                }
                let qp = qp as usize;
                if self.row_info[qp].kind != RowKind::Normal {
                    i += 1;
                    continue;
                }
                self.row_info[qp].kind = RowKind::Const;
                self.row_info[qp].value = (self.rhs[ii] + rsadd) / qv;
                self.row_info[ii].drop_row = true;
                i = 0; // start over (Java: i = -1, then loop increments)
                continue;
            }
            i += 1;
        }

        // find size of new matrix
        let mut nn = 0usize;
        for i in 0..full {
            let elt = &mut self.row_info[i];
            if elt.kind == RowKind::Normal {
                elt.map_col = nn as isize;
                nn += 1;
            } else if elt.kind == RowKind::Const {
                elt.map_col = -1;
            }
        }

        let newsize = nn;
        let mut newmatx = vec![0.0; newsize * newsize];
        let mut newrs = vec![0.0; newsize];
        let mut ii = 0usize;
        for i in 0..full {
            if self.row_info[i].drop_row {
                self.row_info[i].map_row = -1;
                continue;
            }
            newrs[ii] = self.rhs[i];
            self.row_info[i].map_row = ii as isize;
            for j in 0..full {
                let rj = &self.row_info[j];
                if rj.kind == RowKind::Const {
                    newrs[ii] -= rj.value * self.a[i * full + j];
                } else {
                    newmatx[ii * newsize + rj.map_col as usize] += self.a[i * full + j];
                }
            }
            ii += 1;
        }

        self.a = newmatx;
        self.rhs = newrs;
        self.size = newsize;
        self.orig = self.a.clone();
        self.orig_rhs = self.rhs.clone();
        self.needs_map = true;
        Ok(())
    }

    // restore orig matrix/rhs (start of each subiteration)
    pub fn restore(&mut self, nonlinear: bool) {
        self.rhs.copy_from_slice(&self.orig_rhs);
        if nonlinear {
            self.a.copy_from_slice(&self.orig);
        }
    }

    // Java lu_factor: Crout's method with partial pivoting.
    // Factorizes self.a in place; returns false if a row is all zeroes.
    pub fn lu_factor(&mut self) -> bool {
        let n = self.size;
        let a = &mut self.a;
        // scan for rows that are all zeroes
        for i in 0..n {
            let mut all_zero = true;
            for j in 0..n {
                if a[i * n + j] != 0.0 {
                    all_zero = false;
                    break;
                }
            }
            if all_zero {
                return false;
            }
        }
        for j in 0..n {
            // upper triangular elements for this column
            for i in 0..j {
                let mut q = a[i * n + j];
                for k in 0..i {
                    q -= a[i * n + k] * a[k * n + j];
                }
                a[i * n + j] = q;
            }
            // lower triangular elements
            let mut largest = 0.0f64;
            let mut largest_row = 0usize;
            for i in j..n {
                let mut q = a[i * n + j];
                for k in 0..j {
                    q -= a[i * n + k] * a[k * n + j];
                }
                a[i * n + j] = q;
                let x = q.abs();
                if x >= largest {
                    largest = x;
                    largest_row = i;
                }
            }
            // pivoting
            if j != largest_row {
                for k in 0..n {
                    let x = a[largest_row * n + k];
                    a[largest_row * n + k] = a[j * n + k];
                    a[j * n + k] = x;
                }
            }
            self.perm[j] = largest_row;
            if a[j * n + j] == 0.0 {
                a[j * n + j] = 1e-18;
            }
            if j != n - 1 {
                let mult = 1.0 / a[j * n + j];
                for i in j + 1..n {
                    a[i * n + j] *= mult;
                }
            }
        }
        true
    }

    // Java lu_solve: solves in place into b.
    pub fn lu_solve(&self, b: &mut [f64]) {
        let n = self.size;
        let a = &self.a;
        // find first nonzero b element
        let mut first = n;
        for i in 0..n {
            let row = self.perm[i];
            let swap = b[row];
            b[row] = b[i];
            b[i] = swap;
            if swap != 0.0 {
                first = i;
                break;
            }
        }
        if first == n {
            return;
        }
        let bi = first;
        for i in first + 1..n {
            let row = self.perm[i];
            let mut tot = b[row];
            b[row] = b[i];
            for j in bi..i {
                tot -= a[i * n + j] * b[j];
            }
            b[i] = tot;
        }
        for i in (0..n).rev() {
            let mut tot = b[i];
            for j in i + 1..n {
                tot -= a[i * n + j] * b[j];
            }
            b[i] = tot / a[i * n + i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lu_3x3() {
        // solve: x + 2y + 3z = 1; 2x + 5y + 3z = 2; x + y + 8z = 3
        // solution: x = -8, y = 7, z = -2  (hand-checked below numerically)
        let mut m = MatrixState::new(3);
        m.a.copy_from_slice(&[1., 2., 3., 2., 5., 3., 1., 1., 8.]);
        let mut b = [1.0, 2.0, 3.0];
        assert!(m.lu_factor());
        m.lu_solve(&mut b);
        // verify by substitution
        let x = b[0];
        let y = b[1];
        let z = b[2];
        assert!((x + 2.0 * y + 3.0 * z - 1.0).abs() < 1e-12);
        assert!((2.0 * x + 5.0 * y + 3.0 * z - 2.0).abs() < 1e-12);
        assert!((x + y + 8.0 * z - 3.0).abs() < 1e-12);
    }

    #[test]
    fn test_simplify_const_row() {
        // [[2,0,0],[0,1,1],[0,1,-1]], rhs [10,2,0].
        // Row 0 has a single nonzero -> col 0 becomes CONST (10/2 = 5) and is
        // dropped. Rows 1 and 2 each have two nonzeros, so they survive.
        // Reduced matrix is [[1,1],[1,-1]], rhs [2,0] -> v1=1, v2=1.
        let mut m = MatrixState::new(3);
        m.a.copy_from_slice(&[2., 0., 0., 0., 1., 1., 0., 1., -1.]);
        m.rhs.copy_from_slice(&[10., 2., 0.]);
        m.simplify().unwrap();
        assert_eq!(m.size, 2);
        assert_eq!(m.row_info[0].kind, RowKind::Const);
        assert!((m.row_info[0].value - 5.0).abs() < 1e-12);
        assert_eq!(m.row_info[1].kind, RowKind::Normal);
        assert_eq!(m.row_info[2].kind, RowKind::Normal);
        assert!(m.lu_factor());
        let mut b = m.rhs.clone();
        m.lu_solve(&mut b);
        assert!((b[0] - 1.0).abs() < 1e-12);
        assert!((b[1] - 1.0).abs() < 1e-12);
    }
}
