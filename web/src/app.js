/* ===== Page logic. All physics is the Rust core (WebAssembly) running
   in background workers; this file only sets inputs and shows results. ===== */

/* --- small helpers --- */
const setText=(id,t)=>{ $(id).textContent=t; };
const tiles=o=>Object.keys(o).forEach(k=>setText(k,o[k]));
const num=v=>fmtNum(Math.round(v),0);
const signed=(v,d)=>(v>0?'+':'')+fmtNum(v,d);
const times=v=>v.toFixed(2)+'×';
const esc=t=>String(t).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const MONTHS=['Jan','Feb','Mar','Apr','May','Jun','Jul','Aug','Sep','Oct','Nov','Dec'];
const UM='µmol/kg', HYPOXIC=60;
const reducedMotion=()=>window.matchMedia('(prefers-reduced-motion: reduce)').matches;
function interp(z,f,d){
  if(d<=z[0]) return f[0];
  for(let i=1;i<z.length;i++) if(d<=z[i]) return f[i-1]+(f[i]-f[i-1])*(d-z[i-1])/(z[i]-z[i-1]);
  return f[f.length-1];
}
function cachePut(map,key,val){ if(map.size>40) map.delete(map.keys().next().value); map.set(key,val); return val; }
function quantile(sorted,q){ const p=q*(sorted.length-1), lo=Math.floor(p), hi=Math.ceil(p);
  return sorted[lo]+(sorted[hi]-sorted[lo])*(p-lo); }
function pctls(vals){ const s=vals.filter(isFinite).sort((a,b)=>a-b);
  return s.length?{p10:quantile(s,0.1),med:quantile(s,0.5),p90:quantile(s,0.9)}:{p10:NaN,med:NaN,p90:NaN}; }
function ranks(vals){
  const idx=vals.map((v,i)=>[v,i]).sort((a,b)=>a[0]-b[0]), r=new Array(vals.length);
  for(let i=0;i<idx.length;){ let j=i; while(j+1<idx.length&&idx[j+1][0]===idx[i][0]) j++;
    for(let k=i;k<=j;k++) r[idx[k][1]]=(i+j)/2+1; i=j+1; }
  return r; }
function spearman(x,y){
  const a=ranks(x), b=ranks(y), m=(x.length+1)/2; let n=0,da=0,db=0;
  a.forEach((v,i)=>{ n+=(v-m)*(b[i]-m); da+=(v-m)*(v-m); db+=(b[i]-m)*(b[i]-m); });
  return da>0&&db>0?n/Math.sqrt(da*db):0; }
function button(text,title,onclick){ const b=document.createElement('button');
  b.type='button'; b.textContent=text; if(title) b.title=title; b.onclick=onclick; return b; }
/* One-of-many buttons. options: [value,label,title?]. */
function segmented(id,options,get,set){
  const box=$(id), btns=options.map(o=>{ const b=button(o[1],o[2],()=>{ set(o[0]); mark(); }); box.appendChild(b); return b; });
  function mark(){ btns.forEach((b,i)=>{ const on=options[i][0]===get();
    b.classList.toggle('on',on); b.setAttribute('aria-pressed',on); }); }
  mark(); return mark;
}
/* Sliders bound to a state object. defs: [key,label,min,max,step,format,title]. */
function sliders(id,state,defs,onInput,onChange){
  const parts={};
  defs.forEach(d=>{
    const l=document.createElement('label'); l.className='slide'; if(d[6]) l.title=d[6];
    const n=document.createElement('span'), v=document.createElement('b'), i=document.createElement('input');
    n.textContent=d[1]; i.type='range'; i.min=d[2]; i.max=d[3]; i.step=d[4]; i.setAttribute('aria-label',d[1]);
    l.append(n,v,i); $(id).appendChild(l); parts[d[0]]={i:i,v:v,l:l,f:d[5]};
    i.oninput=()=>{ state[d[0]]=+i.value; v.textContent=d[5](+i.value); onInput(d[0]); };
    if(onChange) i.onchange=()=>onChange(d[0]);
  });
  function sync(){ defs.forEach(d=>{ const p=parts[d[0]]; p.i.value=state[d[0]]; p.v.textContent=d[5](state[d[0]]); }); }
  sync(); sync.parts=parts; return sync;
}
function readSeed(id,max){ const v=Math.round(+$(id).value), s=Math.min(max||999999,Math.max(1,isFinite(v)&&v?v:42));
  $(id).value=s; return s; }

/* --- the core: background workers, jobs, cancel --- */
const CORES=Math.max(1,Math.min(4,(navigator.hardwareConcurrency||2)-1));
let workerUrl=null, localCore=null, useWorkers=typeof Worker==='function';
function spawn(){
  if(!workerUrl) workerUrl=URL.createObjectURL(new Blob([$('core-src').textContent,`
    const ready=initBlackSea(blackSeaWasmBytes());
    onmessage=async e=>{ const d=e.data;
      try{ const core=await ready; postMessage({id:d.id,value:core[d.method].apply(null,d.args)}); }
      catch(err){ postMessage({id:d.id,error:String(err&&err.message||err)}); } };`],{type:'text/javascript'}));
  return new Worker(workerUrl);
}
/* slot: one worker. General slots take any call; the game and the
   10,000-year runs have their own, because those cores keep state. */
const slots=[], waiting=[]; let callId=0;
const pinnedFor=m=>/^game/.test(m)?'game':/^(paleo|core|floodtest)$/.test(m)?'paleo':null;
function call(job,method,args){
  if(!useWorkers) return callLocal(job,method,args);
  return new Promise((ok,no)=>{ waiting.push({job:job,method:method,args:args,ok:ok,no:no,pin:pinnedFor(method)}); pump(); });
}
function pump(){
  for(let i=0;i<waiting.length;i++){
    const t=waiting[i];
    let s=slots.find(q=>!q.task&&q.pin===t.pin);
    if(!s&&slots.filter(q=>q.pin===t.pin).length<(t.pin?1:CORES)){ s={pin:t.pin,worker:null,task:null}; slots.push(s); }
    if(!s) continue;
    waiting.splice(i--,1); start(s,t);
  }
}
function start(s,t){
  const done=()=>{ s.task=null; pump(); };
  const fallBack=()=>{ /* workers not allowed here: compute on the page */
    useWorkers=false; s.task=null; s.worker=null;
    [t].concat(waiting.splice(0)).forEach(q=>callLocal(q.job,q.method,q.args).then(q.ok,q.no)); };
  s.task=t; t.id=++callId;
  try{ if(!s.worker) s.worker=spawn(); }catch(err){ fallBack(); return; }
  s.worker.onmessage=e=>{ if(e.data.id!==t.id) return; s.proven=true;
    e.data.error?t.no(new Error(e.data.error)):t.ok(e.data.value); done(); };
  s.worker.onerror=e=>{ e.preventDefault();
    if(!s.proven){ fallBack(); return; }
    s.worker.terminate(); s.worker=null; t.no(new Error(e.message||'the model stopped')); done(); };
  s.worker.postMessage({id:t.id,method:t.method,args:t.args});
}
async function callLocal(job,method,args){
  await new Promise(r=>setTimeout(r,30));
  if(job.cancelled) throw new Cancelled();
  if(!localCore) localCore=initBlackSea(blackSeaWasmBytes());
  return (await localCore)[method].apply(null,args);
}
class Cancelled extends Error{}
function cancelJob(job){
  job.cancelled=true;
  for(let i=waiting.length-1;i>=0;i--) if(waiting[i].job===job) waiting.splice(i,1)[0].no(new Cancelled());
  slots.forEach(s=>{ if(s.task&&s.task.job===job){ const t=s.task;
    s.worker.terminate(); s.worker=null; s.task=null; t.no(new Cancelled()); } });
  pump();
}
/* Run an async task that uses the core. fn(bs,job): bs.method(args)
   returns a promise. Resolves to null when cancelled. */
const jobs=new Set();
async function compute(label,fn,o){
  o=o||{};
  const job={label:label,t0:performance.now(),cancelled:false,note:'',quiet:o.quiet};
  const bs=new Proxy({},{get:(_,m)=>function(){ return call(job,m,[].slice.call(arguments)); }});
  const btn=o.button?$(o.button):null;
  if(btn){ if(btn._job){ cancelJob(btn._job); return null; }
    btn._job=job; btn._text=btn._text||btn.textContent; btn.textContent='Cancel'; btn.classList.add('busy'); }
  jobs.add(job); showJobs();
  try{ return await fn(bs,job); }
  catch(err){ if(err instanceof Cancelled||job.cancelled) return null; throw err; }
  finally{ jobs.delete(job); showJobs();
    if(btn){ btn._job=null; btn.textContent=btn._text; btn.classList.remove('busy'); } }
}
const took=job=>{ const s=(performance.now()-job.t0)/1000; return s<1?'under 1 s':Math.round(s)+' s'; };
let jobsTimer=null;
function showJobs(){
  const list=[...jobs].filter(j=>!j.quiet&&performance.now()-j.t0>700);
  const box=$('jobs'); box.hidden=!list.length;
  list.forEach(j=>{ if(!j.el){ j.el=document.createElement('div'); j.txt=document.createElement('span');
      j.el.append(j.txt,button('Cancel','Stop: '+j.label,()=>cancelJob(j))); box.appendChild(j.el); }
    j.txt.textContent=j.label+(j.note?' · '+j.note:'')+' · '+took(j); });
  [...box.children].forEach(el=>{ if(!list.some(j=>j.el===el)) el.remove(); });
  clearTimeout(jobsTimer); if(jobs.size) jobsTimer=setTimeout(showJobs,500);
}

/* --- navigation: one panel at a time --- */
const GROUPS=[['explore','Explore'],['physics','Physics and chemistry'],['coasts','Straits and coasts'],
  ['past','The past'],['life','Life'],['play','Play'],['checks','Checks']];
