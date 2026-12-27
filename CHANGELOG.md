# Changelog

All notable changes to this project are listed here. The list comes from the commit history.

## [3.8.0] - 2026-12-27

### Features

- Upgrade `asodya_ui` to `v0.6.0` and enforce `AS3.CHROME.MATRIX.01` across all breakpoints (`390x844` mobile, `768x1024` tablet Option A, `1440x900` desktop) for both public pages and workspace dashboards.
- Replace custom modal navigation dialog with canonical `Scaffold.endDrawer` (`288px` mobile / `300px` tablet) containing navigation, account/profile actions (including conditional `Admin` for `access_level == 1`), `PREFERENCES` (`EN|PT|TH` + theme row), and Rule 29 version footer.
- Keep `< 1024px` top bar at `56px` with strictly `[Reports Logo + Reports]` on the left and `[Burger 44x44]` on the right, and move desktop workspace account, theme, language, and sign-out controls into the expandable bottom-left sidebar panel under a minimal `56px` top bar.
- Synchronize web launcher icons from the locked L1 Reports icon asset.

## [3.7.0] - 2026-12-27

### Refactor

- Upgrade `asodya_ui` to `v0.5.0` and apply `AS3.LAWS.v1` calm cardless restraint across public cards, KPI bands, pipeline steps, project tiles, and report catalog cards.
- Replace the merged top-bar preferences menu with separate `AsodyaLanguageSelector` (`EN`, `PT`, `TH`) and Sun/Moon `AsodyaThemeToggle` controls on desktop, and use canonical `288px` drawer controls on mobile and tablet.
- Regenerate web favicon and PWA icons from the L1 Extruded Asodya Cube Reports mark.
- Capture initial `Uri.base` synchronously in `main.dart` before `usePathUrlStrategy()` to preserve `/sync` auth exchange parameters.
- Replace private LAN default hosts in `.env.example`, `engine/src/core/config.rs`, and `ui/lib/core/config.dart` with loopback `127.0.0.1` defaults.

## [3.6.2] - 2026-12-26

### Bug fixes

- *(sync)* Emit all 11 technical-aggregate metrics and add last_good cache fallback

### Maintenance

- *(gitflow)* Back-merge v3.6.1 into development
- *(gitflow)* Back-merge v3.6.1 into feature/main

## [3.6.1] - 2026-12-26

### Bug fixes

- *(mobile)* Add canonical viewport meta tag
- *(embed)* Persist guest showcase cache and harden project lookup

### Maintenance

- *(gitflow)* Back-merge v3.6.0 into development
- *(gitflow)* Back-merge v3.6.0 into feature/main
- *(gitflow)* Promote Reports v3.6.1 to development

## [3.6.0] - 2026-12-26

### Features

- *(v3)* Align Reports chrome, tokens, and locked icon with asodya_ui v3

### Bug fixes

- *(ui)* Pin asodya_ui v0.1.0, rename ReportsUserAvatar, and keep build_info pure Dart

### Maintenance

- *(gitflow)* Back-merge v3.5.1 into development
- *(gitflow)* Back-merge v3.5.1 into feature/main
- *(gitflow)* Promote feature/main to development for v3.6.0

## [3.5.1] - 2026-12-24

### Features

