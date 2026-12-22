//! Fisheries quota game core (D68) on food-web dynamics.
use crate::foodweb::{run as fw_run,FoodwebParams};
#[derive(Debug,Clone,Copy)]
pub struct FishParams{pub quota:f64,pub mnemiopsis_control:f64,pub years:f64}
impl Default for FishParams{fn default()->Self{FishParams{quota:0.35,mnemiopsis_control:0.3,years:50.0}}}
#[derive(Debug,Clone)]
pub struct FishRun{pub total_catch:f64,pub final_anchovy:f64,pub min_anchovy:f64,pub score:f64,pub years:Vec<(f64,f64,f64)>}
pub fn run(p:&FishParams)->FishRun{
 // Map quota/control onto foodweb fishing/invasion levers,
 // 2025-2075 window via end year.
 let fw=FoodwebParams{fishing:(p.quota*2.2).clamp(0.0,3.0),
  invasion_year:1982.0,beroe_year:1997.0-8.0*p.mnemiopsis_control,
  nutrient_scale:1.0,warming:1.0,end_year:2025.0+p.years,
  ..Default::default()};
 let r=fw_run(&fw);
 let recent:Vec<_>=r.years.iter().filter(|y|y.year>=2025.0).collect();
 let total_catch:f64=recent.iter().map(|y|y.catch).sum();
 let final_anchovy=recent.last().map(|y|y.anchovy).unwrap_or(0.0);
 let min_anchovy=recent.iter().map(|y|y.anchovy).fold(f64::INFINITY,f64::min);
 let control_bonus=p.mnemiopsis_control*20.0;
 let score=(total_catch*8.0+final_anchovy*150.0+control_bonus
   -if min_anchovy<0.15{120.0}else{0.0}).clamp(0.0,600.0);
 FishRun{total_catch,final_anchovy,min_anchovy,score,
  years:recent.iter().map(|y|(y.year,y.anchovy,y.catch)).collect()}
}
