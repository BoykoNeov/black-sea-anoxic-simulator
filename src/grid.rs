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
    /// Precomputed depth-shape functions (pure functions of z, used
    /// every step by physics/biogeochem; caching them avoids several
    /// hundred `exp` calls per step).
    pub shape: Shape,
}

/// Static depth-dependent shape functions of a grid.
#[derive(Debug, Clone, Default)]
pub struct Shape {
    // At interfaces (len n+1).
    pub cil_kz: Vec<f64>,        // exp(-z/70)
    pub rim_kz: Vec<f64>,        // Rim-eddy mixing across the chemocline
    pub shelf_kz: Vec<f64>,      // exp(-z/40)
    pub thermocline: Vec<f64>,   // summer thermocline cap, 22 +/- 16 m
    // At cell centres (len n).
    pub plume: Vec<f64>,         // Bosphorus intrusion rate, 1/yr
    pub peripheral: Vec<f64>,    // peripheral O2 ventilation, 90 +/- 38 m
    pub lateral: Vec<f64>,       // shelf-basin exchange, exp(-z/32)
    pub light_basin: Vec<f64>,   // exp(-0.075 z)
    pub light_shelf: Vec<f64>,   // exp(-0.16 z)
    pub ln_z50: Vec<f64>,        // ln(z/50) for the Martin curve
    pub pycnocline: Vec<f64>,    // particle accumulation, 125 +/- 48 m
    pub shelf_remin: Vec<f64>,   // near-bottom shelf remin, 68 +/- 30 m
}

fn gauss(z: f64, centre: f64, width: f64) -> f64 {
    (-((z - centre) / width).powi(2)).exp()
}

impl Shape {
    fn new(z: &[f64], zf: &[f64]) -> Self {
        let at = |v: &[f64], f: &dyn Fn(f64) -> f64| -> Vec<f64> {
            v.iter().map(|&x| f(x)).collect()
        };
        Shape {
            cil_kz: at(zf, &|z| (-z / 70.0).exp()),
            rim_kz: at(zf, &|z| gauss(z, 175.0, 85.0)),
            shelf_kz: at(zf, &|z| (-z / 40.0).exp()),
            thermocline: at(zf, &|z| gauss(z, 22.0, 16.0)),
            plume: at(z, &|z| 0.0016 * gauss(z, 650.0, 420.0)
                              + 0.0030 * gauss(z, 140.0, 65.0)),
            peripheral: at(z, &|z| gauss(z, 90.0, 38.0)),
            lateral: at(z, &|z| (-z / 32.0).exp()),
            light_basin: at(z, &|z| (-0.075 * z).exp()),
            light_shelf: at(z, &|z| (-0.16 * z).exp()),
            ln_z50: at(z, &|z| (z / 50.0).ln()),
            pycnocline: at(z, &|z| gauss(z, 125.0, 48.0)),
            shelf_remin: at(z, &|z| gauss(z, 68.0, 30.0)),
        }
    }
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
        let shape = Shape::new(&z, &z_face);
        Grid { z, dz, z_face, depth_max: acc, shape }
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
