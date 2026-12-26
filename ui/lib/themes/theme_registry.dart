import 'package:asodya_ui/asodya_ui.dart';
import 'package:flutter/material.dart';
import '../models/catalog.dart';
import 'catalog_brands.dart';
import 'report_palette.dart';
import 'reports_theme.dart';

/// Resolves the theme of a project from the catalog API tokens, merged with Asodya v3
/// theme extensions (`asodya_ui`). Screens outside a project, and projects without tokens
/// for the mode, use the Asodya v3 Reports theme.
class ThemeRegistry {
  static final Map<String, ReportPalette> _built = {};

  static ReportPalette palette(String? project, Brightness brightness) {
    final mode = brightness == Brightness.dark ? 'dark' : 'light';
    final tokens = CatalogBrands.instance.project(project)?.theme[mode];
    if (tokens != null) {
      final key = '$project:$mode:${tokens.hashCode}:${tokens.toString()}';
      final built = _built[key] ??=
          ReportPalette.fromTokens(tokens) ?? ReportsTheme.palette(brightness);
      return built;
    }
    return ReportsTheme.palette(brightness);
  }

  static ThemeData theme(String? project, Brightness brightness) {
    final p = palette(project, brightness);
    final base = p.toTheme(brightness);
    final isDark = brightness == Brightness.dark;
    final motion = const AsodyaMotionTheme.standard();
    final ext = isDark
        ? AsodyaThemeExtension.dark(motion: motion)
        : AsodyaThemeExtension.light(motion: motion);
    final tokens = ext.colors;

    final controlShape = RoundedRectangleBorder(
      borderRadius: AsodyaRadius.controlBorder,
    );
    final cardShape = RoundedRectangleBorder(
      borderRadius: AsodyaRadius.cardBorder,
      side: BorderSide(color: p.border),
    );
    final modalShape = RoundedRectangleBorder(
      borderRadius: AsodyaRadius.modalBorder,
      side: BorderSide(color: p.border),
    );

    return base.copyWith(
      focusColor: tokens.focusRing.withValues(alpha: 0.16),
      hoverColor: p.surfaceAlt.withValues(alpha: 0.7),
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(shape: controlShape),
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(
        style: OutlinedButton.styleFrom(
          shape: controlShape,
          foregroundColor: p.textPrimary,
          side: BorderSide(color: p.border),
        ),
      ),
      textButtonTheme: TextButtonThemeData(
        style: TextButton.styleFrom(
          shape: controlShape,
          foregroundColor: p.textPrimary,
        ),
      ),
      elevatedButtonTheme: ElevatedButtonThemeData(
        style: ElevatedButton.styleFrom(shape: controlShape),
      ),
      iconButtonTheme: IconButtonThemeData(
        style: IconButton.styleFrom(shape: controlShape),
      ),
      menuTheme: MenuThemeData(
        style: MenuStyle(
          backgroundColor: WidgetStatePropertyAll(p.surface),
          surfaceTintColor: const WidgetStatePropertyAll(Colors.transparent),
          shape: WidgetStatePropertyAll(cardShape),
        ),
      ),
      popupMenuTheme: PopupMenuThemeData(
        shape: cardShape,
        color: p.surface,
        surfaceTintColor: Colors.transparent,
      ),
      dialogTheme: DialogThemeData(
        shape: modalShape,
        backgroundColor: p.surface,
        surfaceTintColor: Colors.transparent,
      ),
      chipTheme: ChipThemeData(shape: controlShape),
      cardTheme: CardThemeData(
        shape: cardShape,
        elevation: 0,
        color: p.surface,
        surfaceTintColor: Colors.transparent,
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: p.surface,
        border: OutlineInputBorder(
          borderRadius: AsodyaRadius.controlBorder,
          borderSide: BorderSide(color: p.border),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: AsodyaRadius.controlBorder,
          borderSide: BorderSide(color: p.border),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: AsodyaRadius.controlBorder,
          borderSide: BorderSide(color: tokens.focusRing, width: 2),
        ),
      ),
      snackBarTheme: SnackBarThemeData(
        shape: cardShape,
        behavior: SnackBarBehavior.floating,
      ),
      tooltipTheme: TooltipThemeData(
        decoration: BoxDecoration(
          color: p.textPrimary,
          borderRadius: AsodyaRadius.tagBorder,
        ),
        textStyle: TextStyle(
          fontFamily: ReportPalette.font,
          fontFamilyFallback: ReportPalette.fontFallback,
          color: p.canvas,
          fontSize: 12,
        ),
      ),
      extensions: <ThemeExtension<dynamic>>[
        p,
        ext,
        motion,
        const AsodyaCyber3dTheme(),
      ],
    );
  }

  /// Brand color of a project (marks and accent stripes, never text on its own):
  /// uses the first chart color of the project's API theme when present, or cycles
  /// strictly across the three locked Asodya v3 brand hues (Purple, Green, Cyan;
  /// zero Orange).
  static Color brandColor(String slug, Brightness brightness) {
    final mode = brightness == Brightness.dark ? 'dark' : 'light';
    if (CatalogBrands.instance.project(slug)?.theme[mode] != null) {
      return palette(slug, brightness).seriesAt(0);
    }
    final tokens = brightness == Brightness.dark
        ? AsodyaColors.darkTokens
        : AsodyaColors.lightTokens;
    final lockedHues = <Color>[
      tokens.brandPurple,
      tokens.brandGreen,
      tokens.brandCyan,
    ];
    return lockedHues[CatalogBrands.instance.position(slug) % lockedHues.length];
  }

  /// Logo or icon of a project for the mode: the `_dark` role first in dark mode.
  static AssetRef? asset(String? project, String role, Brightness brightness) {
    final assets = CatalogBrands.instance.project(project)?.assets ?? const {};
    return (brightness == Brightness.dark ? assets['${role}_dark'] : null) ??
        assets[role];
  }

  /// Square mark: the icon, else the logo.
  static AssetRef? mark(String? project, Brightness brightness) =>
      asset(project, 'icon', brightness) ?? asset(project, 'logo', brightness);

  /// Project name from the catalog (the slug until the catalog answers).
  static String brandTitle(String? project) =>
      CatalogBrands.instance.project(project)?.name ?? project ?? 'Reports';

  // -- Compatibility API --------------------------------------------------------------
  static ThemeData getTheme(String? project, {bool isDark = true}) =>
      theme(project, isDark ? Brightness.dark : Brightness.light);

  static Color getPrimaryAccent(String? project, {bool isDark = true}) =>
      palette(project, isDark ? Brightness.dark : Brightness.light).accent;

  static String getBrandTitle(String? project) => brandTitle(project);

  static String getBrandSubtitle(String? project) => '';

  static IconData getBrandIcon(String? project) => Icons.insights_rounded;
}
