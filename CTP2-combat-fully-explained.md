# CTP2 combat: mechanics, presentation and integration specification

## Authority and how to read this document

This is a **released-source specification, not a claim that the client already implements the complete battle screen**. Source paths below are relative to `ctp2_source/ctp2_code/`; installed data paths are relative to `ctp2/ctp2_data/`. Symbol names identify the operative implementation, including differences between superficially similar functions. Apolyton Edition code is not an authority for this document. The distinction between released behavior, defects excluded from a new implementation, supplied reference variants and server integration is intentional. [S1–S20]

The ordinary battle is **an attacking army versus the defending cell's units**, not a sequence of user-selected defending armies. Combat-field columns are tactical depth; rows are lanes. The battle view is an animated presentation of combat events, not a separate player-controlled tactical game. [S1, S2, S3, S5, S6]

### Primary source index

| Key | Released source / data and decisive symbols |
|---|---|
| S1 | `gs/gameobj/ArmyData.cpp`: `CanFight`1105, `Bombard`4306, `MoveIntoForeigner`5582, `VerifyAttack`5676, `Fight`6510, `ExecuteMoveOrder`; `gs/world/WrlUnit.cpp::World::GetArmy`, `gs/world/Cell.cpp::Cell::GetArmy` |
| S2 | `gs/gameobj/armyevent.cpp`: `BattleEvent`886, `AftermathEvent`913, `ArmyVictoryMoveOrderEvent`; `gs/gameobj/combatevent.cpp`: `RunCombatEvent`22, `StartCombatEvent`88 |
| S3 | `gs/gameobj/CTP2Combat.h`: dimensions, types, columns, `CombatUnit::{IsAlive,IsActive}`, `CTP2Combat` API; `CTP2Combat.cpp`: `CombatUnit` constructors/`DeductHP`, all `CombatField` operations, `CTP2Combat`877–1356 |
| S4 | `gs/gameobj/UnitData.cpp`: `GetAttack`1344, `GetPositionDefense`3514, `GetOffense`3573, `GetDefense`3592, `SetHP`5012, `SetVeteran`, `GetHP`5085; `gs/gameobj/CityData.cpp::{GetOffenseBonus,GetDefendersBonus,GetDefendersBonusNoWalls}`; `gs/gameobj/buildingutil.cpp::{buildingutil_GetDefendersBonus,buildingutil_GetCityWallsDefense,buildingutil_GetOffenseBonusLand,buildingutil_GetOffenseBonusWater,buildingutil_GetOffenseBonusAir}`; `gs/gameobj/Readiness.cpp::{GetHPModifier,GetReadyHP,SetLevel,BeginTurn}` |
| S5 | `ui/interface/battle.cpp`: `Initialize`100, `MakeAttackers`255, `MakeDefenders`273, `PositionUnit`329, `AddUnitAttack`353, `AddUnitExplosion`369, `AddUnitDeath`400, `GrabEventQueue`87 |
| S6 | `ui/interface/battleview.cpp`: `SetBattle`/`UpdateBattle`, `GetAttackerPos`212, `GetDefenderPos`228, both actor comparators/draw methods, `UpdateDisplay`, `Process`, actor removal; `battleview.h`: facings1/5 and12 actors per side |
| S7 | `ui/interface/battleevent.cpp`: event data constructors, `ProcessPlacement`134, `ProcessAttack`176, `ProcessExplode`253, `ProcessDeath`342, `Process`427, `DrawExplosions`446, `GetActor`472, `RemoveDeadActor`504 |
| S8 | `gfx/spritesys/battleviewactor.cpp`: initialization/action queue, `GetAnim`280, `MakeFakeDeath`322, `DrawDirect`389, `DrawHealthBar`435; `Actor.h`: actor center offsets |
| S9 | `ui/interface/battleviewwindow.cpp`: initialization/control construction, `SetupBattle`, `UpdateBattle`, `EndBattle`, `DrawThis`, `Idle`/`Refresh`, Exit/Retreat callbacks and `RemoveBattleViewAction::Execute` |
| S10 | `gfx/spritesys/director.cpp`: `Director::AddBattle`2781, `dh_battle`4129; `ui/interface/controlpanelwindow.cpp`: order-delivery/targeting; `ui/interface/UnitControlPanel.cpp`: `UpdateOrderButtons`, `GiveOrder` |
| S11 | Installed `english/uidata/layouts/battleview.ldl`: `BattleViewWindow` and every child; `BattleViewTerrainTable`, `BattleViewCityTable` |
| S12 | Installed `english/uidata/layouts/ctp_template.ldl`: `CTP2_STANDARD_FONT`, `CTP_GREY_TITLE_FONT`, `CTP2_STATIC_BACKGROUND`, `CTP2_GENERIC_ARROW_BUTTON`, darkened text displays14/20, sizable text-button inheritance |
| S13 | `gfx/spritesys/UnitActor.cpp::DrawHealthBar`1741–1946; `gs/world/cellunitlist.cpp::GetAverageHealthPercentage`899; installed `default/gamedata/Colors00.txt` |
| S14 | `ui/interface/UnitControlPanel.cpp::HealthBarActionCallback`930; `ui/interface/unitmanager.cpp::{UpdateTacticalList,DrawHealthBar}`380/782; installed `controlpanel.ldl` and `unitmanager.ldl::Health` |
| S15 | `gs/gameobj/terrainutil.cpp::terrainutil_GetDefenseBonus`576; `gs/gameobj/unitutil.cpp::{unitutil_GetAverageDefenseBonus,unitutil_GetCityInfo}`140/182 |
| S16 | `gs/gameobj/Unit.cpp::{GetAttackSoundID,GetDeathSoundID}`1020/1042; installed `default/gamedata/Units.txt`, `sounds.txt`; `sound/soundmanager.cpp` implementation |
| S17 | Installed `default/gamedata/Units.txt`: complete civilian/noncombat-specialist inventory in section1, including `UNIT_SETTLER`3128, `UNIT_URBAN_PLANNER`3961 and comparison `UNIT_WARRIOR`4082; installed `english/gamedata/gl_str.txt` unit-name entries; `gs/gameobj/ArmyData.cpp::Fight` civilian/no-battle branch6644–6682 |
| S18 | Installed `default/gamedata/script.slc::110CantAttackAllies/110bCantAttackHaveTreaty`; `ui/interface/messagemodal.cpp` response construction; `english/uidata/layouts/messagebox.ldl::ModalWindow` |
| S19 | `gs/gameobj/Player.cpp::InsertUnitReference`, `gs/world/cellunitlist.cpp`;  `gs/gameobj/CityData.cpp::DestroyRandomBuilding`, `CellUnitList::DoVictoryEnslavement`, `Player::GetSlaveCity` |
| S20 | `gfx/spritesys/action.cpp` and `Anim.cpp`: action/animation playback; `gfx/spritesys/UnitSpriteGroup.cpp`: action sprites, directional frames and shield points |

