import 'dart:async';

import 'package:asodya_ui/asodya_ui.dart';
import 'package:flutter/material.dart';
import '../l10n/strings.dart';
import '../layouts/report_layout.dart';
import '../models/report.dart';
import '../services/api_client.dart';
import '../services/catalog_service.dart';
import '../services/report_service.dart';
import '../themes/catalog_brands.dart';
import '../themes/theme_registry.dart';
import '../widgets/report/dataset_slot.dart';
import '../utils/browser.dart';
import 'dataset_full_view.dart';

/// The original Reports card renderer, without application navigation.
class EmbedView extends StatefulWidget {
  final String project, report, dataset, language;
  final Map<String,String> query;
  const EmbedView({super.key,required this.project,required this.report,required this.dataset,required this.language,required this.query});
  @override State<EmbedView> createState()=>_EmbedViewState();
}
class _EmbedViewState extends State<EmbedView> {
  late final service=ReportService(ReportService.instance.api,publicOnly:true);
  late Future<ReportView> report = load();

  Future<void> _loadOptionalProjectBrand() async {
    try {
      await CatalogService.instance.project(
        widget.project,
        lang: widget.language,
      );
    } catch (_) {
      // Optional branding lookup; fallback theme handles missing tokens cleanly.
    }
  }

  Future<ReportView> load({bool force = false}) async {
    unawaited(_loadOptionalProjectBrand());
    try {
      return await service.report(
        widget.project,
        widget.report,
        lang: widget.language,
        forceRefresh: force,
      );
    } on ApiException catch (e) {
      if (e.status != 0) rethrow;
      return service.report(
        widget.project,
        widget.report,
        lang: widget.language,
        forceRefresh: true,
      );
    }
  }
  @override
  void didUpdateWidget(EmbedView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if(oldWidget.project!=widget.project || oldWidget.report!=widget.report || oldWidget.dataset!=widget.dataset || oldWidget.language!=widget.language || oldWidget.query!=widget.query) {
      setState(() {
        report = load(force: true);
      });
    }
  }
  @override
  Widget build(BuildContext context) => Localizations.override(
    context: context,
    locale: reportLocaleForCode(widget.language),
    child: Builder(builder: _buildContent),
  );

  Widget _buildContent(BuildContext context) => FutureBuilder<ReportView>(future:report,builder:(context,snapshot) {
    if(snapshot.hasError) {
      return Scaffold(body:Center(child:Column(mainAxisSize:MainAxisSize.min,children:[
        AsodyaIcon(AsodyaIcons.error, size: 28, color: Theme.of(context).colorScheme.error),
        const SizedBox(height:8),
        TextButton.icon(key:const Key('embed_retry'),onPressed:()=>setState((){report=load(force:true);}),icon:AsodyaIcon(AsodyaIcons.refresh,size:14,color:Theme.of(context).colorScheme.onSurface),label:Text(context.tr('retry')))
      ])));
    }
    if(!snapshot.hasData) {
      return const Scaffold(body:Center(child:CircularProgressIndicator()));
    }
    final view=snapshot.data!;
    final visual=DatasetFullView.visualOf(widget.query['visual']);
    final slot=LayoutRegistry.sectionsFor(view).expand((s)=>s).where((s)=>s.datasetId==widget.dataset && (visual==null || s.visual==visual)).firstOrNull ?? Slot(widget.dataset,visual:visual ?? Visual.auto);
    final brightness=switch(widget.query['theme']){'light'=>Brightness.light,'dark'=>Brightness.dark,_=>Theme.of(context).brightness};
    return ListenableBuilder(listenable:CatalogBrands.instance,builder:(context,_)=>Theme(data:ThemeRegistry.theme(widget.project,brightness),child:Builder(builder:(context)=>Scaffold(body:
      widget.query['render']=='full' ? DatasetFullView(project:widget.project,report:widget.report,datasetId:widget.dataset,visual:visual,filters:DatasetFullView.filtersOf(widget.query),table:widget.query['view']=='table',language:widget.language,compact:true,service:service,onReady:markEmbedReady) :
      Padding(padding:const EdgeInsets.all(12),child:DatasetSlot(key:ValueKey('${widget.dataset}/${widget.query}'),project:widget.project,report:widget.report,view:view,slot:slot,fill:true,interactive:false,service:service,onReady:markEmbedReady,language:widget.language,initialFilters:DatasetFullView.filtersOf(widget.query),initialTable:widget.query['view']=='table'))
    ))));
  });
}
