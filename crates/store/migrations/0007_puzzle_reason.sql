-- Why a puzzle's first move works (a fact of the move explanations, as JSON), shown after solving; NULL when nothing is
-- proven. Rescans with a newer generator update the puzzles of the same game in place.
ALTER TABLE puzzles ADD COLUMN reason TEXT;
