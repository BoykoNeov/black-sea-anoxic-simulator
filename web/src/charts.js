/* ===== Chart toolkit: theme, crisp canvases, line charts, depth
   profiles, bars and maps. One value axis per plot; quantities with
   different units are stacked as separate plots sharing the x axis.
   Every line chart has a crosshair with values and a data table. ===== */
const $=id=>document.getElementById(id);
const themeQuery=window.matchMedia('(prefers-color-scheme: dark)');
function isDark(){
  const t=document.documentElement.dataset.theme;
  return t?t==='dark':themeQuery.matches;
}
/* Categorical hues, light then dark. Each quantity keeps its hue
   everywhere on the page. */
const HUES={blue:['#257de0','#338ced'],orange:['#f47230','#e76624'],
  aqua:['#00b894','#00a888'],yellow:['#f2a600','#d28e05'],
  magenta:['#ee7fac','#e24d8b'],green:['#008a17','#0aac23'],
  violet:['#6a4ce2','#9887ef'],red:['#ec4647','#eb6263']};
const ROLE={o2:'blue',h2s:'orange',sal:'violet',temp:'red',no3:'green',nh4:'magenta',
  po4:'aqua',mn2:'violet',mn:'violet',mno2:'yellow',fe:'red',ph:'aqua',chem:'aqua',load:'yellow',
  anchovy:'blue',mnemiopsis:'red',beroe:'violet',zoo:'yellow',noctiluca:'orange',
  din:'green',area:'red',main:'blue',alt:'orange'};
function hue(name){ return HUES[ROLE[name]||name][isDark()?1:0]; }
function ink(){ return isDark()
  ?{text:'#e7f0f5',muted:'#9db4c2',grid:'rgba(157,180,194,.17)',axis:'rgba(157,180,194,.45)',surface:'#12202c'}
  :{text:'#15242f',muted:'#546a78',grid:'rgba(84,106,120,.16)',axis:'rgba(84,106,120,.45)',surface:'#ffffff'}; }
function alpha(hex,a){ const n=parseInt(hex.slice(1),16);
  return 'rgba('+(n>>16)+','+((n>>8)&255)+','+(n&255)+','+a+')'; }
const FONT='system-ui,-apple-system,"Segoe UI",Roboto,sans-serif';

/* A canvas sized to its box at device resolution. Drawing units are
   CSS pixels divided by `scale`; opt.w fixes the drawing width
   instead (used by diagrams with a set layout). Returns null while
   the canvas is hidden: showing a panel redraws it. */
function fit(id,opt){
  const cv=typeof id==='string'?$(id):id, o=opt||{};
  if(!cv._h){ cv._w=cv.width; cv._h=cv.height; }
  const css=cv.parentElement?cv.clientWidth:0;
  if(!css) return null;
  const S=o.w?css/o.w:(o.scale||1), W=css/S;
  const H=o.h||(o.w?cv._h*o.w/cv._w:cv._h);
  const dpr=Math.min(3,window.devicePixelRatio||1);
  const pw=Math.round(css*dpr), ph=Math.round(H*S*dpr);
  if(cv.width!==pw) cv.width=pw;
  if(cv.height!==ph) cv.height=ph;
  cv.style.height=(H*S)+'px';
  const g=cv.getContext('2d');
  g.setTransform(S*dpr,0,0,S*dpr,0,0);
  g.clearRect(0,0,W,H);
  g.textAlign='left'; g.textBaseline='alphabetic'; g.setLineDash([]); g.lineWidth=1;
  return {cv:cv,g:g,W:W,H:H,Hh:H,S:S,dark:isDark(),
    /* font at least 11 CSS px whatever the drawing scale */
    font:(px,weight)=>{ g.font=(weight||'')+' '+Math.max(px,11/S)+'px '+FONT; }};
}
const DRAW={};
/* Register a canvas painter and paint it now if it is visible. */
function paints(id,fn){ DRAW[id]=fn; fn(); }
function repaint(root){
  (root||document).querySelectorAll('canvas').forEach(cv=>{
    if(cv.clientWidth&&DRAW[cv.id]) DRAW[cv.id](); });
}
let repaintTimer=null;
window.addEventListener('resize',()=>{ clearTimeout(repaintTimer);
  repaintTimer=setTimeout(()=>repaint(),80); });

