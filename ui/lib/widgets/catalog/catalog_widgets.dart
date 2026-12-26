import 'dart:math' as math;
import 'package:asodya_ui/asodya_ui.dart';
import 'package:reports_ui/core/tracking_manifest.dart';
import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';
import '../../l10n/strings.dart';
import '../../models/catalog.dart';
import '../../services/api_client.dart';
import '../../services/auth_service.dart';
import '../../themes/report_palette.dart';

enum CatalogViewMode { grid, list }

/// Data provenance tier badge aligned with Asodya v3 semantic tones (`real` = success,
/// `hybrid` = info, `sample` = warning). Preserves 100% of data provenance semantics.
class DataTierBadge extends StatelessWidget {
  final String tier;
  const DataTierBadge({super.key, required this.tier});

  @override
  Widget build(BuildContext context) {
    final normalized = tier.toLowerCase();
    final key = normalized == 'real'
        ? 'data_tier_real'
        : normalized == 'hybrid'
        ? 'data_tier_hybrid'
        : 'data_tier_sample';
    final tone = normalized == 'real'
        ? AsodyaBadgeTone.success
        : normalized == 'hybrid'
        ? AsodyaBadgeTone.info
        : AsodyaBadgeTone.warning;
    return AsodyaBadge(
      key: Key('data_tier_$normalized'),
      label: context.tr(key),
      tone: tone,
      showDot: true,
    );
  }
}

/// Data tier filter (inline dropdown): the label "Data" on the left, then the
/// current value and a Spectrum 2 chevron, 40 px high like the search field next to it.
class TierFilter extends StatelessWidget {
  final List<String> tiers;
  final String? selected;
  final ValueChanged<String?> onChanged;

  const TierFilter({
    super.key,
    required this.tiers,
    required this.selected,
    required this.onChanged,
  });

  static const all = ['real', 'hybrid', 'sample'];

  static const double height = 40;

