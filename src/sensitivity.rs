//! Sensitivity tornado audit (D67): one-at-a-time perturbations.
use crate::config::Params;
use crate::diagnostics::Diagnostics;
use crate::model::Model;
#[derive(Debug,Clone)]
pub struct SensRow{pub name:String,pub d_chemocline:f64,pub d_shelf_o2:f64,pub d_h2s:f64}
fn run_diag(p:Params)->(f64,f64,f64){
 let mut m=Model::new(p);
 let steps=(60.0/m.dt).round() as usize;
 for _ in 0..steps{m.step();}
 // advance to September
 let frac=m.year.rem_euclid(1.0);let mut adv=0.72-frac;if adv<0.0{adv+=1.0;}
 let s=(adv/m.dt).round() as usize;for _ in 0..s{m.step();}
 let d=Diagnostics::of(&m);(d.chemocline_m,d.shelf_bottom_o2,d.bottom_h2s)
}
pub fn run()->Vec<SensRow>{
 let base=run_diag(Params::default());
 let mut rows=Vec::new();
 let mut add=|name:&str,mutate:fn(&mut Params)|{
  let mut p=Params::default();mutate(&mut p);
  let r=run_diag(p);
  rows.push(SensRow{name:name.to_string(),d_chemocline:r.0-base.0,d_shelf_o2:r.1-base.1,d_h2s:r.2-base.2});
 };
 add("nutrient +20%",|p|p.nutrient*=1.2);
 add("mixing +20%",|p|p.mixing*=1.2);
 add("bosphorus +20%",|p|p.bosphorus*=1.2);
 add("warming +1C",|p|p.warming+=1.0);
 add("rim +20%",|p|p.rim*=1.2);
 add("mnemiopsis +0.2",|p|p.mnemiopsis=(p.mnemiopsis+0.2).min(1.0));
 add("co2 +100ppm",|p|p.co2_ppm+=100.0);
 rows.sort_by(|a,b|b.d_chemocline.abs().partial_cmp(&a.d_chemocline.abs()).unwrap());
 rows
}
