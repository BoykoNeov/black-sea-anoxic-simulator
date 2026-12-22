//! Carbon budget closure (D69): DIC inventory drift vs proxies.
use crate::config::Params;
use crate::diagnostics::Diagnostics;
use crate::model::Model;
#[derive(Debug,Clone,Copy)]
pub struct CarbonBudget{pub dic_start:f64,pub dic_end:f64,pub delta:f64,
 pub surface_ph:f64,pub surface_pco2:f64,pub omega:f64,pub burial_proxy:f64}
fn dic_inv(m:&Model)->f64{m.basin.dic.iter().zip(m.basin.grid.dz.iter()).map(|(c,dz)|c*dz/1000.0).sum()}
pub fn run()->CarbonBudget{
 let mut m=Model::new(Params::default());
 let spin=(60.0/m.dt).round() as usize;for _ in 0..spin{m.step();}
 let d0=dic_inv(&m);let mut burial=0.0;
 let steps=(1.0/m.dt).round() as usize;
 for s in 0..steps{m.step();if s%15==0{burial+=m.export_basin/1.0e7;}}
 let d1=dic_inv(&m);let d=Diagnostics::of(&m);
 CarbonBudget{dic_start:d0,dic_end:d1,delta:d1-d0,surface_ph:d.surface_ph,
  surface_pco2:d.surface_pco2,omega:d.omega_arag_surface,burial_proxy:burial}
}
