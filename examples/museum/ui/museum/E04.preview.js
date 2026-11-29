let marker=0, background=0, resumed=0;
function read(){
  document.getElementById("device-platform").textContent=navigator.platform+"  ·  浏览器";
  document.getElementById("device-host").textContent=navigator.userAgent;
  document.getElementById("device-window").textContent=innerWidth+" × "+innerHeight+"  ·  浏览器视口";
  document.getElementById("device-package").textContent="HTML/CSS 预览，资源包读数见 Godot";
  document.getElementById("device-life").textContent=`退后台 ${background}  /  恢复 ${resumed}  /  标记 ${marker}`;
}
document.addEventListener("visibilitychange",()=>{if(document.hidden)background++;else resumed++;read();});
document.getElementById("device-mark").addEventListener("click",()=>{marker++;read();});
document.getElementById("device-refresh").addEventListener("click",read);
addEventListener("resize",read);
read();
