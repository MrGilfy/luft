use luft_core::{
    game::{GameResult, NewGame, Outcome, PreparedGame, Side, Source, TimeClass, Variant},
    pgn,
};
use luft_store::{Cursor, GameFilter, ImportedVia, InsertStats, Store, SyncUpdate};

const MATE: &str = "1. f3 e5 2. g4 Qh4# 0-1";
const ITALIAN: &str = "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3 Nf6 1-0";

/// A chess.com-style game of `me` (playing `side`) against `opp`, with post-game ratings.
fn game(id: &str, side: Side, result: GameResult, played_at: i64, movetext: &str) -> NewGame {
    let mut g = NewGame::new(Source::Chesscom, id, movetext, result);
    g.account = Some("Me".into());
    g.user_color = Some(side);
    g.white.name = if side == Side::White { "Luftmensch".into() } else { "Opp".into() };
    g.black.name = if side == Side::Black { "Luftmensch".into() } else { "Opp".into() };
    g.time_class = Some(TimeClass::Blitz);
    g.rated = Some(true);
    g.started_at = Some(played_at);
    g.ended_at = Some(played_at + 300_000);
    g
}

fn prepared(g: NewGame) -> PreparedGame {
    pgn::prepare(g).unwrap()
}

fn insert(store: &mut Store, games: Vec<NewGame>, via: ImportedVia) -> InsertStats {
    let games: Vec<_> = games.into_iter().map(prepared).collect();
    store.insert_games(&games, via, None, 1, None).unwrap()
}

#[test]
fn inserts_moves_openings_and_detects_duplicates() {
    let mut store = Store::open_in_memory().unwrap();
    let stats = insert(
        &mut store,
        vec![game("live/1", Side::White, GameResult::WhiteWins, 1000, ITALIAN), game("live/2", Side::White, GameResult::BlackWins, 2000, MATE)],
        ImportedVia::Api,
    );
    assert_eq!(stats, InsertStats { added: 2, duplicate: 0, upgraded: 0 });
    let again = insert(&mut store, vec![game("live/1", Side::White, GameResult::WhiteWins, 1000, ITALIAN)], ImportedVia::Api);
    assert_eq!(again, InsertStats { added: 0, duplicate: 1, upgraded: 0 });
    assert_eq!(store.count_games().unwrap(), 2);

    let page = store.list_games(&GameFilter::default(), None, 50).unwrap();
    assert_eq!(page.rows.iter().map(|r| r.played_at).collect::<Vec<_>>(), [2000, 1000], "newest first");
    let mate = &page.rows[0];
    assert_eq!(mate.outcome.as_deref(), Some("loss"));
    assert_eq!(mate.termination, "checkmate", "named from the final position");
    assert_eq!(mate.ply_count, 4);
    let italian = &page.rows[1];
    // After 4. c3 Nf6: "Italian Game: Classical Variation", C54.
    assert_eq!(italian.eco.as_deref(), Some("C54"));
    assert!(italian.opening_name.as_deref().unwrap().starts_with("Italian Game"));

    let detail = store.game_detail(mate.id).unwrap().unwrap();
    assert_eq!(detail.moves.iter().map(|m| m.san.as_str()).collect::<Vec<_>>(), ["f3", "e5", "g4", "Qh4#"]);
    assert_eq!(detail.moves[3].uci, "d8h4");
    assert_eq!((mate.analysis.as_deref(), mate.user_accuracy), (None, None), "never analysed");
    assert_eq!(detail.pgn, MATE);
    assert!(store.game_detail(999).unwrap().is_none());
}

#[test]
fn file_games_are_replaced_by_the_platform_version() {
    let mut store = Store::open_in_memory().unwrap();
    let mut from_file = game("live/7", Side::White, GameResult::WhiteWins, 1000, ITALIAN);
    from_file.account = None;
    from_file.user_color = None;
    from_file.url = None;
    insert(&mut store, vec![from_file], ImportedVia::File);
    let mut from_api = game("live/7", Side::White, GameResult::WhiteWins, 1000, ITALIAN);
    from_api.url = Some("https://www.chess.com/game/live/7".into());
    from_api.source_accuracy_white = Some(91.5);
    let stats = insert(&mut store, vec![from_api.clone()], ImportedVia::Api);
    assert_eq!(stats.upgraded, 1);
    let row = &store.list_games(&GameFilter::default(), None, 10).unwrap().rows[0];
    assert_eq!(row.url.as_deref(), Some("https://www.chess.com/game/live/7"));
    assert_eq!(row.outcome.as_deref(), Some("win"));
    // A file import after the API version changes nothing.
    assert_eq!(insert(&mut store, vec![from_api], ImportedVia::File).duplicate, 1);
}

