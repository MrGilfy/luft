// Renders the move explanations that `tools/explain-report` collects (JSON on stdin) as
// Markdown, with the app's own sentences (src/lib/explain.ts, loaded through Vite), so the
// report reads exactly like the review. Development tool; started by explain-report.

import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const root = fileURLToPath(new URL("..", import.meta.url));
const input = JSON.parse(await new Promise((resolve) => {
  let text = "";
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (chunk) => (text += chunk));
  process.stdin.on("end", () => resolve(text));
}));

const server = await createServer({
  configFile: false,
  root,
  logLevel: "error",
  appType: "custom",
  server: { middlewareMode: true, hmr: false, ws: false },
  optimizeDeps: { noDiscovery: true },
});
const { sentences, summary } = await server.ssrLoadModule("/src/lib/explain.ts");
const { voiceGame, closingLine, gameNumbers } = await server.ssrLoadModule("/src/lib/coach.ts");
await server.close();
/** The coach whose voice the report uses, if any (`--voice burl|mila`). */
const coach = input.voice === "burl" || input.voice === "mila" ? input.voice : null;
const coachName = coach ? coach[0].toUpperCase() + coach.slice(1) : "";

const PROBLEMS = ["inaccuracy", "mistake", "miss", "blunder"];

/** "7. " or "7… " for a half-move. */
const number = (ply) => (ply % 2 === 1 ? `${(ply + 1) / 2}. ` : `${ply / 2}… `);

/** A line with move numbers, the key move bold, the motif's move in italics. */
function lineMd(line) {
  return line.san
    .map((san, i) => {
      const ply = line.from_ply + i;
      const mv = i === line.key ? `**${san}**` : i === line.motif ? `_${san}_` : san;
      return (ply % 2 === 1 || i === 0 ? number(ply) : "") + mv;
    })
    .join(" ");
}

/** A sentence as Markdown: the key move bold. */
const sentenceMd = (s) =>
  (s.unsure ? "_(less certain)_ " : "") + s.segments.map((seg) => ("text" in seg ? (seg.term ? `_${seg.text}_` : seg.text) : seg.key || seg.better ? `**${seg.san}**` : seg.san)).join("");

let md = `# Move explanations${coach ? ` (${coachName}'s voice)` : ""}\n\nThe sentences are the app's own (src/lib/explain.ts${coach ? `, in ${coachName}'s voice: src/lib/coach.ts` : ""}); under each, the line its moves belong to.${coach === "mila" ? " Terms in italics; the boxes she shows below the sentences follow as \"box\"." : ""}\n\n`;
for (const game of input.games) {
  md += `## ${game.title}\n\n`;
  if (game.url) md += `${game.url}\n\n`;
  if (!game.moves.length) md += "No brilliant or great moves, inaccuracies, mistakes, misses or blunders.\n";
  // The coach through the whole game in order: the order fixes the variants, as in the review.
  const voiced = coach && game.rated
    ? voiceGame(game.id, game.userColor, game.rated, (ply) => game.moves.find((x) => x.ply === ply)?.facts ?? [], {
        coach,
        better: (ply) => game.moves.find((x) => x.ply === ply)?.best ?? null,
      })
    : null;
  if (voiced) {
    const mine = game.players.find((p) => p.color === game.userColor);
    const closing = closingLine(game.id, gameNumbers(game.userColor, game.rated, mine?.accuracy ?? null, game.result), coach);
    md += closing ? `> ${coachName}: ${closing}\n\n` : `> ${coachName} keeps quiet: your side in this game is unknown, so the standard tone is used.\n\n`;
  }
  for (const mv of game.moves) {
    const said = voiced?.said.get(mv.ply) ?? sentences(mv.facts, mv.mover, mv.class);
    const short = summary(mv.facts, mv.mover, mv.class);
    let text = said.map(sentenceMd).join(" ");
    // Mila says the better move herself (or leaves it out where her sentence already names it).
    if (PROBLEMS.includes(mv.class) && mv.best && voiced?.coach !== "mila") text += ` Better was ${mv.best}.`;
    md += `- **${mv.label}** ${mv.className} (${mv.whose})${short ? ` · _${short}_` : ""}: ${text}\n`;
    const shown = new Set();
    for (const s of said) {
      if (!s.line) continue;
      const l = lineMd(s.line);
      if (!shown.has(l)) md += `  - line: ${l}\n`;
      shown.add(l);
    }
    for (const n of voiced?.notes.get(mv.ply) ?? []) md += `  - box: **${n.name}**: ${n.note}\n`;
    if (input.facts) md += `  - evaluation (White's side): ${mv.evalBefore} → ${mv.evalAfter}\n  - facts: \`${JSON.stringify(mv.facts)}\`\n`;
    if (input.lines) {
      md += `  - fen: \`${mv.fen}\`\n`;
      for (const l of mv.lines) md += `  - ${l}\n`;
    }
  }
  if (voiced?.quiet.size) {
    md += `\n${coachName} after your good moves:\n`;
    for (const [ply, word] of voiced.quiet) md += `- ${number(ply).trim()} (${game.rated[ply - 1]?.class}): ${word}\n`;
  }
  md += "\n";
}
process.stdout.write(md);