  String _label(BuildContext context, String? tier) =>
      tier == null ? context.tr('tier_all') : context.tr('data_tier_$tier');

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    return Semantics(
      container: true,
      label: context.tr('tier_filter'),
      child: track(
        'catalog.tier.open',
        PopupMenuButton<String>(
          key: const Key('tier_filter_button'),
          tooltip: context.tr('tier_filter'),
          position: PopupMenuPosition.under,
          onSelected: (v) {
            trackInput(context, 'catalog.tier.open', v);
            onChanged(v == 'all' ? null : v);
          },
          itemBuilder: (context) => [
            for (final t in [null, ...tiers])
              CheckedPopupMenuItem<String>(
                key: Key('tier_filter_${t ?? 'all'}'),
                value: t ?? 'all',
                checked: t == selected,
                child: track('catalog.tier.option', Text(_label(context, t))),
              ),
          ],
          child: Container(
            height: height,
            padding: const EdgeInsets.symmetric(horizontal: 12),
            decoration: BoxDecoration(
              color: p.surface,
              border: Border.all(color: selected == null ? p.border : p.accent),
              borderRadius: AsodyaRadius.controlBorder,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(
                  context.tr('tier_filter'),
                  style: TextStyle(fontSize: 13, color: p.textMuted),
                ),
                const SizedBox(width: 8),
                Text(
                  _label(context, selected),
                  style: TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                    color: p.textPrimary,
                  ),
                ),
                const SizedBox(width: 6),
                AsodyaIcon(
                  AsodyaIcons.chevronDown,
                  size: 16,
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

/// Read-only access badge: "Members" for charts that any signed-in account opens,
/// "Admin" for charts of the project admin or a grant. Public items have none.
class AccessTag extends StatelessWidget {
  /// Effective visibility from the engine: signed_in or restricted.
  final String visibility;

  /// Number shown before the label ("3 member charts"); null shows the label alone.
  final int? count;

  const AccessTag({super.key, required this.visibility, this.count});

  @override
  Widget build(BuildContext context) {
    if (visibility != 'signed_in' && visibility != 'restricted') {
      return const SizedBox.shrink();
    }
    final admin = visibility == 'restricted';
    final text = count == null
        ? context.tr(admin ? 'access_tag_admin' : 'access_tag_members')
        : context.tr(
            admin ? 'access_tag_admin_count' : 'access_tag_members_count',
            {'n': count!},
          );
    return Tooltip(
      message: context.tr(
        admin ? 'access_tag_admin_hint' : 'access_tag_members_hint',
      ),
      child: AsodyaBadge(
        key: Key('access_tag_$visibility'),
        label: text,
        tone: admin ? AsodyaBadgeTone.caution : AsodyaBadgeTone.info,
        leading: AsodyaIcon(
          admin ? AsodyaIcons.shield : AsodyaIcons.users,
          size: 13,
        ),
      ),
    );
  }
}

/// Grid or list view choice, shared by the catalog pages and kept in the browser.
class CatalogViewModeStore {
  static const _key = 'catalog_view_mode';

  static Future<CatalogViewMode> load() async {
    try {
      final prefs = await SharedPreferences.getInstance();
      return prefs.getString(_key) == 'list'
          ? CatalogViewMode.list
          : CatalogViewMode.grid;
    } catch (_) {
      return CatalogViewMode.grid;
    }
  }

  static Future<void> save(CatalogViewMode mode) async {
    try {
      final prefs = await SharedPreferences.getInstance();
      await prefs.setString(_key, mode.name);
    } catch (_) {}
  }
}

class ViewModeSwitch extends StatelessWidget {
  final CatalogViewMode mode;
  final ValueChanged<CatalogViewMode> onChanged;

  const ViewModeSwitch({
    super.key,
    required this.mode,
    required this.onChanged,
  });

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    Widget button(CatalogViewMode m, AsodyaIconData icon, String tooltip) {
      final selected = m == mode;
      return Tooltip(
        message: tooltip,
        child: track(
          'catalog.view.select',
          InkWell(
            key: Key('view_${m.name}'),
            borderRadius: AsodyaRadius.tagBorder,
            onTap: () => onChanged(m),
            child: Container(
              padding: const EdgeInsets.all(6),
              decoration: BoxDecoration(
                color: selected ? p.textPrimary : Colors.transparent,
                borderRadius: AsodyaRadius.tagBorder,
              ),
              child: AsodyaIcon(
                icon,
                size: 17,
                color: selected ? p.canvas : p.textMuted,
              ),
            ),
          ),
        ),
      );
    }

    return Container(
      padding: const EdgeInsets.all(2),
      decoration: BoxDecoration(
        color: p.surface,
        border: Border.all(color: p.border),
        borderRadius: AsodyaRadius.controlBorder,
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          button(
            CatalogViewMode.grid,
            AsodyaIcons.grid,
            context.tr('grid_view'),
          ),
          button(
            CatalogViewMode.list,
            AsodyaIcons.list,
            context.tr('list_view'),
          ),
        ],
      ),
    );
  }
}

/// Page controls under a catalog list.
class Pager extends StatelessWidget {
  final int page;
  final int pages;
  final ValueChanged<int> onPage;

  const Pager({
    super.key,
    required this.page,
    required this.pages,
    required this.onPage,
  });

  @override
  Widget build(BuildContext context) {
    if (pages <= 1) return const SizedBox.shrink();
    final p = context.palette;
    return Row(
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        track(
          'catalog.pagination.previous',
          IconButton(
            key: const Key('page_previous'),
            tooltip: context.tr('previous_page'),
            onPressed: page > 1 ? () => onPage(page - 1) : null,
            icon: AsodyaIcon(
              AsodyaIcons.chevronLeft,
              size: 18,
              color: page > 1 ? p.textPrimary : p.textMuted.withValues(alpha: 0.4),
            ),
          ),
        ),
        Text(
          context.tr('page_of', {'page': page, 'pages': pages}),
          style: TextStyle(color: p.textMuted, fontSize: 13),
        ),
        track(
          'catalog.pagination.next',
          IconButton(
            key: const Key('page_next'),
            tooltip: context.tr('next_page'),
            onPressed: page < pages ? () => onPage(page + 1) : null,
            icon: AsodyaIcon(
              AsodyaIcons.chevronRight,
              size: 18,
              color: page < pages ? p.textPrimary : p.textMuted.withValues(alpha: 0.4),
            ),
          ),
        ),
      ],
    );
  }
}

/// Lays out cards in a responsive no-stretch desktop grid or bounded list (`AS3.RULE.01`).
class CatalogLayout extends StatelessWidget {
  final CatalogViewMode mode;
  final List<Widget> Function(bool compact) cards;

  const CatalogLayout({super.key, required this.mode, required this.cards});

  /// Computes a bounded card width that never over-stretches past
  /// [AsodyaSpacing.cardDefaultMaxWidth] (`560px`) on tablet or desktop screens.
  static double cardWidthFor(double availableWidth) {
    final columns = (availableWidth / 340).floor().clamp(1, 6);
    final raw = (availableWidth - (columns - 1) * 16) / columns;
    if (availableWidth >= AsodyaSpacing.tabletMinWidth) {
      return math.min(raw, AsodyaSpacing.cardDefaultMaxWidth);
    }
    return raw;
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, c) {
        if (mode == CatalogViewMode.list) {
          return Align(
            alignment: Alignment.topLeft,
            child: ConstrainedBox(
              constraints: const BoxConstraints(
                maxWidth: AsodyaSpacing.contentMaxWidth,
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (final card in cards(true))
                    Padding(
                      padding: const EdgeInsets.only(bottom: 10),
                      child: card,
                    ),
                ],
              ),
            ),
          );
        }
        final width = cardWidthFor(c.maxWidth);
        return Align(
          alignment: Alignment.topLeft,
          child: Wrap(
            spacing: 16,
            runSpacing: 16,
            children: [
              for (final card in cards(false))
                SizedBox(width: width, child: card),
            ],
          ),
        );
      },
    );
  }
}

