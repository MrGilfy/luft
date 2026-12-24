// The words of "What if they play something else?", by the entry's id
// (data/openings/lesson-deviations.tsv): the explanation in each voice; `also`: a line below it;
// `careful`: at the lesson's own move, where it is bad after this move of theirs; `avoid`: after
// trying that move; `why`: by move, the same for others to avoid, or what a playable one leaves on
// the board. Entries with the same position and answer share their words.

/** 1.d4 Nf6 2.Nc3 d5. */
const STOP_E4 = {
  standard: "White wants e4 next, with two pawns in the center. Stop it with d5.",
  burl: "They want e4 as well. Play d5, and they don't get it.",
  mila: "White can play e4 next, and d5 stops it. You also have a pawn in the center now.",
  also: "After 3.Bf4 play 3…a6: it keeps the knight from b5, where it would attack c7.",
};

/** 1.d4 d5 2.Nc3 Nf6. */
const HOLD_E4 = {
  standard: "White wants e4, and Nf6 makes that hard: your pawn and your knight both guard the square.",
  burl: "They want e4. With Nf6 you guard it twice.",
  mila: "Nf6 brings out your knight and guards e4 a second time, so White can't push the pawn there so easily.",
  also: "After 3.Bf4 play 3…a6: it keeps the knight from b5, where it would attack c7.",
};

/** 1.e4 e5 2.Nf3 d6 3.d4. */
const ATTACK_E5 = {
  standard: "Black guards e5 with a pawn. Attack it at once with d4: after 3…exd4 4.Nxd4 your knight stands well in the center.",
  burl: "That pawn on e5 has a bodyguard now. Attack it anyway, with d4.",
  mila: "This is a good moment for d4. It attacks e5, and after a trade your knight gets a lovely place in the center.",
};

/** 1.e4 e5 2.Nf3 Nf6 3.Nxe5. */
const TAKE_E5 = {
  standard: "Black attacks e4 instead of defending e5, so take the pawn. After 3…d6 go back with 4.Nf3.",
  burl: "They went for your pawn and forgot their own. Take it, and after 3…d6 go back to f3.",
  mila: "You can take the pawn on e5 here. When 3…d6 attacks your knight, bring it back to f3.",
  also: "After 3…Nxe4 play 4.Qe2. If that knight runs away with 4…Nf6, 5.Nc6+ wins the queen.",
};

/** 1.e4 e5 2.Bc4 Nf6, on the way to …d6. */
const ATTACK_E4 = {
  standard: "The bishop does not defend e4, and Nf6 attacks it. After 3.d3 go on with Bc5, d6 and castling.",
  burl: "The bishop came out first, so nobody guards e4. Nf6 attacks it. Then Bc5, d6, castle.",
  mila: "Nf6 brings out your knight and attacks the pawn on e4 right away. After 3.d3, Bc5 and d6 follow nicely.",
  also: "After 3.Nf3 take the pawn with 3…Nxe4.",
};

/** 1.e4 e5 2.d4 exd4. */
const TAKE_D4 = {
  standard: "The pawn on d4 attacks e5, so take it. After 3.Qxd4 Nc6 your knight comes out and attacks the queen.",
  burl: "Take the pawn. If the queen takes back, Nc6 comes out and the queen has to move again.",
  mila: "You can take on d4. If the queen takes back, Nc6 brings out your knight and attacks her at the same time.",
};

/** 1.e4 e5 2.d4 Nc6 3.d5. */
const PUSH_D5 = {
  standard: "Push the pawn to d5: it attacks the knight and takes space. After 3…Nce7 that knight stands in the way of its own bishop.",
  burl: "Push d5 and the knight has to go. From e7 it blocks its own bishop.",
  mila: "Your pawn can go to d5 and attack the knight. On e7 that knight blocks its own bishop, and you have more room.",
};

/** 1.e4 e5 2.d4 d6 3.Nf3. */
const KEEP_D4 = {
  standard: "Black keeps the center closed, so your plan has to wait. Nf3 brings out a knight and attacks e5 a second time.",
  burl: "They didn't take. Fine, bring out a knight. Nf3, and e5 is attacked twice.",
  mila: "Black didn't take the pawn, so simply bring out a piece. Nf3 attacks e5 for the second time.",
  also: "After 3…exd4 take back with 4.Nxd4.",
};

/** 1.e4 e5 2.d4 d5 3.dxe5. */
const TAKE_FREE = {
  standard: "The pawn on e5 has no defender, so take it. After 3…dxe4 trade queens with 4.Qxd8+: the king has to take back and can't castle anymore.",
  burl: "Two pawns to take, one of them free. Take on e5. After 3…dxe4 trade the queens, and their king stays in the middle.",
  mila: "Nothing defends the pawn on e5, so you can take it. After 3…dxe4 you can trade queens, and Black can't castle anymore.",
};

/** 1.d4 d5 2.c4 Nf6 3.cxd5. */
const CENTER_FREE = {
  standard: "Trade on d5: Black has to take back with a piece, and no black pawn is left on d5. Then you build your center with Nf3 and e4.",
  burl: "Take on d5. They take back with a knight, and your pawns get the center.",
  mila: "You can take on d5 here. Black takes back with a piece instead of a pawn, and later e4 is yours.",
  also: "After 3…Nxd5 play 4.Nf3 first, then e4.",
};

/** 1.d4 Nf6 2.c4 e6 3.Nc3 Bb4. */
const PIN_C3 = {
  standard: "White has a knight on c3 now, so pin it with Bb4. That makes e4 harder for White.",
  burl: "The knight came to c3, so your bishop goes to b4. It pins the knight, and e4 is harder now.",
  mila: "With the knight on c3 your bishop has a good square on b4. It pins the knight, and that makes e4 harder.",
};

/** 1.d4 Nf6 2.Bf4 e6, then …c5 and …d5. */
const E6_C5 = {
  standard: "Your e6 works here too. Next come c5, which attacks d4, and d5.",
  burl: "Their bishop came out early. You play e6 as always, then c5 against d4.",
  mila: "You can play e6 here as well. After that, c5 attacks the pawn on d4, and d5 gives you a good center.",
  also: "The same answer is good after 2.e3.",
};

/** 1.d4 Nf6 2.Bf4 g6, then …Bg7 and …c5. */
const G6_C5 = {
  standard: "There is no pawn on c4 yet, so start with g6, Bg7 and d6. Then c5 attacks d4 as in the lesson.",
  burl: "No pawn on c4 yet, so no hurry with c5. First g6, Bg7, d6. Then c5.",
  mila: "Start with g6, Bg7 and d6 this time. Then c5 attacks the pawn on d4, and your bishop on g7 helps.",
  also: "The same moves are good after 2.e3.",
};

