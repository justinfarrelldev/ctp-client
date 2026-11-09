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