/* --- tooltip --- */
const tip=document.createElement('div');
tip.className='tip'; tip.hidden=true; tip.setAttribute('role','status');
document.body.appendChild(tip);
function showTip(x,y,title,rows){
  tip.textContent='';
  const h=document.createElement('div'); h.className='tip-h'; h.textContent=title;
  tip.appendChild(h);
  rows.forEach(r=>{
    const d=document.createElement('div'); d.className='tip-r';
    const k=document.createElement('i'); if(r[2]) k.style.background=r[2]; else k.style.visibility='hidden';
    const v=document.createElement('b'); v.textContent=r[1];
    const n=document.createElement('span'); n.textContent=r[0];
    d.append(k,v,n); tip.appendChild(d); });
  tip.hidden=false;
  const w=tip.offsetWidth, ht=tip.offsetHeight;
  tip.style.left=Math.max(6,x+16+w>innerWidth?x-w-14:x+16)+'px';
  tip.style.top=Math.max(6,Math.min(innerHeight-ht-6,y+14))+'px';
}
function hideTip(){ tip.hidden=true; }
/* Hover, touch and arrow-key reading for a canvas. pick(x,y) gives an
   index in drawing units; move(i) repaints and returns the tip. */
function readable(cv,pick,count,move){
  cv._pick=pick; cv._count=count; cv._move=move;
  if(cv._readable) return; cv._readable=true;
  cv.tabIndex=0; let at=-1;
  const go=(i,x,y)=>{ if(i<0||i==null){ leave(); return; }
    at=i; const t=cv._move(i); if(t) showTip(x,y,t[0],t[1]); };
  const leave=()=>{ if(at<0) return; at=-1; hideTip(); cv._move(-1); };
  const over=e=>{ const r=cv.getBoundingClientRect();
    go(cv._pick(e.clientX-r.left,e.clientY-r.top),e.clientX,e.clientY); };
  cv.addEventListener('pointermove',over);
  cv.addEventListener('pointerdown',over);
  cv.addEventListener('pointerleave',leave);
  cv.addEventListener('blur',leave);
  cv.addEventListener('keydown',e=>{
    const n=cv._count(); if(!n) return;
    const step={ArrowRight:1,ArrowDown:1,ArrowLeft:-1,ArrowUp:-1}[e.key];
    if(e.key==='Escape'){ leave(); return; }
    if(!step) return;
    e.preventDefault(); e.stopPropagation();
    const r=cv.getBoundingClientRect();
    go(Math.max(0,Math.min(n-1,at<0?(step>0?0:n-1):at+step*(e.shiftKey?10:1))),
      r.left+r.width/2,r.top+20);
  });
}

/* --- ticks and number text --- */
function niceTicks(lo,hi,n){
  const raw=(hi-lo)/Math.max(1,n), p=Math.pow(10,Math.floor(Math.log10(raw)));
  const m=raw/p, step=p*(m<1.5?1:m<3.5?2:m<7.5?5:10);
  const out=[];
  for(let v=Math.ceil(lo/step-1e-9)*step;v<=hi+step*1e-6;v+=step) out.push(Math.abs(v)<step*1e-6?0:v);
  return {ticks:out,step:step};
}
function decimalsFor(step){ return Math.max(0,Math.min(6,-Math.floor(Math.log10(step)+1e-9))); }
function fmtNum(v,dec){
  if(v==null||!isFinite(v)) return '–';
  return (v<0?'−':'')+Math.abs(v).toLocaleString('en-US',
    {minimumFractionDigits:dec,maximumFractionDigits:dec});
}
function autoDec(v){ const a=Math.abs(v); return a>=100?0:a>=10?1:a>=0.1?2:3; }

function emptyChart(id,msg,h){
  const f=fit(id,{h:h||120}); if(!f) return;
  const g=f.g; f.font(13); g.fillStyle=ink().muted; g.textAlign='center';
  const words=msg.split(' '), lines=['']; 
  words.forEach(w=>{ const t=(lines[lines.length-1]+' '+w).trim();
    if(g.measureText(t).width>f.W-40&&lines[lines.length-1]) lines.push(w);
    else lines[lines.length-1]=t; });
  lines.forEach((t,i)=>g.fillText(t,f.W/2,f.H/2+(i-(lines.length-1)/2)*18));
}

/* Stacked line charts on one x axis.
   spec: {x:[], xFmt(v), xTicks:[], xLabel, rows:[{label, min, max, zero,
   invert, dec, h, series:[{name,color,y,dash,dots,area}],
   band:{lo,hi,color,name}, refs:[{v,name}]}], marks:[{x,name}],
   spans:[{a,b,name}], cursor, tip(i), empty} */
