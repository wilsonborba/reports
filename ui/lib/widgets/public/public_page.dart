import 'package:asodya_ui/asodya_ui.dart';
import 'package:reports_ui/core/tracking_manifest.dart';
import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import '../../core/build_info.dart';
import '../../core/config.dart';
import '../../l10n/strings.dart';
import '../../models/catalog.dart';
import '../../models/site.dart';
import '../../routes.dart';
import '../../services/catalog_service.dart';
import '../../themes/report_palette.dart';
import '../brand/asodya_brand.dart';
import '../shell/top_bar.dart';
import 'public_layout.dart';

/// Topics of the Science pages: route id and title key, in menu order.
const List<(String id, String titleKey)> scienceTopics = [
  ('data-engineering', 'pub_topic_de'),
  ('data-science', 'pub_topic_ds'),
  ('machine-learning', 'pub_topic_ml'),
  ('deep-learning', 'pub_topic_dl'),
  ('statistics', 'pub_topic_st'),
];

/// Data of the public pages from the API: the projects of the catalog and the company block.
class PublicData {
  final List<ProjectSummary> projects;
  final SiteInfo site;

  /// True when the project catalog could not be loaded.
  final bool projectsFailed;

  const PublicData({
    this.projects = const [],
    this.site = SiteInfo.asodya,
    this.projectsFailed = false,
  });
}

/// Secondary sub-navigation strip under the canonical Top Bar so visitors can jump
/// directly between Overview, Projects, Reports hub, Science math pages, and Architecture
/// while keeping the primary Top Bar strictly canonical (`Overview | About | Contact`).
class PublicSubNav extends StatelessWidget {
  const PublicSubNav({super.key});

  bool _matches(PublicTab tab, String path) {
    if (tab.route == AppRoutes.home) {
      return path == AppRoutes.home || path == '${AppRoutes.home}/';
    }
    return path.startsWith(tab.route);
  }

