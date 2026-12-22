//! Sea-level & strait feedback (D63): Mediterranean/Black Sea
//! level scenarios through Bosphorus exchange statistics.
use crate::bosphorus::{run as bos_run,BosphorusParams};
#[derive(Debug,Clone,Copy)]
pub struct SeaLevelPoint{pub delta_h_cm:f64,pub upper_km3:f64,pub lower_km3:f64,pub blocked_days:f64,pub multiplier:f64}
pub fn run()->Vec<SeaLevelPoint>{
 // Map level offset to wind/barotropic forcing scale proxy:
 // higher Med level -> stronger northward barotropic push ->
 // more blocking, represented via wind factor in bosphorus run.
 [-30.0f64,-15.0,0.0,15.0,30.0,50.0].iter().map(|&dh|{
  let p=BosphorusParams{wind_scale:(1.0+dh/60.0).clamp(0.2,3.0),
   years:10.0,..Default::default()};
  let r=bos_run(&p);
  SeaLevelPoint{delta_h_cm:dh,upper_km3:r.mean_upper,lower_km3:r.mean_lower,
   blocked_days:r.blocked_days_per_year,multiplier:r.effective_multiplier}
 }).collect()
}
