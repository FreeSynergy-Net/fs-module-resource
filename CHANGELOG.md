# Changelog

Version = tag.

## Unreleased

- Skeleton of the module `resource` (workspace, CI callers incl. the windows job, metainfo, texts). The legacy booking of `fs-resources` (307e45a8) moves in as the next commits. Written with the help of Claude Sonnet 5.5 (Anthropic).
- The legacy booking of fs-resources (307e45a8) moved in (model, state, sweep, repository, traits, all tests). New: the port `Stock` (`hold`, `release`, `held`, `sweep`) with `HoldKey`, `StockItem`, `StockAmount`, `HoldWindow`, `Held`, `Shortage` (a number only if the seller shows stock) and `Released`; commands in `catalog/commands.json`.