#[test]
fn filters_and_paging() {
    let mut store = Store::open_in_memory().unwrap();
    let mut games = Vec::new();
    for i in 0..25 {
        let side = if i % 2 == 0 { Side::White } else { Side::Black };
        let result = match i % 3 {
            0 => GameResult::WhiteWins,
            1 => GameResult::BlackWins,
            _ => GameResult::Draw,
        };
        let mut g = game(&format!("live/{i}"), side, result, 1000 * i as i64, ITALIAN);
        if i >= 20 {
            g.source = Source::Lichess;
            g.time_class = Some(TimeClass::Bullet);
        }
        if i == 3 {
            g.white.name = "Some_Opponent".into();
        }
        games.push(g);
    }
    insert(&mut store, games, ImportedVia::Api);

    let all = GameFilter::default();
    let summary = store.summary(&all).unwrap();
    assert_eq!(summary.total, 25);
    assert_eq!(summary.won + summary.drawn + summary.lost, 25);

    // Paging returns every game exactly once.
    let mut seen = Vec::new();
    let mut after: Option<Cursor> = None;
    loop {
        let page = store.list_games(&all, after, 10).unwrap();
        seen.extend(page.rows.iter().map(|r| r.id));
        match page.next {
            Some(c) => after = Some(c),
            None => break,
        }
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 25);

    let lichess = GameFilter { sources: vec![Source::Lichess], ..Default::default() };
    assert_eq!(store.summary(&lichess).unwrap().total, 5);
    let bullet_wins = GameFilter {
        time_classes: vec![TimeClass::Bullet],
        outcomes: vec![Outcome::Win],
        ..Default::default()
    };
    for row in store.list_games(&bullet_wins, None, 50).unwrap().rows {
        assert_eq!((row.time_class.as_deref(), row.outcome.as_deref()), (Some("bullet"), Some("win")));
    }
    let casual = GameFilter { rated: vec![false], ..Default::default() };
    assert_eq!(store.summary(&casual).unwrap().total, 0);
    let rated = GameFilter { rated: vec![true, false], ..Default::default() };
    assert_eq!(store.summary(&rated).unwrap().total, 25);
    let black = GameFilter { colors: vec![Side::Black], ..Default::default() };
    assert_eq!(store.summary(&black).unwrap().total, 12);
    let period = GameFilter { from: Some(5000), to: Some(9000), ..Default::default() };
    assert_eq!(store.summary(&period).unwrap().total, 5);

    // Search: opponent (only the opponent's name, not the user's), opening, ECO.
    let q = |s: &str| GameFilter { query: Some(s.into()), ..Default::default() };
    assert_eq!(store.summary(&q("some_opp")).unwrap().total, 1);
    assert_eq!(store.summary(&q("luftmensch")).unwrap().total, 0, "the user's own name is not an opponent");
    assert_eq!(store.summary(&q("classical variation")).unwrap().total, 25);
    assert_eq!(store.summary(&q("c54")).unwrap().total, 25);
    assert_eq!(store.summary(&q("100%")).unwrap().total, 0, "LIKE wildcards are escaped");
}

