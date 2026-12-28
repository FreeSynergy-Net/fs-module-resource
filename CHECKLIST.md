# Checklist: fs-module-resource

Idea: module-resource = the one stock authority: the legacy resources booking (moved from fs-resources 307e45a8) plus the port `Stock` and the kinds Product / ProductGroup (extend the resource-specification kit).

These are the open items for this repo.

- [x] TP-2: move the legacy booking (sweep, stock, booking, reservation_ops and what they stand on, with all legacy tests) from fs-resources 307e45a8 (2026-12-14).
- [x] TP-2: the port `Stock` (`hold`, `release`, `held`, `sweep`; idempotent on `HoldKey`; expiry; no number unless the seller shows stock; race tests incl. two locks on one store) (2026-12-14).

## fs-kernel-types 0.1.13 (served by the registry now)

- [x] `StockItem` (a resource id today) becomes `SpecificationRef` (T5); `StockAmount` (a count today) becomes `Measure` (T7, with `Quantity::scaled`) (2026-12-15; `Quantity::scaled` is not needed by the port, the amount is a whole count; scaling is the recipe's).
- [ ] A real link from a shared Product (`SpecificationRef`) to the seller's resource: today the target of the reference IS the `urn:uuid:` of the resource (interim, `StockItem::of`); the service decides the link (a field on the resource).
- [ ] The resource unit is free text in the legacy `Resource.unit`; read as `UnitRef`; an EMPTY text counts as `ucum:{piece}`, any other unreadable text (a bare `kg`) is refused by the stock port. A typed unit on the resource (and `Measure` in the wire schema, D5b, append only) replaces the reading.
- [ ] Kind `Product` extends `RESOURCE_SPECIFICATION` (`gtin`, `sku`, `mpn`, `brand`), kind `ProductGroup` extends `RESOURCE_SPECIFICATION` too (a member is not a kind of its group) (`variesBy`, `productGroupID`), declared on the module sheet; price, stock, condition and place stay in the seller's resource (T3, T4).
- [ ] `Gtin` scope (Global / Restricted, P1): the shared-Product match uses Global GTINs only; test row: two sellers with the same 2x-prefix number get two Products.
- [ ] Shared Products come from an open catalog import (P2), never founded by a first seller: a connection/format package card.

## Port and service

- [x] NEXT SLICE 2: the service crate `fs-resource-service` (`ResourceCore`: `ModuleCore` adapter of fs-kernel-module over the port `Stock`, `ResourceService` per connection, composition root `build` over `objects.db` + `private.db`, forms `single-record@1.2.0`, texts) runs the contract suite `module_v1` of fs-kernel-module (0 failures, 90 rows checked, the rest skipped with a reason); `release.yml` is kind module again naming `fs-resource-service` (release plan probe passes locally) (2026-12-15). The port kit run by every implementor of `Stock` is the next card.
- [x] Wire the commands of `catalog/commands.json` (`resources.stock.hold|release|held`) to the port (2026-12-15; `hold` takes the optional `unit` and `kind`, an empty unit counts pieces; a release or look-up of nothing held is `unknown-record`, the port stays idempotent).
- [ ] The legacy capability ids (`resource.create` ...) join the catalog and the service (they are not served yet).
- [ ] Market side (not this repo): `IntentQuantity::commit` delegates to `Stock::hold` through the door for stocked intents (T6).
- [ ] fs-objects (card there): a conditional put or one write transaction (compare-and-set); then `stock_port.rs` replaces write-then-verify, which is the INTERIM: no oversell, but a race for the last unit may answer a false `NotEnough` to both writers.
- [ ] `stock_shown` (whether a refused hold names the free quantity) comes from the seller's settings profile, not a builder flag; the hold window length and the key's shape are the market's data.
- [x] Sweep: run `Stock::sweep` on a timer from the service (`Sweeper`, every 60 s until the stop of the module; test with paused time) (2026-12-15).
- [ ] Sweep: an index on holds (`origin = stock`) replaces the in-memory filter over confirmed reservations.
- [x] NEXT SLICE 1 (do first, then slice 2): port the moved code from fs-objects 0.0.6 / fs-interfaces 0.0.27 (git tags of the legacy source) to fs-objects 0.3.0 and fs-kernel-interfaces 0.7.0 (2026-12-15); amounts as `Measure` in the port. The `Measure` fields of the wire schema (D5b) stay open (line above).
- [ ] Port kit: a conformance kit of the port `Stock` (behind a feature, like `fs-recipe-module`), run by every implementor (today only `ResourceRepo`).
- [ ] Log the holds for taking back (the service says level 1: `changes` empty, `revert` is `not-revertible`); then `release` can revert `hold` and the level 2 rows of the suite run.
- [ ] Advisors: the suite rule "a create twice makes two records" (18) and the rule "a command on a record that is not there is `unknown-record`" meet the port idempotent on its key: the service answers a hold with no record id and a release or look-up of nothing held with `unknown-record`. Confirm, or give the contract a marker for a command idempotent on a caller key.
- [ ] The service reads items against the base kinds (`ResourceCore::with_kinds`); the published kinds with `Product` come in with the Product card above.
- [ ] Windows and package check of the module kind: first CI run of `release.yml` on a tag (only the plan probe was run locally); the pin-only commit removes the DEV-ONLY patch block (now 16 crates of three repos).
- [ ] Legacy leftovers named in the old crate: `Items` / `Reservations` ... still take bare `u32` / `&str` in their signatures (refactor when touched, section 7a.7).
- [ ] Move legacy unit texts to typed ones: every stocked `Resource.unit` written before the typed unit (bare `kg`, `piece`, ...) becomes a `UnitRef` text (migration or typed field), so the stock port stops refusing it.
- [ ] Remove the DEV-ONLY `[patch."https://github.com/FreeSynergy-Net/fs-crates"]` (git rev 41db408e) for fs-kernel-interfaces 0.7.0 (the registry does not serve it yet; pin-only commit) and take registry versions when the DEV-ONLY line is gone; first CI run on the branch head (fmt, clippy, tests, the windows job).
- [ ] Program side: fs-resources becomes a pure description over this module (zero own code, section 12); the legacy repo is not changed here.
- [ ] N1 (advisor 3d): a replay of `hold` compares resource + units only, not the item kind: a replay with another kind on the same resource answers `Held` with the stored kind. Compare the kind too (or refuse), with a test row.
- [ ] 2026-12-15 `SWEEP_EVERY` (60 s) becomes data (a setting read by the service), not a constant in code (section 7a.10).

Prepared with the help of an AI assistant (Claude).
- [ ] 21.12. Compare-and-set without conditional put in the object store · Two processes must not oversell; the store has no conditional put, so the interim is write under lock then verify after write (possible false not-enough answers) (decision needed)
- [ ] 21.12. Empty unit means pieces on the wire · Whether an empty unit text (meaning pieces) is acceptable on the wire or unit must be required (decision needed)
- [ ] 21.12. First CI run on a tag · release.yml is kind module naming fs-resource-service; only a local plan probe ran
- [ ] 21.12. Fixed sample source in fs-module-resource, replacing the sample block of the marketplace description
- [ ] 21.12. Holds are not logged · The service reports log level 1 (no change log, not revertible); level 2 rows are skipped
- [ ] 21.12. Kit types for stock still missing from fs-types · Stock item and stock amount are stand-ins (specification reference, measure) because the kit types of fs-types 0.1.13 do not exist yet; the stand-ins must be replaced once the kit ships
- [ ] 21.12. Legacy capability ids, index on holds, published kinds with product · Legacy capability identifiers are not served, holds have no index, and published kinds with product are open
- [ ] 21.12. Module trait conformance for the service · The one module trait conformance check (every module implements the module trait) is open until the service crate exists
- [ ] 21.12. Port conformance kit for stock · A kit run by every implementor of the stock port is open; only the resource repository implements it today
- [ ] 21.12. Product and ProductGroup kinds · Product extends the resource specification (gtin, sku, mpn, brand); ProductGroup extends the resource specification too (not Product); planned, not built
- [ ] 21.12. Product page and 3D view · the 3D view without a model shows "no 3D model yet"; members show their own barcode, price and stock; members without a look show the group's
- [ ] 21.12. README lists only the module crate · Out of date; service crate is on main
- [ ] 21.12. Real link from a shared Product to the seller's resource · Today the reference target is the urn:uuid of the resource (interim)
- [ ] 21.12. Remove the development patch · Workspace patch is development only
- [ ] 21.12. Resource module first main and service · first main created at b87efc80 with check red; the service slice 2 with msrv red waits for a MSRV decision
- [ ] 21.12. Resource module slices (TP-2) · Port to fs-objects and interfaces 0.7 with stand-in types, then a service crate fs-resource-service, then release.yml back to module kind; product kinds; GTIN scope; open catalog import (started)
- [ ] 21.12. Shortage shows zero · Shortage of zero shows "0" where it should show "unknown"
- [ ] 21.12. Sweep interval as data · SWEEP_EVERY becomes data; replay ignores item kind
- [ ] 21.12. Tag fs-module-resource (library first, then service crate, release caller and metainfo.xml) · Needed before the marketplace program can pin it.
- [ ] 21.12. Typed unit for legacy free-text units · Units written as free text fall back to piece units only when empty; any other text is refused, and a card asks to move legacy unit texts to typed ones (started) (decision needed)
- [ ] 21.12. Typed wire schema for measures and a real product-to-seller link · The wire schema for measures and the link from product to seller resource are unbuilt cards

## VG-3: Product and ProductGroup as kind sheets (28.12.2026; cut "variants and galleries" D4/D5)

- [x] Sheet source `sheet/commands.toml` (HYBRID shape): `Product extends ResourceSpecification` (`gtin`, `sku`, `mpn`, `brand`, `group`), `ProductGroup extends ResourceSpecification` too (D4: a member is not a kind of its group; `group` is only a reference) (`varies_by`, `product_group_id`); texts in `texts/en.mf2` (28.12.2026; source only, not read yet).
- [ ] HYBRID shape (the sheet reader with `[[kinds]]` and the gate `fs-blueprint commands --check` are on the release tool main; the sheet lives in `sheet/commands.toml`, no committed generated file for it): CI must run `fs-blueprint commands --hybrid` on this repo; NOT verified that the hybrid packager keeps the committed native `catalog/commands.json`, nor that one module may carry the native contract `resources` and the sheet contract `resources` together (the header of the sheet may need its own contract name). Then the host-side parent check.
- [x] German texts of the new words (`texts/de.mf2`, 28.12.2026; proofreading later).
- [ ] Member of a group (V4) resolves its fields over the field-state Prototype object of fs-types (`field_states`: inherit / own / empty; template rule = its own group): a member without own value shows the group's, with own its own, empty shows none (test T4). Needs the `group` reference read by the service.
- [ ] `hasVariant` on the wire = the members of a group (schema.org); the internal word "variant" (rule 7a.8, `Depiction`) is never a member; mapped when the AS2 view of Product is written (test T5: members have own GTINs, variants never get one).
- [ ] Look of a product (2D picture / 3D model): the field `depiction` as a `Depiction` of fs-types (`Medium` axis) once the sheet reader supports a media-set field; galleries (fs-galleries) ask `show(&Surroundings)`.
- [x] Naming rule (user 28.12.2026: objects singular, modules plural): the module word is `resources` (commands.json, sheet header, capability ids `resources.stock.*`, text keys, socket `resources.sock`, tests); the crate names `fs-resource-*` and the repo name follow the repo rename wave (card at the release tool). Kinds of the sheet are singular (`product`, `product-group`).
- [ ] `gtin` stays plain text on the sheet until its home exists: the user's ruling (28.12.2026) is that a GTIN is its own small object (`fs-object-gtin`: GS1 check digit, 14-digit form, Global/Restricted scope), not a basic of the frozen `fs-types`; no sheet reader known to read a basic `gtin`. The field then becomes a reference or a value of that object; probe row by sha that the sheet loads before the change (as for maps).
- [ ] Extension shape (paper "Module extensions", 28.12.2026): Product and ProductGroup are the natural first extension `resources-products` of the module; decide after the paper's rule is accepted, then move the sheet there.
