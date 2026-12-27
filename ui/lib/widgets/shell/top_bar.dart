import 'package:asodya_ui/asodya_ui.dart';
import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import '../../core/config.dart';
import '../../core/tracking_manifest.dart';
import '../../l10n/strings.dart';
import '../../routes.dart';
import '../../services/auth_service.dart';
import '../../services/session_store.dart';
import '../../themes/report_palette.dart';
import '../../themes/theme_controller.dart';
import '../brand/asodya_brand.dart';
import '../public/public_layout.dart';
import 'session_prompt.dart';
import 'user_avatar.dart';

/// One top-level destination in the canonical Asodya v3 public top bar.
class PublicTab {
  final String id;
  final String route;
  final String labelKey;
  final String? externalUrl;

  const PublicTab(
    this.id,
    this.route,
    this.labelKey, {
    this.externalUrl,
  });

  bool get isExternal => externalUrl != null;

  /// True when [path] belongs to this destination.
  bool matches(String path) {
    if (isExternal) return false;
    if (route == AppRoutes.home) {
      return path == AppRoutes.home ||
          path.startsWith('${AppRoutes.home}/') ||
          path == AppRoutes.menu ||
          path == '${AppRoutes.menu}/';
    }
    return path.startsWith(route);
  }
}

/// Canonical Asodya v3 Top Bar (`AS3.NAV.VOCAB`, `R02`, `B06`, `N06`, `R03`):
/// - Left brand lockup: locked Reports icon + `Reports` title (clicks to `/v1/home`).
/// - Left-anchored primary public tabs: `Overview`, `About` (`https://asodya.com/about`),
///   and `Contact` (`https://supports.asodya.com`).
/// - Calm right-side controls: primary CTA (`Sign In` when logged out on public pages +
///   compact preferences menu), or shared user Avatar menu (`Profile`, `Support`,
///   Theme, Language, `Log out`) when signed in.
/// - Mobile (`< 768px`): clean full-screen drawer with explicit `X` close control.
class TopBar extends StatelessWidget implements PreferredSizeWidget {
  const TopBar({super.key});

  static const double height = AsodyaSpacing.topBarHeight;

  /// Breakpoint where left-anchored primary tabs and inline preferences show in the top bar.
  static const double tabsMinWidth = AsodyaSpacing.desktopMinWidth;

  static const List<PublicTab> tabs = [
    PublicTab('overview', AppRoutes.home, 'pub_nav_overview'),
    PublicTab(
      'about',
      ReportsConfig.aboutUrl,
      'pub_nav_about',
      externalUrl: ReportsConfig.aboutUrl,
    ),
    PublicTab(
      'contact',
      ReportsConfig.supportUrl,
      'pub_nav_contact',
      externalUrl: ReportsConfig.supportUrl,
    ),
  ];

  /// Internal Reports sub-destinations exposed inside the mobile drawer.
  static const List<PublicTab> drawerSubTabs = [
    PublicTab('overview', AppRoutes.home, 'pub_nav_overview'),
    PublicTab('projects', AppRoutes.homeProjects, 'pub_nav_projects'),
    PublicTab('reports', AppRoutes.menu, 'pub_nav_reports'),
    PublicTab('science', AppRoutes.homeScience, 'pub_nav_science'),
    PublicTab('architecture', AppRoutes.homeArchitecture, 'pub_nav_architecture'),
  ];

  @override
  Size get preferredSize => const Size.fromHeight(height);

  @override
  Widget build(BuildContext context) {
    final router = GoRouter.maybeOf(context);
    if (router == null) return _bar(context, '');
    return ListenableBuilder(
      listenable: Listenable.merge([
        router.routerDelegate,
        SessionStore.instance,
      ]),
      builder: (context, _) => _bar(context, router.state.uri.path),
    );
  }