#[test]
fn chesscom_pre_game_ratings_are_derived() {
    let mut store = Store::open_in_memory().unwrap();
    // Own ratings after three rated blitz games: 1500 (win), 1492 (loss), 1492 (draw).
    let mut games = Vec::new();
    for (i, (result, own_after, opp_after)) in
        [(GameResult::WhiteWins, 1500, 1480), (GameResult::WhiteWins, 1492, 1610), (GameResult::Draw, 1492, 1400)]
            .into_iter()
            .enumerate()
    {
        let side = if i == 1 { Side::Black } else { Side::White };
        let mut g = game(&format!("live/{i}"), side, result, 1000 * i as i64, ITALIAN);
        let (own, opp) = if side == Side::White { (&mut g.white, &mut g.black) } else { (&mut g.black, &mut g.white) };
        own.rating_after = Some(own_after);
        opp.rating_after = Some(opp_after);
        games.push(g);
    }
    // A casual game in between: ratings do not move.
    let mut casual = game("live/casual", Side::White, GameResult::BlackWins, 1500, ITALIAN);
    casual.rated = Some(false);
    casual.white.rating_after = Some(1492);
    casual.black.rating_after = Some(1700);
    games.push(casual);
    insert(&mut store, games, ImportedVia::Api);
    store.derive_chesscom_ratings("ME").unwrap();

    let rows = store.list_games(&GameFilter::default(), None, 10).unwrap().rows;
    let by_id = |played_at: i64, rated: bool| rows.iter().find(|r| r.played_at == played_at && r.rated == Some(rated)).unwrap();

    let first = by_id(0, true);
    assert_eq!(first.white.rating_before, Some(1500), "first game of the pool: own value");
    assert!(first.white.rating_before_estimated);

    let second = by_id(1000, true); // user is black, lost 8 points
    assert_eq!(second.black.rating_before, Some(1500));
    assert!(!second.black.rating_before_estimated, "exact: previous game's post-game rating");
    assert_eq!(second.white.rating_before, Some(1602), "opponent: own change mirrored");
    assert!(second.white.rating_before_estimated);

    let third = by_id(2000, true);
    assert_eq!(third.white.rating_before, Some(1492));
    assert_eq!(third.black.rating_before, Some(1400));

    let casual = by_id(1500, false);
    assert_eq!((casual.white.rating_before, casual.black.rating_before), (Some(1492), Some(1700)));
    assert!(!casual.white.rating_before_estimated && !casual.black.rating_before_estimated);
}

#[test]
fn sync_state_is_saved_with_its_games() {
    let mut store = Store::open_in_memory().unwrap();
    assert!(store.sync_record(Source::Lichess, "Me").unwrap().is_none());
    store.sync_started(Source::Lichess, "Me", 10).unwrap();
    let batch = vec![prepared(game("abc", Side::White, GameResult::Draw, 5, ITALIAN))];
    store
        .insert_games(&batch, ImportedVia::Api, None, 11, Some(SyncUpdate { source: Source::Lichess, account: "ME", state: "{\"x\":1}" }))
        .unwrap();
    store.sync_finished(Source::Lichess, "me", 12, Some("cancelled")).unwrap();
    let rec = store.sync_record(Source::Lichess, "me").unwrap().unwrap();
    assert_eq!(rec.state.as_deref(), Some("{\"x\":1}"));
    assert_eq!(rec.last_started_at, Some(10));
    assert_eq!(rec.last_finished_at, None, "a failed run does not count as finished");
    assert_eq!(rec.last_error.as_deref(), Some("cancelled"));
    store.sync_finished(Source::Lichess, "me", 13, None).unwrap();
    let rec = store.sync_record(Source::Lichess, "me").unwrap().unwrap();
    assert_eq!((rec.last_finished_at, rec.last_error), (Some(13), None));
}

#[test]
fn imports_are_recorded_and_variants_stored() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.create_import(&["games.pgn".into()], 1).unwrap();
    let text = "[Variant \"Chess960\"]\n[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1\"]\n\n1. e4 e5 1-0";
    let parsed = pgn::parse(text).unwrap();
    let g = pgn::game_from_file(text.into(), &parsed).unwrap();
    let stats = store.insert_games(&[prepared(g)], ImportedVia::File, Some(id), 1, None).unwrap();
    store.finish_import(id, stats, 2).unwrap();
    let row = &store.list_games(&GameFilter::default(), None, 1).unwrap().rows[0];
    assert_eq!(row.variant, Variant::Chess960.id());
    assert_eq!(row.eco, None, "no opening names for Chess960");
    assert_eq!(row.outcome, None, "side unknown");
    assert_eq!(row.played_at, 1, "no date in the file: import time");
    assert_eq!(row.date_precision, "time");

    // A historic game keeps its year, not the import time.
    let text = "[White \"Morphy\"]\n[Date \"1858.??.??\"]\n[Result \"1-0\"]\n\n1. d4 d5 1-0";
    let g = pgn::game_from_file(text.into(), &pgn::parse(text).unwrap()).unwrap();
    store.insert_games(&[prepared(g)], ImportedVia::File, Some(id), 5, None).unwrap();
    let historic = store.list_games(&GameFilter::default(), None, 10).unwrap().rows.into_iter().find(|r| r.white.name == "Morphy").unwrap();
    assert_eq!(historic.date_precision, "year");
    assert_eq!(historic.played_at, pgn::partial_date(Some("1858"), None).unwrap().0);
}

