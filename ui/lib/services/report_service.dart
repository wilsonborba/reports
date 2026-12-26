import 'dart:convert';

import 'package:reports_view/reports_view.dart' show VisualTemplate;
import 'package:shared_preferences/shared_preferences.dart';

import '../models/report.dart';
import 'api_client.dart';
import 'catalog_service.dart';
import 'session_store.dart';

/// Report and dataset data with the access rules of the engine.
///
/// A guest reads the showcase (`/projects/{p}/showcase/{r}`): it already holds the first
/// rows of every public card, so those cards need no second call. A signed-in user reads
/// the session routes. If the session expired (401), the store becomes a guest and the
/// guest view loads; nothing redirects. A 403 stays an error: access is limited.
class ReportService {
  static ReportService instance = ReportService(ApiClient());

  final ApiClient api;
  final Duration ttl;
  final bool publicOnly;
  final CatalogService templateCatalog;
  final Map<String, (DateTime, ReportView)> _reports = {};
  final Map<String, (DateTime, DatasetPage)> _datasets = {};

  /// Rows of a public card that the showcase sends inline.
  static const int showcaseRows = 500;

  ReportService(this.api, {this.ttl = const Duration(minutes: 5), this.publicOnly = false, CatalogService? templateCatalog})
      : templateCatalog = templateCatalog ?? CatalogService(api, ttl: ttl);

  String get _mode => !publicOnly && SessionStore.instance.hasSession ? 'u:${SessionStore.instance.user?.userId}' : 'guest';

  /// [tier] keeps only the cards of that tier (engine filter); null shows every card.
  Future<ReportView> report(String project, String report, {required String lang, String? tier, bool forceRefresh = false}) async {
    final key = '$_mode/$project/$report/$lang/${tier ?? ''}';
    final q = {'lang': lang, 'tier': ?tier};
    final hit = _reports[key];
    if (!forceRefresh && hit != null && DateTime.now().difference(hit.$1) < ttl) return hit.$2;
    final session = SessionStore.instance;
    if (!publicOnly && session.hasSession) {
      try {
        final view = ReportView.fromJson(await api.getJson('/projects/$project/reports/$report', q));
        _reports[key] = (DateTime.now(), view);
        return view;
      } on ApiException catch (e) {
        if (!e.needsLogin) rethrow;
        session.markExpired();
      }
    }
    return _loadGuestShowcase(
      project,
      report,
      lang: lang,
      tier: tier,
      forceRefresh: forceRefresh,
    );
  }

  Future<ReportView> _loadGuestShowcase(
    String project,
    String report, {
    required String lang,
    String? tier,
    required bool forceRefresh,
  }) async {
    final q = {'lang': lang, 'tier': ?tier};
    final storageKey = 'showcase_cache:$project:$report:$lang:${tier ?? ''}';
    final now = DateTime.now();
    SharedPreferences? prefs;
    Map<String, dynamic>? showcaseJson;
    var cachedAt = now;

    try {
      prefs = await SharedPreferences.getInstance();
      if (!forceRefresh) {
        final stored = prefs.getString(storageKey);
        if (stored != null) {
          final decoded = jsonDecode(stored) as Map<String, dynamic>;
          final at = DateTime.fromMillisecondsSinceEpoch(decoded['at'] as int);
          if (now.difference(at) < ttl) {
            showcaseJson = Map<String, dynamic>.from(decoded['data'] as Map);
            cachedAt = at;
          }
        }
      }
    } catch (_) {
      // Browser storage can be blocked; the API answers instead.
    }

    if (showcaseJson == null) {
      showcaseJson = await api.getJson('/projects/$project/showcase/$report', q);
      cachedAt = DateTime.now();
      try {
        await prefs?.setString(
          storageKey,
          jsonEncode({
            'at': cachedAt.millisecondsSinceEpoch,
            'data': showcaseJson,
          }),
        );
      } catch (_) {}
    }

    final showcase = Showcase.fromJson(showcaseJson);
    final guestKey = 'guest/$project/$report/$lang/${tier ?? ''}';
    _reports[guestKey] = (cachedAt, showcase.view);
    for (final entry in showcase.pages.entries) {
      final page = await _resolveVisual(entry.value, project, lang);
      _datasets[_datasetKey('guest', project, report, entry.key, lang, showcaseRows, 0, const {})] = (cachedAt, page);
    }
    return showcase.view;
  }

  static String _datasetKey(String mode, String project, String report, String id, String lang, int limit, int offset, Map<String, String> filters) {
    final sorted = filters.keys.toList()..sort();
    return '$mode/$project/$report/$id/$lang/$limit/$offset/${sorted.map((k) => '$k=${filters[k]}').join('&')}';
  }

