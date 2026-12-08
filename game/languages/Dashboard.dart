import 'dart:convert';
import 'dart:html';
import 'dart:math' as math;

void main() {
  final a = querySelector('#lap-a') as SelectElement;
  final b = querySelector('#lap-b') as SelectElement;
  final scrub = querySelector('#lap-distance') as InputElement;
  final plot = querySelector('#lap-plot') as CanvasElement;
  final readout = querySelector('#lap-readout')!;
  List<dynamic> laps = [];
  void draw([Event? _]) {
    final g = plot.context2D;
    g.fillStyle = '#172e27';
    g.fillRect(0,0,plot.width!,plot.height!);
    if (laps.isEmpty) {readout.text='Complete a lap to compare telemetry.';return;}
    final selected = [laps[int.parse(a.value!)], laps[int.parse(b.value!)]];
    final d = int.parse(scrub.value!);
    final values = <String>[];
    for (var i=0; i<2; i++) {
      final samples=selected[i]['samples'] as List;
      final color=['#83f4cc','#ffd786'][i];
      g.strokeStyle=color;g.lineWidth=2;g.beginPath();
      for (var j=0;j<samples.length;j++) {
        final x=(samples[j][0] as num)*plot.width!/100;
        final y=plot.height!-5-(samples[j][1] as num)*0.35;
        if(j==0){g.moveTo(x,y);}else{g.lineTo(x,y);}
      }
      g.stroke();
      final p=samples.reduce((x,y)=>(x[0]-d).abs()<=(y[0]-d).abs()?x:y);
      values.add('${i==0?'A':'B'} ${p[1]} km/h · throttle ${p[2]}% · brake ${p[3]}%');
    }
    final x=d*plot.width!/100;
    g.strokeStyle='#ffffff';g.lineWidth=1;g.beginPath();g.moveTo(x,0);g.lineTo(x,plot.height!);g.stroke();
    readout.text='$d% distance · ${values.join(' / ')}';
    document.dispatchEvent(CustomEvent('dart-plot',detail:d));
  }
  a.onChange.listen(draw);b.onChange.listen(draw);scrub.onInput.listen(draw);
  document.on['lap-data'].listen((e) {
    final oldA=a.value, oldB=b.value;
    laps=jsonDecode((e as CustomEvent).detail as String);
    for(final s in [a,b]) {
      s.children.clear();
      for(var i=0;i<laps.length;i++){s.append(OptionElement(data:laps[i]['label'],value:'$i'));}
    }
    if(laps.isNotEmpty){
      a.value=int.tryParse(oldA??'')!=null ? oldA : '0';
      b.value=(int.tryParse(oldB??'')!=null && oldB!=oldA)?oldB:'${math.max(0,laps.length-1)}';
    }
    draw();
  });
  draw();
}