Line ranges are navigation aids; **the named symbol and its compiled branch are authoritative**. In particular, `TEST_APP` behavior is not automatically released-game behavior. [S3]

## 1. Initiating an attack, consent and civilian targets

1. Order delivery selects an owned actor and a **map destination**. `MoveIntoForeigner` collects `World::GetArmy(pos)` into a cell list. No constructor or callback in this chain asks the player to select a defending army or create an attacking army in a wizard. Retail singleton membership belongs to normal unit lifecycle. [S1, S10, S19]
2. `CanFight` first requires an attacker with positive database attack. A defending city makes its city branch return true; outside cities it checks attacker/defender movement-domain compatibility, submarine attack capability and the transported/land-unit-on-water exception. A visible enemy is not, by itself, proof every attack is legal. [S1]
3. `VerifyAttack` bypasses the warning only for an enemy when neither a ceasefire nor a pact is violated. Otherwise it constructs the appropriate SLIC warning, supplies civilization/unit/location/order and selects the attacking army. Team handling is an additional original-network branch. The responses, not an automatic hover/click, own approval. [S1, S18]
4. In the normal enemy branch, all-cloaked defenders or the special PacMan flag have their own removal path. Single-use attackers also have a separate attack-position/bombard/kill path; an all-single-use attacking force does not take the same normal battle-event route. These are not general-purpose ways to bypass eligibility. [S1]
5. `Fight` marks both cohorts as having fought, forces their visibility to the other player for the turn, chooses top presentation actors, runs attack triggers and arranges the combat/aftermath events. This visibility grant matters: the original battle renderer has participant information that a privacy-limited multiplayer projection might not supply. [S1]

### Non-combat overruns: Settlers, Urban Planners and the word “instant”

The installed Settler has `Attack 0`, `Defense 10`, `ZBRangeAttack 0`, `Firepower 1`, `Armor 1`, `MaxHP 10`, and the explicit `Civilian` and `IsSpecialForces` flags. It is **not an unattackable military unit**. [S17]

The released `ArmyData::Fight` shortcut tests whether **every defender has `GetAttack() <= 0`**. When so and the chosen top attacker remains valid, it queues the attack presentation, a non-real-battle aftermath and defender kill events instead of constructing the normal zoomed field battle. Thus a lone ordinary Settler follows an immediate-loss path in this source, subject to the earlier eligibility/consent checks. “Instant” means this branch avoids the ordinary probabilistic field rounds, not that the client may delete a unit before server authorization. [S1, S17]

#### Explicit installed non-combat roster — not just Settlers

**Urban Planners and Sea Engineers are included, not exceptions.** The following is the complete set of records with the explicit `Civilian` flag in this installed `Units.txt`. All ten also have `IsSpecialForces`, `Attack 0`, `Defense 10` and `ZBRangeAttack 0`. English display names come from the corresponding `gl_str.txt` entries. Each row identifies its exact original data record/start line. [S17]

| Unit | Original installed record in `default/gamedata/Units.txt` |
|---|---|
| Abolitionist | `UNIT_ABOLITIONIST`, line2 |
| Cleric | `UNIT_CLERIC`, line808 |
| Corporate Branch | `UNIT_CORPORATE_BRANCH`, line884 |
| Diplomat | `UNIT_DIPLOMAT`, line1198 |
| Empathic Diplomat | `UNIT_EMPATHIC_DIPLOMAT`, line1420 |
| Lawyer | `UNIT_LAWYER`, line2205 |
| Sea Engineer | `UNIT_SEA_ENGINEER`, line3075 |
| Settler | `UNIT_SETTLER`, line3128 |
| Televangelist | `UNIT_TELEVANGELIST`, line3831 |
| Urban Planner | `UNIT_URBAN_PLANNER`, line3961 |

Each of these therefore satisfies the released `Fight` shortcut's zero-attack test when it is the lone defender; a cell containing only such units also satisfies the **all-defenders** test. Defense10 does not prevent that branch. The settler-family differences are city founding, not combat immunity: Settler declares `SettleCityType UNIT_CITY`/`SettleSize 1`, Urban Planner declares `UNIT_CITY`/`SettleSize 3`, and Sea Engineer declares `SettleCityType UNIT_OCEAN_CITY`. Their different founding capabilities do not alter `Fight`'s predicate. Earlier attack-domain, visibility and diplomacy rules still apply; this is an eligible overrun, not a universal remote-delete action. [S1, S17]

**The `Civilian` flag is not an exhaustive list of non-combat specialists.** These six additional installed `UNIT_CATEGORY_SPECIAL`/`IsSpecialForces` records also have attack/defense/ranged0/10/0, but **do not** declare `Civilian`: [S17]

| Specialist | Original installed record in `default/gamedata/Units.txt` |
|---|---|
| Cyber Ninja | `UNIT_CYBER_NINJA`, line1058 |
| Eco-Ranger | `UNIT_ECO_RANGER`, line1306 |
| Eco-Terrorist | `UNIT_ECO_TERRORIST`, line1359 |
| Infector | `UNIT_INFECTOR`, line1920 |
| Slaver | `UNIT_SLAVER`, line3240 |
| Spy | `UNIT_SPY`, line3410 |

The released shortcut does not test `Civilian`, category or special-forces flags: these specialists likewise meet its zero-attack condition if they reach this combat branch as the sole/all-zero-attack defending force. Their special actions or concealment do not turn their database melee attack into positive military attack. A corrected authoritative non-combat policy must account for these records explicitly rather than fixing only Settlers/Urban Planners or assuming `Civilian` alone covers every specialist. This statement identifies source behavior and the data inventory, not permission for the client to reveal or attack an unseen specialist. [S1, S17]

**Inventory boundary:** zero attack alone is still not a safe general classifier. The same installed file contains zero-attack transports such as Carrack, Coracle (`UNIT_CATAMARAN`), Cargo Helicopter, Crawler, Longship, Space Plane and Troop Ship, as well as city/trade representations. For example, `UNIT_CARAVAN`430 has `IsTrader`/`MovementType: Trade`; `UNIT_CITY`754, `UNIT_OCEAN_CITY`2786 and `UNIT_SPACE_CITY`3303 have `HasPopAndCanBuild`. Those records must not be presented as ordinary exposed civilian field units merely because a stats scan finds zero attack. Their lifecycle/domain rules and any corrected military policy require separate treatment. The two tables above are an explicit audit of civilian-flagged units and non-combat special-forces specialists, not a blanket zero-attack kill list or an exhaustive list of every record the original over-broad test could catch. [S1, S17]