  Widget _bar(BuildContext context, String path) {
    final p = context.palette;
    final width = MediaQuery.sizeOf(context).width;
    final wide = width >= tabsMinWidth;
    final compact = width < 480;
    final inDashboard =
        path.startsWith('${AppRoutes.menu}/') &&
        path != AppRoutes.menu &&
        path != '${AppRoutes.menu}/';
    final isPublicPage = !path.startsWith(AppRoutes.menu);

    final brand = Semantics(
      link: true,
      child: InkWell(
        key: const Key('top_bar_home'),
        borderRadius: AsodyaRadius.controlBorder,
        onTap: () => context.go(AppRoutes.home),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 6),
          child: AsodyaBrand(showName: !compact),
        ),
      ),
    );

    final rightControls = _RightControls(
      path: path,
      showSignInCta: isPublicPage,
      showInlinePreferences: wide,
    );

    return Container(
      height: height,
      padding: const EdgeInsets.symmetric(horizontal: 16),
      decoration: BoxDecoration(
        color: p.canvas,
        border: Border(bottom: BorderSide(color: p.border)),
      ),
      child: Row(
        children: [
          brand,
          if (!inDashboard && wide) ...[
            const SizedBox(width: 16),
            Expanded(
              child: Align(
                alignment: Alignment.centerLeft,
                child: Semantics(
                  container: true,
                  label: context.tr('pub_nav_label'),
                  child: SingleChildScrollView(
                    scrollDirection: Axis.horizontal,
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        for (final t in tabs)
                          _Tab(tab: t, selected: t.matches(path)),
                      ],
                    ),
                  ),
                ),
              ),
            ),
            const SizedBox(width: 12),
          ] else
            const Spacer(),
          rightControls,
          if (!inDashboard && !wide) ...[
            const SizedBox(width: 4),
            IconButton(
              key: const Key('top_bar_menu'),
              tooltip: context.tr('pub_nav_open_menu'),
              icon: AsodyaIcon(
                AsodyaIcons.menu,
                size: 20,
                color: p.textPrimary,
              ),
              onPressed: () => _openDrawer(context, path),
            ),
          ],
        ],
      ),
    );
  }

  /// Full-screen mobile slide drawer with explicit X close button (`R03`).
  void _openDrawer(BuildContext context, String path) {
    final router = GoRouter.of(context);
    showGeneralDialog<void>(
      context: context,
      barrierDismissible: true,
      barrierLabel: context.tr('pub_nav_close_menu'),
      barrierColor: Colors.black.withValues(alpha: 0.45),
      transitionDuration: const Duration(milliseconds: 200),
      pageBuilder: (dialogContext, _, _) => _MobileDrawer(
        path: path,
        onNavigateInternal: (route) {
          Navigator.of(dialogContext).pop();
          router.go(route);
        },
        onOpenExternal: (url) {
          Navigator.of(dialogContext).pop();
          openPublicLink(url);
        },
        onClose: () => Navigator.of(dialogContext).pop(),
        onLogOut: () {
          Navigator.of(dialogContext).pop();
          logOut(router);
        },
      ),
      transitionBuilder: (context, animation, _, child) => SlideTransition(
        position: Tween<Offset>(
          begin: const Offset(1, 0),
          end: Offset.zero,
        ).animate(CurvedAnimation(parent: animation, curve: Curves.easeOutCubic)),
        child: child,
      ),
    );
  }
}

/// Left-anchored public top-bar tab with sharp `0px` bottom active indicator (`N06`, `AS3.RULE.02`).
class _Tab extends StatelessWidget {
  final PublicTab tab;
  final bool selected;

