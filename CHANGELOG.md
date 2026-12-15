# Changelog

Version = tag.

## Unreleased

- Slice 1: port to fs-objects 0.3.0 and fs-kernel-interfaces 0.7.0 (DEV-ONLY git `[patch]` at rev 41db408e until the registry serves it); fs-kernel-types 0.1.13: `StockItem` holds a `SpecificationRef`, `StockAmount` and `Shortage` a `Measure` (whole, positive, the unit of the stocked resource); `ResourceRepo::with_kinds` brings the published kinds; the kind of a hold is a typed `item_kind` member of the reservation (the note stays as it was; an old hold without it reads as a resource specification); a replay or twin in another unit than the stock is refused; only an empty unit text counts as pieces, any other unreadable legacy unit is refused. Test stores open with the fixed test owner. Written with the help of Claude Sonnet 5.5 (Anthropic).
- Skeleton of the module `resource` (workspace, CI callers incl. the windows job, metainfo, texts). The legacy booking of `fs-resources` (307e45a8) moves in as the next commits. Written with the help of Claude Sonnet 5.5 (Anthropic).
- The legacy booking of fs-resources (307e45a8) moved in (model, state, sweep, repository, traits, all tests). New: the port `Stock` (`hold`, `release`, `held`, `sweep`) with `HoldKey`, `StockItem`, `StockAmount`, `HoldWindow`, `Held`, `Shortage` (a number only if the seller shows stock) and `Released`; commands in `catalog/commands.json`.
- Stock port fixes after review: a hold sweeps with the repo clock (`ResourceRepo::with_clock`), never with the start of the window asked for (a future window ended valid holds, which oversold); the same key written by two processes is verified after the write (the oldest hold under it stays, the others withdraw and answer `Held(oldest)`); every Stock hold ends at its window, also on material (a hold nobody released expires). Write-then-verify is the INTERIM compare-and-set: it never oversells, but when two writers race for the last unit it may answer a false `NotEnough` to both.