**Do not generalize this shortcut to every zero-melee defender.** As written it also sweeps in zero-melee defensive/ranged units; that is an over-broad source predicate, not justification for deleting military defenders. A mixed force containing a positive-attack defender goes through the ordinary battle route; a Settler inside that cell cannot be independently chosen as an easy kill. A corrected authoritative implementation must distinguish actual civilian/noncombat policy from this faulty blanket test. [S1, S3, S17]

The non-real-battle branch does not create `CTP2Combat`/`Battle`/`BattleViewWindow`; its attack presentation is on the map. It is therefore incorrect to assert that retail always opens Battle View for an overrun of unarmed civilians. [S1, S2, S9, S10]

## 2. The battlefields and automatic formation

There are two combat fields, each **4 columns ×7 rows**. The columns are front0, ranged1, air2 and noncombat3; the row center is3. Separately, the original battle-view actor arrays support **12 participants per side**. A4×7 internal grid is not permission to render28 actors into a12-entry UI array. [S3, S6]

`FillFrom` preserves supplied unit order while initially filling columns fastest. It copies database attack/defense/firepower/armor/ranged attack and the unit's current effective HP into each `CombatUnit`. This temporary field is then sorted; it is not the on-map arrangement. [S3]

### Classification is ordered, not a free combination of labels

The released constructor first classifies pure air, then pure sea/shallow-water, then flanker, then land/mountain. An all-below0.999 attack/defense/ranged test overrides the result to the `NONCOMBAT` type. The subsequent preferred-column rule is a different predicate: air goes to2; zero offense, defense<=10 and zero ranged prefers3; other units prefer ranged1 when ranged exceeds the side's primary statistic, otherwise front0. These tests must not be conflated with each other or the civilian shortcut above. [S3]

The attacker's primary sort statistic is the integer-cast cached offense; the defender's is integer-cast cached defense. Ranged preference priority is integer-cast `(2*ranged + primary)`; air priority is integer-cast `(offense + ranged)`; ordinary front priority is primary. Non-flankers receive the additional10000 priority. Higher priorities are inserted before lower ones within the selected column; equal priorities are not inserted ahead of equal existing entries. Full preferred columns wrap through other columns to find space. [S3]

Sorted row indices are mapped center-out as **3,4,2,5,1,6,0**. This is why a one-on-one battle appears near the middle, not at the upper-left origin of the terrain image. There is no player drag-and-drop formation step in these functions. [S3, S6]

### Balancing and movement between exchanges

`Balance` fills holes, compares front-column counts, tries to move non-`NONCOMBAT` rear units into empty front lanes on the smaller side, attempts opponent alignment, then fills holes again. `MoveRowForward` chooses the nearest active rear column in a lane. `FillHoles` centers each column and closes gaps; its center-choice tie goes to the negative-row side because it uses a strict greater-than comparison for the positive side. [S3]

`CombatField::Move` tries to relocate rear units out of lanes whose front is empty into rear vacancies behind occupied fronts, then compresses each row toward column0. Consequently a rear/ranged unit may later become a front-line unit, and casualties change subsequent targeting. A unit does not keep firing as rear support after it has moved to column0. [S3]

The released `FindOpponents` contains a wrong-index defect: its inner search tests the already-active source `[front][y]` instead of the candidate `[front][yo]`. Do not copy the ineffective alignment loop as intended tactical behavior; see defect exclusions below. [S3]

## 3. Exact order of a combat round

For live sides, `ResolveOneRound` performs, in order:

1. Attacker ranged attacks, unless retreating.
2. Defender ranged counterattacks.
3. Attacker front-line melee attacks, unless retreating.
4. Defender front-line counterattacks.
5. Balance/movement and a placement presentation event.
6. Round counter advancement and presentation-batch handling. [S3]

These are **ordered**, not simultaneous damage calculations. A defender killed in an earlier phase is no longer active for its later counterattack. Retreat suppresses both attacking phases but not the defender's counterattacks. [S3]

### Ranged attacks

Ranged processing visits columns1 through3, then rows0 through6, selecting active units with cached ranged attack>0.001. A front-column unit does not participate in this ranged loop. The target search scans defending columns front-to-back; within a column it starts at the attacker's lane and expands in row distance, checking positive-row displacement before negative at an equal distance. It includes a final full-field fallback scan. This is not a random-target or lowest-HP selection rule. [S3]

For a selected ranged attack, the source uses:

`hit chance = ranged attack / (ranged attack + target.GetDefense(attacker))`

A draw `g_rand->Next(1000)` hits when it is strictly below integer-cast `hit chance*1000`. On a hit, damage is cached **firepower / target armor**; there is no extra damage-range roll in this function. Ranged defense still calls the target's dynamic `GetDefense`, not merely its database defense. [S3, S4]

### Ranged support is not the Bombard command

`ArmyData::Bombard` is a separate adjacent-target special-action path: it has its own eligibility/treaty checks, per-unit `CanBombard`/`Bombard`, map `AddAttackPos` presentation, special-action/movement charging, counter-bombard and city handling. Its movement and casualty thresholds must not be inferred from the ordinary field's ranged phase. This document's formation/round formulas describe normal cell combat, not a claim that spy, nuclear or other special-action commands all run `CTP2Combat`. [S1, S3]

### Melee and flankers

Melee visits column0, rows0 through6, and requires an active unit with cached offense>0.001. An ordinary front unit can attack only the opposing front unit in its own row. A flanker can search other opposing front rows, outward by distance, positive row before negative; it does not directly teleport its melee attack into an enemy rear column. [S3]

For the chosen pair:

`hit chance = attacker.GetOffense(target) / (attacker.GetOffense(target) + target.GetDefense(attacker))`

The same1000-way strict integer-threshold draw is used; successful damage is firepower/armor. The cached offense used for sorting/participation is not interchangeable with the dynamic `GetOffense(target)` used for the hit chance. [S3, S4]

### Stats, modifiers and effective HP

`GetOffense` starts with database attack, adds the offense bonus of the city **where the attacker stands**, then allows the `mod_UnitAttack` SLIC callback to replace the integer input. Do not substitute the separate `GetAttack` helper for this call simply because its name sounds similar. In particular, this `GetOffense` expression does not directly read the veteran flag: `SetVeteran` sets the flag and invokes SLIC, rather than directly rewriting these base stats. Any scripted modification must be traced through the actual callback, not asserted as an unconditional multiplier in this kernel. [S4]

#### Exact offense and city-building selection

`GetOffense` adds `CityData::GetOffenseBonus(defender)` only if a city exists at the attacking unit's position. That city function makes three independent tests of the **defender's movement flags**: land-or-mountain adds the land building bonus; sea-or-shallow-water adds the water bonus; air adds the air bonus. Mixed movement flags can therefore add more than one category; this is not an attacker-domain switch or a percentage multiplication. Effective buildings are actual built improvements OR the owner's wonder-granted buildings. [S4]

