//! Vertical grids. Basin: 5 m cells to 300 m (where the chemocline and
//! Cold Intermediate Layer live), then stretching to 100 m cells in the
//! abyss. Shelf: uniform 2 m cells to 80 m.

#[derive(Debug, Clone)]
pub struct Grid {
    /// Cell-centre depths, m (positive down).
    pub z: Vec<f64>,
    /// Cell thicknesses, m.
    pub dz: Vec<f64>,
    /// Interface depths (len = n+1).
    pub z_face: Vec<f64>,
    pub depth_max: f64,
}

impl Grid {
    fn from_thicknesses(dz: Vec<f64>) -> Self {
        let mut z = Vec::with_capacity(dz.len());
        let mut z_face = vec![0.0];
        let mut acc = 0.0;
        for &h in &dz {
            z.push(acc + 0.5 * h);
            acc += h;
            z_face.push(acc);
        }
        Grid { z, dz, z_face, depth_max: acc }
    }

    pub fn basin() -> Self {
        let mut dz = Vec::new();
        let mut z = 0.0;
        while z < 300.0 { dz.push(5.0); z += 5.0; }
        while z < 1000.0 { dz.push(25.0); z += 25.0; }
        while z < 2200.0 { dz.push(100.0); z += 100.0; }
        Self::from_thicknesses(dz)
    }

    pub fn shelf() -> Self {
        Self::from_thicknesses(vec![2.0; 40]) // 0-80 m
    }

    /// Grid truncated at a given bottom depth (section nodes):
    /// 2 m cells to 80 m, 5 m to 300 m, 25 m to 1000 m, 100 m below.
    pub fn to_depth(depth: f64) -> Self {
        let mut dz = Vec::new();
        let mut z = 0.0;
        while z < depth - 0.5 {
            let h: f64 = if z < 80.0 { 2.0 } else if z < 300.0 { 5.0 }
                    else if z < 1000.0 { 25.0 } else { 100.0 };
            let h = h.min(depth - z);
            dz.push(h);
            z += h;
        }
        Self::from_thicknesses(dz)
    }

    /// Bulgarian coast (Varna/Burgas), 0-44 m.
    pub fn coast() -> Self {
        Self::from_thicknesses(vec![2.0; 22]) // 0-44 m
    }

    pub fn n(&self) -> usize { self.z.len() }

    /// Index of the cell containing depth `depth`.
    pub fn index_at(&self, depth: f64) -> usize {
        match self.z_face.iter().position(|&f| f > depth) {
            Some(i) if i > 0 => i - 1,
            _ => self.n() - 1,
        }
    }

    /// Linear interpolation of a cell-centred field to a depth.
    pub fn interp(&self, field: &[f64], depth: f64) -> f64 {
        if depth <= self.z[0] { return field[0]; }
        for i in 1..self.n() {
            if depth <= self.z[i] {
                let t = (depth - self.z[i - 1]) / (self.z[i] - self.z[i - 1]);
                return field[i - 1] + t * (field[i] - field[i - 1]);
            }
        }
        field[self.n() - 1]
    }
}

/// Hypsometric area fraction of the basin at depth (schematic, from the
/// Black Sea area-depth curve): used for volume-weighted diagnostics.
pub fn basin_area_fraction(z: f64) -> f64 {
    (-z / 850.0).exp() * 0.88 + 0.12
}
