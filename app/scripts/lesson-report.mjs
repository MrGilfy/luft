// Renders the opening lessons' sentences (JSON from `cargo run -q -p luft-core --example
// lesson_ideas` on stdin) as Markdown for reading: the owner's own openings in full, in all three
// voices; elsewhere only the sentences marked as doubtful, by rule (pins, sacrifices, king moves,
// checks, captures), and the moves a reader silenced (crates/core/data/openings/lesson-silent.tsv:
// only the move is shown there). The sentences are the app's own (src/lib/lesson.ts). Development
// tool.

import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const root = fileURLToPath(new URL("..", import.meta.url));
const input = JSON.parse(await new Promise((resolve) => {
  let text = "";
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (c) => (text += c));
  process.stdin.on("end", () => resolve(text));
}));
const server = await createServer({ configFile: false, root, logLevel: "error", appType: "custom", server: { middlewareMode: true, hmr: false, ws: false }, optimizeDeps: { noDiscovery: true } });
const { lessonText } = await server.ssrLoadModule("/src/lib/lesson.ts");
await server.close();

/** The owner's openings, read in full (owner, 2026-12-17). */
const OWN = ["italian", "caro-kann", "kings-indian", "kia"];
const RULE = { pin: "pin", sacrifice: "sacrifice", kingMove: "king move", check: "check", capture: "capture" };

const label = (m) => `${Math.ceil(m.ply / 2)}${m.ply % 2 ? "." : "…"} ${m.san}`;
const say = (m, voice, side) => lessonText(m, voice, m.color === side) ?? "—";
const marks = (o, m) => [...m.doubts.map((d) => RULE[d]), ...(m.silent ? ["**silent: only the move**"] : [])];
const row = (o, m, voices) => `| ${m.color === o.side ? `**${label(m)}**` : label(m)} | ${voices.map((v) => say(m, v, o.side)).join(" | ")} | ${marks(o, m).join("; ")} |`;

let md = "# Opening lessons: the sentences\n\n";
md += "Generated from the app's rules and templates (`crates/core/src/explain/idea.rs`, `app/src/lib/lesson.ts`); regenerate with\n`cargo run -q -p luft-core --example lesson_ideas | node app/scripts/lesson-report.mjs > docs/opening-lessons-sentences.md`.\n\n";
md += "Your side's moves are bold. \"—\": no sentence (the lesson shows only the move). Marks: by rule (pin, sacrifice, king move, check, capture); in bold the moves a reader silenced (half-right sentences, see docs/opening-lessons-plan.md).\n\n";

const all = input.flatMap((o) => o.ideas);
const none = all.filter((m) => !m.main && !m.develops).length;
md += `**${input.length} main lines, ${all.length} moves:** ${all.length - none} with a sentence, ${none} with only the move.\n\n`;

md += "## Your openings, in full\n\n";
for (const id of OWN) {
  const o = input.find((x) => x.id === id);
  md += `### ${o.name} (as ${o.side})\n\n| Move | Neutral | Mila | Burl | Marks |\n|---|---|---|---|---|\n`;
  for (const m of o.ideas) md += row(o, m, ["standard", "mila", "burl"]) + "\n";
  md += "\n";
}

md += "## Marked sentences in the other lines\n\nOnly the marked moves; neutral and Mila.\n\n";
let marked = 0;
for (const o of input.filter((x) => !OWN.includes(x.id))) {
  const ms = o.ideas.filter((m) => marks(o, m).length && (m.main || m.develops || m.silent));
  if (!ms.length) continue;
  marked += ms.length;
  md += `### ${o.name} (as ${o.side})\n\n| Move | Neutral | Mila | Marks |\n|---|---|---|---|\n`;
  for (const m of ms) md += row(o, m, ["standard", "mila"]) + "\n";
  md += "\n";
}
md += `${marked} marked sentences outside your openings.\n`;
process.stdout.write(md);
