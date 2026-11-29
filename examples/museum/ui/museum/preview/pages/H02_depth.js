const layer = document.getElementById('world-layer');
document.documentElement.style.backgroundColor = '#f0eee6';
const ids = ['a','b','c'];
const home = [[-1.15,0,1],[0,0,-1],[2.3,0,-3]];
const change = [[.35,.12,0],[.28,-.14,0],[-.5,.18,0]];
const marks = new Map();
let moved = false, distant = false, viewX = 0, wall = false;
function project(x, y, z) {
  const scale = innerHeight / (5-z);
  return [innerWidth / 2 + (x-viewX)*scale, innerHeight / 2 - y*scale, scale];
}
function place(element, x, y, width, height) {
  Object.assign(element.style, {display:'flex',left:x+'px',top:y+'px',width:width+'px',height:height+'px'});
}
function draw() {
  for (const [i,id] of ids.entries()) {
    const [x,y,z] = home[i].map((n,j) => n + (moved ? change[i][j] : 0) - (distant && i === 0 && j === 2 ? 4 : 0));
    const [cx,cy,scale] = project(x,y,z);
    const width = 64*.008*scale, height = 10*.008*scale;
    place(document.getElementById('plate-'+id),cx-width/2,cy-height/2,width,height);
    place(document.getElementById('pin-'+id),cx-26,cy-32,52,10);
    document.getElementById('fill-'+id).style.width = (moved ? [44,20,32] : [15,29,43])[i]+'px';
    for (const [mark, index] of marks) if (index === i) place(mark,cx-6,cy-48,12,12);
  }
  const [wx,wy] = moved ? project(.28,-.14,-1) : project(0,0,-1);
  const scale = innerHeight/2.5, screen = document.getElementById('wall-reference');
  place(screen,wx-.22*scale,wy-.2*scale,.44*scale,.4*scale);
  if (!wall) screen.style.display = 'none';
  document.getElementById('depth-reading').textContent = `临时标记 ${marks.size}  ·  绑定 ${6+marks.size}`;
}
for (const [id,action] of [
  ['shift-targets', () => { moved = !moved; }], ['shift-view', () => { viewX = viewX ? 0 : .48; }],
  ['change-depth', () => { distant = !distant; }], ['move-wall', () => { wall = !wall; }]
]) document.getElementById(id).addEventListener('click', () => { action(); draw(); });
document.getElementById('burst').addEventListener('click', () => {
  for (let i=0; i<ids.length; i++) {
    const mark = document.getElementById('burst-template').content.firstElementChild.cloneNode(true);
    layer.append(mark);
    marks.set(mark,i);
    const ink = mark.firstElementChild;
    ink.removeAttribute('id');
    ink.animate([{transform:'translateY(0)',opacity:1},{transform:'translateY(-28px)',opacity:0}], {duration:800,fill:'forwards'})
      .finished.then(() => { marks.delete(mark); mark.remove(); draw(); });
  }
  draw();
});
addEventListener('resize',draw);
draw();
