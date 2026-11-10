# Released CTP2 minimap (RadarMap)

Authority is the local **released** source under `ctp2_source/ctp2_code/`, not the Apolyton Edition. Installed LDL/art/strings are read-only references; this document contains no copied assets. This specification is linked from `PLAN.md`.

## Window, controls and lifecycle

`ui/interface/radarwindow.cpp::radarwindow_Initialize` builds `RadarWindow` from installed `ctp2/ctp2_data/english/uidata/layouts/controlpanel.ldl`. It anchors the window bottom-left. The map interior is square: screen-height/3, except width<=800 uses `198-leftBorder-rightBorder`. With the installed12px side borders this is174px. `TopBorder` is36px, bottom border12px: at the native800x600 reference the window is198x222 and the map is `(12,414,174,174)`. Source dynamically resizes the border pieces; it does not letterbox a rotated world inside that square.

`TopBorder.Button1..7` are Units, Cities, Borders, Filter, Trade, Terrain, Minimize. `radarwindow_Initialize` overrides their LDL X coordinates with seven24px columns at this reference size; the minimize switch is separately right-aligned. There is **one** row, not two repeated Trade/Terrain controls. OFF/ON images are upcb20u/20,21u/21,22u/22,23u/23,24u/24,25u/25,26/27. The `uprb*` pieces establish the frame. Each switch retains its `STATUSBAR_MINIMAP_*` and `TOOLTIP_MINIMAP_*` string IDs.

`RadarMap::InitCommon` creates retained map/temp surfaces and reads profile display flags. `Resize` recalculates metrics and rerenders. `Setup`, `Update`, `RedrawTile` and `Idle` refresh the retained chart. `DrawThis -> UpdateMap` blits that chart and then paints the **current** view rectangle. Hiding the radar does not issue a unit order. `MinimizeCallback` moves the window so only its36px top strip remains; it does not shrink the world chart or create another viewport.

## The rectangular chart and staggered rows

`ui/aui_ctp2/radarmap.cpp::{CalculateMetrics,RenderTile,RenderMapTile,RenderNormalTile,RenderSpecialTile,RenderMap,MapToPixel}` establish:

- `tilePixelWidth = controlWidth / worldWidth`, independently `tilePixelHeight = controlHeight / worldHeight`.
- A temporary raster has **2*worldWidth columns and worldHeight rows**. Each ordinary cell paints two adjacent horizontal samples.
- Native cell `(x,y)` first chooses column `(x + floor(y/2)) mod worldWidth` (`ceil(y/2)` receives integer division in this C++ expression).
- Odd rows shift right by one temporary sample, i.e. **half a cell**. The last odd-row cell splits between the rightmost sample and the first sample of that row.
- Therefore an interior cell's displayed horizontal center, before periodic normalization, is `x + y/2 + 1/2`; its vertical center is `y + 1/2`.
- `MapToPixel` calculates an odd-row `nudge` but does not use it. Marker/input adaptation must follow the actual painted half-cell layout, not preserve that unused-variable discrepancy.
- The temporary chart scales into the **whole** map control; the Filter flag selects the original scaling filter. There are no diamond-shaped canonical voids inside a fully known world chart.

For a nearest-sampled chart pixel `(px,py)` relative to its interior, the independent integer reference is:

```
row = floor(py*worldHeight/controlHeight)
halfColumn = floor(2*px*worldWidth/controlWidth)
column = floor((halfColumn-row)/2) mod worldWidth
```

`ui/aui_utils/primitives.cpp::primitives_Scale16` starts at source zero, not at destination+0.5. Filter ON shifts each source coordinate by-0.5, bilinearly weights four temporary samples, then truncates **packed565/555** channels before expanding to SDL RGB. Integer rational weights avoid repeated floating accumulation. Original filtered first/last taps can read negative/one-past source memory: the client deliberately fixes this by clamping both taps to the real chart edge, not wrapping into unrelated memory or invented knowledge. This restores the original optional filter, not a change to global UI density or screenshot-fitting resampling.

Add any public nonzero world minimum only after obtaining these local coordinates. This modulo is a **chart row-layout operation**, not permission for gameplay to wrap a bounded world.

The server uses Cartesian canonical cells whereas the released engine has its own staggered MapPoint/view-coordinate conventions. Keep server IDs, canonical coordinates, physical wrapping, main-map rendering and movement rules unchanged. Apply the above row-layout adapter consistently to radar terrain, markers and inverse clicks. Never rotate only the white outline or fill missing observed terrain to make a screenshot look right.

## Knowledge, colors and optional layers

`RadarMap::GetVisiblePlayerToRender/RadarTileColor` use the visible player's knowledge. Unexplored terrain is black; remembered cells use last-seen terrain, not current hidden contents. Current visible/radar-detected units and cities can supply owner colors; a selected city is red. Terrain-off mode uses coarse land/water colors. `RadarTileBorder/RenderTileBorder` draw known territorial borders. `RenderTrade/RenderTradeRoute` place yellow route marks only where actual trade-route cell geometry exists. The overlay array can override a known cell's color.

Client/server privacy takes precedence over the old in-process getters: a client must not reconstruct hidden radar contacts, trade paths, territorial owners or city changes from private server data. Server route endpoints are not a route-cell manifest. Unsupported observations must stay explicitly unavailable, not be replaced with invented yellow lines/contacts. The existing yellow selected-unit marker is a client addition, not a claim that the source painted that same marker.

