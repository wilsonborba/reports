import 'package:asodya_ui/asodya_ui.dart';
import 'package:reports_ui/core/tracking_manifest.dart';
import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import '../../core/build_info.dart';
import '../../core/config.dart';
import '../../l10n/strings.dart';
import '../../services/session_store.dart';
import '../../themes/report_palette.dart';
import 'session_prompt.dart';
import 'user_avatar.dart';

/// Bottom of the sidebar: the signed-in user (shared `/user/avatar/v1/{user_uuid_id}`
/// avatar, name, email, role) with a Log out button, and below it the Rule 29
/// single-line version stamp (`v{version} · YYYY-MM-DD HH:mm:ss ICT`).
class SidebarFooter extends StatefulWidget {
  final bool open;

  /// Optional explicit stamp override for tests; defaults to Rule 29 [buildLabel].
  final String? stamp;

  const SidebarFooter({
    super.key,
    required this.open,
    this.stamp,
  });

  @override
  State<SidebarFooter> createState() => _SidebarFooterState();
}

class _SidebarFooterState extends State<SidebarFooter> {
  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: SessionStore.instance,
      builder: (context, _) {
        final user = SessionStore.instance.hasSession
            ? SessionStore.instance.user
            : null;
        final resolvedStamp = widget.stamp ?? buildLabel;
        final showStamp = widget.open && resolvedStamp.isNotEmpty;
        if (user == null && !showStamp) return const SizedBox.shrink();
        final p = context.palette;
        final deployedAt = widget.stamp == null ? buildDeployedAt : null;

        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Divider(height: 1, color: p.border),
            if (user != null)
              _IdentityBlock(
                user: user,
                open: widget.open,
                stamp: resolvedStamp,
              ),
            if (showStamp)
              Padding(
                padding: EdgeInsets.fromLTRB(16, user == null ? 10 : 0, 16, 10),
                child: deployedAt != null
                    ? AsodyaVersionLabel(
                        key: const Key('deploy_stamp'),
                        version: ReportsConfig.appVersion,
                        deployedAt: deployedAt,
                        style: AsodyaTypography.monoStyle(
                          fontSize: 11,
                          color: p.textMuted,
                        ),
                      )
                    : Text(
                        resolvedStamp,
                        key: const Key('deploy_stamp'),
                        maxLines: 1,
                        softWrap: false,
                        overflow: TextOverflow.ellipsis,
                        style: AsodyaTypography.monoStyle(
                          fontSize: 11,
                          color: p.textMuted,
                        ),
                      ),
              ),
          ],
        );
      },
    );
  }
}

class _IdentityBlock extends StatelessWidget {
  final SessionUser user;
  final bool open;
  final String stamp;

  const _IdentityBlock({
    required this.user,
    required this.open,
    required this.stamp,
  });

  String _role(BuildContext context) {
    final key = 'auth_role_${user.role}';
    final role = Strings.values.containsKey(key) ? context.tr(key) : user.role;
    return user.provider.isEmpty ? role : '$role \u00B7 ${user.provider}';
  }

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    final name = user.name.isEmpty ? user.userId : user.name;
    final avatar = ReportsUserAvatar(
      user: user,
      size: 30,
      avatarKey: const Key('identity_avatar'),
    );
    final details = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(
          name,
          key: const Key('identity_name'),
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: TextStyle(
            fontSize: 13.5,
            height: 1.25,
            fontWeight: FontWeight.w600,
            color: p.textPrimary,
          ),
        ),
        if (user.email.isNotEmpty) ...[
          const SizedBox(height: 3),
          Text(
            user.email,
            key: const Key('identity_identification'),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(fontSize: 12, height: 1.25, color: p.textMuted),
          ),
        ],
        const SizedBox(height: 6),
        Text(
          _role(context),
          key: const Key('identity_role'),
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: TextStyle(
            fontSize: 11.5,
            height: 1.25,
            fontWeight: FontWeight.w500,
            color: p.textMuted,
          ),
        ),
      ],
    );
    final tooltip = [
      name,
      if (user.email.isNotEmpty) user.email,
      _role(context),
      if (stamp.isNotEmpty) stamp,
    ].join('\n');
    void onLogOut() => logOut(GoRouter.of(context));
    if (!open) {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 12),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Tooltip(
              key: const Key('identity_block'),
              message: tooltip,
              child: avatar,
            ),
            const SizedBox(height: 8),
            track(
              'shell.account.logout',
              IconButton(
                key: const Key('identity_log_out'),
                tooltip: context.tr('auth_log_out'),
                icon: AsodyaIcon(
                  AsodyaIcons.logout,
                  size: 18,
                  color: p.textMuted,
                ),
                onPressed: onLogOut,
              ),
            ),
          ],
        ),
      );
    }
    return Padding(
      key: const Key('identity_block'),
      padding: const EdgeInsets.fromLTRB(16, 16, 16, 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              avatar,
              const SizedBox(width: 12),
              Expanded(child: details),
            ],
          ),
          const SizedBox(height: 14),
          track(
            'shell.account.logout',
            OutlinedButton.icon(
              key: const Key('identity_log_out'),
              onPressed: onLogOut,
              icon: AsodyaIcon(
                AsodyaIcons.logout,
                size: 16,
                color: p.textPrimary,
              ),
              label: Text(context.tr('auth_log_out')),
              style: OutlinedButton.styleFrom(
                foregroundColor: p.textPrimary,
                side: BorderSide(color: p.border),
                shape: const RoundedRectangleBorder(
                  borderRadius: AsodyaRadius.controlBorder,
                ),
                padding: const EdgeInsets.symmetric(
                  horizontal: 12,
                  vertical: 10,
                ),
                textStyle: const TextStyle(
                  fontSize: 12.5,
                  fontWeight: FontWeight.w500,
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