#[test]
fn analysis_queue_cache_and_results() {
    use luft_core::review::{Line, MoveClass, MoveReview, Phase, PlayerReview, Review};
    use luft_core::settings::AutoAnalyze;
    use luft_core::uci::Score;
    use luft_store::{AnalysisKey, EngineConfig, StoredLines};

    let mut store = Store::open_in_memory().unwrap();
    // Two games of an earlier sync (imported at 1), then one of the latest sync (imported at 9).
    insert(
        &mut store,
        vec![game("live/1", Side::White, GameResult::WhiteWins, 1000, ITALIAN), game("live/2", Side::White, GameResult::BlackWins, 2000, MATE)],
        ImportedVia::Api,
    );
    store.insert_games(&[prepared(game("live/3", Side::Black, GameResult::WhiteWins, 3000, ITALIAN))], ImportedVia::Api, None, 9, None).unwrap();
    let rows = store.list_games(&GameFilter::default(), None, 10).unwrap().rows;
    let (newest, middle, oldest) = (rows[0].id, rows[1].id, rows[2].id);

    let config = EngineConfig { engine_name: "SF".into(), engine_version: "SF 19".into(), nodes: 1000, multipv: 3, hash_mb: 64 };
    let id = store.engine_config_id(&config).unwrap();
    assert_eq!(store.engine_config_id(&config).unwrap(), id, "same row");
    let key = AnalysisKey { config: id, model_version: 1, thresholds: "t".into() };
    store.set_analysis_key(&key, AutoAnalyze::New).unwrap();

    // "New games only": only the latest sync's games, capped.
    assert_eq!(store.next_to_analyse(None, true).unwrap(), None, "nothing flagged yet");
    store.flag_new_games(9, 20).unwrap();
    assert_eq!(store.next_to_analyse(None, true).unwrap(), Some(newest));
    assert_eq!(store.next_to_analyse(None, false).unwrap(), None, "background held");
    assert_eq!(store.analysis_backlog(None, true).unwrap(), 1);
    assert_eq!(store.list_games(&GameFilter::default(), None, 10).unwrap().rows[0].analysis.as_deref(), Some("queued"));
    assert_eq!(store.list_games(&GameFilter::default(), None, 10).unwrap().rows[1].analysis, None);
    // An opened game goes first, also with the background held.
    assert_eq!(store.next_to_analyse(Some(oldest), false).unwrap(), Some(oldest));
    assert_eq!(store.analysis_backlog(Some(oldest), true).unwrap(), 2);

    let lines = vec![Line { score: Score::Cp(20), pv: vec!["e2e4".into(), "e7e5".into()], depth: 22 }];
    assert!(store.cached_lines(id, "fen").unwrap().is_none());
    store.cache_lines(id, "fen", &lines).unwrap();
    assert_eq!(store.cached_lines(id, "fen").unwrap(), Some(lines.clone()));

    let running = store.begin_analysis(newest, 6).unwrap();
    assert_eq!(store.list_games(&GameFilter::default(), None, 10).unwrap().rows[0].analysis.as_deref(), Some("running"));
    assert_eq!(store.next_to_analyse(None, true).unwrap(), None, "the running game is not taken twice");
    assert_eq!(store.analysis_backlog(None, true).unwrap(), 1, "the running game counts");
    let review = Review {
        moves: vec![MoveReview {
            ply: 1, color: Side::White, best_uci: Some("e2e4".into()), ep_before: 0.5, ep_after: 0.5, ep_loss: 0.0,
            class: MoveClass::Best, is_only_move: false, is_key_moment: false, accuracy: 100.0, phase: Phase::Opening, contradicted: false,
        }],
        players: vec![
            PlayerReview { color: Side::White, accuracy: Some(91.5), accuracy_opening: Some(95.0), accuracy_middlegame: None, accuracy_endgame: None },
            PlayerReview { color: Side::Black, accuracy: Some(70.0), accuracy_opening: None, accuracy_middlegame: None, accuracy_endgame: None },
        ],
        middlegame_ply: Some(12),
        endgame_ply: None,
    };
    store.save_review(running, &[StoredLines { lines: lines.clone(), from_cache: true }], &review, 7).unwrap();
    let row = &store.list_games(&GameFilter::default(), None, 10).unwrap().rows[0];
    assert_eq!((row.analysis.as_deref(), row.user_accuracy), (Some("done"), Some(70.0)));
    let loaded = store.load_review(newest).unwrap().unwrap();
    assert_eq!(loaded.status, "done");
    assert_eq!(loaded.review.unwrap(), review);
    assert_eq!(loaded.lines, vec![lines]);
    assert_eq!(store.analysis_backlog(None, true).unwrap(), 0, "done; the flag is cleared");

    // Changed settings: the result is outdated, nothing is queued for it.
    let key2 = AnalysisKey { thresholds: "t2".into(), ..key.clone() };
    store.set_analysis_key(&key2, AutoAnalyze::New).unwrap();
    assert_eq!(store.load_review(newest).unwrap().unwrap().status, "outdated");
    assert!(store.load_review(newest).unwrap().unwrap().review.is_none());
    let row = &store.list_games(&GameFilter::default(), None, 10).unwrap().rows[0];
    assert_eq!((row.analysis.as_deref(), row.user_accuracy), (Some("outdated"), Some(70.0)));
    assert_eq!(store.next_to_analyse(None, true).unwrap(), None);
    assert_eq!(store.next_to_analyse(Some(newest), true).unwrap(), Some(newest), "redone when opened");

    // "Everything": never analyzed games first (newest first), then outdated ones.
    store.set_analysis_key(&key2, AutoAnalyze::All).unwrap();
    assert_eq!(store.next_to_analyse(None, true).unwrap(), Some(middle));
    assert_eq!(store.analysis_backlog(None, true).unwrap(), 3);
    // A crash leaves "running"; it counts as cancelled and is taken again.
    let r = store.begin_analysis(middle, 8).unwrap();
    store.set_analysis_status(r, "running", 8, None).unwrap();
    assert_eq!(store.reset_interrupted().unwrap(), 1);
    assert_eq!(store.next_to_analyse(None, true).unwrap(), Some(middle));
    // A failed game is not retried in the background, but when opened again.
    store.set_analysis_status(r, "failed", 9, Some("x")).unwrap();
    assert_eq!(store.next_to_analyse(None, true).unwrap(), Some(oldest));
    store.forget_failed(middle).unwrap();
    assert_eq!(store.next_to_analyse(None, true).unwrap(), Some(middle));
    // Off: only opened games.
    store.set_analysis_key(&key2, AutoAnalyze::Off).unwrap();
    assert_eq!(store.next_to_analyse(None, true).unwrap(), None);
    assert_eq!(store.list_games(&GameFilter::default(), None, 10).unwrap().rows[1].analysis, None);
}