export const WHAT_IF = {
  // Italian Game.
  "italian-nf6": {
    standard: "Black attacks your pawn on e4, so defend it with d3 first. Then c3, castling and Re1 as in the lesson.",
    burl: "The knight wants your pawn on e4. Play d3, then carry on as if nothing happened.",
    mila: "Your pawn on e4 needs a little help here, and d3 gives it. After that you can follow the plan you know.",
    also: "Not 4.c3 yet: 4…Nxe4 takes the pawn.",
    careful: "If Black plays 3…Nf6 instead of 3…Bc5, don't play 4.c3: 4…Nxe4 takes the pawn. Defend it first with 4.d3.",
    avoid: "Not {san}: 4…Nxe4 takes the pawn.",
  },
  "italian-d6-early": ATTACK_E5,
  "italian-nf6-early": {
    standard: "Black attacks e4 instead of defending e5, so take the pawn. After 3…d6 go back with 4.Nf3.",
    burl: "They went for your pawn and forgot their own. Take it, and after 3…d6 go back to f3.",
    mila: "You can take the pawn on e5 here. When 3…d6 attacks your knight, bring it back to f3.",
    also: "After 3…Nxe4 play 4.Qe2. If that knight runs away with 4…Nf6, 5.Nc6+ wins the queen.",
    careful: "If Black plays 2…Nf6 instead of 2…Nc6, don't play 3.Bc4: 3…Nxe4 takes the pawn. Take theirs with 3.Nxe5.",
    avoid: "Not {san}: 3…Nxe4 takes the pawn.",
  },
  "italian-h6": {
    standard: "The pawn move to h6 develops nothing, so open the center now with d4. After 4…exd4 5.Nxd4 you have more pieces out.",
    burl: "A pawn move at the edge, and no piece came out. Good time for d4.",
    mila: "Your opponent moved a pawn at the edge instead of bringing out a piece. That gives you time for d4, right in the center.",
  },
  "italian-d6": {
    standard: "Your plan stays the same: c3, d3, castling and Re1. The pawn on d6 keeps Black's bishop from c5, so it usually goes to e7.",
    burl: "The pawn on d6 shuts in their own bishop. Your plan stays: c3, d3, castle.",
    mila: "You can keep your plan here: c3, d3, castling and Re1. Only Black's bishop goes to e7 instead of c5.",
    also: "After 4…Nf6 play 5.Ng5, after 4…Bg4 play 5.Qb3: both attack f7.",
  },

  // Alekhine Defense.
  "alekhine-nc3": {
    standard: "White protects e4, and your knight isn't attacked. So play e5: a pawn of yours stands in the center, and both bishops can come out soon.",
    burl: "Nothing attacks your knight, so it stays. Put a pawn on e5.",
    mila: "Your knight is safe on f6, because White hasn't pushed the pawn. Use the time for e5, right in the center.",
    also: "After 2.d3 play 2…e5 as well.",
    careful: "If White plays 2.Nc3 instead of 2.e5, leave your knight on f6: after 2…Nd5 3.exd5 it is gone. Play 2…e5.",
    avoid: "Not {san}: the pawn on e4 takes the knight.",
  },
  "alekhine-nf3": {
    standard: "White left the pawn on e4 without a defender, so take it. After 3.d3 your knight goes back to f6, and you are a pawn up.",
    burl: "Nobody guards the pawn on e4. Take it, and after 3.d3 go back to f6.",
    mila: "Nothing defends the pawn on e4, so you can take it. After 3.d3 your knight goes back to f6, and the pawn is yours.",
    avoid: "Not {san}: 3.exd5 takes the knight.",
  },
  "alekhine-c4": {
    standard: "The pawn attacks your knight, so move it to b6. From there it attacks c4, and d6 comes next as in the lesson.",
    burl: "The knight has to move again. Put it on b6, then play d6. It's used to moving by now.",
    mila: "Your knight is attacked again, and b6 is a good place for it: from there it attacks the pawn on c4. Then d6 comes, as you know it.",
    also: "After 4.c5 go back with 4…Nd5.",
    careful: "If White plays 3.c4 instead of 3.d4, don't play 3…d6: 4.cxd5 takes the knight. Move it first with 3…Nb6.",
    avoid: "Not {san}: 4.cxd5 takes the knight.",
  },
  "alekhine-bc4": {
    standard: "The bishop does not defend e4, so take the pawn. Your next move is d5: it attacks the bishop and defends your knight.",
    burl: "The bishop came out and nobody stayed with the pawn on e4. Take it. Then d5 tells the bishop to move.",
    mila: "The pawn on e4 is unprotected, so you can take it. Next comes d5, which attacks the bishop and protects your knight.",
    also: "After 3.Bxf7+ Kxf7 4.Qh5+ Kg8 5.Qd5+ e6 6.Qxe4 White has the piece back, but 6…d5 gives you the center and both bishops.",
    avoid: "Not {san}: 3.exd5 takes the knight.",
    why: { e6: "Nothing defends the pawn on e4." },
  },

  // King's Indian Attack.
  "kia-d5": {
    standard: "Your setup stays the same: g3, Bg2, castling and d3, then e4 against the pawn on d5.",
    burl: "Different move, same plan. g3, Bg2, castle, d3, then e4.",
    mila: "You can play the moves you know: g3, Bg2, castling and d3, and then e4. They fit here just as well.",
    also: "After 1…e6 the same setup works.",
  },
  "kia-nc6": {
    standard: "Your setup works here too, so go on with g3. After 2…e5 play 3.d3 first: it stops e4, which would chase your knight. Then come Bg2 and castling.",
    burl: "Same plan, g3. If they answer e5, play d3 before Bg2, or that pawn chases your knight.",
    mila: "You can stay with your setup and play g3. If Black answers e5, play d3 first, so the pawn can't go on and chase your knight.",
    also: "2.d4 is right too, and sharper: it stops 2…e5 and takes the center at once.",
  },
  "kia-e5": {
    standard: "The pawn on e5 has no defender, so take it. After 2…d6 go back with 3.Nf3, a pawn up.",
    burl: "A pawn walked up to your knight, and nobody came with it. Take it. After 2…d6 go back to f3.",
    mila: "Nothing defends the pawn on e5, so you can take it right away. After 2…d6 your knight goes back to f3, and you are a pawn up.",
    also: "After 2…Nc6 trade knights with 3.Nxc6. You keep the extra pawn.",
    careful: "If Black plays 1…e5 instead of 1…Nf6, don't play 2.g3: 2…e4 chases your knight. Take the pawn with 2.Nxe5.",
    avoid: "Not {san}: 2…e4 chases your knight, and you could have had that pawn.",
    why: { d3: "The pawn on e5 is free: nothing defends it." },
  },

  // Petrov's Defense.
  "petrov-nc3": {
    standard: "White defends e4 and still attacks e5. Defend your pawn too, with Nc6.",
    burl: "They guarded their pawn instead of taking yours. Yours still needs a guard. Nc6.",
    mila: "White protected e4, and your pawn on e5 is still attacked. Nc6 protects it and brings out another piece.",
    also: "After 4.Bc4 you can play 4…Nxe4: 5.Nxe4 d5 attacks the knight and the bishop at the same time.",
  },
  "petrov-bc4-early": {
    standard: "Nf6 is still your move: it brings out a piece and attacks e4. After 3.d3 go on with Nc6 and Bc5.",
    burl: "Same move as always. Nf6, and the pawn on e4 is attacked.",
    mila: "You can play Nf6 here too, and it attacks e4 right away. After 3.d3, Nc6 and Bc5 bring out your next pieces.",
    also: "After 3.Nf3 take the pawn with 3…Nxe4.",
  },
  "petrov-bc4": {
    standard: "The bishop does not defend e4, so take the pawn. After 4.Nxe5 play 4…d5: it attacks the bishop and defends your knight.",
    burl: "The bishop looks at f7, and nobody looks after e4. Take it. After 4.Nxe5 play d5, straight at the bishop.",
    mila: "The pawn on e4 is unprotected, so you can take it. After 4.Nxe5, d5 attacks the bishop and protects your knight.",
    also: "After 4.Nxe5 d5 5.Bb3 play 5…Qg5: it attacks the knight on e5 and the pawn on g2 at the same time.",
  },
  "petrov-qe2": {
    standard: "The queen pins your knight to the king. With Qe7 you defend it and end the pin, so after 6.d3 it can go back to f6.",
    burl: "The knight can't move, your king is behind it. Put the queen in between on e7. After 6.d3 the knight goes home to f6.",
    mila: "Your knight is pinned to the king here, and Qe7 helps: the queen stands in between and protects it. After 6.d3 the knight goes back to f6.",
    careful: "If White plays 5.Qe2 instead of 5.d4, don't play 5…d5: your knight is pinned to the king, and 6.d3 wins it. Play 5…Qe7.",
    avoid: "Not {san}: your knight is pinned to the king, and 6.d3 wins it.",
  },
  "petrov-d4-early": {
    ...TAKE_D4,
    careful: "If White plays 2.d4 instead of 2.Nf3, don't play 2…Nf6: 3.dxe5 takes a pawn and attacks your knight. Take on d4 with 2…exd4.",
    avoid: "Not {san}: 3.dxe5 takes the pawn and attacks your knight.",
  },

  // Pirc Defense.
  "pirc-nf3": {
    standard: "Nf6 is still right: it attacks e4. Then g6, Bg7 and castling, as in the lesson.",
    burl: "Nothing changes. Nf6, g6, Bg7, castle.",
    mila: "You can keep your plan: Nf6 attacks e4, and then come g6, Bg7 and castling. White often plays d4 a little later, and you are back in the lesson.",
  },
  "pirc-bc4": {
    standard: "The bishop does not defend e4, and Nf6 attacks it. After 3.d3 go on with g6, Bg7 and castling.",
    burl: "The bishop aims at f7. Fine. You attack e4 with Nf6, then castle.",
    mila: "Nf6 is a good move here too, because it attacks the pawn on e4. After 3.d3 you go on with g6, Bg7 and castling.",
  },
  "pirc-e5": {
    standard: "Take on e5 and trade queens: after 4.dxe5 Qxd1+ 5.Kxd1 Ng4 your knight attacks e5 and f2, and White can't defend both.",
    burl: "Take on e5, then trade the queens. After 5.Kxd1 play Ng4: two pawns attacked, and they can only save one.",
    mila: "You can take on e5 and trade queens. After 5.Kxd1, Ng4 attacks two pawns at once, on e5 and f2, and you win one of them.",
    careful: "If White plays 3.e5 instead of 3.Nc3, don't play 3…g6: 4.exf6 takes the knight. Take the pawn with 3…dxe5.",
    avoid: "Not {san}: 4.exf6 takes the knight.",
  },

  // King's Indian Defense.
  "kings-indian-bf4": {
    standard: "Your setup works here too: g6, Bg7, castling and d6. The pawn on d6 then keeps White's bishop out of e5.",
    burl: "Their bishop comes out early. You do what you always do: g6, Bg7, castle, d6.",
    mila: "You can play your usual moves here: g6, Bg7, castling and d6. Your pawn on d6 then guards e5 against the bishop.",
  },
  "kings-indian-nf3": {
    standard: "Go on with g6, Bg7 and castling. If White plays c4 later, you are back in the lesson.",
    burl: "Same moves, different order. g6, Bg7, castle.",
    mila: "Nothing changes for you: g6, Bg7 and castling. White often plays c4 a move later, and then you know the position.",
    also: "After 2.e3 the same moves work.",
  },
  "kings-indian-nc3": {
    standard: "White wants e4 next, with two pawns in the center. Stop it with d5.",
    burl: "They want e4 as well. Play d5, and they don't get it.",
    mila: "White can play e4 next, and d5 stops it. You also have a pawn in the center now.",
    also: "2…g6 is playable too: after 3.e4 d6 you are in the Pirc Defense. The stronger move is 2…d5, and after 3.Bf4 play 3…a6: it keeps the knight from b5.",
  },

  // Four Knights Game.
  "four-knights-d6": ATTACK_E5,
  "four-knights-bc5": {
    standard: "Take on e5. After 4…Nxe5 5.d4 your pawn attacks the bishop and the knight, and you win the piece back.",
    burl: "Take the pawn on e5. They take your knight, you play d4, and that pawn attacks two pieces. You get one of them.",
    mila: "You can take on e5 here. After 4…Nxe5, 5.d4 attacks two pieces at once, so you get your knight back.",
    careful: "If Black plays 3…Bc5 instead of 3…Nf6, don't play 4.d4: 4…exd4 wins the pawn, because Black has two pieces looking at d4. Take with 4.Nxe5.",
    avoid: "Not {san}: 4…exd4 wins the pawn, because two black pieces look at d4.",
  },
  "four-knights-nf6": TAKE_E5,
  "four-knights-nxd4": {
    standard: "Take back with the queen. No knight is left on c6 to chase her, so she stands well in the center.",
    burl: "Queen takes back. The knight that could chase her is gone.",
    mila: "Take back with your queen. She is safe in the center now, because the knight from c6 is gone.",
  },
  "four-knights-bb4": {
    standard: "Black wants to take your knight on c3. Nd5 moves it to the center and attacks the bishop.",
    burl: "The bishop came for your knight. Jump to d5, and now the bishop is attacked.",
    mila: "Your knight can jump to d5: it stands well in the center there, and it attacks the bishop on b4.",
  },

  // Philidor Defense.
  "philidor-bc4": {
    standard: "Be7 prepares castling and guards g5, so White's knight can't go there to attack f7. Then Nf6 and castling.",
    burl: "The bishop aims at f7, and the knight would like to help from g5. Be7 guards that square. Then Nf6, castle.",
    mila: "Be7 is a calm answer: it guards g5, so the knight can't join the attack on f7. Then come Nf6 and castling.",
  },
  "philidor-bc4-early": ATTACK_E4,
  "philidor-nc3": {
    standard: "Nf6 is still right: it attacks e4 and brings out a piece. After 4.d4 Nbd7 you are back in the lesson.",
    burl: "Same moves as always. Nf6 now, and Nbd7 after 4.d4.",
    mila: "You can go on with Nf6. White often plays d4 a move later, and after Nbd7 you know the position again.",
  },
  "philidor-dxe5": {
    standard: "Take on e4: your knight was attacked, and so you win the pawn back.",
    burl: "The pawn attacks your knight. Let the knight take one on its way out, on e4.",
    mila: "Your knight is attacked, and it has a good square: on e4 it takes a pawn, so nothing is lost.",
    also: "After 5.Qd5 the knight goes back with 5…Nc5.",
    careful: "If White plays 4.dxe5 instead of 4.Nc3, don't play 4…Nbd7: 5.exf6 takes the knight. Take the pawn with 4…Nxe4.",
    avoid: "Not {san}: 5.exf6 takes the knight.",
  },
  "philidor-d4-early": TAKE_D4,

  // Ponziani Opening.
  "ponziani-exd4": {
    standard: "Push the pawn to e5: it attacks the knight. After 5…Nd5 take back on d4 with 6.cxd4, and you have a strong center.",
    burl: "Don't take back yet. Push e5, the knight has to move, then take on d4.",
    mila: "First push the pawn to e5, because it attacks the knight. The pawn on d4 can wait: you take it back with 6.cxd4.",
  },
  "ponziani-bc5": {
    standard: "Now c3 shows its use: d4 attacks the bishop, and after 4…exd4 5.cxd4 you have two pawns in the center.",
    burl: "That's what c3 was for. Play d4, right at the bishop.",
    mila: "This is the moment for d4. It attacks the bishop, and after 4…exd4 5.cxd4 you have a lovely pawn center.",
  },
  "ponziani-d6-early": ATTACK_E5,
  "ponziani-nf6": {
    ...TAKE_E5,
  },
  "ponziani-d6": {
    standard: "Play d4 as in the lesson. If Black takes, your c-pawn takes back and you have two pawns in the center.",
    burl: "Same plan. Play d4, the c-pawn stands ready behind it.",
    mila: "Your d4 fits here just as well. The pawn on c3 supports it, so you keep a strong center.",
  },

  // Nimzowitsch Defense.
  "nimzowitsch-nf3": {
    standard: "White has a knight on f3 now, so take your share of the center with e5. Your knight on c6 already defends it.",
    burl: "No pawn on d4 yet. Then e5 is yours, and the knight on c6 already guards it.",
    mila: "White left you room in the center, so take it with e5. Your knight on c6 protects the pawn already.",
    also: "This is the position after 1.e4 e5 2.Nf3 Nc6. After 3.Bc4 go on with 3…Bc5 and Nf6.",
  },
  "nimzowitsch-bc4": {
    standard: "Play e6: it shuts out the bishop on c4 and prepares d5, which then attacks it.",
    burl: "The bishop aims at f7. Shut it out with e6, then push d5 at it.",
    mila: "With e6 the bishop on c4 has much less to look at. Next you can play d5, and then it is attacked.",
    careful: "If White plays 2.Bc4 instead of 2.d4, don't play 2…d5: 3.Bxd5 takes the pawn. Prepare it with 2…e6.",
    avoid: "Not {san}: 3.Bxd5 takes the pawn. Prepare d5 first.",
  },
  "nimzowitsch-nc3": {
    standard: "White has no pawn on d4 yet, so take your share of the center with e5. The knight on c6 defends it.",
    burl: "No pawn on d4, so nothing stops e5. Play it.",
    mila: "There is room in the center for you too. Play e5, and your knight on c6 protects the pawn.",
    also: "After 3.Nf3 Nf6 4.Bc4 you can play 4…Nxe4: 5.Nxe4 d5 attacks the knight and the bishop at the same time.",
    careful: "If White plays 2.Nc3 instead of 2.d4, don't play 2…d5: 3.exd5 takes the pawn and attacks your knight. Play 2…e5.",
    avoid: "Not {san}: 3.exd5 takes the pawn and attacks your knight.",
  },
  "nimzowitsch-exd5": {
    standard: "Take back with the queen. She is safe there for now, and she attacks the pawn on d4.",
    burl: "Queen takes back, and she attacks d4 while she's there.",
    mila: "Take back with your queen: she attacks the pawn on d4, and your knight on c6 attacks it too.",
    careful: "If White plays 3.exd5 instead of 3.e5, don't play 3…Bf5: 4.dxc6 takes the knight. Take back with 3…Qxd5.",
    avoid: "Not {san}: 4.dxc6 takes the knight.",
  },

  // Sicilian Defense.
  "sicilian-bc4-early": {
    standard: "Play e6: it shuts out the bishop on c4 and prepares d5, which then attacks it.",
    burl: "The bishop aims at f7. Put a pawn in its way with e6. Then comes d5, and it has to move again.",
    mila: "With e6 the bishop on c4 runs into a wall. Next you can play d5 and attack it.",
  },
  "sicilian-bc4": {
    standard: "White doesn't open the center, so bring out your knight: Nf6 attacks e4.",
    burl: "No d4 yet, so nothing to take. Nf6 comes out and attacks e4.",
    mila: "You can go on with Nf6 right away. It brings out a piece and attacks the pawn on e4.",
    also: "After 4.Ng5 play 4…e6: it shuts out the bishop, and f7 is safe.",
  },
  "sicilian-d4": {
    standard: "Take on d4: you trade a wing pawn for a center pawn. After 3.Qxd4 Nc6 your knight attacks the queen.",
    burl: "Take it. If the queen takes back, Nc6 sends her away again.",
    mila: "You can take the pawn. If the queen takes back, Nc6 brings out your knight and attacks her at the same time.",
    careful: "If White plays 2.d4 instead of 2.Nf3, don't play 2…d6: after 3.dxc5 dxc5 4.Qxd8+ Kxd8 your king can't castle anymore. Take with 2…cxd4.",
    avoid: "Not {san}: after 3.dxc5 dxc5 4.Qxd8+ Kxd8 your king can't castle anymore.",
  },
  "sicilian-nc3": {
    standard: "Your setup stays the same: d6, Nf6 and a6. White often plays Nf3 and d4 a little later.",
    burl: "Same plan, d6 first. They usually get to d4 later anyway.",
    mila: "You can play d6 as in the lesson. After 3.Nf3 Nf6 4.d4 you take on d4, and you know the position again.",
    also: "After 2.Nf3 d6 3.Nc3 play 3…Nf6 in the same way.",
  },

  // Ruy Lopez.
  "ruy-lopez-nf6": {
    standard: "Castle: your king is safe, and the rook comes to e1 next. If Black takes on e4, 5.Re1 attacks the knight and you win the pawn back.",
    burl: "They attack e4. Castle anyway. If they take the pawn, the rook goes to e1 and you get it back.",
    mila: "You can simply castle here. If Black takes on e4, 5.Re1 attacks the knight, and the pawn comes back to you.",
  },
  "ruy-lopez-d6-early": {
    ...ATTACK_E5,
    careful: "If Black plays 2…d6 instead of 2…Nc6, don't play 3.Bb5+: 3…c6 chases your bishop away at once. Attack e5 with 3.d4.",
    avoid: "Not {san}: 3…c6 chases your bishop away at once.",
  },
  "ruy-lopez-d6": {
    standard: "The knight on c6 is pinned to the king now, so attack e5 with d4. Black can't take on d4 with that knight.",
    burl: "That pawn on d6 pins their own knight. Good time for d4.",
    mila: "Black's d6 lets your bishop pin the knight to the king. That makes d4 strong, because the pinned knight can't take there.",
  },
  "ruy-lopez-nf6-early": {
    ...TAKE_E5,
    careful: "If Black plays 2…Nf6 instead of 2…Nc6, don't play 3.Bb5: there is no knight to attack, and 3…Nxe4 takes the pawn. Take theirs with 3.Nxe5.",
    avoid: "Not {san}: there is no knight on c6 to attack, and 3…Nxe4 takes the pawn.",
  },
  "ruy-lopez-b5": {
    standard: "The pawn attacks your bishop, so go back to b3. From there it looks at f7. Then castle as in the lesson.",
    burl: "The bishop is attacked. Back to b3, and it looks at f7 from there.",
    mila: "Your bishop is attacked, and b3 is a good place for it: it looks at f7 now. After that you can castle.",
    careful: "If Black plays 4…b5 instead of 4…Nf6, don't castle yet: the pawn attacks your bishop. Go back first with 5.Bb3.",
    avoid: "Not {san}: 5…bxa4 takes the bishop.",
  },

  // Scotch Game.
  "scotch-nxd4": {
    standard: "Take back with the queen. No knight is left on c6 to chase her, so she stands well in the center.",
    burl: "Queen takes back. The knight that could chase her is gone.",
    mila: "Take back with your queen. She is safe in the center now, because the knight from c6 is gone.",
  },
  "scotch-d6-early": ATTACK_E5,
  "scotch-nf6": TAKE_E5,
  "scotch-d6": {
    standard: "Black doesn't take, so push the pawn to d5: it attacks the knight and takes space.",
    burl: "They left your pawn alone. Push it to d5, and the knight has to go.",
    mila: "Black didn't take on d4, so your pawn can go on to d5. It attacks the knight, and you have more room.",
  },
  "scotch-bc5": {
    standard: "Your knight on d4 is attacked twice. Nb3 brings it to safety and attacks the bishop.",
    burl: "Two of them look at your knight. Step back to b3, and now it's the bishop that is attacked.",
    mila: "Your knight is attacked twice, and b3 is a safe square. It even attacks the bishop on c5 from there.",
  },

  // Bishop's Opening.
  "bishops-opening-nc6": {
    standard: "Your setup stays the same: d3 protects the bishop and e4, then Nf3 and castling.",
    burl: "Different knight, same plan. d3, Nf3, castle.",
    mila: "You can keep your plan here: d3 protects e4 and the bishop, and then come Nf3 and castling.",
    also: "After 2…Bc5 the same move is right.",
  },
  "bishops-opening-d6": {
    standard: "The pawn on d6 shuts in Black's bishop. Play Nf3: it attacks e5, and d4 can follow.",
    burl: "They shut in their own bishop. Nf3 now, and d4 soon.",
    mila: "Black's bishop has less room now. Play Nf3, and a little later you can open the center with d4.",
  },
  "bishops-opening-d5": {
    standard: "Take on d5. After 4…Nxd5 play 5.Nf3: it attacks e5, and you can castle next.",
    burl: "The pawn attacks your bishop. Take it. Then Nf3, and e5 is the next problem for them.",
    mila: "You can take on d5, and your bishop is out of danger. After 4…Nxd5, 5.Nf3 attacks the pawn on e5.",
    careful: "If Black plays 3…d5 instead of 3…Bc5, don't play 4.Nf3: 4…dxc4 takes the bishop. Take first with 4.exd5.",
    avoid: "Not {san}: 4…dxc4 takes the bishop.",
  },

  // Vienna Game.
  "vienna-nc6": {
    standard: "Your setup stays the same: g3, Bg2, d3. If Black's bishop comes to c5, trade it with Na4.",
    burl: "Same plan. g3, Bg2, d3. If a bishop shows up on c5, send the knight to a4 after it.",
    mila: "You can play your setup here too: g3, Bg2 and d3. If Black's bishop comes to c5, your knight can trade itself for it from a4.",
    also: "After 2…Nf6 3.g3 Nc6 it goes on in the same way.",
  },
  "vienna-bc5-early": {
    standard: "Nf3 attacks e5. After 3…d6 comes 4.Na4: your knight trades itself for the bishop.",
    burl: "Nf3 attacks the pawn on e5. Then the other knight goes to a4 and takes their good bishop.",
    mila: "Nf3 brings out a piece and attacks e5. After 3…d6 you can play 4.Na4 and trade your knight for the bishop.",
  },
  "vienna-d6": {
    standard: "Black plays slowly, so take the center with d4. It attacks e5 and opens the way for your bishop on c1.",
    burl: "They play slowly. Take the center. d4.",
    mila: "Black gives you time, so use it for d4. You get a strong center, and your bishop on c1 can come out.",
  },
  "vienna-bc5": {
    standard: "Go on with Bg2. After 4…d6 play 5.Na4: your knight trades itself for the bishop that looks at f2. Then come Ne2 and castling.",
    burl: "No pawn on d5, so nothing to take. Bg2. Then the knight goes to a4 and takes their good bishop.",
    mila: "You can go on with Bg2 as planned. After 4…d6, 5.Na4 trades your knight for the bishop, and f2 is safe.",
    also: "After 3…Bb4 or 3…Nc6 the same move is right.",
  },

  // King's Gambit.
  "kings-gambit-nc6-early": {
    standard: "Nf3 is still right: it brings out a piece, attacks e5 and keeps the queen out of h4.",
    burl: "Same move. Nf3, and no queen comes to h4.",
    mila: "You can play Nf3 as in the lesson. It attacks e5 and keeps Black's queen away from h4.",
  },
  "kings-gambit-d6": {
    standard: "Play d3: it protects e4 and opens the way for your bishop on c1, so after 3…exf4 you take back at once.",
    burl: "They didn't take. Play d3, and your bishop guards f4 now. If they take, you take back.",
    mila: "With d3 you protect e4, and your bishop on c1 now protects f4. If Black takes there, you simply take back.",
  },
  "kings-gambit-nc6": {
    standard: "Play d4: you get two pawns in the center, and your bishop attacks the pawn on f4.",
    burl: "The knight on f6 isn't there, so nothing to chase. Take the center with d4.",
    mila: "This is a good moment for d4. You have a strong center, and your bishop on c1 looks at the pawn on f4.",
    also: "After 3…d6 the same move is good.",
    careful: "If Black plays 3…Nc6 instead of 3…Nf6, don't play 4.e5: there is no knight on f6 to chase, and 4…g5 holds the pawn on f4. Play 4.d4.",
    avoid: "Not {san}: there is no knight on f6 to chase, and 4…g5 holds the pawn on f4.",
  },

  // Danish Gambit.
  "danish-nc6-early": PUSH_D5,
  "danish-d6": KEEP_D4,
  "danish-nc6": {
    standard: "Black didn't take on c3, so take back on d4. You have two pawns in the center and no pawn less.",
    burl: "They left the pawn on d4. Take it. Two pawns in the center, and nothing given away.",
    mila: "Black didn't take, so you can win the pawn back on d4. Now you have a lovely center and lost nothing.",
    careful: "If Black plays 3…Nc6 instead of 3…dxc3, don't play 4.Bc4: the pawn on d4 is there to take. Play 4.cxd4 first.",
    avoid: "Not {san}: the pawn on d4 is there to take first.",
  },
  "danish-d5": {
    ...TAKE_FREE,
    careful: "If Black plays 2…d5 or 2…Nf6 instead of 2…exd4, don't play 3.c3: Black hasn't taken on d4, so it only costs you time.",
    avoid: "Not {san}: 3…dxe4 takes a pawn, and you could have had one.",
    why: { Nc3: "The pawn on e5 is free: nothing defends it." },
  },
  "danish-nf6": {
    standard: "Take on e5: your pawn attacks the knight at once. If it takes on e4, 4.Qe2 chases it again.",
    burl: "Take on e5. The knight is attacked and runs. If it takes on e4, play Qe2.",
    mila: "You can take on e5, and your pawn attacks the knight. If it takes on e4, 4.Qe2 attacks it once more.",
    avoid: "Not {san}: 3…Nxe4 takes a pawn, and you could have had one.",
    why: { Nc3: "Nothing defends the pawn on e5, and taking it attacks the knight as well.", Bc4: "Nothing defends the pawn on e5, and taking it attacks the knight as well." },
  },

  // Center Game.
  "center-game-nc6": PUSH_D5,
  "center-game-d6-early": KEEP_D4,
  "center-game-d6": {
    standard: "Your setup stays the same: Nc3, Bd2 and castling on the queenside.",
    burl: "Nothing new. Nc3, Bd2, castle on the queenside.",
    mila: "You can go on as planned: Nc3 and Bd2, and then you castle on the queenside.",
    also: "After 4…b6 the same moves are good.",
  },
  "center-game-d5": {
    ...TAKE_FREE,
    why: { Nc3: "The pawn on e5 is free: nothing defends it." },
  },

  // French Defense.
  "french-nf3": {
    standard: "Your d5 works here too: it attacks e4. After 3.e5 go on with 3…c5.",
    burl: "Same move, d5. If they push to e5, you play c5.",
    mila: "You can play d5 as you know it, and it attacks e4. If White pushes to e5, c5 is a good answer.",
    also: "After 2.Nc3 the same answer is right.",
  },
  "french-e5": {
    standard: "Attack the pawn chain with c5: the pawn on d4 holds up e5. Then Nc6 and Qb6 attack d4 again.",
    burl: "The pawn on e5 stands on the one on d4. So hit d4. First c5, then Nc6 and Qb6.",
    mila: "With c5 you attack the pawn on d4, which protects e5. Then Nc6 and Qb6 attack it again.",
    careful: "If White plays 3.e5 instead of 3.Nc3, don't play 3…Nf6: 4.exf6 takes the knight. Attack the center with 3…c5.",
    avoid: "Not {san}: 4.exf6 takes the knight.",
  },
  "french-exd5": {
    standard: "Take back with the pawn. That opens the way for your bishop on c8, and the position is even.",
    burl: "Pawn takes back. And your bishop on c8 can finally get out.",
    mila: "Take back with the pawn. Your bishop on c8 is free now, and you can bring out all your pieces easily.",
    careful: "If White plays 3.exd5 instead of 3.Nc3, don't play 3…Nf6: 4.dxe6 leaves you a pawn down. Take back with 3…exd5.",
    avoid: "Not {san}: 4.dxe6 follows, and you are a pawn down.",
  },
  "french-bc4": {
    standard: "Play d5: it attacks the bishop and the pawn on e4. After 3.exd5 exd5 the bishop has to move again.",
    burl: "The bishop stands right where d5 hits it. Play d5.",
    mila: "This is a great moment for d5, because it attacks the bishop too. After 3.exd5 exd5 it has to move again.",
  },
  "french-e5-early": {
    standard: "White went to e5 early. Play c5 so that d4 is not so easy, then Nc6 attacks e5.",
    burl: "That pawn went far ahead. Play c5, then Nc6, and it's attacked.",
    mila: "With c5 you take space and make d4 harder for White. Next comes Nc6, and the pawn on e5 is attacked.",
  },

  // Caro-Kann Defense.
  "caro-kann-nf3": {
    standard: "Your d5 works here too: it attacks e4, and the pawn on c6 supports it.",
    burl: "Same move, d5. That's what c6 was for.",
    mila: "You can play d5 as you know it. It attacks e4, and your pawn on c6 supports it.",
    also: "After 2.Nc3 the same answer is right.",
  },
  "caro-kann-e5": {
    standard: "Bring out the bishop to f5 first, then play e6. Behind the pawn on e6 it would be shut in.",
    burl: "First the bishop to f5, then e6. The other way round it stays at home.",
    mila: "Your bishop can come out to f5 now. After that you play e6, and it isn't shut in.",
  },
  "caro-kann-bc4": {
    standard: "Play d5: it attacks the bishop and the pawn on e4. After 3.exd5 cxd5 the bishop has to move again.",
    burl: "The bishop stands right where d5 hits it. Play d5.",
    mila: "This is a great moment for d5, because it attacks the bishop too. After 3.exd5 cxd5 it has to move again.",
  },
  "caro-kann-exd5": {
    standard: "Take back with the c-pawn: that keeps a pawn in the center. Then Nc6 and Nf6.",
    burl: "The c-pawn takes back. The center stays yours, and the knight gets c6.",
    mila: "Take back with your c-pawn, so a pawn stays in the center. Your knight can also go to c6 now.",
  },

  // Scandinavian Defense.
  "scandinavian-e5": {
    standard: "White closes the center. Bring out the bishop to f5 first, then play e6 and c5.",
    burl: "They pushed past you. Bishop to f5 first, then e6. Not the other way round.",
    mila: "Your bishop can come out to f5 now. After that you play e6 and c5, and it isn't shut in.",
  },
  "scandinavian-nf3": {
    standard: "Go on with Nf6. After 5.d4 Bf5 you are back in the lesson.",
    burl: "Nothing changes. Nf6 now, Bf5 next.",
    mila: "You can go on with Nf6 and Bf5. White often plays d4 a move later, and then you know the position.",
  },
  "scandinavian-nc3": {
    standard: "Push the pawn to d4: it attacks the knight and takes space. Then support it with e5.",
    burl: "The knight stands where your pawn can hit it. Push d4, and it has to move.",
    mila: "Your pawn can go to d4 and attack the knight. When it moves away, e5 gives you a strong center.",
  },
  "scandinavian-nf3-early": {
    standard: "White left e4 without a defender, so take it. Your pawn attacks the knight on f3. After 3.Ng5 defend it with 3…Bf5.",
    burl: "They forgot e4. Take it, and the knight is attacked as well. If it goes to g5, play Bf5.",
    mila: "Nothing defends e4, so you can take the pawn, and yours attacks the knight on f3. After 3.Ng5, Bf5 protects it.",
    why: { Nf6: "Nothing defends the pawn on e4, and taking it attacks the knight as well.", c6: "Nothing defends the pawn on e4, and taking it attacks the knight as well.", e6: "Nothing defends the pawn on e4, and taking it attacks the knight as well." },
  },
  "scandinavian-bd2": {
    standard: "The bishop on d2 looks at your queen through the knight, so give her a way back: c6 opens c7 and d8 and guards d5.",
    burl: "That bishop looks at your queen, and the knight in between can jump. Play c6, and she has a way home.",
    mila: "When the knight on c3 moves, the bishop attacks your queen. With c6 she has a safe way back to c7.",
    careful: "If White plays 5.Bd2 instead of 5.Nf3, don't play 5…Bf5 yet: 6.Qf3 attacks b7 and your bishop at the same time. Play 5…c6 first.",
    avoid: "Not {san} yet: 6.Qf3 attacks b7 and your bishop at the same time.",
  },

  // London System.
  "london-nc6": {
    standard: "Your setup stays the same: e3, Nf3, Bd3 and castling. Black's knight on c6 blocks the c-pawn, so c5 won't come soon.",
    burl: "Same plan. e3, Nf3, Bd3, castle.",
    mila: "You can play the moves you know: e3, Nf3, Bd3 and castling. They fit here just as well.",
    also: "After 2…e6 the same move is right.",
  },
  "london-nf6": {
    standard: "Your setup doesn't need a pawn on d5: play Bf4, then e3, Nf3 and castling.",
    burl: "Different move, same plan. Bf4, e3, Nf3, castle.",
    mila: "You can play Bf4 here too, and then e3, Nf3 and castling. That is the nice thing about this setup.",
    also: "After 1…e6 the same setup works.",
  },
  "london-e5": {
    standard: "The pawn on e5 has no defender, so take it. After 2…Nc6 3.Nf3 Qe7 play 4.Nc3 and let the pawn go back if Black wants it.",
    burl: "Free pawn on e5. Take it. If they attack it, play Nf3 and bring out your pieces.",
    mila: "Nothing defends the pawn on e5, so you can take it. After 2…Nc6, 3.Nf3 protects it and brings out a piece.",
    careful: "If Black plays 1…e5 instead of 1…d5, don't play 2.Bf4: 2…exf4 takes the bishop. Take the pawn with 2.dxe5.",
    avoid: "Not {san}: 2…exf4 takes the bishop.",
    why: { c3: "The pawn on e5 is free: nothing defends it.", e3: "The pawn on e5 is free: nothing defends it." },
  },
  "london-bf5": {
    standard: "Play e3 as usual. The bishop has left b7 alone, so c4 and Qb3 come next: she attacks b7 and d5.",
    burl: "The bishop left b7 behind. e3 first, then c4 and the queen to b3.",
    mila: "You can play e3 as usual. Then c4 and Qb3 are strong, because the bishop no longer protects b7.",
  },

  // Colle System.
  "colle-nc6": {
    standard: "Your e3 is still right. Black's knight blocks the pawn on c7, so attack d5 with c4 next. Then come Nc3, Bd3 and castling.",
    burl: "Same start, e3. Then c4 hits d5, since their own c-pawn is stuck behind the knight.",
    mila: "You can play e3 here too. After that c4 is strong, because Black's c-pawn is blocked and can't help d5.",
    also: "After 2…e6 the same move is right.",
  },
  "colle-nf6": {
    standard: "Your setup doesn't need a pawn on d5: play Nf3, then e3, Bd3 and castling.",
    burl: "Different move, same plan. Nf3, e3, Bd3, castle.",
    mila: "You can play Nf3 here too, and then e3, Bd3 and castling. That is the nice thing about this setup.",
    also: "After 1…e6 the same setup works.",
  },
  "colle-e5": {
    standard: "The pawn on e5 has no defender, so take it. After 2…Nc6 3.Nf3 Qe7 play 4.Nc3 and let the pawn go back if Black wants it.",
    burl: "Free pawn on e5. Take it. If they attack it, play Nf3 and bring out your pieces.",
    mila: "Nothing defends the pawn on e5, so you can take it. After 2…Nc6, 3.Nf3 protects it and brings out a piece.",
    careful: "If Black plays 1…e5 instead of 1…d5, don't play 2.Nf3: 2…e4 chases your knight. Take the pawn with 2.dxe5.",
    avoid: "Not {san}: 2…e4 chases your knight, and you could have had that pawn.",
    why: { c3: "The pawn on e5 is free: nothing defends it.", e3: "The pawn on e5 is free: nothing defends it." },
  },
  "colle-bf5": {
    standard: "Play e3, then Bd3: Black's bishop took the diagonal your own bishop wants, so you offer a trade. Then you castle.",
    burl: "Their bishop took the good diagonal. e3, then Bd3, and trade it.",
    mila: "You can play e3 as usual. Then Bd3 offers a trade, and after castling your king is safe.",
    also: "After 4.Bd3 Bxd3 5.Qxd3 Nf6 play 6.Qb5+: it attacks b7 as well.",
  },

  // Torre Attack.
  "torre-g6": {
    standard: "Bg5 is still right. With no pawn on d5, Nbd2 and e4 come next, and you have two pawns in the center.",
    burl: "Same bishop move. Then Nbd2 and e4, since no pawn on d5 stops it.",
    mila: "You can play Bg5 as planned. After Nbd2 the pawn can go to e4, and you have a lovely center.",
    also: "After 2…d6 the same moves are good.",
  },
  "torre-d5": {
    standard: "Your setup stays the same: Bg5, then e3, Bd3, Nbd2 and castling.",
    burl: "Same plan. Bg5, e3, Bd3, castle.",
    mila: "You can play the moves you know: Bg5, e3 and Bd3, then castling. They fit here just as well.",
  },
  "torre-nc6": {
    standard: "Stay with your setup: Bg5, then e3, Nbd2 and c3.",
    burl: "The knight stands in front of its own c-pawn. You don't mind. Bg5, e3, Nbd2.",
    mila: "You can stay with your setup: Bg5 now, then e3, Nbd2 and c3.",
    also: "3.d5 is right too, and sharper: it attacks the knight at once.",
  },

  // Trompowsky Attack.
  "trompowsky-g6": {
    standard: "The knight still guards e4, so prepare the pawn move with Nd2. Next comes e4, with two pawns in the center.",
    burl: "e4 isn't ready yet, their knight guards it. Nd2 first, then e4.",
    mila: "You need one more move before e4, and Nd2 is the one. Then your pawn can go to e4 safely.",
    careful: "If Black plays 2…g6 instead of 2…e6, don't play 3.e4: the bishop on g5 isn't pinning anything, and 3…Nxe4 takes the pawn. Prepare it with 3.Nd2.",
    avoid: "Not {san}: the knight isn't pinned, and 3…Nxe4 takes the pawn.",
  },
  "trompowsky-d5": {
    standard: "Black guards e4 twice, so e4 has to wait. Build up with e3, Nd2, Bd3 and castling.",
    burl: "Pawn and knight guard e4. Leave it for now. e3, Nd2, Bd3, castle.",
    mila: "The pawn can't go to e4 yet, because Black guards it twice. Play e3, and then come Nd2, Bd3 and castling.",
    careful: "If Black plays 2…d5 instead of 2…e6, don't play 3.e4: 3…dxe4 takes the pawn. Build up with 3.e3.",
    avoid: "Not {san}: 3…dxe4 takes the pawn.",
  },
  "trompowsky-be7": {
    standard: "The knight isn't pinned anymore, but it can be chased: push e5. After 4…Nd5 trade bishops, and you have more space.",
    burl: "Push e5 and the knight has to go. Then trade the bishops.",
    mila: "Your pawn can go to e5 and attack the knight. After 4…Nd5 you trade bishops, and you have more room.",
    also: "After 4…Nd5 5.Bxe7 Qxe7 chase the knight once more with 6.c4.",
    careful: "If Black plays 3…Be7 instead of 3…h6, don't play 4.Bxf6: nobody attacks your bishop. Push with 4.e5.",
    avoid: "Not {san}: nobody attacks your bishop, and you can chase the knight instead.",
  },
  "trompowsky-h6": {
    standard: "Your bishop is attacked, so take the knight. Black has to take back with a pawn, and then two pawns stand on the f-file.",
    burl: "They attack your bishop. Take the knight with it. Now they have two pawns on one file.",
    mila: "Your bishop is attacked, so trade it for the knight. Black takes back with a pawn and gets doubled pawns.",
    careful: "If Black plays 2…h6 instead of 2…e6, don't play 3.e4: 3…hxg5 takes the bishop. Take the knight with 3.Bxf6.",
    avoid: "Not {san}: 3…hxg5 takes the bishop.",
  },
  "trompowsky-ne4": {
    standard: "The knight attacks your bishop, so go back to f4. The knight can't stay on e4 for long: Bd3 or f3 will chase it.",
    burl: "The knight came at your bishop. Step back to f4. That knight will have to move again.",
    mila: "Your bishop is attacked, and f4 is a good square for it. Later you can chase the knight away from e4.",
  },

  // Réti Opening.
  "reti-dxc4": {
    standard: "Play e3: your bishop attacks the pawn on c4 now, and next it takes it back.",
    burl: "They took the pawn. e3, and your bishop takes it back next move.",
    mila: "With e3 your bishop looks at the pawn on c4. Next move you take it back, and a piece is out already.",
    also: "If Black holds the pawn with 3…b5, play 4.a4: it attacks its only defender.",
  },
  "reti-nf6": {
    standard: "Trade on d5: Black has to take back with a piece, and no black pawn is left on d5. Then e4 chases the knight and takes the center.",
    burl: "Take on d5. The knight takes back, and then e4 kicks it.",
    mila: "You can take on d5 here. After 3…Nxd5, 4.e4 attacks the knight, and the center is yours.",
    careful: "If Black plays 2…Nf6 instead of 2…e6, don't play 3.g3 yet: Black takes on c4, and your chance to get the center is gone. Play 3.cxd5.",
    avoid: "Not {san} yet: Black takes on c4, and your chance to get the center is gone.",
  },
  "reti-d4": {
    standard: "The pawn on d4 takes space, but your setup still fits: g3, Bg2, d3 and castling. Later e3 attacks that pawn.",
    burl: "Let the pawn stand there. g3, Bg2, d3, castle. Later you hit it with e3.",
    mila: "You can go on with g3, Bg2, d3 and castling. The pawn on d4 can be attacked with e3 a little later.",
  },
  "reti-c6": {
    standard: "Play e3: it protects the pawn on c4. Then b3 and Bb2 as in the lesson.",
    burl: "The pawn on c4 needs a guard. e3 opens the way for the bishop. Then b3, Bb2.",
    mila: "With e3 your bishop protects the pawn on c4. After that come b3 and Bb2, as you know them.",
  },

  // Queen's Gambit.
  "queens-gambit-dxc4": {
    standard: "Play e3: your bishop attacks the pawn on c4 now, and next it takes it back.",
    burl: "They took it. e3, and your bishop gets the pawn back.",
    mila: "With e3 your bishop looks at the pawn on c4. Next move you take it back, and a piece is out already.",
    also: "If Black holds the pawn with 3…b5, play 4.a4: it attacks its only defender.",
  },
  "queens-gambit-nf6": CENTER_FREE,
  "queens-gambit-c6": {
    standard: "Nf3 brings out a piece and guards e5. After 3…Nf6 go on with 4.Nc3.",
    burl: "They built a solid wall. Bring out your pieces. Nf3, then Nc3.",
    mila: "You can calmly bring out your pieces here: Nf3 now, and Nc3 after 3…Nf6.",
  },

  // Catalan Opening.
  "catalan-g6": {
    standard: "Your setup stays the same: g3, Bg2, Nf3 and castling. The knight goes to c3, and with the pawn on d4 you have more space.",
    burl: "Same plan. g3, Bg2, Nf3, castle.",
    mila: "You can play your setup here too: g3, Bg2, Nf3 and castling. It works against many moves of Black's.",
    also: "After 2…d6 the same setup works.",
  },
  "catalan-d5": CENTER_FREE,

  // English Opening.
  "english-nc6": {
    standard: "Your next moves stay the same: Nf3 attacks e5, then g3 and Bg2.",
    burl: "Knights in a different order. You play Nf3, g3, Bg2.",
    mila: "You can go on with Nf3, and it attacks e5. After 3…Nf6 4.g3 you are back in the lesson.",
    also: "After 2…d6 the same moves are good.",
  },
  "english-bc5": {
    standard: "Play e3: it shuts out the bishop on c5 and prepares d4, which then attacks it.",
    burl: "The bishop aims at f2. Shut it out with e3. Then comes d4, and it has to move again.",
    mila: "With e3 the bishop on c5 runs into a wall. Next you can play d4 and attack it.",
  },
  "english-bb4": {
    standard: "Black wants to take your knight on c3. Nd5 moves it to the center and attacks the bishop.",
    burl: "The bishop came for your knight. Jump to d5, and now the bishop is attacked.",
    mila: "Your knight can jump to d5: it stands well in the center there, and it attacks the bishop on b4.",
  },
  "english-c6": {
    standard: "Nf3 attacks e5, and Black's pawn on c6 takes the best square from the knight that would defend it. After 3…d6 play 4.d4.",
    burl: "That pawn stands where their knight wants to be. Attack e5 with Nf3.",
    mila: "Nf3 attacks the pawn on e5, and Black can't defend it with a knight on c6. After 3…d6 you can play 4.d4.",
  },

  // Bird Opening.
  "bird-nc6": {
    standard: "Your setup stays the same: e3, then Be2, castling, b3 and Bb2.",
    burl: "Same plan. e3, Be2, castle, b3, Bb2.",
    mila: "You can play the moves you know: e3, Be2 and castling, then b3 and Bb2.",
    also: "After 2…Bf5, 2…e6 or 2…Bg4 the same move is right.",
  },
  "bird-e6": {
    standard: "Your setup doesn't need a pawn on d5: play Nf3, then e3, b3 and Bb2.",
    burl: "Different move, same plan. Nf3, e3, b3, Bb2.",
    mila: "You can play Nf3 here too, and then e3, b3 and Bb2. They fit here just as well.",
  },
  "bird-e5": {
    standard: "Take the pawn on e5. After 2…d6 3.exd6 Bxd6 play 4.Nf3 at once: Black threatens mate, starting with a queen check on h4.",
    burl: "They offer a pawn. Take it. Then Nf3 before anything else, because their queen wants to come to h4.",
    mila: "You can take the pawn. After 2…d6 3.exd6 Bxd6 remember 4.Nf3: it keeps the queen away from h4.",
    careful: "If Black plays 1…e5 instead of 1…d5, don't play 2.Nf3: 2…e4 chases your knight. Take the pawn with 2.fxe5.",
    avoid: "Not {san}: 2…e4 chases your knight, and you could have had that pawn.",
  },

  // Blackmar-Diemer Gambit.
  "blackmar-diemer-e6-early": {
    standard: "Black doesn't take, so protect e4 with Nc3.",
    burl: "They didn't take the pawn. Then guard it. Nc3.",
    mila: "Black didn't take, so your pawn needs protection. Nc3 gives it, and a piece is out.",
  },
  "blackmar-diemer-f5": {
    standard: "Your f3 is still right. After 4…exf3 5.Nxf3 the pawn on f5 has weakened Black's king, and Bc4 aims at it.",
    burl: "They hold the pawn with another pawn. Play f3 anyway. Their king has fewer guards now.",
    mila: "You can play f3 here too. The pawn on f5 opened lines to Black's king, and your bishop gets a good square on c4.",
  },
  "blackmar-diemer-bf5": {
    standard: "Chase the bishop with g4 first. When it goes back to g6, Bg2 attacks the pawn on e4.",
    burl: "The bishop guards e4. Chase it with g4, then Bg2 looks at that pawn.",
    mila: "With g4 you attack the bishop that protects e4. After that, Bg2 attacks the pawn, too.",
  },
  "blackmar-diemer-nf6": {
    standard: "Push the pawn to e5: it attacks the knight and takes space. Then Nf3, Bd3 and castling.",
    burl: "The knight stands where your pawn can hit it. Push e5. Then Nf3, Bd3.",
    mila: "Your pawn can go to e5 and attack the knight. You have more room, and Nf3 and Bd3 come next.",
    why: { Nc3: "Your pawn can attack the knight at once.", f3: "Your pawn can attack the knight at once." },
  },
  "blackmar-diemer-e6": {
    standard: "Bg5 pins the knight that guards Black's kingside. Then comes Bd3, and both bishops look at that side.",
    burl: "You gave a pawn, so be quick. Bg5 pins the knight, then Bd3.",
    mila: "With Bg5 you pin the knight that protects the kingside. Then Bd3 brings one more piece toward the king.",
    also: "After 6…Be7 7.Bd3 Nc6 wait with castling: 8.O-O Nxd4 9.Nxd4 Qxd4+ wins a pawn with check.",
    careful: "If Black plays 5…e6 instead of 5…Bg4, don't play 6.h3: there is no bishop on g4 to chase. Play 6.Bg5.",
    avoid: "Not {san}: there is no bishop on g4 to chase.",
  },

  // Modern Defense.
  "modern-nf3": {
    standard: "Your setup stays the same: Bg7, d6, then a6 and b5.",
    burl: "Same plan. Bg7, d6, a6, b5.",
    mila: "You can play the moves you know: Bg7, d6 and a6. White often plays d4 a move later.",
    also: "After 2.d4 Bg7 3.Nf3 go on with 3…d6.",
  },
  "modern-bc4": {
    standard: "Bg7 is still right. Then e6 shuts out the bishop on c4, and d5 attacks it.",
    burl: "The bishop aims at f7. Bg7 first, then e6 and it sees nothing.",
    mila: "You can go on with Bg7. After that, e6 protects f7, and d5 comes with an attack on the bishop.",
    also: "After 3.Qf3, which threatens mate on f7, play 3…e6.",
  },
  "modern-e5": {
    standard: "Attack the far pawn at once with d6. After 4.exd6 Qxd6 your bishop on g7 looks at d4.",
    burl: "That pawn stands in front of your bishop. Attack it with d6.",
    mila: "With d6 you attack the pawn on e5. When it is gone, your bishop on g7 has a free view again.",
  },

  // Latvian Gambit.
  "latvian-exf5": {
    standard: "Push the pawn to e4: it attacks the knight, and it has to leave f3. Then Nf6 and d5.",
    burl: "Leave the pawn on f5. Push e4, and the knight has to go.",
    mila: "Your pawn can go to e4 and attack the knight. After that, Nf6 and d5 give you a good center.",
    avoid: "Not {san}: your queen comes out too early, and after 4.Nc3 the knight can chase her from d5.",
  },
  "latvian-bc4": {
    ...ATTACK_E4,
    avoid: "Not {san}: with the pawn gone from f7, the bishop on c4 looks at g8, and you can't castle.",
    why: { Qf6: "Not {san}: the queen takes your own knight's square, and after 3.Nc3 the white knight can chase her from d5." },
  },
  "latvian-nc3": {
    standard: "White defends e4 but doesn't take on e5. Nf6 brings out a piece and attacks e4 a second time.",
    burl: "They guard e4. Attack it once more. Nf6.",
    mila: "Nf6 brings out your knight and attacks e4 a second time. That is just what you need here.",
    careful: "If White plays 3.Nc3 instead of 3.Nxe5, don't play 3…Qf6: 4.Nd5 attacks your queen and c7. Play 3…Nf6. After 3.exf5 the queen stays at home too.",
    avoid: "Not {san}: 4.Nd5 attacks your queen and c7.",
  },
  "latvian-d4": {
    ...TAKE_D4,
    careful: "If White plays 2.d4 or 2.Bc4 instead of 2.Nf3, don't play 2…f5: it only opens the way to your king. Play 2…exd4 or 2…Nf6.",
    avoid: "Not {san}: 3.exf5 takes the pawn, and the queen can give a check on h5.",
    why: { Qf6: "Not {san}: after 3.dxe5 Qxe5 your queen stands alone in the center, and 4.Nf3 chases her." },
  },
  "latvian-d3": {
    standard: "White plays quietly, so simply defend e5 with Nc6 and bring out your pieces.",
    burl: "They play it slow. Guard e5 with Nc6 and bring out your pieces.",
    mila: "White gives you time here. Nc6 protects e5, and then Nf6 and Be7 bring you close to castling.",
  },

  // Dutch Defense.
  "dutch-bf4": {
    standard: "Your next moves stay the same: Nf6, e6, Be7 and castling. The knight on f6 guards e4.",
    burl: "Same plan. Nf6, e6, castle.",
    mila: "You can play the moves you know: Nf6 and e6, then Be7 and castling.",
    also: "After 2.Nf3 or 2.e3 the same move is right.",
  },
  "dutch-c4": {
    standard: "Nf6 is still right: it guards e4. Then come e6, Be7 and castling.",
    burl: "Same move, Nf6. Then e6, Be7, castle.",
    mila: "You can go on with Nf6 and e6. After Be7 you castle, and your king is safe.",
  },
  "dutch-nc3": {
    standard: "White wants e4 next. Play d5: now two pawns guard that square.",
    burl: "They want e4. Put a second pawn on it with d5.",
    mila: "White can play e4 next, and d5 stops it. Now two of your pawns guard that square.",
  },

  // Old Indian Defense.
  "old-indian-bf4": {
    standard: "Play d6: it keeps the bishop out of e5, and later your own pawn can go there.",
    burl: "The bishop looks at e5. Play d6, and a pawn guards that square.",
    mila: "You can play d6 as you know it. It guards e5 against the bishop, and your knight comes to d7 next.",
    also: "The same answer is good after 2.e3.",
  },
  "old-indian-nf3": {
    standard: "Go on with d6, Nbd7 and e5. If White plays c4 later, you are back in the lesson.",
    burl: "Same moves, different order. d6, Nbd7, e5.",
    mila: "Nothing changes for you: d6, Nbd7 and then e5. White often plays c4 a move later.",
  },
  "old-indian-nc3": STOP_E4,
  "old-indian-dxe5": {
    standard: "Take back with the pawn. After 5.Qxd8+ Kxd8 the queens are gone, so your king is safe in the middle. If White attacks e5 with 6.Nf3, 6…Nbd7 guards it.",
    burl: "Take back. They'll trade queens and your king takes. No queens, no danger.",
    mila: "Take back with the pawn. If White trades queens, your king takes back, and without queens it is safe there.",
    careful: "If White plays 4.dxe5 instead of 4.Nf3, don't play 4…Nbd7: 5.exf6 takes the knight. Take back with 4…dxe5.",
    avoid: "Not {san}: 5.exf6 takes the knight.",
  },

  // Budapest Gambit.
  "budapest-bf4": {
    standard: "The gambit needs a pawn on c4. Here play d5, and then c5 attacks White's center.",
    burl: "No pawn on c4, no gambit. Play d5, then c5.",
    mila: "Your e5 only works after c4. Here d5 gives you a solid center, and c5 comes next.",
    also: "After 2.e3 the same answer is good.",
    careful: "If White plays 2.Bf4 instead of 2.c4, don't play 2…e5: 3.dxe5 takes the pawn, and the bishop defends it. Play 2…d5.",
    avoid: "Not {san}: 3.dxe5 takes the pawn, and the bishop on f4 defends it.",
  },
  "budapest-nf3": {
    standard: "White's knight guards e5, so no gambit here. Play d5, and after 3.c4 defend it with 3…e6.",
    burl: "Their knight guards e5. Forget the gambit and play d5.",
    mila: "White's knight guards e5 now, so the gambit has to wait. With d5 you get a solid center.",
    careful: "If White plays 2.Nf3 instead of 2.c4, don't play 2…e5: 3.Nxe5 takes the pawn. Play 2…d5.",
    avoid: "Not {san}: 3.Nxe5 takes the pawn.",
  },
  "budapest-nc3": {
    ...STOP_E4,
    careful: "If White plays 2.Nc3 instead of 2.c4, don't play 2…e5: 3.dxe5 takes the pawn. Stop e4 with 2…d5.",
    avoid: "Not {san}: 3.dxe5 takes the pawn.",
  },
  "budapest-nf3-late": {
    standard: "Nc6 attacks e5 a second time. After 5.Bf4 you are back in the lesson.",
    burl: "Same move. Nc6, and two knights look at e5.",
    mila: "You can go on with Nc6, and now two knights attack the pawn on e5. White usually defends it with Bf4.",
  },

  // Nimzo-Indian Defense.
  "nimzo-indian-bf4": E6_C5,
  "nimzo-indian-nf3": {
    standard: "Go on with e6. After 3.c4 give a check with 3…Bb4+: your bishop gets its square, and you castle soon.",
    burl: "Same move, e6. If c4 comes, Bb4 comes too. With check, even.",
    mila: "You can play e6 as you know it. After 3.c4, Bb4+ brings out your bishop with a check.",
  },
  "nimzo-indian-nc3": STOP_E4,

  // Queen's Indian Defense.
  "queens-indian-bf4": {
    standard: "Your setup stays the same: e6, b6 and Bb7. From there the bishop guards e4.",
    burl: "Same plan. e6, b6, Bb7.",
    mila: "You can play the moves you know: e6, b6 and Bb7. Your bishop then guards e4 from far away.",
    also: "The same moves are good after 2.e3.",
  },
  "queens-indian-nf3": {
    standard: "Go on with e6. After 3.c4 b6 you are back in the lesson.",
    burl: "Same moves, different order. e6, then b6.",
    mila: "Nothing changes for you: e6 now and b6 next. White often plays c4 a move later, and then you know the position.",
  },
  "queens-indian-nc3-early": STOP_E4,
  "queens-indian-nc3": {
    ...PIN_C3,
    careful: "If White plays 3.Nc3 instead of 3.Nf3, don't play 3…b6: 4.e4 gives White the whole center. Pin the knight with 3…Bb4.",
    avoid: "Not {san}: 4.e4 gives White the whole center.",
  },

  // Bogo-Indian Defense.
  "bogo-indian-bf4": E6_C5,
  "bogo-indian-nf3": {
    standard: "Go on with e6. After 3.c4 Bb4+ you are back in the lesson.",
    burl: "Same moves, different order. e6, and Bb4 with check when c4 comes.",
    mila: "Nothing changes for you: e6 now, and after 3.c4 the check on b4. Then you know the position.",
  },
  "bogo-indian-nc3-early": STOP_E4,
  "bogo-indian-nc3": PIN_C3,

  // Grünfeld Defense.
  "grunfeld-bf4": {
    standard: "Your setup works here too: g6, Bg7 and castling. After c4 you attack it with d5, as in the lesson.",
    burl: "Same plan. g6, Bg7, castle. When c4 comes, d5 comes.",
    mila: "You can play your usual moves here: g6, Bg7 and castling. If White plays c4, you answer d5.",
    also: "The same moves are good after 2.e3.",
  },
  "grunfeld-nf3": {
    standard: "Go on with g6 and Bg7. After 3.c4 Bg7 4.Nc3 comes your d5, as in the lesson.",
    burl: "Same moves, different order. g6, Bg7, and d5 once the knight is on c3.",
    mila: "Nothing changes for you: g6 and Bg7, and d5 when White has a knight on c3. White often plays c4 a move later.",
  },
  "grunfeld-nc3": STOP_E4,

  // Benoni Defense.
  "benoni-bf4": G6_C5,
  "benoni-nf3-early": {
    standard: "The Benoni works here too: c5 attacks d4. After 3.d5 go on with e6, and when White plays c4 you are back in the lesson.",
    burl: "Same move, c5. If they push to d5, play e6. Then c4 comes, and you know the rest.",
    mila: "You can play c5 just as you know it. After 3.d5 comes e6, and after 4.c4 you are back in your lesson.",
    also: "2…g6 is right too, and calmer: after 3.c4 play 3…c5.",
  },
  "benoni-nc3": STOP_E4,

  // Benko Gambit.
  "benko-bf4": G6_C5,
  "benko-nf3-early": {
    standard: "c5 attacks d4 here too. After 3.d5 play b5 at once, and after 4.c4 you have your Benko Gambit.",
    burl: "Same move, c5. If they push to d5, play b5. Then c4 comes, and you have your gambit.",
    mila: "You can play c5 just as you know it. After 3.d5 comes b5, and if White plays c4, it is your Benko Gambit again.",
    also: "2…g6 is right too, and calmer: after 3.c4 c5 4.d5 play 4…b5.",
  },
  "benko-nc3": STOP_E4,

  // Slav Defense.
  "slav-bf4": {
    standard: "Your setup works here too: Nf6, c6, and the bishop to f5 before e6.",
    burl: "Same plan. Nf6, c6, bishop to f5, then e6.",
    mila: "You can play the moves you know: Nf6 and c6, then your bishop comes to f5 before you play e6.",
    also: "The same moves are good after 2.e3.",
  },
  "slav-nf3": {
    standard: "Bring out the knight with Nf6. After 3.c4 c6 you are back in the lesson.",
    burl: "Different order, same position. Nf6 now, c6 when c4 comes.",
    mila: "You can play Nf6 first. White often plays c4 a move later, and after c6 you know the position.",
  },
  "slav-nc3-early": HOLD_E4,
  "slav-nc3": {
    standard: "Nf6 is still right: it defends d5. After 4.Nf3 you are back in the lesson.",
    burl: "The knights come in another order. You play Nf6.",
    mila: "You can go on with Nf6, and it protects d5. After 4.Nf3 you know the position again.",
  },

  // Semi-Slav Defense.
  "semi-slav-bf4": {
    standard: "Bring out the knight with Nf6. Then e6 and Bd6: your bishop offers a trade to the one on f4.",
    burl: "Nf6, then e6. Your bishop goes to d6 and offers theirs a trade.",
    mila: "You can play Nf6 and e6 as you know them. Then Bd6 offers to trade the bishops.",
    also: "The same moves are good after 2.e3.",
  },
  "semi-slav-nf3": {
    standard: "Bring out the knight with Nf6. After 3.c4 c6 you are back in the lesson.",
    burl: "Different order, same position. Nf6 now, c6 when c4 comes.",
    mila: "You can play Nf6 first. White often plays c4 a move later, and after c6 you know the position.",
  },
  "semi-slav-nc3-early": HOLD_E4,
  "semi-slav-nc3": {
    standard: "Nf6 is still right: it defends d5. After 4.Nf3 e6 you are back in the lesson.",
    burl: "The knights come in another order. You play Nf6, then e6.",
    mila: "You can go on with Nf6, and it protects d5. After 4.Nf3, e6 brings you back to the lesson.",
  },

  // Queen's Gambit Declined.
  "qgd-bf4": {
    standard: "Your e6 works here too. Then Bd6 offers a trade to White's best bishop.",
    burl: "Same move, e6. Then your bishop goes to d6 and offers a trade.",
    mila: "You can play e6 as you know it. Next comes Bd6, and White's strong bishop can be traded.",
    also: "The same answer is good after 2.e3.",
  },
  "qgd-nf3": {
    standard: "Bring out the knight with Nf6. After 3.c4 play 3…e6 as in the lesson, then Be7 and castling.",
    burl: "Different order, same setup. Nf6, and e6 when c4 comes.",
    mila: "You can play Nf6 first. White often plays c4 a move later, and then e6 gives you the setup you know.",
  },
  "qgd-nc3": HOLD_E4,

  // Queen's Gambit Accepted.
  "qga-bf4": {
    standard: "There is no pawn on c4 to take, so bring out your pieces: Nf6 and e6. Then c5 attacks d4 as in the lesson.",
    burl: "Nothing to take on c4. So Nf6, e6, and c5 against d4.",
    mila: "White offers no pawn this time, so bring out your knight. After e6 you can attack d4 with c5.",
    also: "The same moves are good after 2.e3.",
  },
  "qga-nf3": {
    standard: "Bring out the knight with Nf6. After 3.c4 dxc4 you are back in the lesson.",
    burl: "Nothing to take yet. Nf6 now. When c4 comes, take it.",
    mila: "You can play Nf6 first. White often plays c4 a move later, and after dxc4 you know the position.",
  },
  "qga-nc3-early": HOLD_E4,
  "qga-e4": {
    standard: "White has two pawns in the center, so attack them at once with e5. After 4.Nf3 exd4 your pieces come out easily.",
    burl: "A big center. Hit it right away with e5.",
    mila: "With e5 you attack White's center right away. After 4.Nf3 exd4 your bishops can come out easily.",
    also: "4.dxe5 Qxd1+ 5.Kxd1 trades queens, and White's king can't castle anymore.",
  },
  "qga-nc3": {
    standard: "Nf6 is still right: it guards e4 and brings out a piece.",
    burl: "Same move. Nf6, and e4 is guarded.",
    mila: "You can go on with Nf6. It guards e4, and White has to spend a move to win back the pawn on c4.",
  },

  // Tarrasch Defense.
  "tarrasch-bf4": {
    standard: "Your c5 works here too: it attacks d4. Then Nc6 attacks it again.",
    burl: "Same idea. c5 against d4, then Nc6.",
    mila: "You can play c5 right away, and it attacks the pawn on d4. Next, Nc6 attacks it again.",
    also: "The same answer is good after 2.e3.",
  },
  "tarrasch-nf3-early": {
    standard: "Go on with e6. After 3.c4 c5 you have the setup from the lesson.",
    burl: "Same moves, different order. e6, and c5 when c4 comes.",
    mila: "Nothing changes for you: e6 now and c5 next. White often plays c4 a move later.",
  },
  "tarrasch-nc3": HOLD_E4,
  "tarrasch-nf3": {
    standard: "White didn't take on d5, so take on d4. After 5.Nxd4 e5 your pawn attacks the knight.",
    burl: "They didn't take, so you do. Take on d4, then e5 hits the knight.",
    mila: "White left the pawns alone, so you can take on d4. After 5.Nxd4, e5 attacks the knight and takes space.",
  },

  // Albin Countergambit.
  "albin-bf4": {
    standard: "The gambit needs a pawn on c4. Here bring out the knight with Nf6, and then c5 attacks d4.",
    burl: "No pawn on c4, no gambit. Play Nf6, then c5.",
    mila: "Your e5 only works after c4. Here Nf6 brings out a piece, and c5 comes next.",
    also: "After 2.Nc3 or 2.e3 the same answer is good.",
    careful: "If White plays 2.Bf4 instead of 2.c4, don't play 2…e5: 3.Bxe5 takes the pawn. Play 2…Nf6.",
    avoid: "Not {san}: 3.Bxe5 takes the pawn.",
  },
  "albin-nf3": {
    standard: "White's knight guards e5, so no gambit here. Play Nf6, and after 3.c4 defend d5 with 3…e6.",
    burl: "Their knight guards e5. Forget the gambit and play Nf6.",
    mila: "White's knight guards e5 now, so the gambit has to wait. With Nf6 you bring out a piece instead.",
    careful: "If White plays 2.Nf3 instead of 2.c4, don't play 2…e5: 3.Nxe5 takes the pawn. Play 2…Nf6.",
    avoid: "Not {san}: 3.Nxe5 takes the pawn.",
  },
  "albin-nc3": {
    standard: "White brought out a knight instead of taking on e5, so take on c4. After 4.dxe5 Qxd1+ the queens are gone, and Nc6 attacks e5 next.",
    burl: "They didn't take, so you do. Take on c4.",
    mila: "White didn't take on e5, so you can take on c4. If the queens are traded, Nc6 attacks e5 next.",
  },
  "albin-e3": {
    standard: "Take on d4. After 4.exd4 both your bishops can come out, and Nf6 and Bb4 are next.",
    burl: "Take on d4. When they take back, both your bishops can come out.",
    mila: "You can take on d4 here. After 4.exd4 your bishops can both come out, and Nf6 is next.",
    why: { Qd7: "Not {san}: the queen blocks your bishop, and the pawn on e5 is still attacked." },
  },
};