  /// [filters] holds query parameters such as `f.provider` or `f.day.from`.
  Future<DatasetPage> dataset(String project, String report, String datasetId,
      {required String lang, Map<String, String> filters = const {}, int limit = 500, int offset = 0, bool forceRefresh = false}) async {
    final mode = _mode;
    final key = _datasetKey(mode, project, report, datasetId, lang, limit, offset, filters);
    final hit = _datasets[key];
    if (!forceRefresh && hit != null && DateTime.now().difference(hit.$1) < ttl) return hit.$2;
    // A guest first page that the showcase already sent.
    if (mode == 'guest' && offset == 0 && filters.isEmpty && limit <= showcaseRows) {
      final inline = _datasets[_datasetKey('guest', project, report, datasetId, lang, showcaseRows, 0, const {})];
      if (inline != null && (!forceRefresh && DateTime.now().difference(inline.$1) < ttl) && (inline.$2.rows.length < showcaseRows || limit == showcaseRows)) {
        final page = DatasetPage(descriptor: inline.$2.descriptor, rows: inline.$2.rows.take(limit).toList(), offset: 0, limit: limit, totalRows: inline.$2.totalRows, lineage: inline.$2.lineage, visual: inline.$2.visual, visualTemplate: inline.$2.visualTemplate);
        _datasets[key] = (inline.$1, page);
        return page;
      }
    }
    final query = {'lang': lang, 'limit': '$limit', 'offset': '$offset', ...filters};
    final session = SessionStore.instance;
    if (!publicOnly && session.hasSession) {
      try {
        final page = await _resolveVisual(DatasetPage.fromJson(await api.getJson('/projects/$project/reports/$report/datasets/$datasetId', query)), project, lang);
        _datasets[key] = (DateTime.now(), page);
        return page;
      } on ApiException catch (e) {
        if (!e.needsLogin) rethrow;
        session.markExpired();
      }
    }
    final page = await _resolveVisual(DatasetPage.fromJson(await api.getJson('/projects/$project/showcase/$report/cards/$datasetId', query)), project, lang);
    _datasets[_datasetKey('guest', project, report, datasetId, lang, limit, offset, filters)] = (DateTime.now(), page);
    return page;
  }

  /// All rows of a dataset (up to [maxRows]) through `limit` and `offset` pages.
  Future<DatasetPage> allRows(String project, String report, String datasetId,
      {required String lang, Map<String, String> filters = const {}, int pageSize = 1000, int maxRows = 5000, bool forceRefresh = false}) async {
    final first = await dataset(project, report, datasetId, lang: lang, filters: filters, limit: pageSize, forceRefresh: forceRefresh);
    final rows = [...first.rows];
    final target = first.totalRows < maxRows ? first.totalRows : maxRows;
    var offset = first.rows.length;
    while (rows.length < target && offset < target) {
      final next = await dataset(project, report, datasetId, lang: lang, filters: filters, limit: pageSize, offset: offset, forceRefresh: forceRefresh);
      if (next.rows.isEmpty) break;
      rows.addAll(next.rows);
      offset += next.rows.length;
    }
    return DatasetPage(descriptor: first.descriptor, rows: rows.take(target).toList(), offset: 0, limit: target, totalRows: first.totalRows, lineage: first.lineage, visual: first.visual, visualTemplate: first.visualTemplate);
  }

  Future<DatasetPage> _resolveVisual(DatasetPage page, String project, String lang) async {
    final binding = page.visual;
    if (binding == null) return page;
    final List<VisualTemplate> templates;
    try {
      templates = await templateCatalog.templates(project, lang: lang);
    } on ApiException {
      // Retain the data and binding. The renderer shows its localized unavailable state
      // when metadata cannot be resolved instead of guessing from fields or losing the card.
      return DatasetPage(
        descriptor: page.descriptor,
        rows: page.rows,
        offset: page.offset,
        limit: page.limit,
        totalRows: page.totalRows,
        lineage: page.lineage,
        visual: binding,
      );
    }
    VisualTemplate? template;
    for (final candidate in templates) {
      if (candidate.templateId == binding.template && candidate.version == binding.version) {
        template = candidate;
        break;
      }
    }
    return DatasetPage(
      descriptor: page.descriptor,
      rows: page.rows,
      offset: page.offset,
      limit: page.limit,
      totalRows: page.totalRows,
      lineage: page.lineage,
      visual: binding,
      visualTemplate: template,
    );
  }

  int get cachedDatasets => _datasets.length;

  void invalidate(String project, [String? report, String? datasetId]) {
    final reportPart = report != null ? '/$report/' : '/';
    _reports.removeWhere((k, _) => k.contains('/$project$reportPart'));
    if (datasetId != null) {
      _datasets.removeWhere((k, _) => k.contains('/$project$reportPart$datasetId/'));
    } else {
      _datasets.removeWhere((k, _) => k.contains('/$project$reportPart'));
    }
  }

  void invalidateReport(String project, String report) => invalidate(project, report);

  void invalidateDataset(String project, String report, String datasetId) => invalidate(project, report, datasetId);

  void clear() {
    _reports.clear();
    _datasets.clear();
  }
}
