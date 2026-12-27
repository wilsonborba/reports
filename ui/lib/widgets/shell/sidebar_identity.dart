import 'package:asodya_ui/asodya_ui.dart';
import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'package:reports_ui/core/tracking_manifest.dart';
import '../../core/build_info.dart';
import '../../core/config.dart';
import '../../l10n/strings.dart';
import '../../routes.dart';
import '../../services/auth_service.dart';
import '../../services/session_store.dart';
import '../../themes/report_palette.dart';
import '../../themes/theme_controller.dart';
import '../public/public_layout.dart';
import 'session_prompt.dart';
import 'top_bar.dart';
import 'user_avatar.dart';

/// Bottom-left sidebar section matching `AS3.CHROME.MATRIX.01`:
/// expandable Profile / Account panel (`Profile`, `Support`, conditional `Admin`,
/// `AsodyaThemeToggle.drawerRow`, `AsodyaLanguageSelector.segmented` `EN|PT|TH`,
/// and Sign Out / Sign In) pinned above the Rule 29 single-line version stamp.
class SidebarFooter extends StatefulWidget {
  final bool open;

  /// Optional explicit stamp override for tests; defaults to Rule 29 [buildLabel].
  final String? stamp;

  /// Called when the user taps the account trigger while the sidebar is collapsed.
  final VoidCallback? onRequestExpand;

  /// Whether the bottom-left account panel starts expanded (for isolated widget tests).
  final bool initialAccountExpanded;

  const SidebarFooter({
    super.key,
    required this.open,
    this.stamp,
    this.onRequestExpand,
    this.initialAccountExpanded = false,
  });

  @override
  State<SidebarFooter> createState() => _SidebarFooterState();
}

class _SidebarFooterState extends State<SidebarFooter> {
  late bool _accountExpanded = widget.initialAccountExpanded;

