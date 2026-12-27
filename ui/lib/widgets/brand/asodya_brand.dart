import 'package:asodya_ui/asodya_ui.dart';
import 'package:flutter/material.dart';
import '../../l10n/strings.dart';

/// Locked Reports brand lockup using the official Logo Studio icon from `asodya_ui`
/// (`AsodyaAppId.reports`) and the clean `Reports` title with no `Asodya ` prefix.
class AsodyaBrand extends StatelessWidget {
  final double logoSize;
  final bool showName;

  const AsodyaBrand({super.key, this.logoSize = 28, this.showName = true});

  @override
  Widget build(BuildContext context) {
    return Semantics(
      label: context.tr('app_name'),
      image: true,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          AsodyaLogo(
            AsodyaAppId.reports,
            size: logoSize,
            semanticLabel: context.tr('reports_logo'),
          ),
          if (showName) ...[
            const SizedBox(width: 9),
            Flexible(
              child: Text(
                context.tr('app_name'),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: Theme.of(context).textTheme.titleMedium?.copyWith(
                  fontWeight: FontWeight.w700,
                  letterSpacing: 0.2,
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }
}
