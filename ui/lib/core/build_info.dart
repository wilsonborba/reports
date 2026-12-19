import 'config.dart';

/// Deployment time injected by the web build scripts (ISO-8601 +07:00).
const String buildTimestamp = String.fromEnvironment('BUILD_TIMESTAMP');

/// Single-line Rule 29 build label (`v{version} · YYYY-MM-DD HH:mm:ss ICT`), or empty when unset.
String get buildLabel => buildTimestamp.isEmpty
    ? ''
    : formatBuildLabel(ReportsConfig.appVersion, buildTimestamp);

String formatBuildLabel(String version, String timestamp) {
  final normalized = timestamp
      .replaceFirst(RegExp(r' ICT$'), '+07:00')
      .replaceFirst(RegExp(r' \+07$'), '+07:00');
  final parsed = DateTime.tryParse(normalized);
  if (parsed == null) return 'v$version · $timestamp';
  final bangkok = parsed.toUtc().add(const Duration(hours: 7));
  final displayed = bangkok
      .toIso8601String()
      .substring(0, 19)
      .replaceFirst('T', ' ');
  return 'v$version · $displayed ICT';
}