`buildingutil_GetOffenseBonusLand` chooses the greatest positive land bonus among effective eligible buildings, starting at0; it does not sum every building. The released water helper filters buildings by the water accessor but mistakenly reads each candidate's **land** bonus. The air helper mistakenly uses the **water** filter and **land** value as well. Those copy/paste defects must be distinguished from intended water/air bonuses, and must not become new client-side stat calculations. A corrected rules engine must explicitly implement the intended category policy. [S4]

The SLIC call receives the integer-cast current offense and both units. If the returned integer equals that input, `GetOffense` retains the original possibly fractional value; only a changed return replaces it. Thus the existence of the integer callback does not itself truncate every unmodified offense. In contrast, the separate `GetAttack(rec, defender)` first enforces `CanAttack & defender.MovementType`, then adds base-attack multiples for wooden ships, a defender in a city and submarines. That helper is **not** the normal kernel's dynamic `GetOffense`; importing its bonuses into the hit-chance formula would describe a different algorithm. [S3, S4]

#### Exact pair-specific defense, including original defects

Let `B` be this defender's database defense. `GetPositionDefense(attacker)` executes the following sequence, not a generic additive percentage bucket: [S4, S15]

1. Start `def = B`. If the tile is water and the defender has neither sea nor shallow-water movement, **return1.0 immediately** from `GetPositionDefense`. This skips its city, entrenchment, fort and terrain contributions; `GetDefense` still executes its later pair-specific adjustments. [S4]
2. If a city exists, add `CityData::GetDefendersBonus()`. Its cached `m_defensiveBonus` is multiplied by the owner's government `DefenseCoef`. The underlying building helper sums effective buildings' `DefendersPercent` values. This is added as a raw amount here, not multiplied by `B` in this call. [S4]
3. In that city branch, if it has walls and the attacking unit is valid, read the attacker's owner's `FEAT_EFFECT_REDUCE_CITY_WALLS` additive effect. A nonzero value is added **directly** to `def`. The code also calculates `walldef = buildingutil_GetCityWallsDefense(...)` but never uses `walldef`. Do not silently reinterpret the implemented expression as subtraction of a percentage of the walls. [S4]
4. If entrenched, add `B * ConstDB.EntrenchmentBonus`. [S4]
5. `terrainutil_GetDefenseBonus` starts from the cell's terrain defense and independently sums each applicable terrain-improvement effect's defense bonus into `fort_bonus`. Add `B * fort_bonus`. [S4, S15]
6. Add `B * terrain_bonus` only under the actual C++ condition `(terrain_bonus > 0 && movementLand && tileIsLand) || (movementMountain && tileIsMountain) || (movementSea && tileIsWater) || (movementSpace && tileIsSpace)`. The `>0` guard binds only to the first conjunction. Shallow-water/air flags are not additional clauses. This is the source's operator precedence, not a recommendation to preserve inconsistent negative-bonus handling. [S4, S15]
7. Return that position defense. In `GetDefense`, a wall-ignoring attacker in a city subtracts `GetDefendersBonus()` and adds `GetDefendersBonusNoWalls()`. **The latter's name is misleading in this release:** it calls the same all-building `DefendersPercent` sum, does not exclude wall buildings, and omits the government coefficient. It therefore cannot be documented as a reliable subtraction of only wall defense. [S4]
8. If the attacker is mounted, add `B * defender.BonusAgainstMounted`; if the attacker has air movement, independently add `B * defender.BonusAirDefense`. [S4]
9. Call `mod_UnitDefense` with integer-cast `def` and the unit pair. Preserve fractional `def` if the returned integer is unchanged; otherwise replace `def` with that returned value. This final result is the denominator defense for the actual strike. [S4]

The header's averaged city/fortified summaries are **not** this pair-specific value. `unitutil_GetAverageDefenseBonus` averages a per-attacker city value (including its own walls/feature branch) over attackers, and entrenched defenders' configured entrenchment bonus over defenders. `SetupBattle` formats city as an integer amount and terrain/fort/fortified as percentages; it is not displaying the final hit probability. [S5, S9, S15]

`GetHP` returns raw HP for special-forces/professional units and `raw HP * MilitaryReadiness.GetHPModifier()` otherwise. The modifier is the current `m_hp_modifier`, not necessarily the target selected by a readiness button: `GetReadyHP` reads the government's peace/alert/war HP field and `BeginTurn` advances/clamps the current modifier toward that target using `m_delta`. `SetLevel` uses one turn for a lowered level or an immediate change, otherwise the government's `TurnsToNewReadiness`; it computes `m_delta` from the **new and old target HP coefficients**, not from current `m_hp_modifier`. `BeginTurn` clamps downward immediately when a negative delta leaves current HP above target; for a nonnegative delta it clamps when already within0.0001 below target, otherwise adds the delta. Changing a displayed readiness name is therefore not sufficient to reconstruct current effective HP. These normal strike formulas do not directly multiply offense/ranged attack by the current HP fraction; readiness influences the effective HP the unit can lose. `SetHP` writes raw HP. The original combat writeback does not correctly invert that scale; a modern authoritative implementation must preserve the distinction instead of repeatedly applying readiness. The client must display the server's selected HP authority, not calculate or repair readiness history. [S3, S4]

Production `CombatUnit::DeductHP` subtracts double damage and records a death below0.99999, while `IsAlive` itself tests>0.001. The test application has a different deduction cutoff. These are actual distinct source branches, not evidence for rounding live fractional HP upward or considering the test harness authoritative. The order and consistency of raw/cached/world HP writeback require the defect correction described below. [S3, S4]

### Ending and retreat

`IsDone` is true when either field has no active units, retreat has completed, or no attacks were possible. No-attacks-possible is set optimistically at round start and cleared by an executed attack attempt, including one that misses. [S3]

`Retreat` sets `m_retreating`; the next resolving round retains defender fire but suppresses attacker attacks, then sets `m_retreated`. The window's Retreat callback disables its button before invoking this operation. It is not an immediate undo, teleport or refund. [S3, S9]

## 4. Aftermath, entry, city effects and promotion

`RunCombatEvent` resolves rounds until completion, queues aftermath and deferred unit kills, and otherwise queues another run-combat event. `KillUnits` inserts kill events rather than letting the UI delete canonical units. Presentation can temporarily require user-input processing so animation events advance before the next batch. [S2, S3]

Aftermath clears the current combat object, gets the current cell again, performs the city building-loss attempt and conditional population-loss attempt, terminates faceoff presentation and determines the next actions. Source probabilities are read through `ConstDB`; they are not client-chosen constants. The building test compares a100-way integer draw against a double probability times100; veteran promotion explicitly integer-casts its threshold. [S2]