  @override
  void didUpdateWidget(covariant SidebarFooter oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.open && oldWidget.open) {
      _accountExpanded = false;
    }
  }

  void _toggleAccountPanel() {
    if (!widget.open) {
      widget.onRequestExpand?.call();
      setState(() => _accountExpanded = true);
      return;
    }
    setState(() => _accountExpanded = !_accountExpanded);
  }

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
        final p = context.palette;
        final tokens = AsodyaThemeExtension.of(context).colors;
        final theme = ThemeScope.of(context);
        final lang = LanguageScope.of(context);
        final deployedAt = widget.stamp == null ? buildDeployedAt : null;

        return Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (widget.open && _accountExpanded)
              _AccountPanel(
                user: user,
                theme: theme,
                lang: lang,
                dangerColor: tokens.semantic.danger.accent,
              ),
            Divider(height: 1, color: p.border),
            _AccountTrigger(
              user: user,
              open: widget.open,
              expanded: _accountExpanded,
              stamp: resolvedStamp,
              onToggle: _toggleAccountPanel,
            ),
            if (showStamp)
              Container(
                padding: const EdgeInsets.fromLTRB(16, 8, 16, 10),
                decoration: BoxDecoration(
                  border: Border(top: BorderSide(color: p.border)),
                ),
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

class _AccountPanel extends StatelessWidget {
  final SessionUser? user;
  final ThemeController theme;
  final LanguageController lang;
  final Color dangerColor;

  const _AccountPanel({
    required this.user,
    required this.theme,
    required this.lang,
    required this.dangerColor,
  });

  Widget _linkRow({
    required BuildContext context,
    required String itemKey,
    required String trackId,
    required AsodyaIconData icon,
    required String label,
    required VoidCallback onTap,
    bool external = true,
    Color? color,
  }) {
    final p = context.palette;
    return track(
      trackId,
      InkWell(
        key: Key(itemKey),
        borderRadius: AsodyaRadius.controlBorder,
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
          child: Row(
            children: [
              AsodyaIcon(icon, size: 17, color: color ?? p.textMuted),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w500,
                    color: color ?? p.textPrimary,
                  ),
                ),
              ),
              if (external)
                AsodyaIcon(
                  AsodyaIcons.externalLink,
                  size: 13,
                  color: p.textMuted,
                ),
            ],
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    final router = GoRouter.maybeOf(context);
    return Container(
      key: const Key('sidebar_account_panel'),
      decoration: BoxDecoration(
        color: p.surfaceAlt,
        border: Border(top: BorderSide(color: p.border)),
      ),
      padding: const EdgeInsets.all(8),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _linkRow(
            context: context,
            itemKey: 'nav_profile',
            trackId: 'shell.sidebar.profile',
            icon: AsodyaIcons.userAvatar,
            label: context.tr('nav_profile'),
            onTap: () => openPublicLink(ReportsConfig.profileUrl),
          ),
          _linkRow(
            context: context,
            itemKey: 'nav_support',
            trackId: 'shell.sidebar.support',
            icon: AsodyaIcons.support,
            label: context.tr('nav_support'),
            onTap: () => openPublicLink(ReportsConfig.supportAppUrl),
          ),
          if (user != null && user!.isAdmin)
            _linkRow(
              context: context,
              itemKey: 'nav_admin',
              trackId: 'shell.account.profile',
              icon: AsodyaIcons.shield,
              label: context.tr('nav_admin'),
              onTap: () => openPublicLink(AsodyaUrls.adminUri.toString()),
            ),
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: Divider(height: 1, color: p.border),
          ),
          track(
            'shell.theme.toggle',
            AsodyaThemeToggle.drawerRow(
              key: const Key('sidebar_theme_toggle'),
              tooltip: context.tr(
                theme.isDark ? 'switch_to_light' : 'switch_to_dark',
              ),
              onPressed: theme.toggle,
            ),
          ),
          const SizedBox(height: 6),
          AsodyaLanguageSelector.segmented(
            activeLanguageCode: selectorLanguageCode(lang.code),
            tooltip: context.tr('switch_language'),
            onSelected: (code) => selectReportsLanguage(context, lang, code),
          ),
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 6),
            child: Divider(height: 1, color: p.border),
          ),
          if (user != null)
            _linkRow(
              context: context,
              itemKey: 'identity_log_out',
              trackId: 'shell.account.logout',
              icon: AsodyaIcons.logout,
              label: context.tr('auth_log_out'),
              external: false,
              color: dangerColor,
              onTap: () {
                if (router != null) {
                  logOut(router);
                }
              },
            )
          else
            track(
              'shell.account.signin',
              AsodyaButton(
                key: const Key('sidebar_sign_in'),
                label: context.tr('sign_in'),
                size: AsodyaButtonSize.small,
                variant: AsodyaButtonVariant.primary,
                expand: true,
                onPressed: () {
                  final returnTo = router?.state.uri.path ?? AppRoutes.menu;
                  AuthService.instance.signIn(returnTo: returnTo);
                },
              ),
            ),
        ],
      ),
    );
  }
}

class _AccountTrigger extends StatelessWidget {
  final SessionUser? user;
  final bool open;
  final bool expanded;
  final String stamp;
  final VoidCallback onToggle;

  const _AccountTrigger({
    required this.user,
    required this.open,
    required this.expanded,
    required this.stamp,
    required this.onToggle,
  });

