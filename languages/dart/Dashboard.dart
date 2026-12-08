import 'dart:convert';
import 'dart:io';

/// Computes lap-comparison speed polylines and distance scrub telemetry for Vello rendering.
Map<String, dynamic> compareLaps(
  List<dynamic> laps,
  int indexA,
  int indexB,
  int distancePct,
  double plotWidth,
  double plotHeight,
) {
  if (laps.isEmpty) {
    return {
      'readout': 'Complete a lap to compare telemetry.',
      'cursorX': distancePct * plotWidth / 100.0,
      'series': <dynamic>[],
    };
  }
  final aIdx = indexA.clamp(0, laps.length - 1);
  final bIdx = indexB.clamp(0, laps.length - 1);
  final selected = [laps[aIdx], laps[bIdx]];
  final colors = ['#83f4cc', '#ffd786'];
  final names = ['A', 'B'];
  final series = <Map<String, dynamic>>[];
  final values = <String>[];

  for (var i = 0; i < 2; i++) {
    final samples = selected[i]['samples'] as List<dynamic>;
    final points = <List<double>>[];
    for (final s in samples) {
      final bin = (s[0] as num).toDouble();
      final kmh = (s[1] as num).toDouble();
      points.add([bin * plotWidth / 100.0, plotHeight - 5.0 - kmh * 0.35]);
    }
    series.add({'color': colors[i], 'points': points});
    if (samples.isNotEmpty) {
      var nearest = samples.first;
      var bestDist = ((nearest[0] as num) - distancePct).abs();
      for (final s in samples.skip(1)) {
        final dist = ((s[0] as num) - distancePct).abs();
        if (dist <= bestDist) {
          bestDist = dist;
          nearest = s;
        }
      }
      values.add(
        '${names[i]} ${nearest[1]} km/h · throttle ${nearest[2]}% · brake ${nearest[3]}%',
      );
    }
  }

  return {
    'readout': '$distancePct% distance · ${values.join(' / ')}',
    'cursorX': distancePct * plotWidth / 100.0,
    'series': series,
  };
}

void main() {
  final raw = stdin.readLineSync();
  if (raw == null || raw.isEmpty) return;
  final req = jsonDecode(raw) as Map<String, dynamic>;
  final res = compareLaps(
    req['laps'] as List<dynamic>,
    (req['indexA'] as num).toInt(),
    (req['indexB'] as num).toInt(),
    (req['distance'] as num).toInt(),
    (req['width'] as num).toDouble(),
    (req['height'] as num).toDouble(),
  );
  stdout.writeln(jsonEncode(res));
}