function lineChart(id,spec){
  const cv=$(id); cv._spec=spec;
  if(!spec.rows){ paints(id,()=>emptyChart(id,spec.empty||'Run this panel to see the chart.')); dataTable(cv,null); return; }
  paints(id,()=>drawLines(cv,-1));
  dataTable(cv,spec);
}
function drawLines(cv,hover){
  const spec=cv._spec, K=ink();
  const small=cv.clientWidth<560;
  const heads=spec.rows.map(r=>legendLines(cv,r,small));
  const heights=spec.rows.map((r,i)=>(r.h||(small?130:150))+22+heads[i].length*18);
  const foot=spec.xLabel?44:26;
  const f=fit(cv,{h:heights.reduce((a,b)=>a+b,0)+foot+(spec.rows.length-1)*14}); if(!f) return;
  const g=f.g, W=f.W, x0=small?44:54, x1=W-(small?10:18);
  const xs=spec.x, xlo=spec.xMin!=null?spec.xMin:Math.min.apply(null,xs), xhi=spec.xMax!=null?spec.xMax:Math.max.apply(null,xs);
  const flip=!!spec.xFlip;
  const X=v=>{ const t=xhi>xlo?(v-xlo)/(xhi-xlo):0.5; return x0+(x1-x0)*(flip?1-t:t); };
  let top=0; const plots=[];
  spec.rows.forEach((r,ri)=>{
    const y0=top+22+heads[ri].length*18, y1=top+heights[ri]; top=y1+14;
    /* value range from data, band, references and explicit limits */
    let lo=Infinity,hi=-Infinity;
    const eat=v=>{ if(v!=null&&isFinite(v)){ lo=Math.min(lo,v); hi=Math.max(hi,v); } };
    r.series.forEach(s=>s.y.forEach(eat));
    if(r.band){ r.band.lo.forEach(eat); r.band.hi.forEach(eat); }
    (r.refs||[]).forEach(q=>{ if(!q.soft) eat(q.v); });
    if(r.zero) eat(0);
    if(!(hi>=lo)){ lo=0; hi=1; }
    if(hi-lo<(r.minSpan||1e-9)){ const m=(hi+lo)/2, q=(r.minSpan||Math.max(1e-3,Math.abs(m)*0.02))/2; lo=m-q; hi=m+q; }
    const pad=(hi-lo)*0.08;
    if(!(r.zero&&lo>=0)) lo-=pad; hi+=pad;
    if(r.min!=null) lo=r.min; if(r.max!=null) hi=r.max;
    const T=niceTicks(lo,hi,small?3:4);
    const Y=v=>{ const t=Math.max(0,Math.min(1,(v-lo)/(hi-lo))); return r.invert?y0+(y1-y0)*t:y1-(y1-y0)*t; };
    f.font(13,'600'); g.fillStyle=K.text; g.textAlign='left'; g.fillText(r.label,2,y0-heads[ri].length*18-8);
    /* legend */
    f.font(12);
    heads[ri].forEach((line,li)=>{ let lx=2; const ly=y0-(heads[ri].length-li-1)*18-10;
      line.forEach(s=>{
        if(s.band){ g.fillStyle=alpha(s.color,0.28); g.fillRect(lx,ly-9,18,10); }
        else{ g.strokeStyle=s.color; g.lineWidth=2; g.setLineDash(s.dash?[5,4]:[]);
          g.beginPath(); g.moveTo(lx,ly-4); g.lineTo(lx+18,ly-4); g.stroke(); g.setLineDash([]); g.lineWidth=1; }
        g.fillStyle=K.muted; g.fillText(s.name,lx+24,ly); lx+=24+g.measureText(s.name).width+16; }); });
    /* spans */
    (spec.spans||[]).forEach(s=>{ const a=X(Math.max(xlo,Math.min(xhi,s.a))), b=X(Math.max(xlo,Math.min(xhi,s.b)));
      g.fillStyle=f.dark?'rgba(157,180,194,.13)':'rgba(84,106,120,.10)';
      g.fillRect(Math.min(a,b),y0,Math.abs(b-a),y1-y0);
      if(ri===0&&s.name){ f.font(11); g.fillStyle=K.muted;
        const w=g.measureText(s.name).width, c=Math.max(x0+w/2+2,Math.min(x1-w/2-2,(a+b)/2));
        g.textAlign='center'; g.fillText(s.name,c,y0+12); } });
    /* grid */
    f.font(11.5); const dec=decimalsFor(T.step);
    T.ticks.forEach(v=>{ const y=Math.round(Y(v))+0.5;
      g.strokeStyle=v===0&&lo<0?K.axis:K.grid; g.beginPath(); g.moveTo(x0,y); g.lineTo(x1,y); g.stroke();
      g.fillStyle=K.muted; g.textAlign='right'; g.fillText(fmtNum(v,dec),x0-6,y+4); });
    /* data */
    g.save(); g.beginPath(); g.rect(x0-5,y0-5,x1-x0+10,y1-y0+10); g.clip();
    if(r.band){ g.fillStyle=alpha(r.band.color,f.dark?0.28:0.2); g.beginPath();
      xs.forEach((v,i)=>{ i?g.lineTo(X(v),Y(r.band.hi[i])):g.moveTo(X(v),Y(r.band.hi[i])); });
      for(let i=xs.length-1;i>=0;i--) g.lineTo(X(xs[i]),Y(r.band.lo[i]));
      g.closePath(); g.fill(); }
    r.series.forEach(s=>{
      const path=()=>{ g.beginPath(); let pen=false;
        s.y.forEach((v,i)=>{ if(v==null||!isFinite(v)){ pen=false; return; }
          pen?g.lineTo(X(xs[i]),Y(v)):g.moveTo(X(xs[i]),Y(v)); pen=true; }); };
      if(s.area){ path(); g.lineTo(X(xs[xs.length-1]),Y(Math.max(lo,0))); g.lineTo(X(xs[0]),Y(Math.max(lo,0)));
        g.closePath(); g.fillStyle=alpha(s.color,0.16); g.fill(); }
      g.strokeStyle=s.color; g.lineWidth=2; g.lineJoin='round'; g.setLineDash(s.dash?[6,5]:[]);
      path(); g.stroke(); g.setLineDash([]); g.lineWidth=1;
      if(s.dots&&(x1-x0)/xs.length>13) s.y.forEach((v,i)=>dot(g,X(xs[i]),Y(v),4,s.color,K.surface)); });
    g.restore();
    /* reference lines and marks */
    (r.refs||[]).forEach(q=>{ if(q.v<lo||q.v>hi) return; const y=Y(q.v);
      g.strokeStyle=K.muted; g.lineWidth=1.5; g.setLineDash([4,4]); g.beginPath(); g.moveTo(x0,y); g.lineTo(x1,y); g.stroke();
      g.setLineDash([]); g.lineWidth=1; f.font(11.5); g.textAlign=q.left?'left':'right';
      halo(g,q.name,q.left?x0+4:x1-2,y-5>y0+8?y-5:y+14,K); });
    (spec.marks||[]).forEach((m,mi)=>{ if(m.x<xlo||m.x>xhi) return; const x=X(m.x);
      g.strokeStyle=K.muted; g.lineWidth=1.5; g.setLineDash([4,4]); g.beginPath(); g.moveTo(x,y0); g.lineTo(x,y1); g.stroke();
      g.setLineDash([]); g.lineWidth=1;
      if(ri===0&&m.name){ f.font(11.5); const right=x+8+g.measureText(m.name).width>x1;
        g.textAlign=right?'right':'left'; halo(g,m.name,x+(right?-6:6),y0+13+(m.row||0)*15,K); } });
    if(spec.cursor!=null){ const x=X(spec.cursor); g.strokeStyle=K.text; g.lineWidth=1.5;
      g.beginPath(); g.moveTo(x,y0); g.lineTo(x,y1); g.stroke(); g.lineWidth=1; }
    plots.push({Y:Y,r:r,y0:y0,y1:y1});
  });
  /* x axis */
  const bottom=plots[plots.length-1].y1;
  f.font(11.5); g.fillStyle=K.muted; g.textAlign='center';
  const fmt=spec.xFmt||(v=>String(v));
  let last=-1e9;
  const whole=!spec.xFmt&&spec.x.every(Number.isInteger);
  const tk=(spec.xTicks||niceTicks(xlo,xhi,small?4:8).ticks).filter(v=>!whole||Number.isInteger(v)).sort((a,b)=>X(a)-X(b));
  tk.forEach(v=>{ const t=fmt(v), w=g.measureText(t).width; let x=X(v);
    x=Math.max(w/2,Math.min(W-w/2,x)); if(x-w/2<last+8) return; last=x+w/2;
    g.fillText(t,x,bottom+17); });
  if(spec.xLabel) g.fillText(spec.xLabel,(x0+x1)/2,bottom+36);
  /* crosshair */
  if(hover>=0){ const x=X(xs[hover]); g.strokeStyle=K.muted;
    plots.forEach(p=>{ g.beginPath(); g.moveTo(x,p.y0); g.lineTo(x,p.y1); g.stroke();
      p.r.series.forEach(s=>{ const v=s.y[hover]; if(v!=null&&isFinite(v)) dot(g,x,p.Y(v),4.5,s.color,K.surface); }); }); }
  readable(cv,(px)=>{ let b=-1,d=1e9; xs.forEach((v,i)=>{ const q=Math.abs(X(v)-px); if(q<d){ d=q; b=i; } }); return px<x0-20?-1:b; },
    ()=>xs.length,
    i=>{ drawLines(cv,i); if(i<0) return null;
      const rows=[]; spec.rows.forEach(r=>{ r.series.forEach(s=>{ const v=s.y[i];
          rows.push([s.name,fmtNum(v,r.dec!=null?r.dec:autoDec(v))+(r.unit?' '+r.unit:''),s.color]); });
        if(r.band) rows.push([r.band.name,fmtNum(r.band.lo[i],r.dec!=null?r.dec:1)+' to '+fmtNum(r.band.hi[i],r.dec!=null?r.dec:1),r.band.color]); });
      if(spec.extra) spec.extra(i).forEach(q=>rows.push(q));
      return [(spec.tipX||fmt)(xs[i],i),rows]; });
}
function legendLines(cv,r,small){
  const items=r.series.map(s=>({name:s.name,color:s.color,dash:s.dash}));
  if(r.band) items.push({name:r.band.name,color:r.band.color,band:true});
  if(items.length<2&&!r.legend) return [];
  const g=cv.getContext('2d'); g.save(); g.setTransform(1,0,0,1,0,0); g.font='12px '+FONT;
  const lines=[[]]; let w=0;
  items.forEach(s=>{ const n=40+g.measureText(s.name).width;
    if(w+n>cv.clientWidth&&w){ lines.push([]); w=0; } lines[lines.length-1].push(s); w+=n; });
  g.restore(); return lines;
}
function dot(g,x,y,r,color,ring){ g.beginPath(); g.arc(x,y,r,0,7); g.fillStyle=color; g.fill();
  g.strokeStyle=ring; g.lineWidth=2; g.stroke(); g.lineWidth=1; }
