//! Varna Lake detailed seasonal mode (D70): two-layer lake box
//! with wastewater, canal exchange timing, stratification.
#[derive(Debug,Clone,Copy)]
pub struct VarnaParams{pub wastewater:f64,pub canal:f64,pub warming:f64,pub years:f64}
impl Default for VarnaParams{fn default()->Self{VarnaParams{wastewater:1.0,canal:1.0,warming:0.0,years:5.0}}}
#[derive(Debug,Clone,Copy)]
pub struct VarnaMonth{pub t:f64,pub surface_o2:f64,pub bottom_o2:f64,pub din:f64,pub temp:f64,pub stratified:f64}
#[derive(Debug,Clone)]
pub struct VarnaRun{pub months:Vec<VarnaMonth>,pub min_bottom_o2:f64,pub mean_din:f64,pub anoxic_months_frac:f64}
pub fn run(p:&VarnaParams)->VarnaRun{
 let (mut so2,mut bo2,mut din)=(260.0f64,180.0f64,20.0f64);
 let mut months=Vec::new();
 let n=(p.years*12.0).round() as usize;
 for m in 0..n{
  let frac=(m%12) as f64/12.0;
  let temp=14.0+10.0*((frac-0.58)*2.0*std::f64::consts::PI).cos()+p.warming;
  let strat=((temp-16.0)/8.0).clamp(0.0,1.0);
  let tourism=1.0+0.7*(-((frac-0.58)/0.14).powi(2)).exp();
  din+=(p.wastewater*tourism*2.2-p.canal*0.10*(din-8.0)-0.06*din).clamp(-3.0,4.0);
  din=din.clamp(2.0,120.0);
  let prod=din*0.55*(0.4+0.6*strat);
  so2+=(280.0-so2)*0.35+prod-p.canal*0.05*(so2-240.0);
  bo2+=(so2-bo2)*(0.30*(1.0-strat)+0.02)-din*0.55*(0.5+strat);
  so2=so2.clamp(0.0,340.0);bo2=bo2.clamp(0.0,320.0);
  months.push(VarnaMonth{t:m as f64/12.0,surface_o2:so2,bottom_o2:bo2,din,temp,stratified:strat});
 }
 let nn=months.len().max(1) as f64;
 VarnaRun{min_bottom_o2:months.iter().map(|m|m.bottom_o2).fold(f64::INFINITY,f64::min),
  mean_din:months.iter().map(|m|m.din).sum::<f64>()/nn,
  anoxic_months_frac:months.iter().filter(|m|m.bottom_o2<20.0).count() as f64/nn,months}
}
#[cfg(test)]mod tests{use super::*;
#[test]fn wastewater_hurts(){let a=run(&VarnaParams::default());
 let b=run(&VarnaParams{wastewater:2.5,..Default::default()});
 assert!(b.min_bottom_o2<=a.min_bottom_o2);}}
