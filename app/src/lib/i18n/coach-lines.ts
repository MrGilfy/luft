// The coaches' own lines for the situations of a game, all written beforehand. A line is said whole,
// as it is spoken, never put together from parts. {p} is the only thing that changes: the kind of
// the piece ("knight"); the board shows which one.
//
// `when`: what must be true on the board (coach-truth.ts), for every line of a situation and for
// a single line; "strong" keeps praise for moves rated Excellent or better, "modest" is for those rated Good. The ids are stored with the games (which line was said where): a line keeps its
// id for good, a new one gets a new number.

import type { Trait } from "../coach-truth";

export interface CoachLine {
  id: number;
  text: string;
  when?: readonly Trait[];
}

export interface LineSet {
  when?: readonly Trait[];
  burl: readonly CoachLine[];
  mila: readonly CoachLine[];
}

const set = (when: readonly Trait[], burl: readonly CoachLine[], mila: readonly CoachLine[]): LineSet => ({ when, burl, mila });
const l = (id: number, text: string, ...when: Trait[]): CoachLine => (when.length ? { id, text, when } : { id, text });

export const COACH_LINES = {
  // You leave a piece that can be taken for free.
  hanging: set(["atOnce", "noGuard", "falls"], [
    l(1, "Count the guards on your {p}. Take your time, it's zero."),
    l(2, "They can just take your {p}. No trick, they just take it."),
    l(3, "Nobody's minding your {p}. I checked twice."),
    l(4, "They take your {p}, and you take nothing back. Bad deal."),
    l(5, "Your {p} has no guard. That's all there is to it."),
  ], [
    l(1, "Oh no, your {p} is left hanging now. They can take it for free."),
    l(2, "Nothing defends your {p} at the moment, so they can take it. That happens to everyone."),
    l(3, "Your {p} is unprotected, and the attack comes from far away. That's easy to miss.", "far"),
    l(4, "They can take your {p} now, and you can't take back. That one hurts."),
    l(5, "Ah, that's a pity. Your {p} was left alone, and they can take it."),
    l(6, "Your {p} needed a defender here. Without one, they can take it for free."),
  ]),
  // Your move lets them win one of your pieces.
  tactic: set([], [
    l(1, "They've got a trick now, and it ends with your {p} in their pocket.", "named", "falls"),
    l(2, "Look at what they can do next. Then look at your {p}.", "falls", "starts"),
    l(3, "It takes them one good move, and your {p} is gone.", "falls", "atOnce"),
    l(4, "That opens a door, and your {p} is standing right behind it.", "named", "falls", "starts"),
    l(5, "It isn't obvious yet, but your {p} is gone.", "later"),
    l(6, "They've got something here. It costs you material.", "general"),
    l(7, "That gives them a trick, and you're the one paying.", "general"),
  ], [
    l(1, "Ouch, that allows a fork. One piece attacks two of yours, and your {p} is lost.", "fork", "falls", "two"),
    l(2, "They have a fork now, and it costs your {p}. Forks are hard to see coming.", "fork", "falls", "starts"),
    l(3, "There's a pin in this position now, and sadly it costs you your {p}.", "pin", "falls", "starts"),
    l(4, "This allows a skewer, unfortunately. Your front piece has to move, and they win your {p}.", "skewer", "falls", "starts"),
    l(5, "They have a discovered attack now. One piece steps aside, and sadly you lose your {p}.", "discoveredAttack", "falls", "starts"),
    l(6, "They can remove the defender of your {p}, and then it's lost. That's a painful one.", "removesDefender", "falls", "starts"),
    l(7, "Your {p} has no safe square left, and they can win it now. That's hard.", "trapped", "falls", "starts"),
    l(8, "They have a strong reply now, and it wins your {p}. That's a pity.", "noMotif", "falls", "soon"),
    l(9, "What a shame about your {p}. They can win it by force now.", "noMotif", "falls"),
    l(10, "They have a strong reply now, and it costs you material. That's a pity.", "general"),
    l(11, "Oh, this gives them a good chance. They can win material now.", "general"),
  ]),
  // No tactic: their best reply takes a piece, and it suits them.
  replyTakes: set(["bestReply", "atOnce"], [
    l(1, "They take your {p} next, and they get the better end of it.", "wins"),
    l(2, "You're inviting them to take your {p}. They'll say yes."),
    l(3, "Now they take your {p}, and the whole thing tilts their way."),
    l(4, "Watch your {p}. It's about to be a very good trade for somebody else.", "wins"),
    l(5, "That puts your {p} on the menu."),
    l(6, "Taking your {p} is their best move now. You arranged that."),
  ], [
    l(1, "That's a tough one. They can take your {p} now, and it suits them better.", "wins"),
    l(2, "Your {p} can be taken now, and sadly the exchange is better for them.", "wins"),
    l(3, "They can take your {p} next, and your position gets harder to play. Exchanges are tricky."),
    l(4, "This gives them a good moment to take your {p}, and that's a pity."),
    l(5, "I'd have liked you to keep your {p}. Taking it is strong for them now."),
    l(6, "Unfortunately, they can take your {p} now and improve their position."),
  ]),
  // No tactic: their best reply attacks a piece.
  replyAttacks: set(["bestReply"], [
    l(1, "Next they go after your {p}, and you're the one running.", "mustRun"),
    l(2, "They hit your {p} next. There goes your turn.", "mustAnswer"),
    l(3, "Your {p} is about to get company."),
    l(4, "They'll chase your {p} now, and they get a free move out of it.", "mustAnswer"),
    l(5, "That gives them something to do. Unfortunately it's your {p}."),
    l(6, "Now they poke your {p}, and you have to deal with it.", "mustAnswer"),
  ], [
    l(1, "They can attack your {p} next. It's not lost, but it will need your help.", "mustAnswer", "stays"),
    l(2, "Your {p} will be under attack next, but you still have time to help it.", "stays"),
    l(3, "Oh, that gives them a good target. They can attack your {p} next."),
    l(4, "They get to attack your {p} and gain time. You can still look after it.", "mustAnswer", "stays"),
    l(5, "This lets them come after your {p}. That's annoying, but you can still answer it.", "stays"),
    l(6, "Hm, now they can attack your {p} and win some time with it.", "mustAnswer"),
  ]),
  // You leave a free piece of theirs standing.
  missedFree: set(["atOnce", "noGuard", "falls"], [
    l(1, "Their {p} was free. It still can't believe its luck."),
    l(2, "There was a {p} on the table with no owner. You left it there."),
    l(3, "You walked past a free {p}. Very polite."),
    l(4, "Their {p} had no guards at all. You let it live."),
    l(5, "You could've had their {p} for nothing. They won't offer twice.", "goneNext"),
    l(6, "Their {p} was sitting there, unguarded, looking the other way."),
  ], [
    l(1, "So close! Nothing defended their {p}, and you could have taken it for free."),
    l(2, "Their {p} was free to take here. A quick look for unprotected pieces helps find these."),
    l(3, "Their {p} was hanging, and taking it was safe. That would have been a nice gain."),
    l(4, "You could have taken their {p} for free. It was left alone there."),
    l(5, "Ah, what a pity. Their {p} was unprotected and yours to take."),
    l(6, "Their {p} was hanging, and your piece was far away from it. That's easy to miss.", "far"),
  ]),
  // You miss a way to win a piece.
  missedTactic: set([], [
    l(1, "There was a trick here worth a {p}. It's a quiet one, I'll give you that.", "named", "falls", "quiet"),
    l(2, "One move here wins their {p}. This wasn't the one.", "falls", "starts", "soon"),
    l(3, "Their {p} was in more trouble than it knew.", "falls"),
    l(4, "Something here wins a {p}. I'll wait.", "falls"),
    l(5, "There was a way to get their {p}. It doesn't announce itself.", "falls", "quiet"),
    l(6, "Their {p} looked safe here. It only looked that way.", "falls", "guarded"),
    l(7, "There was something for you here. You walked on.", "general"),
  ], [
    l(1, "So close! There was a fork here, and it would have won their {p}.", "fork", "falls"),
    l(2, "There was a lovely fork here: one move attacks two pieces and wins their {p}.", "fork", "falls", "starts", "two"),
    l(3, "There was a nice pin here, and it would have won you their {p}.", "pin", "falls"),
    l(4, "There was a beautiful skewer here: their front piece has to move, and their {p} falls.", "skewer", "falls", "starts"),
    l(5, "You had a discovered attack here that wins their {p}. Those are beautiful when they work.", "discoveredAttack", "falls", "starts"),
    l(6, "You could have removed the defender of their {p} and won it. That's a lovely trick.", "removesDefender", "falls", "starts"),
    l(7, "Their {p} had no safe square left here. It could have been yours, what a pity.", "trapped", "falls"),
    l(8, "There was a lovely way to win their {p} here.", "noMotif", "falls"),
    l(9, "Oh, you had a strong move here that wins their {p}.", "noMotif", "falls", "soon"),
    l(10, "So close! You could have won material here.", "general"),
    l(11, "There was a lovely chance here to win material.", "general"),
  ]),
  // A piece of yours was attacked, and you moved another one.
  needsHelp: set(["threatened", "otherPiece"], [
    l(1, "Your {p} was in trouble before this move. It still is.", "stillThreatened"),
    l(2, "That can wait. Your {p} couldn't.", "fallsAfter"),
    l(3, "You had a {p} to look after first."),
    l(4, "They were already after your {p}. That comes first."),
    l(5, "Your {p} was the one in trouble. You moved something else."),
  ], [
    l(1, "Your {p} was under attack and needed help first. Easy to forget with so much going on.", "busy"),
    l(2, "Your {p} was already under attack here, and it really needed your help first."),
    l(3, "Ah, your {p} needed you first. It was under attack before this move."),
    l(4, "They were attacking your {p}, so I'd have helped it first."),
    l(5, "Your {p} was in danger, and one move could have helped it. What a pity."),
    l(6, "That's a shame for your {p}. It was under attack and needed help before anything else."),
  ]),
  // Your good move takes a piece.
  takes: set([], [
    l(1, "You take the {p}. That'll do."),
    l(2, "There goes their {p}. I won't miss it."),
    l(3, "One less {p} to worry about."),
    l(4, "You wanted the {p}, you took the {p}. I like simple."),
    l(5, "Off goes the {p}. Good riddance."),
    l(6, "That {p} was in the way. Was."),
    l(7, "Their {p} is gone. Tidy."),
    l(8, "You help yourself to a {p}. Nobody stopped you."),
    l(9, "The {p} leaves the board. Your doing."),
    l(10, "That's their {p} in the box. Next."),
  ], [
    l(1, "Lovely, you took their {p}, and it was a good moment for it.", "strong"),
    l(2, "Taking the {p} works well for you here, nicely done.", "strong"),
    l(3, "Their {p} is off the board, and that makes your position better. I'm happy for you.", "strong"),
    l(4, "You took their {p} at the right time. I'm really pleased with this one.", "strong"),
    l(5, "That {p} was worth taking, and now it's off the board. Well played.", "strong"),
    l(6, "Yes, this works! Their {p} was there to take, and you took it.", "strong"),
    l(7, "Their {p} can't bother you anymore, because you took it."),
    l(8, "Good capture! Their {p} won't be part of their plans anymore.", "strong"),
    l(9, "Their {p} was within reach, and you took it. What a good eye.", "strong"),
    l(10, "That's a capture to feel good about. Their {p} is gone.", "strong"),
    l(11, "You captured their {p}. That's one {p} less on their side.", "modest"),
    l(12, "Their {p} is gone now, and you're the one who took it.", "modest"),
    l(13, "That {p} was theirs a moment ago. Now it's off the board.", "modest"),
    l(14, "You took the {p}, so it can't cause you any trouble from here.", "modest"),
    l(15, "Their {p} leaves the game here, and they have to manage without it.", "modest"),
    l(16, "This takes their {p} off the board, and the game gets a little simpler.", "modest"),
  ]),
  // Your good move takes back; {p}: their piece it takes.
  takesBack: set([], [
    l(1, "They took, you took. Fair's fair."),
    l(2, "You take back the {p}. Manners."),
    l(3, "And you take back. Where were we."),
    l(4, "They took something, so you took their {p}. That's the arrangement."),
    l(5, "You take back. The {p} knew the risks."),
    l(6, "That {p} didn't get far."),
    l(7, "They took, and it cost them a {p}."),
    l(8, "They started it. You took the {p}."),
    l(9, "That {p} took something of yours. Now it's gone too."),
    l(10, "An eye for an eye, and a {p} for whatever that was."),
  ], [
    l(1, "You had that square covered, so you could take back their {p}. That's good teamwork.", "covered", "strong"),
    l(2, "Good, you took back the {p} right away, and nothing was lost for free.", "strong"),
    l(3, "They captured, and you took their {p} in return. That's how pieces help each other."),
    l(4, "Taking back the {p} was right. Otherwise they would have won something for free."),
    l(5, "Nicely done, you had a guard there, so you could take back their {p}.", "covered", "strong"),
    l(6, "Their {p} captured, and your defender was ready for it. That worked really well.", "covered", "strong"),
    l(7, "You took back the {p} right away, so they don't get anything for free."),
    l(8, "Their {p} came to take something, and now it's off the board too."),
    l(9, "Good reply! Their {p} captured first, but you had the answer ready.", "strong"),
    l(10, "They captured first, and you took the {p} in return. That keeps things in order."),
  ]),
  // Your good move attacks a piece.
  attacks: set([], [
    l(1, "You're looking right at their {p} now. Let them worry."),
    l(2, "That hits their {p}. Their turn to have a problem.", "threat"),
    l(3, "Their {p} has to do something now. Good.", "threat"),
    l(4, "You attack the {p}. I'd be nervous, and I'm not a {p}."),
    l(5, "That bothers their {p}. Bothering is good."),
    l(6, "Now their {p} needs a plan.", "threat"),
    l(7, "Their {p} just got some attention. The wrong kind."),
    l(8, "You're knocking on their {p}'s door."),
    l(9, "Their {p} was having a quiet day. That's over."),
    l(10, "That {p} can't stay there for long.", "threat", "notPawn"),
  ], [
    l(1, "I really like this one. Your move attacks their {p}.", "strong"),
    l(2, "Their {p} is under attack now, nicely done.", "strong"),
    l(3, "You're attacking their {p} now, and that gives them something to solve. Well played.", "threat", "strong"),
    l(4, "This puts pressure on their {p}, and that's good for you."),
    l(5, "Great, your move does something useful: it attacks their {p}.", "strong"),
    l(6, "Attacking their {p} is a good idea here, and it keeps them busy.", "threat", "strong"),
    l(7, "Your move attacks their {p}, so they need to think about it next.", "threat"),
    l(8, "Their {p} is a target now, and that gives you something to play for."),
    l(9, "Now their {p} has to watch out for your piece."),
    l(10, "Well played! Their {p} can't feel safe anymore.", "threat", "strong"),
  ]),
  // Your good move brings a piece to safety.
  retreats: set([], [
    l(1, "Your {p} gets out of there. Smart {p}.", "strong"),
    l(2, "You move the {p} before they take it. That's the right order.", "strong"),
    l(3, "Out of the line of fire. Your {p} lives another day.", "safe"),
    l(4, "They wanted your {p}. They can keep wanting.", "safe"),
    l(5, "Your {p} was under attack, and now it isn't. Good work, that.", "safe", "strong"),
    l(6, "Stepping back isn't losing. Your {p} is fine now.", "safe", "backwards"),
  ], [
    l(1, "You kept your {p} safe from their attack. That was really well done.", "safe", "strong"),
    l(2, "What a relief, your {p} is out of danger.", "safe"),
    l(3, "Your {p} is safe now, and I'm glad you get to keep it.", "safe"),
    l(4, "Moving your {p} away was the right decision, since it was under attack.", "strong"),
    l(5, "Nice, you brought your {p} to safety in time.", "safe", "strong"),
    l(6, "They were attacking your {p}, and you kept it. Good for you.", "safe", "strong"),
  ]),
  // Your good move protects a piece.
  protects: set([], [
    l(1, "Now somebody's watching your {p}. Good.", "firstGuard"),
    l(2, "Your {p} has backup. Let them come."),
    l(3, "They can take your {p} now, but it'll cost them.", "costly"),
    l(4, "You guard the {p}. Boring, and exactly right.", "strong"),
    l(5, "Your {p} just got a bodyguard. Cheap, too.", "firstGuard"),
    l(6, "You look after your {p}. Half of chess is that."),
  ], [
    l(1, "Your {p} is protected now. If they take it, you can take back."),
    l(2, "Good move, your {p} is defended now, and I feel much better.", "strong"),
    l(3, "Your pieces are helping each other, and your {p} is protected."),
    l(4, "With a defender behind it, your {p} can stay where it is. That's good."),
    l(5, "That's lovely teamwork. One of your pieces guards your {p} now.", "strong"),
    l(6, "This guards your {p}, so they can't take it for free. Well done.", "strong"),
  ]),
  // They leave a piece you can take for free.
  theyHang: set(["atOnce", "noGuard", "falls"], [
    l(1, "They forgot about their {p}. I wouldn't remind them."),
    l(2, "Their {p} has nobody behind it. You know what to do."),
    l(3, "That's a {p} with no guard. Yours, if you want it."),
    l(4, "They left a {p} lying around. Finders keepers."),
    l(5, "Take a look at their {p}. Then take their {p}."),
    l(6, "Somebody over there lost track of a {p}."),
  ], [
    l(1, "Good news for you: their {p} is hanging, and you can take it."),
    l(2, "They left their {p} without a defender. You can take it for free."),
    l(3, "Their {p} is unprotected now, and this is your chance to take it."),
    l(4, "Oh, this is a nice chance. Nothing defends their {p}, so you can take it."),
    l(5, "You can take their {p} here, and they can't take back. That's a real gift."),
    l(6, "Their {p} was left alone, so there's something to win for you here."),
  ]),
  // They miss a way to win one of your pieces.
  theyMissed: set(["falls", "stillThere"], [
    l(1, "They could've had your {p}. They didn't look."),
    l(2, "Your {p} was in real trouble there. Don't tell it."),
    l(3, "They missed your {p}. I saw it, so somebody was awake."),
    l(4, "You got away with that one. Go and check on your {p}."),
    l(5, "That was your {p} on the edge of the table. It didn't fall."),
    l(6, "They had your {p}, and they went and did something else."),
  ], [
    l(1, "You had some luck there, they could have won your {p}. That's part of chess."),
    l(2, "Phew, that was close. They had a way to win your {p}."),
    l(3, "They could have won your {p} here. I'm glad they played something else."),
    l(4, "Your {p} was in danger for a moment, and thankfully it's still yours."),
    l(5, "Lucky you, your {p} is still here. They had a chance to win it."),
    l(6, "They missed a chance to win your {p}, and I'm relieved for you."),
  ]),
  // You castle.
  castles: set([], [
    l(1, "King's indoors. Now we can talk."),
    l(2, "You castle. The king gets a wall, the rook gets a job."),
    l(3, "You castle. First thing today the king agrees with."),
    l(4, "The king goes home and shuts the door. Wise king.", "strong"),
    l(5, "Castled. The king likes a quiet corner."),
  ], [
    l(1, "I'm always happy to see this. Your king is safer now.", "strong"),
    l(2, "Your king is safer now, and your rook joins the game. Well done.", "strong"),
    l(3, "With your king out of the middle, your rook can join in too. I love that.", "strong"),
    l(4, "Lovely, you castled, and your king has a safer place now.", "strong"),
    l(5, "Castling helps two pieces at once, your king and your rook. Good choice.", "strong"),
    l(6, "Your king left the middle, where attacks are most dangerous. That's time well spent.", "strong"),
    l(7, "Your king is tucked away now, and your rook can join in.", "modest"),
    l(8, "You castled, so your king is out of the middle and a little safer.", "modest"),
    l(9, "Your king has found a quieter place, and your rook is closer to the game.", "modest"),
    l(10, "One move for two pieces: your king gets shelter, and your rook wakes up.", "modest"),
    l(11, "Your king is out of the center now, where most of the trouble starts.", "modest"),
    l(12, "With your king tucked in the corner, your other pieces can get to work.", "modest", "short"),
  ]),
  /** The last piece between your king and a rook moved away. {p}: that piece. */
  allowsCastling: set([], [
    l(1, "Your {p} is out. Nothing stands between you and castling now."),
    l(2, "You can castle now. The {p} was the last thing in the way."),
    l(3, "First the {p}, then the king. You can castle now."),
    l(4, "The {p} clears the way. Your king would like a word about castling."),
    l(5, "Castling's on the table now. The {p} did its part."),
  ], [
    l(1, "Your {p} is out, and now you can castle."),
    l(2, "With the {p} out of the way, castling is possible, and that keeps your king safe."),
    l(3, "Your {p} made room, and your king can castle now. That's good teamwork.", "strong"),
    l(4, "Lovely, your {p} moved out, and castling is possible now.", "strong"),
    l(5, "This clears the way for castling, so your king can soon be safe."),
  ]),
  /** A piece of yours that was shut in has room now. {p}: that piece, not the one that moved. */
  opensPath: set([], [
    l(1, "The knight moves on, and your {p} can finally breathe.", "byKnight"),
    l(2, "That opens the door for your {p}. It was getting stuffy in there."),
    l(3, "Your {p} finally has somewhere to go."),
    l(4, "Your {p} asked for some room. It got some."),
    l(5, "The way is clear for your {p}. Use it sometime."),
    l(6, "Your {p} can see more than its own pieces now. Big day."),
  ], [
    l(1, "This opens the way for your {p}, so it can join the game soon."),
    l(2, "Now your {p} has room to move, and that makes it much more useful."),
    l(3, "Your {p} was shut in, and now it has a way out."),
    l(4, "Nice, you made space for your {p}. Pieces are stronger when they have room.", "strong"),
    l(5, "Good idea, your {p} can get out now. Every piece wants to help.", "strong"),
  ]),
  /** A piece moves for the first time. {p}: that piece. */
  comesOut: set([], [
    l(1, "The {p} gets up. One less sleeper on the back row."),
    l(2, "Your {p} joins the game. Nobody had to ask twice."),
    l(3, "Out comes the {p}. It wasn't doing much at home."),
    l(4, "First move for this {p}. It needed the exercise."),
    l(5, "Your {p} reports for work. The others can take notes."),
  ], [
    l(1, "Your {p} is in the game now, and it reaches more squares from there.", "wider"),
    l(2, "You brought your {p} out for the first time. Every piece you wake up helps."),
    l(3, "Your {p} has made its first move, and now it can help the others."),
    l(4, "Well played, your {p} left its starting square and joins the others.", "strong"),
    l(5, "I like this, your {p} joins the team. More pieces means more chances.", "strong"),
  ]),
  /** In the opening, a piece goes to a square with more to do. {p}: that piece. */
  moreActive: set([], [
    l(1, "Your {p} sees more from there. Better view, same rent."),
    l(2, "The {p} found a better square. It happens."),
    l(3, "Same {p}, more squares. Cheap upgrade."),
    l(4, "Your {p} was bored where it was. Not anymore."),
    l(5, "That {p} does more work from there. I approve of work.", "strong"),
  ], [
    l(1, "Your {p} reaches more squares from here, so it can help in more places."),
    l(2, "This is a more active square for your {p}. It has more to do there."),
    l(3, "Your {p} moved to a square where it can do more. That's always useful."),
    l(4, "Lovely, your {p} found a better place, where it controls more squares.", "strong"),
    l(5, "Well done, your {p} is more active now, and that gives you more options.", "strong"),
  ]),
  // A mistake of theirs without a tactic.
  theirSlip: set([], [
    l(1, "They had something better. They kept it to themselves."),
    l(2, "Not their best work. You can use that.", "goesOn"),
    l(3, "That wasn't the move. Theirs, I mean. Yours is still to come.", "goesOn"),
    l(4, "There was a better move for them. It's feeling lonely."),
    l(5, "They gave a bit back there. Take your time with it.", "goesOn"),
    l(6, "That helps you more than it helps them."),
  ], [
    l(1, "They had a better move here, and that gives you a chance."),
    l(2, "This wasn't their strongest move, so your position just got a little better."),
    l(3, "Good news, they missed a stronger move here."),
    l(4, "They could have played something better. That's a little help for you."),
    l(5, "Your opponent slipped here, and your chances are better than a move ago."),
    l(6, "They let something slip here, and that's good for you."),
  ]),
  // Your move lets them force mate.
  allowsMate: set([], [
    l(1, "That lets them force mate. The king would have liked a warning."),
    l(2, "They have a forced mate now. Everything else on the board just stopped mattering."),
    l(3, "One more move from them, and it's over.", "one"),
    l(4, "Your own pawns have locked the king in. That's mate, if they look.", "backRank"),
    l(5, "Your king ran out of luck there. They can force mate."),
    l(6, "That's a door left open, and your king is behind it. Mate, by force."),
  ], [
    l(1, "That's a hard one. They can force checkmate now."),
    l(2, "They can checkmate you on the next move now. That hurts, and it happens to everyone.", "one"),
    l(3, "Your own pawns keep your king from getting away, so they have a checkmate now.", "backRank"),
    l(4, "Ouch, your king can't get to safety anymore. They have a forced checkmate."),
    l(5, "Sadly, your king is in real danger now. They can force checkmate from here."),
    l(6, "They have a checkmate now, and every defense comes too late. What a pity."),
  ]),
  // You had a forced mate.
  missedMate: set([], [
    l(1, "There was mate on the board. You had other plans."),
    l(2, "That was checkmate in one move. You took the scenic route.", "one"),
    l(3, "You had their king. You let it go home."),
    l(4, "The game could have ended here. By force, even."),
    l(5, "Their king was locked in behind its own pawns. You had the key.", "backRank"),
    l(6, "You had a forced mate. It doesn't send reminders."),
  ], [
    l(1, "So close! You had a forced checkmate here."),
    l(2, "There was a checkmate in one move here. What a pity, you were so close.", "one"),
    l(3, "Their king was shut in behind its own pawns, and you had a checkmate there.", "backRank"),
    l(4, "You could have forced checkmate here. Your pieces were already in great places for it."),
    l(5, "There was a way to force checkmate here, and that's a lovely thing to look for."),
    l(6, "Ah, what a shame. Their king couldn't have escaped from here."),
  ]),
  // {p}: a piece of yours that was in danger before your move, and falls after it.
  ignoredThreat: set(["falls"], [
    l(1, "They were after your {p} before this move. They still are."),
    l(2, "The threat to your {p} was there before. It's still there, and now it works."),
    l(3, "Your {p} asked for help. Nobody came."),
    l(4, "You gave them another move. They'll spend it on your {p}.", "atOnce"),
    l(5, "That was the time to look after your {p}. It's a bit late now."),
    l(6, "Old threat, same {p}. It goes now."),
  ], [
    l(1, "They were already threatening your {p}, and sadly they can win it now."),
    l(2, "The threat against your {p} is still there, and now it costs you the {p}."),
    l(3, "Oh, your {p} was already in danger before this move, and now it's lost."),
    l(4, "Your {p} still needed help here, and now they can win it. That's a shame."),
    l(5, "That's a painful one. Their threat against your {p} was real, and now it works."),
    l(6, "Threats can stay on the board for a while. This one wins your {p} now, unfortunately."),
  ]),
  // {p}: a guarded piece of yours that something cheaper takes.
  badTrade: set(["falls", "takesBack"], [
    l(1, "Your {p} has a guard. Doesn't help when something cheaper takes it."),
    l(2, "They pay less than your {p} is worth. You signed for it."),
    l(3, "A pawn can take your {p}. The pawn is not sorry.", "byPawn"),
    l(4, "You can take back, sure. Your {p} cost more."),
    l(5, "Guarded isn't safe. Your {p} goes for something cheaper."),
    l(6, "Your {p} for something cheaper. They'll do that all day."),
  ], [
    l(1, "Your {p} is protected, but a cheaper piece can take it, so the trade costs you."),
    l(2, "A pawn can take your {p} now. You can take back, but the {p} is worth more.", "byPawn"),
    l(3, "Ah, that's a tricky one. Your {p} has a defender, but they give up less for it."),
    l(4, "They can take your {p} with something cheaper. Even with a defender, that hurts."),
    l(5, "What a pity for your {p}. You can take back, but you get less than you gave."),
    l(6, "A defender isn't always enough. Here they win your {p} for a cheaper piece."),
  ]),
  // You take something, and they take more. {p}: what you took.
  grab: set([], [
    l(1, "That {p} was bait, or it might as well have been."),
    l(2, "You got a {p}. Now look at the bill."),
    l(3, "You took the {p}. They take something bigger."),
    l(4, "The {p} looked cheap. It isn't."),
    l(5, "One {p} for you, something better for them."),
    l(6, "You ate the {p}. It won't agree with you."),
  ], [
    l(1, "The {p} was tempting, but now they can take something bigger. That's a pity."),
    l(2, "You took a {p} here, but their best answer takes something worth more."),
    l(3, "Oh, that {p} comes at a price. They can take a more valuable piece now."),
    l(4, "Sadly, this {p} costs more than it brings. They can take something bigger next."),
    l(5, "Some captures cost more than they bring, and this {p} is one of those."),
  ]),
  // Your pawn becomes a queen.
  promotes: set([], [
    l(1, "The pawn made it all the way. New queen, same attitude."),
    l(2, "That pawn walked the whole board. Now it's a queen."),
    l(3, "You've got a new queen. That'll do."),
    l(4, "A pawn went in, a queen came out. I've seen worse trades."),
    l(5, "Long walk for a small pawn. It's a queen now."),
  ], [
    l(1, "Your pawn reached the last row, and now it's a queen. How lovely!", "strong"),
    l(2, "You have a new queen! That little pawn came a long way."),
    l(3, "Wonderful, your pawn made it to the end and became a queen.", "strong"),
    l(4, "Your pawn is a queen now, the strongest piece on the board. I'm so pleased.", "strong"),
    l(5, "That's what every pawn dreams of. Yours is a queen now."),
  ]),
  // Their pawn gets through.
  allowsPromotion: set([], [
    l(1, "Their pawn gets through now. It won't stay a pawn."),
    l(2, "Nobody's stopping that pawn. It'll be a queen soon."),
    l(3, "You let a small pawn walk past. Next time you see it, it's a queen."),
    l(4, "Their pawn can't be stopped now. Shame it wants to be a queen."),
    l(5, "That pawn is going to get promoted. It's not one of yours."),
  ], [
    l(1, "Their pawn can reach the last row now and become a queen. That's a hard one."),
    l(2, "Sadly, their pawn can't be stopped anymore. It will turn into a queen."),
    l(3, "Oh no, this lets their pawn through, and it gets to become a queen."),
    l(4, "Their pawn was the dangerous one here. Now it makes it to the end, what a pity."),
    l(5, "One of their pawns gets through now. Small pawns become very big at the end."),
  ]),
  // Your pawn could have become a queen.
  missedPromotion: set([], [
    l(1, "Your pawn could have been a queen. It's still a pawn."),
    l(2, "You had a queen in the making. It's still in the making."),
    l(3, "One of your pawns had an appointment on the last row. You canceled."),
    l(4, "That pawn was going places. Not today."),
    l(5, "There was a new queen in this for you. You kept the pawn."),
  ], [
    l(1, "So close! Your pawn could have made it to the last row and become a queen."),
    l(2, "Your pawn had a way through here, and it would have become a queen."),
    l(3, "There was a new queen waiting for you here. Your pawn could have made it."),
    l(4, "Ah, what a pity. Your pawn could have become a queen from here."),
    l(5, "Pushing pawns pays off in the end, and this one could have become a queen."),
  ]),
  // Your pawn takes space in the center.
  centre: set([], [
    l(1, "You take the middle. Somebody has to."),
    l(2, "A pawn in the middle. Old idea, still works.", "pawn"),
    l(3, "Middle of the board. Good address."),
    l(4, "You claim some room in the center. No rent yet."),
    l(5, "The middle is where things happen. Now you're there."),
  ], [
    l(1, "You're taking space in the center, and that gives your pieces more room."),
    l(2, "This pawn holds part of the center now, where the most important squares are.", "pawn"),
    l(3, "Lovely, a foothold in the middle. Your pieces will like that.", "strong"),
    l(4, "You're in the middle of the board now, and that helps almost every piece."),
    l(5, "Good idea, the center is a great place to have a say.", "strong"),
    l(6, "Your move takes room in the center, so their pieces get a little less of it."),
  ]),
  // You offer a trade. {p}: the kind of both pieces.
  trade: set([], [
    l(1, "You offer a trade. Your {p} for theirs, no small print."),
    l(2, "Two {p}s, face to face. Somebody blinks."),
    l(3, "One {p} for another, if they want it. Fair enough."),
    l(4, "You put your {p} up for trade. They can say no."),
    l(5, "That's an offer: one {p} each."),
  ], [
    l(1, "You're offering to trade your {p} for theirs, and that's a fair exchange."),
    l(2, "Your {p} and their {p} can take each other now. They get to decide."),
    l(3, "This suggests a trade of one {p} each, so the board may get a little calmer."),
    l(4, "If they take your {p}, you can take back. That's an even trade."),
    l(5, "Nice, offering to trade a {p} works well for you here.", "strong"),
  ]),
  // {p}: the piece of theirs you pin.
  pins: set([], [
    l(1, "Their {p} is stuck. Moving it isn't allowed.", "toKing", "frozen"),
    l(2, "Their {p} can move. Then you take the queen.", "toQueen"),
    l(3, "That {p} isn't going anywhere. Get comfortable.", "toKing", "frozen"),
    l(4, "Their {p} is standing in front of the queen. It had better stay there.", "toQueen"),
    l(5, "You nailed their {p} to its spot. Cheap nails."),
    l(6, "There's something bigger behind their {p}. So it stays put."),
  ], [
    l(1, "Nice pin! Their {p} can't move, because their king stands behind it.", "toKing", "frozen", "strong"),
    l(2, "This pins their {p}. If it moves, their queen is in trouble.", "toQueen"),
    l(3, "Their {p} is pinned now, so it can't move as it likes."),
    l(4, "Lovely, their {p} is stuck in front of a more important piece.", "strong"),
    l(5, "That's a pin. Their {p} has to stay and protect what's behind it."),
    l(6, "Their {p} is pinned to their king now, so it isn't free to go where it wants.", "toKing"),
  ]),
  // {p}: a piece you give up, and it works.
  sacrifice: set([], [
    l(1, "You give up the {p}. On purpose, and it works."),
    l(2, "There goes your {p}. And I'm not complaining."),
    l(3, "They can have the {p}. You get something better."),
    l(4, "A whole {p}, given away. Huh. It's right, too."),
    l(5, "You let the {p} go, and you're better for it."),
    l(6, "That {p} knew what it was for."),
  ], [
    l(1, "What a brave idea! You give up your {p}, and it really works."),
    l(2, "You offered your {p} for something better, and that's beautiful chess."),
    l(3, "Giving up the {p} is exactly right here. I love moves like this."),
    l(4, "Wow, you let your {p} go, and you get something better for it."),
    l(5, "A sacrifice that works is something special, and your {p} just made one happen."),
  ]),
  // The only good move, and you found it.
  great: set([], [
    l(1, "There was one good move here. You found it. Annoying."),
    l(2, "Everything else was worse. Much worse. Not bad."),
    l(3, "Only one move works here. That's the one."),
    l(4, "I had my joke ready. You played the right move instead."),
    l(5, "Huh. The one good move on the board."),
  ], [
    l(1, "That was the only good move here, and you found it!"),
    l(2, "Wonderful! Every other move was clearly worse."),
    l(3, "There was just one good move, and you played it. I'm really impressed."),
    l(4, "What a great move! Nothing else here was nearly as good."),
    l(5, "One move stood out from all the others, and it was yours. Beautifully done."),
  ]),
} as const satisfies Record<string, LineSet>;

