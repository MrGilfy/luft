// Every text people read is in American spelling: the text catalog, the coaches' lines, the
// library, messages from the Rust side, the changelog and the docs for users.
import { describe, expect, it } from "vitest";
import { en } from "./i18n/en";
import * as coachLines from "./i18n/coach-lines";

/** The files as text, by their path in the repository. */
const byPath = (files: Record<string, unknown>) => Object.entries(files).map(([k, v]): [string, string] => [k.replace(/^(\.\.\/)+/, ""), v as string]);
const rust = byPath({
  ...import.meta.glob("../../src-tauri/src/**/*.rs", { query: "?raw", import: "default", eager: true }),
  ...import.meta.glob("../../../crates/{core,analysis,adapters}/src/**/*.rs", { query: "?raw", import: "default", eager: true }),
});
const docs = byPath(import.meta.glob("../../../{CHANGELOG,docs/fair-play,docs/building,docs/review,docs/architecture}.md", { query: "?raw", import: "default", eager: true }));
const library = byPath(import.meta.glob("../../../crates/core/data/openings/library.json", { query: "?raw", import: "default", eager: true }));

/** British spellings, with their endings; words that are right in American English (analyses,
 *  practices, orientation, promise) are not among them. */
const BRITISH = new RegExp(
  "\\b(?:" +
    [
      "(?:epi)?cent(?:re|red|res|ring)",
      "(?:de|of|pre)fences?|(?:de|of)fence(?:less|man|men)?",
      "(?:un)?(?:favour|colour|honour|labour|neighbour|behaviour|rumour|harbour|vigour|endeavour|flavour|humour|armour|savour|splendour|parlour|odour|valour)\\w*",
      "licen[c]e[ds]?|practis(?:e|ed|es|ing)|pretence",
      "analys(?:e|ed|er|ers|ing)|paralys(?:e|ed|es|ing)|catalys(?:e|ed|es|ing)",
      "(?:re|dis)?organis\\w+|recognis\\w+|realis(?:e|ed|es|ing|ation)|minimis\\w+|maximis\\w+|summaris\\w+|emphasis(?:e|ed|ing)|apologis\\w+|characteris\\w+|specialis(?:e|ed|es|ing|ation)|generalis\\w+|neutralis\\w+|centralis\\w+|mobilis\\w+|stabilis\\w+|equalis\\w+|normalis\\w+|initialis\\w+|optimis(?:e|ed|es|ing|ation)|prioritis\\w+|customis\\w+|visualis\\w+|penalis\\w+|capitalis(?:e|ed|es|ing)|finalis(?:e|ed|es|ing)|memoris\\w+|categoris\\w+|utilis\\w+|synchronis\\w+|criticis(?:e|ed|es|ing)|symbolis(?:e|ed|es|ing)|materialis(?:e|ed|es|ing)|immobilis\\w+",
      "grey(?:s|ed|er|ish)?|cosy|sceptic\\w*|manoeuv\\w*|ageing|plough\\w*|draughts?|moustache|kerb|tyres?|cheques?|programmes?|storey|artefacts?|enquir\\w+|pyjamas",
      "(?:travell|cancell|modell|labell|levell|signall|channell|quarrell|marvell|fuell|duell)(?:ed|er|ers|ing|ous)",
      "judgements?|acknowledgements?|catalogue[ds]?|dialogues?|analogues?|theatres?|(?:kilo|centi|milli)?metres?|fibres?|calibres?|manoeuvres?|spectres?|sombre|meagre",
      "fulfil(?:s|ment)?|enrol(?:s|ment)?|instal(?:s|ment)?|skilful\\w*|wilful\\w*|learnt|burnt|spelt|dreamt|leapt|spoilt|whilst|amongst",
      "towards|afterwards|upwards|downwards|onwards",
    ].join("|") +
    ")\\b",
  "gi",
);
const british = (text: string): string[] => [...text.matchAll(BRITISH)].map((x) => x[0]);

/** Every string in a value, with the path to it. */
function strings(x: unknown, path = ""): [string, string][] {
  if (typeof x === "string") return [[path, x]];
  if (x && typeof x === "object") return Object.entries(x).flatMap(([k, v]) => strings(v, path ? `${path}.${k}` : k));
  return [];
}
const found = (list: [string, string][]) => list.flatMap(([at, text]) => british(text).map((w) => `${at}: ${w}`));

describe("American spelling", () => {
  it("in the text catalog and the coaches' lines", () => {
    const texts = strings(en);
    expect(texts.length).toBeGreaterThan(1000);
    expect(found(texts)).toEqual([]);
    const lines = strings({ ...coachLines });
    expect(lines.length).toBeGreaterThan(400);
    expect(found(lines)).toEqual([]);
  });

  it("in the opening library", () => {
    expect(found(strings(JSON.parse(library[0][1])))).toEqual([]);
  });

  it("in messages from the Rust side", () => {
    // String literals with a space in them, outside comments; SQL names its own tables.
    expect(rust.length).toBeGreaterThan(40);
    const literals = rust.flatMap(([f, text]): [string, string][] =>
      text
        .split("\n")
        .flatMap((l, i) => [...l.replace(/(^|\s)\/\/.*$/, "").matchAll(/"((?:[^"\\]|\\.)*)"/g)].filter((x) => x[1].trim().includes(" ")).map((x): [string, string] => [`${f}:${i + 1}`, x[1]])),
    );
    expect(found(literals)).toEqual([]);
  });

  it("in the changelog and the docs for users", () => {
    expect(docs).toHaveLength(5);
    expect(found(docs.flatMap(([f, text]) => text.split("\n").map((l, i): [string, string] => [`${f}:${i + 1}`, l])))).toEqual([]);
  });

  it("finds the British ones and leaves the others alone", () => {
    const text = "The centre, a defence, my favourite colour, towards it, analysed, practise, cancelled, a grey licence, organised";
    expect(british(text)).toHaveLength(11);
    expect(british("The center, a defense, my favorite color, toward it, analyzed, analyses, practice, canceled, fence, promise, raise, exercise, orientation, installs, forward, otherwise")).toEqual([]);
  });
});
