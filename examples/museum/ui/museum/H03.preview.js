const foilA = document.getElementById("foil-a");
const foilB = document.getElementById("foil-b");
const swatch = (color) => "../reference/foil-" + color + ".png";
foilA.src = swatch("mint");
foilB.src = swatch("gold");
let coral = false;
document.getElementById("shader-tint").addEventListener("click", () => {
  coral = !coral;
  foilA.src = swatch(coral ? "coral" : "mint");
});
document.getElementById("shader-release").addEventListener("click", () => {
  coral = false;
  foilA.src = swatch("neutral");
});
const hits = {a: 0, b: 0};
for (const key of ["a", "b"]) {
  document.getElementById("shader-hit-" + key).addEventListener("click", () => {
    hits[key]++;
    document.getElementById("shader-hits").textContent = "A " + hits.a + "  /  B " + hits.b;
  });
}
