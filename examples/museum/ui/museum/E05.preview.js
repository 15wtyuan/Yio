const start = document.getElementById("start-profile"), notice = document.getElementById("profile-state");
const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
let running = false;
async function sample(name, update, documentRoot) {
  const begin = performance.now();
  for (let n=0; performance.now()-begin<1000; n++) { update(n); await frame(); }
  const intervals=[];
  let previous=performance.now();
  for (let n=0;n<120;n++) {
    update(n);
    const now=await frame();
    intervals.push(now-previous);
    previous=now;
  }
  const sorted=intervals.slice().sort((a,b)=>a-b);
  const percentile=p=>sorted[Math.ceil(p*sorted.length)-1];
  return {name,frameCount:intervals.length,p50:percentile(.5),p95:percentile(.95),p99:percentile(.99),
    max:sorted.at(-1),nodes:documentRoot.querySelectorAll("*").length,framesMs:intervals};
}
async function openWorkload(name) {
  const view=document.createElement("iframe");
  Object.assign(view.style,{position:"fixed",inset:"0",width:"100%",height:"100%",border:"0",zIndex:"100"});
  const loaded=new Promise(resolve=>view.addEventListener("load",resolve,{once:true}));
  view.src=name+".html";
  document.body.append(view);
  await loaded;
  await view.contentDocument.fonts.ready;
  return view;
}
start.addEventListener("click",async()=>{
  if(running) return;
  running=true;
  const bench=document.getElementById("stress-bench"), bars=[], readings=[];
  const template=document.getElementById("meter"), before=document.querySelectorAll("*").length;
  let view;
  try {
    notice.textContent="正在测量 500 条血条";
    for(let i=0;i<500;i++) {
      const bar=template.content.firstElementChild.cloneNode(true);
      bar.firstElementChild.removeAttribute("id");
      bar.firstElementChild.style.width=(4+(i*7)%21)+"px";
      bar.style.left=(8+(i%25)*(bench.clientWidth-40)/25)+"px";
      bar.style.top=(4+Math.floor(i/25)*(bench.clientHeight-8)/20)+"px";
      bench.append(bar); bars.push(bar);
    }
    readings.push(await sample("500-bars",n=>{
      const shift=-.05*innerHeight/4*Math.sin(n*Math.PI*2/120);
      for(const bar of bars)bar.style.transform=`translateX(${shift}px)`;
    },document));
    for(const bar of bars)bar.remove();
    view=await openWorkload("C03");
    const pane=view.contentDocument.getElementById("list-window");
    readings.push(await sample("C03",n=>{
      const i=n*67%10000;
      pane.scrollTop=i*26+Math.floor(i/3)*12;
    },view.contentDocument));
    view.remove();
    view=await openWorkload("A04");
    const plate=view.contentDocument.getElementById("plate"), group=view.contentDocument.getElementById("sample");
    Object.assign(plate.style,{width:"780px",height:"280px"});
    readings.push(await sample("A04",n=>{if(n%30===0)group.classList.toggle("variant");},view.contentDocument));
    view.remove();
    for(const [i,id] of ["bar-result","list-result","filter-result"].entries()){
      const r=readings[i];
      document.getElementById(id).textContent=`${r.name}  ·  ${r.p50.toFixed(2)} / ${r.p95.toFixed(2)} / ${r.p99.toFixed(2)} ms  ·  DOM 节点 ${r.nodes}`;
    }
    const after=document.querySelectorAll("*").length;
    window.museumProfile={system:navigator.userAgent,viewport:[innerWidth,innerHeight],warmupMs:1000,before,readings,after};
    notice.textContent=`浏览器 · 离页后 DOM 节点 ${after}，基线 ${before}`;
  } catch(error) { notice.textContent="采集失败 · "+error.message; }
  finally { view?.remove(); for(const bar of bars)bar.remove(); running=false; }
});