  String _role(BuildContext context, SessionUser current) {
    final key = 'auth_role_${current.role}';
    final role = Strings.values.containsKey(key)
        ? context.tr(key)
        : current.role;
    return current.provider.isEmpty ? role : '$role \u00B7 ${current.provider}';
  }

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    if (!open) {
      if (user == null) {
        return Padding(
          padding: const EdgeInsets.symmetric(vertical: 10),
          child: Center(
            child: InkWell(
              key: const Key('sidebar_account_trigger'),
              borderRadius: AsodyaRadius.controlBorder,
              onTap: onToggle,
              child: Padding(
                padding: const EdgeInsets.all(8),
                child: AsodyaIcon(
                  AsodyaIcons.userAvatar,
                  size: 20,
                  color: p.textMuted,
                ),
              ),
            ),
          ),
        );
      }
      final current = user!;
      final name = current.name.isEmpty ? current.userId : current.name;
      final tooltip = [
        name,
        if (current.email.isNotEmpty) current.email,
        _role(context, current),
        if (stamp.isNotEmpty) stamp,
      ].join('\n');
      final router = GoRouter.maybeOf(context);
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 10),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Tooltip(
              key: const Key('identity_block'),
              message: tooltip,
              child: InkWell(
                key: const Key('sidebar_account_trigger'),
                borderRadius: BorderRadius.circular(20),
                onTap: onToggle,
                child: ReportsUserAvatar(
                  user: current,
                  size: 30,
                  avatarKey: const Key('identity_avatar'),
                ),
              ),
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
                onPressed: () {
                  if (router != null) {
                    logOut(router);
                  }
                },
              ),
            ),
          ],
        ),
      );
    }

    if (user == null) {
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
        child: Material(
          color: expanded ? p.surfaceAlt : Colors.transparent,
          borderRadius: AsodyaRadius.controlBorder,
          child: InkWell(
            key: const Key('sidebar_account_trigger'),
            borderRadius: AsodyaRadius.controlBorder,
            onTap: onToggle,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
              child: Row(
                children: [
                  Container(
                    width: 30,
                    height: 30,
                    decoration: BoxDecoration(
                      color: p.surfaceAlt,
                      shape: BoxShape.circle,
                      border: Border.all(color: p.border),
                    ),
                    alignment: Alignment.center,
                    child: AsodyaIcon(
                      AsodyaIcons.userAvatar,
                      size: 16,
                      color: p.textMuted,
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Text(
                          context.tr('nav_account'),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontSize: 13,
                            fontWeight: FontWeight.w600,
                            color: p.textPrimary,
                          ),
                        ),
                        Text(
                          context.tr('preferences_menu'),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(fontSize: 11.5, color: p.textMuted),
                        ),
                      ],
                    ),
                  ),
                  AsodyaIcon(
                    expanded ? AsodyaIcons.chevronDown : AsodyaIcons.chevronUp,
                    size: 14,
                    color: p.textMuted,
                  ),
                ],
              ),
            ),
          ),
        ),
      );
    }

    final current = user!;
    final name = current.name.isEmpty ? current.userId : current.name;
    return Padding(
      key: const Key('identity_block'),
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
      child: Material(
        color: expanded ? p.surfaceAlt : Colors.transparent,
        borderRadius: AsodyaRadius.controlBorder,
        child: InkWell(
          key: const Key('sidebar_account_trigger'),
          borderRadius: AsodyaRadius.controlBorder,
          onTap: onToggle,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
            child: Row(
              children: [
                ReportsUserAvatar(
                  user: current,
                  size: 30,
                  avatarKey: const Key('identity_avatar'),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        name,
                        key: const Key('identity_name'),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: 13,
                          height: 1.25,
                          fontWeight: FontWeight.w600,
                          color: p.textPrimary,
                        ),
                      ),
                      if (current.email.isNotEmpty) ...[
                        const SizedBox(height: 2),
                        Text(
                          current.email,
                          key: const Key('identity_identification'),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontSize: 11.5,
                            height: 1.25,
                            color: p.textMuted,
                          ),
                        ),
                      ],
                      const SizedBox(height: 2),
                      Text(
                        _role(context, current),
                        key: const Key('identity_role'),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: 11,
                          height: 1.25,
                          fontWeight: FontWeight.w500,
                          color: p.textMuted,
                        ),
                      ),
                    ],
                  ),
                ),
                const SizedBox(width: 4),
                AsodyaIcon(
                  expanded ? AsodyaIcons.chevronDown : AsodyaIcons.chevronUp,
                  size: 14,
                  color: p.textMuted,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
