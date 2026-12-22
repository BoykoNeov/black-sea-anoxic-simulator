//! Pollutant/microplastic particle tracking (D64): Lagrangian
//! particles from Danube/Varna/Bosphorus in prescribed gyre +
//! coastal current, beaching and residence statistics.
use crate::ensemble::Rng;
#[derive(Debug,Clone,Copy)]
pub struct ParticleParams{pub source:i32,pub n:usize,pub years:f64,pub seed:u64,pub beaching:f64}
impl Default for ParticleParams{fn default()->Self{ParticleParams{source:0,n:400,years:3.0,seed:42,beaching:0.5}}}
#[derive(Debug,Clone,Copy)]
pub struct ParticleEnd{pub lon:f64,pub lat:f64,pub beached:bool,pub age_years:f64}
#[derive(Debug,Clone)]
pub struct ParticleRun{pub ends:Vec<ParticleEnd>,pub beached_frac:f64,pub mean_lon:f64,pub mean_lat:f64,pub frac_bulgarian_coast:f64,pub frac_bosphorus_exit:f64}
fn source_xy(s:i32)->(f64,f64){match s{1=>(27.9,43.2),2=>(29.1,41.2),_=> (29.7,45.4)}}
pub fn run(p:&ParticleParams)->ParticleRun{
 let mut rng=Rng::new(p.seed);
 let (sx,sy)=source_xy(p.source);
 let mut ends=Vec::new();
 for _ in 0..p.n{
  let (mut x,mut y)=(sx+(rng.unit()-0.5)*0.4,sy+(rng.unit()-0.5)*0.3);
  let mut beached=false;let mut age=p.years;
  let steps=(p.years*52.0).round() as usize;
  for s in 0..steps{
   // Rim Current: cyclonic gyre around (34,43.3) + westward
   // coastal drift on Bulgarian shelf + jitter.
   let (dx,dy)=(x-34.0,y-43.3);
   let r2=dx*dx+dy*dy+4.0;
   let mut u=-dy/r2*1.4;let mut v=dx/r2*0.9;
   if x<29.5&&y>41.8&&y<44.0{u-=0.35;v-=0.55;}
   if x<31.5&&y>=44.0{u-=0.2;v-=0.8;}
   u+=(rng.unit()-0.5)*0.5;v+=(rng.unit()-0.5)*0.4;
   x+=u/52.0;y+=v/52.0;
   if x<27.4||x>41.8||y<40.9||y>46.8{
     if rng.unit()<p.beaching{beached=true;age=s as f64/52.0;
       x=x.clamp(27.4,41.8);y=y.clamp(40.9,46.8);break;}
     x=x.clamp(27.5,41.7);y=y.clamp(41.0,46.7);
   }
  }
  ends.push(ParticleEnd{lon:x,lat:y,beached,age_years:age});
 }
 let n=ends.len().max(1) as f64;
 ParticleRun{beached_frac:ends.iter().filter(|e|e.beached).count() as f64/n,
  mean_lon:ends.iter().map(|e|e.lon).sum::<f64>()/n,
  mean_lat:ends.iter().map(|e|e.lat).sum::<f64>()/n,
  frac_bulgarian_coast:ends.iter().filter(|e|e.lon<28.6&&e.lat>42.0&&e.lat<43.8).count() as f64/n,
  frac_bosphorus_exit:ends.iter().filter(|e|e.lon<29.6&&e.lat<41.6).count() as f64/n,
  ends}
}
#[cfg(test)]mod tests{use super::*;
#[test]fn particles_stay_in_sea(){let r=run(&ParticleParams::default());
 assert!(r.ends.iter().all(|e|e.lon>=27.4&&e.lon<=41.8));}}
