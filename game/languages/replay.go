package main

import (
	"math"
	"sort"
	"syscall/js"
)

type Car struct {
	X, Y  int16
	Angle int16
	State uint16
}
type Frame struct {
	Time  int
	Cars  [4]Car
	Water uint8
	Flags uint8
}
type Event struct {
	Time int
	Text string
}

var frames []Frame
var events []Event
var interval int

func bind(api js.Value, name string, fn func([]js.Value) any) {
	api.Set(name, js.FuncOf(func(this js.Value, args []js.Value) any { return fn(args) }))
}
func record(a []js.Value) any {
	ms := a[0].Int()
	if len(frames) > 0 && ms-frames[len(frames)-1].Time < interval && !a[4].Bool() {
		return len(frames)
	}
	if len(frames) >= 12000 {
		for i := 0; i < len(frames)/2; i++ {
			frames[i] = frames[i*2]
		}
		frames = frames[:len(frames)/2]
		interval *= 2
	}
	f := Frame{Time: ms, Water: uint8(a[1].Int()), Flags: uint8(a[2].Int())}
	raw := a[3]
	for i := range f.Cars {
		j := 4 * i
		f.Cars[i] = Car{int16(math.Round(raw.Index(j).Float() * 4)), int16(math.Round(raw.Index(j+1).Float() * 4)), int16(math.Round(math.Remainder(raw.Index(j+2).Float(), 2*math.Pi) * 8000)), uint16(raw.Index(j + 3).Int())}
	}
	if len(frames) > 0 && frames[len(frames)-1].Time == ms {
		frames[len(frames)-1] = f
	} else {
		frames = append(frames, f)
	}
	return len(frames)
}
func seek(args []js.Value) any {
	if len(frames) == 0 {
		return nil
	}
	t := args[0].Int()
	i := sort.Search(len(frames), func(i int) bool { return frames[i].Time > t }) - 1
	if i < 0 {
		i = 0
	}
	a := frames[i]
	b := a
	if i+1 < len(frames) {
		b = frames[i+1]
	}
	frac := 0.0
	if b.Time > a.Time {
		frac = math.Max(0, math.Min(1, float64(t-a.Time)/float64(b.Time-a.Time)))
	}
	out := []any{a.Time, int(a.Water), int(a.Flags)}
	for j, c := range a.Cars {
		n := b.Cars[j]
		ang := float64(c.Angle) / 8000
		out = append(out, (float64(c.X)+frac*float64(int(n.X)-int(c.X)))/4, (float64(c.Y)+frac*float64(int(n.Y)-int(c.Y)))/4, ang+frac*math.Remainder(float64(n.Angle)/8000-ang, 2*math.Pi), int(c.State))
	}
	return out
}
func main() {
	api := js.Global().Get("Object").New()
	bind(api, "reset", func(a []js.Value) any { frames = nil; events = nil; interval = 100; return nil })
	bind(api, "record", record)
	bind(api, "seek", seek)
	bind(api, "mark", func(a []js.Value) any { events = append(events, Event{a[0].Int(), a[1].String()}); return len(events) })
	bind(api, "events", func(a []js.Value) any {
		out := make([]any, len(events))
		for i, e := range events {
			out[i] = []any{e.Time, e.Text}
		}
		return out
	})
	js.Global().Set("FrankenReplay", api)
	select {}
}
