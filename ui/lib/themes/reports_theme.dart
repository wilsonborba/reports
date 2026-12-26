import 'package:asodya_ui/asodya_ui.dart';
import 'package:flutter/material.dart';
import 'report_palette.dart';

/// Reports fallback theme aligned with Asodya v3 tokens (`asodya_ui`): Obsidian and
/// Ceramic White neutral surfaces with Electric Purple, Fluorescent Green (Forest Emerald
/// in Light Mode), and Cyber Cyan brand accents. Orange is strictly confined to the
/// semantic warning status color and is never used as a brand color.
class ReportsTheme {
  static const neonPurple = AsodyaColors.brandPurpleDark;
  static const neonLime = AsodyaColors.brandGreenDark;
  static const neonCyan = AsodyaColors.brandCyanDark;

  static ReportPalette palette(Brightness b) {
    if (b == Brightness.dark) {
      final tokens = AsodyaColors.darkTokens;
      return ReportPalette(
        canvas: tokens.canvas,
        surface: tokens.surfaceL1,
        surfaceAlt: tokens.surfaceL2,
        border: tokens.border,
        textPrimary: tokens.inkPrimary,
        textMuted: tokens.inkMuted,
        accent: tokens.brandGreen,
        onAccent: tokens.onBrandGreen,
        highlight: tokens.brandPurpleHover,
        positive: tokens.semantic.success.accent,
        warning: tokens.semantic.warning.accent,
        negative: tokens.semantic.danger.accent,
        info: tokens.semantic.info.accent,
        caution: tokens.semantic.caution.accent,
        // Varied, colorblind-safe chart series with zero orange brand hue:
        // cyan, violet, teal, coral, forest green, magenta, sky, gold.
        series: const [
          AsodyaColors.brandCyanDark,
          AsodyaColors.brandPurpleDarkHover,
          Color(0xFF199E70),
          Color(0xFFE66767),
          Color(0xFF3F9E1E),
          Color(0xFFD55181),
          Color(0xFF38BDF8),
          Color(0xFFFACC15),
        ],
        other: const Color(0xFF6F6F6F),
      );
    }

    final tokens = AsodyaColors.lightTokens;
    return ReportPalette(
      canvas: tokens.canvas,
      surface: tokens.surfaceL1,
      surfaceAlt: tokens.surfaceL2,
      border: tokens.border,
      textPrimary: tokens.inkPrimary,
      textMuted: tokens.inkMuted,
      accent: tokens.brandPurple,
      onAccent: tokens.onBrandPurple,
      highlight: tokens.brandGreen,
      positive: tokens.semantic.success.accent,
      warning: tokens.semantic.warning.accent,
      negative: tokens.semantic.danger.accent,
      info: tokens.semantic.info.accent,
      caution: tokens.semantic.caution.accent,
      // Varied, colorblind-safe chart series with zero orange brand hue:
      // cyan, forest green, teal, rose, indigo, crimson, sea green, ochre.
      series: const [
        AsodyaColors.brandCyanLight,
        AsodyaColors.brandGreenLight,
        Color(0xFF0F9FA8),
        Color(0xFFD9468F),
        Color(0xFF4F46E5),
        Color(0xFFDC2626),
        Color(0xFF1BAF7A),
        Color(0xFFA16207),
      ],
      other: const Color(0xFFA8A8A8),
    );
  }
}
