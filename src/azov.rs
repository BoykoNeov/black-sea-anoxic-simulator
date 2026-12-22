//! Azov Sea + Kerch exchange (D60). Shallow northern basin:
//! Don/Kuban freshwater, seasonal ice, two-way Kerch flow.
use crate::ensemble::Rng;
#[derive(Debug,Clone,Copy)]
pub struct AzovParams{pub don_km3:f64,pub warming:f64,pub years:f64,pub seed:u64}
impl Default for AzovParams{fn default()->Self{AzovParams{don_km3:28.0,warming:0.0,years:10.0,seed:42}}}
#[derive(Debug,Clone,Copy)]
pub struct AzovMonth{pub t:f64,pub salinity:f64,pub temp:f64,pub ice_frac:f64,pub kerch_out_km3_yr:f64,pub kerch_in_km3_yr:f64}
#[derive(Debug,Clone)]
pub struct AzovRun{pub months:Vec<AzovMonth>,pub mean_salinity:f64,pub mean_ice_frac:f64,pub net_kerch_km3_yr:f64,pub summer_temp:f64}
pub fn run(p:&AzovParams)->AzovRun{
 let mut rng=Rng::new(p.seed);
 // Box: volume 256 km3, area 39,000 km2, mean depth 7 m.
 let (mut sal,mut temp)=(11.0f64,12.0f64);
 let mut months=Vec::new();
 let n=(p.years*12.0).round() as usize;
 for m in 0..n{
  let frac=(m%12) as f64/12.0;
  let seasonal_temp=11.0+12.5*((frac-0.58)*2.0*std::f64::consts::PI).cos()+p.warming;
  temp+=(seasonal_temp-temp)*0.7;
  let ice=if temp<1.0{(1.0-temp).clamp(0.0,1.0)*0.85}else{0.0};
  // Freshwater: Don spring flood + Kuban; evaporation summer.
  let fresh=p.don_km3*(1.0+0.9*(-((frac-0.33)/0.13).powi(2)).exp())+12.0;
  let evap=38.0*(1.0+0.6*((frac-0.58)*2.0*std::f64::consts::PI).cos());
  // Kerch: wind-driven exchange, net outflow = fresh-evap+precip.
  let wind=18.0*(rng.unit()-0.5);
  let net=(fresh+18.0-evap).max(-10.0);
  let exchange=55.0+wind.abs();
  let out=(exchange+net/2.0).max(0.0);
  let inn=(exchange-net/2.0).max(0.0);
  // Salt balance (monthly, km3 units, Black Sea sal 18 at Kerch).
  let v=256.0;
  sal+=((inn*18.0-out*sal)/v)/12.0;
  sal=sal.clamp(2.0,20.0);
  months.push(AzovMonth{t:m as f64/12.0,salinity:sal,temp,ice_frac:ice,kerch_out_km3_yr:out,kerch_in_km3_yr:inn});
 }
 let mean=|f:fn(&AzovMonth)->f64|months.iter().map(f).sum::<f64>()/months.len().max(1) as f64;
 AzovRun{mean_salinity:mean(|m|m.salinity),mean_ice_frac:mean(|m|m.ice_frac),
  net_kerch_km3_yr:mean(|m|m.kerch_out_km3_yr-m.kerch_in_km3_yr),
  summer_temp:months.iter().map(|m|m.temp).fold(0.0f64,f64::max),months}
}
#[cfg(test)]mod tests{use super::*;
#[test]fn azov_salinity(){let r=run(&AzovParams::default());
 assert!(r.mean_salinity>7.0&&r.mean_salinity<16.0,"{}",r.mean_salinity);
 let dry=run(&AzovParams{don_km3:10.0,..Default::default()});
 assert!(dry.mean_salinity>r.mean_salinity);}}
