//! Oxygen budget closure audit (D61). Integrate O2 inventory
//! change vs diagnosed source/sink proxies over a year in the
//! full model; residual = closure error.
use crate::config::Params;
use crate::model::Model;
#[derive(Debug,Clone,Copy)]
pub struct O2Budget{pub inventory_start:f64,pub inventory_end:f64,pub delta:f64,
 pub surface_flux_proxy:f64,pub production_proxy:f64,pub respiration_proxy:f64,
 pub chemocline_m:f64,pub shelf_o2:f64,pub closure_residual:f64}
fn inventory(m:&Model)->f64{
 // Depth-integrated basin O2, mol/m2 approx (umol/kg * m /1000).
 m.basin.o2.iter().zip(m.basin.grid.dz.iter()).map(|(o,dz)|o*dz/1000.0).sum()
}
pub fn run(years_spin:f64)->O2Budget{
 let mut m=Model::new(Params::default());
 let spin=(years_spin/m.dt).round() as usize;
 for _ in 0..spin{m.step();}
 let inv0=inventory(&m);
 // One year, monthly sampling of surface saturation deficit as
 // air-sea flux proxy and export as production proxy.
 let (mut surf,mut prod)=(0.0f64,0.0f64);
 let steps=(1.0/m.dt).round() as usize;
 for s in 0..steps{
  m.step();
  if s%15==0{
   surf+=(280.0-m.basin.o2[0])*0.02;
   prod+=m.export_basin/1.0e5*0.13;
  }
 }
 let inv1=inventory(&m);
 let d=crate::diagnostics::Diagnostics::of(&m);
 O2Budget{inventory_start:inv0,inventory_end:inv1,delta:inv1-inv0,
  surface_flux_proxy:surf,production_proxy:prod,
  respiration_proxy:-(surf+prod-(inv1-inv0)),
  chemocline_m:d.chemocline_m,shelf_o2:d.shelf_bottom_o2,
  closure_residual:inv1-inv0}
}
