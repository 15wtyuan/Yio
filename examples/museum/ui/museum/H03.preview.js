const foilA = document.getElementById("foil-a");
const foilB = document.getElementById("foil-b");
const swatch = (color) => "../reference/foil-" + color + ".png";
foilA.src = swatch("mint");
foilB.src = swatch("gold");
const source = document.createElement("canvas");
source.width = 64;
source.height = 32;
const paint = source.getContext("2d");
paint.fillStyle = "#4080c0";
paint.fillRect(0, 0, 32, 32);
paint.fillStyle = "#f4bd54";
paint.fillRect(32, 0, 32, 32);
const sourceImage = source.toDataURL();
let coral = false, sampling = false;
function paintA() { foilA.src = sampling ? sourceImage : swatch(coral ? "coral" : "mint"); }
document.getElementById("shader-source").addEventListener("click", () => {
  sampling = !sampling;
  paintA();
});
document.getElementById("shader-tint").addEventListener("click", () => {
  coral = !coral;
  paintA();
});
document.getElementById("shader-release").addEventListener("click", () => {
  coral = false;
  sampling = false;
  foilA.src = swatch("neutral");
});
const hits = {a: 0, b: 0};
for (const key of ["a", "b"]) {
  document.getElementById("shader-hit-" + key).addEventListener("click", () => {
    hits[key]++;
    document.getElementById("shader-hits").textContent = "A " + hits.a + "  /  B " + hits.b;
  });
}