function halo(g,t,x,y,K){ g.lineJoin='round'; g.lineWidth=4; g.strokeStyle=alpha(K.surface,0.85); g.strokeText(t,x,y);
  g.lineWidth=1; g.fillStyle=K.muted; g.fillText(t,x,y); }

/* The numbers behind a line chart, built when opened. */
function dataTable(cv,spec){
  let d=cv._table;
  if(!spec){ if(d) d.hidden=true; return; }
  if(!d){ d=document.createElement('details'); d.className='data';
    const s=document.createElement('summary'); s.textContent='Data table'; d.appendChild(s);
    const box=document.createElement('div'); box.className='scroll'; d.appendChild(box);
    d.addEventListener('toggle',()=>fillTable(d,cv)); cv.after(d); cv._table=d; }
  d.hidden=false; if(d.open) fillTable(d,cv);
}
function fillTable(d,cv){
  const box=d.lastChild; box.textContent=''; if(!d.open) return;
  const spec=cv._spec, cols=[];
  spec.rows.forEach(r=>{ r.series.forEach(s=>cols.push([s.name+(r.unit?' ('+r.unit+')':''),s.y,r.dec]));
    if(r.band){ cols.push([r.band.name+', low',r.band.lo,r.dec]); cols.push([r.band.name+', high',r.band.hi,r.dec]); } });
  const t=document.createElement('table'), hr=t.createTHead().insertRow();
  [''].concat(cols.map(c=>c[0])).forEach(n=>{ const th=document.createElement('th'); th.textContent=n; hr.appendChild(th); });
  const tb=t.createTBody(), fmt=spec.tipX||spec.xFmt||String;
  const every=Math.ceil(spec.x.length/400);
  spec.x.forEach((v,i)=>{ if(i%every) return; const r=tb.insertRow();
    r.insertCell().textContent=fmt(v,i);
    cols.forEach(c=>{ r.insertCell().textContent=fmtNum(c[1][i],c[2]!=null?c[2]:autoDec(c[1][i]||0)); }); });
  box.appendChild(t);
}

