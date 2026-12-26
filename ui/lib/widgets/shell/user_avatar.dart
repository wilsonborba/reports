import 'package:asodya_ui/asodya_ui.dart';
import 'package:flutter/material.dart';
import '../../core/config.dart';
import '../../services/session_store.dart';

/// Shared Asodya user avatar for Reports loaded from
/// `GET /user/avatar/v1/{user_uuid_id}` (`ASB.FINAL`), falling back cleanly to a
/// high-contrast monogram circle when the user has not uploaded an avatar or the
/// network image is unavailable.
class ReportsUserAvatar extends StatelessWidget {
  final SessionUser user;
  final double size;
  final Key? avatarKey;

  const ReportsUserAvatar({
    super.key,
    required this.user,
    this.size = 30,
    this.avatarKey,
  });

  /// Resolved gateway avatar URL for [user], or `null` when [SessionUser.userId] is empty.
  String? get avatarUrl =>
      user.userId.isEmpty ? null : ReportsConfig.userAvatarUrl(user.userId);

  String get _initial {
    final label = user.name.trim().isEmpty ? user.userId.trim() : user.name.trim();
    return label.isEmpty ? '?' : label.characters.first.toUpperCase();
  }

  @override
  Widget build(BuildContext context) {
    final ext = AsodyaThemeExtension.of(context);
    final tokens = ext.colors;
    final url = avatarUrl;
    final fallback = CircleAvatar(
      radius: size / 2,
      backgroundColor: tokens.brandPurple,
      child: Text(
        _initial,
        style: TextStyle(
          fontSize: size * 0.46,
          fontWeight: FontWeight.w600,
          color: tokens.onBrandPurple,
        ),
      ),
    );

    if (url == null) {
      return KeyedSubtree(key: avatarKey, child: fallback);
    }

    return SizedBox(
      key: avatarKey,
      width: size,
      height: size,
      child: ClipOval(
        child: Image.network(
          url,
          width: size,
          height: size,
          fit: BoxFit.cover,
          filterQuality: FilterQuality.medium,
          semanticLabel: user.name.isEmpty ? user.userId : user.name,
          errorBuilder: (_, _, _) => fallback,
        ),
      ),
    );
  }
}
