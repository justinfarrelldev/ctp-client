# Original ruin-exploration text (explicit user addition)

Parent/priority owner: [PLAN.md](../PLAN.md#execution-order), full-screen-reference-parity.md reference23 evidence. User explicitly requests ruin exploration text match the original game. Keep UI-first order; current screen work continues, then integrate this into ruin popup/reference23 rather than losing it as a generic backlog note.

## November 6 barbarian ambush regression

- [x] Inspect `images/nov-6-2026-reward-details-unavailable.png`; audit released `gs/gameobj/GoodyHuts.cpp::OpenGoody(GOODY_BARBARIANS)` -> installed `default/gamedata/script.slc::84BesetByVandals` -> `english/gamedata/info_str.txt::BESET_BY_VANDALS`. Failed spawning is a separate empty outcome/93BesetByNothing, never inferred from nearby units.
- [x] Read-only server HEAD333ca878 `internal/gameplay/engine/ruins.go::exploreRuin` already sends explicit `reward_kind="barbarians"` on successful spawning. Bind that received outcome to cached installed localization; missing localization and unknown kinds remain unavailable, no copied prose/new rules or server changes.
- [x] Model and actual native source-font popup-body pixel regressions observed RED (unavailable prose), now GREEN. Native expected paragraph is painted independently over original frame; all body pixels compared in memory. Dedupe/read/no-replay and missing-localization negatives retained; geometry/scale/eye/Close unchanged. Fresh all-feature LLVM1182 tests GREEN/88.59% lines>=80; required lint-fix/strict lint GREEN. Normal unchanged hooks enforce full suite/dedicated build. This bounded fix is not full reference23 or other reward wording/layout acceptance.

## Earlier complete-popup reference acceptance (retained)

- [x] Review new current-client-ruin-oct-22-2026.png alongside original ruin-information-popup.png: current popup is an ADVANCE reward with raw synthetic content ID and date/Eye/body typography differences; original example is268 gold. Retain both distinct reward cases, never use gold prose for an advance. Exact original localization/SLIC mapping remains the next unchecked source audit.
- [ ] Inspect reference ruin-information-popup.png and local original ruin event/SLIC/message/string call chain, including localized installed gold/advance/unit/city/empty variants and substitution semantics. Do not use community source or copy asset files/text databases.
- [ ] Identify which original localized string ID/variant is justified by each received notification reward_kind/content_id/amount. Prefer cached installed strings, not hardcoded copied prose. Never infer an undisclosed reward/profile, gold amount, unit/city name, civilization or location.
- [ ] RED exact original wording/substitutions/line wrapping for confirmed gold and all applicable authorized variants; explicit unknown stays unavailable rather than fabricated original empty/gold result. Test null/empty/zero distinctions, malformed substitutions and Unicode without executing SLIC/private game logic.
- [ ] Bind shared semantic/native popup text to original localization; preserve stable notice/read/date/eye behavior and current network-status ownership. No local treasury/advance/unit/city mutation or reward replay.
- [ ] In-memory native reference23 layout/typography and full-frame comparison with source-backed fixture; no gameplay masks or unverified acceptance. Keep other reward outcomes independently tested rather than calling a single gold case complete.
- [ ] Update FIXES/main/parent/workload and exact contract gaps; strict lint/full tests>=80% LLVM/dedicated native build/<800 modules, lint-fix and normal hooks commit. Never write files/contact live services in tests or modify server/original/assets.

Then continue all remaining UI-first screens/mouse workflows/all33 acceptances and every other main-plan item. This task does not permit invented rewards or copying copyrighted assets.