The original aftermath's `attackerWon` predicate is **not safe**: it checks for an attacking survivor with HP>=0.5 but does not require the defending cell to be empty. Its victory/fanfare/enslavement/move scheduling must not be reproduced as a valid capture rule while hostile survivors remain. Subsequent move/entry code has further checks, but those do not justify prematurely announcing victory or granting rewards. [S1, S2]

For eligible survivors the source attempts veteran promotion, wakes units, clears the top-before-battle flag and assigns the winner's first-move flag; it also attempts defender promotion/wake. `SetVeteran` triggers the veteran-status SLIC message. The survivor/medal appearance in a reference image is not enough to infer a hidden RNG draw or identify all prior casualties. [S2, S4]

City capture/enslavement is not just changing a label: city effects, slave-city selection and deferred population/event handling have their own call chains. Keep those authoritative rather than replaying a guessed aftermath in a rendering client. [S1, S2, S19]

## 5. Battle View window and installed visual rules

### Source-relative geometry

Installed `battleview.ldl::BattleViewWindow` is a **752×542 centered popup**. Coordinates below are relative to its top-left, not the desktop/OS title bar or terrain surface. In an800×600 client area, ordinary centering gives origin(24,29). The original window class and LDL own the placement; the OS decorations in reference images are not game controls. [S9, S11]

| Node | Explicit installed geometry / role |
|---|---|
| TopBorder | (0,0),752×145; corners/edges `uptg03a/b/c/d/f`, parchment `uptg20e` |
| LeftBorder | (0,145),17×397; `uptg03d`, bottom `uptg03g` |
| RightBorder | (735,145),17×397; `uptg03f`, bottom `uptg03i` |
| BottomBorder | (17,525),718×17; `uptg03h` |
| BattleViewArea | (17,145),718×380 |
| TitleText | (0,17),752×20; `str_ldl_BATTLE_VIEW`, mouseblind |
| ExitButton | (704,18); size inherited from art/template; states `upbt05u/h/d/x` |
| AttackersText / Name | x97; text y37,w190,h20; name y57,w190, darkened20 template |
| AttackersFlag | (289,54),23×23; runtime `MAPICON_FLAG` |
| RetreatButton | (97,97),w190, inherited sizable-button height/art |
| DefendersText / Name | x439; text y37,w190,h20; name y57,w190, darkened20 template |
| DefendersFlag | (631,54),23×23; runtime `MAPICON_FLAG` |
| Terrain label/value | y97; label x380,w74,h14; value x484,w50 |
| City label/value | y117; same x/widths as terrain |
| Fort label/value | y97; label x540,w74,h14; value x672,w50 |
| Fortified label/value | y117; same x/widths as fort |
| CityName | (520,230),200×24, fontsize12, `upfg61` pattern; runtime shown only with city overlay |

Every row in this table comes from S11, with runtime construction/visibility from S9; unspecified dimensions must be resolved through the actual inherited template/art, not filled with screenshot guesses. [S9, S11, S12]

The standard label font is Times New Roman Bold (`timesbd.ttf`), size10, RGB50/50/50. The battle title inherits `CTP_GREY_TITLE_FONT`: `times.ttf`, size14, RGB90/70/60 with the specified light shadow. Darkened nameplates use `uptx10a/b/c`;14px value plates use `uptx11a/b/c`. Retreat inherits the original four-state three-piece `upbt01` button family. Preserve those styles rather than substituting a generic modern modal. [S11, S12]

### Names, banners, bonuses and scenery

`Battle::Initialize` reads plural civilization names and player colors for both sides. `SetupBattle` assigns `MAPICON_FLAG` colors and nameplate strings; the actor heralds also show faction colors. **Red/blue herald color is not the unit's HP color.** [S5, S8, S9]

The terrain defense header is formatted as `+integer%`; fort and fortified bonuses are also percentages. City bonus uses `+integer` without a percent sign. Terrain/fort values come from terrain utilities; city/entrenchment summaries are averaged by `unitutil_GetAverageDefenseBonus`. Missing multiplayer data must not be replaced with an invented `+0`. [S5, S9, S15]

The defender's terrain selects `BattleViewTerrainTable`. Forest/grass/swamp/jungle/mountain/hill use `upbg001`; plains/brown hill use002; desert/brown mountain003; normal water types/kelp/reef004; tundra/glacier/white terrain005; dead terrain007; special2 uses006. The table's precise ordinal mapping is data, not an inferred terrain-name heuristic. [S11]

A sea-origin attack onto non-sea terrain uses split background `UPBG006`. A city adds the terrain-selected `BattleViewCityTable` overlay, or `UPBO006` for the split case, at the right edge of the terrain surface. The city image index's presence gates the overlay; `SetupBattle` does not simply index a list of wall sprites by that value. Water city table entries use `upbo005`, and the special2 city entry is literally `upbg006` in this installation. Do not silently normalize these unusual asset names. [S9, S11, S15]

`UpdateDisplay` copies the background, overlays the city at its right, draws defenders, then attackers, then explosions. `DrawThis` blits the battle surface and adds the5px bevel around its inflated rectangle. No terrain from the map renderer is stretched into an invented arena. [S6, S9]

### Exact participant placement and painter order

For tactical column `c`, row `r`, the battle-surface actor anchors are:

- Attacker: `x = 105 + 58*r - 58*c`, `y = 75 + 34*r + 34*c`.
- Defender: `x = 163 + 58*r + 58*c`, `y = 41 + 34*r - 34*c`.
- Default facing indices are attacker1 and defender5. [S6]

These coordinates are **actor anchors**, not the top-left of a decoded frame. `DrawDirect` adds the actor center offsets and lets the sprite group use that action/facing/frame's geometry. Sprites are drawn at battle scale1; shield hotpoints are action-dependent. For one front-line unit at centered row3, anchors are attacker(279,177), defender(337,143), before battle-surface/window offsets. [S6, S8, S20]

Attackers sort by ascending y, then descending x. Defenders sort by descending x, then ascending y. The two sides do not share one guessed generic depth comparator. Defenders draw before attackers; effect overlays draw last. Fortified defenders use original improvement overlay34 behind their sprite. [S5, S6, S8]

## 6. Event playback, smooth animation and sound

The mechanical resolver reports **placement, attack, explosion and death events**. `Battle::PositionUnit` assigns the actor's maximum from the unit definition's `MaxHP`, while current HP comes from `Unit::GetHP`; it does not replace that display denominator with readiness-scaled current HP. Placement events carry actor identity, side, row/column, facing and current HP. Subsequent placement also captures current HP. Attack/explosion/death carry the relevant actor/effect/sound/HP data, not merely a casualty total. `GrabEventQueue` transfers ownership of a batch to the view. [S3, S5, S7]