/** What a coach remembers over a game, at most one line of these in a game. */
export const MEMORY_LINES = {
  // Your third piece taken for free.
  third: set([], [
    l(1, "That's three pieces now. I'm running out of fingers on this hand."),
    l(2, "Three pieces gone. They're starting to call it a pattern."),
    l(3, "That's the third piece left alone. Before you let go, look who's guarding."),
    l(4, "That's piece number three. They haven't paid for one yet."),
    l(5, "Three pieces, no guards. I see a theme."),
  ], [
    l(1, "That's the third piece left hanging today. A quick check before each move really helps."),
    l(2, "Some games are like this. That's three pieces now that had no defender."),
    l(3, "Losing three pieces for free is frustrating. A look at your defenders before moving helps."),
    l(4, "Three pieces were left alone in this game. That's something we can work on together."),
    l(5, "Three pieces have been taken for free now. That stings, and it happens in everyone's games."),
  ]),
  // The second knight, bishop or rook taken for free, and none of the kind is left.
  sameKind: set([], [
    l(1, "Another {p}. They're collecting the set."),
    l(2, "Now both of them. You really don't like {p}s."),
    l(3, "First one {p}, then the other. At least it's tidy."),
    l(4, "You had two {p}s. Had."),
    l(5, "That's the second {p} they get for free. They'll start expecting it."),
  ], [
    l(1, "Oh no, now the second {p} is gone too. Both were left without a defender."),
    l(2, "That's your second {p} lost for free. It's been a hard game for them."),
    l(3, "Both of your {p}s were left hanging in this game. That happens even to strong players."),
    l(4, "That's a real pity, your other {p} was taken for free as well."),
    l(5, "Your second {p} is gone for free too. I'm sorry, that's a hard moment."),
  ]),
  // The second forced mate you miss.
  mateTwice: set([], [
    l(1, "That's the second mate you let go. Their king is starting to feel at home."),
    l(2, "Mate was there again. Their king has nine lives, that's two."),
    l(3, "You had mate earlier, and you had it here. Third time, maybe."),
    l(4, "Second mate that got away. Look at every check first, it takes a minute."),
    l(5, "There was mate, again. And again you played something else."),
  ], [
    l(1, "That was your second chance for checkmate. Your attack keeps getting you close."),
    l(2, "So close again! There was a checkmate here too, the second one this game."),
    l(3, "You had checkmate twice in this game. Getting there is the hard part, and you did."),
    l(4, "Ah, another checkmate was possible here. Looking at every check first helps find them."),
    l(5, "There was a checkmate here again. You keep reaching these positions, and that's a good sign."),
  ]),
  // From a lost position back into the game.
  comeback: set([], [
    l(1, "I had this one down as a loss. I'm looking for my eraser."),
    l(2, "You were down and out, and now it's a game again. Huh."),
    l(3, "This game was over. Then you kept playing."),
    l(4, "You were losing this. You aren't anymore. Carry on."),
    l(5, "You got out of a hole there. A deep one."),
  ], [
    l(1, "What a comeback! You were losing, and now you're back in the game."),
    l(2, "You were far behind, and you fought your way back. I'm really happy for you."),
    l(3, "This game looked lost, and now it's open again. That's great work."),
    l(4, "I love this. You were losing earlier, and now you have real chances."),
    l(5, "You turned this around! It was a hard position, and now you have good chances."),
  ]),
  // Three strong moves right after a mistake.
  goodRun: set([], [
    l(1, "One slip, then three solid moves. That's how you do it."),
    l(2, "That's three in a row. I'm not saying anything, I'm just counting."),
    l(3, "The mistake is three good moves old. We can drop it."),
    l(4, "Three good moves since the slip. That's a repair job."),
    l(5, "Three good moves after a bad one. I can live with that ratio."),
  ], [
    l(1, "That's how to bounce back! Three good moves in a row since the mistake."),
    l(2, "You recovered really well after that mistake, with three good moves in a row."),
    l(3, "That mistake is behind you now. Three good moves since then, wonderful."),
    l(4, "I'm impressed, that's three good moves in a row after the mistake."),
    l(5, "Three good moves in a row after a mistake. That's a lovely way to answer it."),
  ]),
} as const satisfies Record<string, LineSet>;

export type SituationId = keyof typeof COACH_LINES;
export type MemoryId = keyof typeof MEMORY_LINES;
