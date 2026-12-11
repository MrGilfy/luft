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
const burl = input.voice === "burl";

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
  (s.unsure ? "_(less certain)_ " : "") + s.segments.map((seg) => ("text" in seg ? seg.text : seg.key ? `**${seg.san}**` : seg.san)).join("");

let md = `# Move explanations${burl ? " (Burl's voice)" : ""}\n\nThe sentences are the app's own (src/lib/explain.ts${burl ? ", in Burl's voice: src/lib/coach.ts" : ""}); under each, the line its moves belong to.\n\n`;
for (const game of input.games) {
  md += `## ${game.title}\n\n`;
  if (game.url) md += `${game.url}\n\n`;
  if (!game.moves.length) md += "No brilliant or great moves, inaccuracies, mistakes, misses or blunders.\n";
  // Burl through the whole game in order: the order fixes his variants, as in the review.
  const voiced = burl && game.rated ? voiceGame(game.id, game.userColor, game.rated, (ply) => game.moves.find((x) => x.ply === ply)?.facts ?? []) : null;
  if (voiced) {
    const mine = game.players.find((p) => p.color === game.userColor);
    const closing = closingLine(game.id, gameNumbers(game.userColor, game.rated, mine?.accuracy ?? null, game.result));
    md += closing ? `> Burl: ${closing}\n\n` : "> Burl keeps quiet: your side in this game is unknown, so the standard tone is used.\n\n";
  }
  for (const mv of game.moves) {
    const said = voiced?.said.get(mv.ply) ?? sentences(mv.facts, mv.mover, mv.class);
    const short = summary(mv.facts, mv.mover, mv.class);
    let text = said.map(sentenceMd).join(" ");
    if (PROBLEMS.includes(mv.class) && mv.best) text += ` Better was ${mv.best}.`;
    md += `- **${mv.label}** ${mv.className} (${mv.whose})${short ? ` · _${short}_` : ""}: ${text}\n`;
    const shown = new Set();
    for (const s of said) {
      if (!s.line) continue;
      const l = lineMd(s.line);
      if (!shown.has(l)) md += `  - line: ${l}\n`;
      shown.add(l);
    }
    if (input.facts) md += `  - evaluation (White's side): ${mv.evalBefore} → ${mv.evalAfter}\n  - facts: \`${JSON.stringify(mv.facts)}\`\n`;
    if (input.lines) {
      md += `  - fen: \`${mv.fen}\`\n`;
      for (const l of mv.lines) md += `  - ${l}\n`;
    }
  }
  if (voiced?.quiet.size) {
    md += "\nBurl after your good moves:\n";
    for (const [ply, word] of voiced.quiet) md += `- ${number(ply).trim()} (${game.rated[ply - 1]?.class}): ${word}\n`;
  }
  md += "\n";
}
process.stdout.write(md);