`BattleView::Process` admits compatible events concurrently. Placement/explosion/death wait for active attacks; placement also waits for other non-placement events; the same actor cannot own another active event. It processes active events, removes completed ones and signals input progression when a non-finished mechanical battle needs the next batch. This queue is not a loop that makes all sprites attack simultaneously until some disappear. [S6, S7]

Attack events start the real `UNITACTION_ATTACK` animation when available and play the unit's attack sound once. Missing attack animation finishes that presentation event; it is not permission to invent a different unit's sprite. Placement updates positions/facing/HP. Explosion effects are requested only for units whose definition has `Explodes`, use the named land explosion effect, follow the victim and update HP on completion. [S5, S7, S8]

Death plays the per-unit death sound once. The source uses the `UNITACTION_VICTORY` asset slot when the actor has the applicable death capability/animation; otherwise its fake-death path is a15-frame,1500ms fade. The misleading slot name must not be interpreted as “make the losing unit celebrate.” Finished death events remove actors from the presentation lists, not directly from canonical game state. [S7, S8]

Actor idle falls back to the move animation when idle is missing. `Action`/`Anim` control sprite frames, deltas, transparency and playback time. The original window refresh gate is50ms (nominal20Hz processing), while the actor's animation metadata controls its progression. A modern SDL presentation should use a monotonic elapsed-time clock and draw smoothly without changing combat authority or making speed depend on how many frames happened to render; that modernization is an implementation requirement, not a claim that retail rendered at60Hz. [S8, S9, S20]

`m_alreadyAttacked`/`m_alreadyExploded` suppress repeated presentation events within a reported batch; they do not suppress mechanical attack attempts. `ResolveOneRound` batches updates using the battle-speed preference, deaths and completion, resetting these flags when it publishes a batch. Therefore one displayed attack animation is not necessarily a one-to-one count of all hidden logical strike rolls. [S3]

Sound is driven by the admitted event's unit/effect: `Unit::GetAttackSoundID`, `GetDeathSoundID`, the installed unit/sound records and explosion game-sound mapping. `SetupBattle` terminates looping SFX/voice from the previous presentation, and idle also stops the unit's looping SFX. Shared user voice/effect volume preferences must remain respected by the portable implementation; no extra independent mixer or fabricated generic Settler cue is warranted. [S5, S7, S8, S9, S16]

## 7. Three different HP displays — not one shared threshold table

| Context | Geometry / thresholds / source |
|---|---|
| Map actor | Four-pixel black frame above the action's herald; inset1; truncated fill; `<.25` red, `<.50` orange, `<.75` yellow, otherwise green. Multi-unit presentation uses arithmetic mean of per-unit HP fractions. S13 |
| Unit panel / Unit Manager | Source callback rectangle; truncated fraction; `>.666` green, `>.333` yellow, otherwise red. S14 |
| Battle actor | Four-pixel frame above its faction herald; event-local HP/max; `<.3` red, `.3<=ratio<.7` yellow, otherwise green. S8 |

The battle actor's colored shield is the player-color `MAPICON_HERALD`, whereas the thin bar immediately above it represents HP. The map's average is not `sum(current HP)/sum(max HP)`: each member's fraction contributes equally. Unknown private/max HP is not a full-green value in this client, even where original single-process code could read the complete world. The original16-bit black/color-key workaround is not a requirement to introduce transparent black into SDL rendering. [S8, S13, S14]

## 8. Opening, closing, retreat and completed battle lifecycle

`CTP2Combat` creates a `Battle` presentation only when zoomed combat is enabled and the visible player participates; robot-versus-robot battles return without constructing this presentation. `Director::AddBattle` leads to `dh_battle`, which cleans an old window, initializes the new window/sequence, calls `SetupBattle`, adds the window and restores the default cursor. The window increments modal ownership. [S3, S9, S10]

Retreat is originally shown/enabled only for the visible attacker when the original network layer is inactive. Other contexts hide it. `EndBattle` disables it. A server-backed local game is not automatically the same state as that original network flag: an implementation must have an admitted live retreat operation before enabling an equivalent action. [S9]

The X button removes the window and queues a removal action. That action can delete the **presentation `Battle`**, signals user input, then cleans up actors/window/modal ownership and finishes the director sequence. `CTP2Combat::KillBattle` deletes its `m_battle` presentation pointer; it does not undo combat, refund losses or delete the simulation object. Closing a playback window therefore must not cancel/rewrite a committed server battle. [S3, S9, S10]

A completed battle can leave the last survivor visible with Retreat disabled; cleanup is a separate lifecycle. The supplied barely-won reference is consistent with that mechanism. It is not evidence that an already-dead sprite should continue taking turns or that the winner's exact numerical HP can be recovered from the filename. [S8, S9]

## 9. Supplied screenshots and reference-version discrepancy

References inspected:

- `images/ctp2_references/2026-10-26-warrior-combat-mid-animation-combat.png`
- `images/ctp2_references/2026-10-26-warrior-combat-barbarian-barely-won-almost-no-health.png`
- The companion promoted-medal image is a separate map/aftermath reference, not a replacement for the battle event stream.

The supplied battle images show the parchment/gold Battle View, faction nameplates/flags, retreat control, a separate terrain surface and opposing directional actors/heralds. Those components have the S5–S12 implementation basis described above. A red surviving herald identifies the red faction, not a numeric HP amount. [S5–S12]

**Do not claim exact screenshot parity from the local released files alone.** The supplied screenshots visibly include City Land Attack, City Sea Attack and City Air Attack header rows. The local released `BattleViewWindow::InitCommonLdl` constructs four bonus label/value pairs; the installed `battleview.ldl` likewise declares those four, not the three additional rows. Source/installed positions also require a rendered comparison rather than deriving game coordinates from desktop pixels. These are reference-variant discrepancies to resolve explicitly, not grounds to import Apolyton widgets or silently assert that unseen controls came from this release. [S9, S11]

## 10. Original defects that must not become client behavior