  @override
  Widget build(BuildContext context) {
    final router = GoRouter.maybeOf(context);
    if (router == null) return const SizedBox.shrink();
    return ListenableBuilder(
      listenable: router.routerDelegate,
      builder: (context, _) {
        final path = router.state.uri.path;
        final p = context.palette;
        return Container(
          key: const Key('public_sub_nav'),
          decoration: BoxDecoration(
            color: p.surface,
            border: Border(bottom: BorderSide(color: p.border)),
          ),
          padding: EdgeInsets.symmetric(
            horizontal: PublicLayout.gutter(context),
          ),
          child: Align(
            alignment: Alignment.topCenter,
            child: ConstrainedBox(
              constraints: const BoxConstraints(
                maxWidth: PublicLayout.maxContent,
              ),
              child: SizedBox(
                width: double.infinity,
                child: SingleChildScrollView(
                  scrollDirection: Axis.horizontal,
                  child: Row(
                    children: [
                      for (final tab in TopBar.drawerSubTabs)
                        _SubNavTab(
                          tab: tab,
                          selected: _matches(tab, path),
                        ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

class _SubNavTab extends StatelessWidget {
  final PublicTab tab;
  final bool selected;

  const _SubNavTab({required this.tab, required this.selected});

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    return Semantics(
      selected: selected,
      link: true,
      child: InkWell(
        key: Key('sub_tab_${tab.id}'),
        onTap: () => context.go(tab.route),
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 150),
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 11),
          decoration: BoxDecoration(
            border: Border(
              bottom: BorderSide(
                color: selected ? p.accent : Colors.transparent,
                width: 3,
              ),
            ),
          ),
          child: Text(
            context.tr(tab.labelKey),
            style: TextStyle(
              fontSize: 13.5,
              fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
              color: selected ? p.textPrimary : p.textMuted,
            ),
          ),
        ),
      ),
    );
  }
}

/// Frame of a public page: loads the projects once per language, then shows the
/// Overview sub-navigation strip, page sections, and canonical footer.
class PublicPage extends StatefulWidget {
  final List<Widget> Function(BuildContext context, PublicData data) sections;

  const PublicPage({super.key, required this.sections});

  @override
  State<PublicPage> createState() => _PublicPageState();
}

class _PublicPageState extends State<PublicPage> {
  Future<PublicData>? _future;
  String? _lang;

  void _load(String lang) {
    if (lang == _lang) return;
    _lang = lang;
    final service = CatalogService.instance;
    _future = service
        .projects(lang: lang)
        .then((p) => PublicData(projects: p.items))
        .catchError((Object _) => const PublicData(projectsFailed: true));
  }

  @override
  Widget build(BuildContext context) {
    _load(context.langCode);
    return FutureBuilder<PublicData>(
      future: _future,
      builder: (context, snap) {
        if (!snap.hasData) {
          return const Center(child: CircularProgressIndicator());
        }
        final data = snap.data!;
        return SingleChildScrollView(
          key: const Key('public_scroll'),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const PublicSubNav(),
              ...widget.sections(context, data),
              PublicFooter(data: data),
            ],
          ),
        );
      },
    );
  }
}

/// Canonical Asodya v3 public footer with locked Reports brand, project/science/developer
/// links, central legal and support links (`Privacy`, `Terms`, `Consent`, `Support`,
/// `About`), and Rule 29 single-line version stamp (`v{version} · YYYY-MM-DD HH:mm:ss ICT`).
class PublicFooter extends StatelessWidget {
  final PublicData data;

  /// Optional explicit stamp override for tests; defaults to Rule 29 [buildLabel].
  final String? stamp;

  const PublicFooter({super.key, required this.data, this.stamp});

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    final site = data.site;
    final company = site.companyName ?? context.tr('pub_company_fallback');
    final resolvedStamp = stamp ?? buildLabel;
    final deployedAt = stamp == null ? buildDeployedAt : null;

    Widget column(String key, String title, List<Widget> links) => Column(
      key: Key('footer_$key'),
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          title,
          style: TextStyle(
            fontSize: 14,
            fontWeight: FontWeight.w600,
            color: p.textPrimary,
          ),
        ),
        const SizedBox(height: 16),
        ...links,
      ],
    );

    final columns = [
      column('company', context.tr('pub_footer_company'), [
        _FooterLink(
          context.tr('pub_nav_overview'),
          () => context.go(AppRoutes.home),
        ),
        _FooterLink(
          context.tr('pub_nav_reports'),
          () => context.go(AppRoutes.menu),
        ),
        _FooterLink(
          context.tr('pub_footer_about'),
          () => openPublicLink(ReportsConfig.aboutUrl),
          linkKey: const Key('footer_link_about'),
          external: true,
        ),
        _FooterLink(
          context.tr('pub_footer_support'),
          () => openPublicLink(ReportsConfig.supportAppUrl),
          linkKey: const Key('footer_link_support'),
          external: true,
        ),
      ]),
      column('projects', context.tr('pub_nav_projects'), [
        for (final pr in data.projects)
          _FooterLink(
            pr.name,
            pr.websiteUrl == null
                ? () => context.go(AppRoutes.homeProjects)
                : () => openPublicLink(pr.websiteUrl!),
            external: pr.websiteUrl != null,
          ),
        _FooterLink(
          context.tr('pub_footer_all_projects'),
          () => context.go(AppRoutes.homeProjects),
        ),
      ]),
      column('science', context.tr('pub_nav_science'), [
        for (final (id, titleKey) in scienceTopics)
          _FooterLink(
            context.tr(titleKey),
            () => context.go(AppRoutes.scienceTopic(id)),
          ),
      ]),
      column('developers', context.tr('pub_footer_developers'), [
        _FooterLink(
          context.tr('pub_nav_architecture'),
          () => context.go(AppRoutes.homeArchitecture),
        ),
        _FooterLink(
          context.tr('pub_api_openapi'),
          () => openPublicLink(engineUrl(openApiPath)),
          external: true,
        ),
      ]),
      column('legal', context.tr('pub_footer_legal'), [
        _FooterLink(
          context.tr('pub_footer_privacy'),
          () => openPublicLink(ReportsConfig.privacyUrl),
          linkKey: const Key('footer_link_privacy'),
          external: true,
        ),
        _FooterLink(
          context.tr('pub_footer_terms'),
          () => openPublicLink(ReportsConfig.termsUrl),
          linkKey: const Key('footer_link_terms'),
          external: true,
        ),
        _FooterLink(
          context.tr('pub_footer_consent'),
          () => openPublicLink(ReportsConfig.consentUrl),
          linkKey: const Key('footer_link_consent'),
          external: true,
        ),
        for (final s in site.social)
          _FooterLink(
            socialName(s.network),
            () => openPublicLink(s.url),
            external: true,
          ),
      ]),
    ];

    final width = PublicLayout.width(context);
    final cols = width < PublicLayout.md
        ? 1
        : (width < PublicLayout.lg ? 2 : columns.length);

    return Container(
      key: const Key('public_footer'),
      decoration: BoxDecoration(
        color: p.surface,
        border: Border(top: BorderSide(color: p.border)),
      ),
      padding: EdgeInsets.symmetric(
        horizontal: PublicLayout.gutter(context),
        vertical: 48,
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: PublicLayout.maxContent),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const AsodyaBrand(logoSize: 32),
              const SizedBox(height: 32),
              LayoutBuilder(
                builder: (context, c) {
                  final w = (c.maxWidth - (cols - 1) * 24) / cols;
                  return Wrap(
                    spacing: 24,
                    runSpacing: 32,
                    children: [
                      for (final col in columns) SizedBox(width: w, child: col),
                    ],
                  );
                },
              ),
              const SizedBox(height: 40),
              Divider(height: 1, color: p.border),
              const SizedBox(height: 20),
              Wrap(
                spacing: 20,
                runSpacing: 8,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  Text(
                    '\u00A9 ${DateTime.now().year} $company',
                    style: TextStyle(fontSize: 12.5, color: p.textMuted),
                  ),
                  if (site.companyTagline != null)
                    Text(
                      site.companyTagline!,
                      style: TextStyle(fontSize: 12.5, color: p.textMuted),
                    ),
                  if (deployedAt != null)
                    AsodyaVersionLabel(
                      key: const Key('public_deploy_stamp'),
                      version: ReportsConfig.appVersion,
                      deployedAt: deployedAt,
                      style: AsodyaTypography.monoStyle(
                        fontSize: 12,
                        color: p.textMuted,
                      ),
                    )
                  else if (resolvedStamp.isNotEmpty)
                    Text(
                      resolvedStamp,
                      key: const Key('public_deploy_stamp'),
                      maxLines: 1,
                      softWrap: false,
                      overflow: TextOverflow.ellipsis,
                      style: AsodyaTypography.monoStyle(
                        fontSize: 12,
                        color: p.textMuted,
                      ),
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Display name of a social network.
String socialName(String network) => switch (network) {
  'facebook' => 'Facebook',
  'linkedin' => 'LinkedIn',
  'youtube' => 'YouTube',
  'line' => 'LINE',
  'discord' => 'Discord',
  'slack' => 'Slack',
  'telegram' => 'Telegram',
  'x' => 'X',
  'instagram' => 'Instagram',
  'github' => 'GitHub',
  _ => network,
};

class _FooterLink extends StatelessWidget {
  final String label;
  final VoidCallback onTap;
  final bool external;
  final Key? linkKey;

  const _FooterLink(
    this.label,
    this.onTap, {
    this.external = false,
    this.linkKey,
  });

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    return Semantics(
      link: true,
      child: track(
        'public.footer.open',
        InkWell(
          key: linkKey,
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 6),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Flexible(
                  child: Text(
                    label,
                    style: TextStyle(fontSize: 14, color: p.textMuted),
                  ),
                ),
                if (external) ...[
                  const SizedBox(width: 6),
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
      ),
    );
  }
}