/* Depth profiles as small multiples: depth down, one unit per facet.
   spec: {z:[], zMax, ticks:[], stretch:fn(z)->0..1, facets:[{title,
   min,max, series:[{name,color,x:[],dash}], rings:[{color,name,pts:[[v,z]]}]}],
   refs:[{z,name}], h} */
function depthChart(id,spec){
  const cv=$(id); cv._spec=spec;
  if(!spec.facets){ paints(id,()=>emptyChart(id,spec.empty)); return; }
  paints(id,()=>drawDepth(cv,-1));
}
function drawDepth(cv,hover){
  const spec=cv._spec, K=ink(), css=cv.clientWidth; if(!css) return;
  const n=spec.facets.length, per=Math.max(1,Math.min(n,Math.floor((css-40-(spec.gutter?spec.gutter.w:0))/150)));
  const nr=Math.ceil(n/per), rowH=spec.h||400;
  const f=fit(cv,{h:nr*rowH}); if(!f) return;
  const gut=spec.gutter?spec.gutter.w:0;
  const g=f.g, gap=26, x00=42+gut, w=(f.W-x00-gap*(per-1)-6)/per;
  const pos=spec.stretch||(z=>z/spec.zMax), z=spec.z, boxes=[];
  const maxLeg=Math.max.apply(null,spec.facets.map(q=>q.series.length+(q.rings&&q.rings.length?1:0)));
  spec.facets.forEach((q,k)=>{
    const c=k%per, r=Math.floor(k/per), x0=x00+c*(w+gap), x1=x0+w;
    const y0=r*rowH+26+maxLeg*17, y1=(r+1)*rowH-30;
    const Y=v=>y0+(y1-y0)*Math.min(1,pos(v));
    const X=v=>x0+(x1-x0)*Math.max(0,Math.min(1,(v-q.min)/(q.max-q.min)));
    f.font(12.5,'600'); g.fillStyle=K.text; g.textAlign='left'; g.fillText(q.title,x0,r*rowH+14);
    f.font(11.5);
    q.series.forEach((s,i)=>{ const y=r*rowH+32+i*17; g.strokeStyle=s.color; g.lineWidth=2;
      g.setLineDash(s.dash?[5,4]:[]); g.beginPath(); g.moveTo(x0,y-4); g.lineTo(x0+16,y-4); g.stroke(); g.setLineDash([]);
      g.fillStyle=K.muted; g.fillText(s.name,x0+21,y); });
    if(q.rings&&q.rings.length){ const y=r*rowH+32+q.series.length*17;
      ring(g,x0+8,y-4,K.muted,K.surface); g.fillStyle=K.muted; g.fillText('observed',x0+21,y); }
    /* grid */
    spec.ticks.forEach(t=>{ const y=Math.round(Y(t))+0.5; g.strokeStyle=K.grid;
      g.beginPath(); g.moveTo(x0,y); g.lineTo(x1,y); g.stroke();
      if(c===0){ g.fillStyle=K.muted; g.textAlign='right'; g.fillText(fmtNum(t,0),x0-gut-6,y+4); } });
    if(c===0&&gut) spec.gutter.draw(g,x0-gut,x0-14,Y,f);
    if(c===0&&r===0){ g.fillStyle=K.muted; g.textAlign='right'; g.fillText(spec.unit||'m',x0-gut-6,y0-10); }
    const T=niceTicks(q.min,q.max,w<130?2:3), dec=decimalsFor(T.step);
    T.ticks.forEach(v=>{ const x=X(v); g.strokeStyle=K.grid; g.beginPath(); g.moveTo(x,y0); g.lineTo(x,y1); g.stroke();
      g.fillStyle=K.muted; g.textAlign='center'; g.fillText(fmtNum(v,dec),Math.min(x,f.W-10),y1+16); });
    (spec.refs||[]).forEach(t=>{ const y=Y(t.z); g.strokeStyle=K.muted; g.lineWidth=1.5; g.setLineDash([4,4]);
      g.beginPath(); g.moveTo(x0,y); g.lineTo(x1,y); g.stroke(); g.setLineDash([]); g.lineWidth=1;
      if(k===0&&t.name){ g.textAlign='right'; f.font(11.5); halo(g,t.name,x1-3,y+(y>y1-16?-5:14),K); } });
    q.series.forEach(s=>{ const zz=s.z||z; g.strokeStyle=s.color; g.lineWidth=2; g.lineJoin='round'; g.setLineDash(s.dash?[5,4]:[]);
      g.beginPath(); let pen=false; for(let i=0;i<zz.length;i++){ if(!isFinite(s.x[i])){ pen=false; continue; }
        let v=s.x[i], d=zz[i]; const past=d>spec.zMax;
        if(past){ if(!pen) break; v=s.x[i-1]+(v-s.x[i-1])*(spec.zMax-zz[i-1])/(d-zz[i-1]); d=spec.zMax; }
        pen?g.lineTo(X(v),Y(d)):g.moveTo(X(v),Y(d)); pen=true; if(past) break; }
      g.stroke(); g.setLineDash([]); g.lineWidth=1; });
    (q.rings||[]).forEach(s=>s.pts.forEach(p=>{ if(isFinite(p[0])&&p[1]<=spec.zMax) ring(g,X(p[0]),Y(p[1]),s.color,K.surface); }));
    if(hover>=0){ const y=Y(z[hover]); g.strokeStyle=K.muted; g.beginPath(); g.moveTo(x0,y); g.lineTo(x1,y); g.stroke();
      q.series.forEach(s=>{ if(!s.z) dot(g,X(s.x[hover]),y,4.5,s.color,K.surface); }); }
    boxes.push({Y:Y,y0:y0,y1:y1});
  });
  readable(cv,(px,py)=>{ const b=boxes.find(q=>py>=q.y0-6&&py<=q.y1+6); if(!b) return -1;
      let best=-1,d=1e9; for(let i=0;i<z.length;i++){ if(z[i]>spec.zMax) continue;
        const q=Math.abs(b.Y(z[i])-py); if(q<d){ d=q; best=i; } } return best; },
    ()=>z.length,
    i=>{ drawDepth(cv,i); if(i<0) return null; const rows=[];
      spec.facets.forEach(q=>q.series.forEach(s=>{ if(!s.z) rows.push([s.name+(q.unit?', '+q.unit:''),fmtNum(s.x[i],autoDec(s.x[i])),s.color]); }));
      return [fmtNum(z[i],0)+' '+(spec.unit||'m'),rows]; });
}
function ring(g,x,y,color,fill){ g.beginPath(); g.arc(x,y,4.5,0,7); g.fillStyle=alpha(fill,0.8); g.fill();
  g.strokeStyle=color; g.lineWidth=2; g.stroke(); g.lineWidth=1; }

