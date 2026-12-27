import 'package:asodya_ui/asodya_ui.dart';
import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'package:reports_ui/core/tracking_manifest.dart';
import '../../core/build_info.dart';
import '../../core/config.dart';
import '../../l10n/strings.dart';
import '../../models/catalog.dart';
import '../../routes.dart';
import '../../services/auth_service.dart';
import '../../services/catalog_service.dart';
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

/// Normalizes [code] for [AsodyaLanguageSelector] (`en`, `pt`, `th`).
String selectorLanguageCode(String code) {
  final normalized = code.trim().toLowerCase();
  if (normalized == 'th' || normalized.startsWith('th-')) return 'th';
  if (normalized == 'pt' || normalized.startsWith('pt-')) return 'pt';
  return 'en';
}

/// Applies the chosen language across Reports and records telemetry.
void selectReportsLanguage(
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

/// Canonical Asodya v3 Top Bar enforcing `AS3.CHROME.MATRIX.01`:
/// - Mobile (`< 600px`) & Tablet (`600..1023px`, Option A): `56px` height with
///   STRICTLY 2 elements: Left `[Reports L1 Logo + Reports]`, Right `[Burger 44x44]`.
/// - Desktop (`>= 1024px`) Public pages: `64px` height, zero burger, Left
///   `[Reports L1 Logo + Reports + tabs]`, Right `[Language] -> [Theme] -> [Sign In / Avatar]`.
/// - Desktop (`>= 1024px`) Workspace dashboards: minimal `56px` height with zero
///   Theme, Language, Avatar, Sign In, or Burger clutter.
class TopBar extends StatelessWidget implements PreferredSizeWidget {
  final VoidCallback? onOpenDrawer;

  const TopBar({super.key, this.onOpenDrawer});

  static const double height = AsodyaSpacing.publicDesktopTopBarHeight;
  static const double tabsMinWidth = AsodyaSpacing.desktopMinWidth;

  static double heightFor({
    required bool isDesktop,
    required bool inDashboard,
  }) {
    if (!isDesktop) return AsodyaSpacing.mobileHeaderHeight;
    return inDashboard
        ? AsodyaSpacing.workspaceDesktopTopBarHeight
        : AsodyaSpacing.publicDesktopTopBarHeight;
  }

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

  /// Internal Reports sub-destinations exposed inside the mobile/tablet drawer.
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
    final bool isDesktop = AsodyaSpacing.isDesktop(width);
    final bool inDashboard =
        path.startsWith('${AppRoutes.menu}/') &&
        path != AppRoutes.menu &&
        path != '${AppRoutes.menu}/';
    final bool isPublicPage = !path.startsWith(AppRoutes.menu);
    final double barHeight = heightFor(
      isDesktop: isDesktop,
      inDashboard: inDashboard,
    );

    final brand = Semantics(
      link: true,
      child: InkWell(
        key: const Key('top_bar_home'),
        borderRadius: AsodyaRadius.controlBorder,
        onTap: () => context.go(AppRoutes.home),
        child: const Padding(
          padding: EdgeInsets.symmetric(horizontal: 6, vertical: 6),
          child: AsodyaBrand(logoSize: 28, showName: true),
        ),
      ),
    );

    return Container(
      key: const Key('reports_top_bar'),
      height: barHeight,
      padding: EdgeInsets.symmetric(horizontal: width < 360 ? 12 : 16),
      decoration: BoxDecoration(
        color: p.surface,
        border: Border(bottom: BorderSide(color: p.border)),
      ),
      child: Row(
        children: [
          if (!isDesktop) ...[
            Expanded(
              child: Align(
                alignment: Alignment.centerLeft,
                child: brand,
              ),
            ),
            const SizedBox(width: 8),
            SizedBox(
              width: 44,
              height: 44,
              child: IconButton(
                key: const Key('top_bar_menu'),
                padding: EdgeInsets.zero,
                constraints: const BoxConstraints.tightFor(width: 44, height: 44),
                tooltip: context.tr('pub_nav_open_menu'),
                icon: AsodyaIcon(
                  AsodyaIcons.menu,
                  size: 20,
                  color: p.textPrimary,
                ),
                onPressed: () {
                  if (onOpenDrawer != null) {
                    onOpenDrawer!();
                  } else {
                    Scaffold.maybeOf(context)?.openEndDrawer();
                  }
                },
              ),
            ),
          ] else if (inDashboard) ...[
            brand,
            const Spacer(),
          ] else ...[
            brand,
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
                          _Tab(
                            tab: t,
                            selected: t.matches(path),
                            barHeight: barHeight,
                          ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
            const SizedBox(width: 12),
            _DesktopRightControls(
              path: path,
              showSignInCta: isPublicPage,
            ),
          ],
        ],
      ),
    );
  }
}

/// Left-anchored public top-bar tab with sharp `0px` bottom active indicator (`N06`, `AS3.RULE.02`).
class _Tab extends StatelessWidget {
  final PublicTab tab;
  final bool selected;
  final double barHeight;

  const _Tab({
    required this.tab,
    required this.selected,
    required this.barHeight,
  });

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
          height: barHeight,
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

/// Desktop right-side public top-bar controls (`AS3.CHROME.MATRIX.01`):
/// `[AsodyaLanguageSelector] -> [AsodyaThemeToggle] -> [Sign In or Avatar]`.
class _DesktopRightControls extends StatelessWidget {
  final String path;
  final bool showSignInCta;

  const _DesktopRightControls({
    required this.path,
    required this.showSignInCta,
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
            AsodyaLanguageSelector(
              activeLanguageCode: selectorLanguageCode(lang.code),
              height: 36,
              tooltip: context.tr('switch_language'),
              onSelected: (code) => selectReportsLanguage(context, lang, code),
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
            if (signedIn) ...[
              const SizedBox(width: 8),
              _AvatarAccountMenu(user: session.user!, path: path),
            ] else if (showSignInCta) ...[
              const SizedBox(width: 8),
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
          ],
        );
      },
    );
  }
}

/// User avatar trigger opening Profile, Support, conditional Admin, and Log out.
class _AvatarAccountMenu extends StatelessWidget {
  final SessionUser user;
  final String path;

  const _AvatarAccountMenu({required this.user, required this.path});

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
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
        if (user.isAdmin)
          MenuItemButton(
            key: const Key('top_bar_admin'),
            leadingIcon: AsodyaIcon(
              AsodyaIcons.shield,
              size: 16,
              color: p.textMuted,
            ),
            trailingIcon: AsodyaIcon(
              AsodyaIcons.externalLink,
              size: 13,
              color: p.textMuted,
            ),
            onPressed: () => openPublicLink(AsodyaUrls.adminUri.toString()),
            child: Text(context.tr('nav_admin')),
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

/// Canonical right-side `Scaffold.endDrawer` (`288px` mobile / `300px` tablet Option A)
/// per `AS3.CHROME.MATRIX.01`:
/// 1. Navigation links (plus workspace project/reports when in a project dashboard)
/// 2. Account / Profile block (Profile, Support, conditional Admin, Sign Out, or Sign In)
/// 3. `PREFERENCES`: `AsodyaLanguageSelector.segmented` (`EN|PT|TH`) + `AsodyaThemeToggle.drawerRow`
/// 4. Rule 29 single-line version footer
class ReportsEndDrawer extends StatefulWidget {
  final String path;
  final String? project;
  final String? report;

  const ReportsEndDrawer({
    super.key,
    required this.path,
    this.project,
    this.report,
  });

  @override
  State<ReportsEndDrawer> createState() => _ReportsEndDrawerState();
}

class _ReportsEndDrawerState extends State<ReportsEndDrawer> {
  Future<Paged<ReportSummary>>? _projectReports;
  String? _loadedKey;

  void _ensureProjectReports(String lang) {
    final String? project = widget.project;
    if (project == null) {
      _projectReports = null;
      _loadedKey = null;
      return;
    }
    final key = '$project:$lang';
    if (_loadedKey == key) return;
    _loadedKey = key;
    _projectReports = CatalogService.instance
        .reports(project, lang: lang, pageSize: 4)
        .catchError(
          (_) => const Paged<ReportSummary>(
            items: [],
            page: 1,
            pageSize: 4,
            total: 0,
          ),
        );
  }

  bool _matchesDrawerTab(PublicTab tab) {
    if (tab.route == AppRoutes.home) {
      return widget.path == AppRoutes.home ||
          widget.path == '${AppRoutes.home}/';
    }
    return widget.path.startsWith(tab.route);
  }

  void _navigateInternal(String route) {
    Navigator.of(context).maybePop();
    context.go(route);
  }

  void _openExternal(String url) {
    Navigator.of(context).maybePop();
    openPublicLink(url);
  }

  @override
  Widget build(BuildContext context) {
    _ensureProjectReports(context.langCode);
    final p = context.palette;
    final tokens = AsodyaThemeExtension.of(context).colors;
    final textTheme = Theme.of(context).textTheme;
    final theme = ThemeScope.of(context);
    final lang = LanguageScope.of(context);
    final viewportWidth = MediaQuery.sizeOf(context).width;
    final drawerWidth = AsodyaSpacing.drawerWidthFor(viewportWidth);
    final router = GoRouter.maybeOf(context);
    final deployedAt = buildDeployedAt;

    Widget navRow({
      required String id,
      required String label,
      required bool selected,
      required VoidCallback onTap,
      bool external = false,
      AsodyaIconData? icon,
      Color? color,
    }) {
      return Semantics(
        selected: selected,
        link: true,
        child: InkWell(
          key: Key('nav_menu_$id'),
          onTap: onTap,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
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
                    color: color ?? (selected ? p.textPrimary : p.textMuted),
                  ),
                  const SizedBox(width: 12),
                ],
                Expanded(
                  child: Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: 15,
                      fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                      color: color ?? p.textPrimary,
                    ),
                  ),
                ),
                if (external)
                  AsodyaIcon(
                    AsodyaIcons.externalLink,
                    size: 14,
                    color: p.textMuted,
                  ),
              ],
            ),
          ),
        ),
      );
    }

    return Drawer(
      key: const Key('mobile_drawer_panel'),
      width: drawerWidth,
      backgroundColor: p.surface,
      surfaceTintColor: Colors.transparent,
      shape: const RoundedRectangleBorder(borderRadius: BorderRadius.zero),
      child: SafeArea(
        child: ListenableBuilder(
          listenable: SessionStore.instance,
          builder: (context, _) {
            final session = SessionStore.instance;
            final SessionUser? user =
                session.hasSession ? session.user : null;
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Container(
                  height: AsodyaSpacing.mobileHeaderHeight,
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  decoration: BoxDecoration(
                    border: Border(bottom: BorderSide(color: p.border)),
                  ),
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      const Expanded(
                        child: Align(
                          alignment: Alignment.centerLeft,
                          child: AsodyaBrand(logoSize: 24, showName: true),
                        ),
                      ),
                      const SizedBox(width: 4),
                      SizedBox(
                        width: 44,
                        height: 44,
                        child: IconButton(
                          key: const Key('nav_menu_close'),
                          padding: EdgeInsets.zero,
                          constraints: const BoxConstraints.tightFor(
                            width: 44,
                            height: 44,
                          ),
                          tooltip: context.tr('pub_nav_close_menu'),
                          icon: AsodyaIcon(
                            AsodyaIcons.close,
                            size: 20,
                            color: p.textPrimary,
                          ),
                          onPressed: () => Navigator.of(context).maybePop(),
                        ),
                      ),
                    ],
                  ),
                ),
                Expanded(
                  child: ListView(
                    padding: const EdgeInsets.symmetric(vertical: 8),
                    children: [
                      if (widget.project != null) ...[
                        navRow(
                          id: 'project_overview',
                          label: context.tr('overview'),
                          icon: AsodyaIcons.dashboard,
                          selected: widget.report == null,
                          onTap: () => _navigateInternal(
                            AppRoutes.project(widget.project!),
                          ),
                        ),
                        FutureBuilder<Paged<ReportSummary>>(
                          future: _projectReports,
                          builder: (context, snap) {
                            final reports =
                                snap.data?.items ?? const <ReportSummary>[];
                            return Column(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: [
                                for (final r in reports.take(4))
                                  navRow(
                                    id: 'project_report_${r.slug}',
                                    label: r.title,
                                    icon: AsodyaIcons.chartBar,
                                    selected: r.slug == widget.report,
                                    onTap: () => _navigateInternal(
                                      AppRoutes.report(widget.project!, r.slug),
                                    ),
                                  ),
                              ],
                            );
                          },
                        ),
                        Divider(height: 20, color: p.border),
                      ],
                      for (final t in TopBar.drawerSubTabs)
                        navRow(
                          id: t.id,
                          label: context.tr(t.labelKey),
                          selected:
                              widget.project == null && _matchesDrawerTab(t),
                          onTap: () => _navigateInternal(t.route),
                        ),
                      Divider(height: 20, color: p.border),
                      navRow(
                        id: 'about',
                        label: context.tr('pub_nav_about'),
                        selected: false,
                        external: true,
                        onTap: () => _openExternal(ReportsConfig.aboutUrl),
                      ),
                      navRow(
                        id: 'contact',
                        label: context.tr('pub_nav_contact'),
                        selected: false,
                        external: true,
                        onTap: () => _openExternal(ReportsConfig.supportUrl),
                      ),
                      Divider(height: 20, color: p.border),
                      if (user != null) ...[
                        Padding(
                          key: const Key('drawer_account_header'),
                          padding: const EdgeInsets.fromLTRB(16, 4, 16, 8),
                          child: Row(
                            children: [
                              ReportsUserAvatar(user: user, size: 32),
                              const SizedBox(width: 10),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    Text(
                                      user.name.isEmpty
                                          ? user.userId
                                          : user.name,
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: textTheme.bodyMedium?.copyWith(
                                        color: p.textPrimary,
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                    if (user.email.isNotEmpty)
                                      Text(
                                        user.email,
                                        maxLines: 1,
                                        overflow: TextOverflow.ellipsis,
                                        style: textTheme.bodySmall?.copyWith(
                                          color: p.textMuted,
                                        ),
                                      ),
                                  ],
                                ),
                              ),
                            ],
                          ),
                        ),
                        navRow(
                          id: 'profile',
                          label: context.tr('nav_profile'),
                          selected: false,
                          external: true,
                          icon: AsodyaIcons.userAvatar,
                          onTap: () => _openExternal(ReportsConfig.profileUrl),
                        ),
                        navRow(
                          id: 'support',
                          label: context.tr('nav_support'),
                          selected: false,
                          external: true,
                          icon: AsodyaIcons.support,
                          onTap: () =>
                              _openExternal(ReportsConfig.supportAppUrl),
                        ),
                        if (user.isAdmin)
                          navRow(
                            id: 'admin',
                            label: context.tr('nav_admin'),
                            selected: false,
                            external: true,
                            icon: AsodyaIcons.shield,
                            onTap: () =>
                                _openExternal(AsodyaUrls.adminUri.toString()),
                          ),
                        navRow(
                          id: 'log_out',
                          label: context.tr('auth_log_out'),
                          selected: false,
                          icon: AsodyaIcons.logout,
                          color: tokens.semantic.danger.accent,
                          onTap: () {
                            Navigator.of(context).maybePop();
                            if (router != null) {
                              logOut(router);
                            }
                          },
                        ),
                      ] else
                        Padding(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 16,
                            vertical: 6,
                          ),
                          child: track(
                            'shell.account.signin',
                            AsodyaButton(
                              key: const Key('nav_menu_sign_in'),
                              label: context.tr('sign_in'),
                              variant: AsodyaButtonVariant.primary,
                              expand: true,
                              onPressed: () {
                                Navigator.of(context).maybePop();
                                AuthService.instance.signIn(
                                  returnTo: widget.project != null
                                      ? widget.path
                                      : AppRoutes.menu,
                                );
                              },
                            ),
                          ),
                        ),
                      Divider(height: 20, color: p.border),
                      Padding(
                        padding: const EdgeInsets.fromLTRB(16, 4, 16, 8),
                        child: Text(
                          'PREFERENCES',
                          style: textTheme.labelSmall?.copyWith(
                            color: p.textMuted,
                            fontWeight: FontWeight.w700,
                            letterSpacing: 0.9,
                          ),
                        ),
                      ),
                      Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            AsodyaLanguageSelector.segmented(
                              activeLanguageCode:
                                  selectorLanguageCode(lang.code),
                              tooltip: context.tr('switch_language'),
                              onSelected: (code) =>
                                  selectReportsLanguage(context, lang, code),
                            ),
                            const SizedBox(height: 10),
                            track(
                              'shell.theme.toggle',
                              AsodyaThemeToggle.drawerRow(
                                tooltip: context.tr(
                                  theme.isDark
                                      ? 'switch_to_light'
                                      : 'switch_to_dark',
                                ),
                                onPressed: () {
                                  Navigator.of(context).maybePop();
                                  theme.toggle();
                                },
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
                Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 16,
                    vertical: 12,
                  ),
                  decoration: BoxDecoration(
                    border: Border(top: BorderSide(color: p.border)),
                  ),
                  child: deployedAt != null
                      ? AsodyaVersionLabel(
                          key: const Key('drawer_version_label'),
                          version: ReportsConfig.appVersion,
                          deployedAt: deployedAt,
                          style: AsodyaTypography.monoStyle(
                            fontSize: 11,
                            color: p.textMuted,
                          ),
                        )
                      : Text(
                          'v${ReportsConfig.appVersion}',
                          key: const Key('drawer_version_label'),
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
        ),
      ),
    );
  }
}
