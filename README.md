# fs-module-resource

The resource module: what we have (things, rooms, material), who has time, what we need and who offers it. It is the ONE stock authority: a market intent or a recipe that needs stock tells this module what to hold (the port `Stock`: `hold`, `release`, `held`, idempotent on the market key) and gets yes or not enough. Products and product groups are kinds on its sheet over the resource-specification kit of fs-kernel-types (not released yet, see CHECKLIST.md).

## Status

The move of the legacy booking from `fs-resources` (commit 307e45a8): resources, reservations, capacity, needs and offers on the object store, with the pure sweep arithmetic, and the new port `Stock`. Working version, only lightly tested, may change. Open items: CHECKLIST.md.

| crate | what |
|---|---|
| `fs-resource-module` | model, state, sweep, the store-backed repository (moved), the port `Stock` |

## Part of FreeSynergy

FreeSynergy is a family of programs that are free for everyone and keep your data yours. The documentation, the manifesto and the overall plan live in [fs-documentation](https://github.com/FreeSynergy-Net/fs-documentation).

## AI participation

This repo was prepared with the help of an AI assistant (Claude, by Anthropic). Texts and plans written by it are marked as such, and a person reviews what is published.
