## [3.3.9] - 2026-12-12

### Features

- *(render-jobs)* Bind temporary jobs to authorized user data

### Bug fixes

- *(render-jobs)* Classify oversized changed snapshots consistently

## 3.3.8 — 2026-12-10

- Require ordinary personal owner-API creates and updates to use the dedicated destination regardless of caller-supplied source_app metadata. Verified administrators retain custom destination edits.
- Preserve reads of legacy owner items, public browsing, immutable snapshots, ownership isolation and the separate service/admin ingestion paths. Existing items are not moved or rewritten.

## 3.3.7 — 2026-12-10

- Include authoritative owner identity in the private owner-item summary so Notes can verify and recover a recorded chart save. Preserve public dataset responses and strict cross-owner access checks.

## 3.3.6 — 2026-12-10

- Require ordinary Annotations resources to use the dedicated Annotations destination, including direct owner-API creation and updates. Verified administrators retain explicit destination choice.
- Preserve existing read/browse paths, owner isolation, idempotent creation and selected chart rendering. Legacy resources remain readable; ordinary edits cannot write back into system destinations.

# Changelog

All notable changes to this project are listed here. The list comes from the commit history.

## [3.3.5] - 2026-12-10

- Owner chart rows retain their original table order, including equal categories, before the existing filter/sort/pagination pipeline. The fix uses existing source ordinals only for row schemas linked to owner-chart-v1 metadata. Cached pre-upgrade owner results are not reused. No document fields or schema versions change.

## [3.3.4] - 2026-12-10

- Existing charts with a known published stored template display it even when an older server never wrote their visual binding. A same-key creation retry repairs its original item.
- Data replacement and settings updates commit the dataset pointer, visual binding and owner metadata together. A failed binding write retains the old data/configuration and ETag for retry. Invalid or unregistered legacy template metadata retains the prior automatic view.

## [3.3.3] - 2026-12-10

- Owner-created charts bind the selected published template, mapped fields and options to their generated dataset. Preview, note cards and replacement data retain the chosen visualization. Settings changes refresh the binding.
- Validate template publication, slots, source field types and options before writing chart documents. Existing note and owner-chart document schemas are unchanged (Annotations #92).

## [3.3.2] - 2026-12-10

- Card snapshot capture honors the source's declared filters. Date-filtered snapshots preserve the selected period in existing metadata, so reopening the captured content agrees with the preview (Annotations #80).

## [3.3.1] - 2026-12-09

### 🐛 Bug Fixes

- *(ui)* Send the application as `app_id` in the session exchange, the gateway field name (#72)

## [3.3.0] - 2026-12-09

### 🐛 Bug Fixes

- *(api)* `GET /me` returns the user UUID as `user_uuid_id`, the name of the gateway `x-uuid` value in every Asodya app. The `user_id` field is removed (#71)
- *(ui)* Read `user_uuid_id` from `GET /me` (#71)

## [3.2.1] - 2026-12-08

### 🐛 Bug Fixes

- *(api)* Exclude inaccessible (`!can_view`) and empty reports from `GET /me/projects/{project}/reports`
- *(routing)* Emit canonical `/v1/menu/{project}/{report}` links in `open_in_reports_url` and add `/v1/projects/:project/reports/:report` GoRouter redirects
- *(snapshots)* Persist and return `visual` binding in card snapshots
- *(ui)* Update `reports_view` to v0.3.2 (`menu` route link builder) and streamline dashboard header navigation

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