- *(catalog)* Publish homepage commit activity and catalog snapshot cards (#77)

### Maintenance

- *(gitflow)* Back-merge v3.5.0 into development
- *(gitflow)* Back-merge v3.5.0 into feature/main
- *(gitflow)* Integrate homepage Reports cards into feature/main (#77)
- *(gitflow)* Promote feature/main to development for v3.5.1

## [3.5.0] - 2026-12-19

### Features

- *(version)* Add Rule 29 /version, deployed_at version.json, and footer label

### Maintenance

- *(gitflow)* Back-merge v3.4.0 into development
- *(gitflow)* Back-merge v3.4.0 into feature/main
- *(gitflow)* Promote feature/main to development for v3.5.0

## [3.4.0] - 2026-12-19

### Refactoring

- *(api)* Remove /me/ prefix from operational routes (#74)

### Maintenance

- *(gitflow)* Back-merge v3.3.11 into development
- *(gitflow)* Back-merge v3.3.11 into feature/main
- *(gitflow)* Promote feature/main to development for v3.4.0

## [3.3.11] - 2026-12-13

### Maintenance

- *(gitflow)* Back-merge v3.3.10 into development
- *(gitflow)* Back-merge v3.3.10 into feature/main
- *(repo)* Remove accidental instagram-Dewj_eyjZpV directory

### Other

- Integrate removal of instagram-Dewj_eyjZpV into feature/main
- Promote feature/main into development for v3.3.11

## [3.3.10] - 2026-12-13

### Features

- *(catalog)* Add role-durations aggregate metric for Wilson portfolio

### Maintenance

- *(gitflow)* Synchronize Reports v3.3.9 into development
- *(gitflow)* Synchronize Reports v3.3.9 into feature/main

### Other

- Integrate role-durations aggregate metric into feature/main
- Promote feature/main into development for v3.3.10

## [3.3.9] - 2026-12-12

### Features

- *(render-jobs)* Bind temporary jobs to authorized user data

### Bug fixes

- *(render-jobs)* Classify oversized changed snapshots consistently

### Documentation

- *(render-jobs)* Describe scoped rendering and patch release
- *(api)* Publish scoped render errors and field semantics

### Maintenance

- *(gitflow)* Back-merge v3.3.8 into development
- *(gitflow)* Integrate reviewed user-scoped rendering (#73)
- *(gitflow)* Promote user-scoped rendering to development

## [3.3.8] - 2026-12-10

### Bug fixes

- Prevent personal destination override through source metadata

### Maintenance

- *(gitflow)* Back-merge v3.3.7 into development

### Other

- Integrate Reports v3.3.8
- Promote Reports v3.3.8

## [3.3.7] - 2026-12-10

### Bug fixes

- Return private owner identity for Notes receipt recovery

### Maintenance

- *(gitflow)* Back-merge v3.3.6 into development

### Other

- Integrate Reports v3.3.7
- Promote Reports v3.3.7

## [3.3.6] - 2026-12-10

### Bug fixes

- Isolate ordinary Annotations resources from system destinations

### Maintenance

- *(gitflow)* Back-merge v3.3.5 into development

### Other

- Prepare Reports v3.3.6 app destination policy
- Integrate Reports v3.3.6
- Promote Reports v3.3.6

## [3.3.5] - 2026-12-10

### Bug fixes

- *(charts)* Retain original owner table row order

### Maintenance

- *(gitflow)* Back-merge v3.3.4 into development

### Other

- Integrate Preserve source table row order v3.3.5
- Promote Preserve source table row order v3.3.5

## [3.3.4] - 2026-12-10

### Bug fixes

- *(charts)* Recover legacy bindings and commit visual changes atomically

### Maintenance

- *(gitflow)* Back-merge v3.3.3 into development

### Other

- Integrate Recover legacy charts and protect failed visual updates v3.3.4
- Promote Recover legacy charts and protect failed visual updates v3.3.4

## [3.3.3] - 2026-12-10

### Bug fixes

- *(charts)* Bind owner chart selections to generated datasets

### Maintenance

- *(gitflow)* Back-merge v3.3.2 into development

### Other

- Integrate Apply selected owner chart visualizations v3.3.3
- Promote Apply selected owner chart visualizations v3.3.3

## [3.3.2] - 2026-12-10

### Bug fixes

- *(embeds)* Preserve selected filters in captured snapshots (wilsonborba/annotations#80)

### Maintenance

- *(gitflow)* Back-merge v3.3.1 into development

### Other

- Integrate Reports v3.3.2
- Promote Reports v3.3.2

## [3.3.1] - 2026-12-09

### Bug fixes

- *(ui)* Send the application as app_id in the session exchange (#72)

### Maintenance

- *(gitflow)* Back-merge v3.3.0 into development

### Other

- Bring the app_id fix into development (#72)
- Release v3.3.1 into main

## [3.3.0] - 2026-12-09

### Bug fixes

- *(api)* Return the user UUID as user_uuid_id from GET /me (#71)

### Maintenance

- *(gitflow)* Back-merge v3.2.2 into development

### Other

- Sync feature/main with v3.2.2
- Bring the GET /me user_uuid_id fix into development (#71)
- Release v3.3.0 into main

## [3.2.2] - 2026-12-08

### Features

- Merge system systemd unit installer into development

### Bug fixes

- *(systemd)* Install reports-engine as a system unit instead of --user

### Maintenance

- *(gitflow)* Back-merge release 3.2.1 into development

## [3.2.1] - 2026-12-08

### Features

- Merge fix/reports-routing-snapshots into development

### Bug fixes

- Filter unreadable reports in /me/reports, fix canonical menu links, preserve snapshot visuals

## [3.2.0] - 2026-12-05

### Features

- *(logs)* Stream redacted engine logs from the journald writer
- *(telemetry)* Track mapped Reports controls through shared SQL telemetry
- *(storage)* Save unfinished normalized storage work (#40)
- *(access)* Add per-user ownership, source app, control authority, audiences, and user-scoped caches (#41)
- *(owner-api)* Add owner APIs for user charts/diagrams with If-Match, idempotency, limits, and reuse warning (#42)
- *(datasets)* Add dataset_meta and dataset_field_semantics tables, validation, and API meta block (#48)
- *(embeds)* Add identity-aware search, viewer embeds and immutable snapshots (#43)
- *(templates)* Add normalized versioned visual templates and card bindings (#52)
- *(render-jobs)* Add temporary question visual render jobs (#54)
- *(package)* Extract chart renderer into reports_view package (#45)
- *(catalog)* Add comparison templates (catalog items 1 to 23) (#55)
- *(catalog)* Add change over time templates (catalog items 24 to 43) (#56)
- *(catalog)* Add part of a whole templates (catalog items 44 to 54) (#57)
- *(catalog)* Add distribution templates (catalog items 55 to 64) (#58)
- *(catalog)* Add relation and correlation templates (catalog items 65 to 73) (#59)
- *(catalog)* Add flow, process, and structure diagram templates (items 74 to 89) (#60)
- *(catalog)* Add sets templates (items 90 to 92) and bump reports_view for #60/#61
- *(catalog)* Add geographic catalog templates (items 93 to 98) (#62)
- *(catalog)* Add indicators and tables catalog templates (items 99 to 104) (#63)
- *(catalog)* Add science, AI, and assessment catalog templates (items 105 to 114) (#64)
- *(reports)* Support complete aggregate snapshots
- *(reports#70)* Add reproducible aggregate_snapshot v1 schema, technical-aggregates report, and 7 dataset/card definitions
- *(ingest)* Merge aggregate consumer catalog definitions (#70)
- *(reports#70)* Implement bounded dataset TTL cache, stale reload invalidation, and next-supported access
- *(reports#70)* Add global language-bytes-share dataset and causal 9-91 test
- *(reports)* Add bounded Domain and Wilson aggregate readers
- *(reports)* Add unified aggregate snapshot writer, idempotence, and scheduler
- *(engine)* Integrate normalized Reports backend and visual catalog
- *(engine)* Integrate Reports 3.2 backend release

### Bug fixes

- *(telemetry)* Replace tracking dependency with screen_trail (#39)
- *(storage)* Preserve applied migrations and legacy upgrade paths (#40)
- *(charts)* Apply null, zero, negative and missing_means rules in PDF export (#47)
- *(export)* Add restricted placeholder, axis titles, and card metadata for #51
- *(catalog)* Update reports_view goldens/layouts and add hierarchical parent slot (#55, #56, #57)
- *(distribution)* Bump reports_view to 288651e for theoretical normal qqPlot (#58)
- *(goldens)* Bump reports_view to 09e61b4 with real Ubuntu Sans and IBM Plex Sans Thai fonts (#55-#58)
- *(catalog)* Update reports_view ref and KPI PDF export (#62 #63 #64)
- *(reports)* Fix templates clippy type_complexity (#69) and bump reports_view (#62, #64)
- *(ui)* Bind report locale to framework localization
- *(locale)* Integrate reviewed host and embed locale binding (#65)
- *(reports#70)* Carry source timestamp in derived cache entries and align aggregates percentage unit to %
- *(reports#70)* Wire embed and dataset slot reload lifecycle and verify two different snapshots
- *(reports#70)* Propagate forceRefresh to dataset fetch, localize embed retry, and add consumer reload tests
- *(reports#70)* Reconcile existing schema and calculation versions in apply_bundle with inert fake tests
- *(reports#70)* Normalize DatasetSpec serde defaults, enforce schema v1 pin, and bind calculation input schema version
- *(catalog)* Bind causal 9/91 test to actual aggregates bundle and use unit-free share label
- *(catalog#70)* Support explicit real data_tier in aggregates publication and add provenance tests
- *(reports)* Publish and preserve visual bindings
- *(reports)* Enforce reader pagination/language fidelity, provenance, and run deadline
- *(reports)* Enforce writer lock fencing, clean shutdown, Unicode casefold, and redacted errors
- *(reports)* Isolate per-project sync status and cancel sync on server shutdown signal
- *(reports)* Own slug stream items across async_trait boundary and remove unused import
- *(tests)* Own HTTP method in aggregate_sync_test helper closure
- *(tests)* Verify redacted 503 shutdown contract and internal cancellation settlement
- *(reports)* Preserve legacy access on ownership migration

### Documentation

- *(changelog)* Record engine logging changes
- *(changelog)* Record Reports shared telemetry adoption
- *(templates)* Document template-only rendering and pin reports_view 7f001eb (#53)
- *(changelog)* Record aggregate consumer contracts (#70)
- *(changelog)* Record reviewed locale binding
- *(changelog)* Record visual bindings

### Tests

- *(reports#70)* Decouple fake engine from normalize_spec and add causal schema pin and stale draft tests
- *(reports#70)* Restore immutable schema v1 pin regression test
- *(reports)* Provision proj-a schema and deterministic shutdown entry sync
- *(reports)* Split scheduler and active HTTP cancellation proofs deterministically

### Maintenance

- Bump reports_view to 93f8025 for real relation chart renderers (#59)
- *(ui)* Pin hosted reports_view 0.2.0
- *(ui)* Bump reports_view for C12 contrast, ROC unavailability, and C8 nulls (#62, #64)

### Other

- Back-merge v3.1.2 into development
- Back-merge v3.1.2 into feature/main
- Add Reports engine log stream (#37)
- Add shared Reports frontend telemetry (#38)
- Switch Reports telemetry to screen_trail (#39)
- Normalize storage without changing applied migrations (#40)
- Format the Rust engine and tests (#67)
- Restore the engine formatting gate (#67)
- Add HTTP cache isolation and visibility invalidation tests
- Publish owner dataset records and add two-item visibility isolation route test
- Bump reports_view to b8bc4e8 (C23 localization and learning-curve null gap)
- Wire aggregate sync CLI, API/scheduler, freshness status, and behavioral tests
- *(reports)* Format release sources

## [3.1.2] - 2026-10-26

### Bug fixes

- *(ui)* Name api_for_apps, domain_api and FSM on the Architecture page (#27)
- *(ui)* Merge Architecture service names (#27)

### Other

- Back-merge v3.1.1 into development
- Back-merge v3.1.1 into feature/main
- Promote feature/main to development for v3.1.2
- Promote v3.1.2

## [3.1.1] - 2026-10-26

### Bug fixes

- Preserve original Reports charts and flat sharing controls (#34)
- Merge original chart embed fidelity (#34)
- Avoid keyring wait in chart preview capture (#34)
- Merge chart preview keyring fix (#34)
- *(ui)* Show rates by category as bars, not a part-to-whole donut (#36)
- *(ui)* Merge rate chart selection (#36)
- *(ui)* Scale rate bars to the whole 0 to 100% range (#36)
- *(ui)* Merge rate bar scale (#36)
- *(ui)* Report the page route and real app version in client errors (#32)
- *(ui)* Merge client error route and version (#32)
- *(ui)* Write dates as DD/MM/AAAA in pt-BR (#12)
- *(ui)* Merge pt-BR dates (#12)

### Tests

- *(ui)* Cover pt-BR letters in the PDF export (#15)
- *(ui)* Merge pt-BR PDF coverage (#15)

### Other

- Promote release/v3.1.0 to development
- Promote feature/main to development for v3.1.1
- Promote v3.1.1

## [3.1.0] - 2026-10-26

### Features

- Expose public item embeds and data-backed PNG previews (#33)
- Merge individual embed descriptors (#33)
- Add compact item views and copyable embed sharing (#34)
- Merge compact embed sharing (#34)
- Merge embed release verification (#35)

### Tests

- Verify public embed visibility and document release operations (#35)

### Other

- Back-merge v3.0.0 into development
- Back-merge v3.0.0 into feature/main
- Promote v3.1.0

## [3.0.0] - 2026-10-25

### Features

- *(engine)* Tier filter and caller access counts
- *(engine)* Card order of a report
- *(fixtures)* 4 reports of 4 sections with 4 charts per project
- *(ui)* Navigation, guest prompt, tier filters, chart share and brand colors
- Access tags, toolbar filter, soft chart colors

### Bug fixes

- *(dal)* Bind optional values as plain values for PostgreSQL
- *(population)* Compare schema fields by path so a rerun reuses the published version
- *(export)* Leave out sections without a readable card
- *(fixtures)* Fixed access cases in the sample data
- *(ui)* Remove the gradient behind the hero bands
- *(ui)* Asodya.com palette, lime with black and purple with white
- *(ui)* Opening another report from the sidebar draws its cards
- *(ui)* Calmer dashboard accents, full-width chart titles

### Maintenance

- Start the Reports platform history
- Remove the Scalar API docs

### Other

- Promote feature/main to development for v3.0.0
- Promote v3.0.0