class _CardFrame extends StatelessWidget {
  final Key? cardKey;
  final VoidCallback? onTap;
  final Widget child;
  final Color? accentColor;

  const _CardFrame({
    this.cardKey,
    this.onTap,
    required this.child,
    this.accentColor,
  });

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    final radius = accentColor == null
        ? AsodyaRadius.cardBorder
        : AsodyaRadius.forAccentEdge(
            AsodyaAccentEdge.left,
            baseRadius: AsodyaRadius.card,
          );
    return Material(
      color: p.surface,
      borderRadius: radius,
      child: Container(
        decoration: BoxDecoration(
          borderRadius: radius,
          border: Border.all(color: p.border),
        ),
        child: ClipRRect(
          borderRadius: radius,
          child: Stack(
            children: [
              track(
                'catalog.card.open',
                InkWell(
                  key: cardKey,
                  borderRadius: radius,
                  onTap: onTap,
                  child: Padding(
                    padding: EdgeInsets.fromLTRB(
                      accentColor == null ? 16 : 19,
                      16,
                      16,
                      16,
                    ),
                    child: child,
                  ),
                ),
              ),
              if (accentColor != null)
                Positioned(
                  top: 0,
                  bottom: 0,
                  left: 0,
                  width: AsodyaRadius.accentStripeThickness,
                  child: ColoredBox(color: accentColor!),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Chip extends StatelessWidget {
  final AsodyaIconData icon;
  final String label;

  const _Chip(this.icon, this.label);

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
      decoration: BoxDecoration(
        color: p.surfaceAlt,
        borderRadius: AsodyaRadius.tagBorder,
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          AsodyaIcon(icon, size: 12, color: p.textMuted),
          const SizedBox(width: 4),
          Text(label, style: TextStyle(fontSize: 11.5, color: p.textMuted)),
        ],
      ),
    );
  }
}

String _date(String iso) => iso.length >= 10 ? iso.substring(0, 10) : iso;

class ReportCard extends StatelessWidget {
  final ReportSummary report;
  final bool compact;
  final VoidCallback onOpen;

  const ReportCard({
    super.key,
    required this.report,
    required this.compact,
    required this.onOpen,
  });

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    final chips = Wrap(
      spacing: 6,
      runSpacing: 6,
      children: [
        if (report.visibility != 'public')
          AccessTag(visibility: report.visibility)
        else ...[
          if (report.signedInCards > 0)
            AccessTag(visibility: 'signed_in', count: report.signedInCards),
          if (report.restrictedCards > 0)
            AccessTag(visibility: 'restricted', count: report.restrictedCards),
        ],
        if (report.period != null)
          _Chip(
            AsodyaIcons.calendar,
            '${_date(report.period!.start)} \u2192 ${_date(report.period!.end)}',
          ),
        _Chip(
          AsodyaIcons.data,
          context.tr('dataset_count', {'n': report.datasetCount}),
        ),
        DataTierBadge(tier: report.dataTier),
        if (report.updatedAt.isNotEmpty)
          _Chip(
            AsodyaIcons.history,
            '${context.tr('updated')} ${_date(report.updatedAt)}',
          ),
        for (final t in report.tags.take(3)) _Chip(AsodyaIcons.tag, t),
      ],
    );
    final title = Text(
      report.title,
      maxLines: 2,
      overflow: TextOverflow.ellipsis,
      style: TextStyle(
        fontSize: 15.5,
        fontWeight: FontWeight.w700,
        color: p.textPrimary,
      ),
    );
    final desc = Text(
      report.description,
      maxLines: compact ? 2 : 3,
      overflow: TextOverflow.ellipsis,
      style: TextStyle(fontSize: 13, color: p.textMuted, height: 1.45),
    );
    return _CardFrame(
      cardKey: Key('report_card_${report.slug}'),
      accentColor: p.accent,
      onTap: onOpen,
      child: compact
          ? Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                AsodyaIcon(AsodyaIcons.chartBar, size: 20, color: p.textMuted),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      title,
                      const SizedBox(height: 4),
                      desc,
                      const SizedBox(height: 8),
                      chips,
                    ],
                  ),
                ),
                AsodyaIcon(
                  AsodyaIcons.chevronRight,
                  size: 18,
                  color: p.textMuted,
                ),
              ],
            )
          : Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    AsodyaIcon(
                      AsodyaIcons.chartBar,
                      size: 19,
                      color: p.textMuted,
                    ),
                    const Spacer(),
                    Text(
                      context.tr('open'),
                      style: TextStyle(
                        fontSize: 12.5,
                        fontWeight: FontWeight.w600,
                        color: p.textPrimary,
                      ),
                    ),
                    const SizedBox(width: 4),
                    AsodyaIcon(
                      AsodyaIcons.chevronRight,
                      size: 16,
                      color: p.textPrimary,
                    ),
                  ],
                ),
                const SizedBox(height: 10),
                SizedBox(height: 44, child: title),
                const SizedBox(height: 4),
                SizedBox(height: 58, child: desc),
                const SizedBox(height: 10),
                chips,
              ],
            ),
    );
  }
}

