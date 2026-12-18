// The coaches' portraits, Burl's and Mila's (people, put together from a free collection, not
// drawn by us). DiceBear's Open Peeps style, CC0 1.0, by Pablo Stanley (https://www.openpeeps.com/).
// Needs @dicebear/core and @dicebear/collection (9.x), installed anywhere outside the repo:
//   npm i --prefix /tmp/dice @dicebear/core @dicebear/collection
//   NODE_PATH=/tmp/dice/node_modules node design/coach/gen-avatars.mjs
// Writes avatars/burl.svg and avatars/mila.svg next to this file (the app's copies are in
// app/public/coaches/). Only parts and colors are chosen, nothing is drawn:
// the beard, black in Open Peeps, is filled with the hair's gray and keeps its outline as a
// stroke of the same path (colors and positions may change, nothing added).
// His trademark (of five candidates): Open Peeps' thin round glasses
// ("glasses2", as they are) and a top in Walnut's amber accent.
import { createRequire } from "node:module";
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(join(process.env.NODE_PATH ?? ".", "x.js"));
const { createAvatar } = require("@dicebear/core");
const c = require("@dicebear/collection");
const HERE = dirname(fileURLToPath(import.meta.url));

/** Light gray for the hair and the beard. */
const GRAY = "e2ddd5";
/** Walnut's amber accent (tokens.css, light mode's --accent); the portrait is the same in both modes. */
const AMBER = "dc9a2e";

/** Burl as chosen: short gray hair, a full beard in the same gray, the
 *  "serious" face (two heavy, level brows), the thin round glasses and an amber top. */
const BURL = { head: ["grayShort"], facialHair: ["full2"], facialHairProbability: 100, face: ["serious"], skinColor: ["f2c79c"], clothingColor: [AMBER], headContrastColor: [GRAY], accessories: ["glasses2"], accessoriesProbability: 100, maskProbability: 0 };

/** The beard (Open Peeps' facial hair group) in the hair's gray, its outline kept as a stroke. */
function grayBeard(svg) {
  const out = svg.replace(/(<g transform="translate\(279 400\)"><path[^>]*?) fill="#000"\/>/, `$1 fill="#${GRAY}" stroke="#000" stroke-width="7" stroke-linejoin="round"/>`);
  if (out === svg) throw new Error("beard not found: the Open Peeps markup changed");
  return out;
}

const svg = grayBeard(createAvatar(c.openPeeps, { seed: "burl", ...BURL }).toString());
writeFileSync(join(HERE, "avatars", "burl.svg"), svg);
console.log("burl", svg.length);

/** Luft's dove blue (the branding's hue, darker so it holds on the light square). */
const DOVE = "6f93ad";

/** Mila as chosen (owner, 2026-12-17, figure 1 of design/coach-beginner/): the bun with a ribbon
 *  and a top in dove blue, the "smile" face; younger than Burl and without his glasses. */
const MILA = { head: ["bun"], face: ["smile"], skinColor: ["edb98a"], clothingColor: [DOVE], headContrastColor: [DOVE], facialHairProbability: 0, accessoriesProbability: 0, maskProbability: 0 };

const mila = createAvatar(c.openPeeps, { seed: "bun", ...MILA }).toString();
writeFileSync(join(HERE, "avatars", "mila.svg"), mila);
console.log("mila", mila.length);