  const _Tab({required this.tab, required this.selected});

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    return Semantics(
      selected: selected,
      link: true,
      child: InkWell(
        key: Key('nav_tab_${tab.id}'),
        onTap: () {
          if (tab.isExternal) {
            openPublicLink(tab.externalUrl!);
          } else {
            context.go(tab.route);
          }
        },
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 150),
          height: TopBar.height,
          padding: const EdgeInsets.symmetric(horizontal: 12),
          alignment: Alignment.center,
          decoration: BoxDecoration(
            border: Border(
              bottom: BorderSide(
                color: selected ? p.accent : Colors.transparent,
                width: 3,
              ),
            ),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                context.tr(tab.labelKey),
                style: TextStyle(
                  fontSize: 14,
                  fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                  color: selected ? p.textPrimary : p.textMuted,
                ),
              ),
              if (tab.isExternal) ...[
                const SizedBox(width: 5),
                AsodyaIcon(
                  AsodyaIcons.externalLink,
                  size: 12,
                  color: p.textMuted,
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

/// Calm right-side top-bar controls (`AS3.CHROME.CONTROLS.01` + `AS3.I18N.THEME.ALL11.01`):
/// - Desktop (`>= 1024px`): separate `AsodyaLanguageSelector` (`EN`, `PT`, `TH`) and
///   Sun/Moon `AsodyaThemeToggle` side-by-side in BOTH signed-out and signed-in states.
/// - Mobile/tablet (`< 1024px`): minimal `Sign In` / user avatar trigger alongside the burger menu.
class _RightControls extends StatelessWidget {
  final String path;
  final bool showSignInCta;
  final bool showInlinePreferences;

  const _RightControls({
    required this.path,
    required this.showSignInCta,
    required this.showInlinePreferences,
  });

  @override
  Widget build(BuildContext context) {
    final theme = ThemeScope.of(context);
    final lang = LanguageScope.of(context);
    return ListenableBuilder(
      listenable: SessionStore.instance,
      builder: (context, _) {
        final session = SessionStore.instance;
        final bool signedIn = session.hasSession && session.user != null;
        return Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (showInlinePreferences) ...[
              AsodyaLanguageSelector(
                activeLanguageCode: _selectorLanguageCode(lang.code),
                height: 36,
                tooltip: context.tr('switch_language'),
                onSelected: (code) => _selectLanguage(context, lang, code),
              ),
              const SizedBox(width: 8),
              track(
                'shell.theme.toggle',
                AsodyaThemeToggle(
                  size: 36,
                  tooltip: context.tr(
                    theme.isDark ? 'switch_to_light' : 'switch_to_dark',
                  ),
                  onPressed: theme.toggle,
                ),
              ),
              if (signedIn || showSignInCta) const SizedBox(width: 8),
            ],
            if (signedIn)
              _AvatarAccountMenu(user: session.user!, path: path)
            else if (showSignInCta)
              track(
                'shell.account.signin',
                AsodyaButton(
                  key: const Key('top_bar_sign_in'),
                  label: context.tr('sign_in'),
                  size: AsodyaButtonSize.small,
                  variant: AsodyaButtonVariant.primary,
                  onPressed: () =>
                      AuthService.instance.signIn(returnTo: AppRoutes.menu),
                ),
              ),
          ],
        );
      },
    );
  }
}

String _selectorLanguageCode(String code) {
  final normalized = code.trim().toLowerCase();
  if (normalized == 'th' || normalized.startsWith('th-')) return 'th';
  if (normalized == 'pt' || normalized.startsWith('pt-')) return 'pt';
  return 'en';
}

void _selectLanguage(
  BuildContext context,
  LanguageController lang,
  String code,
) {
  final normalized = code.trim().toLowerCase();
  final AppLanguage target = normalized == 'th'
      ? AppLanguage.th
      : normalized == 'pt' || normalized.startsWith('pt-')
      ? AppLanguage.pt
      : AppLanguage.en;
  final String trackId = switch (target) {
    AppLanguage.en => 'shell.language.english',
    AppLanguage.pt => 'shell.language.portuguese',
    AppLanguage.th => 'shell.language.thai',
  };
  ScreenTrailScope.maybeOf(context)?.event('click', reportElements[trackId]!);
  lang.set(target);
}

/// User avatar trigger opening Profile, Support, Theme, Language, and Log out.
class _AvatarAccountMenu extends StatelessWidget {
  final SessionUser user;
  final String path;

  const _AvatarAccountMenu({required this.user, required this.path});

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    final theme = ThemeScope.of(context);
    final lang = LanguageScope.of(context);
    final name = user.name.isEmpty ? user.userId : user.name;
    final inReportsArea = path.startsWith(AppRoutes.menu);

    return MenuAnchor(
      alignmentOffset: const Offset(0, 8),
      menuChildren: [
        Padding(
          padding: const EdgeInsets.fromLTRB(14, 10, 14, 8),
          child: SizedBox(
            width: 220,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(
                  name,
                  maxLines: 1,
                  softWrap: false,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: 13.5,
                    fontWeight: FontWeight.w600,
                    color: p.textPrimary,
                  ),
                ),
                if (user.email.isNotEmpty) ...[
                  const SizedBox(height: 2),
                  Text(
                    user.email,
                    maxLines: 1,
                    softWrap: false,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontSize: 12, color: p.textMuted),
                  ),
                ],
              ],
            ),
          ),
        ),
        Divider(height: 1, color: p.border),
        track(
          'shell.account.profile',
          MenuItemButton(
            key: const Key('top_bar_profile'),
            leadingIcon: AsodyaIcon(
              AsodyaIcons.userAvatar,
              size: 16,
              color: p.textMuted,
            ),
            trailingIcon: AsodyaIcon(
              AsodyaIcons.externalLink,
              size: 13,
              color: p.textMuted,
            ),
            onPressed: () => openPublicLink(ReportsConfig.profileUrl),
            child: Text(context.tr('nav_profile')),
          ),
        ),
        track(
          'shell.account.support',
          MenuItemButton(
            key: const Key('top_bar_support'),
            leadingIcon: AsodyaIcon(
              AsodyaIcons.support,
              size: 16,
              color: p.textMuted,
            ),
            trailingIcon: AsodyaIcon(
              AsodyaIcons.externalLink,
              size: 13,
              color: p.textMuted,
            ),
            onPressed: () => openPublicLink(ReportsConfig.supportAppUrl),
            child: Text(context.tr('nav_support')),
          ),
        ),
        Divider(height: 1, color: p.border),
        track(
          'shell.theme.toggle',
          MenuItemButton(
            key: const Key('top_bar_theme'),
            closeOnActivate: false,
            leadingIcon: AsodyaIcon(
              theme.isDark ? AsodyaIcons.sun : AsodyaIcons.moon,
              size: 16,
              color: p.textMuted,
            ),
            onPressed: theme.toggle,
            child: Text(
              context.tr(theme.isDark ? 'switch_to_light' : 'switch_to_dark'),
            ),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(12, 6, 12, 8),
          child: _LanguageSwitch(
            code: lang.code,
            onChanged: (c) => lang.set(
              c == 'th'
                  ? AppLanguage.th
                  : c == 'pt-BR'
                  ? AppLanguage.pt
                  : AppLanguage.en,
            ),
          ),
        ),
        if (!inReportsArea) ...[
          Divider(height: 1, color: p.border),
          track(
            'shell.account.logout',
            MenuItemButton(
              key: const Key('top_bar_log_out'),
              leadingIcon: AsodyaIcon(
                AsodyaIcons.logout,
                size: 16,
                color: p.textMuted,
              ),
              onPressed: () => logOut(GoRouter.of(context)),
              child: Text(context.tr('auth_log_out')),
            ),
          ),
        ],
      ],
      builder: (context, controller, _) => Tooltip(
        message: context.tr('account_menu'),
        child: InkWell(
          key: const Key('top_bar_avatar'),
          borderRadius: BorderRadius.circular(20),
          onTap: () => controller.isOpen ? controller.close() : controller.open(),
          child: Padding(
            padding: const EdgeInsets.all(3),
            child: ReportsUserAvatar(user: user, size: 30),
          ),
        ),
      ),
    );
  }
}