/// Cyber 3D empty, offline, and status state component powered by `asodya_ui`
/// [AsodyaEmptyState] (`AS3.3D.FINAL`).
class StateMessage extends StatelessWidget {
  final IconData? icon;
  final AsodyaVisualState? visualState;
  final String title;
  final String? detail;
  final VoidCallback? onRetry;
  final Widget? primaryAction;

  const StateMessage({
    super.key,
    this.icon,
    this.visualState,
    required this.title,
    this.detail,
    this.onRetry,
    this.primaryAction,
  });

  AsodyaVisualState _resolveState() {
    if (visualState != null) return visualState!;
    if (icon == Icons.cloud_off_rounded) return AsodyaVisualState.offline;
    if (icon == Icons.search_off_rounded) return AsodyaVisualState.emptySearch;
    if (icon == Icons.lock_outline_rounded || icon == Icons.login_rounded) {
      return AsodyaVisualState.security;
    }
    if (icon == Icons.inbox_outlined) return AsodyaVisualState.analytics;
    if (icon == Icons.contact_mail_outlined) {
      return AsodyaVisualState.emptyTickets;
    }
    return AsodyaVisualState.emptyProjects;
  }

  @override
  Widget build(BuildContext context) {
    return AsodyaEmptyState(
      state: _resolveState(),
      title: title,
      body: detail,
      primaryAction: primaryAction,
      secondaryAction: onRetry == null
          ? null
          : track(
              'catalog.error.retry',
              OutlinedButton(
                onPressed: onRetry,
                child: Text(context.tr('retry')),
              ),
            ),
    );
  }
}

/// Error state of a call to the engine, by access meaning:
/// 401 asks for a login (a button, never an automatic redirect), 403 says that access is
/// limited (no login loop), 404 is not found, anything else can be retried.
class ApiErrorState extends StatelessWidget {
  final Object? error;
  final VoidCallback? onRetry;

  /// Internal page to come back to after a login.
  final String? returnTo;

  const ApiErrorState({
    super.key,
    required this.error,
    this.onRetry,
    this.returnTo,
  });

  @override
  Widget build(BuildContext context) {
    final e = error;
    if (e is ApiException && e.needsLogin) {
      return StateMessage(
        key: const Key('state_login_needed'),
        visualState: AsodyaVisualState.security,
        title: context.tr('access_login_title'),
        detail: context.tr('access_login_detail'),
        primaryAction: track(
          'catalog.session.login',
          FilledButton(
            key: const Key('state_sign_in'),
            onPressed: () => AuthService.instance.signIn(returnTo: returnTo),
            child: Text(context.tr('sign_in')),
          ),
        ),
      );
    }
    if (e is ApiException && e.accessLimited) {
      return StateMessage(
        key: const Key('state_access_limited'),
        visualState: AsodyaVisualState.security,
        title: context.tr('access_limited_title'),
        detail: context.tr('access_limited_detail'),
      );
    }
    if (e is ApiException && e.status == 404) {
      return StateMessage(
        key: const Key('state_not_found'),
        visualState: AsodyaVisualState.emptySearch,
        title: context.tr('not_found'),
      );
    }
    return StateMessage(
      key: const Key('state_error'),
      visualState: AsodyaVisualState.offline,
      title: context.tr('error_loading'),
      onRetry: onRetry,
    );
  }
}