- **Civilian shortcut is too broad:** zero melee alone is not a safe military/noncombat discriminator. Preserve legitimate civilian overrun semantics without auto-killing ranged/defensive military units. [S1, S3, S17]
- **Readiness/effective HP writeback:** `GetHP` applies scaling, `SetHP` stores raw, and `CombatUnit::DeductHP` writes its effective value directly. Correct the authority mapping instead of compounding scaling; keep cached/world death state consistent. [S3, S4]
- **Movement-charge return mismatch:** `BattleEvent` charges special-action movement only when `!Fight(...)` is false, but this released `Fight` returns false on its visible return paths. Do not infer that the intended conditional charge actually executes, or allow client-side free attacks; corrected movement budgets belong to the authoritative engine. [S1, S2]
- **Opponent-alignment wrong index:** `FindOpponents` reads source row `y` inside its candidate `yo` search, defeating the relocation. [S3]
- **Premature victory:** survivor HP>=.5 alone does not prove the defending cell is cleared. Do not award victory, enslavement or entry while hostiles remain; fuel/cargo/single-use consequences also require authoritative handling. [S1, S2]
- **Battle result sound selection:** aftermath's fanfare/loss branches depend on its faulty attacker-won flag and issue the same category for either visible side. The portable client must use the actual viewer-relative authorized outcome, not blindly reproduce the losing player's fanfare. [S2]
- **City offense category copy/paste:** water offense selects water-capable records but reads land values; air offense selects water-capable records and reads land values. Correct category selection/value lookup on the authority, not in the renderer. [S4]
- **Misleading wall-exclusion helper:** `GetDefendersBonusNoWalls` does not exclude wall buildings and differs in government scaling from the ordinary city bonus. The wall-reduction feature branch computes but does not use actual wall defense. Correct explicitly agreed wall policy on the authority; do not describe these source expressions as already implementing it. [S4]
- **Terrain-guard precedence:** the positive-terrain guard applies only to the land clause, not all domain clauses. Preserve a trace of the actual expression while correcting any rules policy deliberately, never by an undocumented client-side defense reconstruction. [S4, S15]
- **Unsafe source ownership/state:** `CombatField` allocates arrays but its destructor uses scalar delete, and `CombatUnit`'s invalid default does not initialize every scalar read by insertion ordering. The new Rust implementation must use initialized typed storage, validated bounds and explicit ownership rather than importing these memory hazards. [S3]

These exclusions describe defects found in the original files; they do not claim the server's complete replacement mechanics have passed every durable/native/history gate, or that the client already implements the outstanding playback screen. [S1–S4]

## 11. Client/server acceptance boundary — not a retail-code claim

The following is explicitly **integration status**, verified against this client's files and the read-only server's `docs/cell-combat-contract.md`, `cell-combat-health-authority.md`, `cell-combat-aftermath.md`, `visibility.go::combatActions`, `cell_combat_command.go` and `combat.go::CombatResult`, not historical CTP2 protocol behavior:

- The client now forwards the exact versioned target-tile quote for an owned army or admitted independent unit, keeps treaty approval, and never creates an army/repairs HP/chooses hidden defenders locally. Old pair quotes retain conservative partial-cell safeguards. Client evidence: `src/gameplay/server/cell_combat.rs`, `src/gameplay/ui_model/combat.rs`, and native `src/gameplay/runtime/network/research_ui_tests/cell_combat_tests.rs`.
- HUD and map now read projected own legacy/native fractional HP rather than the ceiling mirror; the map uses actual presented-cohort averages and its own original quarter colors. Foreign/private/malformed HP is not inferred. Client evidence: `src/gameplay/ui_model/stack/health.rs`, `src/gameplay/runtime/render/actors/health.rs`, cohort and native pixel tests.
- The server's public combat result is aggregate-only: version, target tile, attacker army, outcome, casualties and optional capture/enslavement. It does not identify a complete private defender roster, tactical slots, strike/death ordering, per-event HP or presentation timing.
- A full source-faithful playback cannot be reconstructed from those aggregates and ordinary before/after snapshots. The original `Fight` grants participant visibility and the original `Battle` carries per-actor events; the multiplayer client must not invent that missing grant/data. [S1, S5–S8]
- A live human defending against AI also needs viewer-authorized presentation delivery; its HP change or a missing unit alone does not prove a particular attack/death sequence. A sound/animation event must have an authorized cause, not a disappearance heuristic. [S5–S8]
- Interactive retail retreat requires a server-owned unresolved-battle decision point. The existing atomic combat command/aggregate result is not permission to submit a retroactive retreat. Closing playback can remain presentation-only. [S3, S9]

### Why server changes are necessary — high-level explanation

**Architecture and ownership.** Original CTP2 resolves combat and presents it within one program. `ArmyData::Fight` grants participant visibility; `CTP2Combat` produces the mechanical/presentation changes; `Battle`, `BattleEvent` and `BattleView` deliver and consume the event data. The portable client/server split must replace those direct in-process connections with an explicit authorized information flow. The server owns participants, legality, damage, deaths, movement and capture; the client owns original artwork, screen geometry, sprite sampling, local animation clocks and sound playback. It must present the server's battle, not run a second combat simulation. This division is a modern integration requirement grounded in the original call chain, not a claim that retail used this protocol. [S1, S3, S5–S10]

**An ending is not a history.** For example, “attacker won, two attackers lost” leaves many possible histories: different units could have died, ranged and melee exchanges could differ, and formation/health changes could occur in different orders. Aggregate totals and before/after snapshots do not identify every participant, tactical slot, admitted attack/effect/death, or its allowed HP transition. Inventing those details could show an already-dead unit attacking, the wrong casualty, or an attack/damage relationship that never occurred. Even known final unit identities do not uniquely recover the intervening sequence. The missing record should carry ordered/grouped presentation events, not necessarily every hidden RNG draw or a one-animation-per-logical-strike log: the original batching/coalescing behavior is described in section6. [S3, S5–S8]

**Visibility is part of the contract, not just a graphics problem.** One visible Warrior does not prove it is the only defender, that every other defender's type is public, or that exact enemy HP is public. Without an explicit combat visibility grant, the client would either depict an incomplete roster as a complete battle or invent/expose unauthorized information. A defending human also needs event delivery when an AI or another player attacks; relying only on the response to that human's own command cannot cover that case. Authorized appearance tokens can remain separate from private canonical unit IDs; revealing raw RNG values is unnecessary. Original `Fight`'s visibility grant and per-actor presentation consumers establish why the information is needed, while its multiplayer audience/redaction policy belongs to the server. [S1, S5–S8]

**Client-side eligibility bypasses would create contradictory worlds.** Enabling a button cannot make a rejected or unadvertised command legal. Locally deleting a Settler, forcing entry into an occupied tile, or announcing a guessed victory could disagree with the server and other players, then be reversed by the next authoritative update. Exact legal quotes, execution and authoritative receipts must agree. The non-combat classification issue below is therefore a rules/admission problem to resolve on the server, not a rendering workaround. The original combat/kill/aftermath chain likewise keeps presentation separate from canonical removal. [S1–S3, S7, S9; client evidence: `src/gameplay/server/cell_combat.rs`, `src/gameplay/server/commands.rs`, `src/gameplay/ui_model/combat.rs`]