/// Mobile slide drawer (`288px` canonical width on `>= 340px`) with explicit `X` close button.
class _MobileDrawer extends StatelessWidget {
  final String path;
  final ValueChanged<String> onNavigateInternal;
  final ValueChanged<String> onOpenExternal;
  final VoidCallback onClose;
  final VoidCallback onLogOut;

  const _MobileDrawer({
    required this.path,
    required this.onNavigateInternal,
    required this.onOpenExternal,
    required this.onClose,
    required this.onLogOut,
  });

  bool _matchesDrawerTab(PublicTab tab) {
    if (tab.route == AppRoutes.home) {
      return path == AppRoutes.home || path == '${AppRoutes.home}/';
    }
    return path.startsWith(tab.route);
  }

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    final theme = ThemeScope.of(context);
    final lang = LanguageScope.of(context);
    final session = SessionStore.instance;

    Widget navRow({
      required String id,
      required String label,
      required bool selected,
      required VoidCallback onTap,
      bool external = false,
      AsodyaIconData? icon,
    }) {
      return Semantics(
        selected: selected,
        link: true,
        child: InkWell(
          key: Key('nav_menu_$id'),
          onTap: onTap,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 14),
            decoration: BoxDecoration(
              color: selected ? p.surfaceAlt : Colors.transparent,
              border: Border(
                left: BorderSide(
                  color: selected ? p.accent : Colors.transparent,
                  width: 3,
                ),
              ),
            ),
            child: Row(
              children: [
                if (icon != null) ...[
                  AsodyaIcon(
                    icon,
                    size: 18,
                    color: selected ? p.textPrimary : p.textMuted,
                  ),
                  const SizedBox(width: 12),
                ],
                Expanded(
                  child: Text(
                    label,
                    style: TextStyle(
                      fontSize: 16,
                      fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                      color: p.textPrimary,
                    ),
                  ),
                ),
                if (external)
                  AsodyaIcon(
                    AsodyaIcons.externalLink,
                    size: 15,
                    color: p.textMuted,
                  ),
              ],
            ),
          ),
        ),
      );
    }

    final double screenWidth = MediaQuery.sizeOf(context).width;
    final double drawerWidth = screenWidth >= 340
        ? AsodyaWorkspaceShell.mobileDrawerWidth
        : screenWidth;

    return Align(
      alignment: Alignment.centerRight,
      child: SizedBox(
        key: const Key('mobile_drawer_panel'),
        width: drawerWidth,
        height: double.infinity,
        child: Material(
          color: p.surface,
          child: SafeArea(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
            Container(
              height: AsodyaSpacing.mobileHeaderHeight,
              padding: const EdgeInsets.symmetric(horizontal: 16),
              decoration: BoxDecoration(
                border: Border(bottom: BorderSide(color: p.border)),
              ),
              child: Row(
                children: [
                  const AsodyaBrand(logoSize: 26),
                  const Spacer(),
                  IconButton(
                    key: const Key('nav_menu_close'),
                    tooltip: context.tr('pub_nav_close_menu'),
                    icon: AsodyaIcon(
                      AsodyaIcons.close,
                      size: 20,
                      color: p.textPrimary,
                    ),
                    onPressed: onClose,
                  ),
                ],
              ),
            ),
            Expanded(
              child: ListView(
                padding: const EdgeInsets.symmetric(vertical: 8),
                children: [
                  for (final t in TopBar.drawerSubTabs)
                    navRow(
                      id: t.id,
                      label: context.tr(t.labelKey),
                      selected: _matchesDrawerTab(t),
                      onTap: () => onNavigateInternal(t.route),
                    ),
                  Divider(height: 24, color: p.border),
                  navRow(
                    id: 'about',
                    label: context.tr('pub_nav_about'),
                    selected: false,
                    external: true,
                    onTap: () => onOpenExternal(ReportsConfig.aboutUrl),
                  ),
                  navRow(
                    id: 'contact',
                    label: context.tr('pub_nav_contact'),
                    selected: false,
                    external: true,
                    onTap: () => onOpenExternal(ReportsConfig.supportUrl),
                  ),
                  if (session.hasSession) ...[
                    Divider(height: 24, color: p.border),
                    navRow(
                      id: 'profile',
                      label: context.tr('nav_profile'),
                      selected: false,
                      external: true,
                      icon: AsodyaIcons.userAvatar,
                      onTap: () => onOpenExternal(ReportsConfig.profileUrl),
                    ),
                    navRow(
                      id: 'support',
                      label: context.tr('nav_support'),
                      selected: false,
                      external: true,
                      icon: AsodyaIcons.support,
                      onTap: () => onOpenExternal(ReportsConfig.supportAppUrl),
                    ),
                    navRow(
                      id: 'log_out',
                      label: context.tr('auth_log_out'),
                      selected: false,
                      icon: AsodyaIcons.logout,
                      onTap: onLogOut,
                    ),
                  ],
                ],
              ),
            ),
            Divider(height: 1, color: p.border),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  AsodyaLanguageSelector.segmented(
                    activeLanguageCode: _selectorLanguageCode(lang.code),
                    tooltip: context.tr('switch_language'),
                    onSelected: (code) => _selectLanguage(context, lang, code),
                  ),
                  const SizedBox(height: 10),
                  track(
                    'shell.theme.toggle',
                    AsodyaThemeToggle.drawerRow(
                      tooltip: context.tr(
                        theme.isDark ? 'switch_to_light' : 'switch_to_dark',
                      ),
                      onPressed: theme.toggle,
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    ),
  ),
);
  }
}

class _LanguageSwitch extends StatelessWidget {
  final String code;
  final ValueChanged<String> onChanged;

  const _LanguageSwitch({required this.code, required this.onChanged});

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    Widget option(String value, String label, String trackId) {
      final selected = code == value;
      return track(
        trackId,
        InkWell(
          key: Key('lang_$value'),
          borderRadius: AsodyaRadius.tagBorder,
          onTap: () => onChanged(value),
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 150),
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
            decoration: BoxDecoration(
              color: selected ? p.textPrimary : Colors.transparent,
              borderRadius: AsodyaRadius.tagBorder,
            ),
            child: Text(
              label,
              style: TextStyle(
                fontSize: 12,
                fontWeight: FontWeight.w600,
                color: selected ? p.canvas : p.textMuted,
              ),
            ),
          ),
        ),
      );
    }

    return Tooltip(
      message: context.tr('switch_language'),
      child: Container(
        padding: const EdgeInsets.all(2),
        decoration: BoxDecoration(
          border: Border.all(color: p.border),
          borderRadius: AsodyaRadius.controlBorder,
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            option('en', 'EN', 'shell.language.english'),
            option('pt-BR', 'PT', 'shell.language.portuguese'),
            option('th', 'TH', 'shell.language.thai'),
          ],
        ),
      ),
    );
  }
}
