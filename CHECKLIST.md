# Checklist: fs-module-resource

Idea: module-resource = the one stock authority: the legacy resources booking (moved from fs-resources 307e45a8) plus the port `Stock` and the kinds Product / ProductGroup (extend the resource-specification kit).

These are the open items for this repo.

- [x] TP-2: move the legacy booking (sweep, stock, booking, reservation_ops and what they stand on, with all legacy tests) from fs-resources 307e45a8 (2026-12-14).
- [x] TP-2: the port `Stock` (`hold`, `release`, `held`, `sweep`; idempotent on `HoldKey`; expiry; no number unless the seller shows stock; race tests incl. two locks on one store) (2026-12-14).

## Blocked on fs-kernel-types 0.1.13 (kit, Gtin, SpecificationRef do not exist yet)

- [ ] `StockItem` (a resource id today) becomes `SpecificationRef` (T5); `StockAmount` (a count today) becomes `Measure` (T7, with `Quantity::scaled`).
- [ ] Kind `Product` extends `RESOURCE_SPECIFICATION` (`gtin`, `sku`, `mpn`, `brand`), kind `ProductGroup` extends `Product` (`variesBy`, `productGroupID`), declared on the module sheet; price, stock, condition and place stay in the seller's resource (T3, T4).
- [ ] `Gtin` scope (Global / Restricted, P1): the shared-Product match uses Global GTINs only; test row: two sellers with the same 2x-prefix number get two Products.
- [ ] Shared Products come from an open catalog import (P2), never founded by a first seller: a connection/format package card.

## Port and service

- [ ] NEXT SLICE 2 (after the port to fs-objects 0.2 / fs-kernel-interfaces 0.7 and the stand-in types): the service crate `fs-resource-service` (`ModuleCore` adapter of fs-kernel-module, forms, texts, composition root) and the conformance kit run by every implementor of `Stock`; `release.yml` is kind library until the service crate exists; then switch it back to kind module naming `fs-resource-service`.
- [ ] Wire the commands of `catalog/commands.json` (`resource.stock.hold|release|held`) to the port; the legacy capability ids (`resource.create` ...) join the catalog.
- [ ] Market side (not this repo): `IntentQuantity::commit` delegates to `Stock::hold` through the door for stocked intents (T6).
- [ ] fs-objects (card there): a conditional put or one write transaction (compare-and-set); then `stock_port.rs` replaces write-then-verify, which is the INTERIM: no oversell, but a race for the last unit may answer a false `NotEnough` to both writers.
- [ ] `stock_shown` (whether a refused hold names the free quantity) comes from the seller's settings profile, not a builder flag; the hold window length and the key's shape are the market's data.
- [ ] Sweep: run `Stock::sweep` on a timer from the service; an index on holds (`origin = stock`) replaces the in-memory filter over confirmed reservations.
- [ ] NEXT SLICE 1 (do first, then slice 2): port the moved code from fs-objects 0.0.6 / fs-interfaces 0.0.27 (git tags of the legacy source) to fs-objects 0.2 and fs-kernel-interfaces 0.7; amounts as `Measure` on the wire (D5b, append only).
- [ ] Legacy leftovers named in the old crate: `Items` / `Reservations` ... still take bare `u32` / `&str` in their signatures (refactor when touched, section 7a.7).
- [ ] Remove the development patch (none yet) and take registry versions when the DEV-ONLY line is gone; first CI run on the branch head (fmt, clippy, tests, the windows job).
- [ ] Program side: fs-resources becomes a pure description over this module (zero own code, section 12); the legacy repo is not changed here.

Prepared with the help of an AI assistant (Claude).