/* Horizontal bars around zero as HTML: rows [name,value,title?]. */
function divergingBars(rows,dec,unit){
  const hi=Math.max.apply(null,rows.map(r=>Math.abs(r[1])).concat(1e-12));
  return rows.map(r=>{ const w=Math.abs(r[1])/hi*50, neg=r[1]<0;
    return '<div class="sens-row"><span class="nm" title="'+(r[2]||r[0])+'">'+r[0]+'</span>'
      +'<span class="sens-track"><span class="sens-bar '+(neg?'neg':'pos')+'" style="'
      +(neg?'right':'left')+':50%;width:'+w+'%"></span></span><span class="val">'
      +(r[1]>0?'+':'')+fmtNum(r[1],dec)+(unit?' '+unit:'')+'</span></div>'; }).join('');
}

/* --- map: hand-simplified coastline, lon/lat --- */
const COAST=[[28.98,41.23],[28.6,41.35],[28.02,41.6],[27.85,42.0],[27.55,42.18],
 [27.47,42.5],[27.9,42.7],[27.88,43.05],[27.92,43.21],[28.25,43.3],[28.58,43.36],
 [28.65,43.85],[29.0,44.35],[29.25,44.9],[29.65,45.15],[29.75,45.45],[29.55,45.65],
 [29.15,45.85],[29.7,46.05],[30.15,46.25],[30.72,46.48],[31.5,46.62],[32.05,46.35],
 [32.35,46.15],[32.15,45.95],[32.45,45.55],[32.9,45.15],[33.35,44.75],[33.52,44.62],
 [33.9,44.42],[34.17,44.49],[34.9,44.62],[35.38,45.03],[36.05,45.15],[36.65,45.25],
 [37.05,45.05],[37.32,44.89],[37.77,44.72],[38.55,44.55],[39.07,44.1],[39.72,43.58],
 [40.45,43.25],[41.02,43.0],[41.35,42.6],[41.65,42.15],[41.64,41.65],[41.42,41.41],
 [40.52,41.03],[39.72,41.0],[38.4,40.95],[37.2,41.05],[36.33,41.29],[35.9,41.65],
 [35.15,42.03],[34.55,41.95],[33.77,41.98],[32.9,41.65],[31.79,41.45],[30.9,41.28],
 [30.05,41.22],[29.15,41.23],[29.05,41.02],[28.95,41.02]];
