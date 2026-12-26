import 'dart:async';

import 'package:asodya_ui/asodya_ui.dart';
import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reports_ui/l10n/strings.dart';
import 'package:reports_ui/main.dart';
import 'package:reports_ui/services/catalog_service.dart';
import 'package:reports_ui/services/report_service.dart';
import 'package:reports_ui/themes/catalog_brands.dart';
import 'package:reports_ui/widgets/report/share_dialog.dart';
import 'package:reports_ui/themes/reports_theme.dart';
import 'package:reports_ui/widgets/report/dataset_slot.dart';
import 'package:reports_ui/widgets/charts/data_table_view.dart';
import 'package:reports_ui/widgets/shell/app_shell.dart';
import 'package:reports_ui/services/embed_service.dart';
import 'package:reports_ui/views/embed_view.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'support/fake_api.dart';

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));
  test('descriptor API preserves selected table and filter state', () async {
    final api = FakeApi();
    api.routes['/projects/cortex/showcase/report_1/cards/d1/embed'] = (query) =>
        {
          'embed_url': 'https://reports.asodya.com/v1/embed/cortex/report_1/d1',
          'view': query['view'],
          'filter': query['f.provider'],
        };
    api.install(withSession: false);
    final descriptor = await itemEmbed(
      '/v1/menu/cortex/report_1/d1?view=table&f.provider=ollama',
      language: 'en',
    );
    expect(descriptor['view'], 'table');
    expect(descriptor['filter'], 'ollama');
  });
  testWidgets('compact route renders one item without the application shell', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 750);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    FakeApi().withReport('cortex', 'report_1', 1).install(withSession: false);
    await tester.pumpWidget(
      const ReportsApp(
        initialLocation: '/v1/embed/cortex/report_1/d1?view=table',
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(AppShell), findsNothing);
    expect(find.byType(DatasetSlot), findsOneWidget);
    final original = tester.widget<DatasetSlot>(find.byType(DatasetSlot));
    expect(original.initialTable, isTrue);
    expect(original.interactive, isFalse);
    expect(original.service!.publicOnly, isTrue);
    expect(find.byType(DataTableView), findsOneWidget);
  });
  testWidgets('share modes use the Reports control radius and the live original preview', (tester) async {
    final api=FakeApi();
    const url='https://reports.asodya.com/v1/embed/cortex/report_1/d1?theme=dark';
    api.routes['/projects/cortex/showcase/report_1/cards/d1/embed']=(_)=>{'embed_url':url,'html':'<iframe></iframe>'};
    api.install(withSession:false);
    await tester.pumpWidget(MaterialApp(theme:ReportsTheme.palette(Brightness.dark).toTheme(Brightness.dark),home:Builder(builder:(context)=>Scaffold(body:TextButton(onPressed:()=>showShareDialog(context,'/v1/menu/cortex/report_1/d1'),child:const Text('Open'))))));
    await tester.tap(find.text('Open'));await tester.pumpAndSettle();
    final control=tester.widget<OutlinedButton>(find.byKey(const Key('share_mode_embed')));
    final shape=control.style!.shape!.resolve({}) as RoundedRectangleBorder;
    expect(shape.borderRadius,AsodyaRadius.controlBorder);
    await tester.tap(find.byKey(const Key('share_mode_embed')));await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey(url)),findsOneWidget);
    expect(find.byKey(const Key('share_embed_html')),findsOneWidget);
  });

  testWidgets('embed still renders chart when GET /projects/{slug} fails or times out', (tester) async {
    tester.view.physicalSize = const Size(1000, 750);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    addTearDown(CatalogBrands.instance.clear);

    final api = FakeApi()..withReport('cortex', 'report_1', 1);
    api.overrides['/projects/cortex'] = (_) => throw TimeoutException('30s branding timeout');
    api.install(withSession: false);

    await tester.pumpWidget(
      MaterialApp(
        locale: const Locale('en'),
        supportedLocales: reportsSupportedLocales,
        localizationsDelegates: GlobalMaterialLocalizations.delegates,
        theme: ReportsTheme.palette(Brightness.light).toTheme(Brightness.light),
        home: const Scaffold(
          body: EmbedView(
            project: 'cortex',
            report: 'report_1',
            dataset: 'd1',
            language: 'en',
            query: {'view': 'table'},
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('embed_retry')), findsNothing);
    expect(find.byType(DatasetSlot), findsOneWidget);
    expect(find.byType(DataTableView), findsOneWidget);
    expect(find.text('12'), findsOneWidget);
  });

  testWidgets('embed retries once automatically when initial showcase fails with ApiException status 0', (tester) async {
    tester.view.physicalSize = const Size(1000, 750);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    addTearDown(CatalogBrands.instance.clear);

    final api = FakeApi()..withReport('cortex', 'report_1', 1);
    final successHandler = api.routes['/projects/cortex/showcase/report_1']!;
    var attempts = 0;
    api.routes['/projects/cortex/showcase/report_1'] = (query) {
      attempts++;
      if (attempts == 1) {
        throw TimeoutException('transient mobile network timeout');
      }
      return successHandler(query);
    };
    api.install(withSession: false);

    await tester.pumpWidget(
      MaterialApp(
        locale: const Locale('en'),
        supportedLocales: reportsSupportedLocales,
        localizationsDelegates: GlobalMaterialLocalizations.delegates,
        theme: ReportsTheme.palette(Brightness.light).toTheme(Brightness.light),
        home: const Scaffold(
          body: EmbedView(
            project: 'cortex',
            report: 'report_1',
            dataset: 'd1',
            language: 'en',
            query: {'view': 'table'},
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(api.calls['/projects/cortex/showcase/report_1'], 2);
    expect(find.byKey(const Key('embed_retry')), findsNothing);
    expect(find.byType(DatasetSlot), findsOneWidget);
    expect(find.byType(DataTableView), findsOneWidget);
    expect(find.text('12'), findsOneWidget);
  });

  test('guest showcase cache persists to SharedPreferences across fresh ReportService and CatalogService instances', () async {
    final api1 = FakeApi()..withReport('cortex', 'report_1', 1);
    api1.install(withSession: false);

    final service1 = ReportService(api1.apiClient, publicOnly: true);
    final view1 = await service1.report('cortex', 'report_1', lang: 'en');
    final project1 = await CatalogService.instance.project('cortex', lang: 'en');
    expect(project1?.slug, 'cortex');
    expect(api1.calls['/projects/cortex/showcase/report_1'], 1);
    expect(api1.calls['/projects/cortex'], 1);

    final prefs = await SharedPreferences.getInstance();
    expect(prefs.getString('showcase_cache:cortex:report_1:en:'), isNotNull);
    expect(prefs.getString('catalog_cache:project:cortex:en'), isNotNull);

    // Fresh service instances (simulating concurrent embed iframes) reuse persisted cache without network calls.
    final api2 = FakeApi()..withReport('cortex', 'report_1', 1);
    final catalog2 = CatalogService(api2.apiClient);
    final service2 = ReportService(api2.apiClient, publicOnly: true);
    final view2 = await service2.report('cortex', 'report_1', lang: 'en');
    final project2 = await catalog2.project('cortex', lang: 'en');

    expect(view2.title, view1.title);
    expect(view2.datasets.length, view1.datasets.length);
    expect(project2?.slug, 'cortex');
    expect(api2.calls['/projects/cortex/showcase/report_1'], isNull);
    expect(api2.calls['/projects/cortex'], isNull);

    // forceRefresh bypasses persisted guest cache.
    await service2.report('cortex', 'report_1', lang: 'en', forceRefresh: true);
    expect(api2.calls['/projects/cortex/showcase/report_1'], 1);

    // Authenticated session responses must never persist to SharedPreferences.
    SharedPreferences.setMockInitialValues({});
    final authApi = FakeApi()..withReport('cortex', 'report_1', 1);
    authApi.install(withSession: true);
    final authService = ReportService(authApi.apiClient, publicOnly: false);
    await authService.report('cortex', 'report_1', lang: 'en');
    final authPrefs = await SharedPreferences.getInstance();
    expect(
      authPrefs.getKeys().where((k) => k.startsWith('showcase_cache:')),
      isEmpty,
    );
  });

}
