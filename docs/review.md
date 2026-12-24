# How the review rates moves

The review turns the engine's evaluations of a game into expected points, move classes and an
accuracy per player. The code is in `crates/core/src/review/`; it is pure logic and gets the
engine lines from the analysis.

## The search

Every position of the game is searched with a fixed node budget (Settings: fast, standard or
deep), keeping the engine's three best lines. Positions where a special class is possible (an
only move, a sacrifice, a missed chance) are searched again with four times the budget, so those
classes do not rest on a shallow search.

A played move is usually among the three lines of the position before it, and it is compared
with the best line there, because both come from the same search. The position after the move has
a search of its own, one half-move further along. When the two disagree clearly (by more than
0.05 expected points, for example a mate that turns out not to be there), the position after the
move is searched again with four times the budget, and that search decides. The engine's own first
choice stays the best move: no better one is known.

## Expected points

An engine evaluation in centipawns says little about what it means for a player at a given
level: being a pawn up is worth much more to a strong player than to a beginner. The review
therefore works in **expected points**: how many points (1 win, ½ draw, 0 loss) a player can
expect from a position.

```
expected points = 1 / (1 + exp(−k · cp))
```

with `cp` the evaluation from the player's point of view and the slope `k` depending on the
player's rating and the speed of the game. `k` is a straight line in the rating per speed,
fitted on finished games of the Lichess open database (CC0), then made steeper by a fixed
factor (1.5). A mate counts as 1 or 0. Without a rating, Lichess's rating-independent curve is used.

A move's **loss** is the expected points of the best move minus those of the played move.

## Move classes

| Class | When |
|---|---|
| Best | the engine's move, or a move evaluated at least as well |
| Excellent, Good, Inaccuracy, Mistake, Blunder | by the loss in expected points, against limits that can be changed in Settings |
| Book | a move on a named opening line, as long as every move before was too |
| Forced | the only legal move |
| Great | the only good move: the engine's move, when every other move loses clearly more |
| Brilliant | a move that offers a piece, whether or not the opponent takes it, and is still the best or nearly the best one |
| Miss | an opponent's recent mistake not punished: much of the advantage it gave is handed back |

Some details:

- **Decided positions:** when one side stands clearly winning before and after a move, the move
  gets no problem class (Inaccuracy, Mistake, Miss, Blunder); at low ratings even a big advantage
  is far from a sure win on the curve, and a slower win would otherwise read as a mistake. One
  exception is a forced mate in at most three moves: whoever is lost and newly allows one gets a
  Mistake, whoever is winning and lets their own go gets a Miss.
- **Recaptures:** a plain recapture is not Great, unless several pieces could take back and only
  the right one holds.
- **Offered pieces:** the opponent can win a piece (no pawn) that is worth more than what the
  move itself took. A piece that was already hanging before is not offered, and neither is one
  left behind when the king has to get out of check. A move that leaves the mover worse, or that
  comes where another move wins outright anyway, is not Brilliant.
- **Rating:** the special classes are a little more generous at lower ratings.
- **Key moments** are every Mistake, Miss, Blunder, Brilliant and Great of both players.

## Accuracy

Accuracy follows the method Lichess documents, with our own code:

1. Every evaluation becomes a **win percentage** on Lichess's rating-independent curve.
2. Each move gets an accuracy from the win percentage it lost: 100 for no loss, falling steeply
   with larger losses.
3. A player's accuracy blends a **volatility-weighted mean** of their moves (moves in sharp
   phases count more) with the **harmonic mean** (single bad moves pull it down). Luft gives
   the weighted mean three quarters, Lichess half, so that one or two blunders do not pull a
   whole game down too far.

The accuracy uses its own curve, separate from the expected points of the classes.

## Phases and explanations

The game is divided into opening, middlegame and endgame by the material and position of the
pieces, as Lichess's divider does. The explanations (`crates/core/src/explain/`) are rule-based:
they find facts about a move (material lost or missed and the motif behind it, a mate allowed
or missed, a promotion, a sacrifice) from the engine lines and the position, and the interface
words them.