const panes=[...document.querySelectorAll('.pane')], onFirstShow={};
let current=null; const lastIn={};
function navLink(id,text){ const a=document.createElement('a'); a.href='#'+id; a.textContent=text; return a; }
GROUPS.forEach(q=>{ const a=navLink(panes.find(p=>p.dataset.group===q[0]).id,q[1]); a.dataset.group=q[0]; $('tabs').appendChild(a); });
function showPanel(id,focus){
  const el=$(id), p=(el&&el.closest('.pane'))||$('sec-cross');
  if(p!==current){
    current=p; hideTip();
    panes.forEach(q=>{ q.hidden=q!==p; });
    const grp=p.dataset.group; lastIn[grp]=p.id;
    document.querySelectorAll('#tabs a').forEach(a=>{ const on=a.dataset.group===grp;
      a.toggleAttribute('aria-current',on); a.classList.toggle('on',on); if(lastIn[a.dataset.group]) a.href='#'+lastIn[a.dataset.group]; });
    $('subnav').textContent='';
    panes.filter(q=>q.dataset.group===grp).forEach(q=>{ const a=navLink(q.id,q.dataset.nav);
      if(q===p){ a.className='on'; a.setAttribute('aria-current','page'); } $('subnav').appendChild(a); });
    [$('tabs'),$('subnav')].forEach(n=>{ const a=n.querySelector('.on');
      if(a) n.scrollLeft=a.offsetLeft-n.clientWidth/2+a.offsetWidth/2; });
    window.scrollTo(0,0); repaint(p);
    if(onFirstShow[p.id]){ const f=onFirstShow[p.id]; delete onFirstShow[p.id]; f(); }
  }
  if(el===p) window.scrollTo(0,0);
  if(focus&&el&&el!==p) el.scrollIntoView({block:'start',behavior:reducedMotion()?'auto':'smooth'});
}
function go(id){ if(location.hash==='#'+id) showPanel(id,true); else location.hash=id; }
const isScenarioHash=h=>/(^|[#&])(name|nutrient|mixing|bosphorus|warming|rim|co2|mnemiopsis|variability|seed|years)=/.test(h);
window.addEventListener('hashchange',()=>{
  if(isScenarioHash(location.hash)){ showPanel('sec-cross'); if(applyHash()) doRun(); }
  else showPanel(location.hash.slice(1)||'sec-cross',true); });
$('themeBtn').onclick=()=>{ const t=isDark()?'light':'dark'; document.documentElement.dataset.theme=t;
  try{ localStorage.setItem('bs-theme',t); }catch(e){}
  };

/* --- a panel that runs one core call. o: {name, call(bs,cfg), cfg(),
   say(result,cfg), draw(result,cfg), wait, live}. live panels take
   milliseconds, so they run at once and follow their sliders. --- */
function sciPanel(o){
  const run=$(o.name+'Run'), status=$(o.name+'Status'), cache=new Map();
  const p={result:null,cfg:null};
  const key=c=>JSON.stringify(c);
  function show(r,cfg,note){ p.result=r; p.cfg=cfg; o.draw(r,cfg); status.textContent=o.say(r,cfg)+(note||''); changed(); }
  function changed(){
    if(o.live){ clearTimeout(p.timer); if(!p.cfg||key(o.cfg())!==key(p.cfg)) p.timer=setTimeout(go,40); return; }
    const old=p.result&&key(o.cfg())!==key(p.cfg);
    (o.charts||[]).forEach(id=>$(id).classList.toggle('dim',!!old));
    if(old){ if(cache.has(key(o.cfg()))) show(cache.get(key(o.cfg())),o.cfg());
      else status.textContent='Settings changed. Press “'+(run._text||run.textContent)+'” to update; the results below are for the earlier settings.'; }
  }
  async function go(){
    const cfg=o.cfg(), k=key(cfg);
    if(cache.has(k)&&!run._job){ show(cache.get(k),cfg); return; }
    if(!o.live&&!run._job) status.textContent='Computing…';
    try{
      const r=await compute(o.label,async (bs,job)=>{ const v=await o.call(bs,cfg); return {v:v,t:took(job)}; },
        {button:o.live?null:o.name+'Run',quiet:o.live});
      if(r){ cachePut(cache,k,r.v); show(r.v,cfg,o.live?'':' Took '+r.t+'.'); }
      else if(!o.live) status.textContent='Cancelled.'+(p.result?' The results below are from the last finished run.':'');
    }catch(err){ status.textContent='The run failed: '+err.message; }
  }
  run.onclick=go; p.go=go; p.changed=changed; p.redraw=()=>{ if(p.result) o.draw(p.result,p.cfg); };
  if(o.live){ run.hidden=true; status.textContent=''; onFirstShow[run.closest('.pane').id]=go; }
  else if(!status.textContent) status.textContent='Not run yet. '+(o.wait||'');
  return p;
}
const calendar=(n,per)=>Array.from({length:n},(_,i)=>i/(per||12));

/* ===================== Explore: the sea now ===================== */
const P={nutrient:1,mixing:1,bosphorus:1,warming:0,rim:1,co2:420,mnemiopsis:0,years:60};
const VAR={on:false,amount:1,seed:42};
let view=null, viewScenario=null, observed=null, wreckSel=6, profileSet='main';
const runCache=new Map();
const DEFS=[
 ['nutrient','Danube nutrient load',0.2,3,0.05,times,'1 is today; about 1.85 around 1990'],
 ['mixing','Winter mixing',0.2,3,0.05,times,'How strongly wind and cooling stir the upper layer'],
 ['bosphorus','Bosphorus inflow',0,2.5,0.05,times,'Salt water entering through the strait'],
 ['warming','Surface warming',-2,5,0.1,v=>signed(v,1)+' °C','Change from today'],
 ['rim','Rim Current',0,3,0.05,times,'The current around the basin and its eddies'],
 ['co2','CO₂ in the air',280,1000,10,v=>v+' ppm','Changes pH and carbon, not oxygen'],
 ['mnemiopsis','Mnemiopsis (comb jelly)',0,1,0.05,v=>v.toFixed(2),'0 is none, 1 is the outbreak around 1990'],
 ['years','Years computed',10,300,10,v=>v+' yr','Longer runs come closer to balance; the deep water needs centuries']];
const SCENES=[
 ['Modern',{nutrient:1,mixing:1,bosphorus:1,warming:0}],
 ['1970s eutrophication',{nutrient:2.3,mixing:1,bosphorus:1,warming:0}],
 ['Pre-industrial',{nutrient:0.45,mixing:1.1,bosphorus:1,warming:-0.5}],
 ['Warming +3 °C',{nutrient:1.2,mixing:0.65,bosphorus:1,warming:3}],
 ['Open strait',{nutrient:1,mixing:1.5,bosphorus:2.4,warming:0}],
 ['Closed strait',{nutrient:1,mixing:0.9,bosphorus:0.05,warming:0}]];
const sceneBtns=SCENES.map(s=>{ const b=button(s[0],'',()=>{ Object.assign(P,s[1]); $('scenName').value=s[0]; syncInputs(); doRun(); });
  $('scen').appendChild(b); return b; });
let runTimer=null;
const syncSliders=sliders('controls',P,DEFS,()=>{ estimate(); markScene(); clearTimeout(runTimer); runTimer=setTimeout(doRun,250); });
function markScene(){ sceneBtns.forEach((b,i)=>{ const on=Object.keys(SCENES[i][1]).every(k=>Math.abs(P[k]-SCENES[i][1][k])<1e-9);
  b.classList.toggle('on',on); b.setAttribute('aria-pressed',on); }); }
function syncInputs(){ syncSliders(); markScene(); estimate(); $('varBtn').classList.toggle('on',VAR.on);
  $('varBtn').setAttribute('aria-pressed',VAR.on); $('varSeed').value=VAR.seed; }

/* quick fit (web/emulator.json) while the full run is on its way */
const EMU_NAMES=['nutrient load','winter mixing','Bosphorus inflow','warming','Rim Current'];
function estimate(){
  const x=[P.nutrient,P.mixing,P.bosphorus,P.warming,P.rim], r=emulatorPredict(EMULATOR.coef,x);
  const off=EMU_NAMES.filter((_,i)=>x[i]<EMU_LO[i]||x[i]>EMU_HI[i]);
  if(P.years!==60||VAR.on||P.mnemiopsis>0||P.co2!==420||runCache.has(runKey())) return;
  heads({chemocline:r.chemocline,shelfO2:r.shelfO2,coastO2:r.coastO2,bottomH2s:r.bottomH2s,surfacePh:r.surfacePh},true);
  $('emuFlag').textContent=off.length?'≈ is a quick estimate and is rough here ('+off.join(', ')+' outside its range).':'≈ is a quick estimate; the full run follows.';
}
const HEADS=[['Chemo','chemocline',0,' m',1],['Shelf','shelfO2',0,' '+UM,3],['Coast','coastO2',0,' '+UM,3],
  ['H2s','bottomH2s',0,' '+UM,2],['PhSurf','surfacePh',2,'',0.01],['Anchovy','anchovyIndex',2,'',0.03]];
function heads(d,approx){
  HEADS.forEach(h=>{ const v=d[h[1]], b=$('s'+h[0]), i=$('d'+h[0].replace('Surf',''));
    if(v==null) return;
    b.textContent=(approx?'≈ ':'')+fmtNum(v,h[2])+h[3]; b.classList.toggle('approx',!!approx);
    const base=!approx&&runCache.get(modernKey()), dv=base?v-base.diag[h[1]]:0;
    i.textContent=base?(Math.abs(dv)<h[4]?'as in Modern':signed(dv,h[2])+' vs Modern'):'';
    if(h[1]==='shelfO2'||h[1]==='coastO2') b.parentElement.classList.toggle('alarm',v<HYPOXIC); });
}
const runArgs=()=>({nutrient:P.nutrient,mixing:P.mixing,bosphorus:P.bosphorus,warming:P.warming,rim:P.rim,co2:P.co2,
  mnemiopsis:P.mnemiopsis,years:P.years,variability:VAR.on?VAR.amount:0,seed:VAR.on?VAR.seed:0});
const runKey=()=>JSON.stringify(runArgs());
const modernArgs=()=>({nutrient:1,mixing:1,bosphorus:1,warming:0,rim:1,co2:420,mnemiopsis:0,years:P.years,variability:0,seed:0});
const modernKey=()=>JSON.stringify(modernArgs());
let mainJob=null, wantKey='';
async function doRun(){
  clearTimeout(runTimer);
  const args=runArgs(), key=JSON.stringify(args); wantKey=key;
  if(runCache.has(key)){ showRun(runCache.get(key),args); return; }
  if(mainJob){ if(mainJob.years>100) cancelJob(mainJob); return; } /* the latest settings run when it ends */
  setText('runStatus','Computing '+P.years+' years…');
  try{
    const r=await compute('The sea now, '+args.years+' years',(bs,job)=>{ mainJob=job; job.years=args.years;
      if(!observed) bs.observed().then(o=>{ observed=o; drawProfiles(); },()=>{});
      return bs.run(args); });
    mainJob=null;
    if(r){ cachePut(runCache,key,r); if(wantKey===key) showRun(r,args); }
    if(wantKey!==key||(!r&&wantKey!==key)) doRun();
    else if(!r) setText('runStatus','Cancelled. Move a slider to run again.');
  }catch(err){ mainJob=null; setText('runStatus','The model could not run: '+err.message); }
}
function showRun(r,args){
  view=r; viewScenario=currentScenario();
  heads(r.diag); $('emuFlag').textContent='';
  setText('runStatus','September after '+args.years+' years'+(VAR.on?', variable weather, seed '+VAR.seed:'')+'. The chemocline is the depth where hydrogen sulfide begins.');
  allStats(r.diag); verdict(r.diag); drawTransect(); drawProfiles(); wreckText();
  if(!runCache.has(modernKey())){ const m=modernArgs(), k=modernKey();
    compute('Modern sea for comparison',bs=>bs.run(m),{quiet:true}).then(v=>{ if(v){ cachePut(runCache,k,v); if(view===r) heads(r.diag); } },()=>{}); }
}
function verdict(d){
  const s=[];
  s.push(d.shelfO2<5?'The northwestern shelf has no oxygen at the bottom: a dead zone.':d.shelfO2<HYPOXIC?'The northwestern shelf is hypoxic at the bottom: fish leave and mussels die.':d.shelfO2<120?'The shelf bottom is short of oxygen but above the hypoxic limit of 60.':'The shelf bottom is well supplied with oxygen.');
  s.push('Fish can live down to about '+num(d.fish)+' m; '+num(d.anoxicPct)+' % of the water has no oxygen.');
  if(d.chemocline<110) s.push('Sulfide has risen unusually close to the surface.');
  if(d.o2At150>5) s.push('Oxygen reaches 150 m, where wooden wrecks now decay.');
  setText('verdict',s.join(' '));
}
function reportRows(d){ return [
  ['Chemocline depth',num(d.chemocline)+' m','observed 130–170 m'],
  ['Suboxic layer thickness',num(d.suboxic)+' m','observed 20–40 m'],
  ['Fish habitat (O₂ above 60)','0–'+num(d.fish)+' m',''],
  ['Water without oxygen',num(d.anoxicPct)+' %','observed about 90 %'],
  ['Bottom H₂S',num(d.bottomH2s)+' '+UM,'observed 350–400'],
  ['O₂ at 100 m / 150 m',num(d.o2At100)+' / '+num(d.o2At150)+' '+UM,''],
  ['H₂S at 200 m',num(d.h2sAt200)+' '+UM,''],
  ['Cold Intermediate Layer',d.cilTemp.toFixed(1)+' °C at '+num(d.cilDepth)+' m','observed 7–8 °C'],
  ['NW shelf bottom O₂',num(d.shelfO2)+' '+UM,'hypoxic below 60'],
  ['Bulgarian coast bottom O₂',num(d.coastO2)+' '+UM,'hypoxic below 60'],
  ['Anchovy index',d.anchovyIndex.toFixed(2),'1 is an unharmed stock'],
  ['Varna Lake dissolved nitrogen',num(d.lakeNo3)+' '+UM,''],
  ['Temperature, surface / deep',d.surfaceTemp.toFixed(1)+' / '+d.deepTemp.toFixed(1)+' °C','deep observed 8.9–9.1'],
  ['Deep salinity',d.deepSal.toFixed(2),'observed 22.3'],
  ['pH, surface / deep',d.surfacePh.toFixed(2)+' / '+d.deepPh.toFixed(2),''],
  ['Surface pCO₂',num(d.surfacePco2)+' µatm',''],
  ['Aragonite saturation',d.omegaArag.toFixed(1),''],
  ['Deep DIC / alkalinity',num(d.deepDic)+' / '+num(d.deepAlk)+' '+UM,''],
  ['Deep Mn²⁺',d.deepMn2.toFixed(1)+' '+UM,'observed 8–10'],
  ['MnO₂ peak',d.mno2Peak.toFixed(2)+' '+UM+' at '+num(d.mno2PeakDepth)+' m',''],
  ['Deep CH₄ / S⁰ peak',d.deepCh4.toFixed(1)+' / '+d.s0Peak.toFixed(1)+' '+UM,'']]; }
function allStats(d){ $('allStats').innerHTML=reportRows(d).map(r=>'<div class="tile"><span>'+r[0]+(r[2]?' ('+r[2]+')':'')+'</span><b>'+r[1]+'</b></div>').join(''); }

/* transect */
const WRECKS=[
 {name:'Amphora wreck, Apollonia',era:'c. 500 BCE',age:2525,x:0.24,depth:38,mat:'wood',note:'Greek trade off Sozopol. In water with oxygen, shipworm takes the hull; amphorae and ballast stay.'},
 {name:'Mopang',era:'1921',age:105,x:0.30,depth:32,mat:'iron',note:'American steamer lost off Burgas, now a dive site.'},
 {name:'WWII submarine',era:'1941',age:85,x:0.385,depth:72,mat:'iron',note:'Stands for the wartime losses off the Bulgarian coast.'},
 {name:'Roman merchantman',era:'c. 100 CE',age:1925,x:0.43,depth:210,mat:'wood',note:'Representative wreck below the chemocline, where wood begins to survive.'},
 {name:'Ottoman merchantman',era:'c. 1600',age:425,x:0.47,depth:620,mat:'wood',note:'Representative deep wreck: no shipworm, so carved wood and rigging can last.'},
 {name:'Byzantine merchantman',era:'c. 900 CE',age:1125,x:0.51,depth:1150,mat:'wood',note:'Representative of the medieval wrecks found standing by the Black Sea MAP survey.'},
 {name:'Greek merchant ship',era:'c. 400 BCE',age:2425,x:0.60,depth:2000,mat:'wood',note:'Found by the Black Sea MAP survey: mast, rudders and rowing benches in place, the oldest intact shipwreck known.'},
 {name:'Deep survey target',era:'unknown',age:800,x:0.72,depth:2180,mat:'wood',note:'Hypothetical: the abyssal plain is barely surveyed.'}];
/* Decay rates as in src/wrecks.rs. */
function wreckState(w){
  const p=view.profile, c=w.depth<=44?view.coast:w.depth<80?view.shelf:p;
  const o=interp(c.z,c.o2,w.depth), t=interp(c.z,c.temp,w.depth), h=c===p?interp(p.z,p.h2s,w.depth):0;
  const k=w.mat==='wood'
    ?0.055*(o/(o+8))*Math.pow(2,(t-9)/10)/(1+h/25)+0.000012
    :0.0016*(0.25+o/(o+60)+1.6*Math.exp(-Math.pow((o-12)/18,2)))/(1+h/300);
  return {o:o,h:h,left:Math.exp(-k*w.age),per100:1-Math.exp(-100*k)};
}
const BATHY=[[0,8],[0.12,24],[0.30,50],[0.38,75],[0.46,450],[0.54,1600],[0.62,2150],[0.82,2200],[0.90,850],[0.96,170],[1,15]];
function bathy(x){ for(let i=1;i<BATHY.length;i++) if(x<=BATHY[i][0]){ const a=BATHY[i-1],b=BATHY[i], t=(x-a[0])/(b[0]-a[0]);
  return a[1]+(b[1]-a[1])*t*t*(3-2*t); } return 15; }
/* depth to 0..1 of the picture, stretched near the surface */
const zTo=z=>Math.pow(z/2250,0.4), toZ=t=>2250*Math.pow(t,2.5);
function transectColour(x,z){
  const p=view.profile, basin=Math.min(1,Math.max(0,(x-0.34)/0.18));
  const coast=z<44?Math.exp(-Math.pow((x-0.31)/0.055,2))*(1-basin):0, shelf=z<80?Math.max(0,1-basin-coast):0, deep=z<80?basin:1;
  const o=(shelf*interp(view.shelf.z,view.shelf.o2,z)+coast*interp(view.coast.z,view.coast.o2,z)+deep*interp(p.z,p.o2,z))/(shelf+coast+deep);
  return waterRGB(o,(z<80?basin:1)*interp(p.z,p.h2s,z));
}
let wreckHits=[];
function drawTransect(){ paints('transect',paintTransect); }
function paintTransect(){
  const small=$('transect').clientWidth<620, f=fit('transect',{h:small?320:400}); if(!f) return;
  if(!view){ emptyChart('transect','The first run takes a few seconds.',small?320:400); return; }
  const g=f.g, W=f.W, H=f.H, top=26, Y=z=>top+zTo(z)*(H-top-8);
  if(view._img==null||view._imgKey!==W){ const h=Math.round(H-top-8);
    view._img=fieldImage(Math.round(W/2),Math.round(h/2),(u,v)=>{ const z=toZ(v); return z>bathy(u)+20?null:transectColour(u,z); }); view._imgKey=W; }
  g.fillStyle=f.dark?'#0b1a26':'#eaf1f5'; g.fillRect(0,0,W,top);
  g.imageSmoothingEnabled=true; g.drawImage(view._img,0,top,W,H-top-8);
  /* seabed */
  g.fillStyle=f.dark?'#3b3227':'#6f6250'; g.beginPath(); g.moveTo(0,H);
  for(let x=0;x<=W;x+=2) g.lineTo(x,Y(bathy(x/W))); g.lineTo(W,H); g.closePath(); g.fill();
  /* hypoxic seabed */
  const bad=(a,b)=>{ g.strokeStyle='#ff5a52'; g.lineWidth=5; g.lineCap='round'; g.beginPath();
    for(let x=a*W;x<=b*W;x+=2) x===a*W?g.moveTo(x,Y(bathy(x/W))-2):g.lineTo(x,Y(bathy(x/W))-2); g.stroke(); g.lineWidth=1; g.lineCap='butt'; };
  const d=view.diag;
  if(d.shelfO2<HYPOXIC){ bad(0.08,0.24); bad(0.34,0.385); }
  if(d.coastO2<HYPOXIC) bad(0.25,0.335);
  const text=(t,x,y,align,weight)=>{ f.font(12.5,weight||'600'); g.textAlign=align||'left'; g.lineJoin='round'; g.lineWidth=3.5;
    g.strokeStyle='rgba(6,16,26,.72)'; g.strokeText(t,x,y); g.lineWidth=1; g.fillStyle='#fff'; g.fillText(t,x,y); };
  /* chemocline */
  const yc=Y(d.chemocline); g.strokeStyle='#fff'; g.lineWidth=1.5; g.setLineDash([5,5]); g.beginPath();
  g.moveTo(0.43*W,yc); g.lineTo(0.955*W,yc); g.stroke(); g.setLineDash([]); g.lineWidth=1;
  text('Chemocline '+num(d.chemocline)+' m',0.885*W,yc-6,'right');
  /* places along the top */
  f.font(12); g.fillStyle=ink().muted; g.textAlign='left'; g.fillText(small?'Danube':'Danube delta',4,17);
  g.textAlign='center'; if(!small) g.fillText('Northwestern shelf',0.19*W,17);
  g.fillText(small?'Coast':'Bulgarian coast',0.335*W,17); g.fillText('Deep basin',0.66*W,17);
  g.textAlign='right'; g.fillText(small?'Bosphorus':'Bosphorus, Anatolian coast',W-4,17);
  /* depth marks */
  [50,100,200,500,1000,2000].forEach(z=>{ const y=Y(z); if(!small||z===100||z===1000){ text(num(z)+' m',W-4,y+4,'right','500'); } });
  if(d.shelfO2<HYPOXIC) text('Hypoxic, '+num(d.shelfO2)+' '+(small?'':UM),0.05*W,Y(80)+18);
  /* rim current: flow into the page along the slope */
  if(P.rim>0.05&&!small){ const x=0.475*W, y=Y(60), r=4+4*Math.sqrt(P.rim); g.strokeStyle='#fff'; g.lineWidth=2;
    g.beginPath(); g.arc(x,y,r,0,7); g.moveTo(x-r*.7,y-r*.7); g.lineTo(x+r*.7,y+r*.7); g.moveTo(x+r*.7,y-r*.7); g.lineTo(x-r*.7,y+r*.7); g.stroke(); g.lineWidth=1;
    text('Rim Current '+times(P.rim),x+r+6,y+4,'left','500'); }
  /* wrecks: hull shape and colour show the state */
  wreckHits=WRECKS.map((w,i)=>{ const s=wreckState(w).left, x=w.x*W, y=Y(Math.min(w.depth,bathy(w.x)));
    const c=s>0.7?'#7ee787':s>0.2?'#ffd166':'#ff8a7a', k=small?0.75:1;
    g.save(); g.translate(x,y); g.scale(k,k); g.lineWidth=2; g.strokeStyle='rgba(6,16,26,.8)'; g.fillStyle=c;
    g.beginPath(); g.moveTo(-14,-7); g.lineTo(14,-7); g.lineTo(9,1); g.lineTo(-9,1); g.closePath(); g.stroke(); g.fill();
    if(s>0.2){ g.fillRect(-1,-23,2.4,16); if(s>0.7){ g.beginPath(); g.moveTo(2,-23); g.lineTo(11,-10); g.lineTo(2,-10); g.closePath(); g.fill(); } }
    if(i===wreckSel){ g.strokeStyle='#fff'; g.beginPath(); g.arc(0,-9,21,0,7); g.stroke(); }
    g.restore(); return [x,y-8]; });
}
$('transect').addEventListener('click',e=>{ const r=$('transect').getBoundingClientRect(), x=e.clientX-r.left, y=e.clientY-r.top;
  let b=-1,m=34; wreckHits.forEach((h,i)=>{ const q=Math.hypot(h[0]-x,h[1]-y); if(q<m){ m=q; b=i; } });
  if(b>=0){ wreckSel=b; wreckText(); drawTransect(); } });
function wreckText(){ if(!view) return; const w=WRECKS[wreckSel], s=wreckState(w), bar=$('wreckInfo'); bar.textContent='';
  const sel=document.createElement('select'); sel.setAttribute('aria-label','Shipwreck');
  WRECKS.forEach((q,i)=>sel.add(new Option(q.name+', '+num(q.depth)+' m',i,i===wreckSel,i===wreckSel)));
  sel.onchange=()=>{ wreckSel=+sel.value; wreckText(); drawTransect(); };
  const t=document.createElement('span');
  t.textContent=' '+w.era+', '+w.mat+'. '+(100*s.left<1?'Less than 1':num(100*s.left))+' % left after '+num(w.age)+' years in water like this (O₂ '+num(s.o)+', H₂S '+num(s.h)+' '+UM+'). '+w.note;
  bar.append(sel,t); }

/* profiles */
const markProfiles=segmented('profileSets',[['main','Oxygen, heat and salt'],['nutrients','Nutrients'],['metals','Metals and carbon']],()=>profileSet,v=>{ profileSet=v; drawProfiles(); });
function drawProfiles(){
  if(!view){ depthChart('chart',{empty:'Depth profiles appear after the first run.'}); return; }
  const p=view.profile, obs=k=>observed?[{color:null,pts:observed.map(r=>[r[k],r.z])}]:[];
  const line=(name,k)=>({name:name,color:hue(k==='temp'?'temp':k),x:p[k]});
  const top=(ks,min)=>Math.max(min,...ks.map(k=>{ let m=0; p.z.forEach((z,i)=>{ if(z<=500) m=Math.max(m,p[k][i]); }); return m; }))*1.05;
  const rings=ks=>ks.reduce((a,k)=>a.concat(obs(k).map(o=>({color:hue(k),pts:o.pts.filter(q=>isFinite(q[0]))}))),[]);
  const F={
   main:[{title:'O₂ and H₂S, '+UM,min:0,max:top(['o2','h2s'],330),unit:UM,series:[line('O₂','o2'),line('H₂S','h2s')],rings:rings(['o2','h2s'])},
     {title:'Temperature, °C',min:5,max:Math.max(26,p.temp[0]+1),unit:'°C',series:[line('Temperature','temp')],rings:rings(['temp'])},
     {title:'Salinity',min:16,max:24,series:[line('Salinity','sal')],rings:rings(['sal'])}],
   nutrients:[{title:'Nitrate, '+UM,min:0,max:top(['no3'],9),unit:UM,series:[line('NO₃','no3')],rings:rings(['no3'])},
     {title:'Ammonium, '+UM,min:0,max:top(['nh4'],40),unit:UM,series:[line('NH₄','nh4')],rings:rings(['nh4'])},
     {title:'Phosphate, '+UM,min:0,max:top(['po4'],8),unit:UM,series:[line('PO₄','po4')],rings:rings(['po4'])}],
   metals:[{title:'Manganese, '+UM,min:0,max:top(['mn2'],10),unit:UM,series:[line('Mn²⁺','mn2')].map(s=>(s.color=hue('mn'),s)),rings:rings(['mn2']).map(r=>(r.color=hue('mn'),r))},
     {title:'MnO₂ particles, '+UM,min:0,max:top(['mno2'],0.3),unit:UM,series:[line('MnO₂','mno2')]},
     {title:'pH',min:7.4,max:8.4,series:[line('pH','ph')]}]};
  depthChart('chart',{z:p.z,zMax:500,ticks:[0,50,100,150,200,300,400,500],stretch:z=>z<200?0.66*z/200:0.66+0.34*(z-200)/300,
    facets:F[profileSet],refs:[{z:view.diag.chemocline,name:'chemocline '+num(view.diag.chemocline)+' m'}],h:400});
}

/* weather, files, reports */
$('varBtn').onclick=()=>{ VAR.on=!VAR.on; syncInputs(); doRun(); };
$('varSeed').onchange=()=>{ VAR.seed=readSeed('varSeed',9999); if(VAR.on) doRun(); };
function currentScenario(){ return scenarioClamp(Object.assign({},P,{name:$('scenName').value.trim()||'Scenario',variability:VAR.on?VAR.amount:0,seed:VAR.seed})); }
function applyScenario(raw){
  const s=scenarioClamp(raw); $('scenName').value=s.name;
  Object.keys(P).forEach(k=>{ P[k]=s[k]; });
  VAR.on=s.variability>0; if(VAR.on) VAR.amount=s.variability; VAR.seed=Math.max(1,s.seed);
  syncInputs(); return s;
}
const scenStatus=t=>setText('scenStatus',t);
const slug=n=>String(n).toLowerCase().replace(/[^a-z0-9]+/g,'-').replace(/^-+|-+$/g,'').slice(0,60)||'scenario';
function download(name,text,mime){ const u=URL.createObjectURL(new Blob([text],{type:mime})), a=document.createElement('a');
  a.href=u; a.download=name; document.body.appendChild(a); a.click(); a.remove(); setTimeout(()=>URL.revokeObjectURL(u),4000); }
$('scenSave').onclick=()=>{ const s=currentScenario(); download(slug(s.name)+'-scenario.json',scenarioToJson(s),'application/json'); scenStatus('Saved “'+s.name+'”.'); };
$('scenLoad').onclick=()=>$('scenFile').click();
$('scenFile').onchange=async e=>{ const file=e.target.files[0]; e.target.value=''; if(!file) return;
  try{ const s=applyScenario(scenarioFromJson(await file.text())); scenStatus('Loaded “'+s.name+'”.'); doRun(); }
  catch(err){ scenStatus('“'+file.name+'” is not a scenario file. Nothing changed.'); } };
/* The page's own address is only useful to others when it is a file or a
   GitHub Pages site; elsewhere copy the part after “#”. */
const ownAddress=location.protocol==='file:'||location.hostname.endsWith('github.io');
if(ownAddress){ $('scenCopy').textContent='Copy link'; $('scenCopy').title='Copy a link that opens this page with these settings'; }
$('scenCopy').onclick=async()=>{
  const q='#'+scenarioToQuery(currentScenario()), text=ownAddress?location.href.split('#')[0]+q:q; let ok=false;
  try{ await navigator.clipboard.writeText(text); ok=true; }
  catch(err){ const t=document.createElement('textarea'); t.value=text; t.style.cssText='position:fixed;opacity:0'; document.body.appendChild(t); t.select();
    try{ ok=document.execCommand('copy'); }catch(e2){} t.remove(); }
  scenStatus(ok?(ownAddress?'Link copied.':'Copied. Add it to the end of this page’s address.'):'Copying is blocked here. Copy this: '+text); };
const CAVEATS='A process model, not a forecast. Three linked water columns (basin, northwestern shelf, Bulgarian coast) plus boxes for Varna Lake and the Kamchia; currents are prescribed. From 1955 to 2015 the model loses 35 % of the basin’s oxygen; measurements show 44 %. Deep sulfide adjusts over centuries, so short runs show its direction, not its final value. No history matching was applied. The settings below reproduce the run exactly.';
const paramsLine=s=>'Nutrients '+times(s.nutrient)+', mixing '+times(s.mixing)+', Bosphorus '+times(s.bosphorus)+', warming '+signed(s.warming,1)+' °C, Rim Current '+times(s.rim)+', CO₂ '+num(s.co2)+' ppm, Mnemiopsis '+s.mnemiopsis.toFixed(2)+(s.variability?', variable weather seed '+s.seed:'')+', '+num(s.years)+' years, September values';
function profileSvg(d,p){
  const X=v=>50+Math.min(1,v/400)*450, Y=z=>30+Math.min(1,z/400)*330;
  const pts=f=>p.z.map((z,i)=>z<=400?X(f[i]).toFixed(1)+','+Y(z).toFixed(1):'').filter(Boolean).join(' ');
  const t=(x,y,s,a)=>'<text x="'+x+'" y="'+y+'" font-size="12" fill="#546a78" text-anchor="'+(a||'start')+'">'+s+'</text>';
  let s='<svg viewBox="0 0 520 400" width="100%" role="img" aria-label="Oxygen and hydrogen sulfide, 0 to 400 m">';
  [0,100,200,300,400].forEach(v=>{ s+='<path d="M50 '+Y(v)+'H500M'+X(v)+' 30V360" stroke="#546a78" stroke-opacity=".18"/>'+t(44,Y(v)+4,v+' m','end')+t(X(v),378,v,'middle'); });
  return s+'<path d="M50 '+Y(d.chemocline)+'H500" stroke="#546a78" stroke-dasharray="5 4"/>'+t(495,Y(d.chemocline)-6,'chemocline '+num(d.chemocline)+' m','end')
    +'<polyline points="'+pts(p.o2)+'" fill="none" stroke="#257de0" stroke-width="2.5"/><polyline points="'+pts(p.h2s)+'" fill="none" stroke="#f47230" stroke-width="2.5"/>'
    +'<path d="M50 14h18" stroke="#257de0" stroke-width="3"/>'+t(74,18,'O₂')+'<path d="M110 14h18" stroke="#f47230" stroke-width="3"/>'+t(134,18,'H₂S, '+UM)+'</svg>';
}
function report(kind){
  if(!view){ scenStatus('Wait for the first run to finish.'); return; }
  const s=viewScenario, d=view.diag, rows=reportRows(d); s.name=$('scenName').value.trim()||s.name;
  if(kind==='md') download(slug(s.name)+'-report.md','# Black Sea Anoxic Simulator: '+s.name+'\n\n'+paramsLine(s)+'\n\n| Quantity | Value | Reference |\n|---|---|---|\n'
    +rows.map(r=>'| '+r.join(' | ')+' |\n').join('')+'\n## Reproduce this run\n\n```json\n'+scenarioToJson(s)+'```\n\nOr add this to the page address: `#'+scenarioToQuery(s)+'`\n\n## Limits\n\n'+CAVEATS+'\n\nCore version {{VERSION}}.\n','text/markdown');
  else download(slug(s.name)+'-report.html','<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Black Sea report: '+esc(s.name)
    +'</title><style>body{font:16px/1.5 system-ui,sans-serif;color:#15242f;max-width:820px;margin:0 auto;padding:24px}table{border-collapse:collapse;width:100%}td{border-bottom:1px solid #c3d2da;padding:6px 10px 6px 0}pre{background:#eef3f6;padding:12px;overflow:auto}code{word-break:break-all}</style></head><body><h1>'+esc(s.name)
    +'</h1><p>'+esc(paramsLine(s))+'</p>'+profileSvg(d,view.profile)+'<table>'+rows.map(r=>'<tr><td>'+r[0]+'</td><td><b>'+r[1]+'</b></td><td>'+r[2]+'</td></tr>').join('')
    +'</table><h2>Reproduce this run</h2><pre>'+esc(scenarioToJson(s))+'</pre><p>Or add this to the page address: <code>#'+esc(scenarioToQuery(s))+'</code></p><h2>Limits</h2><p>'+CAVEATS+'</p><p>Black Sea Anoxic Simulator, core version {{VERSION}}.</p></body></html>','text/html');
  scenStatus('Report downloaded.');
}
$('reportHtml').onclick=()=>report('html'); $('reportMd').onclick=()=>report('md');
function applyHash(){ if(!isScenarioHash(location.hash)) return false;
  try{ applyScenario(scenarioFromQuery(location.hash)); return true; }
  catch(err){ setText('runStatus','The settings in the address could not be read.'); return false; } }

/* ===================== 1950–2100 ===================== */
const PATH_NAMES=[['recovery','Recovery','aqua'],['middle','Middle road','yellow'],['fossil','Fossil and fertiliser','red']];
const pathName=k=>PATH_NAMES.find(p=>p[0]===k)[1];
/* published-load index, as in src/history.rs */
const LOAD=[[1950,0.50],[1960,0.62],[1970,0.95],[1980,1.55],[1988,1.85],[1990,1.80],[1995,1.25],[2000,1.12],[2005,1.05],[2015,1.0],[2025,1.0]];
const LOAD_NEXT={recovery:[[2050,0.7],[2100,0.55]],middle:[[2050,1.05],[2100,1.1]],fossil:[[2050,1.5],[2100,1.9]]};
const loadAt=(path,y)=>{ const p=LOAD.concat(LOAD_NEXT[path]); return interp(p.map(q=>q[0]),p.map(q=>q[1]),y); };
let tlPath=null, tlData=null, tlYear=1950, tlTimer=null; const tlCache=new Map();
async function timelines(paths,label,btn){ /* several paths at once */
  const rim=P.rim;
  return compute(label,bs=>Promise.all(paths.map(async p=>{ const k=p+'|'+rim;
    return tlCache.get(k)||cachePut(tlCache,k,await bs.timeline(p,rim)); })),{button:btn}); }
const markTl=segmented('timeline',PATH_NAMES.map(p=>[p[0],p[1]]),()=>tlPath,loadTimeline);
async function loadTimeline(path){
  tlPath=path; markTl(); if(!tlCache.has(path+'|'+P.rim)) setText('tlReadout','Computing 1950–2100…');
  try{ const r=await timelines([path],pathName(path)+', 1950–2100'); if(!r){ setText('tlReadout','Cancelled.'); return; }
    if(tlPath===path){ tlData=r[0]; drawHist(); readTimeline(); } }
  catch(err){ setText('tlReadout','The run failed: '+err.message); }
}
const era=y=>y<1970?'loads climb with fertiliser use':y<1988?'loads approach their peak':y<=1992?'peak loads and the Mnemiopsis outbreak':y<2005?'loads fall and the shelf recovers within years':y<2026?'loads are steady':'future path';
function readTimeline(){ if(!tlData) return; const s=tlData.series[tlYear-1950];
  setText('tlReadout','September '+tlYear+', '+pathName(tlPath)+': shelf bottom O₂ '+num(s.shelfO2)+' '+UM+(s.shelfO2<HYPOXIC?' (hypoxic)':'')+', chemocline '+num(s.chemocline)+' m, bottom H₂S '+num(s.bottomH2s)+' '+UM+', surface pH '+s.surfacePh.toFixed(2)+'; '+era(tlYear)+'.'); }
const YEAR_TICKS=[1950,1975,2000,2025,2050,2075,2100], yearOf=v=>String(Math.floor(v+0.001));
function drawHist(){
  if(!tlData){ lineChart('hist',{empty:'Choose a path above.'}); return; }
  const s=tlData.series, x=s.map(q=>Math.floor(q.year));
  lineChart('hist',{x:x,xFmt:yearOf,xTicks:YEAR_TICKS,cursor:tlYear,marks:[{x:2025,name:'today'}],rows:[
    {label:'Nutrient load (1 = today)',h:80,zero:true,dec:2,series:[{name:'Nutrient load',color:hue('load'),y:x.map(y=>loadAt(tlPath,y))}]},
    {label:'Shelf bottom O₂ in September, '+UM,unit:UM,zero:true,dec:0,series:[{name:'Shelf O₂',color:hue('o2'),y:s.map(q=>q.shelfO2)}],refs:[{v:60,name:'hypoxic below 60'}]},
    {label:'Chemocline depth, m (deeper is lower)',unit:'m',h:100,invert:true,dec:0,minSpan:40,series:[{name:'Chemocline',color:hue('chem'),y:s.map(q=>q.chemocline)}]}]});
}
function setYear(y){ tlYear=Math.max(1950,Math.min(2099,y)); $('scrub').value=tlYear; readTimeline(); if(tlData) drawHist(); }
$('scrub').oninput=()=>setYear(+$('scrub').value);
function stopPlay(){ clearInterval(tlTimer); tlTimer=null; setText('tlPlay','Play'); }
$('tlPlay').onclick=()=>{ if(tlTimer){ stopPlay(); return; }
  if(!tlData){ loadTimeline('middle'); return; }
  if(tlYear>=2099) setYear(1950);
  setText('tlPlay','Pause'); tlTimer=setInterval(()=>{ if(tlYear>=2099||current.id!=='sec-history') stopPlay(); else setYear(tlYear+1); },90); };
async function runComparison(){
  const r=await timelines(['recovery','middle','fossil'],'Three futures','cmpBtn').catch(err=>{ setText('tlReadout','The run failed: '+err.message); return null; });
  if(!r) return;
  $('compare').hidden=false; if(!tlData) loadTimeline('middle');
  const x=r[0].series.map(q=>Math.floor(q.year)), S=k=>r.map((d,i)=>({name:PATH_NAMES[i][1],color:hue(PATH_NAMES[i][2]),y:d.series.map(q=>q[k])}));
  const draw=()=>lineChart('cmpChart',{x:x,xFmt:yearOf,xTicks:YEAR_TICKS,marks:[{x:2025,name:'today'}],rows:[
    {label:'Shelf bottom O₂ in September, '+UM,unit:UM,zero:true,dec:0,h:170,series:S('shelfO2'),refs:[{v:60,name:'hypoxic below 60',left:true}]},
    {label:'Chemocline depth, m (deeper is lower)',unit:'m',invert:true,dec:0,minSpan:40,h:110,series:S('chemocline')}]});
  draw();
  const row=(n,f)=>'<tr><td>'+n+'</td>'+r.map(d=>'<td>'+f(d.diag)+'</td>').join('')+'</tr>';
  $('cmpTable').innerHTML='<table><thead><tr><th>September 2099</th>'+PATH_NAMES.map(p=>'<th>'+p[1]+'</th>').join('')+'</tr></thead><tbody>'
    +row('Shelf bottom O₂, '+UM,d=>num(d.shelfO2))+row('Coast bottom O₂, '+UM,d=>num(d.coastO2))+row('Chemocline, m',d=>num(d.chemocline))+row('Bottom H₂S, '+UM,d=>num(d.bottomH2s))
    +row('Anchovy index',d=>d.anchovyIndex.toFixed(2))+row('Surface pH',d=>d.surfacePh.toFixed(2))+row('Roman wreck at 210 m, wood left',d=>num(d.romanWreck)+' %')+'</tbody></table>';
}
$('cmpBtn').onclick=runComparison;

/* ===================== Section ===================== */
let secNut=1, secMode='today', secResult=null;
$('secNut').oninput=()=>{ secNut=+$('secNut').value; setText('secNutVal',times(secNut)); };
const secPanel=sciPanel({name:'sec',label:'Section, nine columns',charts:['secChart'],wait:'It takes about 8 seconds.',
  cfg:()=>secMode==='today'?{year:2025,rim:P.rim}:{years:P.years,nutrient:secNut,rim:P.rim,warming:P.warming,bosphorus:P.bosphorus},call:(bs,c)=>bs.section(c),
  say:(r,c)=>c.year?'September '+c.year+', after the real history since 1950.':'September after '+c.years+' years, nutrient load '+times(c.nutrient)+'.',
  draw:r=>{ secResult=r; paints('secChart',paintSection);
    $('secTableBox').innerHTML='<table><thead><tr><th>Column</th><th>Depth, m</th><th>Chemocline, m</th><th>Bottom O₂</th><th>Bottom H₂S</th></tr></thead><tbody>'
      +r.map(n=>'<tr><td>'+n.name+'</td><td>'+num(n.depth)+'</td><td>'+(n.bottomH2s>1?num(n.chemocline):'none')+'</td><td>'+num(n.bottomO2)+'</td><td>'+num(n.bottomH2s)+'</td></tr>').join('')+'</tbody></table>'; }});
$('secNut').onchange=()=>secPanel.changed();
const secModeShown=()=>{ $('secNut').disabled=secMode==='today'; };
segmented('secMode',[['today','Today','River load, winters and density layers as measured'],['settings','Your settings','Constant conditions, for the years set in “The sea now”']],()=>secMode,v=>{ secMode=v; secModeShown(); secPanel.changed(); });
secModeShown();
function paintSection(){
  if(!secResult){ emptyChart('secChart','Press “Run section”.',300); return; }
  const small=$('secChart').clientWidth<620, f=fit('secChart',{h:small?320:400}); if(!f) return;
  const g=f.g, W=f.W, x0=44, x1=W-6, y0=small?10:46, y1=f.H-8, n=secResult;
  const total=n.reduce((a,q)=>a+q.widthKm,0); let at=0; const c=n.map(q=>{ const m=(at+q.widthKm/2)/total; at+=q.widthKm; return m; });
  const zt=z=>z<300?0.72*z/300:0.72+0.28*(z-300)/300, tz=t=>t<0.72?t/0.72*300:300+(t-0.72)/0.28*300;
  const span=u=>{ let i=0; while(i<c.length-2&&u>c[i+1]) i++; return [i,Math.max(0,Math.min(1,(u-c[i])/(c[i+1]-c[i])))]; };
  const mix=(u,fn)=>{ const s=span(u); return fn(n[s[0]])*(1-s[1])+fn(n[s[0]+1])*s[1]; };
  const bed=u=>mix(u,q=>q.depth);
  const field=(u,z,k)=>{ const s=span(u), a=n[s[0]], b=n[s[0]+1]; let wa=1-s[1], wb=s[1];
    if(z>a.depth) wa*=0.001; if(z>b.depth) wb*=0.001;
    return (wa*interp(a.profile.z,a.profile[k],z)+wb*interp(b.profile.z,b.profile[k],z))/(wa+wb); };
  if(n._w!==W){ n._w=W; n._img=fieldImage(Math.round((x1-x0)/2),Math.round((y1-y0)/2),(u,v)=>{ const z=tz(v); return z>bed(u)+12?null:waterRGB(field(u,z,'o2'),field(u,z,'h2s')); }); }
  const X=u=>x0+u*(x1-x0), Y=z=>y0+zt(Math.min(600,z))*(y1-y0), K=ink();
  g.fillStyle=f.dark?'#3b3227':'#6f6250'; g.fillRect(x0,y0,x1-x0,y1-y0);
  g.drawImage(n._img,x0,y0,x1-x0,y1-y0);
  g.fillStyle=f.dark?'#3b3227':'#6f6250'; g.beginPath(); g.moveTo(x0,y1); for(let x=x0;x<=x1;x+=2) g.lineTo(x,Y(bed((x-x0)/(x1-x0)))); g.lineTo(x1,y1); g.closePath(); g.fill();
  f.font(11.5); g.fillStyle=K.muted; g.textAlign='right'; [0,100,200,300,600].forEach(z=>g.fillText(z+(z?'':' m'),x0-6,Y(z)+4));
  /* chemocline through the columns that have one */
  g.strokeStyle='#fff'; g.lineWidth=2; g.beginPath(); let pen=false;
  n.forEach((q,i)=>{ if(q.bottomH2s>1&&q.chemocline<q.depth){ pen?g.lineTo(X(c[i]),Y(q.chemocline)):g.moveTo(X(c[i]),Y(q.chemocline)); pen=true; } }); g.stroke(); g.lineWidth=1;
  if(!small){ let end=-99; g.textAlign='center'; n.forEach((q,i)=>{ const w=g.measureText(q.name).width, x=Math.max(w/2,Math.min(W-w/2,X(c[i]))), low=x-w/2<end+8;
      g.fillStyle=K.muted; g.fillText(q.name,x,low?36:18); g.strokeStyle=K.axis; g.beginPath(); g.moveTo(X(c[i]),low?40:22); g.lineTo(X(c[i]),y0); g.stroke(); if(!low) end=x+w/2; }); }
  const mid=n.findIndex(q=>q.name==='Basin centre'); f.font(12.5,'600'); g.fillStyle='#fff'; g.textAlign='center'; g.strokeStyle='rgba(6,16,26,.7)'; g.lineWidth=3.5;
  const lab='chemocline '+num(n[mid].chemocline)+' m'; g.strokeText(lab,X(c[mid]),Y(n[mid].chemocline)-8); g.fillText(lab,X(c[mid]),Y(n[mid].chemocline)-8); g.lineWidth=1;
}
paints('secChart',paintSection);

/* ===================== Map ===================== */
let mapNut=1, mapResult=null, ringResult=null; const mapCache=new Map(), placeCache=new Map();
/* grid bathymetry, as in src/grid2d.rs */
const GRID_DEPTHS=[[0,25,40,55,75,110,180,0,0,0],[30,40,55,70,120,500,1400,900,250,0],[35,50,90,350,1500,2100,2200,1800,700,180],
 [45,90,700,1900,2200,2200,2200,2000,900,120],[55,350,1500,2100,2200,2200,2100,1700,500,60],[60,800,1900,2200,2200,2100,1900,1100,250,50],[0,60,300,900,1500,1700,900,250,70,0]];
const MAP_KEYS=[['#c2412f','#d9574a','hypoxic, below 60 '+UM],['#e8b14a','#c98f22','low, 60–120'],['#3f97c4','#2f83b4','above 120'],['#33475a','#22303d','deep, no oxygen, H₂S']];
const DEPTH_KEYS=[['#a9d1e2','#4c86a0','to 90 m'],['#6fa9c4','#36708d','to 200 m'],['#3f7a9b','#245672','to 1,000 m'],['#1f5273','#163b52','deeper']];
const mapHeight=id=>Math.round($(id).clientWidth/1.62);
function paintMap(){
  const f=fit('mapChart',{h:mapHeight('mapChart')}); if(!f) return;
  const g=f.g, m=baseMap(f,0,0,f.W,f.H), cw=f.W/10, ch=f.H/7, di=f.dark?1:0;
  g.save(); m.basin(); g.clip();
  const cat=(cell,d)=>cell?(d>200&&cell.bottomH2s>5?3:cell.bottomO2<60?0:cell.bottomO2<120?1:2):(d<=90?0:d<=200?1:d<=1000?2:3);
  const keys=mapResult?MAP_KEYS:DEPTH_KEYS;
  GRID_DEPTHS.forEach((row,y)=>row.forEach((d,x)=>{ if(d<=0) return; g.fillStyle=keys[cat(mapResult&&mapResult.cells[y*10+x],d)][di]; g.fillRect(x*cw+1,y*ch+1,cw-2,ch-2); }));
  if(f.W>520){ f.font(12,'600'); g.textAlign='center';
    GRID_DEPTHS.forEach((row,y)=>row.forEach((d,x)=>{ if(d<=0||d>200) return; m.basin(); if(![-14,0,14].every(d=>m.inside((x+.5)*cw+d,(y+.5)*ch))) return; const c=mapResult&&mapResult.cells[y*10+x];
      g.lineWidth=3; g.strokeStyle='rgba(8,20,30,.55)'; const t=num(c?c.bottomO2:d); g.strokeText(t,(x+.5)*cw,(y+.5)*ch+4); g.fillStyle='#fff'; g.fillText(t,(x+.5)*cw,(y+.5)*ch+4); g.lineWidth=1; })); }
  g.restore(); m.coast();
  if(f.W>520){ m.label('Crimea',34.05,45.1,'center'); m.label('Sea of Azov',37.6,46.2,'center',true); }
  $('mapKeys').innerHTML='<b>'+(mapResult?'Bottom O₂ in September':'Depth')+'</b>'+keys.map(k=>'<span><i style="background:'+k[di]+'"></i>'+k[2]+'</span>').join('');
}
$('mapNut').oninput=()=>{ mapNut=+$('mapNut').value; setText('mapNutVal',times(mapNut)); };
$('mapRun').onclick=async()=>{
  const c={years:Math.min(P.years,40),nutrient:mapNut,rim:P.rim,warming:P.warming}, k=JSON.stringify(c);
  if(!$('mapRun')._job) setText('mapStatus','Computing 63 columns…');
  try{ const r=mapCache.get(k)||await compute('Map, 63 columns',bs=>bs.grid2d(c),{button:'mapRun'});
    if(!r){ setText('mapStatus','Cancelled.'); return; }
    cachePut(mapCache,k,r); mapResult=r; paintMap();
    setText('mapStatus','Nutrient load '+times(c.nutrient)+', '+c.years+' years: '+num(r.hypoxicAreaKm2)+' km² of the northwestern shelf is hypoxic in September (observed around 1990: about 40,000 km²).');
  }catch(err){ setText('mapStatus','The run failed: '+err.message); } };
/* depth of each ring node, as in src/ring.rs */
$('ringRun').onclick=async()=>{
  const c={years:P.years,nutrient:mapNut,rim:P.rim};
  try{ const r=await compute('Coastal ring',bs=>bs.ring(c),{button:'ringRun'}); if(!r) return; ringResult=r;
    const DEPTH=[55,44,50,80,120,150,90,70,2200];
    $('ringBox').innerHTML='<h3>Around the coast, nutrient load '+times(c.nutrient)+'</h3>'+r.map((n,i)=>{ const v=n.bottomO2, dead=v<1;
      return '<div class="ring-row"><span class="nm">'+n.name+', '+num(DEPTH[i])+' m</span><span class="ring-track"><span class="ring-bar '+(v<60?'hyp':v<120?'low':'')+'" style="width:'+Math.min(100,v/3.2)+'%"></span></span><span class="val">'
        +(dead?'no O₂, H₂S '+num(n.bottomH2s):num(v))+'</span></div>'; }).join('')+'<p class="hint">Bottom O₂ in September, '+UM+'. Depth matters: columns near the chemocline have little oxygen in any scenario.</p>';
  }catch(err){ setText('mapStatus','The run failed: '+err.message); } };
const PLACES=[
 {name:'Danube delta',lat:45.4,lon:29.7,side:'e',text:'Most of the sea’s nutrient load arrives here and feeds the shelf blooms.'},
 {name:'Odessa',lat:46.4,lon:30.7,side:'e',text:'The heart of the northwestern dead zone: shallow, river-fed and layered in summer.'},
 {name:'Varna',lat:43.2,lon:27.9,side:'e',text:'Fed by the Varna Lake canal and the Kamchia. The Danube plume fades on its way here, so the coast usually keeps its oxygen.'},
 {name:'Burgas',lat:42.5,lon:27.5,side:'e',text:'A shallow, sheltered bay close to the shelf break.'},
 {name:'Bosphorus',lat:41.2,lon:29.1,side:'n',text:'Fresher water leaves on top; salty Mediterranean water comes in below.'},
 {name:'Sevastopol',lat:44.6,lon:33.5,side:'s',text:'At the edge of the Crimean shelf, near the depth of the chemocline.'},
 {name:'Sinop',lat:42.0,lon:35.2,side:'n',text:'Sinop D lies off this coast at 325 m, with its mast standing after 1,500 years.'},
 {name:'Batumi',lat:41.6,lon:41.6,side:'w',text:'Deep water close to the shore, freshened by rain from the Caucasus.'},
 {name:'Central basin',lat:43.0,lon:34.0,side:'e',text:'2,200 m of water, the largest store of hydrogen sulfide on Earth.'}];
PLACES.forEach((p,i)=>{ const b=button('',p.name+': local forecast',()=>runPlace(i)); b.className='place-btn '+p.side;
  b.style.left=100*(p.lon-MAP_BOX.lon0)/(MAP_BOX.lon1-MAP_BOX.lon0)+'%'; b.style.top=100*(MAP_BOX.lat1-p.lat)/(MAP_BOX.lat1-MAP_BOX.lat0)+'%';
  b.innerHTML='<i></i><span>'+p.name+'</span>'; $('placeMarkers').appendChild(b); });
async function runPlace(i){
  [...$('placeMarkers').children].forEach((b,k)=>b.classList.toggle('on',k===i));
  const c={nutrient:P.nutrient,mixing:P.mixing,bosphorus:P.bosphorus,warming:P.warming,rim:P.rim}, k=i+JSON.stringify(c), p=PLACES[i], box=$('placeCard');
  if(!placeCache.has(k)) box.innerHTML='<p class="hint">Computing '+p.name+'…</p>';
  try{ const r=placeCache.get(k)||await compute(p.name,bs=>bs.place(i,c)); if(!r){ box.textContent=''; return; } cachePut(placeCache,k,r);
    const t=(n,v)=>'<div class="tile"><span>'+n+'</span><b>'+v+'</b></div>';
    box.innerHTML='<h3>'+p.name+'</h3><p class="hint">'+p.text+' September, settings of “The sea now”.</p><div class="tiles">'+t('Depth',num(r.depthM)+' m')+t('Surface temperature',r.surfaceTemp.toFixed(1)+' °C')+t('Bottom O₂',num(r.bottomO2)+' '+UM)+t('Bottom H₂S',num(r.bottomH2s)+' '+UM)
      +(r.bottomH2s>1?t('Chemocline',num(r.chemoclineM)+' m'):'')+'</div>';
  }catch(err){ box.textContent='The run failed: '+err.message; }
}
paints('mapChart',paintMap);

/* ===================== Ensembles ===================== */
const ENS_NAMES={nutrient:'Nutrient load',mixing:'Winter mixing',bosphorus:'Bosphorus inflow',rim:'Rim Current',warmingOffset:'Warming',kz:'Vertical mixing',production:'Production',martinB:'Sinking exponent',sediment:'Sediment fluxes',winterlessShare:'Oxygen in mild winters',haloclineShift:'Future halocline depth'};
const ensBars=(members,y,skip)=>divergingBars(Object.keys(ENS_NAMES).filter(k=>k!==skip).map(k=>[ENS_NAMES[k],spearman(members.map(m=>m.params[k]),y)]).sort((a,b)=>Math.abs(b[1])-Math.abs(a[1])),2);
const ensRow=(n,vals,d)=>{ const q=pctls(vals); return '<tr><td>'+n+'</td><td>'+fmtNum(q.p10,d)+'</td><td><b>'+fmtNum(q.med,d)+'</b></td><td>'+fmtNum(q.p90,d)+'</td></tr>'; };
const ENS_HEAD='<th>Low (10 %)</th><th>Median</th><th>High (90 %)</th></tr></thead><tbody>';
/* members run side by side; note and bar follow the count */
function runMembers(job,n,fill,one){ let done=0; $(fill).style.width='0%';
  return Promise.all(Array.from({length:n},(_,i)=>one(i).then(r=>{ done++; job.note=done+' of '+n; $(fill).style.width=100*done/n+'%'; return r; }))); }
let ensPath='middle', ensN=24, ensMetric='shelfO2', ensResult=null;
segmented('ensPaths',PATH_NAMES.map(p=>[p[0],p[1]]),()=>ensPath,v=>{ ensPath=v; });
segmented('ensCounts',[[12,'12'],[24,'24'],[48,'48'],[96,'96']],()=>ensN,v=>{ ensN=v; });
segmented('ensMetrics',[['shelfO2','Shelf O₂'],['chemocline','Chemocline'],['bottomH2s','Bottom H₂S']],()=>ensMetric,v=>{ ensMetric=v; drawEns(); });
$('ensRun').onclick=async()=>{
  const path=ensPath, n=ensN, rim=P.rim; if(!$('ensRun')._job) setText('ensStatus','Computing '+n+' members…');
  try{
    const r=await compute('Ensemble',(bs,job)=>Promise.all([bs.timeline(path,rim),runMembers(job,n,'ensProgFill',i=>bs.member(path,{rim:rim,members:n,seed:42,index:i}))]).then(v=>({path:path,central:v[0],members:v[1],t:took(job)})),{button:'ensRun'});
    if(!r){ $('ensProgFill').style.width='0%'; setText('ensStatus','Cancelled.'); return; }
    ensResult=r; const bad=pctls(r.members.map(m=>m.series.filter(s=>s.year>=2025.5&&s.shelfO2<HYPOXIC).length)).med;
    setText('ensStatus',n+' runs of the path “'+pathName(path)+'” in '+r.t+'. In the median run the shelf is hypoxic in '+num(bad)+' of the 74 Septembers after 2025.');
    const D=k=>r.members.map(m=>m.diag[k]), CH=r.members.map(m=>m.diag.chemocline-m.diag2025.chemocline);
    $('ensTableBox').innerHTML='<table><thead><tr><th>September 2099</th>'+ENS_HEAD+ensRow('Shelf bottom O₂, '+UM,D('shelfO2'),0)+ensRow('Chemocline, m',D('chemocline'),0)+ensRow('Chemocline change since 2025, m (− is shallower)',CH,0)+ensRow('Bottom H₂S, '+UM,D('bottomH2s'),0)+ensRow('Fish habitat down to, m',D('fish'),0)+ensRow('Surface pH',D('surfacePh'),2)+'</tbody></table>';
    $('ensSensBox').innerHTML='<h3>What drives the spread in 2099?</h3><p class="hint">Rank correlation with each parameter: +1 always moves the result up, −1 always down.'+(n<=24?' With so few runs only bars beyond about ±'+(2/Math.sqrt(n-1)).toFixed(1)+' mean something.':' Bars within about ±'+(2/Math.sqrt(n-1)).toFixed(1)+' can be chance.')+'</p><div class="two"><div><h4>Shelf bottom O₂</h4>'+ensBars(r.members,D('shelfO2'))+'</div><div><h4>Chemocline depth</h4>'+ensBars(r.members,D('chemocline'))+'</div></div><h4>Chemocline change from 2025 to 2099</h4><p class="hint">Leaves out how uncertain today’s depth is, so it shows the future alone.</p>'+ensBars(r.members,CH);
    drawEns();
  }catch(err){ setText('ensStatus','The run failed: '+err.message); } };
function drawEns(){
  if(!ensResult){ lineChart('ensChart',{empty:'Press “Run ensemble”.'}); return; }
  const m=ensResult.members, k=ensMetric, q=m[0].series.map((_,t)=>pctls(m.map(r=>r.series[t][k]))), name={shelfO2:'Shelf bottom O₂ in September, '+UM,chemocline:'Chemocline depth, m (deeper is lower)',bottomH2s:'Bottom H₂S, '+UM}[k], c=hue({shelfO2:'o2',chemocline:'chem',bottomH2s:'h2s'}[k]);
  lineChart('ensChart',{x:m[0].series.map(s=>Math.floor(s.year)),xFmt:yearOf,xTicks:YEAR_TICKS,marks:[{x:2025,name:'today'}],rows:[{label:name,h:250,dec:0,zero:k==='shelfO2',invert:k==='chemocline',minSpan:40,
    band:{lo:q.map(v=>v.p10),hi:q.map(v=>v.p90),color:c,name:'8 of 10 runs'},series:[{name:'Median',color:c,y:q.map(v=>v.med)},{name:'Without changes',color:ink().muted,dash:true,y:ensResult.central.series.map(s=>s[k])}],refs:k==='shelfO2'?[{v:60,name:'hypoxic below 60',left:true}]:[]}]});
}

/* ===================== Physics and chemistry ===================== */
/* storms */
const STORMS={rate:6,intensity:1}; let stormYears=10, stormMetric='chemocline';
const STORM_SETS=[['calm','Calm',{rate:2,intensity:0.7}],['modern','Modern',{rate:6,intensity:1}],['stormy','Stormy',{rate:12,intensity:1.6}]];
const presetOf=(sets,state)=>{ const s=sets.find(q=>Object.keys(q[2]).every(k=>q[2][k]===state[k])); return s?s[0]:null; };
const syncStorms=sliders('stormsControls',STORMS,[['rate','Outbreaks each winter',0,15,0.5,v=>v+' /yr','The number drawn varies from year to year'],['intensity','Strength',0.3,2.5,0.05,times,'Scales cooling and wind']],()=>{ markStorms(); stormsPanel.changed(); });
const markStorms=segmented('stormsPresets',STORM_SETS,()=>presetOf(STORM_SETS,STORMS),v=>{ Object.assign(STORMS,STORM_SETS.find(s=>s[0]===v)[2]); syncStorms(); stormsPanel.changed(); });
segmented('stormsYears',[[5,'5 yr'],[10,'10 yr'],[20,'20 yr']],()=>stormYears,v=>{ stormYears=v; stormsPanel.changed(); });
segmented('stormsMetric',[['chemocline','Chemocline'],['shelfO2','Shelf O₂'],['cilTemp','Cold layer'],['o2At100','O₂ at 100 m']],()=>stormMetric,v=>{ stormMetric=v; drawStorms(); });
const stormsPanel=sciPanel({name:'storms',label:'Storms',charts:['stormsTimeline','stormsChart'],wait:'It takes about 4 seconds.',
  cfg:()=>({rate:STORMS.rate,intensity:STORMS.intensity,years:stormYears,seed:readSeed('stormsSeed')}),call:(bs,c)=>bs.events(c),
  say:(r,c)=>r.events.length+' outbreaks in '+c.years+' years.',
  draw:r=>{ const s=r.events.reduce((a,e)=>!a||e.intensity>a.intensity?e:a,null);
    tiles({stRate:r.eventsPerYear.toFixed(1),stDegreeDays:s?num(r.meanDegreeDays)+' °C·days':'–',stDChem:signed(r.dChemoclineM,1)+' m',stDShelf:signed(r.dShelfO2,0)+' '+UM,stDCil:signed(r.dCilTemp,2)+' °C',stDO2:signed(r.dO2At100,0)+' '+UM,stMinSst:r.minSurfaceTemp.toFixed(1)+' °C',stStrongest:s?times(s.intensity)+', '+num(s.durationDays)+' days':'–'}); drawStorms(); }});
$('stormsSeed').onchange=()=>stormsPanel.changed();
function drawStorms(){
  const r=stormsPanel.result; if(!r){ paints('stormsTimeline',()=>fit('stormsTimeline',{h:1})); lineChart('stormsChart',{empty:'Press “Run storms”.'}); return; }
  const n=r.years.length, k=stormMetric;
  paints('stormsTimeline',()=>{ const f=fit('stormsTimeline',{h:96}); if(!f) return; const g=f.g,K=ink(),x0=f.W<560?44:54,x1=f.W-12,y1=70,t0=Math.floor(r.events.length?r.events[0].start:0),X=t=>x0+(x1-x0)*(t-t0)/(n+0.3), hi=Math.max(2,...r.events.map(e=>e.intensity));
    f.font(13,'600'); g.fillStyle=K.text; g.fillText('Outbreaks (height: strength)',2,14); g.strokeStyle=K.axis; g.beginPath(); g.moveTo(x0,y1); g.lineTo(x1,y1); g.stroke();
    g.fillStyle=hue('main'); r.events.forEach(e=>{ const h=44*e.intensity/hi; g.fillRect(X(e.start),y1-h,Math.max(2,X(e.start+e.durationDays/365)-X(e.start)-1),h); });
    f.font(11.5); g.fillStyle=K.muted; g.textAlign='center'; for(let i=0;i<=n;i+=n>10?5:1) g.fillText(i,X(t0+i),y1+18); });
  const info={chemocline:['Chemocline depth, m (deeper is lower)','m',1],shelfO2:['Shelf bottom O₂, '+UM,UM,0],cilTemp:['Cold Intermediate Layer, °C','°C',2],o2At100:['O₂ at 100 m, '+UM,UM,0]}[k];
  lineChart('stormsChart',{x:r.years.map((_,i)=>i+1),xLabel:'Year of the experiment, September values',rows:[{label:info[0],unit:info[1],dec:info[2],h:180,invert:k==='chemocline',series:[{name:'With outbreaks',color:hue('main'),dots:true,y:r.years.map(y=>y.withEvents[k])},{name:'Without',color:ink().muted,dash:true,y:r.years.map(y=>y.baseline[k])}]}]});
}
/* hysteresis */
let hyDriver='nutrient', hyMetric='shelfO2';
const hyFmt=v=>hyDriver==='nutrient'?times(v):signed(v,1)+' °C';
segmented('hyDriver',[['nutrient','Nutrients'],['warming','Warming']],()=>hyDriver,v=>{ hyDriver=v; hyPanel.changed(); });
segmented('hyMetric',[['shelfO2','Shelf O₂'],['chemocline','Chemocline'],['bottomH2s','Bottom H₂S']],()=>hyMetric,v=>{ hyMetric=v; drawHy(); });
const hyPanel=sciPanel({name:'hy',label:'Ramp up and down',charts:['hyChart'],wait:'It takes about 7 seconds.',cfg:()=>hyDriver==='nutrient'?{driver:'nutrient',low:0.5,high:2.5,steps:11,hold:8}:{driver:'warming',low:-1,high:4,steps:11,hold:8},call:(bs,c)=>bs.hysteresis(c),
  say:(r,c)=>(c.driver==='nutrient'?'Nutrient load 0.5 to 2.5 times today and back':'Warming −1 to +4 °C and back')+', 8 years at each of 11 levels.',
  draw:r=>{ const f=v=>isFinite(v)?hyFmt(v):'not reached'; tiles({hyLoopShelf:r.loopShelfO2.toFixed(1)+' '+UM,hyLoopChem:r.loopChemoclineM.toFixed(1)+' m',hyCrossUp:f(r.hypoxiaForcingUp),hyCrossDown:f(r.hypoxiaForcingDown),hyShelfPeak:num(r.up[r.up.length-1].shelfO2)+' '+UM,hyChemReturn:num(r.down[r.down.length-1].chemocline)+' vs '+num(r.up[0].chemocline)+' m'}); drawHy(); }});
function drawHy(){ const r=hyPanel.result; if(!r){ lineChart('hyChart',{empty:'Press “Run ramp”.'}); return; }
  const k=hyMetric, down=r.down.slice().reverse(), nut=hyPanel.cfg.driver==='nutrient';
  lineChart('hyChart',{x:r.up.map(p=>p.forcing),xFmt:v=>nut?(+v.toFixed(2))+'×':signed(v,1),xLabel:nut?'Nutrient load, times today':'Warming, °C',rows:[{label:{shelfO2:'Shelf bottom O₂, '+UM,chemocline:'Chemocline depth, m (deeper is lower)',bottomH2s:'Bottom H₂S, '+UM}[k],dec:k==='chemocline'?1:0,h:220,zero:k==='shelfO2',invert:k==='chemocline',
    series:[{name:'On the way up →',color:hue('main'),dots:true,y:r.up.map(p=>p[k])},{name:'← On the way down',color:hue('alt'),dots:true,dash:true,y:down.map(p=>p[k])}],refs:k==='shelfO2'?[{v:60,name:'hypoxic below 60'}]:[]}]}); }
/* water age */
const AGE={kz:1}, ageTxt=v=>v>=85?'over 85 yr':num(v)+' yr';
sliders('ageControls',AGE,[['kz','Vertical mixing',0.3,3,0.05,times,'Scales mixing at every depth']],()=>agePanel.changed());
const nearest=(rows,k,v)=>rows.reduce((a,b)=>Math.abs(b[k]-v)<Math.abs(a[k]-v)?b:a);
const agePanel=sciPanel({name:'age',live:true,label:'Tracers',cfg:()=>({kz:AGE.kz}),call:(bs,c)=>bs.age(c),say:()=>'Tracers in the model in 2025.',
  draw:r=>{ tiles({agePen:num(r.cfcPenetrationM)+' m',age100:ageTxt(r.age100m),ageSf6:ageTxt(nearest(r.layers,'depthM',100).ageSf6),age500:ageTxt(r.age500m),age1500:ageTxt(r.age1500m),ageFrac200:fmtNum(100*nearest(r.layers,'depthM',200).cfc12,1)+' %'});
    const L=r.layers; depthChart('ageChart',{z:L.map(l=>l.depthM),zMax:600,ticks:[0,100,200,300,400,500,600],refs:[{z:r.cfcPenetrationM,name:'1 % of the surface'}],facets:[
      {title:'Tracer, % of the surface value',min:0,max:100,unit:'%',series:[{name:'CFC-12',color:hue('main'),x:L.map(l=>100*l.cfc12)},{name:'SF₆',color:hue('alt'),x:L.map(l=>100*l.sf6)}]},
      {title:'Apparent age, years',min:0,max:90,unit:'yr',series:[{name:'from CFC-12',color:hue('main'),x:L.map(l=>l.ageCfc>=85?NaN:l.ageCfc)},{name:'from SF₆',color:hue('alt'),x:L.map(l=>l.ageSf6>=85?NaN:l.ageSf6)}]}]}); }});
/* methane */
const METH={depth:800,bubble:3,warming:0};
sliders('methControls',METH,[['depth','Seep depth',60,1500,10,v=>v+' m'],['bubble','Bubble radius',0.5,8,0.1,v=>v.toFixed(1)+' mm'],['warming','Warming of the bottom water',0,4,0.1,v=>signed(v,1)+' °C']],()=>methPanel.changed());
const methPanel=sciPanel({name:'meth',live:true,label:'Seep',cfg:()=>Object.assign({},METH),call:(bs,c)=>bs.methane(c),say:(r,c)=>'A bubble from '+num(c.depth)+' m.',
  draw:(r,c)=>{ const p=100*r.fractionToAtmosphere; tiles({methTop:num(r.hydrateTopM)+' m',methTopWarm:num(r.hydrateTopWarmedM)+' m',methFrac:fmtNum(p,p<1?2:p<10?1:0)+' %',methDiss:r.dissolutionDepthM>0?num(r.dissolutionDepthM)+' m':'not reached',methRise:fmtNum(r.riseTimeHours*60,0)+' min',methRadius:r.profile[r.profile.length-1].radiusMm.toFixed(1)+' mm'});
    const L=r.profile.slice().sort((a,b)=>a.depthM-b.depthM), zm=Math.max(700,c.depth+60);
    depthChart('methChart',{z:L.map(l=>l.depthM),zMax:zm,ticks:niceTicks(0,zm,7).ticks,refs:[{z:r.hydrateTopWarmedM,name:'hydrate stable below '+num(r.hydrateTopWarmedM)+' m'}],facets:[
      {title:'Methane left in the bubble, %',min:0,max:100,unit:'%',series:[{name:'Methane left',color:hue('main'),x:L.map(l=>100*l.fraction)}]},{title:'Bubble radius, mm',min:0,max:Math.max(...L.map(l=>l.radiusMm))*1.1,unit:'mm',series:[{name:'Radius',color:hue('alt'),x:L.map(l=>l.radiusMm)}]}]}); }});
/* alkalinity */
const ALK={dose:120,co2:600}; let alkMetric='Ph';
sliders('alkControls',ALK,[['dose','Alkalinity added',0,300,5,v=>v+' '+UM+' a year'],['co2','CO₂ in the air',350,900,10,v=>v+' ppm']],()=>alkPanel.changed());
segmented('alkMetric',[['Ph','pH'],['Omega','Aragonite saturation'],['Chemocline','Chemocline'],['ShelfO2','Shelf O₂']],()=>alkMetric,v=>{ alkMetric=v; drawAlk(); });
const alkPanel=sciPanel({name:'alk',label:'Alkalinity',charts:['alkChart'],wait:'It takes about 5 seconds.',cfg:()=>({dose:ALK.dose,years:30,co2:ALK.co2}),call:(bs,c)=>bs.alkalinity(c),say:(r,c)=>num(c.dose)+' '+UM+' a year for 30 years at '+c.co2+' ppm CO₂.',
  draw:r=>{ const l=r.years[r.years.length-1]; tiles({alkDPh:signed(r.dPh,3),alkDOmega:signed(r.dOmega,2),alkDPco2:signed(r.dPco2,0)+' µatm',alkEff:r.efficiency.toFixed(2),alkDChem:signed(l.dosedChemocline-l.baseChemocline,1)+' m',alkDShelf:signed(l.dosedShelfO2-l.baseShelfO2,1)+' '+UM}); drawAlk(); }});
function drawAlk(){ const r=alkPanel.result; if(!r){ lineChart('alkChart',{empty:'Press “Run dosing”.'}); return; } const k=alkMetric;
  lineChart('alkChart',{x:r.years.map((_,i)=>i+1),xLabel:'Year of dosing',rows:[{label:{Ph:'Surface pH',Omega:'Aragonite saturation at the surface',Chemocline:'Chemocline depth, m (deeper is lower)',ShelfO2:'Shelf bottom O₂, '+UM}[k],h:200,dec:{Ph:3,Omega:2}[k]||1,minSpan:{Ph:0.05,Omega:0.5}[k]||10,invert:k==='Chemocline',series:[{name:'With dosing',color:hue('main'),y:r.years.map(y=>y['dosed'+k])},{name:'Without',color:ink().muted,dash:true,y:r.years.map(y=>y['base'+k])}]}]}); }
/* Argo */
const ARGO={at:0,years:3,park:750,depth:1000,noise:true}, ARGO_DRIFT={v:0};
const ARGO_AT=[['Central basin',34,43],['Western gyre',32,43.8],['Off Varna',28.5,43.2],['NW shelf',30,45.5],['Sinop',35.2,42.3]];
const argoSet=k=>v=>{ ARGO[k]=v; if(k==='years'){ $('argoRun')._text='Deploy float ('+v+' yr)'; if(!$('argoRun')._job) setText('argoRun',$('argoRun')._text); } argoPanel.changed(); };
segmented('argoPresets',ARGO_AT.map((a,i)=>[i,a[0]]),()=>ARGO.at,argoSet('at'));
segmented('argoYears',[[1,'1 yr'],[3,'3 yr'],[5,'5 yr']],()=>ARGO.years,v=>argoSet('years')(v));
segmented('argoPark',[[200,'200 m'],[750,'750 m'],[1000,'1,000 m']],()=>ARGO.park,v=>argoSet('park')(v));
segmented('argoDepth',[[500,'500 m'],[1000,'1,000 m'],[2000,'2,000 m']],()=>ARGO.depth,v=>argoSet('depth')(v));
$('argoNoise').onclick=()=>{ ARGO.noise=!ARGO.noise; const b=$('argoNoise'); b.classList.toggle('on',ARGO.noise); b.setAttribute('aria-pressed',ARGO.noise); b.textContent='Sensor noise: '+(ARGO.noise?'on':'off'); argoPanel.changed(); };
$('argoDrift').oninput=()=>{ ARGO_DRIFT.v=+$('argoDrift').value; setText('argoDriftVal',ARGO_DRIFT.v.toFixed(1)+' '+UM+'/yr'); argoPanel.changed(); };
$('argoSeed').onchange=()=>argoPanel.changed();
const argoPanel=sciPanel({name:'argo',label:'Argo float',charts:['argoMap','argoChemo','argoProfile'],cfg:()=>({lon:ARGO_AT[ARGO.at][1],lat:ARGO_AT[ARGO.at][2],years:ARGO.years,seed:readSeed('argoSeed'),park:ARGO.park,profileDepth:ARGO.depth,noise:ARGO.noise,o2Drift:ARGO_DRIFT.v}),
  call:async (bs,c)=>{ if(!observed) observed=await bs.observed(); return bs.argo(c); },say:r=>r.cycles.length+' profiles, one every ten days.',
  draw:r=>{ const c=r.cycles, last=c[c.length-1], med=k=>pctls(c.map(q=>q[k])).med;
    tiles({aCycles:c.length,aDist:num(r.distanceKm)+' km',aChemo:num(med('chemoclineEst'))+' / '+num(med('chemoclineTrue'))+' m',aNo3:Math.max(...c.map(q=>q.nitrateMax)).toFixed(1),aRmseO2:num(r.rmseO2)+' '+UM,aRmseT:r.rmseTemp.toFixed(1)+' °C',aRmseS:r.rmseSal.toFixed(2)});
    $('argoTableBody').innerHTML=c.map((q,i)=>'<tr><td>'+(i+1)+'</td><td>'+num(q.day)+'</td><td>'+q.lon.toFixed(2)+'</td><td>'+q.lat.toFixed(2)+'</td><td>'+num(q.chemoclineEst)+'</td><td>'+num(q.chemoclineTrue)+'</td><td>'+num(q.o2At100)+'</td><td>'+q.nitrateMax.toFixed(1)+'</td></tr>').reverse().join('');
    paints('argoMap',paintArgoMap);
    lineChart('argoChemo',{x:c.map(q=>q.day/365.25),xFmt:v=>fmtNum(v,1),xLabel:'Years since deployment',rows:[{label:'Chemocline depth, m (deeper is lower)',unit:'m',dec:0,h:210,invert:true,minSpan:40,series:[{name:'Float',color:hue('main'),y:c.map(q=>q.chemoclineEst)},{name:'Model',color:ink().muted,dash:true,y:c.map(q=>q.chemoclineTrue)}]}]});
    const p=last.profile, z=p.map(q=>q.z), zm=Math.min(500,z[z.length-1]), R=k=>observed.filter(o=>isFinite(o[k])).map(o=>[o[k],o.z]), one=(t,k,h,a,b,u)=>({title:t,min:a,max:b,unit:u,series:[{name:'Float',color:hue(h),x:p.map(q=>q[k])}],rings:[{color:hue(h),pts:R(k)}]});
    depthChart('argoProfile',{z:z,zMax:zm,ticks:niceTicks(0,zm,6).ticks,facets:[one('Oxygen, '+UM,'o2','o2',0,340,UM),one('Temperature, °C','temp','temp',4,27,'°C'),one('Salinity','sal','sal',16,24,''),one('Nitrate, '+UM,'no3','no3',0,12,UM)],refs:[{z:last.chemoclineEst,name:'chemocline'}]}); }});
function paintArgoMap(){ const r=argoPanel.result; if(!r){ emptyChart('argoMap','The track appears here.',260); return; }
  const f=fit('argoMap',{h:mapHeight('argoMap')}); if(!f) return; const g=f.g, m=baseMap(f,0,0,f.W,f.H), c=r.cycles, K=ink();
  g.strokeStyle=hue('main'); g.lineWidth=2; g.lineJoin='round'; g.beginPath(); c.forEach((q,i)=>i?g.lineTo(m.X(q.lon),m.Y(q.lat)):g.moveTo(m.X(q.lon),m.Y(q.lat))); g.stroke();
  c.forEach(q=>{ g.fillStyle=hue('main'); g.beginPath(); g.arc(m.X(q.lon),m.Y(q.lat),2,0,7); g.fill(); });
  const a=c[0], b=c[c.length-1]; dot(g,m.X(a.lon),m.Y(a.lat),5,hue('aqua'),K.surface); dot(g,m.X(b.lon),m.Y(b.lat),5,hue('alt'),K.surface); m.label('start',a.lon+0.2,a.lat+0.12); m.label('end',b.lon+0.2,b.lat-0.22); }
paints('argoMap',paintArgoMap); lineChart('argoChemo',{empty:'Press “Deploy float”.'}); depthChart('argoProfile',{empty:'The latest profile appears here.'});

/* ===================== Straits and coasts ===================== */
const BOS={sill:35,width:700,freshwater:290,wind:1}; let bosYears=10;
const BOS_SETS=[['modern','Modern',{sill:35,width:700,freshwater:290,wind:1}],['open','Open strait',{sill:60,width:1400,freshwater:290,wind:1}],['closed','Closed strait',{sill:8,width:300,freshwater:290,wind:1}],['stormy','Stormy',{sill:35,width:700,freshwater:290,wind:2}],['wet','Wet climate',{sill:35,width:700,freshwater:550,wind:1}]];
/* bosphorus has no run button of its own: always live */
$('bosphControls').insertAdjacentHTML('afterend','<button id="bosphRun" hidden>Run</button>');
const syncBos=sliders('bosphControls',BOS,[['sill','Sill depth',5,80,1,v=>v+' m'],['width','Width at the sill',200,2000,25,v=>num(v)+' m'],['freshwater','River and rain surplus',0,700,10,v=>v+' km³/yr'],['wind','Storminess',0,3,0.1,times]],()=>{ markBos(); bosPanel.changed(); });
const markBos=segmented('bosphPresets',BOS_SETS,()=>presetOf(BOS_SETS,BOS),v=>{ Object.assign(BOS,BOS_SETS.find(s=>s[0]===v)[2]); syncBos(); bosPanel.changed(); });
segmented('bosphYears',[[1,'1 yr'],[5,'5 yr'],[10,'10 yr'],[25,'25 yr']],()=>bosYears,v=>{ bosYears=v; bosPanel.changed(); });
$('bosphSeed').onchange=()=>bosPanel.changed();
const bosPanel=sciPanel({name:'bosph',live:true,label:'Bosphorus',cfg:()=>Object.assign({},BOS,{years:bosYears,seed:readSeed('bosphSeed')}),call:(bs,c)=>bs.bosphorus(c),say:(r,c)=>'Mean of '+c.years+(c.years>1?' years.':' year.'),
  draw:(r,c)=>{ tiles({bUpper:num(r.meanUpper),bLower:num(r.meanLower),bNet:num(r.meanNet),bInterface:r.meanInterfaceM.toFixed(0)+' m',bBlocked:r.blockedDaysPerYear.toFixed(1)+' · '+num(r.longestBlockDays)+' d',bReversed:r.reversedDaysPerYear.toFixed(1),bSalt:r.saltImport.toFixed(1),bMult:times(r.effectiveMultiplier)});
    const p=r.points; lineChart('bosphChart',{x:p.map(q=>q.day/365.25),xFmt:v=>fmtNum(v,bosYears>5?0:1),tipX:v=>'Year '+fmtNum(v,2),xLabel:'Years',rows:[
      {label:'Flow, km³ a year',zero:true,dec:0,h:170,series:[{name:'Out, upper layer',color:hue('main'),y:p.map(q=>q.qUpper)},{name:'In, lower layer',color:hue('sal'),y:p.map(q=>q.qLower)}]},
      {label:'Black Sea above Marmara, cm',dec:0,h:80,series:[{name:'Sea-level difference',color:hue('aqua'),y:p.map(q=>q.dhCm)}]}]});
    paints('bosphSill',()=>paintSill(r,c)); }});
function paintSill(r,c){
  const f=fit('bosphSill',{h:300}); if(!f) return; const g=f.g, W=f.W, x0=40, x1=W-4, y0=30, y1=270, Y=z=>y0+(y1-y0)*z/90, K=ink(), t=Math.min(r.meanInterfaceM,c.sill), mid=(x0+x1)/2;
  g.fillStyle=alpha(hue('main'),f.dark?0.42:0.3); g.fillRect(x0,y0,x1-x0,Y(t)-y0); g.fillStyle=alpha(hue('sal'),f.dark?0.45:0.32); g.fillRect(x0,Y(t),x1-x0,y1-Y(t));
  g.fillStyle=f.dark?'#4a4136':'#8d8069'; g.beginPath(); g.moveTo(x0,y1); g.lineTo(x0,Y(82)); g.bezierCurveTo(mid-W*.15,Y(82),mid-W*.12,Y(c.sill),mid,Y(c.sill)); g.bezierCurveTo(mid+W*.12,Y(c.sill),mid+W*.15,Y(82),x1,Y(82)); g.lineTo(x1,y1); g.fill();
  f.font(11.5); g.fillStyle=K.muted; g.textAlign='right'; [0,30,60,90].forEach(z=>g.fillText(z+(z?'':' m'),x0-6,Y(z)+4));
  g.strokeStyle=K.text; g.setLineDash([5,4]); g.beginPath(); g.moveTo(x0,Y(t)); g.lineTo(x1,Y(t)); g.stroke(); g.setLineDash([]);
  f.font(13,'600'); g.fillStyle=K.text; g.textAlign='left'; g.fillText('Black Sea',x0,18); g.textAlign='right'; g.fillText('Marmara',x1,18);
  const arrow=(a,b,y,q,txt)=>{ const w=Math.max(1.5,Math.min(9,q/90)), s=b>a?1:-1; g.strokeStyle=g.fillStyle=K.text; g.lineWidth=w; g.beginPath(); g.moveTo(a,y); g.lineTo(b-s*(w+6),y); g.stroke(); g.beginPath(); g.moveTo(b,y); g.lineTo(b-s*(w+8),y-w-3); g.lineTo(b-s*(w+8),y+w+3); g.fill(); g.lineWidth=1; f.font(12.5); g.textAlign='center'; g.fillText(txt,(a+b)/2,y-w/2-6); };
  const up=Math.max(y0+20,(y0+Y(t))/2+8); arrow(x0+(x1-x0)*.2,x0+(x1-x0)*.8,up,r.meanUpper,num(r.meanUpper)+' km³/yr out');
  arrow(x1-10,x1-(x1-x0)*.3,Math.max(Y(t)+30,Y(58)),r.meanLower,num(r.meanLower)+' in');
  g.fillStyle='#fff'; g.textAlign='center'; f.font(12.5,'600'); if(c.sill<76) g.fillText('sill '+c.sill+' m',mid,Y(c.sill)+20); }
$('bosphApply').onclick=()=>{ const r=bosPanel.result; if(!r) return; const m=r.effectiveMultiplier; P.bosphorus=+Math.min(2.5,Math.max(0,m)).toFixed(2); $('scenName').value='Strait: '+times(P.bosphorus); syncInputs(); go('sec-cross'); doRun(); };
/* sea level */
const slPanel=sciPanel({name:'sl',live:true,label:'Sea level',cfg:()=>({}),call:bs=>bs.sealevel(),say:()=>'Mean of the daily strait model at each sea level.',
  draw:r=>{ const p=nearest(r.points,'deltaHCm',50), x=r.points.map(q=>q.deltaHCm); tiles({slLower:num(p.lowerKm3),slUpper:num(p.upperKm3),slBlocked:p.blockedDays.toFixed(1),slMult:times(p.multiplier)});
    lineChart('slChart',{x:x,xFmt:v=>signed(v,0)+' cm',xTicks:x,xLabel:'Sea level compared with today',rows:[{label:'Flow, km³ a year',dec:0,h:170,zero:true,series:[{name:'Out, upper layer',color:hue('main'),dots:true,y:r.points.map(q=>q.upperKm3)},{name:'In, lower layer',color:hue('sal'),dots:true,y:r.points.map(q=>q.lowerKm3)}]},{label:'Lower layer blocked, days a year',dec:1,h:90,zero:true,series:[{name:'Blocked',color:hue('alt'),dots:true,y:r.points.map(q=>q.blockedDays)}]}]}); }});
/* azov */
const AZ={don:28,warming:0}, seasonFmt=v=>MONTHS[Math.floor((v%1)*12+1e-6)%12]+' yr '+(Math.floor(v+1e-6)+1), yearTicks=n=>Array.from({length:Math.ceil(n)},(_,i)=>i);
sliders('azovControls',AZ,[['don','Don river flow',5,50,1,v=>v+' km³/yr','About 28 km³ a year before the recent dry years'],['warming','Warming',-1,4,0.5,v=>signed(v,1)+' °C']],()=>azovPanel.changed());
const azovPanel=sciPanel({name:'azov',live:true,label:'Azov',cfg:()=>Object.assign({},AZ),call:(bs,c)=>bs.azov(c),say:()=>'The first ten years from an average state.',
  draw:r=>{ tiles({azovSal:r.meanSalinity.toFixed(1),azovIce:num(100*r.meanIceFrac)+' %',azovNet:num(r.netKerch),azovTemp:r.summerTemp.toFixed(1)}); const m=r.months, x=calendar(m.length);
    lineChart('azovChart',{x:x,tipX:seasonFmt,xTicks:yearTicks(m.length/12),xFmt:v=>'year '+(v+1),rows:[{label:'Salinity',dec:1,h:100,minSpan:3,series:[{name:'Salinity',color:hue('sal'),y:m.map(q=>q.salinity)}]},{label:'Temperature, °C',unit:'°C',dec:1,h:110,series:[{name:'Temperature',color:hue('temp'),y:m.map(q=>q.temp)}]},{label:'Kerch Strait, km³ a year',dec:0,h:110,zero:true,series:[{name:'Out to the Black Sea',color:hue('main'),y:m.map(q=>q.kerchOut)},{name:'In from the Black Sea',color:hue('alt'),y:m.map(q=>q.kerchIn)}]}]}); }});
/* plume */
const PL={nutrient:1.85,pulse:0.6}, PL_SETS=[['modern','Today',{nutrient:1,pulse:0.6}],['peak','1990 peak',{nutrient:1.85,pulse:0.6}]];
const syncPlume=sliders('plumeControls',PL,[['nutrient','Nutrient load',0.4,2.6,0.05,times],['pulse','Strength of the spring flood',0,1.2,0.05,v=>v.toFixed(2)]],()=>{ markPlume(); plumePanel.changed(); });
const markPlume=segmented('plumePresets',PL_SETS,()=>presetOf(PL_SETS,PL),v=>{ Object.assign(PL,PL_SETS.find(s=>s[0]===v)[2]); syncPlume(); plumePanel.changed(); });
const plumePanel=sciPanel({name:'plume',label:'Dead zone by month',charts:['plumeChart'],wait:'It takes about 15 seconds.',cfg:()=>({nutrient:PL.nutrient,pulse:PL.pulse,years:5}),call:(bs,c)=>bs.plume(c),say:(r,c)=>'Nutrient load '+times(c.nutrient)+'.',
  draw:r=>{ const m=r.months; tiles({plumePeak:num(r.peakKm2)+' km²',plumePeakMonth:MONTHS[Math.round(r.peakMonth)%12],plumeMean:num(r.meanKm2)+' km²',plumeMonths:r.monthsAbove10k.toFixed(1),plumeMin:num(Math.min(...m.map(q=>q.hypoxicKm2)))+' km²',plumeFrac:num(r.peakKm2/400)+' %'});
    lineChart('plumeChart',{x:calendar(m.length),tipX:(v,i)=>MONTHS[Math.round(m[i].month)%12]+' yr '+(Math.floor(i/12)+1),xTicks:yearTicks(m.length/12),xFmt:v=>'year '+(v+1),rows:[{label:'Nutrient load (1 = today)',h:70,dec:2,zero:true,series:[{name:'Load',color:hue('load'),y:m.map(q=>q.nutrient)}]},{label:'Hypoxic area, km²',unit:'km²',h:180,dec:0,zero:true,series:[{name:'Hypoxic area',color:hue('area'),area:true,y:m.map(q=>q.hypoxicKm2)}],refs:[{v:40000,name:'observed 1990: 40,000',soft:r.peakKm2<15000}]}]}); }});
/* particles */
const PART={years:3}; let partSource=0; const PART_AT=['the Danube','Varna','the Bosphorus'];
segmented('partSource',[[0,'Danube'],[1,'Varna'],[2,'Bosphorus']],()=>partSource,v=>{ partSource=v; partPanel.changed(); });
sliders('partControls',PART,[['years','Time adrift',1,5,1,v=>v+' yr']],()=>partPanel.changed());
const partPanel=sciPanel({name:'part',live:true,label:'Particles',cfg:()=>({source:partSource,years:PART.years}),call:(bs,c)=>bs.particles(c),say:(r,c)=>r.ends.length+' particles, '+c.years+(c.years>1?' years':' year')+' after leaving '+PART_AT[c.source]+'.',
  draw:(r,c)=>{ tiles({partBeached:num(100*r.beachedFrac)+' %',partBg:num(100*r.fracBulgarianCoast)+' %',partExit:num(100*r.fracBosphorusExit)+' %',partMean:r.meanLon.toFixed(1)+'° E, '+r.meanLat.toFixed(1)+'° N'});
    const K=[['aqua','still afloat',e=>!e.beached&&!e.exited],['alt','on a beach',e=>e.beached],['sal','left through the Bosphorus',e=>e.exited]];
    $('partKeys').innerHTML=K.map(k=>'<span><i class="round" style="background:'+hue(k[0])+'"></i>'+k[1]+', '+r.ends.filter(k[2]).length+'</span>').join('');
    paints('partChart',()=>{ const f=fit('partChart',{h:mapHeight('partChart')}); if(!f) return; const m=baseMap(f,0,0,f.W,f.H); K.forEach(k=>r.ends.filter(k[2]).forEach(e=>dot(f.g,m.X(e.lon),m.Y(e.lat),4,hue(k[0]),ink().surface)));
      const s=[[29.7,45.2],[28,43.2],[29.1,41.25]][c.source]; f.g.lineWidth=2.5; f.g.strokeStyle=ink().text; f.g.beginPath(); f.g.arc(m.X(s[0]),m.Y(s[1]),10,0,7); f.g.stroke(); m.label('release',s[0]+0.35,s[1]+(c.source===2?0.45:-0.05)); }); }});
/* varna lake */
const VL={wastewater:1,canal:1};
sliders('varnaControls',VL,[['wastewater','Wastewater',0,3,0.1,times],['canal','Exchange through the canal',0,2.5,0.1,times]],()=>varnaPanel.changed());
const varnaPanel=sciPanel({name:'varna',live:true,label:'Varna Lake',cfg:()=>Object.assign({},VL),call:(bs,c)=>bs.varna(c),say:()=>'Five seasonal years.',
  draw:r=>{ tiles({varnaMinO2:num(r.minBottomO2),varnaDin:r.meanDin.toFixed(1),varnaAnoxic:num(100*r.anoxicMonthsFrac)+' %'}); const m=r.months;
    lineChart('varnaChart',{x:calendar(m.length),tipX:seasonFmt,xTicks:yearTicks(m.length/12),xFmt:v=>'year '+(v+1),rows:[{label:'Oxygen, '+UM,unit:UM,dec:0,h:170,zero:true,series:[{name:'Surface',color:hue('main'),y:m.map(q=>q.surfaceO2)},{name:'Bottom',color:hue('alt'),y:m.map(q=>q.bottomO2)}],refs:[{v:60,name:'hypoxic below 60'}]},{label:'Dissolved nitrogen, '+UM,unit:UM,dec:1,h:100,zero:true,series:[{name:'Nitrogen',color:hue('din'),y:m.map(q=>q.din)}]}]}); }});

/* ===================== The past ===================== */
let paleoMode='gradual'; const bpFmt=v=>v===0?'now':num(v), BP_TICKS=[10000,8000,6000,4000,2000,0], MODES=[['gradual','Gradual'],['catastrophic','Sudden flood']];
segmented('paleoModes',MODES,()=>paleoMode,v=>{ paleoMode=v; paleoPanel.changed(); });
const ONSET_SPAN={a:7800,b:7500,name:'onset in cores'};
const paleoPanel=sciPanel({name:'paleo',label:'10,000 years',charts:['paleoChart'],cfg:()=>({catastrophic:paleoMode==='catastrophic'}),call:(bs,c)=>bs.paleo(c),say:(r,c)=>(c.catastrophic?'Sudden flood':'Gradual inflow')+': anoxia begins '+(isFinite(r.onsetBp)?num(r.onsetBp)+' years ago.':'never.'),
  draw:r=>{ const d=r.diag, s=r.series; tiles({pOnset:isFinite(r.onsetBp)?num(r.onsetBp)+' yr ago':'never',pChemo:num(d.chemocline)+' m',pH2s:num(d.bottomH2s)+' '+UM,pSal:d.deepSal.toFixed(1)});
    lineChart('paleoChart',{x:s.map(q=>q.bp),xFlip:true,xMin:0,xMax:10000,xTicks:BP_TICKS,xFmt:bpFmt,tipX:v=>num(v)+' years ago',xLabel:'Years before present',spans:[ONSET_SPAN],marks:isFinite(r.onsetBp)?[{x:r.onsetBp,name:'model onset',row:1}]:[],rows:[
      {label:'Salinity',dec:1,h:100,zero:true,series:[{name:'Deep water',color:hue('sal'),y:s.map(q=>q.deepSal)},{name:'Surface',color:hue('main'),y:s.map(q=>q.surfaceSal)}]},
      {label:'Bottom H₂S, '+UM,unit:UM,dec:0,h:110,zero:true,series:[{name:'H₂S',color:hue('h2s'),y:s.map(q=>q.bottomH2s)}]},
      {label:'Organic carbon buried (1 = today)',dec:2,h:100,zero:true,series:[{name:'Burial',color:hue('green'),y:s.map(q=>q.burialIndex)}]}]}); }});
/* paleo ensemble */
let peN=6, peMode='gradual', peMetric='burialIndex', peResult=null;
segmented('paleoEnsCounts',[[4,'4'],[6,'6'],[12,'12'],[24,'24']],()=>peN,v=>{ peN=v; }); segmented('paleoEnsModes',MODES,()=>peMode,v=>{ peMode=v; });
segmented('paleoEnsMetrics',[['burialIndex','Carbon burial'],['bottomH2s','Bottom H₂S'],['chemocline','Chemocline']],()=>peMetric,v=>{ peMetric=v; drawPe(); });
$('paleoEnsRun').onclick=async()=>{ const n=peN, cat=peMode==='catastrophic', seed=readSeed('paleoEnsSeed'); if(!$('paleoEnsRun')._job) setText('paleoEnsStatus','Computing '+n+' runs of 10,000 years, '+(useWorkers?CORES:1)+' at a time…');
  try{ const r=await compute('Paleo ensemble',(bs,job)=>runMembers(job,n,'paleoEnsProgFill',i=>bs.paleoMember({catastrophic:cat,members:n,seed:seed,index:i})).then(m=>({members:m,t:took(job)})),{button:'paleoEnsRun'});
    if(!r){ $('paleoEnsProgFill').style.width='0%'; setText('paleoEnsStatus','Cancelled.'); return; }
    peResult=r; const D=k=>r.members.map(m=>m[k]), q=pctls(D('onsetBp')); setText('paleoEnsStatus',n+' runs in '+r.t+'. Anoxia begins '+num(q.p10)+' to '+num(q.p90)+' years ago in 8 of 10 runs.');
    $('paleoEnsTableBox').innerHTML='<table><thead><tr><th>'+n+' runs</th>'+ENS_HEAD+ensRow('Anoxia begins, years ago (cores: 7,500–7,800)',D('onsetBp'),0)+ensRow('Chemocline now, m',D('presentChemocline'),0)+ensRow('Bottom H₂S now, '+UM,D('presentBottomH2s'),0)+ensRow('Highest carbon burial (1 = today)',D('burialMax'),1)+'</tbody></table>';
    $('paleoEnsSensBox').innerHTML='<h3>What moves the date of onset?</h3><p class="hint">Rank correlation. Positive means anoxia begins earlier.</p>'+ensBars(r.members.filter(m=>isFinite(m.onsetBp)),D('onsetBp').filter(isFinite),'haloclineShift'); drawPe();
  }catch(err){ setText('paleoEnsStatus','The run failed: '+err.message); } };
function drawPe(){ if(!peResult){ lineChart('paleoEnsChart',{empty:'Press “Run paleo ensemble”.'}); return; } const m=peResult.members, k=peMetric, q=m[0].series.map((_,t)=>pctls(m.map(r=>r.series[t][k]))), c=hue({burialIndex:'green',bottomH2s:'h2s',chemocline:'chem'}[k]);
  lineChart('paleoEnsChart',{x:m[0].series.map(s=>s.bp),xFlip:true,xMin:0,xMax:10000,xTicks:BP_TICKS,xFmt:bpFmt,tipX:v=>num(v)+' years ago',xLabel:'Years before present',spans:[ONSET_SPAN],rows:[{label:{burialIndex:'Organic carbon buried (1 = today)',bottomH2s:'Bottom H₂S, '+UM,chemocline:'Chemocline depth, m (deeper is lower)'}[k],h:240,dec:k==='burialIndex'?2:0,zero:k!=='chemocline',invert:k==='chemocline',band:{lo:q.map(v=>v.p10),hi:q.map(v=>v.p90),color:c,name:'8 of 10 runs'},series:[{name:'Median',color:c,y:q.map(v=>v.med)}]}]}); }
/* sediment core */
const CORE={sedRate:16,bioturbation:4,compaction:1.2}; let coreMode='gradual';
sliders('sedCoreControls',CORE,[['sedRate','Sedimentation',6,40,0.5,v=>v+' cm per 1,000 yr'],['bioturbation','Burrowing depth',0,15,0.5,v=>v+' cm','Burrowers blur the record where oxygen lets them live'],['compaction','Compaction scale',0.5,3,0.1,v=>v.toFixed(1)+' m','Smaller means more compaction']],()=>corePanel.changed());
segmented('sedCoreModes',MODES,()=>coreMode,v=>{ coreMode=v; corePanel.changed(); });
const UNITS={1:['Unit I','ooze','#e8ddba','#3d3216'],2:['Unit II','sapropel','#4b3a2e','#fff'],3:['Unit III','lake mud','#8a97a5','#10202c']};
const corePanel=sciPanel({name:'sedCore',label:'Sediment core',charts:['sedCoreChart'],wait:'The first core takes as long as the 10,000-year run; later ones take a moment.',cfg:()=>({catastrophic:coreMode==='catastrophic',sedRate:CORE.sedRate,bioturbation:CORE.bioturbation,compaction:CORE.compaction}),call:(bs,c)=>bs.core(c),say:(r,c)=>(c.catastrophic?'Sudden flood':'Gradual inflow')+', '+num(r.lengthCm)+' cm of sediment.',
  draw:r=>{ const L=r.layers, b=(y,c)=>y>0?num(y)+' yr · '+num(c)+' cm':'none'; tiles({scLength:num(r.lengthCm)+' cm',scUnit2:b(r.unit2OnsetBp,r.unit2OnsetCm),scUnit1:b(r.unit1BaseBp,r.unit1BaseCm),scToc:r.tocMaxPct.toFixed(1)+' / '+r.tocModernPct.toFixed(1)+' %',scReservoir:num(L[0].age14cBp-L[0].ageBp)+' yr',scSmear:num(r.boundarySmearYears)+' yr'});
    const X=(k,name,h,unit)=>({title:name,min:0,max:Math.max(...L.map(l=>l[k]))*1.1,unit:unit,series:[{name:name.split(',')[0],color:hue(h),x:L.map(l=>l[k])}]});
    depthChart('sedCoreChart',{z:L.map(l=>l.depthCm),zMax:r.lengthCm,unit:'cm',ticks:niceTicks(0,r.lengthCm,7).ticks,h:520,
      gutter:{w:92,draw:(g,x0,x1,Y,f)=>{ let a=0; for(let i=1;i<=L.length;i++){ if(i<L.length&&L[i].unit===L[a].unit) continue; const u=UNITS[L[a].unit], ya=Y(Math.max(0,L[a].depthCm-0.5)), yb=Y(Math.min(r.lengthCm,L[i-1].depthCm+0.5));
          g.fillStyle=u[2]; g.fillRect(x0,ya,x1-x0,yb-ya); if(L[a].unit===2){ g.fillStyle='rgba(255,232,190,.16)'; for(let y=ya+3;y<yb-2;y+=6) g.fillRect(x0,y,x1-x0,2); }
          if(yb-ya>34){ g.textAlign='center'; f.font(12.5,'600'); g.fillStyle=u[3]; g.fillText(u[0],(x0+x1)/2,(ya+yb)/2-2); f.font(11.5); g.fillText(u[1],(x0+x1)/2,(ya+yb)/2+13); } a=i; } }},
      refs:[[r.unit1BaseBp,r.unit1BaseCm],[r.unit2OnsetBp,r.unit2OnsetCm]].filter(q=>q[0]>0).map(q=>({z:q[1],name:num(q[0])+' yr'})),
      facets:[X('tocPct','Organic carbon, %','green','%'),X('caco3Pct','Carbonate, %','yellow','%'),X('pyritePct','Pyrite, %','violet','%'),{title:'Age, years',min:0,max:Math.max(...L.map(l=>l.age14cBp))*1.05,unit:'yr',series:[{name:'True age',color:hue('main'),x:L.map(l=>l.ageBp)},{name:'¹⁴C age',color:hue('alt'),dash:true,x:L.map(l=>l.age14cBp)}]}]}); }});
depthChart('sedCoreChart',{empty:'Press “Run core”.'});
/* flood test */
const FL={bioturbation:4};
sliders('floodControls',FL,[['bioturbation','Burrowing depth',0,15,0.5,v=>v+' cm']],()=>floodPanel.changed());
const floodPanel=sciPanel({name:'flood',label:'Two cores',wait:'The first run takes up to a minute; later ones take a moment.',cfg:()=>({bioturbation:FL.bioturbation}),call:(bs,c)=>bs.floodtest(c),say:(r,c)=>'Burrowing depth '+c.bioturbation+' cm.',
  draw:r=>{ tiles({floodOnset:num(r.gradualOnsetBp)+' / '+num(r.catastrophicOnsetBp)+' yr ago',floodDOnset:num(Math.abs(r.dOnsetBp))+' yr',floodToc:r.gradualTocMax.toFixed(1)+' / '+r.catastrophicTocMax.toFixed(1)+' %',floodWidth:num(r.tocWidthGradualCm)+' / '+num(r.tocWidthCatastrophicCm)+' cm',floodC14:signed(r.c14JumpGradual,0)+' / '+signed(r.c14JumpCatastrophic,0)+' yr',floodLength:num(r.gradualLengthCm)+' / '+num(r.catastrophicLengthCm)+' cm'});
    const rows=[['Width of the rise in organic carbon, cm',r.tocWidthGradualCm,r.tocWidthCatastrophicCm,0],['Highest organic carbon, %',r.gradualTocMax,r.catastrophicTocMax,1],['¹⁴C jump at the boundary, years',r.c14JumpGradual,r.c14JumpCatastrophic,0]];
    $('floodBars').innerHTML='<div class="keys"><span><i class="g"></i>Gradual</span><span><i class="f"></i>Sudden flood</span></div>'+rows.map(q=>{ const m=Math.max(Math.abs(q[1]),Math.abs(q[2]),1e-9), one=(v,c)=>'<div class="pair"><span class="ring-track"><span class="'+c+'" style="width:'+100*Math.max(0,v)/m+'%"></span></span><span class="val">'+fmtNum(v,q[3])+'</span></div>'; return '<h4>'+q[0]+'</h4>'+one(q[1],'g')+one(q[2],'f'); }).join(''); }});
/* wrecks */
const wreckPanel=sciPanel({name:'wreck',label:'Shipwrecks',charts:['wreckChart'],cfg:()=>({years:P.years,nutrient:P.nutrient,mixing:P.mixing,bosphorus:P.bosphorus,warming:P.warming,rim:P.rim}),call:(bs,c)=>bs.wrecks(c.years,c),say:(r,c)=>'Nutrients '+times(c.nutrient)+', mixing '+times(c.mixing)+', warming '+signed(c.warming,1)+' °C, after '+c.years+' years.',
  draw:r=>{ paints('wreckChart',()=>paintWrecks(r)); $('wreckTableBox').innerHTML='<table><thead><tr><th>Wreck</th><th>Date</th><th>Depth, m</th><th>O₂</th><th>H₂S</th><th>Wood left</th><th>Iron left</th></tr></thead><tbody>'+r.wrecks.map(w=>'<tr><td>'+w.name+'</td><td>'+w.era.replace('-','–')+'</td><td>'+num(w.depth)+'</td><td>'+num(w.o2)+'</td><td>'+num(w.h2s)+'</td><td>'+num(100*w.wood)+' %</td><td>'+num(100*w.iron)+' %</td></tr>').join('')+'</tbody></table>'; }});
onFirstShow['sec-wrecks']=()=>wreckPanel.go();
function paintWrecks(r){
  const f=fit('wreckChart',{h:380}); if(!f) return; const g=f.g, K=ink(), x0=44, x1=f.W-10, y0=34, y1=350, pos=z=>z<400?0.62*z/400:0.62+0.38*(z-400)/1800, Y=z=>y0+(y1-y0)*pos(z), X=v=>x0+(x1-x0)*v, small=f.W<620;
  f.font(13,'600'); g.fillStyle=K.text; g.fillText('Wood left, %'+(f.W>520?': line after 1,500 years, dots are the wrecks':''),2,16);
  f.font(11.5); [0,100,200,300,400,1000,2000].forEach(z=>{ const y=Math.round(Y(z))+.5; g.strokeStyle=K.grid; g.beginPath(); g.moveTo(x0,y); g.lineTo(x1,y); g.stroke(); g.fillStyle=K.muted; g.textAlign='right'; g.fillText(num(z)+(z?'':' m'),x0-6,y+4); });
  [0,.25,.5,.75,1].forEach(v=>{ g.strokeStyle=K.grid; g.beginPath(); g.moveTo(X(v),y0); g.lineTo(X(v),y1); g.stroke(); g.fillStyle=K.muted; g.textAlign='center'; g.fillText(num(100*v),Math.min(X(v),x1-8),y1+18); });
  g.strokeStyle=hue('main'); g.lineWidth=2; g.beginPath(); r.profile.forEach((p,i)=>{ if(p[0]<=2200) i?g.lineTo(X(p[1]),Y(p[0])):g.moveTo(X(p[1]),Y(p[0])); }); g.stroke(); g.lineWidth=1;
  let lastY=-99; r.wrecks.slice().sort((a,b)=>a.depth-b.depth).forEach(w=>{ const y=Y(w.depth), x=X(w.wood); dot(g,x,y,5,hue('alt'),K.surface); let ly=Math.max(y+4,lastY+15); lastY=ly; f.font(12); const right=x<(x0+x1)/2; g.textAlign=right?'left':'right'; halo(g,small?w.name.split(' (')[0].slice(0,22):w.name,x+(right?10:-10),ly,K); });
}

/* ===================== Life ===================== */
const FW={fishing:1,invasion:1982,beroe:1997,nutrient:1,warming:0}, FW_NEVER={invasion:false,beroe:false}; let fwEnd=2025, fwSet='hist';
const FW_SETS=[['hist','As it happened',{}],['noinv','No Mnemiopsis',{never:'invasion'}],['nober','No Beroe',{never:'beroe'}],['nofish','No fishing',{fishing:0}],['warm','Warmer, to 2100',{warming:3,end:2100}]];
$('fwControls').insertAdjacentHTML('afterend','<button id="fwRun" hidden>Run</button>');
const syncFwS=sliders('fwControls',FW,[['fishing','Fishing',0,2,0.05,times,'1 follows the historical catch'],['invasion','Mnemiopsis arrives',1975,2000,1,String],['beroe','Beroe arrives',1990,2020,1,String],['nutrient','Food supply',0.5,2,0.05,times],['warming','Warmer winters',-1,4,0.1,v=>signed(v,1)+' °C']],()=>{ fwSet=null; markFw(); fwPanel.changed(); });
['invasion','beroe'].forEach(k=>{ const p=syncFwS.parts[k], b=button('Never','Leave this species out',()=>{ FW_NEVER[k]=!FW_NEVER[k]; fwSet=null; syncFw(); fwPanel.changed(); }); b.className='mini'; p.never=b; p.l.after(b); const w=document.createElement('div'); w.className='with-mini'; p.l.replaceWith(w); w.append(p.l,b); });
const markFw=segmented('fwPresets',FW_SETS,()=>fwSet,v=>{ const s=FW_SETS.find(q=>q[0]===v)[2]; Object.assign(FW,{fishing:1,invasion:1982,beroe:1997,nutrient:1,warming:0},s.fishing!=null?{fishing:s.fishing}:{},s.warming?{warming:s.warming}:{}); FW_NEVER.invasion=s.never==='invasion'; FW_NEVER.beroe=s.never==='beroe'; fwEnd=s.end||2025; fwSet=v; syncFw(); fwPanel.changed(); });
const markFwEnd=segmented('fwEnd',[[2025,'2025'],[2050,'2050'],[2100,'2100']],()=>fwEnd,v=>{ fwEnd=v; fwSet=null; markFw(); fwPanel.changed(); });
function syncFw(){ syncFwS(); markFw(); markFwEnd(); ['invasion','beroe'].forEach(k=>{ const p=syncFwS.parts[k], n=FW_NEVER[k]; p.i.disabled=n; if(n) p.v.textContent='never'; p.never.classList.toggle('on',n); p.never.setAttribute('aria-pressed',n); }); }
syncFw();
const fwPanel=sciPanel({name:'fw',live:true,label:'Food web',cfg:()=>({fishing:FW.fishing,invasion:FW_NEVER.invasion?0:FW.invasion,beroe:FW_NEVER.beroe?0:FW.beroe,nutrient:FW.nutrient,warming:FW.warming,endYear:fwEnd}),
  call:async (bs,c)=>{ const r=await Promise.all([bs.foodweb(c),bs.foodweb({endYear:c.endYear})]); r[0].base=r[1]; return r[0]; },say:(r,c)=>'1950 to '+c.endYear+'.',
  draw:(r,c)=>{ const b=r.base, same=JSON.stringify(c)===JSON.stringify({fishing:1,invasion:1982,beroe:1997,nutrient:1,warming:0,endYear:c.endYear}), y=r.years;
    tiles({fwCrash:r.anchovyPeak.toFixed(2)+' → '+r.anchovyTrough.toFixed(2),fwRatio:r.crashRatio.toFixed(2),fwMPeak:r.mnemiopsisPeak<0.005?'none':r.mnemiopsisPeak.toFixed(2)+' · '+num(r.mnemiopsisPeakYear).replace(',',''),fwRecentA:r.anchovyRecent.toFixed(2),fwRecentM:r.mnemiopsisRecent.toFixed(2),fwEff:r.effectiveMnemiopsis.toFixed(2)});
    setText('fwCompare',same?'This is history as it happened. Pick another preset to compare with it.':'At its lowest the anchovy stock keeps '+num(100*r.crashRatio)+' % of its peak, against '+num(100*b.crashRatio)+' % in history. Stock in the last ten years: '+r.anchovyRecent.toFixed(2)+' against '+b.anchovyRecent.toFixed(2)+'.');
    const S=(k,n)=>({name:n,color:hue(k),y:y.map(q=>q[k])}), marks=[]; if(c.invasion) marks.push({x:c.invasion,name:'Mnemiopsis arrives'}); if(c.beroe) marks.push({x:c.beroe,name:'Beroe arrives',row:1});
    lineChart('fwChart',{x:y.map(q=>q.year),xFmt:yearOf,xTicks:niceTicks(1950,c.endYear,6).ticks,marks:marks,rows:[{label:'Anchovy, relative',dec:2,h:150,zero:true,series:[S('anchovy','This run')].concat(same?[]:[{name:'History',color:ink().muted,dash:true,y:b.years.map(q=>q.anchovy)}])},{label:'Jellies and plankton, relative',dec:2,h:160,zero:true,series:[S('mnemiopsis','Mnemiopsis'),S('beroe','Beroe'),{name:'Zooplankton',color:hue('zoo'),y:y.map(q=>q.zoo)}]}]}); }});
$('fwApply').onclick=()=>{ const r=fwPanel.result; if(!r) return; P.mnemiopsis=+Math.min(1,r.effectiveMnemiopsis).toFixed(2); syncInputs(); go('sec-cross'); doRun(); };
const NO={nutrient:1,warming:0};
sliders('nocControls',NO,[['nutrient','Nutrient load',0.3,2.5,0.05,times],['warming','Warming',-1,4,0.5,v=>signed(v,1)+' °C']],()=>nocPanel.changed());
const nocPanel=sciPanel({name:'noc',live:true,label:'Noctiluca',cfg:()=>Object.assign({},NO),call:(bs,c)=>bs.noctiluca(c),say:()=>'Yearly values.',
  draw:r=>{ tiles({nocMean:r.meanNoctiluca.toFixed(2),nocBloom:num(100*r.bloomYearsFrac)+' %',nocMnem:r.meanMnemiopsis.toFixed(2)}); const y=r.years; lineChart('nocChart',{x:y.map(q=>q.year),xFmt:yearOf,xLabel:'Years',rows:[{label:'Biomass, relative',dec:2,h:220,zero:true,series:[{name:'Noctiluca',color:hue('noctiluca'),y:y.map(q=>q.noctiluca)},{name:'Mnemiopsis',color:hue('sal'),y:y.map(q=>q.mnemiopsis)},{name:'Zooplankton',color:hue('zoo'),y:y.map(q=>q.zoo)}]}]}); }});
const FI={quota:0.35,control:0.3};
sliders('fishControls',FI,[['quota','Anchovy quota',0,1.2,0.05,v=>v.toFixed(2),'Share of the historical fishing pressure'],['control','Effort against Mnemiopsis',0,1,0.05,v=>v.toFixed(2)]],()=>fishPanel.changed());
const fishPanel=sciPanel({name:'fish',live:true,label:'Quota',cfg:()=>Object.assign({},FI),call:(bs,c)=>bs.fisheries(c),say:()=>'2025 to 2075.',
  draw:r=>{ tiles({fishScore:num(r.score),fishCatch:r.totalCatch.toFixed(1),fishFinal:r.finalAnchovy.toFixed(2),fishMin:r.minAnchovy.toFixed(2)}); const y=r.years; lineChart('fishChart',{x:y.map(q=>q.year),xFmt:yearOf,rows:[{label:'Anchovy stock, relative',dec:2,h:140,zero:true,series:[{name:'Stock',color:hue('anchovy'),y:y.map(q=>q.anchovy)}]},{label:'Catch a year, relative',dec:3,h:110,zero:true,series:[{name:'Catch',color:hue('alt'),y:y.map(q=>q.catch)}]}]}); }});

/* ===================== Play ===================== */
const CO={severity:1.6,freshwater:1};
sliders('coldControls',CO,[['severity','Winter severity',0.5,2.5,0.1,times],['freshwater','Fresh water',0.5,1.5,0.05,times]],()=>coldPanel.changed());
const coldPanel=sciPanel({name:'cold',label:'Cold winters',charts:['coldChart'],wait:'It takes about 3 seconds.',cfg:()=>Object.assign({},CO),call:(bs,c)=>bs.coldevent(c),say:(r,c)=>'Severity '+times(c.severity)+', fresh water '+times(c.freshwater)+'.',
  draw:r=>{ tiles({coldScore:num(r.score)+' / 500',coldChem:num(r.baselineChemocline)+' → '+num(r.finalChemocline)+' m',coldCil:r.minCilTemp.toFixed(1)+' °C'}); const y=r.years; lineChart('coldChart',{x:y.map((_,i)=>i+1),xLabel:'Winter',rows:[{label:'Chemocline depth, m (deeper is lower)',unit:'m',invert:true,dec:0,h:120,minSpan:20,series:[{name:'Chemocline',color:hue('chem'),dots:true,y:y.map(q=>q.chemocline)}]},{label:'Shelf bottom O₂, '+UM,unit:UM,dec:0,h:100,zero:true,series:[{name:'Shelf O₂',color:hue('o2'),dots:true,y:y.map(q=>q.shelfO2)}]},{label:'Cold Intermediate Layer, °C',unit:'°C',dec:2,h:100,minSpan:1,series:[{name:'Coldest layer',color:hue('temp'),dots:true,y:y.map(q=>q.cilTemp)}]}]}); }});
lineChart('coldChart',{empty:'Press “Run winters”.'}); lineChart('paleoChart',{empty:'Press “Run 10,000 years”.'}); lineChart('plumeChart',{empty:'Press “Run plume”.'});
/* manage the sea */
const GAME={on:false,over:false,busy:false,bank:0,year:2025,seed:42,log:[]};
const G_EVENTS=[['Quiet','Quiet years. Only your choices and the warming act on the sea.'],['Drought','Drought. Danube flow is low and the nutrients in it are concentrated.'],['Cold winter','A cold winter ventilates the shelf and the coast.'],['Mnemiopsis bloom','Mnemiopsis blooms off Crimea. Without control the anchovy pays for it.'],['EU grant','A grant adds 4 points to your savings.']];
const G_IN=['gameWw','gameFe','gameFi','gameMc'], gameSpend=()=>G_IN.map(i=>+$(i).value), gameEvent=r=>G_EVENTS[Math.max(0,Math.min(4,Math.round(r.eventCode)))];
const GRADES='Grades: A from 1,325, B from 1,225, C from 1,125, D from 1,025.';
const grade=s=>s>=1325?'A':s>=1225?'B':s>=1125?'C':s>=1025?'D':'E';
function gameSync(){ const a=gameSpend(), used=a.reduce((x,y)=>x+y,0), can=10+Math.max(0,Math.floor(GAME.bank)), over=used>can;
  G_IN.forEach((id,i)=>{ setText(id+'Val',a[i]+(a[i]===1?' pt':' pts')); $(id).disabled=GAME.over; });
  setText('gameBudgetText',used+' of '+can+' points'); setText('gameBudgetBank','Saved from earlier turns: '+num(GAME.bank)); $('gameBudgetFill').style.width=Math.min(100,100*used/can)+'%'; $('gameBudgetFill').classList.toggle('over',over);
  setText('gameBudgetWarn',over?(used-can)+' too many. Lower something first.':used<can?(can-used)+' left; they carry over.':'All points used.');
  $('gameAdvance').disabled=!GAME.on||GAME.over||over||GAME.busy; $('gameStart').disabled=GAME.busy; $('gameRestart').disabled=!GAME.on||GAME.busy;
  setText('gameTurnLabel',GAME.on?(GAME.over?'Finished':'Turn '+(GAME.log.length+1)+' of 15'):''); }
function gameDraw(){ const L=GAME.log; if(!L.length) lineChart('gameChart',{empty:'The chart fills as you play.'});
  else lineChart('gameChart',{x:L.map(r=>Math.round(r.year)),xMin:2030,xMax:2100,xFmt:yearOf,xTicks:[2030,2045,2060,2075,2090,2100],rows:[{label:'Shelf bottom O₂, '+UM,unit:UM,dec:0,h:110,zero:true,series:[{name:'Shelf O₂',color:hue('o2'),dots:true,y:L.map(r=>r.shelfO2)}],refs:[{v:60,name:'hypoxic below 60'},{v:180,name:'full points at 180'}]},{label:'Anchovy index',dec:2,h:90,min:0,max:1.05,series:[{name:'Anchovy',color:hue('anchovy'),dots:true,y:L.map(r=>r.anchovy)}]},{label:'Score',dec:0,h:90,min:0,max:1500,series:[{name:'Score',color:hue('alt'),dots:true,y:L.map(r=>r.score)}]}]});
  $('gameTableBody').innerHTML=L.map(r=>'<tr><td>'+Math.round(r.year)+'</td><td>'+num(r.shelfO2)+'</td><td>'+r.anchovy.toFixed(2)+'</td><td>'+num(r.score)+'</td><td>'+gameEvent(r)[0]+'</td></tr>').reverse().join(''); }
async function gameCall(label,fn){ GAME.busy=true; gameSync(); try{ const r=await compute(label,fn); if(r===null) gameStop('Cancelled. Start again to play.'); return r; }catch(err){ gameStop('The game stopped: '+err.message); return null; }finally{ GAME.busy=false; gameSync(); } }
function gameStop(t){ GAME.on=false; setText('gameStatus',t); }
async function gameStart(seed){ $('gameSeed').value=seed; setText('gameStatus','Preparing the sea of 2025…'); const r=await gameCall('Game: preparing',async bs=>{ await bs.gameNew(seed); return true; }); if(!r) return;
  Object.assign(GAME,{on:true,over:false,bank:0,year:2025,seed:seed,log:[]}); tiles({gYear:'2025',gShelf:'–',gCoast:'–',gChemo:'–',gAnchovy:'–',gScore:'0',gBudget:'0'}); setText('gameStatus','Seed '+seed+'.'); setText('gameEvent','You take office in 2025. Set the sliders, then advance five years.'); setText('gameGrade',GRADES); gameDraw(); gameSync(); }
$('gameStart').onclick=()=>gameStart(readSeed('gameSeed')); $('gameRestart').onclick=()=>gameStart(GAME.seed);
$('gameAdvance').onclick=async()=>{ const a=gameSpend(), r=await gameCall('Game: five years',bs=>bs.gameTurn(a[0],a[1],a[2],a[3])); if(!r) return;
  GAME.log.push(r); GAME.bank=r.budget; GAME.year=Math.round(r.year); GAME.over=!!r.finished; tiles({gYear:GAME.year,gShelf:num(r.shelfO2)+' '+UM,gCoast:num(r.coastO2)+' '+UM,gChemo:num(r.chemoclineM)+' m',gAnchovy:r.anchovy.toFixed(2),gScore:num(r.score),gBudget:num(r.budget)}); setText('gameEvent',gameEvent(r)[1]);
  if(GAME.over){ setText('gameGrade','Final grade '+grade(r.score)+', '+num(r.score)+' of 1,500. '+GRADES); setText('gameStatus','You reached 2100.'); } gameDraw(); gameSync(); };
G_IN.forEach(id=>$(id).addEventListener('input',gameSync)); gameSync(); gameDraw();
/* things to try */
const TRY=[()=>sceneBtns[1].click(),()=>{ Object.assign(P,SCENES[0][1],{rim:3}); $('scenName').value='Strong Rim Current'; syncInputs(); doRun(); },()=>{ Object.assign(P,{nutrient:0.4,mixing:3,bosphorus:2.5,warming:0,rim:3,years:300}); wreckSel=3; $('scenName').value='Ventilated sea'; syncInputs(); doRun(); }];
document.querySelectorAll('[data-try]').forEach(b=>{ b.onclick=()=>{ const i=+b.dataset.try; if(i===3){ go('sec-history'); runComparison(); } else { TRY[i](); go('sec-cross'); } }; });

/* ===================== Checks ===================== */
let sensMetric='dChemocline';
segmented('sensMetric',[['dChemocline','Chemocline'],['dShelfO2','Shelf O₂'],['dH2s','Bottom H₂S']],()=>sensMetric,v=>{ sensMetric=v; drawSens(); });
const sensPanel=sciPanel({name:'sens',label:'Sensitivity, eight runs',wait:'It takes about 15 seconds.',cfg:()=>({}),call:bs=>bs.sensitivity(),say:()=>'Change after 60 years compared with the modern sea.',draw:r=>{ const top=k=>r.rows.reduce((a,b)=>Math.abs(b[k])>Math.abs(a[k])?b:a).name; tiles({sensTopChem:top('dChemocline'),sensTopShelf:top('dShelfO2'),sensTopH2s:top('dH2s')}); drawSens(); }});
function drawSens(){ const r=sensPanel.result; if(!r) return; const k=sensMetric; $('sensTornado').innerHTML='<h4>'+{dChemocline:'Change in chemocline depth, m (+ is deeper)',dShelfO2:'Change in shelf bottom O₂, '+UM,dH2s:'Change in bottom H₂S, '+UM}[k]+'</h4>'+divergingBars(r.rows.slice().sort((a,b)=>Math.abs(b[k])-Math.abs(a[k])).map(q=>[q.name.replace('%',' %'),q[k]]),1); }
const budget=(id,r,names,dec)=>{ $(id).innerHTML='<h4>Gains and losses over one year, mol/m²</h4>'+divergingBars(names.map(n=>[n[1],r[n[0]]]).sort((a,b)=>Math.abs(b[1])-Math.abs(a[1])),dec); };
sciPanel({name:'o2',label:'Oxygen budget',wait:'It takes about 3 seconds.',cfg:()=>({}),call:bs=>bs.o2budget(),say:()=>'Modern sea.',draw:r=>{ tiles({o2Inv:r.inventoryStart.toFixed(2)+' → '+r.inventoryEnd.toFixed(2),o2Delta:signed(r.delta,3),o2Resid:Math.abs(r.residual)<5e-4?'0.000':signed(r.residual,3),o2Chem:num(r.chemocline)+' m',o2Shelf:num(r.shelfO2)}); budget('o2Bars',r,[['airSea','Air and sea'],['plume','Bosphorus plume'],['lateral','Shelf and slope'],['mixing','Vertical mixing'],['biology','Biology and chemistry']],3); }});
sciPanel({name:'carbon',label:'Carbon budget',wait:'It takes about 3 seconds.',cfg:()=>({}),call:bs=>bs.carbon(),say:()=>'Modern sea.',draw:r=>{ tiles({carbonInv:fmtNum(r.dicStart,1)+' → '+fmtNum(r.dicEnd,1),carbonDelta:signed(r.delta,3),carbonExport:r.export.toFixed(2)+' mol/m² a year',carbonPh:r.surfacePh.toFixed(2),carbonPco2:num(r.surfacePco2)+' µatm',carbonOmega:r.omega.toFixed(1)}); budget('carbonBars',r,[['airSea','Air and sea'],['plume','Bosphorus plume'],['lateral','Shelf and slope'],['mixing','Vertical mixing'],['biology','Biology and chemistry']],3); }});

/* ===================== Story and tour ===================== */
const modern=()=>{ Object.assign(P,{nutrient:1,mixing:1,bosphorus:1,warming:0,rim:1,mnemiopsis:0,years:60}); VAR.on=false; $('scenName').value='Modern'; syncInputs(); doRun(); };
const paleoStory=m=>()=>{ paleoMode=m; [...$('paleoModes').children].forEach((b,i)=>b.classList.toggle('on',MODES[i][0]===m)); if(!$('paleoRun')._job) paleoPanel.go(); };
const STORY=[
 ['9,000 years ago','The lake','sec-paleo','The Black Sea was a freshwater lake, lower than today. Winter cooling mixed it to the bottom, so there was oxygen everywhere and no sulfide.','The left part of the charts, before the shaded band.',paleoStory('gradual')],
 ['About 7,500 years ago','The sea breaks in','sec-paleo','The Mediterranean rose over the Bosphorus sill. Dense salt water sank to the bottom and stayed there, under fresher water. This run shows the sudden-flood version.','Deep salinity climbs away from the surface line.',paleoStory('catastrophic')],
 ['Soon after','The deep goes dark','sec-paleo','Cut off from the air, the deep water lost its oxygen to sinking organic matter, and sulfide built up. The black mud laid down then, the sapropel, marks the change in every core.','Sulfide rises after the dashed line; burial peaks.',paleoStory('gradual')],
 ['Antiquity to today','The museum','sec-wrecks','Shipworm cannot live without oxygen. Ships that sank below the chemocline still stand with their masts, while those on the shelf have vanished.','Wood survives only below the bend in the curve.',modern],
 ['1970 to 1990','The dead zone','sec-history','Fertiliser and wastewater nearly doubled the nutrient load. The northwestern shelf lost its oxygen, a comb jelly took over, and the anchovy fishery collapsed.','The marker stands at 1990.',()=>{ loadTimeline('middle'); setYear(1990); }],
 ['1990 to 2025','Partial recovery','sec-map','Loads fell after 1989 and the shelf breathed again within years. The deep hardly noticed, and the Bulgarian coast never went as far as the shelf.','Varna is selected; click other places to compare.',()=>{ modern(); runPlace(2); }],
 ['2025 to 2100','Three futures','sec-history','How much oxygen the shelf has at the end of the century depends on nutrients first and warming second. Warm winters also bring less oxygen down, so the boundary to the sulfide rises. The wrecks stay as they are.','Compare the three lines.',()=>runComparison()]];
let storyAt=-1;
STORY.forEach((c,i)=>$('storyDots').appendChild(button(i+1,c[1],()=>story(i))));
function story(i){ storyAt=i; const c=STORY[i]; $('story').hidden=false; tourClose(); setText('storyEra',c[0]); setText('storyCount','Chapter '+(i+1)+' of '+STORY.length); setText('storyTitle',c[1]); setText('storyText',c[3]); setText('storyHint','Look for: '+c[4]);
  $('storyPrev').disabled=i===0; setText('storyNext',i===STORY.length-1?'Finish':'Next →'); [...$('storyDots').children].forEach((b,k)=>b.classList.toggle('on',k===i)); go(c[2]); c[5](); window.scrollTo(0,0); }
const storyClose=()=>{ $('story').hidden=true; storyAt=-1; };
$('storyStart').onclick=()=>story(storyAt<0?0:storyAt); $('storyExit').onclick=storyClose; $('storyPrev').onclick=()=>story(Math.max(0,storyAt-1)); $('storyNext').onclick=()=>storyAt>=STORY.length-1?storyClose():story(storyAt+1);
const TOUR=[['sec-cross','The sea now','Move a slider and the sea is computed again. Blue water has oxygen, orange water has hydrogen sulfide.'],['sec-history','1950 to 2100','Pick a path, then drag the year. Point at any chart to read its values.'],['sec-map','Map','Run the dead-zone map, or click a place for a local forecast.'],['sec-bosphorus','Bosphorus','The strait answers at once as you change its depth, width and weather.'],['sec-paleo','The past','Ten thousand years in one run. It works in the background, so you can look around meanwhile.'],['sec-game','Play','Manage the sea until 2100.'],['sec-about','Checks','How the model compares with observations, and what it cannot do.']];
let tourAt=-1;
function tour(i){ if(i<0||i>=TOUR.length){ tourClose(); return; } tourAt=i; storyClose(); $('tourBox').hidden=false; setText('tourStep',(i+1)+' of '+TOUR.length); setText('tourTitle',TOUR[i][1]); setText('tourText',TOUR[i][2]); $('tourBack').disabled=i===0; setText('tourNext',i===TOUR.length-1?'Done':'Next →'); go(TOUR[i][0]); }
function tourClose(){ $('tourBox').hidden=true; tourAt=-1; }
$('tourStart').onclick=()=>tour(0); $('tourNext').onclick=()=>tour(tourAt+1); $('tourBack').onclick=()=>tour(tourAt-1); $('tourClose').onclick=tourClose;
document.addEventListener('keydown',e=>{ if(e.key==='Escape'){ tourClose(); return; } if(storyAt<0||/^(INPUT|TEXTAREA|SELECT|CANVAS)$/.test(e.target.tagName)) return;
  if(e.key==='ArrowRight'&&storyAt<STORY.length-1) story(storyAt+1); if(e.key==='ArrowLeft'&&storyAt>0) story(storyAt-1); });

/* ===================== start ===================== */
/* Colours are chosen when a chart is specified, so a theme change
   specifies every finished chart again. */
const REDRAW=[drawTransect,drawProfiles,()=>tlData&&drawHist(),()=>!$('compare').hidden&&runComparison(),drawEns,drawPe,drawStorms,drawHy,drawAlk,gameDraw];
const PANELS=[secPanel,stormsPanel,hyPanel,agePanel,methPanel,alkPanel,argoPanel,bosPanel,slPanel,azovPanel,plumePanel,partPanel,varnaPanel,paleoPanel,corePanel,floodPanel,wreckPanel,fwPanel,nocPanel,fishPanel,coldPanel];
function recolour(){ PANELS.forEach(p=>p.redraw()); REDRAW.forEach(f=>f()); repaint(); }
$('themeBtn').addEventListener('click',recolour); themeQuery.addEventListener('change',recolour);
try{ const t=localStorage.getItem('bs-theme'); if(t) document.documentElement.dataset.theme=t; }catch(e){}
REDRAW.forEach(f=>f()); syncInputs();
const fromHash=applyHash();
showPanel(!fromHash&&location.hash.slice(1)||'sec-cross',true);
doRun();

/* Served by the desktop program: it has tools this page does not. */
if(/^(127\.0\.0\.1|localhost)$/.test(location.hostname))
  fetch('/api/health').then(r=>r.ok?r.json():null).then(j=>{ if(j&&j.ok) $('toolsLink').hidden=false; }).catch(()=>{});
