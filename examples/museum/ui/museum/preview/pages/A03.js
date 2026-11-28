const target = document.getElementById("event-target");
const repeat = document.getElementById("iteration-target");
const reading = document.getElementById("events-reading");
const count = document.getElementById("iteration-reading");
let generation = 0;
let iterations = 0;

repeat.addEventListener("animationiteration", () => { count.textContent = "重复 " + ++iterations; });
document.getElementById("play-events").addEventListener("click", () => {
  const run = ++generation;
  const events = [];
  function note(name) {
    events.push(name);
    reading.textContent = events.join(" / ");
  }
  iterations = 0;
  count.textContent = "重复 0";
  target.style.animation = "none";
  repeat.classList.remove("iterating");
  target.getBoundingClientRect();
  repeat.classList.add("iterating");
  target.style.animation = "markers 800ms linear forwards";
  const [animation] = target.getAnimations();
  note("开始");
  function sample() {
    if (run !== generation) return;
    const fraction = animation.effect.getComputedTiming().progress;
    if (fraction >= .25 && events.length === 1) note("25%");
    if (fraction >= .5 && events.length === 2) note("half");
    if (animation.playState === "finished") note("结束");
    else requestAnimationFrame(sample);
  }
  requestAnimationFrame(sample);
});
