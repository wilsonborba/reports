import 'config.dart';

const String _middleDot = '\u00B7';
const Duration _ictOffset = Duration(hours: 7);
final RegExp _forbiddenPrefixPattern = RegExp(
  r'^(release|version|deploy|deployed|updated|build)\b',
  caseSensitive: false,
);

/// Deployment time injected by the web build scripts (ISO-8601 +07:00).
const String buildTimestamp = String.fromEnvironment('BUILD_TIMESTAMP');

/// Normalizes [version] for Rule 29 display (strips one leading `v`/`V`, rejects
/// empty strings, line breaks, and forbidden prefixes).
String normalizeBuildVersion(String version) {
  final trimmed = version.trim();
  if (trimmed.isEmpty) {
    throw ArgumentError.value(version, 'version', 'Version must not be empty.');
  }
  if (trimmed.contains('\n') || trimmed.contains('\r')) {
    throw ArgumentError.value(
      version,
      'version',
      'Version must not contain line breaks.',
    );
  }
  if (_forbiddenPrefixPattern.hasMatch(trimmed)) {
    throw ArgumentError.value(
      version,
      'version',
      'Version must not include forbidden prefix labels.',
    );
  }
  final normalized = (trimmed.startsWith('v') || trimmed.startsWith('V'))
      ? trimmed.substring(1).trim()
      : trimmed;
  if (normalized.isEmpty || _forbiddenPrefixPattern.hasMatch(normalized)) {
    throw ArgumentError.value(
      version,
      'version',
      'Version must contain a valid version number.',
    );
  }
  return normalized;
}

/// Parses an ISO-8601 or ICT timestamp string into a [DateTime], or `null` when invalid.
DateTime? parseBuildTimestamp(String timestamp) {
  final trimmed = timestamp.trim();
  if (trimmed.isEmpty) return null;
  final normalized = trimmed
      .replaceFirst(RegExp(r' ICT$'), '+07:00')
      .replaceFirst(RegExp(r' \+07$'), '+07:00');
  return DateTime.tryParse(normalized);
}

/// Parsed deployment instant for version display, or `null` when unset.
DateTime? get buildDeployedAt => parseBuildTimestamp(buildTimestamp);

/// Single-line Rule 29 build label (`v{version} · YYYY-MM-DD HH:mm:ss ICT`), or empty when unset.
String get buildLabel => buildTimestamp.isEmpty
    ? ''
    : formatBuildLabel(ReportsConfig.appVersion, buildTimestamp);

/// Formats canonical single-line version text per Rule 29 in pure Dart (ICT, UTC+07:00).
String formatBuildLabel(String version, String timestamp) {
  final normalized = normalizeBuildVersion(version);
  final parsed = parseBuildTimestamp(timestamp);
  if (parsed == null) {
    return 'v$normalized $_middleDot ${timestamp.trim()}';
  }
  final ict = parsed.toUtc().add(_ictOffset);
  final year = ict.year.toString().padLeft(4, '0');
  final month = ict.month.toString().padLeft(2, '0');
  final day = ict.day.toString().padLeft(2, '0');
  final hour = ict.hour.toString().padLeft(2, '0');
  final minute = ict.minute.toString().padLeft(2, '0');
  final second = ict.second.toString().padLeft(2, '0');
  return 'v$normalized $_middleDot $year-$month-$day $hour:$minute:$second ICT';
}
