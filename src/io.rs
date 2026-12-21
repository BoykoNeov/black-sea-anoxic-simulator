//! CSV output (std-only, no serde).

use crate::model::Model;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Write as _};
use std::path::Path;

pub fn write_profile_csv(m: &Model, path: &Path) -> io::Result<()> {
    let mut s = String::from("column,depth_m,temp_c,sal_psu,o2_umol_kg,h2s_umol_kg,no3_umol_kg,nh4_umol_kg,po4_umol_kg,mn2_umol_kg,mno2_umol_kg,fe2_umol_kg,feox_umol_kg,dic_umol_kg,alk_umol_kg,ph,s0_umol_kg,ch4_umol_kg,si_umol_kg,zoo_mmol_m3\n");
    for (name, col) in [("basin", &m.basin), ("shelf", &m.shelf)] {
        for i in 0..col.grid.n() {
            let ph = crate::carbonate::solve(col.dic[i], col.alk[i],
                col.temp[i], col.sal[i], col.h2s[i], col.nh4[i]).ph;
            let _ = writeln!(s, "{name},{:.1},{:.3},{:.3},{:.2},{:.2},{:.3},{:.3},{:.3},{:.3},{:.4},{:.3},{:.4},{:.0},{:.0},{:.3},{:.2},{:.2},{:.1},{:.3}",
                col.grid.z[i], col.temp[i], col.sal[i], col.o2[i], col.h2s[i],
                col.no3[i], col.nh4[i], col.po4[i], col.mn2[i], col.mno2[i],
                col.fe2[i], col.feox[i], col.dic[i], col.alk[i], ph, col.s0[i], col.ch4[i], col.si[i], col.zoo[i]);
        }
    }
    File::create(path)?.write_all(s.as_bytes())
}

pub fn write_timeseries_csv(rows: &[(f64, f64, f64, f64)], path: &Path) -> io::Result<()> {
    // (calendar year, chemocline m, September shelf bottom O2, bottom H2S)
    let mut s = String::from("year,chemocline_m,shelf_bottom_o2_sep_umol_kg,bottom_h2s_umol_kg\n");
    for (y, c, shelf, h) in rows {
        let _ = writeln!(s, "{y:.2},{c:.1},{shelf:.2},{h:.2}");
    }
    File::create(path)?.write_all(s.as_bytes())
}
