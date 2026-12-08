package main

/*
#include <stdint.h>
*/
import "C"

import (
	"math"
	"sort"
	"unsafe"
)

type Car struct {
	X, Y  int16
	Angle int16
	State uint16
}

type Frame struct {
	Time  int32
	Cars  [4]Car
	Water uint8
	Flags uint8
}

type Event struct {
	Time int32
	Text string
}

var (
	frames   []Frame
	events   []Event
	interval int32 = 100
)

//export franken_replay_reset
func franken_replay_reset() {
	frames = frames[:0]
	events = events[:0]
	interval = 100
}

//export franken_replay_record
func franken_replay_record(
	ms C.int32_t,
	water C.int32_t,
	flags C.int32_t,
	rawPtr *C.double,
	force C.int32_t,
) C.int32_t {
	t := int32(ms)
	if len(frames) > 0 && t-frames[len(frames)-1].Time < interval && force == 0 {
		return C.int32_t(len(frames))
	}
	if len(frames) >= 12000 {
		for i := 0; i < len(frames)/2; i++ {
			frames[i] = frames[i*2]
		}
		frames = frames[:len(frames)/2]
		interval *= 2
	}

	raw := unsafe.Slice((*float64)(unsafe.Pointer(rawPtr)), 16)
	f := Frame{Time: t, Water: uint8(water), Flags: uint8(flags)}
	for i := range f.Cars {
		j := 4 * i
		f.Cars[i] = Car{
			X:     int16(math.Round(raw[j] * 4.0)),
			Y:     int16(math.Round(raw[j+1] * 4.0)),
			Angle: int16(math.Round(math.Remainder(raw[j+2], 2.0*math.Pi) * 8000.0)),
			State: uint16(raw[j+3]),
		}
	}
	if len(frames) > 0 && frames[len(frames)-1].Time == t {
		frames[len(frames)-1] = f
	} else {
		frames = append(frames, f)
	}
	return C.int32_t(len(frames))
}

//export franken_replay_seek
func franken_replay_seek(ms C.int32_t, outPtr *C.double) C.int32_t {
	if len(frames) == 0 {
		return 0
	}
	t := int32(ms)
	i := sort.Search(len(frames), func(idx int) bool { return frames[idx].Time > t }) - 1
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
		frac = math.Max(0.0, math.Min(1.0, float64(t-a.Time)/float64(b.Time-a.Time)))
	}

	out := unsafe.Slice((*float64)(unsafe.Pointer(outPtr)), 19)
	out[0] = float64(a.Time)
	out[1] = float64(a.Water)
	out[2] = float64(a.Flags)
	for j, c := range a.Cars {
		n := b.Cars[j]
		ang := float64(c.Angle) / 8000.0
		base := 3 + j*4
		out[base] = (float64(c.X) + frac*float64(int(n.X)-int(c.X))) / 4.0
		out[base+1] = (float64(c.Y) + frac*float64(int(n.Y)-int(c.Y))) / 4.0
		out[base+2] = ang + frac*math.Remainder(float64(n.Angle)/8000.0-ang, 2.0*math.Pi)
		out[base+3] = float64(c.State)
	}
	return 1
}

//export franken_replay_mark
func franken_replay_mark(ms C.int32_t, text *C.char) C.int32_t {
	events = append(events, Event{Time: int32(ms), Text: C.GoString(text)})
	return C.int32_t(len(events))
}

//export franken_replay_event_count
func franken_replay_event_count() C.int32_t {
	return C.int32_t(len(events))
}

//export franken_replay_event_get
func franken_replay_event_get(index C.int32_t, msOut *C.int32_t, buf *C.char, bufCap C.int32_t) C.int32_t {
	idx := int(index)
	if idx < 0 || idx >= len(events) {
		return -1
	}
	ev := events[idx]
	*msOut = C.int32_t(ev.Time)
	dst := unsafe.Slice((*byte)(unsafe.Pointer(buf)), int(bufCap))
	n := copy(dst, ev.Text)
	if n < len(dst) {
		dst[n] = 0
	}
	return C.int32_t(n)
}

func main() {}
