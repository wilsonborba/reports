import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reports_ui/core/config.dart';
import 'package:reports_ui/main.dart';
import 'package:reports_ui/themes/theme_registry.dart';
import 'package:reports_ui/widgets/public/public_layout.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'support/fake_api.dart';

Future<void> _open(
  WidgetTester tester,
  String path, {
  Size size = const Size(1440, 900),
}) async {
  tester.view.physicalSize = size;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(ReportsApp(initialLocation: path));
  await tester.pumpAndSettle();
}

BorderSide _topTabUnderline(WidgetTester tester, String id) {
  final box = tester.widget<AnimatedContainer>(
    find.descendant(
      of: find.byKey(Key('nav_tab_$id')),
      matching: find.byType(AnimatedContainer),
    ),
  );
  return ((box.decoration! as BoxDecoration).border! as Border).bottom;
}

BorderSide _subTabUnderline(WidgetTester tester, String id) {
  final box = tester.widget<AnimatedContainer>(
    find.descendant(
      of: find.byKey(Key('sub_tab_$id')),
      matching: find.byType(AnimatedContainer),
    ),
  );
  return ((box.decoration! as BoxDecoration).border! as Border).bottom;
}

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
    FakeApi().install();
  });

  tearDown(() => publicLinkLauncher = null);

  testWidgets('the root, /overview, and /v1 open the public overview', (tester) async {
    await _open(tester, '/');
    expect(_topTabUnderline(tester, 'overview').width, 3);
    await _open(tester, '/overview');
    expect(_topTabUnderline(tester, 'overview').color, ThemeRegistry.palette(null, Brightness.dark).accent);
    await _open(tester, '/v1');
    expect(_topTabUnderline(tester, 'overview').color, ThemeRegistry.palette(null, Brightness.dark).accent);
  });

  testWidgets('canonical public top bar exposes Overview, About, and Contact with central redirects', (tester) async {
    final launched = <String>[];
    publicLinkLauncher = (url) async => launched.add(url);
    await _open(tester, '/v1/home');
    expect(find.byKey(const Key('nav_tab_overview')), findsOneWidget);
    expect(find.byKey(const Key('nav_tab_about')), findsOneWidget);
    expect(find.byKey(const Key('nav_tab_contact')), findsOneWidget);
    expect(find.byKey(const Key('top_bar_menu')), findsNothing, reason: 'wide screens show primary tabs inline');

    await tester.tap(find.byKey(const Key('nav_tab_about')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('nav_tab_contact')));
    await tester.pumpAndSettle();
    expect(launched, [ReportsConfig.aboutUrl, ReportsConfig.supportUrl]);
  });

  testWidgets('Overview sub-tabs open Projects, Science, Architecture, Reports hub, and mark current tab', (tester) async {
    await _open(tester, '/v1/home');
    final accent = ThemeRegistry.palette(null, Brightness.dark).accent;
    for (final id in ['projects', 'science', 'architecture', 'reports', 'overview']) {
      await tester.tap(find.byKey(Key('sub_tab_$id')));
      await tester.pumpAndSettle();
      expect(_subTabUnderline(tester, id).color, accent, reason: id);
      for (final other in ['overview', 'projects', 'reports', 'science', 'architecture'].where((o) => o != id)) {
        expect(_subTabUnderline(tester, other).color, Colors.transparent, reason: '$other is not current');
      }
    }
  });

  testWidgets('a science topic keeps the Science sub-tab marked', (tester) async {
    await _open(tester, '/v1/home/science/statistics');
    expect(_subTabUnderline(tester, 'science').width, 3);
    expect(_subTabUnderline(tester, 'overview').color, Colors.transparent);
  });

  testWidgets('Reports sub-tab opens the report hub', (tester) async {
    await _open(tester, '/v1/home');
    await tester.tap(find.byKey(const Key('sub_tab_reports')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('project_tile_cortex')), findsOneWidget);
    expect(_subTabUnderline(tester, 'reports').width, 3, reason: 'the report hub marks the Reports sub-tab');
    expect(_subTabUnderline(tester, 'overview').color, Colors.transparent);
  });

  testWidgets('phones use a full-screen slide drawer with X close button and zero horizontal overflow', (tester) async {
    final launched = <String>[];
    publicLinkLauncher = (url) async => launched.add(url);
    await _open(tester, '/v1/home', size: const Size(390, 844));
    expect(tester.takeException(), isNull);
    expect(find.byKey(const Key('nav_tab_overview')), findsNothing);
    await tester.tap(find.byKey(const Key('top_bar_menu')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('nav_menu_close')), findsOneWidget);
    for (final id in ['overview', 'projects', 'reports', 'science', 'architecture', 'about', 'contact']) {
      expect(find.byKey(Key('nav_menu_$id')), findsOneWidget, reason: id);
    }
    await tester.tap(find.byKey(const Key('nav_menu_about')));
    await tester.pumpAndSettle();
    expect(launched, [ReportsConfig.aboutUrl]);
    expect(find.byKey(const Key('nav_menu_about')), findsNothing, reason: 'drawer closes');
    await tester.tap(find.byKey(const Key('top_bar_menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('nav_menu_reports')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('project_tile_cortex')), findsOneWidget);
  });

  testWidgets('top bar tabs use sharp 0px active bottom border per N06', (tester) async {
    await _open(tester, '/v1/home');
    final box = tester.widget<AnimatedContainer>(
      find.descendant(
        of: find.byKey(const Key('nav_tab_overview')),
        matching: find.byType(AnimatedContainer),
      ),
    );
    expect((box.decoration! as BoxDecoration).borderRadius, isNull);
  });

  testWidgets('the dashboard omits public top-bar tabs on desktop and mobile', (tester) async {
    await _open(tester, '/v1/menu/cortex');
    for (final id in ['overview', 'about', 'contact']) {
      expect(find.byKey(Key('nav_tab_$id')), findsNothing, reason: '$id must not appear in dashboard');
    }
    expect(find.byKey(const Key('top_bar_sign_in')), findsNothing);
    expect(find.byKey(const Key('top_bar_menu')), findsNothing, reason: 'menu button must not appear in dashboard');
  });

  testWidgets('the dashboard uses endDrawer on mobile instead of desktop sidebar', (tester) async {
    await _open(tester, '/v1/menu/cortex', size: const Size(390, 844));
    for (final id in ['overview', 'about', 'contact']) {
      expect(find.byKey(Key('nav_tab_$id')), findsNothing);
    }
    expect(find.byKey(const Key('sidebar')), findsNothing);
    expect(find.byKey(const Key('top_bar_menu')), findsOneWidget);
    await tester.tap(find.byKey(const Key('top_bar_menu')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('nav_menu_project_overview')), findsOneWidget);
  });

  testWidgets('the landing menu hub shows the menu button on mobile', (tester) async {
    await _open(tester, '/v1/menu', size: const Size(390, 844));
    expect(find.byKey(const Key('nav_tab_overview')), findsNothing);
    await tester.tap(find.byKey(const Key('top_bar_menu')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('nav_menu_reports')), findsOneWidget);
  });
}