#[test]
fn insights_read_the_users_side_and_selections_and_ask_for_analysis() {
    use luft_core::game::Termination;
    use luft_core::review::{MoveClass, MoveReview, Phase, PlayerReview, Review};
    use luft_core::settings::AutoAnalyze;
    use luft_store::{AnalysisKey, EngineConfig};

    let mut store = Store::open_in_memory().unwrap();
    let mut vs_engine = game("live/3", Side::White, GameResult::WhiteWins, 3000, ITALIAN);
    vs_engine.black.name = "Engine".into();
    vs_engine.vs_computer = true;
    let mut unknown = game("live/4", Side::White, GameResult::Draw, 4000, ITALIAN);
    unknown.user_color = None;
    unknown.account = None;
    insert(
        &mut store,
        vec![game("live/1", Side::White, GameResult::WhiteWins, 1000, ITALIAN), game("live/2", Side::Black, GameResult::BlackWins, 2000, MATE), vs_engine, unknown],
        ImportedVia::Api,
    );
    let rows = store.list_games(&GameFilter::default(), None, 10).unwrap().rows;
    let id = |played: i64| rows.iter().find(|r| r.played_at == played).unwrap().id;

    let all = store.insight_games(&GameFilter::default()).unwrap();
    assert_eq!(all.iter().map(|g| g.played_at).collect::<Vec<_>>(), [1000, 2000, 3000], "oldest first, side unknown left out");
    let mate = &all[1];
    assert_eq!((mate.color, mate.outcome, mate.termination), (Side::Black, Outcome::Win, Termination::Checkmate));
    assert_eq!(mate.opponent, "Opp");
    assert!(mate.accuracy.is_none());

    let humans = GameFilter { computers: Some(false), ..Default::default() };
    assert_eq!(store.insight_games(&humans).unwrap().len(), 2);
    let options = store.insight_options().unwrap();
    assert_eq!((options.sources, options.time_classes, options.computers), (vec![Source::Chesscom], vec![TimeClass::Blitz], true));

    // A selection by id, in the list and in Insights; an empty selection matches nothing.
    let picked = GameFilter { ids: Some(vec![id(1000), id(3000)]), ..Default::default() };
    assert_eq!(store.summary(&picked).unwrap().total, 2);
    assert_eq!(store.summary(&GameFilter { ids: Some(vec![]), ..Default::default() }).unwrap().total, 0);
    assert_eq!(store.insight_games(&GameFilter { computers: Some(false), ..picked.clone() }).unwrap().len(), 1);

    // Accuracy comes only from the current analysis.
    let config = store.engine_config_id(&EngineConfig { engine_name: "SF".into(), engine_version: "SF".into(), nodes: 1, multipv: 1, hash_mb: 16 }).unwrap();
    let key = AnalysisKey { config, model_version: 1, thresholds: "t".into() };
    store.set_analysis_key(&key, AutoAnalyze::Off).unwrap();
    let analysis = store.begin_analysis(id(1000), 5).unwrap();
    let review = Review {
        moves: vec![MoveReview {
            ply: 1, color: Side::White, best_uci: None, ep_before: 0.6, ep_after: 0.55, ep_loss: 0.05,
            class: MoveClass::Best, is_only_move: false, is_key_moment: false, accuracy: 100.0, phase: Phase::Opening, contradicted: false,
        }],
        players: vec![
            PlayerReview { color: Side::White, accuracy: Some(88.0), accuracy_opening: Some(95.0), accuracy_middlegame: None, accuracy_endgame: None },
            PlayerReview { color: Side::Black, accuracy: Some(50.0), accuracy_opening: None, accuracy_middlegame: None, accuracy_endgame: None },
        ],
        middlegame_ply: None,
        endgame_ply: None,
    };
    store.save_review(analysis, &[], &review, 6).unwrap();
    let first = store.insight_games(&GameFilter::default()).unwrap().remove(0);
    assert_eq!((first.analysis_id, first.accuracy), (Some(analysis), Some(88.0)), "the user's side");
    // The user's own moves (White: odd plies), with the class and phase of the current analysis.
    assert_eq!(first.moves.iter().map(|m| m.ply).collect::<Vec<_>>(), [1, 3, 5, 7]);
    assert_eq!((first.moves[0].class, first.moves[0].phase, first.moves[1].class), (Some(MoveClass::Best), Some(Phase::Opening), None));
    assert_eq!((first.moves[0].ep_before, first.moves[0].ep_after), (Some(0.6), Some(0.55)), "expected points before and after, not swapped");
    let black = &store.insight_games(&GameFilter::default()).unwrap()[1];
    assert_eq!(black.moves.iter().map(|m| m.ply).collect::<Vec<_>>(), [2, 4], "Black's moves of the mate game");
    store.set_analysis_key(&AnalysisKey { thresholds: "t2".into(), ..key.clone() }, AutoAnalyze::Off).unwrap();
    assert!(store.insight_games(&GameFilter::default()).unwrap()[0].accuracy.is_none(), "outdated counts as not analyzed");
    store.set_analysis_key(&key, AutoAnalyze::Off).unwrap();

    // "Analyze the rest": the games without a current result are taken even with the setting off,
    // and Stop drops them again.
    assert_eq!(store.next_to_analyse(None, true).unwrap(), None);
    assert_eq!(store.unanalyzed(&humans).unwrap(), (4, false), "the mate game is left");
    assert_eq!(store.request_analysis(&humans).unwrap(), 1, "the analyzed game and the computer game stay out");
    assert_eq!(store.analysis_backlog_plies(None, true).unwrap(), 4);
    assert_eq!(store.request_analysis(&humans).unwrap(), 0, "asked once");
    assert_eq!(store.next_to_analyse(None, true).unwrap(), Some(id(2000)));
    let queued = store.list_games(&GameFilter::default(), None, 10).unwrap().rows;
    assert_eq!(queued.iter().find(|r| r.played_at == 2000).unwrap().analysis.as_deref(), Some("queued"));
    store.clear_new_game_flags().unwrap();
    assert_eq!(store.next_to_analyse(None, true).unwrap(), None);
    // 1 ms for the 8 half-moves of the first analysis of that game.
    assert_eq!(store.ms_per_ply().unwrap(), Some(0.125));
}

