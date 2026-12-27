import 'dart:io';

import 'package:asodya_ui/asodya_ui.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reports_ui/core/build_info.dart';
import 'package:reports_ui/core/config.dart';
import 'package:reports_ui/l10n/strings.dart';
import 'package:reports_ui/main.dart';
import 'package:reports_ui/models/catalog.dart';
import 'package:reports_ui/services/session_store.dart';
import 'package:reports_ui/themes/report_palette.dart';
import 'package:reports_ui/themes/reports_theme.dart';
import 'package:reports_ui/themes/theme_registry.dart';
import 'package:reports_ui/widgets/brand/asodya_brand.dart';
import 'package:reports_ui/widgets/catalog/catalog_widgets.dart';
import 'package:reports_ui/widgets/landing/project_tile.dart';
import 'package:reports_ui/widgets/public/public_blocks.dart';
import 'package:reports_ui/widgets/public/public_layout.dart';
import 'package:reports_ui/widgets/shell/user_avatar.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'support/fake_api.dart';

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
    FakeApi().install();
  });

  tearDown(() => publicLinkLauncher = null);

  group('Asodya v3 theme tokens and zero orange brand color', () {
    test('ThemeRegistry registers AsodyaThemeExtension alongside ReportPalette', () {
      for (final b in Brightness.values) {
        final theme = ThemeRegistry.theme(null, b);
        final ext = theme.extension<AsodyaThemeExtension>();
        expect(ext, isNotNull);
        expect(theme.extension<AsodyaMotionTheme>(), isNotNull);
        expect(theme.extension<AsodyaCyber3dTheme>(), isNotNull);
        expect(theme.extension<ReportPalette>(), isNotNull);

        final palette = ReportsTheme.palette(b);
        final tokens = b == Brightness.dark
            ? AsodyaColors.darkTokens
            : AsodyaColors.lightTokens;
        expect(palette.canvas, tokens.canvas);
        expect(palette.surface, tokens.surfaceL1);
        expect(palette.surfaceAlt, tokens.surfaceL2);
        expect(palette.border, tokens.border);
        expect(palette.textPrimary, tokens.inkPrimary);
        expect(palette.textMuted, tokens.inkMuted);
        expect(palette.warning, tokens.semantic.warning.accent);
      }
    });

    test('default project brand colors use Purple, Green, and Cyan only (zero Orange)', () {
      final forbiddenOrange = <Color>{
        Color(0xFFFF7A00),
        Color(0xFFFF9100),
        Color(0xFFD95926),
        Color(0xFFEB6834),
        Color(0xFFD95B00),
      };
      for (final b in Brightness.values) {
        final palette = ReportsTheme.palette(b);
        for (final color in palette.series) {
          expect(forbiddenOrange.contains(color), isFalse, reason: '$b series contains orange $color');
        }
        for (final slug in ['alpha', 'beta', 'gamma', 'delta', 'epsilon']) {
          final brand = ThemeRegistry.brandColor(slug, b);
          expect(forbiddenOrange.contains(brand), isFalse, reason: '$slug brand color is orange');
        }
      }
    });
  });

  group('Locked Reports icon and clean title', () {
    testWidgets('AsodyaBrand renders locked AsodyaAppId.reports logo and Reports title', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: ThemeRegistry.theme(null, Brightness.dark),
          home: const Scaffold(body: AsodyaBrand()),
        ),
      );
      final logo = tester.widget<AsodyaLogo>(find.byType(AsodyaLogo));
      expect(logo.app, AsodyaAppId.reports);
      expect(logo.resolvedAssetPath, 'lib/presentation/assets/logos/reports.svg');
      expect(find.text('Reports'), findsOneWidget);
      expect(find.textContaining('Asodya'), findsNothing);
    });

    test('locked web launcher icons exist and web metadata has zero em/en dashes', () {
      for (final path in [
        'web/favicon.png',
        'web/icons/Icon-192.png',
        'web/icons/Icon-512.png',
        'web/icons/Icon-maskable-192.png',
        'web/icons/Icon-maskable-512.png',
      ]) {
        expect(File(path).existsSync(), isTrue, reason: path);
        expect(File(path).lengthSync(), greaterThan(500), reason: '$path should be a valid rendered PNG');
      }
      expect(File('web/asodya_logo.png').existsSync(), isFalse);
      final html = File('web/index.html').readAsStringSync();
      final manifest = File('web/manifest.json').readAsStringSync();
      expect(html, contains('href="favicon.png"'));
      expect(html, contains('href="icons/Icon-192.png"'));
      expect(html, isNot(contains('\u2014')));
      expect(html, isNot(contains('\u2013')));
      expect(manifest, isNot(contains('\u2014')));
      expect(manifest, isNot(contains('\u2013')));
    });

    test('web/index.html defines canonical mobile viewport meta tag', () {
      final html = File('web/index.html').readAsStringSync();
      expect(
        html,
        contains(
          '<meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover">',
        ),
      );
    });
  });

  group('Asymmetric 0px accent stripe cards and no-stretch grids', () {
    testWidgets('GuestPrompt enforces sharp 0px left accent edge corners and 560px desktop width', (tester) async {
      tester.view.physicalSize = const Size(1440, 900);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);

      FakeApi().install(withSession: false);
      await tester.pumpWidget(const ReportsApp(initialLocation: '/v1/menu'));
      await tester.pumpAndSettle();

      final promptFinder = find.byKey(const Key('guest_prompt'));
      expect(promptFinder, findsOneWidget);
      final box = tester.widget<Container>(promptFinder);
      final radius = (box.decoration! as BoxDecoration).borderRadius! as BorderRadius;
      expect(AsodyaRadius.hasSharpCornersOnEdge(radius, AsodyaAccentEdge.left), isTrue);
      expect(radius.topRight, const Radius.circular(AsodyaRadius.card));
      expect(tester.getSize(promptFinder).width, AsodyaSpacing.cardDefaultMaxWidth);
    });

    testWidgets('ProjectTile uses calm AsodyaRadius.cardBorder without decorative top stripe', (tester) async {
      final project = ProjectSummary.fromJson(FakeApi.cortexProject());
      await tester.pumpWidget(
        MaterialApp(
          theme: ThemeRegistry.theme(null, Brightness.dark),
          home: Scaffold(
            body: SingleChildScrollView(
              child: ProjectTile(project: project, stats: null, onOpen: () {}),
            ),
          ),
        ),
      );
      final tile = tester.widget<Container>(find.byKey(const Key('project_tile_cortex')));
      final radius = (tile.decoration! as BoxDecoration).borderRadius! as BorderRadius;
      expect(radius, AsodyaRadius.cardBorder);
      expect(AsodyaRadius.hasSharpCornersOnEdge(radius, AsodyaAccentEdge.top), isFalse);
    });

    testWidgets('PublicCard with accentColor enforces sharp 0px top accent edge corners', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: ThemeRegistry.theme(null, Brightness.dark),
          home: const Scaffold(
            body: SizedBox(
              height: 240,
              child: PublicCard(
                title: 'Sample',
                accentColor: AsodyaColors.brandPurpleDark,
              ),
            ),
          ),
        ),
      );
      final card = tester.widget<AnimatedContainer>(find.byType(AnimatedContainer));
      final radius = (card.decoration! as BoxDecoration).borderRadius! as BorderRadius;
      expect(AsodyaRadius.hasSharpCornersOnEdge(radius, AsodyaAccentEdge.top), isTrue);
      expect(radius.bottomRight, const Radius.circular(AsodyaRadius.card));
    });

    test('CatalogLayout and PublicLayout enforce no-stretch desktop proportions', () {
      expect(PublicLayout.maxContent, AsodyaSpacing.contentMaxWidth);
      expect(CatalogLayout.cardWidthFor(650), lessThanOrEqualTo(AsodyaSpacing.cardDefaultMaxWidth));
      expect(CatalogLayout.cardWidthFor(1600), lessThanOrEqualTo(AsodyaSpacing.cardDefaultMaxWidth));
    });
  });

  group('Cyber 3D empty states', () {
    testWidgets('StateMessage renders compact 3D icon below 520px and floating 3D avatar at >=520px', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: ThemeRegistry.theme(null, Brightness.dark),
          home: const Scaffold(
            body: SizedBox(
              width: 360,
              child: StateMessage(
                visualState: AsodyaVisualState.emptyProjects,
                title: 'No projects yet',
              ),
            ),
          ),
        ),
      );
      expect(find.byType(AsodyaEmptyState), findsOneWidget);
      expect(find.byKey(AsodyaEmptyState.compactIconKey), findsOneWidget);

      await tester.pumpWidget(
        MaterialApp(
          theme: ThemeRegistry.theme(null, Brightness.dark),
          home: const Scaffold(
            body: SizedBox(
              width: 720,
              child: StateMessage(
                visualState: AsodyaVisualState.emptyProjects,
                title: 'No projects yet',
              ),
            ),
          ),
        ),
      );
      expect(find.byKey(AsodyaEmptyState.heroAvatarKey), findsOneWidget);
    });
  });

  group('Canonical chrome URLs, shared avatar, and Rule 29 version stamp', () {
    testWidgets('canonical footer links open exact central Privacy, Terms, Consent, Support, and About URLs', (tester) async {
      final launched = <String>[];
      publicLinkLauncher = (url) async => launched.add(url);
      tester.view.physicalSize = const Size(1440, 3200);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);

      await tester.pumpWidget(const ReportsApp(initialLocation: '/v1/home/contact'));
      await tester.pumpAndSettle();

      for (final entry in <(String, String)>[
        ('footer_link_privacy', 'https://asodya.com/privacy-policy'),
        ('footer_link_terms', 'https://asodya.com/terms-of-service'),
        ('footer_link_consent', 'https://asodya.com/consent'),
        ('footer_link_support', 'https://supports.asodya.com?app=reports'),
        ('footer_link_about', 'https://asodya.com/about'),
      ]) {
        await tester.ensureVisible(find.byKey(Key(entry.$1)));
        await tester.tap(find.byKey(Key(entry.$1)));
        await tester.pumpAndSettle();
      }
      expect(launched, [
        'https://asodya.com/privacy-policy',
        'https://asodya.com/terms-of-service',
        'https://asodya.com/consent',
        'https://supports.asodya.com?app=reports',
        'https://asodya.com/about',
      ]);
    });

    testWidgets('sidebar account panel and public top-bar avatar menu open Profile and Support (?app=reports)', (tester) async {
      final launched = <String>[];
      publicLinkLauncher = (url) async => launched.add(url);
      tester.view.physicalSize = const Size(1440, 900);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);

      await tester.pumpWidget(const ReportsApp(initialLocation: '/v1/menu/cortex'));
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('sidebar_account_trigger')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('nav_profile')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('nav_support')));
      await tester.pumpAndSettle();

      await tester.pumpWidget(ReportsApp(key: UniqueKey(), initialLocation: '/v1/home'));
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('top_bar_avatar')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('top_bar_profile')));
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('top_bar_avatar')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('top_bar_support')));
      await tester.pumpAndSettle();

      expect(launched, [
        'https://profile.asodya.com',
        'https://supports.asodya.com?app=reports',
        'https://profile.asodya.com',
        'https://supports.asodya.com?app=reports',
      ]);
    });

    testWidgets('ReportsUserAvatar requests shared /user/avatar/v1/{user_uuid_id}', (tester) async {
      const user = SessionUser(userId: 'uuid-1234', name: 'Wilson');
      expect(
        ReportsConfig.userAvatarUrl('uuid-1234'),
        endsWith('/user/avatar/v1/uuid-1234'),
      );
      await tester.pumpWidget(
        MaterialApp(
          theme: ThemeRegistry.theme(null, Brightness.dark),
          home: const Scaffold(
            body: ReportsUserAvatar(user: user, avatarKey: Key('shared_avatar')),
          ),
        ),
      );
      final image = tester.widget<Image>(find.byType(Image));
      expect((image.image as NetworkImage).url, endsWith('/user/avatar/v1/uuid-1234'));
    });

    test('Rule 29 formatBuildLabel outputs strict single-line v{version} middle-dot ICT format in pure Dart', () {
      final buildInfoSource = File('lib/core/build_info.dart').readAsStringSync();
      expect(buildInfoSource, isNot(contains('package:asodya_ui/')));
      final formatted = formatBuildLabel('3.5.0', '2026-12-27T04:15:09+07:00');
      expect(formatted, 'v3.5.0 \u00B7 2026-12-27 04:15:09 ICT');
      expect(formatted.contains('\n'), isFalse);
      expect(
        RegExp(r'\b(release|version|deploy|deployed|updated|build)\b', caseSensitive: false)
            .hasMatch(formatted),
        isFalse,
      );
      expect(normalizeBuildVersion('v3.5.0'), '3.5.0');
      for (final bad in ['Release 3.5.0', 'Version 3.5.0', 'Deploy 3.5.0', 'Build 3.5.0']) {
        expect(() => normalizeBuildVersion(bad), throwsArgumentError);
      }
    });

    test('Rule 30 zero emoji and zero em/en dashes across UI strings', () {
      final emojiPattern = RegExp(
        r'[\u{1F300}-\u{1FAFF}\u{2600}-\u{27BF}]',
        unicode: true,
      );
      Strings.values.forEach((key, langs) {
        langs.forEach((lang, value) {
          expect(emojiPattern.hasMatch(value), isFalse, reason: '$key:$lang contains emoji');
          expect(value.contains('\u2014'), isFalse, reason: '$key:$lang contains em dash');
          expect(value.contains('\u2013'), isFalse, reason: '$key:$lang contains en dash');
        });
      });
      Strings.portuguese.forEach((key, value) {
        expect(emojiPattern.hasMatch(value), isFalse, reason: '$key:pt-BR contains emoji');
        expect(value.contains('\u2014'), isFalse, reason: '$key:pt-BR contains em dash');
        expect(value.contains('\u2013'), isFalse, reason: '$key:pt-BR contains en dash');
      });
    });
  });

  group('Zero-freedom chrome controls (AS3.CHROME.CONTROLS.01)', () {
    testWidgets('desktop top bar renders separate AsodyaLanguageSelector and AsodyaThemeToggle when signed out and signed in', (tester) async {
      tester.view.physicalSize = const Size(1440, 900);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);

      FakeApi().install(withSession: false);
      await tester.pumpWidget(const ReportsApp(initialLocation: '/v1/home'));
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('top_bar_preferences')), findsNothing);
      expect(find.byKey(AsodyaLanguageSelector.buttonKey), findsOneWidget);
      expect(find.byKey(AsodyaThemeToggle.buttonKey), findsOneWidget);
      expect(find.byKey(const Key('top_bar_sign_in')), findsOneWidget);

      await tester.tap(find.byKey(AsodyaLanguageSelector.buttonKey));
      await tester.pumpAndSettle();
      for (final code in ['en', 'pt', 'th']) {
        expect(find.byKey(AsodyaLanguageSelector.optionKey(code)), findsOneWidget);
      }
      await tester.tap(find.byKey(AsodyaLanguageSelector.optionKey('pt')));
      await tester.pumpAndSettle();
      expect(
        find.descendant(
          of: find.byKey(const Key('top_bar_sign_in')),
          matching: find.text('Entrar'),
        ),
        findsOneWidget,
      );

      FakeApi().install(withSession: true);
      await tester.pumpWidget(ReportsApp(key: UniqueKey(), initialLocation: '/v1/menu'));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('top_bar_preferences')), findsNothing);
      expect(find.byKey(AsodyaLanguageSelector.buttonKey), findsOneWidget);
      expect(find.byKey(AsodyaThemeToggle.buttonKey), findsOneWidget);
      expect(find.byKey(const Key('top_bar_avatar')), findsOneWidget);
    });

    testWidgets('mobile top bar stays minimal and opens canonical 288px drawer with segmented language and theme row', (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);

      FakeApi().install(withSession: false);
      await tester.pumpWidget(const ReportsApp(initialLocation: '/v1/home'));
      await tester.pumpAndSettle();

      expect(find.byKey(AsodyaLanguageSelector.buttonKey), findsNothing);
      expect(find.byKey(AsodyaThemeToggle.buttonKey), findsNothing);
      expect(find.byKey(const Key('top_bar_menu')), findsOneWidget);

      await tester.tap(find.byKey(const Key('top_bar_menu')));
      await tester.pumpAndSettle();

      final drawerSize = tester.getSize(find.byKey(const Key('mobile_drawer_panel')));
      expect(drawerSize.width, AsodyaSpacing.mobileDrawerWidth);
      expect(find.byKey(AsodyaLanguageSelector.segmentedBarKey), findsOneWidget);
      expect(find.byKey(AsodyaThemeToggle.drawerRowKey), findsOneWidget);
      expect(find.byKey(const Key('drawer_version_label')), findsOneWidget);
    });
  });

  group('AS3.CHROME.MATRIX.01 responsive breakpoints and workspace chrome', () {
    testWidgets('390x844 mobile public renders 56px top bar with strictly Logo+Reports and 44x44 burger', (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);

      FakeApi().install(withSession: false);
      await tester.pumpWidget(const ReportsApp(initialLocation: '/v1/home'));
      await tester.pumpAndSettle();

      expect(tester.takeException(), isNull);
      expect(tester.getSize(find.byKey(const Key('reports_top_bar'))).height, AsodyaSpacing.mobileHeaderHeight);
      expect(find.descendant(of: find.byKey(const Key('reports_top_bar')), matching: find.text('Reports')), findsOneWidget);
      expect(tester.getSize(find.byKey(const Key('top_bar_menu'))).width, greaterThanOrEqualTo(44.0));
      expect(tester.getSize(find.byKey(const Key('top_bar_menu'))).height, greaterThanOrEqualTo(44.0));
      expect(find.byKey(AsodyaLanguageSelector.buttonKey), findsNothing);
      expect(find.byKey(AsodyaThemeToggle.buttonKey), findsNothing);
      expect(find.byKey(const Key('top_bar_sign_in')), findsNothing);
      expect(find.byKey(const Key('top_bar_avatar')), findsNothing);

      await tester.tap(find.byKey(const Key('top_bar_menu')));
      await tester.pumpAndSettle();
      expect(tester.getSize(find.byKey(const Key('mobile_drawer_panel'))).width, AsodyaSpacing.mobileDrawerWidth);
      expect(find.byKey(const Key('nav_menu_close')), findsOneWidget);
      expect(find.byKey(const Key('nav_menu_sign_in')), findsOneWidget);
      expect(find.text('PREFERENCES'), findsOneWidget);
      expect(find.byKey(AsodyaLanguageSelector.segmentedBarKey), findsOneWidget);
      expect(find.byKey(AsodyaThemeToggle.drawerRowKey), findsOneWidget);
      expect(find.byKey(const Key('drawer_version_label')), findsOneWidget);
    });

    testWidgets('768x1024 tablet Option A collapses sidebar into 300px endDrawer with 56px minimal top bar', (tester) async {
      tester.view.physicalSize = const Size(768, 1024);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);

      final api = FakeApi();
      api.me = {...api.me, 'is_super_admin': true};
      api.install(withSession: true);
      await tester.pumpWidget(const ReportsApp(initialLocation: '/v1/menu/cortex'));
      await tester.pumpAndSettle();

      expect(tester.takeException(), isNull);
      expect(find.byKey(const Key('sidebar')), findsNothing);
      expect(tester.getSize(find.byKey(const Key('reports_top_bar'))).height, AsodyaSpacing.mobileHeaderHeight);
      expect(find.byKey(const Key('top_bar_menu')), findsOneWidget);
      expect(find.byKey(AsodyaLanguageSelector.buttonKey), findsNothing);
      expect(find.byKey(AsodyaThemeToggle.buttonKey), findsNothing);
      expect(find.byKey(const Key('top_bar_avatar')), findsNothing);

      await tester.tap(find.byKey(const Key('top_bar_menu')));
      await tester.pumpAndSettle();
      expect(tester.getSize(find.byKey(const Key('mobile_drawer_panel'))).width, AsodyaSpacing.tabletDrawerWidth);
      expect(find.byKey(const Key('drawer_account_header')), findsOneWidget);
      expect(find.byKey(const Key('nav_menu_profile')), findsOneWidget);
      expect(find.byKey(const Key('nav_menu_support')), findsOneWidget);
      expect(find.byKey(const Key('nav_menu_admin')), findsOneWidget);
      expect(find.byKey(const Key('nav_menu_log_out')), findsOneWidget);
      expect(find.byKey(const Key('drawer_version_label')), findsOneWidget);
    });

    testWidgets('1440x900 desktop workspace uses 56px minimal top bar and expandable bottom-left sidebar controls', (tester) async {
      tester.view.physicalSize = const Size(1440, 900);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);

      FakeApi().install(withSession: true);
      await tester.pumpWidget(const ReportsApp(initialLocation: '/v1/menu/cortex'));
      await tester.pumpAndSettle();

      expect(tester.takeException(), isNull);
      expect(find.byKey(const Key('sidebar')), findsOneWidget);
      expect(tester.getSize(find.byKey(const Key('reports_top_bar'))).height, AsodyaSpacing.workspaceDesktopTopBarHeight);
      expect(find.byKey(const Key('top_bar_menu')), findsNothing);
      expect(find.byKey(AsodyaLanguageSelector.buttonKey), findsNothing);
      expect(find.byKey(AsodyaThemeToggle.buttonKey), findsNothing);
      expect(find.byKey(const Key('top_bar_avatar')), findsNothing);

      await tester.tap(find.byKey(const Key('sidebar_account_trigger')));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('sidebar_account_panel')), findsOneWidget);
      expect(find.byKey(const Key('nav_profile')), findsOneWidget);
      expect(find.byKey(const Key('nav_support')), findsOneWidget);
      expect(find.byKey(const Key('nav_admin')), findsNothing);
      expect(find.byKey(const Key('sidebar_theme_toggle')), findsOneWidget);
      expect(find.byKey(AsodyaLanguageSelector.segmentedBarKey), findsOneWidget);
      expect(find.byKey(const Key('identity_log_out')), findsOneWidget);
    });

    testWidgets('/v1/embed/ stays chromeless without TopBar or Sidebar', (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);

      FakeApi().withReport('cortex', 'report_1', 1).install(withSession: false);
      await tester.pumpWidget(const ReportsApp(initialLocation: '/v1/embed/cortex/report_1/d1'));
      await tester.pumpAndSettle();

      expect(tester.takeException(), isNull);
      expect(find.byKey(const Key('reports_top_bar')), findsNothing);
      expect(find.byKey(const Key('sidebar')), findsNothing);
    });
  });
}