**The Warrior report still needs matching evidence.** An opponent being able to attack a human Warrior does not establish that the reverse attack is currently legal or identify a failing layer. Obtain the human command's game/revision, current advertised legal action and actual footer/rejection before deciding whether quote generation, execution or client handling failed. The static civilian classification mismatch is not proof of that Warrior failure, nor proof of the exact reason a particular Settler attack was unavailable. The previously supplied AI game142 warnings did not match the human client game143 report; they cannot establish a common request/cause. This is an investigation boundary, not an assertion that those live failures have been fixed. [S1 for original eligibility; client diagnostic evidence: `src/gameplay/server/envelope.rs`, `src/gameplay/server/envelope/tests.rs`, `plans/reference-interaction-fidelity.md` live-report entry]

**Faithful playback does not require a real-time combat server.** The server can resolve an atomic combat command once, commit the authoritative outcome and attach an authorized event record for subsequent playback. The client can animate that record smoothly from local monotonic time and original SPR metadata, playing each admitted sound once. The server need not render graphics, transmit individual animation frames, receive one request per swing, or wait for a network round trip per sound. Stable battle/event identities and ordering allow the client to handle duplicate/redelivered data without replaying sounds or confusing separate battles. This is a proposed integration design, not an already implemented server feature. Interactive retreat is distinct: affecting the outcome requires a server-owned unresolved decision point, but such a decision point is not a prerequisite for basic post-resolution playback. [S3, S7–S9, S20 for the source mechanics/presentation distinction]

**Current delivery boundary.** Map HP, the source-layout renderer, formation-coordinate support, attack/death sprite sampling, sound routing and documentation are client-side capabilities. They do not certify a live combat screen. At this audit, `src/gameplay/runtime/network.rs::HttpTransport::submit` returns the response's `viewer_projection`; retaining its aggregate `combat` field alone would still not supply a missing event history. Battle View creation is currently supplied by explicit diagnostic cases in `src/gameplay/runtime/snapshot.rs`, not wired to real attacks. The server's `internal/gameplay/engine/combat.go::CombatResult` remained aggregate-only when rechecked at worktree HEAD `4dbee8be`; its civilian classifier still used the all-three-stats-below1 predicate. These are audited implementation facts, not historical CTP2 behavior or a guarantee that future server revisions remain unchanged. The client code intentionally leaves missing/private HP unknown and does not repair or simulate canonical battle results.

### Concrete non-combat fast-path mismatch in the audited server worktree

The imported Settler's defense10 means `cellCombatKindForUnit` in `internal/gameplay/engine/cell_combat_command.go` classifies it as `cellGround`: only attack<1 **and** defense<1 **and** ranged<1 yields `cellNoncombat`. Later the same file's fast path requires every member to be `cellNoncombat`. Thus the source-data Settler is not admitted to the immediate-loss path by this implementation. This is a static code/data mismatch, not proof of the cause of a particular live request rejection. Compare the original `ArmyData::Fight` branch and `UNIT_SETTLER` above. [S1, S17]

This is not Settler-specific: all sixteen civilian/specialist records listed in section1 have defense10, so the same all-three-stats-below1 predicate excludes them from `cellNoncombat`; the subsequent physical combat kind depends on their domain. Urban Planner and Sea Engineer must not be omitted, nor should the six non-`Civilian` specialists be lost behind a flag-only fix. This extends the static imported-data audit; it is not evidence of a reproduced live rejection for every unit. [S17]

Required server-owner action: preserve the deliberate fix that protects zero-melee defensive/ranged military units, but explicitly bind the full imported civilian/non-combat-specialist policy for the authoritative overrun path, cover its legal quote through execution/receipt, and verify mixed civilian/military cells do not become instant kills. The client already accepts an advertised Settler tile target without requiring a defender army; it cannot change server eligibility, run the overrun locally or infer missing private participants. No server file was modified for this audit.

### Minimum missing presentation contract (proposal, not an existing API)

To implement the source requirements without violating privacy, the server must explicitly bind: stable battle/event identity and audience; target/scenery and authorized bonuses; authorized participant appearance tokens/side/formation/facing; initial and event-local allowed health representation; ordered/batched placement/attack/effect/death events and completion; replay/duplicate rules; and any currently legal retreat choice. Foreign canonical IDs or raw RNG draws are **not** required merely to display an authorized actor token. Which participant appearances/counts/HP ratios are revealed is a server policy decision, not a client inference. The necessity of these inputs follows directly from the original `BattleEventData`/`BattleView` consumers. [S5–S9]

An explicit-input source-layout foundation is now implemented in `src/gameplay/ui_model/battle.rs` and `src/gameplay/runtime/render/battle.rs`: installed window descriptors/art, source anchors/painter order/facings, original attack/idle SPR timing, supplied-health heralds, once-only shared attack cues, native/accessibility dismissal and deliberately unavailable Retreat. `runtime/snapshot/battle_fixture.rs` supplies synthetic diagnostic inputs only; `gameplay-snapshot ... none battle 300` and `... none battle-finished 0` render those fixtures through production drawing. Model/native tests check actual source-art pixels, frame advancement, fixed-time determinism, sound assignment/deduplication and canonical-state isolation. These are client implementation facts, not a new historical claim or a server wire contract. Geometry/actions are traced to S5–S11 beside the implementation.

This foundation is **not** a wired/verified live combat screen. The source5px recessed viewport bevel is now an art-derived cached ring (`runtime/textures/battle_bevel.rs`), with native packed565 pixel checks and transparent-interior/cache/clip tests. An explicit `battle-formation` diagnostic exercises twelve actors per side across front/ranged/air/noncombat roles using installed sprites; its mixed-era roster/slots are synthetic, not a formation predicted by a client combat engine. Neither diagnostic certifies every formation/scenery combination.

Explicit single-actor death presentation is now supported: `ui_model/battle.rs::Action::Death`, `runtime/textures/units.rs::death_spec/battle_death_sample` and the Battle View renderer use the S7/S8 HasDeath+VICTORY rule or raw-image-zero/zero-motion15-step1500ms fallback, then retire only that rendered actor/herald. Original Warrior `SOUND_DEATH_WARRIOR` resolves to `GUV239.WAV` through the shared SFX path. Native/injected tests cover actual completed-death pixels, alpha/cache isolation, duration/metadata boundaries and the fact that zero HP alone is not a death event; `battle-death 750` is a synthetic inspection fixture, not a live battle. These are client implementation facts; the historical basis remains S7/S8 and installed Units.txt/sounds.txt.

Ordered event/effect/death sequencing, viewer-relative outcome audio, complete formation/animation visual certification, the reference-only extra bonus rows and live retreat remain unaccepted. No participant or death is inferred from aggregate casualties. Preserve this distinction in `PLAN.md` and its linked acceptance checklist. [S5–S10]