/// An update with a new rating model: the newest 20 games analyzed before are rated again in the
/// background, the others when asked for; nothing by itself with the automatic analysis off.
#[test]
fn a_new_model_rates_the_newest_games_again_and_the_rest_on_request() {
    use luft_core::review::{PlayerReview, Review};
    use luft_core::settings::AutoAnalyze;
    use luft_store::{AnalysisKey, EngineConfig};

    let review = Review {
        moves: vec![],
        players: vec![PlayerReview { color: Side::White, accuracy: Some(80.0), accuracy_opening: None, accuracy_middlegame: None, accuracy_endgame: None }],
        middlegame_ply: None,
        endgame_ply: None,
    };
    let file = std::env::temp_dir().join(format!("luft-test-update-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let everything = GameFilter::default();
    // 30 analyzed games (played at 1000 to 30000) and the newest two never analyzed.
    let setup = |store: &mut Store| {
        let games = (1..=32i64).map(|i| game(&format!("live/{i}"), Side::White, GameResult::WhiteWins, 1000 * i, ITALIAN)).collect();
        insert(store, games, ImportedVia::Api);
        let config = store.engine_config_id(&EngineConfig { engine_name: "SF".into(), engine_version: "SF".into(), nodes: 1, multipv: 1, hash_mb: 16 }).unwrap();
        let old = AnalysisKey { config, model_version: 6, thresholds: "t".into() };
        store.set_analysis_key(&old, AutoAnalyze::New).unwrap();
        for row in store.list_games(&GameFilter::default(), None, 100).unwrap().rows.iter().filter(|r| r.played_at <= 30_000) {
            let a = store.begin_analysis(row.id, 1000).unwrap();
            store.save_review(a, &[], &review, 1800).unwrap();
        }
        assert_eq!(store.next_to_analyse(None, true).unwrap(), None);
        AnalysisKey { model_version: 10, ..old }
    };
    let played = |store: &Store, id: i64| store.game_detail(id).unwrap().unwrap().game.played_at;

    // Off: nothing by itself, also after a restart, but on request.
    let mut off = Store::open_in_memory().unwrap();
    let new = setup(&mut off);
    off.set_analysis_key(&new, AutoAnalyze::Off).unwrap();
    assert_eq!(off.analysis_backlog(None, true).unwrap(), 0);
    let left = off.outdated_games(&everything).unwrap();
    assert_eq!((left.games, left.waiting), (30, 0));
    assert_eq!(left.ms, Some(30.0 * 800.0 * 0.4), "a share of a first analysis until games were rated again");
    assert_eq!(off.request_update(&everything).unwrap(), 30);
    assert_eq!((off.analysis_backlog(None, true).unwrap(), off.outdated_games(&everything).unwrap().waiting), (30, 30));
    assert_eq!(off.request_update(&everything).unwrap(), 0, "asked once");

    // Everything: all of them, as before, the never analyzed ones first.
    let mut all = Store::open_in_memory().unwrap();
    let new = setup(&mut all);
    all.set_analysis_key(&new, AutoAnalyze::All).unwrap();
    assert!(all.unanalyzed(&everything).unwrap().1, "nothing to ask for");
    assert_eq!(all.analysis_backlog(None, true).unwrap(), 32);
    assert_eq!(played(&all, all.next_to_analyse(None, true).unwrap().unwrap()), 32_000);

    // New games only: the newest 20 of the analyzed ones, newest first; the never analyzed two wait.
    let mut store = Store::open(&file).unwrap();
    let new = setup(&mut store);
    store.set_analysis_key(&new, AutoAnalyze::New).unwrap();
    assert_eq!(store.analysis_backlog(None, true).unwrap(), 20);
    let mut order = Vec::new();
    for _ in 0..3 {
        let id = store.next_to_analyse(None, true).unwrap().unwrap();
        order.push(played(&store, id));
        let a = store.begin_analysis(id, 5000).unwrap();
        store.save_review(a, &[], &review, 5080).unwrap();
    }
    assert_eq!(order, [30_000, 29_000, 28_000]);
    assert_eq!(store.outdated_games(&everything).unwrap().ms, Some(27.0 * 80.0), "measured by now");

    // Quit in the middle of the fourth: it is taken again after the restart, nothing is added.
    let fourth = store.next_to_analyse(None, true).unwrap().unwrap();
    store.begin_analysis(fourth, 6000).unwrap();
    drop(store);
    let mut store = Store::open(&file).unwrap();
    store.reset_interrupted().unwrap();
    store.set_analysis_key(&new, AutoAnalyze::New).unwrap();
    assert_eq!(store.next_to_analyse(None, true).unwrap(), Some(fourth));
    assert_eq!(store.analysis_backlog(None, true).unwrap(), 17);

    // Insights: 3 rated, 27 with the earlier rating, of which 17 wait; "Analyze the rest" takes
    // only the two never analyzed, "Update all" the others, and a new game goes before them.
    let left = store.outdated_games(&everything).unwrap();
    assert_eq!((left.games, left.waiting), (27, 17));
    assert_eq!(store.request_analysis(&everything).unwrap(), 2);
    assert_eq!(store.request_update(&everything).unwrap(), 27);
    assert_eq!(store.analysis_backlog(None, true).unwrap(), 29);
    store.clear_new_game_flags().unwrap();
    assert_eq!(store.request_update(&everything).unwrap(), 27, "after Stop it can be asked for again");
    store.insert_games(&[prepared(game("live/40", Side::White, GameResult::WhiteWins, 40_000, ITALIAN))], ImportedVia::Api, None, 77, None).unwrap();
    store.flag_new_games(77, 20).unwrap();
    assert_eq!(played(&store, store.next_to_analyse(None, true).unwrap().unwrap()), 40_000);

    // Other settings make results outdated too, but start nothing by themselves.
    store.clear_new_game_flags().unwrap();
    store.set_analysis_key(&AnalysisKey { thresholds: "t2".into(), ..new.clone() }, AutoAnalyze::New).unwrap();
    assert_eq!(store.analysis_backlog(None, true).unwrap(), 0);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn rating_lines_keep_pools_apart_and_follow_platform_and_time_filters_only() {
    let mut store = Store::open_in_memory().unwrap();
    let mut games = Vec::new();
    // 30 chess.com blitz games long ago, then 10 Lichess rapid games lately.
    for i in 0..40i64 {
        let mut g = game(&format!("live/{i}"), Side::White, GameResult::WhiteWins, 1000 * i, ITALIAN);
        g.white.rating_after = Some(1500 + i as i32);
        if i >= 30 {
            g.source = Source::Lichess;
            g.time_class = Some(TimeClass::Rapid);
            g.white.rating_after = Some(1800 + i as i32);
        }
        games.push(g);
    }
    let mut unrated = game("live/99", Side::White, GameResult::WhiteWins, 99_000, ITALIAN);
    unrated.rated = Some(false);
    unrated.white.rating_after = Some(1000);
    games.push(unrated);
    insert(&mut store, games, ImportedVia::Api);

    let lines = store.rating_lines(&GameFilter::default()).unwrap();
    let pools: Vec<(&str, &str, i64, i64)> = lines.iter().map(|l| (l.source.as_str(), l.time_class.as_str(), l.games, l.recent)).collect();
    assert_eq!(pools, [("chesscom", "blitz", 30, 30), ("lichess", "rapid", 10, 10)], "never mixed; most played lately first");
    let blitz = &lines[0];
    assert_eq!(blitz.points.len(), 20, "the last 20");
    assert_eq!((blitz.points[0].1, blitz.points[19].1), (1510, 1529), "oldest first, the unrated game left out");

    // Only the platform and time filters narrow; a result filter does not.
    let lichess = GameFilter { sources: vec![Source::Lichess], outcomes: vec![Outcome::Loss], ..Default::default() };
    let lines = store.rating_lines(&lichess).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!((lines[0].time_class.as_str(), lines[0].games), ("rapid", 10));
}
