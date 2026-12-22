//! Noctiluca / gelatinous dynamics (D62): extend food-web idea
//! with Noctiluca scintillans competing for zooplankton food.
#[derive(Debug,Clone,Copy)]
pub struct NoctParams{pub nutrient:f64,pub warming:f64,pub years:f64}
impl Default for NoctParams{fn default()->Self{NoctParams{nutrient:1.0,warming:0.0,years:40.0}}}
#[derive(Debug,Clone,Copy)]
pub struct NoctYear{pub year:f64,pub zoo:f64,pub noctiluca:f64,pub mnemiopsis:f64,pub bloom_peak:f64}
#[derive(Debug,Clone)]
pub struct NoctRun{pub years:Vec<NoctYear>,pub mean_noctiluca:f64,pub bloom_years_frac:f64,pub mean_mnemiopsis:f64}
pub fn run(p:&NoctParams)->NoctRun{
 let (mut zoo,mut noct,mut mnem)=(0.7f64,0.08f64,0.15f64);
 let mut out=Vec::new();
 let months=(p.years*12.0).round() as usize;
 let mut bloom_peak=0.0f64;
 for m in 0..months{
  let frac=(m%12) as f64/12.0;
  let bloom=p.nutrient*(0.55+0.9*(-((frac-0.35)/0.16).powi(2)).exp())
    *(1.0+0.12*p.warming);
  let dt=1.0/12.0;
  let dzoo=(1.6*bloom*zoo*(1.0-zoo/1.4)-0.55*noct*zoo-0.45*mnem*zoo-0.25*zoo)*dt;
  let dnoct=(1.1*zoo*noct*(1.0-noct/1.2)-0.35*noct+0.01*bloom)*dt;
  let dmnem=(0.8*zoo*mnem*(1.0-mnem/1.1)-0.30*mnem-0.25*noct*mnem)*dt;
  zoo=(zoo+dzoo).clamp(0.01,2.0);noct=(noct+dnoct).clamp(0.0,2.0);mnem=(mnem+dmnem).clamp(0.0,2.0);
  bloom_peak=bloom_peak.max(noct);
  if m%12==11{out.push(NoctYear{year:(m/12) as f64,zoo,noctiluca:noct,mnemiopsis:mnem,bloom_peak});bloom_peak=0.0;}
 }
 let n=out.len().max(1) as f64;
 NoctRun{mean_noctiluca:out.iter().map(|y|y.noctiluca).sum::<f64>()/n,
  bloom_years_frac:out.iter().filter(|y|y.bloom_peak>0.45).count() as f64/n,
  mean_mnemiopsis:out.iter().map(|y|y.mnemiopsis).sum::<f64>()/n,years:out}
}
#[cfg(test)]mod tests{use super::*;
#[test]fn nutrient_feeds_noctiluca(){
 let a=run(&NoctParams::default());
 let b=run(&NoctParams{nutrient:1.85,..Default::default()});
 assert!(b.mean_noctiluca>=a.mean_noctiluca);}}