## White view rectangle: one current view, optional seam fragments

`RadarMap::RenderViewRect` reads **one** `TiledMap::GetMapViewRect`. It does not enumerate every periodic copy of the whole map. It clamps bounded axes and splits only an axis whose world topology actually wraps. A rectangle crossing a wrapping seam has pieces touching opposite chart edges; those are not two unrelated closed boxes. Source draws the real top/bottom/left/right edges, **not extra closing edges at a wrapping seam**.

For this client's Cartesian main camera, obtain the enclosing chart bounds from its inverse-transformed screen corners, then perform the same bounded/wrapped interval operation. The indicator is a conservative navigation **bounding rectangle**, not an exact visible-cell polygon or disclosure of terrain. Do not confuse these bounds with server-authorized visibility.

Changing zoom changes the camera footprint, hence the indicator size; it does not enlarge the full-world radar terrain. Preserve current integer world zoom and current overlay UI scale. On worlds smaller than the entire view, bound coverage to the whole chart and deduplicate the indicator rather than copying the source's limited single-seam arithmetic past its intended dimensions.

### November9 screenshot diagnosis boundary

`images/nov-9-weird-minimap-regular-size-map.png` shows two separated white outlines, one around no revealed terrain. The old client combined a rotated, void-corner chart with `Camera::copies()` and clipped every periodic viewport AABB to the entire rectangular control, including chart voids. That can produce another **floating** box without crossing a chart edge. It is not evidence that the source has two simultaneous cameras, nor sufficient evidence that changing GUI scale will fix it. The regression must exercise a rectangular64x128 wrapped world with an interior primary view and check the actual white-pixel components.

## Navigation and cancellation

`MouseLGrabInside` checks disabled/interactive/ownership/control bounds, resets smooth offsets, maps the click into displayed tile coordinates, centers the same current view size and refreshes/invalidates the main map. `ComputeCenteredMap/CenterMap` perform the programmatic centering equivalent. The original aligns view top to an even staggered row. `MouseRGrabInside` refreshes the chart, not a world command. `IncludePointInView` can recenter a point outside the current view.

The client's approved extension holds a radar-origin left drag and continually centers valid public canonical cells. A map-origin unit drag must not become a radar drag. Release/outside/focus loss/modal/key/right cancellation ends capture without a retained journey or server request. Terrain and inverse navigation share the exact same row mapping, including unknown black cells: public bounds permit camera navigation, not terrain discovery.

## Implemented local controls and source field

The six source profile defaults are Yes in installed `ctp2_program/ctp/userprofile.txt`; minimize starts off. Shared native/accessibility rectangles are x12,36,60,84,108,132,159, yTop+14,24x20. Released `aui_switch.cpp::{MouseLGrabInside,MouseLDropInside,SetState}` grants pointer ownership on press and invokes ON/OFF on matching release; outside/focus/hidden/modal cancellation and double-click notification must not toggle or drop a world order. `ctp2_Switch.cpp::DrawThis` centers20px art(+2x), shows ON while grabbed, and uses the3px pressed/raised bevel over uptg32. All fourteen installed states and transient press compare against independent native source-order composition. Minimize keeps its header interactive, releases the old map's input shield, and restores the same chart without camera/selection/authority changes.

Installed `Colors00.txt` contains nine generic + seventeen player rows before `COLOR_TERRAIN_0`. Terrain color is indexed by **terrain database record order**, not `TilesetIndex`: Forest is database0/art22. The loader reads associations, never embeds/copies the asset table. Current received participant slots determine owner colors, selected known cities use source red, cities precede unit contacts, cities-off can expose an authorized unit, and terrain-off uses named grass/deep colors from observed classification only. Current visible units exclude cargo/stale descriptors; remembered cities/owners remain last-observed facts. Known-owner strokes follow actual canonical server adjacency, never fabricate a physical seam or neutral ownership from a missing field. This is the Cartesian integration adapter, not a hidden C++ world lookup.

Only bounded sampled parents/colors and public owner/contact metadata are retained. Exact array witnesses plus actual value equality adopt nonvisual receipt updates; filter/layer/contact/owner changes invalidate the correct field and ordinary/pressed header pixels independently. Normal authoritative reconciliation preserves these local flags. The existing yellow selected-unit marker remains an explicit client addition. Current server `visibility.go::TradeRouteProjection` has endpoints/public facts, not route cells: the Trade preference remains local and enabling it explicitly reports unavailable route-cell geometry. It does **not** turn endpoints into yellow paths or unknown data into a zero route census. Additional native radar-detection/overlay observations are not invented.

## Verification and limits

Use fileless mocked projections, original art read-only and in-memory SDL readback. Cover full rectangular sampling, source odd-row seam, nonzero origins, known/remembered/hidden colors, unit/city markers, bounded and supported wrapping axes, no floating boxes, source open seam edges, zoom footprint changes, native/retained raster agreement, clipping/restoration and accessible/native drag cancellation with zero captured commands. Do not contact a real server/database in tests.

Global UI scaling remains deferred. The current174px control remains fixed under the existing overlay-scale policy; do not silently adopt source resolution-dependent resizing or resampling to fit the screenshot. Unsupported server layer observations and whole-game/reference-frame parity are not certified by a correct radar projection.
