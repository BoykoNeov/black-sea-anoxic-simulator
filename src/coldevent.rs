//! Deep-water formation / cold-event game core (D65): winter
//! severity + freshwater controls, storm events, chemocline and
//! CIL response vs baseline; score for ventilating without
//! destroying shelf habitat (shelf O2 in target band).
use crate::config::Params;
use crate::diagnostics::Diagnostics;
use crate::events::{schedule,EventParams};
use crate::model::Model;
#[derive(Debug,Clone,Copy)]
pub struct ColdParams{pub severity:f64,pub freshwater:f64,pub years:f64,pub seed:u64}
impl Default for ColdParams{fn default()->Self{ColdParams{severity:1.6,freshwater:1.0,years:6.0,seed:7}}}
#[derive(Debug,Clone,Copy)]
pub struct ColdYear{pub year:f64,pub chemocline_m:f64,pub shelf_o2:f64,pub cil_temp:f64}
#[derive(Debug,Clone)]
pub struct ColdRun{pub years:Vec<ColdYear>,pub baseline_chemocline:f64,pub final_chemocline:f64,pub min_cil_temp:f64,pub score:f64}
fn leg(p:&ColdParams,with_events:bool)->Vec<ColdYear>{
 let mut params=Params::default();
 // More river water brings nutrients and freshens the surface, which
 // makes the halocline harder to mix through.
 params.nutrient*=p.freshwater;
 params.surface_sal-=0.9*(p.freshwater-1.0);
 let mut m=Model::new(params);
 let spin=(40.0/m.dt).round() as usize;
 for _ in 0..spin{m.step();}
 if with_events{
  let ep=EventParams{rate_per_year:6.0*p.severity,intensity:p.severity,
   years:p.years,seed:p.seed,..Default::default()};
  m.events=schedule(&ep).iter().map(|e|(40.0+e.start,e.duration_days/365.25,e.intensity)).collect();
 }
 let mut out=Vec::new();let mut next=0.72;
 let steps=(p.years/m.dt).round() as usize;
 for _ in 0..steps{m.step();let t=m.year-40.0;
  if t>=next{let d=Diagnostics::of(&m);
   out.push(ColdYear{year:t.floor(),chemocline_m:d.chemocline_m,shelf_o2:d.shelf_bottom_o2,cil_temp:d.cil_core_temp});
   next+=1.0;}}
 out
}
pub fn run(p:&ColdParams)->ColdRun{
 let mut legs=crate::par::par_map(2,|i|leg(p,i==1));
 let ev=legs.pop().unwrap();let base=legs.pop().unwrap();
 let base_chem=base.last().map(|y|y.chemocline_m).unwrap_or(0.0);
 let fin=ev.last().map(|y|y.chemocline_m).unwrap_or(0.0);
 let min_cil=ev.iter().map(|y|y.cil_temp).fold(f64::INFINITY,f64::min);
 let shelf=ev.last().map(|y|y.shelf_o2).unwrap_or(0.0);
 // Score: chemocline deepening rewarded, shelf O2 target 90-220.
 let shelf_pen=if shelf<90.0{(90.0-shelf)*2.0}else if shelf>220.0{(shelf-220.0)*1.0}else{0.0};
 let score=((fin-base_chem)*12.0+200.0-shelf_pen).clamp(0.0,500.0);
 ColdRun{years:ev,baseline_chemocline:base_chem,final_chemocline:fin,min_cil_temp:min_cil,score}
}
