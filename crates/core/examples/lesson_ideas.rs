//! The opening lessons' facts for every library opening's main line (with your answer where the
//! line ends with the other side's move), as JSON for `app/scripts/lesson-report.mjs`.
//!
//!   cargo run -q -p luft-core --example lesson_ideas | node app/scripts/lesson-report.mjs > docs/opening-lessons-sentences.md

use luft_core::{explain::idea, library};
use serde_json::json;

fn main() {
    let mut out = Vec::new();
    for card in library::library() {
        let o = library::opening(&card.id).expect("library opening");
        let side = if o.main.side == library::Side::White { "white" } else { "black" };
        let uci = library::lesson_line(&card.id).expect("lesson line");
        let ideas = idea::line_ideas(&uci).expect("legal main line");
        out.push(json!({ "id": o.id, "name": o.name, "side": side, "ideas": ideas }));
    }
    println!("{}", serde_json::to_string(&out).expect("json"));
}
