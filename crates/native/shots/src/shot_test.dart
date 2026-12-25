// In a Flutter project with trueline.dart in lib and Inter in fonts: flutter test --update-goldens shot_test.dart
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shot/trueline.dart';

class InviteScreen extends StatelessWidget {
  const InviteScreen({super.key});

  @override
  Widget build(BuildContext context) {
    final t = context.trueline;
    final onCard = t.color.text.onRaised;
    return Scaffold(
      body: Center(
        child: Container(
          width: 400,
          decoration: BoxDecoration(borderRadius: BorderRadius.circular(t.radius.card), boxShadow: t.shadow.raised),
          child: Card(
            child: Padding(
              padding: EdgeInsets.all(t.space.inset.card),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text('Invite a guest', style: t.type.title.md.copyWith(color: onCard)),
                  SizedBox(height: t.space.stack.sm),
                  Text('They get an email with a link to their ticket.', style: t.type.body.sm.copyWith(color: t.color.text.muted)),
                  SizedBox(height: t.space.stack.md),
                  Text('Email', style: t.type.label.md.copyWith(color: onCard)),
                  SizedBox(height: t.space.stack.sm),
                  TextFormField(initialValue: 'ada@example.com'),
                  SizedBox(height: t.space.stack.md),
                  Row(
                    children: [
                      SizedBox.square(dimension: 20, child: Checkbox(value: true, onChanged: (_) {})),
                      SizedBox(width: t.space.inline.md),
                      Text('Remind them the day before', style: t.type.label.md.copyWith(color: onCard)),
                    ],
                  ),
                  SizedBox(height: t.space.stack.md + t.space.stack.sm),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.end,
                    children: [
                      OutlinedButton(onPressed: () {}, child: const Text('Cancel')),
                      SizedBox(width: t.space.inline.md),
                      FilledButton(onPressed: () {}, child: const Text('Send invitation')),
                    ],
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

void main() {
  setUpAll(() async {
    final inter = FontLoader('Inter');
    for (final weight in ['Regular', 'Medium', 'SemiBold', 'Bold']) {
      inter.addFont(File('fonts/Inter-$weight.ttf').readAsBytes().then(ByteData.sublistView));
    }
    await inter.load();
  });

  for (final dark in [false, true]) {
    testWidgets('invite screen, ${dark ? 'dark' : 'light'}', (tester) async {
      tester.view.physicalSize = const Size(960, 800);
      tester.view.devicePixelRatio = 2;
      addTearDown(tester.view.reset);
      // Tests draw shadows as solid blocks unless this is off.
      debugDisableShadows = false;
      await tester.pumpWidget(RepaintBoundary(
        child: MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: truelineTheme(dark: dark).copyWith(platform: TargetPlatform.macOS),
          home: const InviteScreen(),
        ),
      ));
      await tester.pumpAndSettle();
      final boundary = tester.renderObject<RenderRepaintBoundary>(find.byType(RepaintBoundary).first);
      final image = await tester.runAsync(() => boundary.toImage(pixelRatio: 2));
      debugDisableShadows = true;
      await expectLater(image, matchesGoldenFile('flutter-${dark ? 'dark' : 'light'}.png'));
    });
  }
}
