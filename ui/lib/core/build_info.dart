import 'package:asodya_ui/asodya_ui.dart';
import 'config.dart';

/// Deployment time injected by the web build scripts (ISO-8601 +07:00).
const String buildTimestamp = String.fromEnvironment('BUILD_TIMESTAMP');

/// Parses an ISO-8601 or ICT timestamp string into a [DateTime], or `null` when invalid.
DateTime? parseBuildTimestamp(String timestamp) {
  final trimmed = timestamp.trim();
  if (trimmed.isEmpty) return null;
  final normalized = trimmed
      .replaceFirst(RegExp(r' ICT$'), '+07:00')
      .replaceFirst(RegExp(r' \+07$'), '+07:00');
  return DateTime.tryParse(normalized);
}

/// Parsed deployment instant for [AsodyaVersionLabel], or `null` when unset.
DateTime? get buildDeployedAt => parseBuildTimestamp(buildTimestamp);

/// Single-line Rule 29 build label (`v{version} · YYYY-MM-DD HH:mm:ss ICT`), or empty when unset.
String get buildLabel => buildTimestamp.isEmpty
    ? ''
    : formatBuildLabel(ReportsConfig.appVersion, buildTimestamp);

/// Formats canonical single-line version text per Rule 29 using `asodya_ui`.
String formatBuildLabel(String version, String timestamp) {
  final parsed = parseBuildTimestamp(timestamp);
  if (parsed == null) {
    final normalized = normalizeAsodyaVersion(version);
    return 'v$normalized \u00B7 ${timestamp.trim()}';
  }
  return formatAsodyaVersionLabel(version: version, deployedAt: parsed);
}
