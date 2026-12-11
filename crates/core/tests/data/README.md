# Test data

`puzzles.csv`: a sample of the Lichess puzzle database (https://database.lichess.org/#puzzles),
released under CC0 (public domain). Columns kept: id, FEN, moves (UCI; the first move is the
opponent's, the rest is the solution), rating, themes. About 40 puzzles per motif (fork, pin,
skewer, hangingPiece, discoveredAttack, backRankMate, mateIn2) with at least 500 plays, plus 40
puzzles without those motifs. Used by `explain` tests as a regression measure of the motif
detection (taken from the first 4 MB of the export on 2026-12-02). Added later the same day: the
first 40 `trappedPiece` puzzles with at least 500 plays from the first 16 MB of the export.
