- zooming does not scale where the cursor is (or center of the screen if using the zoom buttons in the dropdown), and zooming leaves UI elements (like the city names, the reticles for selecting units / cities and other items) at a weird scale - those should scale with the zoom.

- The minimap shows a weird shape right now that is technically correct but realistically not something that should be shown - show the minimap in the same way as the original game. Write a minimap markdown file dedicated to how it works in the base game, then emulate that exactly (but with our additions of click-and-drag to move + scaling with zooming)

- The unit movement feels wrong - in base CTP2, when you move a unit, it deselects that unit and stops the movement from still happening. In this one, it works like CTP1 where the movement selector is still visible after moving

- The right click -> move option will automatically move the unit when clicked since it registers the same click for selecting "move" as the click that moves the unit. Please fix that.

- Acceleration is too slow when it is toggled in the settings (for moving the map). Make it 2x faster and add a slight deceleration (very slight).

Additionally, align the client to communicate with the server properly for all of these changes (and visibly surface these properly). The pollution bar should work now, for example, as well as the gold and public works. Moving units onto coracles that are not full should be valid-looking in the client (same with all other forms of transport) and it should actually work with the sound effect and everything. Same with unloading.

### 1. Coracle movement

- Coracles correctly distinguish shallow water from deep ocean; Longships retain their broader movement permissions.
- Legal-action offers, pathfinding, immediate moves and retained journeys now use consistent source movement masks.
- Applicable city, road and owner-wonder exceptions remain supported—no blanket ocean prohibition.
- Capacities remain distinct: Coracle 1, Longship 2.

### 2. City yields and construction estimates

- City-center yields now add to terrain yields, rather than replace them, including river and completed-improvement contributions.
- Before modifiers, desert production is 15, mountain production 30.
- Construction estimates use each item’s actual price. Queue estimates subtract stored production; candidate estimates use full cost.
- New retail startup selects this correction; existing immutable game pins aren’t silently changed.

### 3. Embarking units and armies

- Added authoritative whole-army/group boarding, including applicable adjacent boarding.
- The server validates exact membership, ownership, compatible carriers, capacity and movement before loading anything.
- Rejected requests leave the group unchanged; passengers leave their armies through server callbacks when boarding succeeds.
- Fixed the original feasibility/loading-order mismatch that could produce partial boarding.
- Unloading remains the existing separate single-passenger operation, not atomic group unloading.

 Example:

 ```json
   {
     "boarding_version": "ctp2-army-boarding-v1",
     "army_id": "troops",
     "passenger_unit_ids": ["p1", "p2"],
     "transport_ids": ["ship"]
   }
 ```

### 4. Global pollution

- Snapshots expose global_pollution with current level and next trigger.
- Explicit statuses: available, disabled, unavailable; unknown is not reported as zero.
- Uses authoritative retained pollution history—not hidden-tile sums—and exposes no private breakdown.
- Fixed obsolete-wonder handling in pollution reductions.

### 5. Research chooser estimates

- Added research.candidate_forecasts, providing a separate cost, applicable progress, rate and turn estimate for each offered technology.
- Highlighting a candidate doesn’t select it or spend/reset science.
- Forecasts follow the actual game pin’s target-switch rules.
- Zero research production reports stalled appropriately; unavailable inputs aren’t invented.

### 6. Rush-buy and turn ordering

- Corrected the supported timing policy to payment → owner-end funding → next owner-begin production.
- Payment alone does not create a defender.
- Attacks before that begin encounter no purchased unit; attacks afterward can encounter the legitimately completed defender.
- Quotes now match difficulty-adjusted charges; overflow cannot turn expensive purchases into cheap ones.
- Paid/funded work reports “awaiting owner begin,” including zero-production cases.
- No adjacent-enemy purchase ban or arbitrary extra delay was introduced.

 Verification: Boarding, research and rush-buy have supported-profile four-mode HTTP/PostgreSQL coverage, including replay and rollback. Broader native AI integration, default
 activation and full-game acceptance remain unfinished.

Fix the client-owned November 9 gameplay defects in ctp-client. Follow AGENTS.md, use the existing PLAN.md/checklists, work test-first, preserve current UI scaling, and commit
 normally after required lint-fix, strict lint, relevant tests/coverage and hooks. Do not modify the server or unrelated work already in progress.

   Investigation evidence:

- Local game 239, receipt 634 contains a loaded Coracle and SIX valid disembark offers.
- Feeding that receipt into the client recognizes its cargo, enables semantic Unload, and parses all six offers.
- An offline server execution of an advertised unload succeeds.
- The Settler encounter around turn 35 involved a Warrior at (21,63), Settler at (21,64), and Warrior movement=0, first_move=false.
- Later receipts 633/634 advertise combat against that Settler at (20,65); the client accepts the offer.
   Use retained data read-only for investigation. Automated tests must use accurate, fileless mocks—not the running server or database.

   Implement these three capabilities:

   1. Repair the visibly disabled/missing Unload button.
      - src/gameplay/runtime/controls.rs binds Unload to order slot 10 and correctly enables it for recognized cargo.
      - src/gameplay/runtime/render/panel.rs::order_icons omits slot 10. It returns no icon, and rendering consequently paints the button disabled regardless of its semantic
 enabled state.
      - Restore the original upsi03.rim Unload icon and consistent native/accessibility enabled behavior.
      - Add a native rendering regression that would fail with the missing icon. Checking only the semantic control is insufficient.
      - Verify pointer activation, U, cargo inspection/selection, targeting, cancellation and received-state reconciliation.

   2. Support moving a loaded carrier toward an adjacent legal landing cell.
      - The current movement dispatcher treats this as ship movement rather than invoking unloading.
      - Route the explicit shore-directed gesture through the existing authorized unload workflow when current server disembark offers permit it.
      - Preserve selected/all-cargo semantics, shared treaty confirmation, exact passenger identities and receipt-only mutation.
      - Reuse existing receipt-serialized single-passenger commands; do not invent atomic server unloading, optimistically land passengers, or send an illegal sea-unit land move.
      - Cursor/path feedback and execution must agree.
      - Cover no offer, exhausted cargo, foreign/stale targets, changed selection, Pending, cancellation, duplicate input and partial completion.
      - Persistent multi-turn sail-then-unload is a separate server-contract dependency. Do not fake it by remembering an unacknowledged client-only order across
 turns/reconnects.

   3. Explain attack unavailability accurately.
      - The pictured Settler was not rejected because it was a civilian or invisible: the Warrior had exhausted its movement through an existing retained journey.
      - Replace misleading “Destination only; route unavailable” feedback for this known situation with a clear movement-exhaustion explanation.
      - Preserve exact server combat-offer authorization. Do not synthesize attacks, restore movement, bypass diplomacy, or assume every missing offer means exhausted movement.
      - Test exhausted movement/no quote, restored movement with a valid quote, and unrelated missing/invalid-offer cases.

   Trace the released original source and installed LDL/art before implementation:

- UnitControlPanel.cpp and controlpanelwindow.cpp order delivery/cargo callbacks.
- Orders.txt::ORDER_UNLOAD, controlpanel.ldl order slot 10.
- ArmyData.cpp::ExecuteUnloadOrder, FinishUnloadOrder and UNIT_ORDER_MOVE_THEN_UNLOAD.
- Original movement/attack and treaty-warning chains.
   Document these decisions beside the implementation with the required multi-line provenance comments.

   Do NOT “fix” the following by altering client numbers:

- Production carryover is deleted by server editProduction.
- Missing fiscal initialization leaves this game effectively at 100% science/0% public works.
- The active server economy omits surrounding-terrain collection.
   Keep balances, production rates, prices and forecasts server-authoritative.

   Deliver a bounded committed workflow with exact mocked envelopes/receipts, native pixel evidence for Unload, regression results, and any remaining server dependency stated
 explicitly.

Additional:

```

I reproduced the first issue with your stored receipts and traced the second to explicit client fallback code.

 1. Build estimates appear only after adding something to the queue

 Cause: the server exposes the production rate only when a queue head exists, and the client incorrectly depends on that queue-head forecast for every candidate’s estimate.

 Your actual game 239 receipts show:

 ┌───────────────────────────────────────────┬──────────────────────────────┬───────────────────────────┐
 │ State                                     │ Server production forecast   │ Client’s Warrior estimate │
 ├───────────────────────────────────────────┼──────────────────────────────┼───────────────────────────┤
 │ Receipt 2, city just founded, queue empty │ status: "no-target"; no rate │ ---                       │
 ├───────────────────────────────────────────┼──────────────────────────────┼───────────────────────────┤
 │ Receipt 3, Warrior added                  │ rate: 20, turns: 8           │ 8                         │
 └───────────────────────────────────────────┴──────────────────────────────┴───────────────────────────┘

 There was no intervening economic development needed to calculate this. Adding the item merely makes the server publish information it could already calculate.

 ### Server defect

 internal/gameplay/engine/forecasts.go::Inspector.Production returns immediately for an empty queue:

 ```go
   if len(city.Queue) == 0 {
       result.Status = "no-target"
       return result
   }
 ```

 That happens before calculating the city’s effective production rate. The server supplies available production choices and their costs, but withholds the rate needed to estimate
 them.

### Client defect/dependency

 src/gameplay/ui_model/management/build/estimates.rs uses city.production_forecast for both:

- The current queue head’s remaining turns.
- Every unqueued candidate’s full-cost estimate.

 Its rate helper also accepts only estimated or completed statuses. I verified that adding a rate to a no-target forecast alone still leaves the client displaying ---.

### What retail does

 Released EditQueue::UpdateChoiceLists calls:

 ```cpp
   m_cityData->HowMuchLonger(prodRemaining)
 ```

 That overload accepts the candidate’s cost and calculates its duration without requiring an existing queue head.

### Required fix

 Both engineers have work:

- Server: expose an authoritative effective production rate independently of queue occupancy, or publish per-candidate forecasts. Preserve genuine stalled/unavailable states and
   applicable adjusted costs.
- Client: consume that observation for candidate estimates independently of the queue-head forecast.

 The player should not have to queue an item to discover its build time. This is not a legitimate “wait until the city has produced once” limitation.

 ────────────────────────────────────────────────────────────────────────────────

 1. Movement shows a destination line instead of the actual route

 This is not merely missing graphics. The client deliberately substitutes a destination line, and the server explicitly does not advertise a route-preview contract.

 There are two separate client shortcuts.

### A. Route calculation is bypassed

 In src/gameplay/runtime/movement.rs::computed_path_between, when the server supports retained movement orders, the client returns:

 ```rust
   journeys::world_line(state, start, target)
 ```

 That function constructs destination geometry without consulting terrain. It does not calculate the unit’s route around water, mountains or other obstacles.

 The client contains a terrain-aware search below this branch, but normal retained-order gameplay bypasses it.

### B. Rendering discards intermediate route points anyway

 src/gameplay/runtime/render/movement.rs::route_style treats every authoritative game as an unquoted destination preview.

 Then render/movement/scene.rs::Scene::capture keeps only the final point and draws the yellow origin-to-destination vector.

 Even supplying a proper multi-tile path would not fix the display without changing this rendering gate. Simply flipping the server feature flag would not fix it either.

### What the server currently provides

 Actual receipts advertise:

 ```json
   "retained_movement_orders": true,
   "unit_route_preview": false
 ```

 Retained orders contain the destination, not the planned route or movement-turn boundaries.

 The server does calculate paths during execution. Its retained-movement implementation uses terrain-aware routing and recalculates as conditions change. Therefore:

 The displayed straight line is not evidence that the server intends to move straight through obstacles. The client is not displaying the server’s calculated route.

### Does this require more server information?

 For a useful preview over fully known terrain, not necessarily. For a preview reliably matching the authoritative planner, server integration is the appropriate solution.

 I verified that existing projected information can support actual routing: using the server’s existing projection-based planner on a controlled map with water blocking the
 direct route produced:

 ```text
   Start: (0,1)
   Destination: (4,1)
   Blocked water: (2,1)
   Route: (1,0) → (2,0) → (3,0) → (4,1)
 ```

 So it would be wrong to say that no route can be calculated from the existing public data.

 However, the client’s existing simplified search is not equivalent to the complete server movement rules. Accurate previews must account for army membership, movement masks,
 first-move rules, movement costs, ZOC, transport behavior and applicable fuel constraints—not just connect terrain tiles.

### Required fix

 For this server-authoritative client, I recommend:

- Server: expose a read-only, viewer-safe route preview using the movement logic appropriate to actual execution. Bind it to the current revision, actor/group and destination.
   Explicitly distinguish complete, partial, blocked and unknown routes; never reveal hidden terrain or occupants.
- Client: consume the returned route, remove both straight-line fallbacks for supported previews, and render its individual legs and valid movement-turn indicators.
- Treat previews as forecasts, not irrevocable promises: execution still revalidates changing conditions.

 Retail SelectedItem::SetDrawablePathDest invokes UnitAstar::FindPath, and TiledMap::DrawLegalMove walks the resulting path, applying movement-budget colours and indicators. Our
 current destination-only substitute does not reproduce that behavior.

 Bottom line: empty-queue estimates need a server observation and client binding correction; proper movement previews need actual route-planner integration plus client rendering
 changes—not merely matching line artwork.

 No project files, server files or saved-game state were changed.

```