const AZOV=[[36.62,45.42],[36.85,45.85],[37.35,46.35],[38.1,46.75],[38.95,46.95],
 [39.35,46.8],[38.6,46.55],[38.25,46.15],[37.85,45.75],[37.4,45.35],[37.05,45.28]];
const MAP_BOX={lon0:27.3,lon1:42.05,lat0:40.72,lat1:47.02};
/* Land, sea and coast; returns projections and a sea clip path. */
function baseMap(f,x0,y0,x1,y1){
  const g=f.g, b=MAP_BOX, dark=f.dark;
  const X=lon=>x0+(lon-b.lon0)/(b.lon1-b.lon0)*(x1-x0);
  const Y=lat=>y0+(b.lat1-lat)/(b.lat1-b.lat0)*(y1-y0);
  const sea=()=>{ g.beginPath(); [COAST,AZOV].forEach(p=>{ p.forEach((q,i)=>
    i?g.lineTo(X(q[0]),Y(q[1])):g.moveTo(X(q[0]),Y(q[1]))); g.closePath(); }); };
  const basin=()=>{ g.beginPath(); COAST.forEach((q,i)=>i?g.lineTo(X(q[0]),Y(q[1])):g.moveTo(X(q[0]),Y(q[1]))); g.closePath(); };
  const inside=(x,y)=>{ const t=g.getTransform(), p=t.transformPoint({x:x,y:y}); return g.isPointInPath(p.x,p.y); };
  g.fillStyle=dark?'#232d35':'#e9e2d3'; g.fillRect(x0,y0,x1-x0,y1-y0);
  sea(); g.fillStyle=dark?'#14293a':'#d3e4ee'; g.fill();
  const coast=()=>{ sea(); g.lineWidth=1.5; g.strokeStyle=dark?'#7d97a8':'#5a7484'; g.stroke(); g.lineWidth=1; };
  coast();
  const label=(t,lon,lat,align,italic)=>{ f.font(12.5,italic?'italic':'600'); g.textAlign=align||'left';
    g.lineWidth=4; g.lineJoin='round'; g.strokeStyle=dark?'rgba(8,16,22,.75)':'rgba(255,255,255,.75)';
    g.strokeText(t,X(lon),Y(lat)); g.fillStyle=dark?'#dde8ee':'#23404f'; g.fillText(t,X(lon),Y(lat)); g.lineWidth=1; };
  return {X:X,Y:Y,basin:basin,inside:inside,sea:sea,coast:coast,label:label};
}
/* Water colour: oxygen blue over dark, sulfide orange. */
function waterRGB(o2,h2s){
  const o=Math.sqrt(Math.max(0,Math.min(1,o2/300))), h=Math.max(0,Math.min(1,h2s/400)), s=Math.sqrt(h);
  const r=10+46*o+205*s, gg=22+130*o+80*s, b=38+182*o-22*s;
  return [Math.min(255,r),Math.min(255,gg),Math.max(0,Math.min(255,b))];
}
/* Paint a field image: colour(u,v) for u,v in 0..1 gives [r,g,b] or null. */
function fieldImage(w,h,colour){
  const cv=document.createElement('canvas'); cv.width=w; cv.height=h;
  const g=cv.getContext('2d'), im=g.createImageData(w,h), d=im.data;
  for(let y=0,k=0;y<h;y++) for(let x=0;x<w;x++,k+=4){
    const c=colour((x+0.5)/w,(y+0.5)/h);
    if(c){ d[k]=c[0]; d[k+1]=c[1]; d[k+2]=c[2]; d[k+3]=255; } }
  g.putImageData(im,0,0); return cv;
}
