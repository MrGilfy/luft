# How the review rates moves

The review turns the engine's evaluations of a game into expected points, move classes and an
accuracy per player. The code is in `crates/core/src/review/`; it is pure logic and gets the
engine lines from the analysis.

## The search

Every position of the game is searched with a fixed node budget (Settings: fast, standard or
deep), keeping the engine's three best lines. Positions where a special class is possible (an
only move, a sacrifice, a missed chance) are searched again with four times the budget, so those
classes do not rest on a shallow search.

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
fitted on finished games of the Lichess open database (CC0) with `tools/ep-fit`, then made
steeper by a fixed factor so the classes come closer to established review tools. A mate counts
as 1 or 0. Without a rating, Lichess's rating-independent curve is used.

A move's **loss** is the expected points of the best move minus those of the played move.

## Move classes

| Class | When |
|---|---|
| Best | the engine's move, or a move evaluated at least as well |
| Excellent, Good, Inaccuracy, Mistake, Blunder | by the loss in expected points, against limits that can be changed in Settings |
| Book | a move on a named opening line, as long as every move before was too |
| Forced | the only legal move |
| Great | the only good move: the engine's move, when every other move loses clearly more |
| Brilliant | a sound sacrifice among the best moves that leaves the mover better, is needed (the next best move is clearly worse), and does not come in a game already won |
| Miss | an opponent's recent mistake not punished: much of the advantage it gave is handed back |

Some details:

- **Decided positions:** when one side stands clearly winning before and after a move, the move
  gets no problem class (Inaccuracy, Mistake, Miss, Blunder); at low ratings even a big advantage
  is far from a sure win on the curve, and a slower win would otherwise read as a mistake.
- **Recaptures:** a plain recapture is not Great, unless several pieces could take back and only
  the right one holds.
- **Rating:** the special classes are a little more generous at lower ratings.
- **Key moments** are every Mistake, Miss, Blunder, Brilliant and Great of both players.

## Accuracy

Accuracy follows the method Lichess documents, with our own code:

1. Every evaluation becomes a **win percentage** on Lichess's rating-independent curve.
2. Each move gets an accuracy from the win percentage it lost: 100 for no loss, falling steeply
   with larger losses.
3. A player's accuracy blends a **volatility-weighted mean** of their moves (moves in sharp
   phases count more) with the **harmonic mean** (single bad moves pull it down). Luft gives
   the weighted mean three quarters, Lichess half: with half and half, one or two blunders pulled
   games at lower ratings far below what established tools show.

The accuracy uses its own curve, separate from the expected points of the classes, so the two
can be tuned independently.

## Phases and explanations

The game is divided into opening, middlegame and endgame by the material and position of the
pieces, as Lichess's divider does. The explanations (`crates/core/src/explain/`) are rule-based:
they find facts about a move (material lost or missed and the motif behind it, a mate allowed
or missed, a promotion, a sacrifice) from the engine lines and the position, and the interface
words them.

## How the rules are tuned

The start values were tuned against reference reviews of a set of games from more than one
established review tool, so the classes do not follow a single tool's quirks. Recent changes were
also checked on games left out of the tuning, and kept only when they moved the agreement with
every tool the same way.
